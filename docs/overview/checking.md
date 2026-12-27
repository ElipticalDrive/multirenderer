# Checking a technique

Pictures are a poor test: a faulty renderer often looks right. So a technique is held against a
*reference*, a component of the same type that does the job in a slow and plain way. Both are run on
the same made cases, and the answers that are equal to the last bit are counted. That count is
the technique's score.

```sh
target/release/multirenderer scores edge_outline jittered_rays
```

The scores are kept in [`records/node-scores/`](../../records/node-scores/), and each new one is
compared with the last. In December 2026 they were, among others:

| Technique | Reference | On | Equal answers |
|---|---|---|---|
| `dda` | `brute_walk` | CPU | 36,828 of 36,828 |
| `edge_outline` | `sobel_reference` | CPU | 58,664 of 61,380 |
| `jittered_rays` | `pixel_rays` | CPU | 72,094 of 122,760 |

`dda` must be exact and is. `edge_outline` adds its numbers in another order than its reference, so it
rounds otherwise, and it states by how much at most. `jittered_rays` is meant to answer
otherwise.

The reference itself is trusted through a few answers worked out by hand. For
[`sobel_reference`](../../crates/mr-parts/components/sobel_reference/known.rs) they are frames of one
to four pixels.

## A technique that loses on purpose

`jittered_rays` casts each pixel's ray through a place in the pixel drawn anew every frame, where its
reference casts through the middle. A low score is no fault here: one frame alone has rougher edges,
and [frames blended](pace-splitting-history.md) have smoother ones. The score says how much changes.

## A fault the eye misses

A walk that passes over the thin corner of a cell now and then draws a picture that looks right,
and is told apart by its answers: the check counts them, says of what kind each difference is, such
as `wrong cell`, and gives one case that shows it. The repository's tests plant faults to make sure
that the check still notices.

## Running the checks

```sh
python3 scripts/check.py one edge_outline
```

checks one component as the run of all checks does each.

The rules are in the architecture: [node types and references](../architecture/references.md),
[checking a component](../architecture/component-checks.md) and
[checking a pipeline](../architecture/correctness.md). Next: [refusals](refusals.md).
