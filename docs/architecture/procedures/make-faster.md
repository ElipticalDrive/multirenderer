# Making a part or shared code faster

**When.** What it gives is right and stays as it is; only its time is to change. A gain that gives
up something else (accuracy, a feature, much memory) is a choice, not this: a [knob](add-knob.md),
or [a component](add-component.md) of its own. What speed may never cost: [S1].

**Steps.**

1. Measure first: which function takes the time, and in which runs (every one, the first, those
   bringing changes). The editor's Cost pane says it per function run on the CPU.
2. Choose what times it. `multirenderer time RENDERER NODE=COMPONENT` times whole runs, on any
   device, after three it leaves out. For a cost paid in those three, or lost in a run's time, a
   loop around the function alone, built by `--release` and not committed.
3. Find the promise that allows the change, in the contract (`scripts/contract.py KIND`) or the
   type's doc: that a batch names no cell twice, say. Without one the meaning changes:
   [Changing a part](change-a-part.md).
4. Write it once, where all that gain by it draw on it ([A11]). What does not gain neither runs it
   nor tests for it while running.
5. Time it against BASE, built in a checkout of its own, both by `scripts/check.py release`: on
   mains, nothing else running, the same devices, sizes and options, in turns, three runs each at
   least. For `time`, one `MR_PERF_RECORDS` serves both, BASE with `--record`, yours with `--judge`.
   **◇** A gain is a median lower by more than the noise as `time` takes it (the wider of the
   samples' interquartile range and the range of the runs' medians), all that the change adds
   counted in. This change alone waits for its figures: it has no other reason.
6. **◇** Time what else it touches, each once, never in combinations: each part that gains, one that
   draws on the changed code and does not, and the runs it was not made for (few changes, where it
   gains with many). A loss beyond the noise is mended, or the commit says it and what
   outweighs it.
7. `scripts/check.py component NAME` for each component changed: its record comes out as it was.
   **◇** A score that moved, or a `loss` stated wider, makes it a choice (see When).
8. **◇** Stop when what was tried last gains nothing beyond the noise (it is taken out), when the
   time goes elsewhere, or when the next gain would break a rule.
9. **◇** The commit says the medians and the noise before and after, the machine, what was timed at
   what sizes, and each loss. Docs and comments state no times. Where `time` shows the gain, a run
   with `--record` into the machine's own record holds later ones to it.

**Ends when** `scripts/check.py changed BASE` passes, no record changed and no score said to have
fallen, and step 5 shows the gain.

**Never.** A gain claimed from a busy machine, one run, or a build with debug assertions. A path for
one combination of parts, or for one machine. A check changed in the same commit.

**Cost.** `rec_other`: 0. With `--build`, `gen_bytes` and `build_s`: code made larger for speed.
