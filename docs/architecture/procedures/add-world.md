# Adding a world

**When.** A scene that shows or strains something no world does. A shape differing in a number is a
setting of the world that has it.

**Steps.**

1. `scripts/new_node.py NAME --like PATTERN` copies the node making a world (of the node type
   `world_source`), renamed and marked.
2. State its settings, its cells (`Seeded`), its colours, its lights and sky, and what more it has
   (textures, media, transparency); it uses the features that these bring, and says so nowhere else.
   Which settings are the node's knobs is `OWN`.
3. Its tests: its changes alike by seed (`the_whole_then_a_few_cells_alike_by_seed`), and what makes
   it the scene it is.
4. Look at it: `multirenderer run spine world=NAME image=file:NAME.ppm`.

**Ends when** `scripts/check.py changed BASE` passes: `node NAME` runs the node, `worlds` runs a
pipeline in it, `units` runs its own tests.

**Never.** A default world for an input. The day in a world: `lights_of_day` shows its lights at it.

**Cost.** `other_out_per` and `other_lines_per`.
