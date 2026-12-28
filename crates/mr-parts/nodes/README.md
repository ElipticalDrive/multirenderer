One directory per node type, named by the type (lower snake case):

- `contract.rs`: `mr_core::node_type!`, what the type is, and what its nodes share; code they
  share may also lie in a file beside it. The nodes of the type alone name it.
- its nodes, each one file, `NAME.rs`, or a directory, `NAME/mod.rs`, where it has several. Where
  it lies says what it is: a technique in the type's directory itself, a reference in
  `references/`, a generator in `generators/`, a probe in `probes/`.
- beside each node's code, `NAME.json`: what it does in one sentence (`does`), the reference it is
  compared with (`reference`, a path; `null`: untested), and the other facts `build/layout.json`
  lists. What it says is said nowhere in the code: a declaration stating it too is refused.
- `tests/`: what tests the type alone.

No code of the library outside a node's own files names the node, but for a generator: the edge
types list it and nodes may share its code. The shipped pipelines (`pipelines/`)
and the tests, which state pipelines, name any. Two nodes of one name are refused, whatever their types.

A node's code has `pub fn node() -> mr_core::Node`: its ports, knobs and, per
function, the facts it states; and its dynamic code (`mr_core::DynInstance`).

`scripts/check.py node NAME` checks the node alone as the whole run checks each (known
answers, the check against its reference, its scores printed and guarded): seconds, warm.

How one is added: [Adding a node](../../../docs/architecture/procedures/add-node.md).

## Arguments of a function's code

Scalar (`apis/scalar/mod.rs`): `fn NAME(instance, INDEX, ARGS, WRITES) -> E`: its choices first
where its code chooses by what its inputs offer; `&NodeInstance` (`&mut` if it writes state); INDEX
over a grid `px: [u32; 2], extent: [u32; 2]`, over items `i: u32, count: u32, area: [u32; 2]`,
once a run none; ARGS one per input it reads, in the order of its reads: `&E` for a read at its
own index (a field port read so gives its element), the carried value `&V` otherwise, `Option` of
either where the input need not be connected; a list's members (`Port::list`) are one argument, pairs
in their order ending in `()`: `(FIRST, (SECOND, ()))`; its first write of one value at its own index is
returned, WRITES one `&mut Vec<..>` per other write, in write order.
E.g. `vignette`: `vignetted(instance, px, size, c: &Rgb) -> Rgb` (a field read at its own index);
`edge_outline`: `outlined(instance, px, size, colours: &field::Value<Rgb>)` (read at any index).

WGSL (`apis/wgsl/mod.rs`): over a grid `fn $self.NAME(px: vec2<u32>, extent: vec2<u32>, ...)`,
over items `fn $self.NAME(i: u32, count: u32, area: vec2<u32>, ...)`, then one argument per
input read at its own index, in the order of its reads (its zero value when not connected);
once a run `fn $self.NAME()`. An input read at any index is not an argument:
`$any.PORT(k)` is its element at index `k` (the zero value past the end or when not
connected), `$count.PORT` the number of its elements (0 when not connected).
E.g. in `edge_outline`: `if i < $count.colour { c = $any.colour(i); }`.
