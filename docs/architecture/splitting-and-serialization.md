# Splitting and serialization

What an [edge type](edge-types.md) states of dividing its data and of sending it.

### T20, T21 A type splits its own data

- An edge type controls the algorithms that split its data (owner, 2026-12-23) and may have several
  (owner, 2026-12-24): splitting pipelines of its own, to provide more specialised units of work, as
  well as ways of executing on split types (owner, 2026-12-21). A type still exists as a unit of the
  library, at a lower level than before (owner, 2026-12-21).
- A group of CPUs may stand in the place of one, a work group: the code running on its members is
  the same, and its input's type becomes the group type. An element of the system splits work going
  in and joins it coming out, converting between the bundled and the unbundled forms (owner,
  2026-12-21).
- Whatever defines a type also defines its split. The split type is a type of its own, not the type
  that was split: splitting gives a bundle of values of the split type, and the bundle is joined
  back by the opposite of the function that split it, which the bundle carries with it and which the
  user may override (owner, 2026-12-22).
- A node over a grid with no input in pieces may stand on a work group too: its own grid's size
  gives the pieces, by the split its output's type states, the same rule as for a node with an input
  in pieces. Where that type states no split, it is refused, naming the type (owner, 2026-12-23).
- A grid written by a scatter on a work group is written whole by each member and joined by the
  scatter's own combine, where that combine does not depend on the order of what lands; an ordered
  one is refused, naming it (owner, 2026-12-23).
- **◇** Rounds, the members of a work group and the devices a node is split across share that join:
  one join per combine, through the stored form, whatever the grids come from; of a nearest-wins
  scatter by the keys each hands, of equally near values the earlier round's and, of the shares of
  one round, the lowest item's, however they are dealt out. A grid whose extent is read in pieces
  is refused by name (each member must size the same grid).
- **◇** Splitting and joining are generic parts over any type that states its split; a node is
  split across devices ([D13]) where its pipeline says so ([D24]).
- Open: which split a node over a grid with no input in pieces takes where its output's type states
  several.

### T22 What a split type states

- **◇** A split type states, beside splitting and joining, how far a piece reads into its
  neighbours, and which piece answers a query that crosses pieces and what happens when the answer
  lies in another. A world larger than memory is this case: its pieces and the queries crossing them
  are the world type's own split's, and a part that is absent is answered for by what supplies the
  world ([Loading a world in parts](world.md)).

### T23 Serialization

- An edge type provides its own ways of turning its data into a raw stream and back, the handling of
  missing pieces included, since it alone knows the data. There may be any number of ways, chosen by
  a knob whose values are the set of them; a way may have parameters, which are knobs too (owner,
  2026-12-26).
- A generic node takes any edge whose type provides a way, calls it, and shows that way's knobs as
  its own (owner, 2026-12-26). **◇** The node still knows nothing outside itself: it relies on the
  type's interface alone, as a split does.
- **◇** A stream is bytes, so the pipeline names the type to read back. The stream begins with its
  type, its way and the way's parameters; one beginning with others than those asked for is a
  failure.
- **◇** The one stored form by which values cross devices stays. It is the way every stored type has
  without stating more, and the one a gate uses ([Gates](gates-and-isolation.md)).
