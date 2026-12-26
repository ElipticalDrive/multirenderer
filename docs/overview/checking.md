# Checking a technique

Pictures are a poor test: a faulty renderer often looks right. So a technique is held against a
*reference*, a component of the same type that does the job in a slow and plain way. Both are run on
the same made cases, and the answers that are equal to the last bit are counted. That count is
the technique's score.

```sh
target/release/multirenderer scores edge_outline half_rays
```

The scores are kept in [`records/node-scores/`](../../records/node-scores/), and each new one is
compared with the last. In December 2026 they were, among others:

| Technique | Reference | On | Equal answers |
|---|---|---|---|
| `dda` | `brute_walk` | CPU | 36,828 of 36,828 |
| `edge_outline` | `sobel_reference` | CPU | 58,664 of 61,380 |
| `half_rays` | `pixel_rays` | CPU | 77,039 of 110,484 |

`dda` must be exact and is. `edge_outline` adds its numbers in another order than its reference, so it
rounds otherwise, and it states by how much at most. `half_rays` is meant to lose something.

The reference itself is trusted through a few answers worked out by hand. For
[`sobel_reference`](../../crates/mr-parts/components/sobel_reference/known.rs) they are frames of one
to four pixels.

## A technique that loses on purpose

`half_rays` casts a ray for every second pixel and fills in the rest. A low score is no fault here;
it says what the saving costs. In the overview's picture, with `prim=half_rays`, 6,710 of 144,000
pixels differ, along the edges and where small patches are lit:

![Red dots along the outlines of the trees and the ground and in patches of light, where pixels differ](pictures/half-rays-difference.webp)

## A fault the eye misses

`fixed_step_march` follows a ray in steps of a fixed length and so passes over thin corners. This is
`spine` with `walk=fixed_step_march`, and the 9,234 pixels it gets wrong:

| The picture | What is wrong in it |
|---|---|
| ![The forest, with speckles on the ground and hardly a patch of sunlight](pictures/fixed-steps.webp) | ![Red dots all over the forest, densest on the ground](pictures/fixed-steps-difference.webp) |

Against `brute_walk` it scores 36,626 of 49,104, and the check says what kinds of difference it
found, such as `wrong cell`. The repository's tests plant faults to make sure that the check still
notices.

## Running the checks

```sh
python3 scripts/check.py one edge_outline
```

checks one component as the run of all checks does each.

The rules are in the architecture: [node types and references](../architecture/references.md),
[checking a component](../architecture/component-checks.md) and
[checking a pipeline](../architecture/correctness.md). Next: [refusals](refusals.md).
