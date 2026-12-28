# Edge types

### T1, T2 When a type is defined

A new edge type is defined when there is a **class of data structures an algorithm requires to work
at all**, and keeping it as that algorithm's own state would break the generic rules. Otherwise the
data structure stays the node's state.

**The types of nodes and edges are never complete.** More techniques will need more of both, and
scaling is expected to add them. Whatever is listed or built at any time is what has been needed so
far.

### T3–T5 Adding a type

- **◇** Adding a type of node or edge is ordinary work, not a change of architecture: it touches the
  new type and the nodes that use it, never the core or unrelated nodes.
- **◇** The core and the compiler hold no list of types. What they need to know of a type, it
  declares.
- **◇** If a new type cannot be handled by the existing general rules, the missing rule is added in
  general terms, speaking of declared properties and never of that type.

## What a type is

### T6, T7 A type is a set of functions

- Every edge type is a set of functions, each of one of three kinds. A synchronous function answers
  now and runs one call at a time, never in parallel; it may write its node's state. It runs once
  per run however many read it, all reading the finished result. A closure function is called once
  and gives a closure holding a non-mutable reference to its node; the caller uses the closure until
  its own scope ends, also in parallel, and does the writing. An asynchronous function is asked and
  answers at its own pace ([G36]). What one item is, the type says; how many there are, the output.
  There is no separate kind of "code" edge.
- An edge type is an interface, not one piece of data (owner, 2026-11-29). One node may give several
  outputs, of several types, from one state; what no edge uses is optimised out at compilation.
  **◇** Each API names a node's functions per output, so two of its types may name the same
  function.

- **◇** Its one declaration says all that its edges are, can and cannot do, so nothing of it is found
  only in the code driving them: its mode ([G12]); what is called over them, each function by its
  name, arguments, result, and whether it is called one at a time or gives a closure called at will;
  its stored form and other ways into a stream ([T23]); its splits ([T20]);
  its parts and its empty value; and what is said back over them ([G36]), or that nothing is. What a
  node calls or gives over an edge is held to that before any code is made.
- **◇** What follows from the declaration is never stated a second time. A value with a stored form
  or a way is sent; one of members is sent member by member; one of closures is not, since they run
  where their caller does and what crosses is their node's state; of any other the type says why
  not. The knobs an edge brings the node reading it are those of its type's ways and strategies of
  asking; any other is the node's own.

### T8–T10 One meaning, stated for every producer

- **◇** A type has one meaning. If a consumer would have to ask who produced a value, there are two
  types.
- **◇** A type is stated as what any future producer must provide, never as what today's one
  producer happens to do.
- A technique that moves the camera's rays gives out a camera edge, the first camera changed as its
  rays are. Whatever reads it is given that one, and no reader knows or asks which camera it
  receives (owner, 2026-12-26). **◇** Which camera a reader is given is the pipeline's wiring: no
  type states which one its hits were cast with, and nothing compares two.
- Screen fields are one generic type with the value type as a parameter; each value type makes a
  distinct type, and what is written once per type is written once for all of them.

### T11 Written once per type

- **◇** Carrying late, transfer between devices, gating and conversion are written once per type (or
  once for all types) and work on every edge carrying it.
- **◇** A type may state the form its values are written in: a function of one value per API,
  reading knobs needing recompilation that reach the writer, which leaves a value already in the
  form unchanged. The type states once, beside itself, that it has a form and its knobs, naming no
  API; the function's code for each API stands in an extension of that API, which to the rest of the
  code is part of the API, so shared code holds no API's language for it. A type stating a form that
  some API's extension lacks is refused, naming the type and the API (the owner, 2026-12-12). Every
  value of the type a node instance writes passes through it, on an output or to a reader fused with it, on
  every device; the system applies it knowing only that the type states one, and no node
  writing the type does it itself (derived from the colour form, 2026-12-11).
- An edge type lists no generators: how the values a check feeds are made is up to the checks, which
  may name a generator, a node like any other, under the node type it is of (the architect,
  2026-12-27, 2026-12-28). Which feed a type is said once, by the checks, in a file beside it that
  nothing of the library reads, for each part a reader may read its reference generator first. How a
  check uses them: [Q11].

## What crosses an edge

### T12, T13 Layouts and converters

- A node's state layout is private. A layout crosses an edge only where a type's function is stored,
  taken from the type's element declaration, or where the type offers an optional function giving a
  raw layout, which a consumer may use when it is present.
- The mechanisms below (optional functions chosen at compile time, cursors), with
  observing any edge, the cap on the pace of output and the judgements against a requested speed,
  and meshes, are all proven while the foundation is built, before scaling (owner, 2026-11-30).
- A converter is an ordinary node, of a node type that changes the form or the edge type of data and
  not its information; one that adds a choice is of another node type. It stands
  only where the pipeline puts it: the system inserts none ([G9]) (architect, 2026-12-27).

### T14 Optional functions, parts and identity

- **◇** A query that only makes a data structure faster is an optional function of its type, with a
  default; the consumer's code is chosen at compile time from what its input offers. It is not a
  type of its own.
- An edge type may state a capability function that not every provider gives. A consumer states that
  it requires it; bound to a provider without it, it is given the type's default, and where the type
  has none the pipeline is refused, naming both nodes and the function (owner, 2026-12-01;
  architect, 2026-12-27).
- What a type tells that some providers must do extra work to give is paid for only where a consumer
  uses it: the work and what carries it are removed at compilation from every pipeline that does not
  (owner, 2026-12-01).
- A type may state parts that providers give on demand; an edge's value holds the parts its readers
  state they read, traced back through the nodes that carry them; nothing else holds or computes
  them (proposal accepted by the owner, 2026-12-01).
  - **◇** An input node holds alike the parts its readers read: a value given it holding more parts
    of its type is taken without them, dropped where it enters by the fields its stored forms name,
    so a pipeline's code hands each pipeline the one value it holds, the view's number among its
    parts.
  - A port read with a part by one reader and without it by another gives one value, with the part;
    the reader that does not read it ignores it. Nothing is computed twice and no node is made twice
    for it (proposal accepted by the owner, 2026-12-01).
  - A part may name the parts of the same value it is computed from; asking it asks them too, on
    every edge that holds it, so whoever asks it gets a right one (accepted by the owner,
    2026-12-07).
  - **◇** A type may give, once, the parts that follow from what each of its values holds; such a
    part is computed only where a reader reads it, and a node whose values differ states them itself
    (2026-12-24).
  - **◇** A type may hold its parts as members, each a value of its own with its own stored form: a
    node reading a part is given that member alone, and a member no node reads is neither fed,
    stored nor bound (derived from the world as one edge, 2026-12-08).
  - **◇** A part may itself have parts, by the same rule: a member may be a type with parts given on
    demand or with members of its own, read as `PORT.PART.PART`, to any depth (derived from the
    world as one edge, 2026-12-08).
  - **◇** An edge may join a whole and the type of one of its members, either way, and then carries
    that member alone. It is valid only where one member alone is of that type, and a member the
    giver lacks is refused.
- What crosses an edge has an identity: which data it refers to (owner, 2026-12-24). It is a line of
  descent: the most recent place, going backwards, where the data was split into copies, what that
  was split from in turn, and so on back to where it entered.
  - The world and the view have no identity, nor has anything else too coarse for another edge type
    to own it. A type of named members has none, its members have, and a member may hold members
    itself.
  - Two walks over one storage give the same data. Two storages of one world are two copies of it:
    nothing guarantees them the same.
  - **◇** Which inputs the data of an output comes from is stated once: by the node type where every
    node has the output and those inputs, else by the node ([Q8]); an output of a type with
    one input needs no statement.
  - **◇** An output passes identity on where a function writing it reads one of the inputs its data
    is of and does not itself write state; else its node begins a new one, the same for all its
    outputs that do. So a walk keeping a table and still asking its storage passes identity on, and
    one keeping its own copy begins one.
  - What is shown where different identities meet in a node: [Validity and
    failure](validity-and-failure.md).

### T15 Cursors and instance buffers

- **◇** A function may hand back a position (a cursor) that the caller keeps and passes in again
  without looking inside, so walks through hierarchies do not restart at the top.
- The placements of repeated meshes are an edge type of their own, an instance buffer (owner,
  2026-12-23). **◇** It places copies of one mesh; several meshes are several pairs of mesh and
  buffer. It is an optional input of the techniques that support it and needs no feature; without it
  a mesh stands once, in place. The two-level form (one search tree per mesh, placed per copy) is
  the same input: the list of copies.

### T16 A first taxonomy

**◇ A first taxonomy,** incomplete by nature:

| Family | Types | What defines the family |
|---|---|---|
| Sources | camera, the world and its changes, instance buffer | Enters the system from outside |
| Volumes | voxel volume | Answers questions about space |
| Primitive sets | faces, triangles | Things to enumerate, then draw or trace |
| Queries | ray query | Asked along a ray, answers with a hit |
| Screen fields | hit, tile set, colour | Values laid over the screen |

How a type splits its data and turns it into a stream: [Splitting and
serialization](splitting-and-serialization.md).
