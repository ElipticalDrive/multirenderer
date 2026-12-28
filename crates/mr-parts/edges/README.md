One directory per edge type, named by the type (lower snake case), holding a `mod.rs`. Only
the type itself and the nodes using it name it.

`mod.rs` defines the carried value (an `Arc` of a trait object for a type of open functions; a
stored form for a grid or a set of items), its port, and `pub fn edge_type() -> crate::EdgeType`,
which declares it: `crate::EdgeType::of(port)`, with `.grid_of::<Sample>()` for each element of its
own that a field carries. The build finds it by its directory, and the library lists it whether or
not a node carries it. What a type offers beyond its port is a field of that declaration. Its
`observers` are the ways its values can be shown as an image; one may also state an element's colour in
the language of an API that makes pictures on a window's device (`Observer::code`), which shows the
same without reading the values back.

Beside it lies what checks it, which the checks alone find and no code of the library names:
`fed.rs`, which nodes feed the type where a check reads it (`pub fn fed()`); `known.rs`, what the
known answers of the nodes giving it share; `planted.rs`, nodes made up for its tests; `linked.rs`, its tests
linked with the library as another crate is.

A stored form may state the type's own measure of difference between two elements
(`Stored::measure`, for an element type `Element::MEASURE`): the kinds it tells apart (a wrong
cell, rounding steps of a float) by which checks score techniques against references. Without
one, elements are compared for equality only.

A stored form says what makes a value well formed (`Stored::checks`, for an element type
`Element::CHECKS`, by default that every float of its fields is finite): each a
`mr_core::DataCheck`, saying what is wrong and where, or none (`Some(&[])`) where any words are a
value; a type not saying is refused. A value is held to them once as it enters a pipeline, and once
as it arrives from another machine, so a check is to be light.
A reader states on its input what it goes on with where one finds something (`Port::goes_on`: a
warning), or that it needs no such look and why (`Port::leaves_out`: left out by every reader, the
check is not computed); where it says nothing, it cannot go on and the pipeline fails, naming it. What a world may
well lack (a list holding nothing) is a check the type offers and only a reader naming it asks.
A type of members may hold two of them against each other (`Port::meets`, each a `mr_core::Meets`):
asked once where a pipeline's input nodes hold both, whoever reads them, and always a warning.

A stored form may name fields (`Stored::fields`): the numbers a one-element value is given by in
text, as an input node's value in a pipeline (`s.input("TYPE").field("x", 1)`) or on the command line. An
edge type may also offer `viewpoints`: how a fly window steers
its values as an eye and a point looked at.

An edge type may state regions of its values (`mr_core::Region`: a name and a test of a value,
such as `camera::BETWEEN`), which techniques accept and generators stay inside (`Port::within`);
and its contract's test (a breach code per value, `mr_core::Breach`), which a reference of the source type (`mr_core::Meaning::Reference`, a node taking what
the sources give) runs to check them.

A query that only makes a pipeline faster is an optional function of its type
(`mr_core::TypeFn`, stated on its ports by `Port::type_fn`, such as `voxel_volume::EMPTY`): a
default that is always right. A provider offers it (`Port::offers`); a reader has code with it and
code without (`Port::chooses`, chosen at compile time from what its input offers) or requires it
(`Port::requires`: the provider's own, else the default; refused where the type has none). `show`
says per edge which came.

A type whose values can be worked on in pieces states how, once (`mr_core::Split`, on its port by
`Port::splits`): how a value divides among the members of a work group, how the pieces join back,
and how far a piece reads into its neighbours. It may state several ways, each a `Split` of a
name of its own (`Split::NAME`) and one more `Port::splits` in the type's directory: a `split`
in a pipeline names one (`.by("NAME")`), and the first stated is the type's default. The generic
parts `split` and `join` then work on it, as does splitting a node across devices; a type stating
none is not split.

A type whose receivers say something back over its edges names the type of that (`Port::back`).
Each node taking it then states on that input how it has its part in it: `.passive()`, or
`.strategies([..])` with its strategies, each a `Choice`; one stating neither is refused by name.
What a node says over such an edge is an output of that type (`Port::says`, naming its port
there), and what the other side says an optional input (`Port::hears`); a source says and hears by the
same two, naming its output. No pipeline wires them: the compiler does, only where every receiver
with strategies says something (`mr_core::asking`). A pipeline's supplier hears it by
`Supplier::wanted` and says its side by `Supplier::told`.

A type of changes whose receivers say what they want offers how a world's values of it are given in
parts (`EdgeType::parting`): the feeder takes that supplier where less than all is wanted, and gives
a world whole where the type offers none. The world's is `the_world/parted.rs`.

A type whose values can be written as a raw stream and read back states how: each way a
`mr_core::Way` (a name, `write`, `read`, its knobs, what it loses, what it makes of missing
pieces) and one more `Port::streams` in the type's directory, nothing elsewhere. A type with a
stored form has the way `stored` without stating it. The generic node instances `write` and `read` then
work on it, the ways the modes of their knob `way` and the ways' knobs their own. A pipeline gives one of these
nodes a way of its own by `.choice(mr_core::way::<Mine>())`; the checks of its host hold it to what it
says it loses, as the library's are held.
