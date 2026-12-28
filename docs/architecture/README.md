# The constitution

For what the project is, with pictures, begin with the [overview](../overview/README.md).

This directory is the constitution of the library: the rules by which anyone, person or agent,
edits it. It prescribes what the library is to be; plans, progress, measurements and the
differences of today's code live elsewhere. It is the one source: nothing restates it and nothing
is generated from it.

## Layers

A statement lives in exactly one of them.

| Layer | Says | Home |
|---|---|---|
| Principles | why | [Principles](principles.md) |
| Rules | what must hold | the numbered sections of the other files |
| Contract | per kind of thing, who is bound by a section and what holds them to it | the tables `crates/*/tests/contract.rs`, printed by `scripts/contract.py KIND` |
| Procedures and costs | how a thing is added, changed or removed, the check that ends it, and what it costs | a page each, [Procedures](procedures/README.md) their index; the costs are measured by `scripts/cost.py` |

**Order of authority.** Principles over rules over contract over procedures. A promise of the
contract cites a section by its number and never restates it; a procedure names the check that
holds a section and never states it. A cost that grows is a warning, never an error (owner,
2026-12-26).

## How to read it

- It is prose in numbered sections. A number (`G17`) stands on a section, is never changed and
  never used again. `scripts/spec.py G17` prints the section; text cites it as `[G17]`, a contract
  table as `rule("G17", ..)`.
- Lines marked **◇** are the agent's: they hold as the others do, and the owner may overrule them
  at any time. Unmarked lines are the owner's statements, put into other words (dated where the
  date is known).
- Each statement is made once, in the section it belongs to.
- Who changes it, and how: [Keeping to this document](keeping-to-this-document.md).
- `scripts/check.py spec` holds its form: a number heads one section, every number cited anywhere
  in the tree exists, every file stands below with its numbers, no retired word of the
  [Vocabulary](vocabulary.md) stands, and each procedure has its parts and stands in its index;
  `scripts/check.py layout`, that no file grows past 2500 words.

## Files and their sections

| File | Holds | Sections |
|---|---|---|
| [Principles](principles.md) | why: the vision, the values, and the philosophy every design is held against | A1–A16, P1–P9, V1–V13 |
| [Vocabulary](vocabulary.md) | what each term means, and the words retired | O2–O13, O15–O24 |
| [The pipeline's code and its pipeline](pipeline.md) | the Rust program that builds and runs the pipeline, its host and workers, and how nodes are wired | G1–G5, R1–R12, X2 |
| [The boundary](boundary.md) | input and output nodes, the view, and the one form colour leaves the renderer in | G6, G9–G10, G19, G34 |
| [Post-processing](post-processing.md) | the post effects the builder inserts before the output they refine | G7 |
| [The world](world.md) | the world as one edge, and how its regions are loaded while the renderer runs | G8, G22–G23, G25–G33, G35 |
| [What the world holds](world-parts.md) | the world's lights, what a point sees of them, its media and its textures | F9, G20–G21, G24 |
| [Timing](timing.md) | when an edge's value arrives: sections, groups, late and asynchronous edges | G11–G18 |
| [Asking and answering](asking.md) | how what an asynchronous edge carries is asked for and handed over | G36 |
| [Keeping state](keeping-state.md) | what a section keeps when the pipeline changes, and what outlives it on disk | G37 |
| [Edge types](edge-types.md) | data types on edges: what a type declares, what crosses, parts, identity | T1–T16 |
| [Splitting and serialization](splitting-and-serialization.md) | how a type splits its data, and turns it into a stream and back | T20–T23 |
| [Nodes](nodes.md) | what a node, a knob and a function state; scatters; work that creates work | N1–N12, O1 |
| [Topology, devices and APIs](topology.md) | machines, units, devices and APIs | D1–D15, D20–D24, X3 |
| [Control, compilation and speed](compilation.md) | control, compile-time options, fusion, builds, and what speed demands | C1, C3–C18, S1–S7 |
| [Correctness and ideal-ness](correctness.md) | the scale outputs are judged on, and what holds a pipeline, none being judged by another | Q1–Q6, Q16–Q21 |
| [Node types and references](references.md) | what a node type is, the references its nodes are held against, and corner cases | Q7–Q10, Q14–Q15 |
| [Checking a node](node-checks.md) | generators, rounding bounds, settling, regions and settings | Q11–Q13 |
| [Validity and failure](validity-and-failure.md) | refusals before code is made, failures while running | L1–L8 |
| [Gates and isolation](gates-and-isolation.md) | gates, what they simulate, and what stays isolated | I1–I6 |
| [Features](features.md) | properties of the picture: supported, requested, never paid for unused | F1–F8 |
| [The editor](the-editor.md) | what the editor is to the architecture | E1–E5, E7–E11 |
| [Keeping to this document](keeping-to-this-document.md) | who changes a rule and how; the binding tests | K1–K3, K5–K6 |
