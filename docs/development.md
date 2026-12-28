# The repository

What stands where and how it is checked. What the project is: the [overview](overview/README.md);
installing and trying it: the [root README](../README.md).

## Layout

A directory holds one kind of thing, and an entry is named by the thing, by the one name it has
everywhere; a path does not repeat what the thing states of itself. A directory whose entries are
found by name through a tool (`flat` below) stays flat at any size; one that is browsed divides
by subject at 50 entries. A file divides by subject at 2000 lines of source, 2500 words of prose.
Every directory of the first two levels has its line here; `scripts/check.py layout` holds the
sizes and the lines.

- `.cargo/`: cargo's settings for the workspace.
- `.github/`: what GitHub runs on a push.
- `.github/workflows/`: the check on every push.
- `crates/`: the crates of the workspace.
- `crates/mr-box/`: what a box (a compiled pipeline as a file) and any program running it know of
  each other; `examples/host.rs` is such a program.
- `crates/mr-core/`: what every part shares; it names no node and no edge type.
- `crates/mr-editor/`: the editor (`multirenderer` alone, or `multirenderer edit [RENDERER...]`):
  its [tour](overview/editor-tour.md) and its [reference](editor/README.md).
- `crates/mr-macros/`: the attribute on a node's functions, which reads their form from their
  signatures (`#[mr_macros::functions]`), and the derive of how a value goes over a connection
  (`mr_macros::Wire`); a crate of the host.
- `crates/mr-parts/`: the library, found by its `build.rs`; adding a part is adding its files.
  How each kind of thing is added, changed or removed:
  [Procedures](architecture/procedures/README.md).
- `crates/mr-parts/apis/` (flat): one directory per API.
- `crates/mr-parts/edges/` (flat): one directory per edge type.
- `crates/mr-parts/nodes/` (flat): one directory per node type, `contract.rs` its declaration, with
  its nodes: each a file, or a directory where it has several, with a JSON beside it, and where it
  lies says what it is (`references/`, `generators/`, `probes/`, else a technique); one written for one
  API alone is `STEM-API`, its siblings, of the same stem, beside it, and `shared/` holds the modules
  laying out a state siblings keep alike; `tests/` holds the
  type's test procedures, of which each node names one, its nodes' unit tests, and what tests the type
  alone. The procedures any type's may call lie at the root of `nodes/`.
- `crates/mr-parts/pipelines/` (flat): the shipped renderers, Rust programs, one file each, known
  by that name.
- `crates/mr-parts/tests/` (flat): the library's tests, a file per rule they hold.
- `crates/mr-parts/worlds/` (flat): one directory per world.
- `crates/mr-seeded/`: the seeded sequence the crates' tests draw their made inputs from.
- `crates/mr-testing/`: what checks the library: found by its `build.rs` beside each node and edge type
  (known answers, cases of a node's own, what feeds a type, probes), and what the crates' tests share.
- `crates/mr-yardsticks/`: one pipeline written by hand, the yardstick for speed.
- `docs/`: the documentation.
- `docs/architecture/`: the vision and the architecture.
- `docs/editor/`: the editor's reference.
- `docs/overview/`: what the project is, a page per subject.
- `graphs/` (flat): graphs kept as source, the same Rust programs, one file each, built into
  nothing: they stand beside the crates because no crate is made of them ([Graphs kept as
  source](overview/graphs.md)).
- `records/`: what the checks' scores are held against, and what checks cost.
- `records/fuzz-scores/` (flat): a file per node, its scores on fuzzed inputs.
- `records/node-scores/` (flat): a file per node, its scores against references.
- `scripts/`: the checks and the other scripts run by hand and by CI.
- `src/`: the command line.
- `tests/`: the command line's tests.
- `vendor/` (vendored): code of others, patched.
- `vendor/naga/`: the shader translator.

## The command line

`multirenderer parts` lists the library; `run`, `show`, `time` and `fly` take a shipped renderer's
name (`spine`; `fly` opens a window to fly in, its speeds and limits options: `--speed`, `--fast`,
`--look`, `--mouse`, `--pitch-limit`; its window is HDR where the system offers it,
`--headroom=BITS` saying how far above white the display goes where the system does not, a display
the system says is in SDR staying so; the compile options are given as `--option=NAME=VALUE`, e.g.
`--option=fuse=off`, listed with `multirenderer --help`); `pattern` shows a test pattern to judge a
display by eye; `builds` lists the builds kept on disk, `builds clear` removes them
(`MR_BUILDS_LIMIT` sets their size limit, 4 GB by default); beside them it lists the data nodes keep
on disk, removed by `builds clear data` alone (`MR_DATA_LIMIT`, 4 GB by default; `MR_DATA_DIR` names
a directory for it in place of the user's cache directory). `MR_GPU` says which GPUs a run has: a
list separated by commas, an entry per device slot (`gpu`, `gpu2`, ..), each part of a GPU's name,
or empty for the best not taken yet (`MR_GPU=nvidia,intel`; `MR_GPU=,` for the two best; not set:
`gpu` alone, the best).

## Checking

`python3 scripts/check.py` lints the constitution ([docs/architecture/](architecture/README.md):
its numbers, citations, index, retired words and procedures; `scripts/spec.py G17` prints a section), holds the layout above (`scripts/layout.py`), builds, runs clippy and the tests, warnings counting as failures
(one Windows target is
cross-checked with clippy; `all` checks both and makes the release build; full logs in
`target/logs/`). Among the tests are the
binding tests: code outside a part's directory never names it, and a copy of the tree with
only new part directories added builds and lists them.

On Windows, build with `--profile verify` (or `--release`): unoptimised, the parts' library exports
more than the 65535 names a DLL may, and does not link.
