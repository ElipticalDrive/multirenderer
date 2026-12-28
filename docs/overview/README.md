# Overview

MultiRenderer is a research project and a toolkit for renderers of voxel worlds: worlds made of
small cubes, with meshes among them. It collects rendering techniques, lets them be combined
freely, checks each against a plain version of itself, and measures how fast the results are.
It is written in Rust and runs on the CPU and the GPU, on Linux and Windows.

## A renderer is a short pipeline

This is a whole one, [`spine`](../../crates/mr-parts/pipelines/spine.rs):

```rust
//! The spine: a camera and a world, one voxel storage, a walk, primary rays, and shading under the
//! world's lights and sky, the share of each light a hit sees found by rays through the same walk.
//! Where the view asks for occlusion or bounces, how open the sky is at a hit and the light
//! arriving there from other surfaces are found by rays too. Where it asks for transparency, all of
//! them go on through surfaces letting light through.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ArrivingLights, ChangesVolume, DirectLights, FaintestLights, LightReaches, LightShares,
    LightsOfDay, LitShading, QueryHits, SideLights, SkyOpennesses, SurfaceColours, ViewCamera,
    ViewReaches, VolumeQuery, WorldSource,
};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200);
        let world = s.add(WorldSource::Forest).named("world");
        let day = s.add(LightsOfDay::SunAtHour).named("day");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let light_reach = s.add(LightReaches::FarthestShadow).named("light_reach");
        let prim = s.add(QueryHits::Primary).named("prim");
        let share = s.add(LightShares::LightRays).named("share");
        let openness = s.add(SkyOpennesses::AmbientOcclusion).named("openness");
        let surface = s.add(SurfaceColours::MaterialColour).named("surface");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let direct = s.add(DirectLights::LightsSummed).named("direct");
        let side = s.add(SideLights::SkySide).named("side");
        let arriving = s.add(ArrivingLights::BounceRays).named("arriving");
        let shade = s.add(LitShading::LitShade).named("shade");
        cam.view(view);
        day.lights(world.lights);
        store.changes(world.cells);
        walk.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        share.hits(prim.hits);
        share.camera(cam.camera);
        share.lights(day.lights);
        share.query(walk.query);
        share.transmission(world.transmission);
        share.view(view);
        share.light_reach(light_reach.light_reach);
        openness.query(walk.query);
        openness.transmission(world.transmission);
        openness.view(view);
        surface.materials(world.colours);
        surface.view(view);
        direct.lights(day.lights);
        direct.light_textures(world.pictures);
        direct.share(share.share);
        direct.view(view);
        direct.faintest(faintest.faintest);
        side.sky(world.sky);
        side.lights(day.lights);
        side.view(view);
        side.faintest(faintest.faintest);
        arriving.sky(world.sky);
        arriving.surface(surface.surface);
        arriving.direct(direct.direct);
        arriving.side(side.side);
        arriving.query(walk.query);
        arriving.transmission(world.transmission);
        arriving.view(view);
        arriving.light_reach(light_reach.light_reach);
        shade.hits(prim.hits);
        shade.sky(world.sky);
        shade.surface(surface.surface);
        shade.direct(direct.direct);
        shade.side(side.side);
        shade.camera(cam.camera);
        shade.openness(openness.openness);
        shade.arriving(arriving.arriving);
        shade.query(walk.query);
        shade.transmission(world.transmission);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        shade.view(view);
        shade.view_reach(view_reach.view_reach);
        s.output(shade.colour).named("image");
    }
}
```

It places parts, hands each the values it reads, and says what comes out. `cam` turns the view into
a camera, `store` keeps the world's cells, `walk` follows a ray through them, `prim` casts a ray for
each pixel, `share` casts more from what those hit towards the lights, and `shade` colours it: the
surface's own colour, which `surface` says, times the light there, which `direct` sums of the lights
and `side` says of the sky. `openness` and `arriving` find light in other ways and
[run only when asked for](combinations.md#light-found-in-other-ways). Each part is a *node
instance*; the technique it is made of is a *node*, a value of its type of node such as
`VolumeQuery::Dda`, called `dda` outside the pipeline's code.

![A small forest of cubes on a square of ground, seen from above a corner](pictures/forest.webp)

The [editor](editor-tour.md) shows and edits this source while the renderer runs. Beside each line
stands what it makes: the node, which a click swaps, its knobs, its time, what it reads and
who reads it.

The editor also says what the compiler made of each value read. `fused` and `compiled in` mean that
two nodes became one piece of code; `stored` means that the value is written to memory. So a
renderer may be described in small parts without running as small parts.

## What it is for

There are many ways to do each of these jobs, and their effects on each other are hard to
predict. Here each technique is written once, against the type of node it is. It then fits
wherever a node of that type stands, beside every other technique, so the work grows with the
number of techniques and the number of possible renderers grows as their product:
[one nine-node pipeline](combinations.md) already stands for millions.

That holds only if each technique can be trusted alone. So each is
[checked by itself](checking.md), against a slow and plain node doing the same job, and
whatever does not fit together is [refused](refusals.md) with a reason before it runs.

A slow technique, or one that gives up some quality, is as welcome as a fast one: the aim is to
learn how they behave.

## Where to go next

To see it run, [install it or build it](../../README.md#install), then follow the
[tour of the editor](editor-tour.md).

- [Writing a renderer](writing-a-renderer.md) and running it
- [Graphs kept as source](graphs.md): renderers of many pipelines, to open and build upon
- [Combinations](combinations.md): one pipeline, many pictures
- [Writing a technique](writing-a-technique.md): what its author writes, and what comes with it
- [Checking](checking.md): how a technique is held against its reference
- [Refusals](refusals.md): what is said of a pipeline that cannot work
- [Features](features.md), and what a run costs when nothing changed
- [Pace, splitting and history](pace-splitting-history.md): parts at their own speed, one node on
  two devices, values of earlier runs
- [A tour of the editor](editor-tour.md)

The rules behind all this are in the [architecture](../architecture/README.md), beginning with its
[vision](../architecture/principles.md); the [editor's reference](../editor/README.md) describes every
pane and gesture.
