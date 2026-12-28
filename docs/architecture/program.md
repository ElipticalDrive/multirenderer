# The program and its structure

### R1–R4 A renderer is set up by a program

- A renderer is set up by a program: plain Rust calling the library through a formal API. It creates
  objects (parts, values, units) and gives each references to the objects it reads or contains, so
  the system sees the structure as the code describes it (owner, 2026-12-21).
- The Rust program is the primary way to describe a whole pipeline. A graph is no concept of the
  architecture or of the APIs (owner, 2026-12-24).
- The API is the description, not a graph format. Being Rust, the program is never limited by what a
  graph can say, and problems such as worlds larger than memory are solved in it as in any Rust
  program (owner, 2026-12-21). Graph files and graph text are retired (owner, 2026-12-21).
- A program may be written by hand or generated (owner, 2026-12-21).
- A program needs no shape: no renderer function with fixed steps (owner, 2026-12-21; why: [P1]).
  **◇** The library names no such step: a camera, an image and rays are types and parts that some
  programs use.

### R5, R6 The host, and who is in charge

- A hard-compiled program of the system runs on the CPU of each machine in the topology and manages
  the renderer there: setting programs up and running them, compiling, swapping built code, logging
  failures (owner, 2026-12-21).
- What calls the renderer is in charge. The system may place work inside a unit it is given, never
  beyond it (owner, 2026-12-21; on moving work: [Topology and devices](topology.md)).

### R7, R8 What a program may define, and what one program stands for

- A program may define components of its own: the structure takes a component the program defines, a
  value of the form the library's components have, which the host adds to the library it compiles
  with; it meets the same checks as a library component (owner, 2026-12-22).
- A program may define a node type of its own, as a struct in its Rust, and use its nodes like any
  other (owner, 2026-12-24). **◇** Such a type may come without a reference; its nodes are then
  shown as unchecked, never as correct.
- **◇** Rust the system cannot see into (streaming from disk, talking to a server) stands among the
  parts as such a node, an opaque part, joined to them by edges like any other: it is scheduled but
  not looked into, so it is neither fused nor checked part by part, and can stand on no other
  device.
- One program, with its own knobs at given values, stands for one structure (owner, 2026-12-26). A
  program states a knob while it builds, declared as a node's is, and gets its value there: how many
  times a loop runs, for one. **◇** Set to another value, by name as any setting is, it has the
  program build its structure anew in the running process, the program itself not compiled again; the
  new one takes over as another does ([C15]), what it leaves untouched keeping its state ([G37]). A
  value outside its range is refused.
- Which component a node runs and where it runs are named settings given to the program (on a
  command line, `share=light_rays walk.place=gpu`), not another program (owner, 2026-12-23). **◇**
  Two programs build the same structure when they hold the same nodes, by name and node type, joined
  by the same edges; **◇** an edge's marks (late, asynchronous, not fused) say when and how its
  value travels, so they belong to the edge, and two programs differing in marks are two structures.
  The component of a node, its unit, its knobs' values and the fields of an input node are not part
  of the structure, nor is which of its node type's inputs the chosen component reads: an input
  nothing reads costs nothing. A node more or less, another node type or another edge is another
  structure: another program's, or the same one's with its own knobs at other values.
- **◇** A program may rebuild parts of its structure between values, as a knob needing recompilation
  does; a decision inside the making of one value belongs to a part.

### X2 Open: how the API exposes data types

To be discussed (owner, 2026-12-21).

## The renderer, its worker and the viewer

### R9 A renderer holds no entry point

- A renderer's code holds no entry point. It holds a struct of one fixed name, which a separate Rust
  project linking the renderer instantiates; so renderers are loaded and unloaded without
  recompiling anything (owner, 2026-12-22). **◇** The struct implements a trait of the library that
  builds the structure from its fields; the project linking it is a small host made for each
  renderer, and unloading the renderer ends its process.

### R10 The viewer and its workers

- The viewer (the GUI) does the work facing the user. One or more background worker processes,
  running persistently, are responsible for the renderers linked into them and manage their state; a
  worker is the go-between for its renderer's inputs and outputs. So renderers can be run in
  containers, and running statistics are collected per process (owner, 2026-12-22). **◇** A worker
  is the hard-compiled program of the system for the renderers it links. **◇** The statistics of a
  process tell the renderer's own time apart from the transfers.

### R11, R12 Swapping a renderer

- A hot swap swaps processes, not a renderer's pieces: a new renderer process is started and given
  the old one's connections (owner, 2026-12-22). No internal state and no GPU memory passes from one
  to the other, their layouts may differ; what passes are the connections by which inputs and
  outputs travel, such as the stream to the viewer's display widget, the incoming view data and file
  handles. Only those that the contracts of both workers with the viewer state pass over; those of
  the old worker that the new one cannot receive are deleted, and those the new one needs that the
  old one lacks are created (owner, 2026-12-22).
- A swap is warm, mostly hot: the new worker renders a few values of its outputs before it is
  swapped in, so the output shows no large hitch (owner, 2026-12-22).
- **◇** The contract between the viewer and a worker is the program's declared boundary (its input
  and output nodes and their edge types); there is no second schema of it.

## The structure

### G1–G5 Wiring

- Any output of a type may be bound to any input accepting that type. The user adds nodes and wires
  them freely; nothing is dropped, rewritten or filled in behind their back.
- An input takes one edge. A node reading several values of one type declares a list input: each
  member is an input of its own, taking one edge with its own timing, and the node's code decides
  what it does with them, a list in the structure's order ([Q8]). A node of its own may merge
  several edges into one (owner, 2026-12-25).
- Every place rays are cast (primary, discovery, shadow, bounce, mesh shadows, later others) chooses
  its own method and data structure, independently or shared.
- Alternative mechanisms for one job are components that fit the same node. Several ways of
  implementing a technique are all built: as knobs where the difference lies at the level of the
  technique, generic down to the level of the node; a node grown unwieldy is split into nodes
  (owner, 2026-11-29).
- Starting points are Rust programs: the shipped renderers are programs (owner, 2026-12-21). There
  are no presets, bases or kinds of pipeline known to the code.
