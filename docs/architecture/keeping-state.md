# Keeping state

What outlives a change of the pipeline, and what is kept on disk. When a section runs, and how
values reach it: [Timing](timing.md).

### G37 What a section keeps

- Every section, the main one or any other, keeps its state when a switch of a feature (see
  [Features](features.md)) changes its nodes, except what lies downstream of what the switch
  changed. That is dropped whole, state and values still waiting to be read alike, whatever
  boundary lies between: section, unit or machine (owner, 2026-12-26).
- A section drops it as the first new value reaches it. Until then the old picture stands, made
  wholly of old state; an old value still taken by then goes into state that is dropped with it
  (owner, 2026-12-26).
- What is asked for over the way back of an edge ([G27]) is not downstream: a switch of the lighting
  never throws away the loaded world (owner, 2026-12-26).
- **◇** State belongs to its node, and a waiting value to the edge it waits on. Where a switch
  makes two sections of one, one of two, or moves a node into another, the state goes with its
  node and the value is read over its edge, by the same rule.
- **◇** A source that has given nothing yet starts with its first value: what was made without it
  starts over then, once, by the same rule. State that only took in its changes holds nothing of
  that and stays.
- State is made from something however far back that lies, in its own section or in another it reads
  (owner, 2026-12-25), late edges included. A history that starts over begins with the present
  colour, so there is neither a ghost of the old picture nor a dip to black (owner, 2026-12-24).
- When a node instance is swapped for another node, what it held in memory is dropped with it: its own
  state and what was made from it start over, by the rule above; the loaded world and the state of
  node instances not made from it stay (owner, 2026-12-24).
- What a node instance keeps on disk outlives the swap. It carries a label: the data it was made from, the
  node and settings that made it, and its stored form. It has a size limit the user sets and a
  command that clears it, like the builds on disk (owner, 2026-12-24).
- It is written by the storage's operation that saves a world ([The world's input](world.md)), its
  input held in the same run as the data it is labelled by. The section may wait for the read, the
  picture never (owner, 2026-12-26).
- It is read again only where it was made from the data asked for now; otherwise it is left alone
  and made anew (owner, 2026-12-24). Any node whose stored form is the same edge type may read
  what another left, a lossy maker's included: whoever chooses that is responsible for it (owner,
  2026-12-26).
