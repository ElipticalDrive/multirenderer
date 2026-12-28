# Adding a pipeline

**When.** A pipeline that no pipeline's code in the tree builds. One that differs from a shipped
pipeline by a node, a place, a knob or a world is a setting of that pipeline. A pipeline is shipped
where it shows what the library is for; every other pipeline worth keeping is kept as source, in
`graphs/`.

**Steps.**

1. `scripts/new_node.py NAME --like pipelines/PATTERN` copies a shipped pipeline, marked.
2. Its leading comment says what it is and what is lossy in it. Nodes are named as the values
   of their node types' enums in `mr_parts::parts`, and each input and output has a name.
3. It holds its world, a node of the type `world_source`, and the day it is shown at, one of
   `lights_of_day`.
4. Write it as the converter does:
   `cargo run --profile verify -- pipeline NAME crates/mr-parts/pipelines`.
5. Look at it: `cargo run --profile verify -- run NAME image=file:NAME.ppm`.

A pipeline kept as source and not shipped is the same file under `graphs/`; instead of step 4,
`multirenderer graphs index` writes the index ([Graphs kept as source](../../overview/graphs.md)).

**Ends when** `scripts/check.py changed BASE` passes: `pipelines` builds it, runs it, and finds no
other of its pipeline. For one kept under `graphs/` the test file is `graphs`.

**Never.** An entry point. A score of its picture: nodes are scored, pipelines are not. The name
of a pipeline in the library's code.

**Cost.** `other_lines_per`.
