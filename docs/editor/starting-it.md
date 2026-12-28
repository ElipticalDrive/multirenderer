## Starting it

`multirenderer` alone opens the editor as it was left. `multirenderer edit RENDERER...` opens the
pipelines named (each a shipped renderer's name or a `.rs` file's path), in place of the pipelines that were open; how each was fed and run last time (what feeds its
inputs, where its outputs go, how it is run)
is applied to it again. The command line's `run`, `show`, `time` and `fly` stand
beside it.

What is opened again from the last session: the pipelines that had a file or were
copies (of a shipped renderer or of a source of your own), each as a copy again, the one shown, the
flown camera and its speed, the frame cap and the rate wanted, the scales, the docks, the
recent files and which groups of the Status and Library were folded. Pipelines with unsaved edits
when an editor ended without closing (a crash, a kill) are opened again with those edits, and
a notice at the top says so; the notice goes with its ✖. A proper end asks first, for each
pipeline with unsaved edits: Save, Discard or Cancel, and keeps no draft.

With no pipeline open, the Text pane says so and 📂 Open lists what there is.
