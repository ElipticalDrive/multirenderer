One directory per component, named by the component (lower snake case), holding a `mod.rs`
and the component's other files. No code of the library outside the directory names the
component; the shipped programs (`programs/`) and the tests, which state structures, do.

`mod.rs` has `pub fn component() -> mr_core::Component`: the component's ports, knobs and, per
function, the facts it states; and its dynamic form (`mr_core::DynNode`).

`scripts/check.py one NAME` checks the component alone as the whole run checks each (known
answers, the check against its reference, its scores printed and guarded): seconds, warm.

How one is added: [Adding a component](../../../docs/architecture/procedures/add-component.md).

## Arguments of a function's code

Scalar (`apis/scalar/mod.rs`): `fn NAME(node, INDEX, ARGS, WRITES) -> E`: its choices first
where its code chooses by what its inputs offer; `&Node` (`&mut` if it writes state); INDEX
over a grid `px: [u32; 2], extent: [u32; 2]`, over items `i: u32, count: u32, area: [u32; 2]`,
once a frame none; ARGS one per input it reads, in the order of its reads: `&E` for a read at its
own index (a field port read so gives its element), the carried value `&V` otherwise, `Option` of
either where the input need not be connected; a list's members (`Port::list`) are one argument, pairs
in their order ending in `()`: `(FIRST, (SECOND, ()))`; its first write of one value at its own index is
returned, WRITES one `&mut Vec<..>` per other write, in write order.
E.g. `vignette`: `vignetted(node, px, size, c: &Rgb) -> Rgb` (a field read at its own index);
`edge_outline`: `outlined(node, px, size, colours: &field::Value<Rgb>)` (read at any index).

WGSL (`apis/wgsl/mod.rs`): over a grid `fn $self.NAME(px: vec2<u32>, extent: vec2<u32>, ...)`,
over items `fn $self.NAME(i: u32, count: u32, area: vec2<u32>, ...)`, then one argument per
input read at its own index, in the order of its reads (its zero value when not connected);
once a frame `fn $self.NAME()`. An input read at any index is not an argument:
`$any.PORT(k)` is its element at index `k` (the zero value past the end or when not
connected), `$count.PORT` the number of its elements (0 when not connected).
E.g. in `edge_outline`: `if i < $count.colour { c = $any.colour(i); }`.
