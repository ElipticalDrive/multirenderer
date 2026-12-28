# Writing a technique

A technique is a node: a file in the directory of its node type, in
[`crates/mr-parts/nodes/`](../../crates/mr-parts/nodes/), with a JSON beside it, found by the build.
`edge_outline` darkens the pixels at edges, and it is
[`tone/edge_outline.rs`](../../crates/mr-parts/nodes/tone/edge_outline.rs) and
[`tone/edge_outline.json`](../../crates/mr-parts/nodes/tone/edge_outline.json). Here are its parts.

**The algorithm**, in Rust: nine pixels in, one colour out.

```rust
/// The outlined colour of pixel `px` of `colours`, an image `size` large, at `strength`.
#[inline]
fn outline(colours: &[Rgb], px: [u32; 2], size: [u32; 2], strength: f32) -> Rgb {
    let window = field::window::gather(colours, px, size);
    let c = window[4];
    let l = window.map(field::luma);
    let gx = ((l[2] - l[0]) + 2.0 * (l[5] - l[3])) + (l[8] - l[6]);
    let gy = ((l[6] - l[0]) + 2.0 * (l[7] - l[1])) + (l[8] - l[2]);
    let keep = 1.0 - strength * (gx.abs() + gy.abs()).min(1.0);
    Rgb(c.map(|v| v * keep))
}
```

**The same for the GPU**, in WGSL. `$self` and `$knob` are filled in per node, so two outlines in
one shader do not collide. Each algorithm is written once per language, and the
[check](checking.md) is what holds the two texts together.

```wgsl
fn $self.outlined(px: vec2<u32>, screen: vec2<u32>) -> Rgb {
    let c = $self.at(px, 0, 0, screen);
    let strength = f32($knob.strength);
    var l: array<f32, 9>;
    for (var i = 0; i < 9; i++) {
        l[i] = $self.luma(px, i % 3 - 1, i / 3 - 1, screen);
    }
    let gx = ((l[2] - l[0]) + 2.0 * (l[5] - l[3])) + (l[8] - l[6]);
    let gy = ((l[6] - l[0]) + 2.0 * (l[7] - l[1])) + (l[8] - l[2]);
    let r = c * (1.0 - strength * min(abs(gx) + abs(gy), 1.0));
    return Rgb(r.x, r.y, r.z);
}
```

**Its function**: what it takes, by the names of its inputs, and what it gives, here one value per
pixel. Its signature is the whole statement: a finished image is taken as `&field::Value<Rgb>`, one
read at the pixel's own place as `impl field::Each<Rgb>`, a camera, volume or ray query to be asked as
`impl` its trait.

```rust
#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour, darkened by the edges in its window.
    #[function(gives = Out::colour)]
    #[inline]
    pub fn outlined(&self, extent: [u32; 2], colour: &field::Value<Rgb>) -> impl Fn([u32; 2]) -> Rgb + Sync {
        move |px| outline(&colour.values, px, extent, self.strength)
    }
}
```

**What it states of itself:**

```rust
pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![outline::strength(1.0)],
        code: vec![("wgsl", WGSL)],
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { strength: k.get("strength").clamp(0.0, 1.0) as f32 })),
        )
    })
}
```

and in the JSON:

```json
{
  "does": "Dark outlines: each pixel darkened by strength times its Sobel measure |gx| + |gy| of the lumas, at most 1.",
  "reference": "references/sobel_reference",
  "loss": { "why": "The measure of a strong edge is a sum in another order than the reference's, its rounding scaled by the pixel: 40 steps seen on the CPU and llvmpipe, 44 on NVIDIA.",
            "rounding": { "cpu": 40, "gpu": 44 } }
}
```

| Line | What it says | What comes of it |
|---|---|---|
| the directory, `tone/` | its type of node, `Tone` | it fits wherever a node of that type stands |
| `inputs`, `outputs` | the name of each port and the type of its value | a wrong connection is refused by name |
| `knobs` | a name, a default, a range and a sentence each | a setting on the command line, a slider in the editor |
| `outlined`'s signature | it gives a colour per pixel and reads the colours anywhere | order, fusion, splitting, and skipping it when nothing changed |
| `code` | the WGSL text | it runs on both devices |
| `reference` | the reference it is compared with | it is checked against that one, which says what its job is: outlining |
| `loss` | how far its rounding may be from the reference's | a larger difference is reported |

There is no loop over the pixels here, no buffer, no transfer to the GPU and no test against the
reference. Those come with the library.

`toned` from [writing a renderer](writing-a-renderer.md), run with `tone=edge_outline`:

![The forest with a black line along every edge](pictures/edge-outline.webp)

## Its type of node

A type of node says what goes in and what comes out, as the signature of a function does. `Tone` is
declared in [`nodes/tone/contract.rs`](../../crates/mr-parts/nodes/tone/contract.rs):

```rust
mr_core::node_type! {
    Tone: "Maps a view's colours to shown ones.";
    takes { colour: field::Value<Rgb>, view: camera_data::View }
    gives { colour: field::Value<Rgb> }
    of { colour: [view] }
    fields: &[MetaField::IS_COMPARED, EFFECT],
}
```

These are what every technique of the type needs and gives. An input or output only some of them
have is named there too, with its edge type, in `roles { NAME: TYPE }` after `takes` or after
`gives`: a role has one edge type, whichever technique has it. Which of these roles a technique takes,
whether it can do without one and whether it takes it as a list, it says itself. So another technique
can take its place, and what it lacks waits unread. An input may also take several values
(`Port::list`): each is a member of its own, and the technique's code goes over the members in their
order, however many there are. A technique taking one value reads the first of them.
A renderer hands a member over by its number: `join.query(walk.query.numbered(0))`.

What the values are, a field of colours or a view, is declared the same way, a directory for each in
[`edges/`](../../crates/mr-parts/edges/README.md).

## Beginning one

```sh
python3 scripts/new_node.py my_outline --type tone --reference sobel_reference
python3 scripts/check.py node my_outline
```

The first writes the new node's skeleton from what its node type declares and marks every place
to fill in (`--like edge_outline` copies a node that is like it instead). The second runs every
check the new one must meet, the cheapest first. A renderer may also define a node in its own
source, as [this one](../../crates/mr-parts/tests/sources/own.rs) does.

The steps are in [Adding a node](../architecture/procedures/add-node.md), how its functions take
their arguments in the [nodes' README](../../crates/mr-parts/nodes/README.md), the rules in
[nodes](../architecture/nodes.md) and [topology, devices and APIs](../architecture/topology.md).
Next: [checking](checking.md).
