## Post effects

The chain of post effects (which ones, in what order, their knobs) is a setting of the editor, not
of a pipeline: the builder of a pipeline inserts them before the output they refine. The Post
effects pane lists it in order: per effect its node, buttons moving it earlier or later and removing
it, and its knobs as rows like every other knob's. `add an effect` offers the nodes refining a value
of a type the shown pipeline's outputs give (the type its output carrying an input is of). `refines`
names the pipeline output the chain refines, among the shown pipeline's outputs of the type its
first effect refines; named none, it refines the only output of that type, and where several are,
the chain is refused naming them. The chain is given the view that output's pixels are of (traced by
the pipeline's edges), not every view.

A last step is always there and is neither moved nor removed: it brings the picture to the size of
the view. A pipeline may make its picture for a second view of its own, smaller to render less, or
larger to take several samples a pixel; the effects work on that picture, and the last step resamples
it. Where the picture has the view's size already, nothing runs for it. The nodes that can
stand there are offered in its row (`chain-closing NAME` in a script); `area_mean` gives each pixel
the mean of the picture over the area it covers. A chain refused leaves that step running. Of a
pipeline with several pictures of another size, `refines` names the one brought to the view's.

`runs on` is the unit of the shown pipeline an effect runs on (`chain-place N UNIT` in a
script), among those it has code for. Not chosen, it is the unit of what writes the output refined,
where the effect has code there, else the default unit: behind a picture made on the GPU, the
picture stays there. A pipeline lacking the unit chosen is shown without the chain, the log naming
the unit.

The effects run in the pipeline shown, as node instances behind its own, though its source and
what stands beside it never show them. Adding, moving or removing one, or its place, leaves the rest
of the pipeline running with all it holds. Where the camera is set elsewhere (`place`), not flown,
every history of the view starts over, the pipeline's own too; another setting of what stands around the pipeline starts the effects over,
and nothing else. The output refined is shown as the chain gives it, its value
before beside it as `NAME bare`, computed only while it is shown. A source whose own code cannot be
handed another pipeline is shown without the chain, and the log says so.
