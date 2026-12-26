# Keeping to this document

### K1 Who changes the constitution, and how

- The owner and the agent may both change this document. A change by the agent is never
  short-sighted (owner, 2026-12-26).
- The document looks forward, is concise and clear, and repeats nothing (owner, 2026-12-26).
- It is prose in numbered sections. A number stands on a section, is never changed and never used
  again; a new section takes the next free number of its letter (owner, 2026-12-26).
- **◇** A rule is changed in this order: the prose of its section first; then what cites the section
  (the contract tables, other sections, comments), each read against the new words; then its holder,
  what makes a breach show, or `Nothing` said in the table where nothing holds it yet.
- **◇** A statement the agent adds or changes carries the mark ◇ until the owner has said it.
- **◇** `scripts/check.py spec` holds the form: a number heads one section, every number cited
  anywhere in the tree exists, every file is in the index with its numbers, and no retired word
  stands.

### K2, K3 Differences and open questions

- **◇** Anything in the code that differs from this document is recorded as a violation, never
  reclassified as "by design".
- **◇** A question open to the owner stays open until the owner answers it.

### K5 Binding tests

- **◇** Binding tests, run with every change:
  - adding a component of existing types touches only its own files;
  - adding a new type of node or edge touches only it and the components using it;
  - the build fails if code outside a component names it; a component names, besides its own files,
    the module of each of its ports' edge types and that of its node type, for code several
    components of that type share (owner, 2026-12-08);
  - with fusion off, sampled valid structures run, and their fused outputs' ideal-ness is measured.
- They judge code: what a part's code refers to (paths, items, identifiers). Texts shown to people
  (a type's sentence, hints, labels) and comments are outside them.

### K6 Progress

- **◇** Progress is never counted by cases made to work.
