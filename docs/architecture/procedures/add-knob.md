# Adding a knob

**When.** A number in a part that could be tuned, or a variant of an algorithm that exists. A
property of the picture that costs more is [a feature](add-feature.md).

**Steps.**

1. A `KnobDecl` in the node's `knobs`: name, default, a sentence, `range`, `step` in its own
   unit, `spacing` where it is walked in ratio, `modes` where its values are choices with names.
   Most are one line of `crates/mr-parts/src/setting.rs`. A number of a technique or a reference
   with neither range nor modes is refused by name; a seed, its values all alike, takes the range
   of `setting::seed`. A knob that several nodes share stands beside their edge type
   (`edges/field/knobs.rs`), a function of the default, which each node states.
2. If it changes what the outcome should be, the reference of the type gets the same knob, with the
   same range, step and spacing; if it only changes how the outcome is reached, the reference has
   none.
3. The code reads it: `k.get("NAME")` when the node instance is made, `$knob.NAME` in WGSL.
4. `scripts/check.py node NAME` for the node, and for its reference if that changed: the two ends of
   the range are scored, and their keys join the record. It says, failing nothing, of a knob that
   no code reads that it is never read, and of one the reference has too that the node ignores it:
   its results at every value tried are the default's, the reference's are not. It fails for one
   that no input shows, the node and the reference giving the default's results at every value
   tried. A knob the reference lacks may change the cost alone: read, it is not told.
5. Commit the record with it.

**Ends when** `scripts/check.py changed BASE` passes.

**Never.** A knob that the check says is never read. A record's key per combination of knobs.

**Cost.** `keys_per`, `rec_lines_per` and `rec_bytes_per`; `in_per`.
