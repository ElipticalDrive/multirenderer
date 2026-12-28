## The boundary

What each input node is fed and where each output goes are set in the editor, being beyond the
pipeline's [boundary](../architecture/boundary.md).

**An input node** shows its name, its type and a row per field of its type. The mark in front
of a field says who sets it:

| Mark | Who sets the field |
|---|---|
| 🔒 | the value typed: the editor's, kept with the pipeline's session (`input-field INPUT FIELD VALUE`), never in the pipeline's source |
| ✈ | flown: follows the camera flown in the View (all pipelines share one) |
| ⛶ | follows the view: the size of the pipeline's first tile, once a resize rested 150 ms |

A click on the mark switches between what drives the field and 🔒; the field then holds the
value it had. A field's value (and a view's feature, a knob of its input) is the pipeline's
until one is typed: the value typed goes over it, set live on the running pipeline as a node's
knob is (no save, no build), and `-` takes it back to the pipeline's. A feature the pipeline says
nothing of is asked for where a world of the pipeline uses it: that is its row's default. One the pipeline
cannot give is refused at that row, where setting it to 0 goes without it, which the view then
says (`without transparency, which glass_shell uses`). A value the pipeline
refuses is said as a refused knob is. At a first open, viewpoint fields are flown and size fields follow the view.
An input nothing feeds, with no fields, says `empty value`; one the pipeline does not read says
`not read: dropped when compiled` and is dim.

**A world** is made by a node of the pipeline (of the node type `world_source`), so nothing of it
is set here: another world is another node of its node instance, chosen as any node is (a click
on the node's name beside its line, or `node world forest`) and shown once the source is saved and
built; its settings are that node's knobs, set live. A node instance that reads a file (the cells
of a world kept in one: `kept_cells`) is lent it by name, as the command's
`--file=INSTANCE.FILE=PATH` does: `lend INSTANCE.FILE PATH` says which file on disk that is, `-`
that there is none, and the palette lists the files the pipeline's node instances read. It is kept
with the pipeline's session, never in its source, and starts the pipeline anew. A file nobody lends
refuses the pipeline by that name, at the node instance; one that does not open is said with its path.

**An output node** shows its name, its type, where it goes (`to view`, `to file PATH`, `to
nowhere`, or several, `to view and file PATH`: a picker marking each place it goes to, a pick
putting one in beside the others or taking it out; `view` where a tile can show the value), and its features as rows, one
per feature its path supports, each the knob of the view feeding it (the input node the pipeline
names; on or off; set as that input's field is; fed by several views, a row per view, named
`FEATURE (VIEW)`), `left out: ...` for what its view does not request and, dim, `FEATURE: not
supported here`. The view's knobs of the system itself (`skip_unchanged`) are rows beside them, on
where the view says nothing, set on the running pipeline. A feature switched off in what runs
because no value drawn uses it says so below its row, which keeps what was chosen (`FEATURE: off
while no view shown uses it`). With two views in a pipeline, each output
shows its own view's. For files there is `write` (every frame) and `write one` (the frame
shown), and what was last written.

**The pipeline's own page** (the Inspector with nothing selected): the pipeline's head comment (its
`//!` lines, which `describe` writes anew); `run`: the compile options with their documentation
(those `multirenderer help` lists). The pipeline runs in a worker process,
whose crash of any kind leaves the editor running; it tells its reasons with their places.
