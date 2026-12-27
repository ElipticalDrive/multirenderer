# Adding a component

**When.** A technique of a node type that exists; else [the node type](add-node-type.md) comes
first. The same algorithm as an existing component is a [knob](add-knob.md) of that one, not a
second component. A further reference of a type (a subtype, a policy) is added in the same way,
copied from a reference.

**Steps.**

1. `scripts/new_component.py NAME --like PATTERN` copies PATTERN's directory to `NAME/`, renames it
   and marks each place that holds PATTERN's own algorithm or statement (`// NEW(NAME) code:`,
   `doc:`, `fact:`, `test:`). Where PATTERN only calls a declaration its edge type's generator
   shares, the code is copied from there, or PATTERN is refused and those that can be copied are
   named. It prints the parts that each port of the node type gives or reads in
   the type's other techniques, and the steps below. The copy builds and passes PATTERN's checks
   until it is rewritten; of a reference it makes a technique naming it (`tested`), so a new
   reference states `("is", "reference")` and known answers itself.
2. Its unit test first: its scalar function against the reference it names, bit for bit, over a few
   thousand made inputs with ties (`use crate::same_bits::{Made, same_bits};`).
3. Rewrite each marked place and drop its mark: the docs; the facts (cases, regions, knobs, APIs;
   `loss`: `Design` where it is lossy by design, `Rounding` or `RoundingAt` with the largest
   difference seen; `settles` where it builds its result up over several outputs; on an input
   taking the world's changes `.passive()` or `.strategies(..)`); the scalar code;
   the WGSL. `grep -rn 'NEW(NAME)'` finds what is left. How its functions take their arguments:
   [components](../../../crates/mr-parts/components/README.md).
4. `scripts/check.py component NAME`: all it meets, cheapest first, stopping at the first failure.
   It writes the scores as `records/node-scores/NAME.txt`. A score below 100 % that no `loss` states
   is printed last, loudly: state the loss or mend the code.
5. Commit the directory and the record.

**Ends when** `scripts/check.py changed BASE` passes, having picked `component NAME` alone: it does
so only where nothing outside the component's own paths was touched.

**Never.** A file outside `NAME/` and its record. A record edited by hand. A check softened to raise
a score.

**Cost.** Per added component: `in_per`, `out_per`, `rec_lines_per`, `rec_bytes_per`, `keys_per`,
`tests_per`; with `--build`, `build_s`, `rss_mb`, `check_s`.
