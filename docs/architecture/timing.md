# Timing

### G11 Everything is asynchronous as far as possible

Edges may run in both directions and form cycles. An edge that says nothing has the mode its type
states as default ([G12]). A synchronous one may say another run than the same: the one before
(late), or the round before (iterated).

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

- Every edge type states its default mode, synchronous or asynchronous, and whether it supports the
  other (owner, 2026-12-26). **◇** It is stated once, in the type's own declaration; no node type
  and no input states a mode.
- A world is asynchronous only ([G36]). A ray's query, being very small, is synchronous, as is
  whatever else is very small (owner, 2026-12-26). **◇** So are hits, cameras, light and whatever
  else is read with others of the same view, which support nothing else. Volumes, faces, triangles
  and whatever else may take long to rebuild are synchronous by default and support both.
- **◇** An edge in a pipeline that says nothing has its type's default. A pipeline may say the other
  mode where the type supports it; where it does not, the edge is refused before code is made, by
  name. The library checks that a type claiming to support asynchronous edges has what they need, an
  empty value and a stored form ([G14]).
- **◇** A synchronous edge carries the value its writer makes in the same run of the section; a
  late or an iterated edge is a synchronous one of another run or round.
- **◇** A value is stored where it crosses between sections and nowhere else; within a section the
  ends are fused. Over an asynchronous edge a value may be shown runs after it was made: its writer
  works at a pace of its own and its reader never waits. A slow writer on a synchronous edge holds
  its reader up: that is the price of the default, and the pipeline's to change.
- *Iterated*: see work that creates work ([N9]).

### G14 Late edges

- *Late*: the edge carries the value its output held at the end of the run before; in the first run,
  and in the first run after the extent of its value's own grid changes (a grid of another size
  cannot be carried), the input takes the empty value of its type (no items, a grid of empty
  elements) (owner, 2026-11-30), or, where the input states another input it starts as, that one's
  value of the same run (owner, 2026-12-24). The same statement gives an input fed by an iterated
  edge its first round's value ([Nodes](nodes.md)). A value with no grid extent of its own is
  carried across any change of size. Inputs such as the world and the view are set from outside the
  pipeline and never change during a run, so they are read as they are at every point, late or not
  (owner, 2026-12-02). The view's number (which of the view's values this one is, counted from the
  first) belongs to the view and is fed with it from outside; no node keeps a count of its own for
  it (owner, 2026-12-07).
  - The late value of a closure is the closure over its node's state as it stood at the end of the
    run before; the system keeps that state, paying a copy only where the state is written before
    the caller runs (owner, 2026-11-30).
  - The empty value of a type of closures is stated by the edge type, as code per API: the empty
    query misses every ray, and the empty volume holds no cell. A type that states none, or has
    neither it nor a stored form, cannot be carried late or asynchronously (owner, 2026-11-30).
    **◇** That is a type mismatch, not a gap.

### G15, G16 Asynchronous edges

- *Asynchronous*: an edge whose arrival is not known at compile time relative to its reader's runs
  (any writer at a pace of its own). Any input takes one whose type supports it ([G12]). The node
  sees nothing different in the input itself; **◇** it reads the value in whichever of its runs it
  arrived. The nondeterminism this brings is fundamental to what is nondeterministic by nature, and
  accepted.

### G17 The producer of an asynchronous edge

- The producer is the section of the pipeline joined to the edge's source by edges that are not
  asynchronous. A node producing data for an asynchronous edge never makes its reader wait; how it
  manages that is the node's business. When it runs, and what becomes of a value its reader has not
  taken, G18 says; what outlives a change of the pipeline, [G37]. Values reach a reader oldest
  first. A value of a type of changes reaches it in one run at most, and a run in which none arrived
  holds the empty one (owner, 2026-11-30). Of a whole state, a run in which none arrived holds the
  last that did (owner, 2026-12-26), as an output does ([G11]), so a reader keeping nothing of its
  own loses nothing by its writer being slower. Every reader of a value in one section reads the
  same one in a run. A producer that fails fails the pipeline with its failure (owner, 2026-11-30).
- Where values wait for a reader, each carries something that identifies it, so that a reader can
  tell a value held from a new one and counts none twice (owner, 2026-12-26). **◇** It is a number
  the edge gives, rising by one with each value and never a time of the clock, the same for every
  type. A value held keeps its number. An input may state that it reads the number beside the
  value; one that does not pays nothing.
- Before the first value arrived a reader holds the empty one, so a pipeline's first picture may hold
  no world yet (owner, 2026-12-26). **◇** A pipeline is settled when, its inputs left as they are, no
  section has anything new to make and every region of a world that is wanted was given or is marked
  as one that cannot ever be ([G27]). A region not given now is still on its way: a pipeline whose
  source never answers does not settle, and whoever waits for it bounds the wait.

### G18 When a section runs, and what a slow reader misses

- A section runs when someone wants its next value: a reader with room for it, or the pipeline asking
  for an output. A reader has room while fewer values wait for it than its edge allows. With nobody
  wanting the next value there is no work, which is no waiting (owner, 2026-12-26).
- What is asked for over the way back of an edge ([G27]) is wanted from the moment its source
  receives the wish: the source sends it then, without waiting for it to be needed (owner,
  2026-12-26). **◇** Hearing a wish does not make its maker run, so two sections joined both ways do
  not drive each other. A wish heard again sends nothing twice, and a newer one replaces the older.
- How many values may wait is a knob of the edge: the use of memory is the user's to control (owner,
  2026-11-30). By default it is one: a reader has room once it took the last.
- **◇** A section none of whose functions must run though nothing it reads changed has a next value
  only once something it reads is new. Until then it does not run, and its readers hold its last.
  A node waiting for the call it asked for ([N1]) runs when that is due or something it reads is
  new, not because a reader has room (architect, 2026-12-28).
- A slow reader never holds a section up: of several readers, one wanting is enough (owner,
  2026-12-26).
- What a slow reader has not taken is kept by the kind of value. Of a type of changes the values add
  up, and none is ever lost. Of a whole state, once as many wait as the edge allows, the newest
  replaces the oldest; the number replaced is counted and shown, never silent (owner, 2026-12-26).
  With the knob unbounded none is replaced, at the cost of memory.
- The rule holds for every section alike and names none: the main section runs for every picture
  because the pipeline asks for every picture (owner, 2026-12-26).
- A section reading itself over an asynchronous edge takes each value in its next run, as over a
  late edge but without the reset on a change of size (owner, 2026-11-30).
- Cycles made only of asynchronous edges exist without waiting on themselves for ever (owner,
  2026-11-30).
  - **◇** That follows from the rule. No section on a cycle waits for a value, since a run in which
    none arrived holds the last or the empty one, so the first to run starts the cycle. It then goes
    on at its own pace, each section wanted by the next, whatever a slower reader outside it takes.
    Where each already has its next value waiting, nobody on the cycle wants one and it stands,
    until a reader outside takes a value and wants the next.
