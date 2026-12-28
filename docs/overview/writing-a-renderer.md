# Writing a renderer

A renderer is a Rust struct named `Renderer` with one function, `build`, which places nodes in the
pipeline `s` it is given. The [overview](README.md) shows a whole one, `spine`. Being plain Rust,
it may use loops, conditions and functions like any other program.

## Running one

The pipelines in [`crates/mr-parts/pipelines/`](../../crates/mr-parts/pipelines/) are built into the
binary and known by their file names. After `cargo build --release`:

```sh
target/release/multirenderer run spine --world=forest 480x300 image=file:forest.ppm
target/release/multirenderer fly spine --world=forest
```

The first writes one picture; `image` is the name the pipeline gave its output. The second opens a
window to fly in. Here the camera is placed too, which gives the overview's picture:

```sh
target/release/multirenderer run spine --world=forest \
    view.x=-15 view.y=27 view.z=-15 view.tx=15 view.ty=5 view.tz=15 480x300 image=file:forest.ppm
```

`view` is the name of an input, and `x` to `tz` are fields of it: where the eye is and what it looks
at. The knobs of nodes are set the same way, as `INSTANCE.KNOB=VALUE`. `target/release/multirenderer
--help` lists the rest.

Renderers of many other pipelines are kept as source, to open, change and build upon: [Graphs kept
as source](graphs.md).

## A knob of its own

A pipeline may state a knob while it builds, declared as a node's is, and gets its value there. One
that counts is walked:

```rust
let layers = KnobDecl { name: "layers", default: Some(3.0), doc: "how many layers", range: Some((1.0, 8.0)), step: 1.0, ..KnobDecl::NONE };
for k in s.times(layers) {
    s.add(Tone::Vignette).named(&format!("layer_{k}"));
}
```

`layers=5` on the command line makes five, and the editor shows the knob beside its line. Set there,
the pipeline is run again and what it builds is swapped in, without compiling any Rust; a node instance goes
on where its name, its node and all it reads are as before, so name what should. `s.knob(...)`
gives the value alone.

## Making your own

Copy `spine.rs` to a new file `toned.rs` in the same directory. Then give the picture a tone curve
before it leaves:

```diff
 shade.view(view);
-s.output(shade.colour).named("image");
+let tone = s.add(Tone::ToneCurve).named("tone");
+tone.colour(shade.colour);
+tone.view(view);
+s.output(tone.colour).named("image");
```

`Tone` joins the names in the `use` line. There is no list to add the file to: the build finds
it, and `toned` can be run like the others.

```sh
cargo build --release
target/release/multirenderer run toned --world=forest \
    view.x=-15 view.y=27 view.z=-15 view.tx=15 view.ty=5 view.tz=15 480x300 image=file:toned.ppm
```

![The forest with muted colours and a grey sky](pictures/tone-curve.webp)

A file kept anywhere else opens in the editor, which builds it and runs it:
`target/release/multirenderer edit path/to/toned.rs`. The [tour](editor-tour.md) does that.

## What the compiler made of it

```sh
target/release/multirenderer show spine --world=forest
```

prints the pipeline and then, for each value read, how it travels and why. Some of its lines:

```text
// edge store.volume -> walk.volume: compiled into its caller; [...]
// edge cam.camera -> prim.camera: compiled into its caller
// edge prim.hits -> shade.hits: fused; holds orientation
// edge view.value -> shade.view: stored: `shade` reads it other than at its own index; holds lighting
```

The pipeline does not choose these; it can ask for them, by a mark on the value read (`.fuse()`,
`.apart()`). Marks also say [when a value arrives](pace-splitting-history.md).

## Nodes are Rust values

`s.add(QueryHits::Primary)` places a node as a Rust value, one of its type of node: its inputs
are methods and its outputs fields, so the Rust compiler finds a wrong name. A pipeline that
chooses a node instance by text while it runs asks for the value of that name, `"primary".parse::<Nodes>()?`
(an unknown one is refused with the nearest there is), and places it alike; its inputs and outputs
are then named by their roles, `.read(In::camera, ..)` and `.out(Out::hits)`. This piece of [a test](../../crates/mr-parts/tests/sources/wrong_typed.rs) is wrong in its last three
lines:

```rust
let view = s.input("camera data").holding::<View>();
let prim = s.add(QueryHits::Primary).view(view);
let shade = s.add(Shading::FaceShade).view(view);
prim.camra(view);
shade.sky(view);
shade.hits(prim.hit);
```

| Written | The Rust compiler says |
|---|---|
| `prim.camra(view)` | no method named `camra` found for struct `mr_parts::placed::query_hits::QueryHits<'s>` in the current scope |
| `shade.sky(view)` | an input taking `Lights` is given `View` |
| `shade.hits(prim.hit)` | no field `hit` on type `mr_parts::placed::query_hits::QueryHits<'_>` |

Both ways mix freely. What neither shows Rust, such as an input left unconnected, the library
[refuses](refusals.md) when it compiles the pipeline.

The rules are in the architecture: [the pipeline's code and its
pipeline](../architecture/pipeline.md). Next: [combinations](combinations.md).
