One directory per node type, named by the type (lower snake case):

- `contract.rs`: `mr_core::node_type!`, what the type is, and what its nodes share; code they
  share may also lie in a file beside it. The nodes of the type alone name it. It only describes: the
  typed methods a pipeline wires a node by are written from it elsewhere (`src/placed.rs`).
- its nodes, each one file, `NAME.rs`, or a directory, `NAME/mod.rs`, where it has several. Where
  it lies says what it is: a technique in the type's directory itself, a reference in
  `references/`, a generator in `generators/`, a probe in `probes/`, which the checks alone are built with.
- beside each node's code, `NAME.json`: what it does in one sentence (`does`), the reference it is
  compared with (`reference`, a path; `null`: untested), and the other facts `build/layout.json`
  lists. What it says is said nowhere in the code: a declaration stating it too is refused.
- beside a node's code, found there by the checks alone and named by nothing of the library, of a node
  that is a directory: `known.rs`, its known answers (`pub fn answers()`), which a reference has; `own_cases.rs`,
  the cases it is checked by beyond what its inputs' types are fed (`pub fn cases()`).
- `tests/`: its test procedures, each a Rust program testing any node given to it, `pub fn test(of:
  &Tested, name: &str)`, with a JSON beside it (`does`, `judges`, `gate`). Each node's JSON names one
  (`procedure`), of its own type, which calls the shared ones it wants. Then the unit tests of a
  node, `NAME.rs` by its name, and of what the nodes share, by the file's: the file tested names them
  (`#[cfg(test)] #[path = "tests/NAME.rs"] mod tests;`), and holds no test itself. Any other file tests the
  type alone, linked with the library as another crate is (`mr_testing` is at hand).

At the root of `nodes/` lie the test procedures any type's may call: `known_answers`, `truth`, `generator`,
`against_reference`. A node is tested by none for where it lies: what every node of a type must pass
its type's procedure calls. The build writes a test per node, `nodes::NAME`, red alone where the node fails.

No code of the library outside a node's own files names the node, but for a generator, whose
code nodes may share; what checks an edge type names those feeding it (`fed.rs`). The shipped pipelines (`pipelines/`)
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
- Over the items of a set it gives a closure of an item, `impl Fn(usize, &mut SINK, ..) -> E`, the set
  asked as `ROLE: impl Items<T>` (`ROLE.own()` gives item `i`, `ROLE.count()` how many there are). It is
  handed a sink for each output it does not return, `gives = (Out::ROLE, ..)` naming the one returned
  first, if any, then the sinks', in their order. The sink says how what is put comes together:
  `Nearest<E>`, `Unique<E>` and `Combined<E>` (as `E` states) over the grid the output's port states
  (`.sized(..)`), `Emitted<T>` in a set. Items that are work ending when fed back: the port says so
  (`.work()`).
- `&self` writes nothing; `&mut self` may write the node instance, and may then give nothing
  (`#[function]`). `afresh`: it makes the state from its inputs alone, and is not run again while they
  stand; with `&self`, it reads nothing of what `&mut self` writes there. `chooses = Samplings { .. }`: it chooses the samplings of a run. `truth_of = Out::ROLE`: it gives
  the truth of that output.
- `pub`: its code is built together with that of its neighbours. A signature without a body is a function
  with code in WGSL alone. A method marked `#[state]` is one of
  `mr_core::DynInstance`'s, saying what the state is.

A node that keeps something, as a storage of a world does, is written of the same two forms:

```rust
#[function]
fn update(&mut self, changes: &V) { .. }
#[function(gives = Out::ROLE)]
pub fn NAME(&self) -> T { .. }
```

- One function takes what arrived into the state. It runs before those that read the state, once for
  each value however many outputs are read and whichever they are, and not where no change came; so
  no other function takes changes in, and none asks whether that was done.
- What the others give owns the data it reads and holds nothing of the node instance: a finished value,
  or a type answering what is called over the edge (`T`), which holds an `Arc` of each buffer
  its lookups read. Several are read at once while the state takes in what comes next.
- So the state writes a buffer through `Arc::make_mut` (`changes_volume/kept.rs`: `Buffer`): in
  place, or copied where a value given before still holds it, that buffer whole and no other.

## Arguments of a function's code in WGSL

Whole in `apis/wgsl/mod.rs`. Over a grid `fn $self.NAME(px: vec2<u32>, extent: vec2<u32>, ...)`,
then one argument per input read at its own index, in the order of its reads (its zero value when not
connected). Over items `fn $self.NAME(ROLE: T, ...)`: each such input by its role, the set as its
item; `$call.index`, `$call.count` and `$call.extent` are the item's index, how many there are and the
extent of the grid scattered into first; `$scatter.PORT(index, distance, value)` and `$emit.PORT(value)`
put where Rust puts into a sink. Once a run `fn $self.NAME()`. An input read at any index is not an argument:
`$any.PORT(k)` is its element at index `k` (the zero value past the end or when not
connected), `$count.PORT` the number of its elements (0 when not connected).
E.g. in `edge_outline`: `if i < $count.colour { c = $any.colour(i); }`.
