# The world

What its parts hold: [lights, media, textures](world-parts.md).

### G8 The world's input

- The world's input only provides information: it states what exists and selects nothing for a view
  (owner, 2026-12-09). Choosing what matters for a view is rendering, done by nodes in the pipeline.
  How its regions are loaded: below.
- Only what supplies an authoritative world can give a measure of completeness, and only where that
  world may be compared with another (owner, 2026-12-24).
- **◇** Which world feeds an input is chosen by whatever uses the renderer (its pipeline's code, the
  worker, a viewer, a command, a test); a world made inside is chosen as any node is, by the
  pipeline. There is no default world for an input: where several worlds could feed one and none is
  chosen, the input is refused, naming it and those worlds; where one could, it does.
- The world keeps the data of what it ideally looks like (the colours of its materials, its sky, its
  lights), itself or in an entity it owns; it is a shading node's contract to render that
  accurately. A world may hold whatever kinds of data it wants; where it lacks some, the nodes that
  need them cannot be supported, since nothing provides their inputs (owner, 2026-11-30).
- The world is one edge that contains the edges describing its parts, each of an edge type of its
  own: volume, meshes, materials and lighting. A pipeline has at most one world input, the world's
  changes arriving with it; a node states which parts it reads, as with any type's parts given on
  demand, and a part no node reads costs nothing. What the world uses of each part it states itself,
  by the rule of features; made inside, its node states it by its knobs, and each view that says
  nothing of a feature so used asks for it (as decided by the agent, not by the architect,
  2026-12-28).
- A world's storage follows the features the view requests and need do nothing that is not
  requested. It states what it supports, which meets or exceeds what the view requests.

### G22 Saving a world

- Saving a world is an operation in the contract of the world's storage: it gives out what the
  storage holds in a raw form, to memory or straight to a file in a format others can read. So what
  is saved is what that storage holds (owner, 2026-12-26). **◇** It leaves by an output node and
  the pipeline's code writes the file, so the renderer still changes no world. Materials and
  lights are saved by the world's other parts.

## Loading a world in parts

### G25, G26 Every world can be loaded in parts

- Every world can be loaded in parts while the renderer runs. This holds for every world edge,
  always, and is no mode and no kind of world (owner, 2026-12-26).
- What is asked for is that a region be part of the world: any region, not necessarily a chunk. The
  wish goes back along the world edge until something can provide the region, by generating or by
  retrieving it, and the region goes forward into the storage that lacks it. Where nothing can
  provide it, the answer that comes back is that the region failed (owner, 2026-12-26).
- A wish is any set of cuboid regions and, for each, which pieces of information about it are to be
  received. Regions whose sides are powers of two are only cheaper: whoever answers may handle them
  by faster code (owner, 2026-12-26).
  - **◇** A piece of information is a part the edge's type states, given on demand as any part is
    ([Edge types](edge-types.md)); the detail a world offers is such a part. A wish naming no part
    asks for all the edge holds.
  - **◇** No region is refused, widened or narrowed for its shape. Information the edge does not
    hold, or the source cannot give there, is marked as a region that failed is.
  - **◇** What has no place in space, materials and lighting, is part of no region: it comes whole,
    whichever regions are wanted.

### G27 The world edge carries both ways

- Whatever takes a world edge directly as its input, the storages foremost, coordinates through that
  edge. It carries both ways, also where it is serialized: one pipe (owner, 2026-12-26).
  - **◇** A wish is a subscription ([G36]) to regions, each with its priority. Its answers say what
    was given and what failed, as of the wish they answer. A storage providing to another on the
    edge answers it likewise, by what it holds.
  - Receivers of one edge each hold the union of what they want (owner, 2026-12-26). **◇** A region
    stays while one of them wants it; any other may go when space is needed.
  - **◇** Where nobody states a wish, everything is wanted, and this costs nothing.
  - **◇** A storage may provide a region to another storage on the same edge, only what was asked
    for. The source and the providers behind it are a chain, each passing on what it cannot give;
    they decide only how a region asked for is got.
  - **◇** A region that cannot be given is marked *cannot ever* or *not now*; the second is asked
    for again. Empty space is a region given, no failure. The mark reaches whoever stated the wish,
    never a technique.

### G30 Communicating, or a passive reader

- Whatever takes a world edge directly either implements some way of communicating over it or states
  that it is a passive reader. There is no default (owner, 2026-12-26).
  - **◇** One stating neither is refused before code is made, by name.
  - **◇** A passive reader decides nothing and provides nothing: it takes what arrives.

### G31 A strategy on each side

- Because both sides of the world edge talk, each may have a strategy of its own for how it does so:
  a loading algorithm can be smart, using inside knowledge of the world's storage (owner,
  2026-12-26).
  - **◇** A side states what it knows as optional hints in terms common to all: the unit it takes in
    cheapest, the room left, what a region costs to give, take or drop; never which node it is.
    So nothing is written per pair, and a strategy using the hints does better. A side stating none
    loses nothing but speed.
  - **◇** What is too much for one answer a side may ask for piece by piece: it states the size of a
    piece and names the regions it wants next, those it was given already and those it may hold cells
    of from before. A region wanted is given where its cells lie in one piece; of any other the
    answer says where the first lie. It brings every change to what is wanted or was given, and what
    is cleared where cells may be held, and says where the next cells lie or that none are left. The
    other side keeps nothing of who asks: the place reached is the asker's own.

### G32, G33 Who decides what is loaded

- The storage mechanism decides when to load and what, by its strategy. A user may override that
  strategy with one of their own, and the system must ensure that they can (owner, 2026-12-26).
- Whatever takes a world edge directly may implement any number of such strategies; which one it
  uses is a knob of that node (owner, 2026-12-26). **◇** Written in the common terms, one strategy
  serves every storage that takes strategies.
- A strategy is part of its storage. The storage offers a place where its behaviour is extended
  without changing the library: a pipeline's own strategy goes there from the pipeline's Rust (owner,
  2026-12-26).
  - **◇** A strategy is a further function of its storage whose body is supplied. No node stands for
    it: none a pipeline sees, wires or names, and none the system places.
  - **◇** The knob's values are the strategies the node states and those the pipeline's code gave
    that node, with parameters as an edge type's ways have them. The place is the one a type's ways
    stand in ([Splitting and serialization](splitting-and-serialization.md)), so a pipeline gives a
    generic node a way of its own likewise. What a strategy needs beside the storage's own inputs it
    states as optional inputs, shown as the node's own as its parameters are.

### G35 Strategy and loading beside the renderer

- The strategy and the loading are asynchronous wherever they can be. Where a storage and its
  strategy or the loading stand on different processors, careful code makes the crossing work well
  and allows no arbitrary exceptions. It is a hard problem (owner, 2026-12-26).
  - **◇** The picture waits for neither. A strategy reads none of its storage's state, so it runs at
    a pace of its own, as a function of any node may that reads none
    ([Timing](timing.md), everything asynchronous).
  - **◇** One rule holds for every storage, strategy and device. Only values cross, each saying
    which value of the edge it was made from. What one side reads of another is older than what is
    so, and is a request, never a fact about now. A storage's state changes only by its own update,
    from the edge's changes in their order.
  - **◇** So a region goes between two runs of its storage, never under a dispatch reading it, and
    every answer is the source's, at most an older one.
  - **◇** No order of arrival is a failure. A wish overtaken by a newer one of its maker counts for
    nothing; what it already brought is more than wanted. Cells of an answer that a newer change
    overtook are left out.

### G28 The heuristic from the view

- A heuristic informs the strategy, so that whoever writes one need not find out what matters: from
  the view it can be computed approximately, without rendering, what is visible and what affects the
  image (owner, 2026-12-26).
- The heuristic is given by a node or by the pipeline's code. That node is one like any other: it
  reads anything from its inputs, and requests another optional input where it needs one (owner,
  2026-12-26).
  - **◇** A storage knows no view: its strategy reads the heuristic and what the other side states,
    and asks for regions.
  - **◇** The node shipped counts an absent part as see-through. It takes in what lies towards the
    lights where shadows are requested, and a radius around what is visible where bounces are.

### G23, G29 Nothing waits for a region, and no technique is told

- **◇** Nothing waits for a region: it arrives in a later run, as an ordinary change of the world.
  What is made from a storage and not from the world edge follows that storage.
- Every technique is agnostic to whether it reads part of a world or all of it, and is never told
  that something is missing. What stands in the place of an absent part is decided by what supplies
  the world, written in the pipeline's Rust (owner, 2026-12-24). Worlds larger than memory may be
  queried and serialised by nodes and by the pipeline's code (owner, 2026-12-23). A pipeline's own
  supplier gives what changes and, to a reader made anew, all that is held now, as a shipped world's
  does.
- The renderer knows of no server: the parts of a world arrive as changes of the world input,
  wherever they come from (owner, 2026-12-26).
