# The world

What its parts hold: [lights, media, textures](world-parts.md).

### G8 The world's input

- The world's input only provides information: it states what exists and selects nothing for a view
  (owner, 2026-12-09). Choosing what matters for a view (which lights reach a pixel, how much
  detail) is rendering, done by components in the structure. How its regions are loaded: below.
- Only what supplies an authoritative world can give a measure of completeness, and only where that
  world may be compared with another (owner, 2026-12-24).
- **◇** Which world feeds an input is chosen by the program around the structure (the editor, a
  command, a test), never by the structure. There is no default world: where several worlds could
  feed an input and none is chosen, the input is refused, naming it and those worlds; where one
  could, it does.
- The world keeps the data of what it ideally looks like (the colours of its materials, its sky, its
  lights), itself or in an entity it owns; it is a shading node's contract to render that
  accurately. A world may hold whatever kinds of data it wants; where it lacks some, the nodes that
  need them cannot be supported, since nothing provides their inputs (owner, 2026-11-30).
- The world is one edge, its value in three parts: geometry, materials and lighting (owner,
  2026-12-07). A structure has one world input, the world's changes arriving with it; a node states
  which parts it reads, as with any type's parts given on demand, and a part no node reads costs
  nothing. What the world uses of each part it states itself, by the rule of features.

### G22 Saving a world

- Saving a world is an operation in the contract of the world's storage: it gives out what the
  storage holds in a raw form, to memory or straight to a file in a format others can read. So what
  is saved is what that storage holds (owner, 2026-12-26). **◇** It leaves by an output node and the
  program writes the file, so the renderer still changes no world. Materials and lights are saved by
  the world's other parts.

## Loading a world in parts

### G25, G26 Every world can be loaded in parts

- Every world can be loaded in parts while the renderer runs. This holds for every world edge,
  always, and is no mode and no kind of world (owner, 2026-12-26).
- What is asked for is that a region be part of the world: any region, not necessarily a chunk. The
  wish goes back along the world edge until something can provide the region, by generating or by
  retrieving it, and the region goes forward into the storage that lacks it. Where nothing can
  provide it, the answer that comes back is that the region failed (owner, 2026-12-26).

### G27 The world edge carries both ways

- Whatever takes a world edge directly as its input, the storages foremost, coordinates through that
  edge. It carries both ways, also where it is serialized: one pipe (owner, 2026-12-26).
  - **◇** What travels is a state, never a single message: back, the regions wanted, each with its
    detail and its priority; between the storages, what each of them holds. The newest state counts.
  - **◇** A region stays while it is wanted; any other may go when space is needed.
  - **◇** Where nobody states a wish, everything is wanted, and this costs nothing.
  - **◇** A storage may provide a region to another storage on the same edge, only at the detail
    asked for. The source and the providers behind it (memory, disk, a generator, a server) are a
    chain, each passing on what it cannot give; they decide only how a region asked for is got.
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
    cheapest, the room left, what a region costs to give, take or drop; never which component it is.
    So nothing is written per pair, and a strategy using the hints does better. A side stating none
    loses nothing but speed.

### G32, G33 Who decides what is loaded

- The storage mechanism decides when to load and what, by its strategy. A user may override that
  strategy with one of their own, and the system must ensure that they can (owner, 2026-12-26).
- Whatever takes a world edge directly may implement any number of such strategies; which one it
  uses is a knob of that node (owner, 2026-12-26). **◇** The knob's values are the strategies the
  node states, with parameters as an edge type's ways have them ([Edge types](edge-types.md),
  Serialization). Where it takes one of the program's own, that is given there as any choice of a
  component is, without rewriting the storage; written in the common terms, one strategy serves
  every storage that takes strategies.

### G28 The heuristic from the view

- A heuristic informs the strategy, so that whoever writes one need not find out what matters: from
  the view it can be computed approximately, without rendering, what is visible and what affects the
  image (owner, 2026-12-26).
  - **◇** The heuristic is given by a replaceable node over the view and the world, or by the
    program. A storage knows no view: its strategy reads the heuristic and what the other side
    states, and asks for regions.
  - **◇** That node counts an absent part as see-through. It takes in what lies towards the lights
    where shadows are requested, and a radius around what is visible where bounces are.

### G23, G29 Nothing waits for a region, and no technique is told

- **◇** Nothing waits for a region: it arrives in a later run, as an ordinary change of the world.
  What is made from a storage and not from the world edge follows that storage.
- Every technique is agnostic to whether it reads part of a world or all of it, and is never told
  that something is missing. What stands in the place of an absent part is decided by what supplies
  the world, written in the program's Rust (owner, 2026-12-24). Worlds larger than memory may be
  queried and serialised by nodes and by the program's code (owner, 2026-12-23). A program's own
  supplier gives what changes and, to a reader made anew, all that is held now, as a shipped world's
  does.
- The renderer knows of no server: the parts of a world arrive as changes of the world input,
  wherever they come from (owner, 2026-12-26).
