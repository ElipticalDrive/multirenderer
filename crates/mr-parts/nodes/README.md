One directory per node type, named by the type (lower snake case):

- `contract.rs`: `mr_core::node_type!`, what the type is, and what its nodes share; code they
  share may also lie in a file beside it. The nodes of the type alone name it.
- its nodes, each one file, `NAME.rs`, or a directory, `NAME/mod.rs`, where it has several. Where
  it lies says what it is: a technique in the type's directory itself, a reference in
  `references/`, a generator in `generators/`, a probe in `probes/`.
- beside each node's code, `NAME.json`: what it does in one sentence (`does`), the reference it is
  compared with (`reference`, a path; `null`: untested), and the other facts `build/layout.json`
  lists. What it says is said nowhere in the code: a declaration stating it too is refused.
- `tests/`: its test procedures, each a Rust program testing any node given to it, `pub fn test(of:
  &Tested, name: &str)`, with a JSON beside it (`does`, `judges`, `gate`). Each node's JSON names one
  (`procedure`), of its own type, which calls the shared ones it wants. Then the unit tests of a
  node, `NAME.rs` by its name, and of what the nodes share, by the file's: the file tested names them
  (`#[cfg(test)] #[path = "tests/NAME.rs"] mod tests;`), and holds no test itself. Any other file tests the
  type alone, linked with the library as another crate is (`mr_testing` is at hand).

At the root of `nodes/` lie the test procedures any type's may call: `known_answers`, `truth`, `generator`,
`against_reference`. A node is tested by none for where it lies: what every node of a type must pass
its type's procedure calls. The build writes a test per node, `nodes::NAME`, red alone where the node fails.

No code of the library outside a node's own files names the node, but for a generator: the edge
types list it and nodes may share its code. The shipped pipelines (`pipelines/`)
and the tests, which state pipelines, name any. Two nodes of one name are refused, whatever their types.

A node's code has `pub fn node() -> mr_core::Node`, its ports and knobs, and its functions, methods
of its node instance under `#[mr_macros::functions]`, which reads from each signature what the function
reads, gives and writes, and writes the code calling it alone.

`scripts/check.py node NAME` checks the node alone as the whole run checks each (known
answers, the check against its reference, its scores printed and guarded): seconds, warm.

How one is added: [Adding a node](../../../docs/architecture/procedures/add-node.md).

## A function in Rust

```rust
#[function(gives = Out::ROLE)]
pub fn NAME(&self, choices: C, extent: [u32; 2], ROLE: .., ROLE: ..) -> ..
```

- Each parameter is an input, by its role's name: `&V` its finished value, read anywhere; `impl TRAIT`
  (or a type parameter), by value, what is asked through its edge type's functions: of a field the value at
  the caller's own cell (`impl field::Each<E>`, `ROLE.own()`), of a camera, a volume or a query its
  calls. `Option` of either where the input need not be connected.
  An input read only with a feature is an `Option`; no function is told which features are on.
- `ROLE: impl IntoIterator<Item = impl TRAIT>`: an input of several values, its members in
  their order, none where nothing is connected.
- First, in this order and only where wanted: `choices`, where its code chooses by what its inputs offer
  (its node instance implementing `mr_core::Chooses`); `held: O`, the parts its output's values hold (its
  node instance implementing `mr_core::HoldsParts`), in built code a constant set; `extent`, the size of the
  grid it gives.
- `timer: &mr_core::Timer`, among its inputs, asks for calls after a time or at an interval: of a function
  with `&mut self` alone, which then has no code but in Rust and runs whenever it is due.
- It gives one of two forms: a closure, `impl Fn([u32; 2]) -> E`, called per cell in any order, its
  output saying the grid (`.sized(..)`); or a finished value, of an edge type called over its edges
  the node's own type implementing the trait.
- `&self` writes nothing; `&mut self` may write the node instance, and may then give nothing
  (`#[function]`). `afresh`: it makes the state from its inputs alone, and is not run again while they
  stand. `chooses = Samplings { .. }`: it chooses the samplings of a run. `truth_of = Out::ROLE`: it gives
  the truth of that output.
- `pub`: its code is built together with that of its neighbours. A signature without a body is a function
  with code in WGSL alone. A method marked `#[state]` is one of
  `mr_core::DynInstance`'s, saying what the state is.

What has no such form yet (a function over items, a scatter, a work list, two outputs of one function)
states its `mr_core::FnDecl` and its `DynInstance::call` itself, its code taking its arguments so:

## Arguments of a function's code

Scalar (`apis/scalar/mod.rs`): `fn NAME(instance, INDEX, ARGS, WRITES) -> E`: its choices first
where its code chooses by what its inputs offer; `&NodeInstance` (`&mut` if it writes state); INDEX
over a grid `px: [u32; 2], extent: [u32; 2]`, over items `i: u32, count: u32, area: [u32; 2]`,
once a run none; ARGS one per input it reads, in the order of its reads: `&E` for a read at its
own index (a field port read so gives its element), the carried value `&V` otherwise, `Option` of
either where the input need not be connected; a list's members (`Port::list`) are one argument, pairs
in their order ending in `()`: `(FIRST, (SECOND, ()))`; its first write of one value at its own index is
returned, WRITES one `&mut Vec<..>` per other write, in write order.

WGSL (`apis/wgsl/mod.rs`): over a grid `fn $self.NAME(px: vec2<u32>, extent: vec2<u32>, ...)`,
over items `fn $self.NAME(i: u32, count: u32, area: vec2<u32>, ...)`, then one argument per
input read at its own index, in the order of its reads (its zero value when not connected);
once a run `fn $self.NAME()`. An input read at any index is not an argument:
`$any.PORT(k)` is its element at index `k` (the zero value past the end or when not
connected), `$count.PORT` the number of its elements (0 when not connected).
E.g. in `edge_outline`: `if i < $count.colour { c = $any.colour(i); }`.
