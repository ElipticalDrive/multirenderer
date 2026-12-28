# Post-processing

### G7 Post effects are run by the pipeline's code, after the pipeline

- Post-processing is no part of the renderer's pipeline (owner, 2026-12-09). Every post effect
  (tone curves, depth of field, anti-aliasing, history clamps, sharpening and the like) is a library
  node, checked against its reference as every node is; the pipeline's code runs them after the
  pipeline, in the order the user chose, on what the pipeline gives out at its output nodes
  (colour, hits, distances).
- Post-processing refines the constructed image and is no part of generating it (anti-aliasing, tone
  mapping, motion blur and the like). Compositing constructs the image, so it is rendering, inside
  the pipeline. A post effect needs either the present outputs alone or also information over time:
  temporal refinement is post-processing, its history held as below (owner, 2026-12-09).
- The same aim reached by taking more samples while the image is made (multisampling: several rays
  per pixel, rays through a lens, rays spread over the time a picture covers) is generating, so a
  node of the pipeline; reached by working on the finished image, it is a post effect (owner,
  2026-12-09).
- One post-processing step is always there: bringing the renderer's output to the view's size by
  resampling. So a pipeline may give an image of another resolution or sample count, and that step
  brings it to the view's; the resolve of a multisampled image is this step (owner, 2026-12-09).
  Fitting the result to a display is not part of it ([Boundary](boundary.md)).
- **◇** The resampling step is a post effect like any (a checked library node, exchangeable),
  the one that cannot be absent.
- The divisions the description states (pipeline, post effect, mapping to a display) are of the
  description, as the lines between nodes are ([P5]): what is compiled may merge across them,
  whichever is faster, as long as it is functionally identical (owner, 2026-12-09).
- **◇** That it is functionally identical is shown as fusing is: the merged form against the divided
  one; the checking of a pipeline stays at its outputs in the divided form.
- A post effect is a node under the same rules as any other (typed inputs, devices, knobs, a
  reference), only run by the pipeline's code instead of the pipeline (owner, 2026-12-09).
- The chain of post effects (which ones, in what order, their knobs) is a setting of whatever uses
  the renderer (its pipeline, the worker, a viewer), outside the renderer: no part of the renderer
  holds it, and whatever uses it may keep it with its own local state (owner, 2026-12-09).
- **◇** The boundary hands the chain the pipeline's whole view: the view's type with every part given
  on demand, not only the parts the pipeline reads, so a post effect reading a part no node of the
  pipeline reads (the view's number) is not refused for it.
- **◇** The chain's output replaces, in the view, the pipeline output it refined; the bare output
  stays selectable beside it, by the means that choose any other output shown.
- A temporal post effect's history is held by the pipeline, one per post effect, and restarted when
  the view or the world jumps (owner, 2026-12-09).
- **◇** The boundary or the pipeline says a jump: the next value does not continue the last (the
  camera is set to a pose, not flown; the world's setting is changed). The pipeline then restarts
  every history of the chain, so the first output after equals a fresh chain's first; the effects
  know nothing of it.
- An output node is named for what it gives (colour, distance, the hit), never for a post effect
  that reads it: no pipeline is made for a post-processing technique, and one pipeline serves
  every chain of post effects (owner, 2026-12-09).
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
