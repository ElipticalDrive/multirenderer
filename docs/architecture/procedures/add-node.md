# Adding a node

**When.** A technique of a node type that exists; else [the node type](add-node-type.md) comes
first. The same algorithm as an existing node is a [knob](add-knob.md) of that one, not a second
node. A further reference of a type is added in the same way, copied from a reference.

**Steps.**

1. `scripts/new_node.py NAME --type TYPE --reference NODE` writes its skeleton from what the type
   declares; its own inputs and outputs by `--takes ROLE` (`?` after one it does without) and
   `--gives ROLE` (`ROLE:EDGE` where the role is new to the type), its languages by `--apis`; `--help` says the rest. One that is kin to another
   is copied from it instead, `--like PATTERN`: that copy builds and passes PATTERN's checks until it
   is rewritten, and of a reference it is a technique compared with it, so a new reference is moved to
   `references/`, says no `reference` and has known answers beside it (`known.rs`). Either way each place to write is marked
   (`// NEW(NAME) code:`, `doc:`, `fact:`, `test:`), and a mark left standing fails `binding`.
2. Its unit test first, in the type's `tests/NAME.rs`, which the node's file names
   (`#[cfg(test)] #[path = "tests/NAME.rs"] mod tests;`): its scalar function against the reference it
   names, bit for bit, over a few thousand made inputs with ties (`use crate::same_bits::{Made, same_bits};`).
3. Rewrite each marked place and drop its mark: the docs; the JSON beside the code, `NAME.json`
   (`does`, one sentence; `procedure`, the path of the one test procedure of its node type that tests
   it; `reference`, the path of the one it is compared with, or `null`: untested;
   `settles`, the outputs it takes where it builds its result up over several; `loss`, left out
   where it is exact: `why`, then `design` where it is lossy by design, or `rounding`, the largest
   difference seen per device, with `departs` where it differs at another knob value or without a
   feature), which alone says these;
   the facts in the code (cases, regions, knobs, APIs; `own`: what is so of the data of its own inputs and outputs, and which of its
   features hides which others or knobs; on an input
   taking the world's changes `.passive()` or `.strategies(..)`); the scalar code;
   the WGSL. `grep -rn 'NEW(NAME)'` finds what is left. How its functions take their arguments:
   [nodes](../../../crates/mr-parts/nodes/README.md).
4. `scripts/check.py node NAME`: all it meets, cheapest first, stopping at the first failure.
   It writes the scores as `records/node-scores/NAME.txt`. A score below 100 % that no `loss` states
   is printed last, loudly: state the loss or mend the code.
5. Commit the node's files and the record.

**Ends when** `scripts/check.py changed BASE` passes, having picked `node NAME` alone: it does
so only where nothing outside the node's own paths was touched.

**Never.** A file but its own (`NAME.json`, `NAME.rs` or `NAME/`, the type's `tests/NAME.rs`) and its record.
A test procedure in a node's file, or one named that is not its type's. A record edited by hand. A check softened to raise
a score.

**Cost.** Per added node: `in_per`, `out_per`, `rec_lines_per`, `rec_bytes_per`, `keys_per`,
`tests_per`; with `--build`, `build_s`, `rss_mb`, `check_s`.
