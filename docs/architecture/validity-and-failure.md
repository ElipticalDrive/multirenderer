# Validity and failure

### L1–L3 A valid pipeline

- A **valid pipeline** passes every check made from its source code to the moment it runs, and
  meets the other requirements: every input demanding a value is given one of the correct type, and
  none of the reasons for refusal listed below applies. Whether it produces the intended image does
  not count. Every valid pipeline must execute.
- **◇** A refusal because the system has not built something yet is therefore a gap in the system,
  listed and lifted; it is never a property of the pipeline (`NotBuilt`).
- Not every input of a node need be connected: some are optional, and some are alternative
  interfaces.
- A node that cannot support a connection makes the pipeline invalid, with the reason shown.
- A connection may be invalid for a technical reason. The refusal says plainly that the action is
  invalid and states the technical reason; no message misleads about why (owner, 2026-12-01).

### L4 What makes a pipeline invalid

- Late edges whose closures call each other in a cycle are a self-reference error: each call around
  the cycle asks for a value further back, without end. It is an error of its own kind
  (`SelfReference`), not a type mismatch (`TypeMismatch`; owner, 2026-12-01).
- **◇** A pipeline is invalid by what its node instances, edges and units declare and by nothing else:
  mismatched types (`TypeMismatch`), a needed input missing (`MissingInput`), no implementation for a
  node instance's devices and API (`Unfit`), a cycle with no timing to break it (`Cycle`), a statement of a
  function that its place in the pipeline cannot keep ([Node instances](node instances.md)); the core states every
  kind in one place (`Why`). Each refusal names the
  place and the reason. A node cannot refuse a named partner, a pairing, a position or a count.
- A pipeline naming a generator as one of its nodes is invalid, by the generator's meaning alone
  (`Generator`): the refusal names the node and says it belongs outside the pipeline, feeding an
  input node (owner, 2026-12-08).
- **◇** A group made only of input nodes, read asynchronously, is refused by name; to be built when
  a pipeline needs it.

### L7 Inputs given different copies are shown

- Inputs of one node expected to be of the same data ([Edge types](edge-types.md), its identity) but
  given different copies of it, or one holding more than another, are shown as information when the
  pipeline is built (owner, 2026-12-24). It is no warning and never a refusal: the node works on
  what it is given and handles nothing itself. Having several storages of one world shows nothing by
  itself.
  - **◇** The line names the node, its two inputs, where their lines of descent part, and the
    features one side lacks. The command line and the editor both show it.
  - **◇** Two inputs are of the same data where each line of either is a line of the other, or that
    line gone on: what is made from a storage agrees with the storage and with the changes the
    storage was made from.

### L8 A failed part is a failed renderer

- Where a part of a renderer fails, the renderer has failed. The system does not rescue the part:
  its duty is to say usefully what happened (owner, 2026-12-26). **◇** A machine's fallback
  ([Topology and devices](topology.md)) is no rescue: the pipeline names it beforehand, and the
  system never chooses one.

### L5, L6 Failure is defined behaviour

- Failure is defined behaviour: a build that errors, a device limit or a crash is shown, and the
  pipeline around the renderer lives on.
- A refusal while running does not make a valid pipeline invalid. What handles the data gives a
  warning where the pipeline can continue, and an error where it cannot. Either is shown with the
  node and the reason, and reads the same from every API. A node may so refuse an input outside the
  region it states.
- After an error a pipeline stays stopped until it is restarted: its state is as at the first run,
  the values given at its inputs stay, and nothing is compiled, unless what it stood on is gone
  (architect, 2026-12-26). A machine lost in a run is such an error where it names no fallback;
  where it names one, only the sections that stood on it are made anew (owner, 2026-12-25).
