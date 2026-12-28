## The script hook

`MR_EDITOR_SCRIPT=FILE` plays a script: one command per line, blank lines and lines starting
with `#` skipped. The commands are those the interface gives, acting on the pipeline shown, plus
waits, `window`, `shot` and `quit`; they are for checks and for showing how things look.
`MR_EDITOR_SECONDS=N` closes the editor after N seconds. A line that is no command refuses the
script whole before the window opens; a command that cannot be made is said in the log and on
the error output, and the script goes on. In arguments, `-` takes a value out (its default, or
none); `ITEM` is `instance ID`, `input NAME`, `output NAME` or `edge A.out B.in`; `A.out` is a node's
port (a bare name is an input node); a node's or a unit's devices are comma-separated.
A `PATH` read is a `.rs` source's path or a shipped renderer's name (a shipped one is opened as a
copy, its first edit making your own).

| Command | Arguments | Does |
|---|---|---|
| `open` | `PATH [SETTING...]` | show the pipeline in that file, opening it if it is not open; a pipeline given settings (INSTANCE=NODE, INSTANCE.place=UNIT, NAME.KEY=VALUE, KNOB=VALUE) is opened anew with them |
| `open-beside` | `PATH` | open the file another time, beside the one open |
| `open-copy` | `PATH` | open the file as a copy: no file of its own, saving asks where and never writes that file |
| `new` | `[PATH]` | a new pipeline's source, its build empty, written to PATH (else the first free new.rs) and opened |
| `select` | `PIPELINE` | show the open pipeline of that name |
| `save` |  | save the pipeline's source in its file |
| `save-as` | `PATH` | save the pipeline's source in another `.rs` file |
| `close` |  | close the shown pipeline (asks first when it has unsaved edits) |
| `discard` |  | close the shown pipeline, its unsaved edits dropped |
| `undo` |  | undo the last edit of the shown pipeline, or change of what stands around it |
| `redo` |  | redo it |
| `restart` |  | restart the shown pipeline's renderer |
| `pause` |  | stop every renderer asking for frames and following edits |
| `run` |  | let them ask again, each pipeline as it now stands |
| `hold` | `on/off` | hold the worlds' values, or let them go on |
| `show` | `PANE` | bring a pane in front, opening its dock |
| `front` | `PANE` | bring a pane in front of its tabs |
| `dock` | `PANE PLACE` | take a pane to left, right, right-lower, bottom, centre or window |
| `tab` | `PANE GROUP N` | put a pane's tab in a group of tabs, before its N-th (from 0) |
| `collapse` | `SIDE on/off` | make a dock (left, right, bottom) a strip, or open it |
| `dock-size` | `SIDE SHARE` | a dock's share of the window |
| `split` | `SHARE` | the upper right tabs' share of the right dock |
| `swap` |  | the view and the text change places (the toolbar's arrows) |
| `scale` | `N` | the interface scale (0.5 to 3) |
| `text-scale` | `N` | the text scale beside it (0.5 to 3) |
| `picker` | `tree/list` | pipelines shown as a tree of their kinds, or listed |
| `picker-sort` | `name/changed/node-instances up/down` | the listed pipelines ordered by name, last change or number of node instances |
| `hints` | `on/off` | the hint line along the panes and the pickers shown, or not |
| `source` | `TEXT` | the shown pipeline's source as that text says (`\n` ends a line), typed, not saved |
| `source-keep` | `file/mine` | its source's file changed on disk under unsaved text: take the file's, or keep the text typed (saving then writes it over the file's) |
| `preferences` | `on/off` | the preferences window |
| `heard` |  | take the notice of a start away |
| `chain-add` | `NAME` | the node NAME at the end of the chain of post effects inserted in the pipelines (the editor's setting) |
| `chain-remove` | `N` | the chain's Nth post effect taken out (from 0) |
| `chain-move` | `N N` | the chain's post effect at the first place moved to the second |
| `chain-knob` | `N NAME VALUE` | a knob of the chain's Nth post effect set (`-`: back at its default) |
| `chain-place` | `N UNIT or -` | the unit the chain's Nth post effect runs on (`-`: that of what writes the output refined, where it has code there, else the default unit) |
| `chain-closing` | `NAME or -` | the node closing the chain, bringing the picture to the view's size (`-`: the first that can); its place, for a knob or a unit, is the one after the last effect's |
| `chain-refines` | `OUTPUT or -` | the pipeline output the chain refines (`-`: the only output of the type its first effect refines) |
| `pick` | `ITEM or -` | select one item (`-`: none); `ITEM of PIPELINE` shows that pipeline |
| `pick-also` | `ITEM` | select another beside what is selected |
| `delete` |  | remove what is selected |
| `section` | `KEY on/off` | open or fold a group of the status or the library |
| `filter` | `WORDS` | the words the library's entries must have |
| `log-kind` | `KIND on/off` | show the log's lines of a kind, or not |
| `copy-log` |  | copy the log's lines shown |
| `clear-builds` |  | remove every build kept on disk |
| `clear-data` |  | remove all data node instances keep on disk |
| `ask` | `WHAT [filter WORDS]` | open a picker (node, input, unit, api, world, ...) |
| `choose` | `KEY` | pick an entry of the open picker by its key (`-`: none stated) |
| `menu` | `WHERE` | open a menu: add, node instance, input, output, edge, out A.out, in B.in |
| `dismiss` |  | close the open picker or menu |
| `palette` | `[COMMAND ...]` | the palette: every command with what it does and its key; the words of one asked for in turn |
| `connect` | `A.out B.in` | bind an output to an input, what is bound there giving way |
| `rewire` | `A.out B.in C.out D.in` | take an edge to other ends likewise |
| `copy` |  | copy what is selected |
| `paste` |  | paste the source lines copied last into the pipeline's source |
| `duplicate` |  | another of what is selected |
| `cap` | `FPS or -` | the frame cap (`-`: none) |
| `want` | `FPS or -` | the rate wanted (`-`: none) |
| `fly` | `AHEAD RIGHT UP YAW PITCH` | move and turn the pose flown (lengths, radians) |
| `speed` | `N` | the speed flown at |
| `large` | `N or -` | show tile N large (`-`: all) |
| `fullscreen` | `on/off` | the active pane fullscreen, or not |
| `exact` | `on/off` | one frame pixel per screen pixel, or scaled to fit |
| `overlays` | `on/off` | the tiles' texts, or not |
| `add-instance` | `ID NODE` | add a node instance |
| `remove-instance` | `ID` | remove a node instance with its edges |
| `rename-instance` | `ID NEW` | rename a node instance |
| `duplicate-instance` | `ID NEW` | a copy of a node instance under another id |
| `node` | `ID NODE` | change a node instance's node |
| `unit` | `ID UNIT or -` | put a node instance in a unit (`-`: the default one) |
| `api` | `ID API or -` | state a node instance's API (`-`: none) |
| `on` | `ID DEV,DEV or -` | state the devices a node instance runs on (`-`: none) |
| `knob` | `ID NAME VALUE or -` | set a node instance's knob (`-`: its default); VALUE is a number or the name of one of the knob's modes |
| `own-knob` | `NAME VALUE or -` | set a knob of the pipeline's own (`-`: its default), as a number or a mode's name: what it builds with it is swapped in, nothing built |
| `bind` | `A.out B.in` | add an edge (a bare name is an input node) |
| `unbind` | `A.out B.in` | remove an edge |
| `rebind` | `A.out B.in C.out D.in` | take an edge to the last two ends |
| `timing` | `A.out B.in T` | in-frame, late, async or iterated |
| `fusion` | `A.out B.in F` | rules (none), fuse or apart |
| `edge-knob` | `A.out B.in KNOB VALUE or -` | set an edge's knob |
| `add-gate` | `A.out B.in` | add a gate to an edge |
| `remove-gate` | `A.out B.in N` | remove gate N (counted from 0) |
| `gate-knob` | `A.out B.in N KNOB VALUE or -` | set a gate's knob |
| `observe` | `A.out B.in NAME or -` | the editor observes an edge under a name (`-`: not observed) |
| `add-unit` | `NAME DEV,DEV` | add a unit with its devices |
| `remove-unit` | `UNIT` | remove a unit |
| `rename-unit` | `UNIT NEW` | rename a unit |
| `devices` | `UNIT DEV,DEV or -` | a unit's devices |
| `add-input` | `NAME TYPE` | add an input node |
| `remove-input` | `INPUT` | remove an input node |
| `rename-input` | `INPUT NEW` | rename an input node |
| `input-type` | `INPUT TYPE` | change an input node's type |
| `input-field` | `INPUT FIELD VALUE or -` | a field of an input node is the value typed, the editor's (`-`: the pipeline's) |
| `add-output` | `NAME A.out` | add an output node showing a port |
| `remove-output` | `OUTPUT` | remove an output node |
| `rename-output` | `OUTPUT NEW` | rename an output node |
| `output-from` | `OUTPUT A.out` | what an output node shows |
| `lock` | `INPUT FIELD [VALUE]` | make a field the value typed (the one it has, or the one given) |
| `drive` | `INPUT FIELD` | what drives a field again (the pose flown, the size of the view) |
| `world` | `WORLD` | the one world: it feeds every input of the pipeline it can feed |
| `setting` | `WORLD NAME VALUE or -` | set one of a world's settings |
| `view-pane` | `OUTPUT PLACE or -` | a value taken out of the view into a pane of its own there, its dock opened (`-`: back among the view's tiles) |
| `goes` | `OUTPUT WHERE` | where an output goes, there alone: view, nowhere or file PATH |
| `goes-also` | `OUTPUT WHERE` | a place an output goes to beside where it goes |
| `goes-not` | `OUTPUT WHERE` | a place an output goes to no longer, the others kept (the last: nowhere) |
| `show-as` | `OUTPUT HOW or -` | image, by FIELD, table or `-` (as its type is): how a value is shown |
| `max` | `OUTPUT FIELD VALUE` | a ramp's largest value (`-`: the 99th percentile of each frame) |
| `show-edge` | `A.out B.in` | observe an edge and show it in the view |
| `show-port` | `A.out` | show what an output port hands on |
| `save-picture` | `OUTPUT PATH` | save a tile as it is shown, and beside it the value's words |
| `point` | `TILE X Y or -` | show the element at a pixel of a tile (from 0) as if pointed at |
| `write` | `OUTPUT on/off` | whether an output's file is written every frame |
| `write-one` | `OUTPUT` | write the frame shown to the output's file |
| `option` | `OPTION VALUE or -` | a compile option |
| `describe` | `TEXT` | the pipeline's description (`\n` ends a line) |
| `insert` | `TEXT` | paste source lines into the pipeline's source, as pasting does (`\n` ends a line) |
| `wait` | `N/compiled/SECONDS s` | N frames; until all pipelines compiled or failed; that long |
| `window` | `W H` | ask for that window size |
| `shot` | `PATH` | save the window as a PNG |
| `quit` |  | close the editor, unsaved edits dropped |
| `tour` | `[do/back/leave]` | a guided first graph, step by step; do: the step done for you; back; leave |
