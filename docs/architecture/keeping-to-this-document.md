# Keeping to this document

### K1 Who changes the constitution, and how

- The owner and the agent may both change this document. A change by the agent is never
  short-sighted (owner, 2026-12-26).
- The document looks forward, is concise and clear, and repeats nothing (owner, 2026-12-26).
- It holds no examples: it describes concisely, in unambiguous terms, so that none is needed (the
  architect, 2026-12-27).
- It is prose in numbered sections. A number stands on a section, is never changed and never used
  again; a new section takes the next free number of its letter (owner, 2026-12-26).
- **◇** A rule is changed in this order: the prose of its section first; then what cites the section
  (the contract tables, other sections, comments), each read against the new words; then its holder,
  what makes a breach show, or `Nothing` said in the table where nothing holds it yet.
- **◇** A statement the agent adds or changes carries the mark ◇ until the owner has said it.
- **◇** `scripts/check.py spec` holds the form, as the [index](README.md) says.

### K2, K3 Differences and open questions

- **◇** Anything in the code that differs from this document is recorded as a violation, never
  reclassified as "by design".
- **◇** A question open to the owner stays open until the owner answers it.

### K5 Binding tests

- **◇** Binding tests, run with every change:
  - adding a node of existing types touches only its own files;
  - adding a new type of node or edge touches only it and the nodes using it;
  - a test fails where code outside a node names it; a node names, besides its own files,
    the module of each of its ports' edge types and that of its node type, for code several
    nodes of that type share (owner, 2026-12-08);
  - with fusion off, sampled valid pipelines run, and their fused outputs' ideal-ness is measured.
- They judge code: what a part's code refers to (paths, items, identifiers). Texts shown to people
  and comments are outside them.

### K6 Progress

- **◇** Progress is never counted by cases made to work.
