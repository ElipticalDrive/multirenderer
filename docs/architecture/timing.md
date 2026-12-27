# Timing

### G11 Everything is asynchronous as far as possible

Edges may run in both directions and form cycles. An edge that says nothing is asynchronous; what
an edge can say is that it is synchronous, and then in which run: the same, the one before (late),
or the round before (iterated).

- Everything is made asynchronous as far as possible, so that nothing is aware of timing except the
  things that actually use it, and everything timing-critical assumes nothing of the timing of
  anything outside itself (owner, 2026-12-21). No step is shared by the whole system, and no part is
  given the role of providing a clock (owner, 2026-12-21).
- Data that should arrive associated, and can be guaranteed to, is marked and compiled so: several
  pieces of information are assigned to one group, everything in it synchronous with respect to each
  other and asynchronous with respect to everything else (owner, 2026-12-21). **◇** A group is a
  type whose members travel together. Where its members are made by different sections, one joining
  section assembles it, and that is the only place that waits.
  - Outputs in no group together are asynchronous to each other: "Ungrouped = async" (owner,
    2026-12-22). Each section making outputs is made at its own pace; the owner groups the outputs
    that must arrive together. An output made by another section, with nothing new, holds the last
    value that arrived, the empty value of its type before the first (owner, 2026-12-23).
  - A type may state that its values are changes: a section running less often than they arrive then
    receives every one, in order, and not only the last (owner, 2026-12-23).
  - Long work can be interrupted to handle a call, so that each section defines how it deals with
    work longer than the period of its updates (owner, 2026-12-23). **◇** The interruption is
    cooperative: Rust cannot stop running code safely from outside, nor a GPU a dispatch, so the
    section asks, at points of its own choosing, whether a newer value waits, and goes on, starts
    anew or takes it in. A section that says nothing finishes its work first and pays nothing.
  - Reading a joined value asks no alignment of the reader: "The joining is about providing an
    output with guaranteed alignment. It is safe for everything to read from it at whatever time
    asynchronously if they don't need that guarantee to be honored. This is the way I see the view.
    It's a node that just provides a joined output that many read but few actually require the
    joinedness" (owner, 2026-12-23). So an input node joins no sections by being read: every section
    reading it reads the value the caller set; only a reader requiring the alignment (a group, the
    joined read) is held together with it (a guarantee is paid for only by who
    requires it).
- Readers wait as little as possible: only where a reader actually needs a value it does not have.
  Several sections may share a process, where only one has execution at a time (owner, 2026-12-21).
  **◇** The runtime is the scheduler: a section runs by the rule of pace ([G18]), on the cores its
  unit owns. Rust's async serves the waiting kinds of work (network, disk, a device
  finishing); a section's own code is an ordinary function.
- A chain whose sections provably run in lockstep (each reader waiting for exactly the value its
  writer makes from the same inputs) is collapsed by the compiler into one synchronous block, fused
  by the rules of fusion, so asynchrony in the description costs nothing where it is not used (◇,
  agreed by the owner 2026-12-21). Sections may be merged wherever one compiled output can hold them
  and stays correct; a merge that can lose something is a compile-time option (owner, 2026-12-23).
- **◇** A function of a node runs apart from the node's other functions, in another section and
  where its code is on another processor, where and only where it declares that it reads an output
  of its own node asynchronously and neither reads nor writes the node's state. What it reads of
  the node it reads as a value the node gives, by an edge's rules: an input of the node declared as
  bound to that output, the edge made by the compiler. Every other function stays with its node,
  and the node stays one node. Within one section a node is on one processor, so sections holding
  functions of one node on different processors are never merged, and a merge asked for that is
  so not done is told with that reason.
- **◇** A deterministic schedule is a run option: the same inputs give the same order, for tests and
  for finding faults. Checks compare values matched by what they were made from; that they hold may
  be shown empirically (owner, 2026-12-21).

### G12, G13 Synchronous and iterated edges

- Every edge is asynchronous where it can be. An edge that cannot be is marked so, and what a
  program's code may change on an edge is to make it synchronous (owner, 2026-12-26).
- **◇** A synchronous edge carries the value its writer makes in the same run of the section; a
  late or an iterated edge is a synchronous one of another run or round.
- **◇** The mark is derived by the compiler from what states the reason, and shown on the edge
  with it. No program writes it, and none is refused for lacking it. An edge cannot be
  asynchronous where:
  - its type has no empty value or no stored form ([G14]);
  - its input is one its node type states to be of one run with other inputs of the node: the
    group of [G11], said where the joinedness is required. Such inputs are fed by synchronous
    edges;
  - its two ends are in one section by other edges and it closes no cycle there: it decouples
    nothing, and would show its reader the value of another run than its neighbours read.
- **◇** So what was made from one view stays together wherever a node says it needs it so, and
  only there. A value is stored where it crosses between sections and nowhere else; within a
  section the ends are fused as before. Where nothing requires a value to be of the same run it
  may be shown runs after it was made: its writer works at a pace of its own and its reader never
  waits, and a program that does not want that on an edge makes it synchronous.
- **◇** A cycle all of whose edges cannot be asynchronous is refused, as one within a run is.
- *Iterated*: see work that creates work ([N9]).

### G14 Late edges

- *Late*: the edge carries the value its output held at the end of the run before; in the first run,
  and in the first run after the extent of its value's own grid changes (a grid of another size
  cannot be carried), the input takes the empty value of its type (no items, a grid of empty
  elements) (owner, 2026-11-30), or, where the input states another input it starts as, that one's
  value of the same run, as a history begins with the present colour (owner, 2026-12-24). The same
  statement gives an input fed by an iterated edge its first round's value ([Nodes](nodes.md)). A
  value with no grid extent of its own (an open function, a set of items, an input value) is carried
  across any change of size. Inputs such as the world and the view are set from outside the
  structure and never change during a run, so they are read as they are at every point, late or not
  (owner, 2026-12-02). The view's number (which of the view's values this one is, counted from the
  first) belongs to the view and is fed with it from outside; no node keeps a count of its own for
  it (owner, 2026-12-07).
  - The late value of an open function is the function over its node's state as it stood at the end
    of the run before; the system keeps that state, paying a copy only where the state is written
    before the caller runs (owner, 2026-11-30).
  - The empty value of an open type is stated by the edge type, as code per API (a query: every ray
    misses; a volume: no cell). A type that states none, or has neither it nor a stored form, cannot
    be carried late or asynchronously (owner, 2026-11-30). **◇** Marked late it is a type mismatch,
    not a gap; unmarked it is synchronous by its type ([G12]).

### G15, G16 Asynchronous edges

- *Asynchronous*: an edge whose arrival is not known at compile time relative to its reader's
  runs (loading from disk or the network, a slow rebuild, any writer at a pace of its own). Any
  input takes one (owner, 2026-12-26). The node sees nothing different in the input itself;
  **◇** it reads the value in whichever of its runs it arrived. The nondeterminism this brings is
  fundamental to nondeterministic features such as networking and disk access, and accepted.
  - **◇** No input declares that it takes an asynchronous edge. An input states only what it
    requires: to be of one run with others ([G12]).

### G17 The producer of an asynchronous edge, and what a section keeps

- The producer is the section of the structure joined to the edge's source by edges that are not
  asynchronous. It runs under control of its own, as a program on a thread of its own, so its reader
  never waits for it. When it runs, and what becomes of a value its reader has not taken, G18 says.
  Values reach a reader oldest first. A value of a type of changes reaches it in one run at most,
  and a run in which none arrived holds the empty one (owner, 2026-11-30). **◇** Of a whole state,
  a run in which none arrived holds the last that did, as an output does ([G11]), so a reader
  keeping nothing of its own loses nothing by its writer being slower. Every reader of a value in
  one section reads the same one in a run. A producer that fails fails the program with its
  failure (owner, 2026-11-30).
- Every section, the main one or any other, keeps its state when a switch of a feature (see
  [Features](features.md)) changes its nodes, except state made from what the switch changed. Its
  values still waiting to be read are lost only where they were made from what changed (owner,
  2026-12-26).
- **◇** State belongs to its node, and a waiting value to the edge it waits on. Where a switch
  makes two sections of one, one of two, or moves a node into another, the state goes with its
  node and the value is read over its edge, by the same rule.
- State is made from something however far back that lies, in its own section or in another it
  reads (owner, 2026-12-25), late edges included: a history of a colour whose lighting was
  switched off starts over, a loaded world stays. A history that starts over begins with the
  present colour, so there is neither a ghost of the old picture nor a dip to black (owner,
  2026-12-24).
- When a node is swapped for another component, what it held in memory is dropped with it: its own
  state and what was made from it start over, by the rule above; the loaded world and the state of
  nodes not made from it stay (owner, 2026-12-24).
- What a node keeps on disk outlives the swap. It carries a label: the data it was made from, the
  component and settings that made it, and its stored form. It has a size limit the user sets and a
  command that clears it, like the builds on disk (owner, 2026-12-24).
- It is written by the storage's operation that saves a world ([The world's input](world.md)), its
  input held in the same run as the data it is labelled by. The section may wait for the read, the
  picture never (owner, 2026-12-26).
- It is read again only where it was made from the data asked for now; otherwise it is left alone
  and made anew (owner, 2026-12-24). Any component whose stored form is the same edge type may read
  what another left, a lossy maker's included: whoever chooses that is responsible for it (owner,
  2026-12-26).

### G18 When a section runs, and what a slow reader misses

- A section runs when someone wants its next value: a reader with room for it, or the program asking
  for an output. A reader has room while fewer values wait for it than its edge allows. With nobody
  wanting the next value there is no work, which is no waiting (owner, 2026-12-26).
- How many values may wait is a knob of the edge: the use of memory is the user's to control (owner,
  2026-11-30). By default it is one: a reader has room once it took the last.
- **◇** A section whose functions are all pure has a next value only once something it reads is
  new. Until then it does not run, and its readers hold its last.
- A slow reader never holds a section up: of several readers, one wanting is enough (owner,
  2026-12-26).
- What a slow reader has not taken is kept by the kind of value. Of a type of changes the values add
  up, and none is ever lost. Of a whole state, once as many wait as the edge allows, the newest
  replaces the oldest; the number replaced is counted and shown, never silent (owner, 2026-12-26).
  With the knob unbounded none is replaced, at the cost of memory.
- The rule holds for every section alike and names none: the main section runs for every picture
  because the program asks for every picture (owner, 2026-12-26).
- A section reading itself over an asynchronous edge takes each value in its next run, as over a
  late edge but without the reset on a change of size (owner, 2026-11-30).
- Cycles made only of asynchronous edges exist without waiting on themselves for ever (owner,
  2026-11-30).
  - **◇** That follows from the rule. No section on a cycle waits for a value, since a run in which
    none arrived holds the last or the empty one, so the first to run starts the cycle. It then goes
    on at its own pace, each section wanted by the next, whatever a slower reader outside it takes.
    Where each already has its next value waiting, nobody on the cycle wants one and it stands,
    until a reader outside takes a value and wants the next.
