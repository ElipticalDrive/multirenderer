# Adding a world

**When.** A scene that shows or strains something no world does. A shape differing in a number is a
setting of the world that has it.

**Steps.**

1. `scripts/new_component.py NAME --like worlds/PATTERN` copies a world's directory, renamed and
   marked.
2. State its settings, its cells (`Seeded`), its colours, its lights and sky, and what more it has
   (textures, media, transparency); it uses the features that these bring, and says so nowhere else.
3. Its tests: its changes alike by seed (`the_whole_then_a_few_cells_alike_by_seed`), and what makes
   it the scene it is.
4. Look at it: `multirenderer run spine --world=NAME image=file:NAME.ppm`.

**Ends when** `scripts/check.py changed BASE` passes: `worlds` feeds it twice and runs a program in
it, `units` runs its own tests.

**Never.** A world named by a renderer, or chosen by one. A default world.

**Cost.** `other_out_per` and `other_lines_per`.
