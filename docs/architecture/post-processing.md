# Post-processing

### G7 Post effects are nodes the builder inserts before the output they refine

- Every post effect is an ordinary node of the pipeline: a library node under the same rules as any
  other (typed inputs, devices, knobs), checked against its reference. The builder inserts them, in
  the order the user chose, before the output they refine; no program runs any after the pipeline
  (architect, 2026-12-27).
- Post-processing refines the constructed image and is no part of generating it. Compositing
  constructs the image, so it is rendering. A post effect needs either the present outputs alone or
  also information over time: temporal refinement is post-processing, its history held as below
  (owner, 2026-12-09).
- An aim reached by taking more samples while the image is made is generating; reached by working on
  the finished image, it is a post effect (owner, 2026-12-09).
- One post-processing step is always there: bringing the renderer's output to the view's size by
  resampling. So a pipeline may give an image of another resolution or sample count, and that step
  brings it to the view's; the resolve of a multisampled image is this step (owner, 2026-12-09).
  Fitting the result to a display is not part of it ([Boundary](boundary.md)).
- **◇** The resampling step is a post effect like any (a checked library node, exchangeable),
  the one that cannot be absent.
- The divisions the description states (rendering, post effect, mapping to a display) are of the
  description, as the lines between nodes are ([P5]): what is compiled may merge across them,
  whichever is faster, as long as it is functionally identical (owner, 2026-12-09).
- **◇** That it is functionally identical is shown as fusing is: the merged form against the divided
  one; the checking of a pipeline stays at its outputs in the divided form.
- The chain of post effects (which ones, in what order, their knobs) is a setting given to the
  builder, as knobs are, by whatever uses the renderer (the Rust program around it, a viewer), which
  may keep it with its own local state; no pipeline's code states it (owner, 2026-12-09; architect,
  2026-12-27).
- **◇** The view handed in may hold every part its type gives on demand, not only the parts the
  pipeline reads without the chain, so a post effect reading another is not refused for it.
- **◇** The chain's output replaces, in the view, the pipeline output it refined; the bare output
  stays selectable beside it, by the means that choose any other output shown.
- A temporal post effect's history is held by the pipeline, one per post effect, and restarted when
  the view or the world jumps (owner, 2026-12-09).
- **◇** The boundary or the pipeline says a jump: the next value does not continue the last. The
  pipeline then restarts every history of the chain, so the first output after equals a fresh
  chain's first; the effects know nothing of it.
- An output node is named for what it gives, never for a post effect that reads it: no pipeline is
  made for a post-processing technique, and one pipeline serves every chain of post effects (owner,
  2026-12-09).
- A pipeline may hold output nodes nobody reads. Such an output, and whatever only it needs, is
  inactive: not compiled in, costing nothing. So turning a post effect on or off changes nothing the
  renderer holds; it is settled at compile, as a requested feature is (owner, 2026-12-09). The check
  of a pipeline's validity made before compilation covers the whole pipeline, the outputs nobody
  reads and what only they need included; an inactive output that passes it is taken as valid, and
  nothing is compiled for it (owner, 2026-12-09).
- Where a post effect needs an output the pipeline lacks, the editor finds the edge by its type, as
  inputs are matched to worlds: where one edge could give it, the editor offers to add the output (a
  general output, named for what it gives, kept from then on); where several could, it names them
  and the user picks; where none can, the post effect is refused, naming what is missing. Nothing
  edits a pipeline silently (owner, 2026-12-09).
