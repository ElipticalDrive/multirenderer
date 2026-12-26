# Adding an edge type

**When.** A value that no edge type carries. A list or a grid of a new element is still a new type,
declared in a few lines through `crate::list` or `grid_of`.

**Steps.**

1. Write `crates/mr-parts/edges/NAME/mod.rs` by hand, after the [README
   there](../../../crates/mr-parts/edges/README.md): the value, its category (a name of its own and
   one sentence), its port, `edge_type()`; for a stored type its words, fields and, per API, its
   declaration. `edges/tiles` is a small one to read.
2. A component that gives it, of [a node type](add-node-type.md) with its reference, unless an input
   node gives it: a generator stands in no structure, so without a giver no structure can hold the
   type's readers. Then one that reads it, alike.
3. A generator, `edges/NAME/generators/GENERATOR/mod.rs`, of the node type that gives it, stating
   `("is", "generator")`; list it in the element's `GENERATORS` (or `Port::generators`). The first
   listed gives picked cases, ties and ends among them; random ones come after. One in no list is
   refused by name, unless it states why none lists it (`unlisted`). The module
   `generators` at the end of `mod.rs` includes what the build found.
4. State what else the type offers where a use asks for it: a measure of difference, an observer, a
   split, a stream, optional functions.
5. `scripts/check.py component NAME` for each component that reads or gives it.

**Ends when** `scripts/check.py changed BASE` passes. For an edge type it runs the walks over every
type: `contract`, `categories`, `measures`, `declarations`, `streams` and the others its contract
names.

**Never.** A type listed anywhere but in its own directory. A component that knows what stands at
the other end of the edge.

**Cost.** `other_out_per` and `other_lines_per`.
