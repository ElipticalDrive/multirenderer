# Adding a program

**When.** A structure no program builds. One that differs from a shipped program by a component, a
place, a knob or a world is a setting of that program. A program is shipped where it shows what the
library is for; every other structure is a graph kept as source, in `graphs/`.

**Steps.**

1. `scripts/new_component.py NAME --like programs/PATTERN` copies a shipped program, marked.
2. Its leading comment says what it is and what is lossy in it. Components are named as the values
   of their node types' enums in `mr_parts::parts`, and each input and output has a name.
3. Write it as the converter does:
   `cargo run --profile verify -- program NAME crates/mr-parts/programs`.
4. Look at it: `cargo run --profile verify -- run NAME --world=WORLD image=file:NAME.ppm`.

A graph kept as source is the same file under `graphs/`; instead of step 3,
`multirenderer graphs index` writes the index ([Graphs kept as source](../../overview/graphs.md)).

**Ends when** `scripts/check.py changed BASE` passes: `programs` builds it, runs it, and finds no
other of its structure. For a graph the test file is `graphs`.

**Never.** An entry point. A score of its picture: components are scored, programs are not. The name
of a program in the library's code.

**Cost.** `other_lines_per`.
