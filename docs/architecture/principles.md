# Principles

Why the project exists, what it weighs, and what every design is held against.

## Vision

### V1–V6 What the project is

A research project, and a toolkit for building and testing ultra-high-performance renderers of voxel
worlds. It explores in two directions at once:

- **breadth**: the range of algorithms. Basically any technique under the sun, in time, including
  ones that will not be the fastest;
- **depth**: how fast each of them renders.

Performance means speed and the quality reached at that speed. The point is understanding how
techniques behave, not picking a winner: a slow technique or a negative result is still a useful
result.

### V7–V9 Scope

**In scope.** Voxel worlds plus meshes: very large, mostly static worlds, with fair amounts of mesh
animation. Renderers that are lossy or cut corners, that have no meshes or no lighting, that are not
real-time, or that need the disk or the network because their data exceeds memory.

Worlds larger than memory are in scope (owner, 2026-12-13): a world need not be held whole by the
renderer or by any one machine. How its parts arrive: [Loading a world in parts](world.md).

**Out of scope.** Other scene representations as the world (splats, signed distance fields, neural
fields).

### V10–V12 Platforms

**Platforms.** Intel and AMD CPUs, NVIDIA and AMD GPUs, Windows and Linux, X11 and Wayland. Intel
integrated graphics through the standard APIs, with no Intel-specific work. Code is not hostile to
other instruction sets or platforms without a technical reason.

### V13 Longer range

**Longer range.** The architecture must not rule these out:

- use as a rendering library behind a simple interface (secondary: fine if it never happens);
- a model that learns the user's own machine, exploring it for as long as the user allows, stoppable
  and schedulable, and picking pipelines from what it learned;
- every pipeline compiled on the user's machine (the compiler ships with the product), a common
  subset shipped precompiled, and a user-started mode that spends as long as it needs on the best
  build;
- one node's work split over several devices.

## Values

### A1 Exploration

The space of techniques is the subject. Nothing is left out because it is expected to lose.

### A2, A3 Creative freedom

What is wired to what is the user's business. Powerful tools are preferred to safeguards: state what
a choice costs, and let it run.

### A4 Generality

The next thousand techniques arrive without special cases. Components are generic as structures are:
what several of them share is written once and drawn on, never copied from one into the next (owner,
2026-12-04).

### A5 Speed

Half the point, and pursued by general means.

### A6, A7 No opinion on hardware

The user controls the use of system resources. Defaults may be chosen; arbitrary thresholds are
never built into rules.

### A8, A9 Nothing silent

No substituting a different pipeline from the one asked for; what is left out is named; failures are
shown.

### A10 Correctness is tested

Never guessed or judged in advance.

### A11, A12 Correct first, then fast

Everything is built correctly before anything is optimised, and optimisation goes to what future
additions will share (owner, 2026-11-29).

### A13 Learning by trying

Live tools, immediate feedback, views that show how a renderer runs.

### A14 No limits built in for later

The architecture is settled properly before it is built on.

### A15, A16 Reuse without redundancy

Redundancy is the same algorithm written again to accommodate a combination of features. The same
algorithm once per device, API or mechanism, or in versions that differ in something essential
(precision, layout, a trade-off), is not redundant.

## Philosophy

### P1 A renderer is a structure of parts, built by a Rust program, and nothing else

The program is ordinary Rust (see [The program](program.md)). There is no fixed list of stages, no
set of blessed shapes and no required step: some pipelines never have a step another has, because
they blur the lines (owner, 2026-12-21). Any valid structure from the inputs to the outputs is a
pipeline, and every renderer fits it.

### P2 Pipeline structures are fully generic

Something is not generic only when the owner says so, for that case.

### P3 Generic rules always win

No special cases and no code written for a pair of components, fusion included: with a thousand
techniques to come, that cannot be kept up.

### P4 A node never knows or cares what lies outside it

### P5 Boundaries are abstract

The lines between nodes exist in the description. They need not exist in the compiled program, as
long as it behaves identically with respect to the whole system's inputs and outputs. Fusion is the
use of that freedom.

### P6 Composition costs nothing while a pipeline runs

Work done before it runs is fine.

### P7 A feature costs only the pipelines that use it

### P8 Algorithms keep their advantage

An algorithm must be able to exploit the data structures it is fast with, under all of the above.
This does not conflict with [P4]: a node asks nothing of its neighbour except that it supply a
specific interface, which is the whole point of typing.

### P9 The structure is pure until compilation

It keeps its logical purity under the strict rules of this document up to compilation, the only
place where the rules may be bent, and only as long as correctness is guaranteed (owner,
2026-11-29).
