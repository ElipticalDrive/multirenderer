# Combinations

Any node instance can be given another node of its type, from the command line and without a build:
`INSTANCE=NODE`. In all the pictures here the pipeline stays as it is and a word or two of the
command changes. No technique knows of the others.

They begin from `spine`. Its node instance `share` casts rays from each point towards the lights and
says how much of each is seen there; its node instance `shade` lights the point by that:

```sh
target/release/multirenderer run spine --world=forest \
    view.x=-15 view.y=27 view.z=-15 view.tx=15 view.ty=5 view.tz=15 480x300 image=file:forest.ppm
```

| `spine` as it is | `cam=orthographic_camera` |
|---|---|
| ![The forest with lit and shaded sides](pictures/forest.webp) | ![The forest without perspective, filling the picture](pictures/orthographic-camera.webp) |

Other changes leave no trace in the picture, and that is their point. `store=brick_map` keeps the
world in another data structure and `walk=brute_walk` finds what a ray meets by looking at every cell,
and both give the same picture, pixel for pixel. So does moving the walk and the rays to the GPU,
which is a setting as well:

```sh
target/release/multirenderer run spine --world=forest \
    walk.place=gpu prim.place=gpu 480x300 image=file:gpu.ppm
```

What differs between them is speed, and `time` in place of `run` measures it.

Several places may change at once. This is `toned`, from [writing a renderer](writing-a-renderer.md),
with another camera, another store, and outlines in place of the tone curve, drawn on the GPU:

```sh
target/release/multirenderer run toned --world=forest \
    view.x=-15 view.y=27 view.z=-15 view.tx=15 view.ty=5 view.tz=15 \
    cam=orthographic_camera store=brick_map \
    tone=edge_outline tone.place=gpu 480x300 image=file:changed.ppm
```

![The forest without perspective, every edge drawn dark](pictures/three-techniques-changed.webp)

## Light found in other ways

What `shade` adds up is found by nodes of their own, so each part is exchanged alone. `surface` says
the colour a surface has itself, `side` the light of the side it looks to, and `direct` what the
lights bring straight there, by how much of each `share` says a point sees. Two more are asked only when the view requests their [feature](features.md): `openness` says how much of the
sky the surfaces near a point leave open, and `arriving` what light other surfaces send there.

| `view.occlusion=1` | `view.bounces=1` |
|---|---|
| ![The forest with its corners and crevices darkened](pictures/ambient-occlusion.webp) | ![The forest brightened by light bounced between its surfaces](pictures/bounced-light.webp) |

The light arriving is itself found by `surface`, `side` and `direct`: another technique put in the
place of one of them serves the bounces too, though neither is written with the other in mind. With both
features asked, only the bounces are done, as occlusion is an approximation of them. With
`view.transparency=1` both go on through what lets light through, as the shares do: the bed of a
lake is open to the sky as far as the water lets its light through.

## Counting them

A choice for a node instance is a node and the device it runs on. In December 2026 the nine node instances of
`toned` had this many that ran, each tried alone in its place:

| `cam` | `store` | `walk` | `prim` | `share` | `openness` | `arriving` | `shade` | `tone` | together |
|---|---|---|---|---|---|---|---|---|---|
| 6 | 4 | 3 | 4 | 3 | 3 | 2 | 3 | 9 | 37 |

Their product is 139,968 renderers from one pipeline. Not every one of them is valid: of 200 drawn at
random from the choices of the seven nodes other than `openness` and `arriving`, 127 ran and gave a
picture, and the other 73 were [refused](refusals.md) because a part asked to run on the GPU had no
code for it. The 37 are what had to be written; the product is not work for anyone.

What a new technique costs outside its own directory is counted: over 56 nodes added in
December 2026, a node took 145 lines in its own directory and 0.6 outside it, on average
([`records/cost.tsv`](../../records/cost.tsv)).

`target/release/multirenderer parts` lists the nodes, the types of node and the types of value.

Next: [writing a technique](writing-a-technique.md), and [how it is checked](checking.md).
