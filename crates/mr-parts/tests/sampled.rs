//! The fourth binding test: with fusion off, sampled valid pipelines run, and their fused outputs'
//! ideal-ness is measured. Pipelines are sampled from the library by seed
//! ([`mr_core::sample::sample`]: nodes wired by type alone). Each is compiled unfused:
//! refused, every reason must be one the document lists as making a pipeline invalid (any other,
//! "not yet" included, is a finding); valid, it runs a few
//! runs at each of a few sizes its seed gives (changing while it runs, no elements among them,
//! an input stating one sometimes of its own: [`mr_core::sample::sizes`]; its input nodes fed
//! values the library's generators make, [`mr_core::sample::Feeds`]), where a node instance
//! refusing an input outside the region it states is a defined failure (counted) and any other
//! failure is a finding. A pipeline is drawn asking for no feature, so what the world's lights
//! light and the media are asked for where it holds them ([`asking`]), else nothing of them would
//! run. Then it is compiled fused (builds waited for) and make the same runs, both on a
//! deterministic schedule ([`compared`]); each output is compared with the unfused one
//! in its type's own measure ([`Compared`]) and the ideal-ness printed per pipeline and in total,
//! no tolerance asserted, with how many pipelines fused an edge (at least [`FUSING`] in a full
//! run: further seeds sampled until so many did, bounded, their findings kept; per pipeline the
//! nodes drawn and why each stored edge is not fused printed); a difference of a kind not
//! counted in steps is a finding.
//!
//! What the compiler does to a pipeline beside fusing it is held to the same pipeline run without
//! it, on the same runs ([`Change`]). Bit for bit: the options that change no result turned off
//! all at once ([`plainly`]: values skipped, words written, rounds joined and code folded, parts
//! merged), and a node instance split over a work group of two ([`split`], the first that can be).
//! As far as its nodes are exact: the node instances a pipeline draws on a device brought to the
//! host ([`home`]), and with them the open functions they call: an output equal where nothing
//! brought that is not [`exact`] stands before it, else measured, a difference of a kind not
//! counted in steps a finding (how roundings add up along a pipeline no node states), but for two
//! answers a corner case allows that a node of the pipeline states it leaves free: a ray meeting an
//! edge exactly falls on either side of it as its camera is rounded, and the node's reference tells
//! which answers those are ([`answers`]). One of a type
//! stating no measure says nothing there of how far it is off, so that change does not judge it;
//! how many it did not is counted and said. A fault planted for each change is caught.
//!
//! Findings fail the test, each with its pipeline held as a pipeline's code (its seed, the sizes it
//! ran at and the pipeline's code building it, [`Held`]) to paste into [`REPLAY`] or [`LEFT_OUT`];
//! `MR_SAMPLED_SEED=N` samples seed N alone, its pipeline printed before it runs.
//!
//! `MR_SAMPLED_SEEDS=N` samples seeds 0..N (default [`SEEDS`]). A seed's pipeline changes as the
//! library grows, so a finding holds its pipeline, never its seed alone: the pipelines in
//! [`REPLAY`] run as their own test; the seeds of the pipelines in [`LEFT_OUT`] are left out of
//! the default set, each with its finding said, and an entry whose seed draws another pipeline now
//! is a finding.

use std::cell::Cell;
use std::collections::BTreeMap;

use mr_testing::{built, end, link, instance_of, unopened};
use mr_core::scoring::{Compared, policy};
use mr_core::guard::Records;
use mr_core::sample::{Feeds, INSTANCES, draws, sample, sample_from, sizes};
use mr_core::pipeline::{EdgeSpec, InstanceSpec, Pipeline, by_name, written};
use mr_core::{
    Access, Node, Domain, DynInstance, EdgeHow, EdgeOf, FnDecl, BuiltPipeline,
    InputElement, InputRole, Io, Library, Meaning, Merge, MetaField, MetaValue, NodeType, Options,
    Port, PortRole, CompiledPipeline, Read, Stored, UnitSpec, Write, input, Why,
};
use std::sync::OnceLock;
use std::time::Duration;
// Every node there is: an entry pasted ([`held`]) may place any.
use mr_parts::parts::*;

mr_core::roles! { in { r#in } out { out } }

mr_core::parts! { Planted { Every = "every", Slow = "slow", None = "none", Counts = "counts" } }

/// Seeds sampled by default.
const SEEDS: u64 = 100;

/// Pipelines that fused an edge a full run asks for (a tenth of [`SEEDS`]): fewer among the seeds
/// sampled, further seeds are sampled until so many did, up to [`FURTHEST`].
const FUSING: usize = 10;

/// The seed further sampling stops before.
const FURTHEST: u64 = 10 * SEEDS;

/// A pipeline a finding was about, held as the pipeline's code building it (a seed draws another
/// pipeline whenever the library grows, so an entry never holds a seed alone), as a finding prints
/// it ([`held`]).
struct Held {
    /// What was found.
    found: &'static str,
    /// The seed its inputs are fed values of, and that drew it.
    seed: u64,
    /// The sizes it runs at one after the other, `; ` between them, each its inputs stating a
    /// size as `NAME WxH`, `, ` between them, `-` for none.
    sizes: &'static str,
    pipeline: fn(&Pipeline),
}

impl Held {
    /// Its pipeline and the sizes it runs at.
    fn read(&self) -> (BuiltPipeline, Vec<Size>) {
        let g = built(self.pipeline);
        let sizes = sizes_of(&g, self.sizes).unwrap_or_else(|e| panic!("the pipeline held of seed {}: {e}", self.seed));
        (g, sizes)
    }
}

/// Pipelines whose seeds are left out of the default set, each with what it found (never
/// silently); an entry whose seed no longer draws its pipeline is a finding.
const LEFT_OUT: &[Held] = &[];

/// Pipelines that once found something: they stay tests.
const REPLAY: &[Held] = &[
    Held {
        found: "a GPU node instance bound to an empty state buffer smaller than one element the shader declares",
        seed: 153,
        sizes: "i0 13x25; i0 19x24; i0 25x8",
        pipeline: |s| {
            let k_gpu = s.unit(&["gpu"]).named("k_gpu");
            let i0 = s.input("camera data").named("i0");
            let i1 = s.input("world").named("i1");
            let n0 = s.add(QuerySamples::QueryProbe).named("n0").within(k_gpu).api("wgsl").knob("seed", 47341);
            let n1 = s.add(ChangesQuery::HardwareCellQuery).named("n1").api("scalar");
            n0.query(n1.query);
            n0.view(i0);
            n1.changes(i1.asynchronous());
            s.output(n0.hits).named("n0_hits");
        },
    },
    Held {
        found: "the same as seed 153 through another world (then the node instance test_world, now an input)",
        seed: 205,
        sizes: "i1 32x3; i1 10x1; i1 5x26",
        pipeline: |s| {
            let k_gpu = s.unit(&["gpu"]).named("k_gpu");
            let i0 = s.input("world").named("i0");
            let i1 = s.input("camera data").named("i1");
            let n0 = s.add(QuerySamples::QueryProbe).named("n0").within(k_gpu).api("wgsl").knob("seed", 61660);
            let n1 = s.add(ChangesQuery::HardwareCellQuery).named("n1").api("scalar");
            let n3 = s.add(Shading::MaterialShade).named("n3").api("scalar");
            let faintest = s.add(FaintestLights::LeastLight).named("faintest");
            n0.query(n1.query);
            n1.changes(i0.asynchronous());
            n0.view(i1);
            n3.hits(n0.hits);
            n3.view(i1);
            n3.materials(i0);
            n3.sky(i0);
            n3.lights(i0);
            n3.faintest(faintest.faintest);
            s.output(n3.colour).named("n3_colour");
            s.output(n0.hits).named("n0_hits");
        },
    },
    Held {
        found: "a late value not fitted to its grid, read by a writer compiled into its reader",
        seed: 3557,
        sizes: "i0 20x24, i1 5x12, i2 9x14; i0 12x5, i1 12x5, i2 14x9; i0 5x12, i1 5x12, i2 6x6",
        pipeline: |s| {
            let i0 = s.input("camera data").named("i0");
            let i1 = s.input("camera data").named("i1");
            let i2 = s.input("camera data").named("i2");
            let n1 = s.add(Tone::ToneCurve).named("n1").api("scalar");
            let n2 = s.add(Tone::ToneReference).named("n2").api("scalar");
            let n3 = s.add(Tone::ToneReference).named("n3");
            let n4 = s.add(Tone::ToneCurve).named("n4").api("scalar");
            let n5 = s.add(Tone::ToneCurve).named("n5").api("scalar");
            n1.view(i2);
            n1.colour(n2.colour);
            n2.colour(n3.colour);
            n2.view(i0);
            n3.colour(n4.colour);
            n3.view(i1);
            n4.colour(n5.colour);
            n4.view(i2);
            n5.colour(n4.colour.late());
            n5.view(i2);
            s.output(n1.colour).named("n1_toned");
        },
    },
    Held {
        found: "a walk in WGSL over a late storage, called by rays on the cpu: 431 of 1308 hits differed fused",
        seed: 5,
        sizes: "i0 27x11, i1 27x11, i3 27x11; i0 11x27, i1 11x27, i3 11x27; i0 2x30, i1 2x30, i3 2x30",
        pipeline: |s| {
            let k_gpu = s.unit(&["gpu"]).named("k_gpu");
            let i0 = s.input("camera data").named("i0");
            let i1 = s.input("camera data").named("i1");
            let i2 = s.input("world").named("i2");
            let i3 = s.input("camera data").named("i3");
            let n0 = s.add(QueryHits::PixelRays).named("n0").api("scalar");
            let n1 = s.add(ViewCamera::PinholeReference).named("n1");
            let n2 = s.add(VolumeQuery::Dda).named("n2").within(k_gpu).api("wgsl");
            let n3 = s.add(ChangesVolume::BrickMap).named("n3");
            let n4 = s.add(VolumeSamples::VolumeProbe).named("n4").api("scalar").knob("seed", 25377);
            let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
            n0.camera(n1.camera);
            n0.query(n2.query);
            n0.view(i0);
            n1.view(i1);
            n2.volume(n3.volume.late());
            n3.changes(i2.late());
            n4.volume(n3.volume);
            n4.view(i3);
            n0.view_reach(view_reach.view_reach);
            s.output(n0.hits).named("n0_hits");
            s.output(n4.samples).named("n4_samples");
        },
    },
    Held {
        found: "runs unfused, a fused run failed: the discovery's built code took its query as holding the parts its hits hold, the query holding none (its writer on the GPU, the query called, not compiled in)",
        seed: 37,
        sizes: "i0 7x28, i1 7x28, i2 7x28; i0 22x15, i1 19x12, i2 22x15; i0 12x16, i1 12x16, i2 12x16",
        pipeline: |s| {
            let k_gpu = s.unit(&["gpu"]).named("k_gpu");
            let i0 = s.input("camera data").named("i0");
            let i1 = s.input("camera data").named("i1");
            let i2 = s.input("camera data").named("i2");
            let i3 = s.input("world").named("i3");
            let n0 = s.add(VolumeSamples::VolumeProbe).named("n0").knob("seed", 1393);
            let n1 = s.add(ChangesVolume::BrickMap).named("n1").api("scalar");
            let n3 = s.add(TiledHits::QuadtreeDiscover).named("n3").api("scalar");
            let n4 = s.add(ViewCamera::OrthographicCamera).named("n4").within(k_gpu).api("wgsl");
            let n5 = s.add(VolumeQuery::Dda).named("n5").within(k_gpu).api("wgsl");
            let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
            n0.volume(n1.volume);
            n0.view(i0.late());
            n1.changes(i3);
            n3.volume(n1.volume);
            n3.camera(n4.camera);
            n3.query(n5.query);
            n3.tiles(n3.children.late());
            n3.view(i1);
            n4.view(i2);
            n5.volume(n1.volume.late());
            n3.view_reach(view_reach.view_reach);
            s.output(n3.hits).named("n3_hits");
            s.output(n0.cursor).named("n0_cursor");
        },
    },
    Held {
        found: "runs unfused, a fused run failed: n3.cast failed: panicked: input 0 has no value this run",
        seed: 8,
        sizes: "i0 18x24; i0 16x28; i0 6x11",
        pipeline: |s| {
            let i0 = s.input("camera data").named("i0");
            let i1 = s.input("world").named("i1");
            let n0 = s.add(LitShading::LitShade).named("n0").api("scalar");
            let n1 = s.add(TiledHits::QuadtreeDiscover).named("n1").api("scalar");
            let n2 = s.add(ViewCamera::PinholeReference).named("n2").api("scalar");
            let n3 = s.add(VolumeQuery::Dda).named("n3").api("scalar");
            let n4 = s.add(ChangesVolume::BrickMap).named("n4");
            let n5 = s.add(LightShares::LightRays).named("n5").api("scalar");
            let n6 = s.add(SurfaceColours::MaterialColour).named("n6").api("scalar");
            let n7 = s.add(DirectLights::LightsSummed).named("n7").api("scalar");
            let n8 = s.add(SideLights::SkySide).named("n8").api("scalar");
            let faintest = s.add(FaintestLights::LeastLight).named("faintest");
            let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
            let light_reach = s.add(LightReaches::FarthestShadow).named("light_reach");
            let media_reach = s.add(MediaReaches::FarthestMedia).named("media_reach");
            n0.hits(n1.hits);
            n0.view(i0);
            n6.materials(i1);
            n6.view(i0);
            n7.lights(i1);
            n7.share(n5.share);
            n7.view(i0);
            n8.sky(i1);
            n8.lights(i1);
            n8.view(i0);
            n0.surface(n6.surface);
            n0.direct(n7.direct);
            n0.side(n8.side);
            n0.sky(i1);
            n0.camera(n2.camera);
            n6.pictures(i1);
            n0.pictures(i1);
            n5.hits(n1.hits);
            n5.view(i0);
            n5.camera(n2.camera);
            n5.lights(i1);
            n5.query(n3.query);
            n1.camera(n2.camera);
            n1.volume(n4.volume);
            n1.query(n3.query);
            n1.tiles(n1.children.late());
            n1.view(i0);
            n2.view(i0);
            n3.volume(n4.volume);
            n4.changes(i1.asynchronous());
            n7.faintest(faintest.faintest);
            n8.faintest(faintest.faintest);
            n0.view_reach(view_reach.view_reach);
            n1.view_reach(view_reach.view_reach);
            n5.light_reach(light_reach.light_reach);
            n0.media_reach(media_reach.media_reach);
            s.output(n0.colour).named("n0_colour");
            s.output(n1.hits).named("n1_hits");
        },
    },
    Held {
        found: "split, a late value joined of pieces kept the size it had before its grid changed: Split: run 3: output n1_outlined differs at word 0 (Some(1065353216), was Some(1056964608))",
        seed: 45,
        sizes: "i0 4x1, i1 4x1, i2 4x1; i0 25x23, i1 25x23, i2 8x6; i0 16x14, i1 16x14, i2 16x14",
        pipeline: |s| {
            let k_gpu = s.unit(&["gpu"]).named("k_gpu");
            let i0 = s.input("camera data").named("i0");
            let i1 = s.input("camera data").named("i1");
            let i2 = s.input("camera data").named("i2");
            let n0 = s.add(ColourHistory::TemporalAccumulate).named("n0").within(k_gpu).api("wgsl");
            let n1 = s.add(Tone::EdgeOutline).named("n1").api("scalar");
            let n2 = s.add(Tone::ToneCurve).named("n2").api("scalar");
            n0.colour(n0.colour.late());
            n0.last(n1.colour.late());
            n0.view(i0);
            n1.colour(n1.colour.late());
            n1.view(i1.late());
            n2.colour(n0.colour);
            n2.view(i2);
            s.output(n2.colour).named("n2_toned");
            s.output(n1.colour).named("n1_outlined");
        },
    },
    Held {
        found: "split, a value handed on holding more parts than its readers read, fitted to another grid as if it held theirs: Split: run 4: output n0_colour differs at word 0 (Some(1061855318), was Some(1061664081))",
        seed: 200,
        sizes: "i0 12x9; i0 9x30; i0 25x21",
        pipeline: |s| {
            let i0 = s.input("camera data").named("i0");
            let i1 = s.input("world").named("i1");
            let n0 = s.add(LitShading::LitShade).named("n0").api("scalar");
            let n1 = s.add(QuerySamples::QueryProbe).named("n1").api("scalar").knob("seed", 21860);
            let n2 = s.add(ViewCamera::OrthographicReference).named("n2").api("scalar");
            let n3 = s.add(VolumeQuery::Dda).named("n3").api("scalar");
            let n4 = s.add(ChangesVolume::BrickMap).named("n4").api("scalar");
            let n5 = s.add(LightShares::LightRays).named("n5").api("scalar");
            let n6 = s.add(SkyOpennesses::AmbientOcclusion).named("n6").api("scalar");
            let n7 = s.add(SurfaceColours::MaterialColour).named("n7").api("scalar");
            let n8 = s.add(DirectLights::LightsSummed).named("n8").api("scalar");
            let n9 = s.add(SideLights::SkySide).named("n9").api("scalar");
            let faintest = s.add(FaintestLights::LeastLight).named("faintest");
            let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
            let light_reach = s.add(LightReaches::FarthestShadow).named("light_reach");
            let media_reach = s.add(MediaReaches::FarthestMedia).named("media_reach");
            n0.hits(n1.hits);
            n0.view(i0);
            n7.materials(i1);
            n7.view(i0);
            n8.lights(i1);
            n8.share(n5.share);
            n8.view(i0);
            n9.sky(i1);
            n9.lights(i1);
            n9.view(i0);
            n0.surface(n7.surface);
            n0.direct(n8.direct);
            n0.side(n9.side);
            n0.sky(i1);
            n0.camera(n2.camera);
            n5.hits(n1.hits);
            n5.view(i0);
            n5.camera(n2.camera);
            n5.lights(i1);
            n5.query(n3.query);
            n0.openness(n6.openness);
            n6.view(i0);
            n6.query(n3.query);
            n1.query(n3.query);
            n1.view(i0.late());
            n2.view(i0);
            n3.volume(n4.volume);
            n4.changes(i1.asynchronous());
            n8.faintest(faintest.faintest);
            n9.faintest(faintest.faintest);
            n0.view_reach(view_reach.view_reach);
            n5.light_reach(light_reach.light_reach);
            n0.media_reach(media_reach.media_reach);
            s.output(n0.colour).named("n0_colour");
            s.output(n1.hits).named("n1_hits");
        },
    },
    Held {
        found: "a cube of what is seen at the end of the numbers a cell has overflowed; then the priorities of cubes, of a type stating no measure, taken for a fault where a camera's rounding made them",
        seed: 201,
        sizes: "i0 18x6, i1 18x6, i4 20x10; i0 32x12, i1 32x12, i4 32x12; i0 32x7, i1 32x7, i4 32x7",
        pipeline: |s| {
            let k_gpu = s.unit(&["gpu"]).named("k_gpu");
            let i0 = s.input("camera data").named("i0");
            let i1 = s.input("camera data").named("i1");
            let i2 = s.input("world").named("i2");
            let i3 = s.input("world state").named("i3");
            let i4 = s.input("camera data").named("i4");
            let n0 = s.add(WorldSight::SightReference).named("n0");
            let n1 = s.add(ViewCamera::OrthographicCamera).named("n1").within(k_gpu).api("wgsl");
            let n2 = s.add(ChangesVolume::CellMap).named("n2");
            let n3 = s.add(WorldSight::SightReference).named("n3");
            let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
            n0.camera(n1.camera);
            n0.view(i0);
            n0.volume(n2.volume.late());
            n0.told(n2.state);
            n1.view(i1);
            n2.changes(i2);
            n2.asked(i3.asynchronous());
            n3.told(n0.seen.asynchronous());
            n3.camera(n1.camera.late());
            n3.view(i4);
            n3.volume(n2.volume.asynchronous());
            n0.view_reach(view_reach.view_reach);
            n3.view_reach(view_reach.view_reach);
            s.output(n3.seen).named("n3_seen");
            s.output(n2.held).named("n2_held");
        },
    },
    Held {
        found: "the same as seed 201, the camera read in the same run",
        seed: 323,
        sizes: "i0 13x8, i1 13x8, i3 13x8, i4 13x8; i0 15x15, i1 13x4, i3 13x4, i4 13x4; i0 4x13, i1 27x25, i3 4x13, i4 4x13",
        pipeline: |s| {
            let k_gpu = s.unit(&["gpu"]).named("k_gpu");
            let i0 = s.input("camera data").named("i0");
            let i1 = s.input("camera data").named("i1");
            let i2 = s.input("world").named("i2");
            let i3 = s.input("camera data").named("i3");
            let i4 = s.input("camera data").named("i4");
            let n0 = s.add(WorldSight::SightReference).named("n0");
            let n1 = s.add(ViewCamera::OrthographicCamera).named("n1").within(k_gpu).api("wgsl");
            let n2 = s.add(ChangesVolume::DenseGrid).named("n2");
            let n3 = s.add(WorldSight::SightRays).named("n3");
            let n4 = s.add(ViewCamera::OrthographicReference).named("n4");
            let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
            n0.camera(n1.camera);
            n0.view(i0);
            n0.volume(n2.volume);
            n0.told(n3.seen);
            n1.view(i1);
            n2.changes(i2);
            n3.camera(n4.camera);
            n3.view(i3);
            n3.volume(n2.volume);
            n4.view(i4);
            n0.view_reach(view_reach.view_reach);
            n3.view_reach(view_reach.view_reach);
            s.output(n0.seen).named("n0_seen");
            s.output(n2.state).named("n2_state");
        },
    },
    Held {
        found: "brought to the host, a probe differs by 1 step in the weights of the open query it calls, which states a rounding and stands on the default unit",
        seed: 1,
        sizes: "i0 24x30, i2 6x26; i0 9x11, i2 9x11; i0 11x9, i2 6x12",
        pipeline: |s| {
            let k_gpu = s.unit(&["gpu"]).named("k_gpu");
            let i0 = s.input("camera data").named("i0");
            let i1 = s.input("triangles").named("i1");
            let i2 = s.input("camera data").named("i2");
            let n0 = s.add(MappedQuery::MappedByWeights).named("n0").api("scalar");
            let n1 = s.add(TrianglesQuery::TriangleQuery).named("n1");
            let n2 = s.add(QuerySamples::QueryProbe).named("n2").within(k_gpu).api("wgsl").knob("seed", 35310);
            n0.inner(n1.query);
            n0.view(i0);
            n1.triangles(i1.late());
            n2.query(n1.query.late());
            n2.view(i2);
            s.output(n2.hits).named("n2_hits");
        },
    },
    Held {
        found: "its camera brought to the host, rays meeting an edge exactly fall on its other side: 7 of 176 hits in the wrong cell, each side allowed by the case the raster states it leaves free",
        seed: 0,
        sizes: "i0 19x15; i0 22x8; i0 8x19",
        pipeline: |s| {
            let k_gpu = s.unit(&["gpu"]).named("k_gpu");
            let i0 = s.input("camera data").named("i0");
            let i1 = s.input("world").named("i1");
            let n0 = s.add(FaceHits::HardwareFaceRaster).named("n0").within(k_gpu).api("wgsl");
            let n1 = s.add(ViewCamera::PinholeCamera).named("n1").within(k_gpu).api("wgsl");
            let n2 = s.add(ChangesFaces::FaceList).named("n2").api("scalar");
            let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
            n0.camera(n1.camera);
            n0.faces(n2.faces.asynchronous());
            n0.view(i0);
            n1.view(i0);
            n2.changes(i1);
            n0.view_reach(view_reach.view_reach);
            s.output(n0.hits).named("n0_hits");
            s.output(n2.faces).named("n2_faces");
        },
    },
];

/// The seed of the pipeline [`REPLAY`] holds that runs on the host alone: the planted finding's.
const LATE_TONE: u64 = 3557;

/// How many sizes each valid pipeline runs at, the longest side of one, runs per size.
const SIZES: usize = 3;
const MOST: u32 = 32;
const RUNS: usize = 2;

/// The kinds of refusal the document lists as making a pipeline invalid: any other (a gap of the
/// system, [`Why::NotBuilt`], among them) is a finding.
const LASTING: &[Why] = &[Why::TypeMismatch, Why::MissingInput, Why::Unfit, Why::Cycle, Why::SelfReference];

/// One run's outputs (name, words, stored form), the values arrived on asynchronous edges
/// and those the run replaced untaken (named `replaced INSTANCE`).
type Run = (Vec<(String, std::sync::Arc<[u32]>, Stored)>, Vec<(String, u64)>);

/// Per input node whose type states a size: its name, its type's port and the fields to set.
type Size = Vec<(String, Port, Vec<(String, f64)>)>;

/// The sizes pipeline `g` of seed `seed` runs at, one after the other.
fn sized(g: &BuiltPipeline, seed: u64) -> Vec<Size> {
    let inputs: Vec<(String, String)> = mr_parts::inputs_of(g);
    let stating = mr_parts::dimensioned(&inputs);
    let port = |name: &str| input::stored_type(&mr_parts::library(), &g.inputs.iter().find(|i| i.name == name).unwrap().ty).unwrap();
    sizes(seed, SIZES, stating.len(), MOST)
        .into_iter()
        .map(|step| stating.iter().zip(step).map(|((name, d), size)| (name.clone(), port(name), d.set(size))).collect())
        .collect()
}

/// Of pipeline `g`, the sizes `text` writes (as [`Held`] does), or why it does not.
fn sizes_of(g: &BuiltPipeline, text: &str) -> Result<Vec<Size>, String> {
    let inputs: Vec<(String, String)> = mr_parts::inputs_of(g);
    let stating = mr_parts::dimensioned(&inputs);
    let lib = mr_parts::library();
    let step = |step: &str| -> Result<Size, String> {
        let step = step.trim();
        if step == "-" {
            return Ok(vec![]);
        }
        step.split(", ")
            .map(|one| {
                let bad = || format!("`{one}` is no `NAME WxH`");
                let (name, size) = one.split_once(' ').ok_or_else(bad)?;
                let (w, h) = size.split_once('x').ok_or_else(bad)?;
                let size = [w.parse().map_err(|_| bad())?, h.parse().map_err(|_| bad())?];
                let (_, d) = stating.iter().find(|(n, _)| n == name).ok_or(format!("no input `{name}` states a size"))?;
                let ty = &g.inputs.iter().find(|i| i.name == name).expect("a stating input").ty;
                Ok((name.to_string(), input::stored_type(&lib, ty)?, d.set(size)))
            })
            .collect()
    };
    text.split("; ").map(step).collect()
}

/// `sizes` as [`Held`] writes them.
fn shown(sizes: &[Size]) -> String {
    let step = |step: &Size| {
        let one: Vec<String> = step.iter().map(|(n, _, f)| format!("{n} {}x{}", f[0].1, f[1].1)).collect();
        if one.is_empty() { "-".into() } else { one.join(", ") }
    };
    sizes.iter().map(step).collect::<Vec<_>>().join("; ")
}

/// The pipeline building `g`, each node placed by its value; or why none does.
fn compiled(g: &BuiltPipeline) -> Result<String, String> {
    let lib = mr_parts::library();
    written(g, "", |node| mr_parts::typed(&lib, node))
}

/// Pipeline `g` of seed `seed` run over `sizes`, which found `what` (its first line), as an entry
/// of [`REPLAY`] or [`LEFT_OUT`] is written; or why no pipeline builds it. One that reads or shows
/// a port its node instance's type does not name (a node's own, as `truth`) has no form by value:
/// it is said by name, to be read and not pasted, the reason over it.
fn held(what: &str, seed: u64, g: &BuiltPipeline, sizes: &[Size]) -> Result<String, String> {
    let (found, sizes) = (what.lines().next().unwrap_or(""), shown(sizes));
    let (compiled, unsaid) = match compiled(g) {
        Ok(compiled) => (compiled, String::new()),
        Err(why) => (by_name(g)?, format!("    // By name, no pipeline: {why}.\n")),
    };
    let (_, body) = compiled.split_once("s: &Pipeline) {\n").expect("a function");
    // The body of `fn build` inside `impl Build`: its closing braces dropped, a chain of calls
    // the written form wraps joined into its statement's line, its lines one level less deep,
    // then as deep as the entry's closure.
    let mut lines: Vec<String> = vec![];
    for l in body.trim_end().lines() {
        match lines.last_mut() {
            Some(last) if l.trim_start().starts_with('.') => last.push_str(l.trim_start()),
            _ => lines.push(l.to_string()),
        }
    }
    while lines.last().is_some_and(|l| l.trim() == "}") {
        lines.pop();
    }
    let body: String = lines.iter().map(|l| format!("        {}\n", l.strip_prefix("    ").unwrap_or(l))).collect();
    Ok(format!(
        "{unsaid}    Held {{\n        found: {found:?},\n        seed: {seed},\n        sizes: {sizes:?},\n        pipeline: |s| {{\n{body}        }},\n    }},\n"
    ))
}

/// Runs `p` over `sizes`, its input nodes fed generated values of them: every run, or the
/// failure that stopped it.
fn run(p: &mut CompiledPipeline, feeds: &mut Feeds, sizes: &[Size]) -> Result<Vec<Run>, String> {
    let mut runs = vec![];
    for size in sizes {
        for _ in 0..RUNS {
            for (name, element, mut words) in feeds.values().map_err(|f| f.to_string())? {
                if let Some((_, port, fields)) = size.iter().find(|(n, ..)| *n == name) {
                    words = input::with_fields(port, Some(words), fields)?.expect("a value given");
                }
                // A failed pipeline refuses inputs; its run says why.
                let _ = p.set_input(&name, &element, words);
            }
            let out = p.next_stored().map_err(|f| f.to_string())?;
            let replaced = p.replaced().into_iter().map(|(n, k)| (format!("replaced {n}"), k));
            runs.push((out, p.arrived().into_iter().chain(replaced).collect()));
        }
    }
    Ok(runs)
}

#[derive(Default)]
struct Tally {
    sampled: usize,
    valid: usize,
    ran: usize,
    refused_in_region: usize,
    /// The seeds of the pipelines left out, what they ask not to be opened here.
    unopened: Vec<u64>,
    lasting: BTreeMap<String, usize>,
    equal: usize,
    total: usize,
    /// Runs not compared because their asynchronous edges had delivered differently.
    uncompared: usize,
    /// Edges the fused pipelines fused, the pipelines with one, and builds they made.
    fused: usize,
    fusing: usize,
    builds: usize,
    /// Pipelines run that ask for a feature, by feature ([`asking`]).
    asked: BTreeMap<&'static str, usize>,
    /// Pipelines held to themselves under each [`Change`].
    changed: BTreeMap<Change, usize>,
    /// Outputs of a run that differed under one and were not judged ([`beyond`]).
    unjudged: usize,
    /// Edges sampled, by timing.
    timings: BTreeMap<&'static str, usize>,
    findings: Vec<String>,
}

/// Says which seeds' pipelines `t` left out as not to be opened here, if any.
fn said_left_out(t: &Tally) {
    if !t.unopened.is_empty() {
        println!("{} left out, cannot be opened here: seeds {:?}", t.unopened.len(), t.unopened);
    }
}

/// A finding `what` of pipeline `g` of seed `seed` run over `sizes`: said with the entry
/// holding it to paste into [`REPLAY`] or [`LEFT_OUT`].
fn finding(t: &mut Tally, seed: u64, g: &BuiltPipeline, sizes: &[Size], what: String) {
    let entry = held(&what, seed, g, sizes).unwrap_or_else(|why| format!("no pipeline builds it ({why}): {g:?}"));
    t.findings.push(format!("seed {seed}: {what}\nheld (into REPLAY or LEFT_OUT):\n{entry}"));
}

fn one(t: &mut Tally, seed: u64) {
    let g = sample(&mr_parts::library(), seed);
    let sizes = sized(&g, seed);
    one_pipeline(t, seed, g, sizes);
}

/// The options a pipeline is run with to be compared, fused or not: a
/// deterministic schedule, so that the runs of both pipelines hold values made from the same
/// inputs whatever the pace of their producers. Outputs made by different parts arrive at no
/// time known in advance (an output's arrivals are no edge's, so none is reported); run on
/// their own schedule two pipelines' runs would match by time, not by what made them.
fn compared(fuse: bool) -> Options {
    Options { fuse, deterministic: true, ..Options::default() }
}

/// What is done to a pipeline that changes no value beyond what its nodes state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Change {
    Plainly,
    Home,
    Split,
}

/// `options` with every option off that changes no result; the view's knob for skipping what did
/// not change, which changes none either, is off beside them.
fn plainly(options: Options) -> Options {
    Options { fold: false, join_on_device: false, write_changed: false, merge: Merge::Off, ..options }
}

/// Whether node `c`, named `name`, gives its type's reference's values on every device: it
/// states no loss, or roundings of 0 steps, and none is recorded of it (a recorded score below
/// 100 % is a loss it ought to state).
fn exact(name: &str, c: &Node) -> bool {
    static RECORDS: OnceLock<Records> = OnceLock::new();
    let records = RECORDS.get_or_init(|| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        Records::load(&root.join(mr_core::guard::NODE_SCORES)).expect("the records are read")
    });
    let stated = match c.loss {
        mr_core::Loss::None => true,
        mr_core::Loss::Design => false,
        rounding => rounding.stated().all(|(_, steps)| steps == 0),
    };
    stated && records.but_ends(name).all(|(_, o)| o.equal == o.total)
}

/// `g` with each node on a unit of a device beside the host, whose functions `lib` has code of the
/// host's for, on the default unit (`None`: there is none), and the outputs of `g` made, by whatever
/// edges, of what one of those not [`exact`] gives: the others are made of equal values. Open
/// functions run where their caller does, so those a node brought calls, and those these call, came
/// with it, wherever their own nodes stand.
fn home(g: &BuiltPipeline, lib: &Library) -> Option<(BuiltPipeline, Vec<String>)> {
    const HOST: &str = "cpu";
    let native: Vec<&str> = lib.native_apis();
    let of = |id: &str| {
        let name = &g.instances.iter().find(|n| n.id == id)?.node;
        lib.node(name).map(|c| (name, c))
    };
    let (mut home, mut came) = (g.clone(), vec![]);
    for n in &mut home.instances {
        let Some(unit) = n.unit.as_ref().and_then(|u| g.topology.unit(u)) else { continue };
        if unit.devices.iter().all(|d| d == HOST) {
            continue;
        }
        let c = lib.node(&n.node).expect("listed");
        if native.iter().any(|api| c.functions.iter().all(|f| f.apis.contains(api))) {
            (n.unit, n.api, n.on) = (None, None, vec![]);
            came.push(n.id.clone());
        }
    }
    if came.is_empty() {
        return None;
    }
    let open = |e: &EdgeSpec| of(&e.from.instance).is_some_and(|(_, c)| {
        c.functions.iter().flat_map(|f| &f.writes).any(|w| {
            matches!(w, Write::Output { port, how: mr_core::Out::Callable } if c.outputs[*port].name == e.from.port)
        })
    });
    let mut at = 0;
    while at < came.len() {
        let called = g.edges.iter().filter(|e| e.to.instance == came[at] && open(e)).map(|e| e.from.instance.clone());
        let more: Vec<String> = called.filter(|n| !came.contains(n)).collect();
        came.extend(more);
        at += 1;
    }
    let mut rounded = came;
    rounded.retain(|id| of(id).is_some_and(|(name, c)| !exact(name, &c)));
    let mut at = 0;
    while at < rounded.len() {
        let read = g.edges.iter().filter(|e| e.from.instance == rounded[at]).map(|e| e.to.instance.clone());
        let more: Vec<String> = read.filter(|n| !rounded.contains(n)).collect();
        rounded.extend(more);
        at += 1;
    }
    let behind = g.outputs.iter().filter(|o| rounded.contains(&o.1.instance)).map(|o| o.0.clone()).collect();
    Some((home, behind))
}

/// `g` with its node instance `k` on a work group of two units of the host's: the input `port` it
/// reads split before it by the algorithm it is given with (none: every one read whole), its output
/// `out` joined after it.
fn split(g: &BuiltPipeline, k: usize, port: Option<(&str, Option<&str>)>, out: &str) -> BuiltPipeline {
    let mut g = g.clone();
    g.topology.units.extend(built(|s| {
        let units = [0, 1].map(|u| s.unit(&["cpu"]).cores(1).named(&format!("split{u}")));
        s.work_group(&units).named("split");
    }).topology.units);
    (g.instances[k].unit, g.instances[k].api) = (Some("split".into()), None);
    let id = g.instances[k].id.clone();
    let (from, joined) = (end(&format!("{id}.{out}")), end("joined.whole"));
    g.edges.iter_mut().filter(|e| e.from == from).for_each(|e| e.from = joined.clone());
    g.outputs.iter_mut().filter(|o| o.1 == from).for_each(|o| o.1 = joined.clone());
    g.instances.push(instance_of("joined", "join"));
    g.edges.push(link(&from.to_string(), "joined.pieces"));
    if let Some((port, by)) = port {
        let to = end(&format!("{id}.{port}"));
        let read = g.edges.iter_mut().find(|e| e.to == to).expect("a bound port");
        let whole = std::mem::replace(&mut read.from, end("cut.pieces"));
        g.instances.push(InstanceSpec { by: by.map(Into::into), ..instance_of("cut", "split") });
        g.edges.push(link(&whole.to_string(), "cut.whole"));
    }
    g
}

/// `g` split ([`split`]) at the first of its nodes on the default unit that can be, by one of the
/// algorithms the type split states, the one `seed` draws, compiled with `lib`; `None`: at none.
/// One the compiler panicked on, in place of refusing it: `Err`, said.
fn first_split(g: &BuiltPipeline, lib: &Library, seed: u64) -> Option<Result<CompiledPipeline, String>> {
    let plain = |port: &str, id: &str| {
        let mut to = g.edges.iter().filter(|e| e.to.instance == id && e.to.port == port);
        to.any(|e| e.timing.in_run())
    };
    g.instances.iter().enumerate().filter(|(_, n)| n.unit.is_none()).find_map(|(k, n)| {
        let c = lib.node(&n.node)?;
        let drawn = |p: &mr_core::Port| p.splittings.get(seed as usize % p.splittings.len().max(1)).map(|s| s.name());
        let ports = c.inputs.iter().filter(|p| plain(p.name, &n.id)).map(|p| Some((p.name, drawn(p)))).chain([None]);
        let read = g.outputs.iter().map(|o| &o.1).chain(g.edges.iter().map(|e| &e.from));
        let outs = c.outputs.iter().map(|o| o.name).filter(|o| read.clone().any(|x| x.instance == n.id && x.port == *o));
        let outs: Vec<&str> = outs.collect();
        ports.flat_map(|port| outs.iter().map(move |out| (port, *out))).find_map(|(port, out)| {
            match CompiledPipeline::compile_with(&split(g, k, port, out), lib, compared(false)) {
                Ok(p) => Some(Ok(p)),
                Err(e) => e.iter().any(|e| e.why == Why::Failed).then(|| Err(mr_core::compile::said(&e))),
            }
        })
    })
}

/// The first word an output of the runs `got` differs in from `want`, said; `None`: none does.
/// A run whose asynchronous edges delivered differently is passed over.
fn differing(got: &[Run], want: &[Run]) -> Option<String> {
    got.iter().zip(want).enumerate().filter(|(_, (a, b))| a.1 == b.1).find_map(|(f, (got, want))| {
        want.0.iter().find_map(|(name, words, _)| {
            let ours = &got.0.iter().find(|o| o.0 == *name)?.1;
            let at = (0..words.len().max(ours.len())).find(|&i| words.get(i) != ours.get(i))?;
            Some(format!("run {f}: output {name} differs at word {at} ({:?}, was {:?})", ours.get(at), words.get(at)))
        })
    })
}

/// Every answer that pipeline `at_home` may give where nodes of `g` state, for the API they run in
/// there, that they leave a corner case free: its runs with each such node's reference in its place,
/// left free as the node leaves it, at each rank in turn (all at one). None where no node leaves one
/// free, or the references do not run there, which is said.
fn answers(lib: &Library, g: &BuiltPipeline, at_home: &BuiltPipeline, run: &dyn Fn(&BuiltPipeline) -> Result<Vec<Run>, String>) -> Vec<Vec<Run>> {
    let (mut truth, mut ranks) = (at_home.clone(), vec![]);
    for (n, was) in truth.instances.iter_mut().zip(&g.instances) {
        let Some(c) = lib.node(&was.node) else { continue };
        let Some((policy, rank)) = policy(lib, &c, was.api.as_deref()).and_then(|p| p.rank.map(|r| (p, r))) else { continue };
        let r = lib.node(policy.reference).expect("listed");
        n.node = policy.reference.into();
        (n.unit, n.api, n.on) = (None, None, vec![]);
        n.knobs.retain(|(k, _)| r.knobs.iter().any(|q| q.name == k));
        n.knobs.extend(policy.setting.iter().map(|(k, v)| (k.to_string(), *v)));
        ranks.push((n.id.clone(), rank));
    }
    let most = ranks.iter().map(|(_, r)| r.most).max().unwrap_or(0);
    let all: Result<Vec<_>, String> = (0..most).map(|k| {
        let mut at = truth.clone();
        for (id, rank) in &ranks {
            let n = at.instances.iter_mut().find(|n| n.id == *id).expect("a node instance of it");
            n.knobs.push((rank.knob.into(), k as f64));
        }
        run(&at)
    }).collect();
    all.unwrap_or_else(|why| {
        println!("the answers of the cases left free are not known: {why}");
        vec![]
    })
}

/// How an output of the runs `got` differs from `want`, said, where it may not: at all but for
/// those `behind` a rounding, by a kind not counted in steps for these, unless both are among the
/// `answers` a corner case left free allows (asked only then); `None`: none does. One
/// differing as it may is printed; one behind a rounding whose type states no measure too, not
/// judged and counted in `unjudged`. Runs are passed over as by [`differing`].
fn beyond(got: &[Run], want: &[Run], behind: &[String], unjudged: &Cell<usize>, answers: &dyn Fn() -> Vec<Vec<Run>>) -> Option<String> {
    let known = std::cell::OnceCell::new();
    got.iter().zip(want).enumerate().filter(|(_, (a, b))| a.1 == b.1).find_map(|(f, (got, want))| {
        want.0.iter().find_map(|(name, words, stored)| {
            let of = |r: &Run| r.0.iter().find(|o| o.0 == *name).map(|o| o.1.clone());
            let ours = of(got).expect("an output of both");
            let mut c = Compared::new(name, stored);
            c.add(&ours, words);
            if c.equal == c.total {
                return None;
            }
            let mut said = format!("run {f}: {c}");
            let rounded = behind.contains(name);
            if rounded && !c.measured() {
                unjudged.set(unjudged.get() + 1);
                println!("on the host, not judged, behind a rounding and of no measure: {said}");
                return None;
            }
            let in_kind = |c: &Compared| c.kinds.iter().any(|k| k.largest.is_none());
            if rounded && in_kind(&c) {
                // Of the same run, made of the same arrivals.
                let runs = known.get_or_init(answers).iter().filter_map(|r| r.get(f)).filter(|r| r.1 == want.1);
                let each: Vec<_> = runs.filter_map(of).collect();
                c = Compared::new(name, stored);
                let allowed = c.add_allowed(&ours, words, &each.iter().map(|w| &w[..]).collect::<Vec<_>>());
                said = format!("{said}; {allowed} of them two answers of a case left free");
            }
            if !rounded || in_kind(&c) {
                return Some(said);
            }
            println!("on the host, {said}");
            None
        })
    })
}

/// Holds pipeline `g`, which gives `plain` run with [`compared`] options unfused, to it under each
/// [`Change`]: those it took, each with how it differs if it does; what none judges is counted in
/// `unjudged` ([`beyond`]).
fn changed(lib: &Library, g: &BuiltPipeline, seed: u64, sizes: &[Size], plain: &[Run], unjudged: &Cell<usize>) -> Vec<(Change, Option<String>)> {
    let options = compared(false);
    let refused = |e: Vec<mr_core::Invalid>| format!("refused: {}", mr_core::compile::said(&e));
    let ran = |p: Result<CompiledPipeline, String>| p.and_then(|mut p| {
        let mut feeds = Feeds::new(lib, &p, seed)?;
        run(&mut p, &mut feeds, sizes)
    });
    let run = |p: Result<CompiledPipeline, String>, differ: &dyn Fn(&[Run]) -> Option<String>| -> Option<String> {
        match ran(p) {
            Ok(got) => differ(&got),
            Err(why) => Some(why),
        }
    };
    let alike = |got: &[Run]| differing(got, plain);
    let mut all = vec![(Change::Plainly, run(CompiledPipeline::compile_with(&mr_testing::without(g, lib, mr_core::compile::SKIP_UNCHANGED.name), lib, plainly(options)).map_err(refused), &alike))];
    if let Some((at_home, behind)) = home(g, lib) {
        let answers = || answers(lib, g, &at_home, &|g| ran(CompiledPipeline::compile_with(g, lib, options).map_err(refused)));
        match CompiledPipeline::compile_with(&at_home, lib, options) {
            // A node it reads may have code of a device alone, which nothing on the host calls.
            Err(e) if e.iter().all(|i| LASTING.contains(&i.why)) => {
                println!("not on the host: {}", mr_core::compile::said(&e));
            }
            p => all.push((Change::Home, run(p.map_err(refused), &|got| beyond(got, plain, &behind, unjudged, &answers)))),
        }
    }
    if let Some(p) = first_split(g, lib, seed) {
        all.push((Change::Split, run(p, &alike)));
    }
    all
}

/// The features [`asking`] asks for.
const ASKED: [&str; 2] = ["lighting", "media"];

/// `g` with the views of each of its nodes asking for lighting where the node reads the world's
/// lights only with it, itself or by the node an input read only with it asks, and for media where it
/// reads what they do only with them; not where that
/// would refuse `g`: an output the view feeds lacks it, a provider does not give the parts read
/// with it, or a node reads another view beside it that does not ask. A shading by the sky's side
/// alone stays as drawn, unlit.
fn asking(g: &BuiltPipeline, lib: &Library) -> BuiltPipeline {
    let mut made = g.clone();
    let Ok((_, outputs)) = mr_core::features::apply(g, lib) else { return made };
    for n in &g.instances {
        let Some(c) = lib.node(&n.node) else { continue };
        let into = |port: &str| g.edges.iter().find(|e| e.to.instance == n.id && e.to.port == port);
        let bound = |p: &&Port| into(p.name).is_some();
        let only = |p: &Port, f: &str| p.only_with.iter().any(|w| w.name == f);
        let lights = |p: &Port| p.reads.iter().any(|(r, _)| *r == "lighting.lights");
        let asks_for_lights = |p: &Port| {
            let from = into(p.name).and_then(|e| g.instances.iter().find(|m| m.id == e.from.instance));
            let inputs = from.and_then(|m| lib.node(&m.node).map(|c| (m, c)));
            inputs.is_some_and(|(m, c)| c.inputs.iter().any(|q| lights(q) && g.edges.iter().any(|e| e.to.instance == m.id && e.to.port == q.name)))
        };
        let wants = |f: &str| match f {
            "lighting" => c.inputs.iter().filter(bound).any(|p| only(p, f) && (lights(p) || asks_for_lights(p))),
            _ => c.inputs.iter().filter(bound).any(|p| only(p, f)),
        };
        let views = c.inputs.iter().filter(|p| p.parts.as_ref().is_some_and(|q| !q.stated.is_empty()));
        let views: Vec<&str> = views.filter_map(|p| into(p.name)).map(|e| e.from.instance.as_str()).collect();
        for f in ASKED.into_iter().filter(|f| wants(f)) {
            let mut asked = made.clone();
            for i in asked.inputs.iter_mut().filter(|i| views.contains(&i.name.as_str())) {
                let lacks = outputs.iter().any(|o| o.views.contains(&i.name) && o.unsupported.contains(&f));
                if !lacks && !i.fields.iter().any(|(name, _)| name == f) {
                    i.fields.push((f.into(), 1.0));
                }
            }
            let not_given = mr_core::members::as_compiled(&asked, lib).is_err_and(|e| e.iter().any(|e| e.why == mr_core::Why::PartsNotGiven));
            if !not_given && !CompiledPipeline::refused(&asked, lib, compared(false)).iter().any(|e| e.why == mr_core::Why::Conflict) {
                made = asked;
            }
        }
    }
    made
}

/// Pipeline `drawn` run unfused and fused over `sizes`, asking for what it shows ([`asking`]), its
/// inputs fed values of seed `seed`: tallied in `t`, what differs a finding.
fn one_pipeline(t: &mut Tally, seed: u64, drawn: BuiltPipeline, sizes: Vec<Size>) {
    let lib = mr_parts::library();
    let g = asking(&drawn, &lib);
    t.sampled += 1;
    for e in &g.edges {
        *t.timings.entry(e.timing.word()).or_default() += 1;
    }
    if let Err(why) = by_name(&g) {
        return finding(t, seed, &drawn, &sizes, format!("no pipeline builds it: {why}"));
    }
    let fed = |t: &mut Tally, p: &CompiledPipeline| match Feeds::new(&lib, p, seed) {
        Ok(f) => Some(f),
        Err(e) => {
            finding(t, seed, &drawn, &sizes, format!("its inputs cannot be fed: {e}"));
            None
        }
    };
    let mut p = match CompiledPipeline::compile_with(&g, &lib, compared(false)) {
        Ok(p) => p,
        // What this machine cannot open is no finding, and nothing of the pipeline is judged.
        Err(invalid) if unopened(&invalid) => {
            t.unopened.push(seed);
            println!("seed {seed}: left out, cannot be opened here: {}", mr_core::compile::said(&invalid));
            return;
        }
        Err(invalid) => {
            for i in invalid.iter().filter(|i| !unopened(std::slice::from_ref(*i))) {
                match LASTING.contains(&i.why) {
                    true => *t.lasting.entry(format!("{:?}", i.why)).or_default() += 1,
                    false => finding(t, seed, &drawn, &sizes, format!("refused for a reason the document does not list: {i}")),
                }
            }
            println!("seed {seed}: invalid: {}", invalid.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "));
            return;
        }
    };
    t.valid += 1;
    let finding = |t: &mut Tally, what: String| finding(t, seed, &drawn, &sizes, what);
    let Some(mut feeds) = fed(t, &p) else { return };
    let plain = match run(&mut p, &mut feeds, &sizes) {
        Ok(runs) => runs,
        Err(f) if f.contains("failed: refused: ") => {
            t.refused_in_region += 1;
            println!("seed {seed}: valid, refused an input outside its region: {f}");
            return;
        }
        Err(f) => return finding(t, format!("valid, unfused, and a run failed: {f}")),
    };
    drop(p);
    t.ran += 1;
    for f in ASKED {
        *t.asked.entry(f).or_default() += usize::from(g.inputs.iter().any(|i| i.fields.iter().any(|(name, _)| name == f)));
    }
    let unjudged = Cell::new(0);
    let held = changed(&lib, &g, seed, &sizes, &plain, &unjudged);
    t.unjudged += unjudged.get();
    for (change, how) in held {
        *t.changed.entry(change).or_default() += 1;
        if let Some(how) = how {
            finding(t, format!("{change:?}: {how}"));
        }
    }
    let mut q = match CompiledPipeline::compile_with(&g, &lib, compared(true)) {
        Ok(q) => q,
        Err(e) => return finding(t, format!("runs unfused, refused fused: {}", e.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))),
    };
    let edges = q.edges().iter().filter(|e| e.how == EdgeHow::Fused).count();
    t.fused += edges;
    t.fusing += usize::from(edges > 0);
    let drawn: Vec<&str> = g.instances.iter().map(|n| n.node.as_str()).collect();
    let stored: Vec<String> = q
        .edges()
        .iter()
        .filter_map(|e| match &e.how {
            EdgeHow::Stored(why) | EdgeHow::Called(Some(why)) => Some(format!("{} ({why})", e.edge)),
            _ => None,
        })
        .collect();
    let (drawn, stored) = (drawn.join(" "), stored.join("; "));
    println!("seed {seed}: {edges} fused of {} edges; drawn {drawn}; stored: {stored}", g.edges.len());
    t.builds += q.builds().len();
    let Some(mut feeds) = fed(t, &q) else { return };
    let built = match run(&mut q, &mut feeds, &sizes) {
        Ok(runs) => runs,
        Err(f) => return finding(t, format!("runs unfused, a fused run failed: {f}")),
    };
    let mut compared: Vec<Compared> = vec![];
    let mut uncompared = 0;
    for ((ours, came), (theirs, came_plain)) in built.iter().zip(&plain) {
        if came != came_plain {
            uncompared += 1;
            continue;
        }
        for (name, words, stored) in ours {
            let Some((_, plain_words, _)) = theirs.iter().find(|(n, ..)| n == name) else { continue };
            let k = compared.iter().position(|c| c.output == *name).unwrap_or_else(|| {
                compared.push(Compared::new(name, stored));
                compared.len() - 1
            });
            compared[k].add(words, plain_words);
        }
    }
    let (equal, total) = compared.iter().fold((0, 0), |(e, n), c| (e + c.equal, n + c.total));
    let shown: Vec<String> = compared.iter().map(ToString::to_string).collect();
    println!(
        "seed {seed}: fused {:.4} % ({equal} of {total}){}; {}",
        if total == 0 { 100.0 } else { 100.0 * equal as f64 / total as f64 },
        if uncompared > 0 { format!(", {uncompared} runs not compared (arrivals differ)") } else { String::new() },
        shown.join("; ")
    );
    t.equal += equal;
    t.total += total;
    t.uncompared += uncompared;
    for c in &compared {
        for k in c.kinds.iter().filter(|k| k.largest.is_none()) {
            finding(t, format!("fused output {} differs from unfused by {} ({} elements), not in steps", c.output, k.name, k.count));
        }
    }
}

/// The library's first stored type stating parts, by name.
fn parted() -> &'static (String, Port) {
    static TYPE: OnceLock<(String, Port)> = OnceLock::new();
    TYPE.get_or_init(|| input::stored_types(&mr_parts::library()).into_iter().find(|(_, p)| p.parts.as_ref().is_some_and(|q| q.stated.is_empty())).expect("a stored type stating parts, none by knobs"))
}

/// The words of a planted value of [`parted`]'s type holding `held`: three elements.
fn words(held: mr_core::PartBits) -> Vec<u32> {
    (1..=3 * parted().1.holding(held).stored.unwrap().words as u32).collect()
}

/// A planted once-a-run node handing on a value holding `held`: the one it reads, else
/// [`words`].
struct Hands {
    held: mr_core::PartBits,
    reads: bool,
}

impl DynInstance for Hands {
    fn call(&mut self, _: usize, io: &mut Io) {
        let stored = parted().1.holding(self.held).stored.unwrap();
        let words = match self.reads {
            true => (stored.upload)(io.read_value(In::r#in).expect("connected")),
            false => words(self.held),
        };
        io.write_value(Out::out, (stored.download)(&words, None, stored.held));
    }
}

fn hands(inputs: Vec<Port>, output: Port, new: fn(&mr_core::Knobs) -> Box<dyn DynInstance>) -> Node {
    let reads = (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect();
    Node {
        inputs,
        outputs: vec![output],
        functions: vec![FnDecl {
            reads,
            writes: vec![Write::Output { port: 0, how: mr_core::Out::One }],
            apis: mr_parts::library().native_apis(),
            ..FnDecl::new("hand", Domain::Once)
        }],
        doc: "Hands on a value.",
        ..Node::new(mr_core::instance_maker(new))
    }
}

/// A generator of [`parted`]'s type, its value holding what its output is asked.
fn generator() -> Node {
    let new = |k: &mr_core::Knobs| -> Box<dyn DynInstance> {
        let parts = parted().1.parts.clone().unwrap();
        Box::new(Hands { held: parts.bits(parts.parts.iter().map(|p| p.name).filter(|p| k.gives(Out::out, p))), reads: false })
    };
    let parts = parted().1.parts.clone().unwrap().parts;
    let out = parts.iter().fold(Port { name: "out", ..parted().1.clone() }, |p, part| p.gives(part.name));
    Node { meta: &[("is", "generator")], ..hands(vec![], out, new) }
}

/// The node type of [`generator`], known by [`Hands`]: a source of [`parted`]'s type.
fn source() -> NodeType {
    let port = &parted().1;
    NodeType {
        doc: "Gives values of the type.",
        is: Some(std::any::TypeId::of::<Hands>()),
        outputs: vec![mr_core::OutputOf::new("out", EdgeOf { ty: port.ty, ty_name: port.ty_name })],
        fields: &[MetaField { name: "is", doc: "A generator.", values: &[MetaValue { name: "generator", meaning: Some(Meaning::Generator) }], ..MetaField::NONE }],
        ..Default::default()
    }
}

/// A node reading the parts `HELD` and handing on the element holding them, a type of its own.
fn reader<const HELD: mr_core::PartBits>() -> Node {
    let port = Port { name: "in", ..parted().1.clone() };
    let parts = port.parts.as_ref().unwrap().names(HELD);
    let input = parts.into_iter().fold(port.clone(), |p, part| p.reads(part));
    hands(vec![input], Port { name: "out", parts: None, ..port.holding(HELD) }, |_| Box::new(Hands { held: HELD, reads: true }))
}

/// What makes a planted node.
type Makes = fn() -> Node;

/// The library with [`generator`] (named `gives`) and `parts`, every port of [`parted`]'s type
/// listing that generator alone.
fn giving(parts: &[(&'static str, Makes)]) -> Library {
    let mut lib = mr_parts::library();
    lib.nodes_mut().push(("gives", mr_core::node_of::<Hands>(generator)));
    lib.nodes_mut().extend(parts.iter().map(|(n, c)| (*n, mr_core::node_maker(*c))));
    lib.types_mut().push(("planted_source", source));
    fn listing<'a>(ports: impl Iterator<Item = &'a mut Port>) {
        ports.filter(|p| p.typed() == parted().1.typed()).for_each(|p| p.generators = &["gives"]);
    }
    // The type's own declaration, which an input node of it is made by, and every node's.
    listing(lib.edges_mut().iter_mut().flat_map(|(_, ports)| ports));
    for (_, make) in lib.nodes_mut() {
        let own = make.clone();
        *make = mr_core::node_maker(move || {
            let mut c = own();
            listing(c.inputs.iter_mut().chain(&mut c.outputs));
            c
        });
    }
    lib
}

/// How long a run of [`slow`] takes.
const SLOW: Duration = Duration::from_millis(100);

/// A node reading every part of [`parted`]'s type and handing it on, each call taking [`SLOW`].
fn slow() -> Node {
    struct Slow(Hands);
    impl DynInstance for Slow {
        fn call(&mut self, i: usize, io: &mut Io) {
            std::thread::sleep(SLOW);
            self.0.call(i, io);
        }
    }
    let new = |_: &mr_core::Knobs| -> Box<dyn DynInstance> { Box::new(Slow(Hands { held: mr_core::PartBits::MAX, reads: true })) };
    hands(reader::<{ mr_core::PartBits::MAX }>().inputs, reader::<{ mr_core::PartBits::MAX }>().outputs.remove(0), new)
}

/// Two outputs made apart, one by a node taking a while, compare run by run whatever their
/// pace: run with the options of the comparison ([`compared`]) the runs are the same whether
/// the caller waits between them, the slow part finishing meanwhile, or not.
#[test]
fn outputs_made_apart_compare_whatever_their_pace() {
    let lib = giving(&[("every", reader::<{ mr_core::PartBits::MAX }>), ("slow", slow)]);
    let g = built(|s| {
        let i = s.input(&parted().0).named("i");
        let (r, w) = (s.add(Planted::Every).named("r"), s.add(Planted::Slow).named("w"));
        r.read(In::r#in, i);
        w.read(In::r#in, i);
        s.output(r.out(Out::out)).named("quick");
        s.output(w.out(Out::out)).named("slow");
    });
    let runs = |pause: Duration| {
        let mut p = CompiledPipeline::compile_with(&g, &lib, compared(false)).unwrap_or_else(|e| panic!("{e:?}"));
        let mut feeds = Feeds::new(&lib, &p, 1).unwrap();
        let one_run = |p: &mut CompiledPipeline, feeds: &mut Feeds| {
            feeds.feed(p).unwrap();
            let out: Vec<(String, Vec<u32>)> = p.next_stored().unwrap().into_iter().map(|(n, w, _)| (n, w.to_vec())).collect();
            std::thread::sleep(pause);
            (out, p.arrived())
        };
        (0..4).map(|_| one_run(&mut p, &mut feeds)).collect::<Vec<_>>()
    };
    let (hurried, waited) = (runs(Duration::ZERO), runs(3 * SLOW));
    assert!(waited.iter().any(|(out, _)| out.iter().any(|(n, w)| n == "slow" && !w.is_empty())), "the slow output arrives: {waited:?}");
    assert_eq!(hurried, waited);
}

/// An input is fed the parts it holds, asked of the pipeline, by a generator giving parts on
/// demand: none, all.
#[test]
fn an_input_is_fed_exactly_the_parts_it_holds() {
    const ALL: mr_core::PartBits = mr_core::PartBits::MAX;
    let (name, port) = parted();
    let parts = port.parts.clone().unwrap();
    let all = (1 << parts.parts.len()) - 1;
    let lib = giving(&[("none", reader::<0>), ("every", reader::<ALL>)]);
    for held in [0, all] {
        let instance = if held == 0 { Planted::None } else { Planted::Every };
        let g = built(|s| {
            let i = s.input(name).named("i");
            let r = s.add(instance).named("r");
            r.read(In::r#in, i);
            s.output(r.out(Out::out)).named("o");
        });
        let mut p = CompiledPipeline::compile(&g, &lib).unwrap_or_else(|e| panic!("{instance:?}: {e:?}"));
        let element = InputElement::of(name, &parts.names(held));
        assert_eq!(p.input_element("i"), Ok(&element));
        let mut feeds = Feeds::new(&lib, &p, 1).unwrap();
        let stored = port.holding(held).stored.unwrap();
        let given = (stored.upload)(&(stored.download)(&words(held), None, stored.held));
        assert_eq!(feeds.values().unwrap(), [("i".to_string(), element, given.clone())]);
        feeds.feed(&mut p).unwrap();
        assert_eq!(p.next_stored().unwrap()[0].1[..], given[..], "{instance:?}");
    }
}

/// What an input of a stored type holds does not depend on which node carries the type
/// first: nodes listed first, one reading every part of [`parted`]'s type, one reading the world
/// only with a feature, change none of the stored types there were.
#[test]
fn stored_types_are_the_same_whichever_node_carries_one_first() {
    const ALL: mr_core::PartBits = mr_core::PartBits::MAX;
    let before = input::stored_types(&mr_parts::library());
    let mut lib = mr_parts::library();
    let reads = mr_core::node_maker(reader::<ALL>);
    lib.nodes_mut().insert(0, ("planted_reads_every_part", reads));
    let world = input::stored_type(&mr_parts::library(), "world").unwrap();
    let inputs = lib.made().parts.iter().flat_map(|p| p.node.inputs.clone()).collect::<Vec<_>>();
    let port = inputs.into_iter().find(|p| p.ty == world.ty && !p.only_with.is_empty()).expect("the pictures' port");
    let sometimes = mr_core::node_maker(move || Node { inputs: vec![port.clone()], ..reader::<ALL>() });
    lib.nodes_mut().insert(0, ("planted_reads_the_world_with_textures", sometimes));
    let after = input::stored_types(&lib);
    // Most of its ports exist with no feature, and so does the type, in both libraries.
    let sure = |t: &[(String, Port)]| t.iter().any(|(_, p)| p.ty == world.ty && p.only_with.is_empty());
    assert!(sure(&before) && sure(&after), "the world exists only with a feature");
    let facts = |t: &[(String, Port)]| -> Vec<String> {
        let known = t.iter().filter(|(_, p)| before.iter().any(|(_, b)| b.ty == p.ty));
        let with = |p: &Port| p.only_with.iter().map(|f| f.name).collect::<Vec<_>>();
        known.map(|(n, p)| format!("{n} {:?} {:?} {:?} {:?}", p.reads, p.gives, p.carries, with(p))).collect()
    };
    assert_eq!(facts(&after), facts(&before));
    assert!(after.iter().all(|(_, p)| p.reads.is_empty()), "{:?}", facts(&after));
}

/// A node handing on what it reads as [`reader`] does, but its last element where `wrong` says
/// so, asked with the calls it had: a fault no declaration tells of.
struct Drops(u32, fn(u32) -> bool);

impl DynInstance for Drops {
    fn call(&mut self, _: usize, io: &mut Io) {
        let stored = parted().1.holding(mr_core::PartBits::MAX).stored.unwrap();
        let mut words = (stored.upload)(io.read_value(In::r#in).expect("connected"));
        if (self.1)(self.0) {
            words.truncate(words.len() - stored.words);
        }
        self.0 += 1;
        io.write_value(Out::out, (stored.download)(&words, None, stored.held));
    }
}

/// [`reader`] of every part, wrong in every call but its first: its state undeclared.
fn counts() -> Node {
    let r = reader::<{ mr_core::PartBits::MAX }>();
    hands(r.inputs, r.outputs[0].clone(), |_| Box::new(Drops(0, |calls| calls > 0)))
}

/// Hands on, from the one port to the other, the cells of the picture it is called for, the first
/// element of each call another.
struct Marks(Stored, [PortRole; 2]);

impl DynInstance for Marks {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (all, n) = ((self.0.upload)(io.read_value(self.1[0]).expect("connected")), self.0.words);
        let mut words: Vec<u32> = io.indices().flat_map(|i| &all[i as usize * n..][..n]).copied().collect();
        words.iter_mut().take(1).for_each(|w| *w = 7f32.to_bits());
        io.write_value(self.1[1], (self.0.download)(&words, None, self.0.held));
    }
}

/// An effect of the library stating no rounding, whose code for a device is its own and whose code
/// for the host is [`Marks`]: what it gives depends on where it runs.
fn skewed() -> Node {
    let c = mr_parts::library().node("tone_curve").unwrap();
    let (stored, ports) = (c.inputs[0].stored.unwrap(), [c.inputs[0].role(), c.outputs[0].role()]);
    Node { new: mr_core::instance_maker(move |_| Box::new(Marks(stored, ports))), ..c }
}

/// A picture handed on by [`Marks`]: over pieces it is not what it is over the whole.
fn marks() -> Node {
    let c = mr_parts::library().node("tone_curve").unwrap();
    let stored = c.inputs[0].stored.unwrap();
    let (from, to) = (Port { name: "in", ..c.inputs[0].clone() }, Port { name: "out", ..c.inputs[0].clone() }.carries(In::r#in));
    let ports = [from.role(), to.role()];
    Node {
        inputs: vec![from, c.inputs[1].clone()],
        outputs: vec![to],
        functions: vec![FnDecl {
            reads: vec![In::r#in.read(Access::AtOwn)],
            writes: vec![Write::Output { port: 0, how: mr_core::Out::One }],
            apis: vec!["scalar"],
            ..FnDecl::new("mark", c.functions[0].domain)
        }],
        doc: "Marks a picture.",
        ..Node::new(mr_core::instance_maker(move |_| Box::new(Marks(stored, ports))))
    }
}

/// Each [`Change`] is one a fault shows under: a node keeping state it does not declare differs
/// with every call made, one whose code for the host gives another value differs brought there
/// from a device, one whose value depends on the cells it is called for differs split; and none
/// under a change it is no fault of.
#[test]
fn a_fault_planted_for_each_change_is_caught() {
    let lib = giving(&[("every", reader::<{ mr_core::PartBits::MAX }>), ("counts", counts), ("skewed", skewed), ("marks", marks)]);
    // One output, so made in the run, which runs every time: a section of its own has no run
    // while what it reads stands.
    let one = |instance: Planted| built(|s| {
        let r = s.add(instance).named("a");
        r.read(In::r#in, s.input(&parted().0).named("i"));
        s.output(r.out(Out::out)).named("a");
    });
    let after = |node: &str, [takes, gives]: [&str; 2]| {
        let mut g = mr_testing::pipeline("spine");
        let shown = std::mem::replace(&mut g.outputs[0].1, end(&format!("mark.{gives}")));
        g.instances.push(instance_of("mark", node));
        let view = mr_testing::input_of(&g, "camera data").to_string();
        g.edges.extend([link(&shown.to_string(), &format!("mark.{takes}")), link(&format!("{view}.value"), "mark.view")]);
        // Its other nodes on a unit of their own: the one split, or brought home, is this.
        g.topology.units.push(UnitSpec::on("rest", &["cpu"]));
        g.instances.iter_mut().filter(|n| n.id != "mark").for_each(|n| n.unit = Some("rest".into()));
        g
    };
    let caught = |g: &BuiltPipeline| -> Option<Vec<Change>> {
        let sizes = sized(g, 1);
        let mut p = mr_testing::made(g, &lib, compared(false))?;
        let mut feeds = Feeds::new(&lib, &p, 1).unwrap();
        let plain = run(&mut p, &mut feeds, &sizes).unwrap();
        let all = changed(&lib, g, 1, &sizes, &plain, &Cell::new(0));
        Some(all.iter().filter_map(|(c, how)| how.as_ref().map(|how| println!("{c:?}: {how}")).map(|()| *c)).collect())
    };
    assert_eq!(caught(&one(Planted::Every)), Some(vec![]));
    assert_eq!(caught(&one(Planted::Counts)), Some(vec![Change::Plainly]));
    assert_eq!(caught(&after("marks", ["in", "out"])), Some(vec![Change::Split]));
    let c = skewed();
    let mut away = after("skewed", [c.inputs[0].name, c.outputs[0].name]);
    mr_testing::instance_mut(&mut away, "mark").unit = None;
    mr_testing::on_gpu(&mut away, |n| n.id == "mark");
    // A rounding behind it, brought to the host with it, excuses nothing of what stands before.
    let mut rounds = away.clone();
    rounds.instances.push(InstanceSpec { id: "rounds".into(), node: "edge_outline".into(), ..mr_testing::instance_mut(&mut away, "mark").clone() });
    let view = mr_testing::input_of(&away, "camera data").to_string();
    rounds.edges.extend([link(&format!("mark.{}", c.outputs[0].name), "rounds.colour"), link(&format!("{view}.value"), "rounds.view")]);
    rounds.outputs.push(("rounds".into(), end("rounds.colour")));
    for g in [away, rounds] {
        match caught(&g) {
            Some(found) => assert_eq!(found, [Change::Home]),
            None => eprintln!("SKIPPED: a device not opened here"),
        }
    }
}

/// The seeds `entries` (as [`LEFT_OUT`]) leave out, each said with what it found; a finding of
/// each entry whose seed no longer draws its pipeline.
fn left_out(t: &mut Tally, entries: &[Held], pipeline: impl Fn(&Held) -> BuiltPipeline) -> Vec<u64> {
    let lib = mr_parts::library();
    let mut seeds = vec![];
    for h in entries {
        let (found, seed) = (h.found, h.seed);
        println!("seed {seed} left out: {found}");
        if sample(&lib, seed) != pipeline(h) {
            t.findings.push(format!("seed {seed} no longer draws the pipeline this entry is about (left out for: {found}); the entry goes, or holds what the seed draws now"));
        }
        seeds.push(seed);
    }
    seeds
}

#[test]
fn sampled_valid_pipelines_run_and_fused_is_measured() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    let mut t = Tally::default();
    let left_out = left_out(&mut t, LEFT_OUT, |h| h.read().0);
    // The seeds, and whether the run is a full one (sampling further seeds where too few fused).
    let (seeds, full): (Vec<u64>, bool) = match std::env::var("MR_SAMPLED_SEED") {
        Ok(s) => (vec![s.parse().expect("MR_SAMPLED_SEED is a number")], false),
        Err(_) => {
            let n = std::env::var("MR_SAMPLED_SEEDS").map_or(SEEDS, |s| s.parse().expect("MR_SAMPLED_SEEDS is a number"));
            ((0..n).filter(|s| !left_out.contains(s)).collect(), n >= SEEDS)
        }
    };
    let alone = std::env::var("MR_SAMPLED_SEED").is_ok();
    for &seed in &seeds {
        if !alone {
            one(&mut t, seed);
        } else {
            // A seed asked alone: its pipeline shown before it runs, as a finding would hold it.
            let g = sample(&mr_parts::library(), seed);
            let sizes = sized(&g, seed);
            println!("seed {seed}, sizes {}:\n{g}", shown(&sizes));
            one_pipeline(&mut t, seed, g, sizes);
        }
    }
    let mut further = (0..FURTHEST).filter(|s| full && !seeds.contains(s) && !left_out.contains(s));
    let mut last = None;
    while t.fusing < FUSING
        && let Some(seed) = further.next()
    {
        one(&mut t, seed);
        last = Some(seed);
    }
    if let Some(last) = last {
        println!("further seeds sampled to {last}: {} pipelines fused an edge", t.fusing);
    }
    let lasting: Vec<String> = t.lasting.iter().map(|(r, n)| format!("{n}x {r}")).collect();
    let timings: Vec<String> = t.timings.iter().map(|(r, n)| format!("{n} {r}")).collect();
    println!(
        "sampled {} (edges: {}), valid {}, ran {}, refused in a region {}; invalid for: {}; fused ideal-ness {:.4} % ({} of {}){}, {} edges fused in {} pipelines, {} builds",
        t.sampled,
        timings.join(", "),
        t.valid,
        t.ran,
        t.refused_in_region,
        if lasting.is_empty() { "none".into() } else { lasting.join(", ") },
        if t.total == 0 { 100.0 } else { 100.0 * t.equal as f64 / t.total as f64 },
        t.equal,
        t.total,
        if t.uncompared > 0 { format!(", {} runs not compared (arrivals differ)", t.uncompared) } else { String::new() },
        t.fused,
        t.fusing,
        t.builds,
    );
    said_left_out(&t);
    println!("held to themselves: {:?}, {} outputs behind a rounding and of no measure not judged; asking for {:?}", t.changed, t.unjudged, t.asked);
    assert!(t.findings.is_empty(), "{} findings:\n{}", t.findings.len(), t.findings.join("\n"));
    let mut each = [Change::Plainly, Change::Home, Change::Split].iter();
    // [`Change::Home`] takes a node off a device: where pipelines on one are left out, too few
    // are left to ask for.
    let asked = |c: &Change| *c != Change::Home || t.unopened.is_empty();
    assert!(!full || each.all(|c| !asked(c) || t.changed.get(c) >= Some(&FUSING)), "{:?}", t.changed);
    let fusing = t.fusing;
    assert!(!full || fusing >= FUSING, "{fusing} of {} pipelines run fused an edge, seeds to {FURTHEST}", t.ran);
}

/// A pipeline stated with no feature asks for lighting where the world's lights are read only with
/// it and for media where a medium stands in it, and is then lit and seen through them; one shaded by
/// the sky's side alone, or one a view of which would be refused, asks for nothing more.
#[test]
fn a_pipeline_drawn_asks_for_the_light_and_the_media_it_holds() {
    let lib = mr_parts::library();
    let of = |g: &BuiltPipeline| {
        let made = asking(g, &lib);
        let fields = made.inputs.iter().flat_map(|i| i.fields.iter().filter(|(f, _)| ASKED.contains(&f.as_str())).map(|(f, v)| (f.clone(), *v)));
        let mut fields: Vec<_> = fields.collect();
        fields.sort_by(|a, b| a.0.cmp(&b.0));
        (made, fields)
    };
    let bare = |name: &str| {
        let mut g = mr_testing::unasked(name);
        g.inputs.iter_mut().for_each(|i| i.fields.retain(|(f, _)| !ASKED.contains(&f.as_str())));
        g
    };
    let (lit, media) = (("lighting".to_string(), 1.0), ("media".to_string(), 1.0));
    let calls = |g: &BuiltPipeline| CompiledPipeline::compile_with(g, &lib, compared(false)).unwrap_or_else(|e| panic!("{e:?}")).calls();
    let finds = |g: &BuiltPipeline, instance: &str| calls(g).iter().any(|c| c.split('.').next() == Some(instance));
    let drawn = bare("spine-lit-medium");
    let (made, fields) = of(&drawn);
    assert_eq!(fields, [lit.clone(), media]);
    for instance in ["share", "shafts"] {
        assert!(finds(&made, instance) && !finds(&drawn, instance), "{instance}: {:?}, drawn {:?}", calls(&made), calls(&drawn));
    }
    assert_eq!(of(&bare("spine")).1, std::slice::from_ref(&lit));
    let mut refused = drawn;
    refused.edges.retain(|e| e.to != end("seen.stretch"));
    assert!(of(&refused).1.iter().all(|(f, _)| f == "lighting"));
    // An ambient light is one of the world's lights, so the plain pipeline's shading reads them
    // too.
    assert_eq!(of(&bare("plain")).1, [lit]);
    let mut dark = bare("plain");
    dark.edges.retain(|e| e.to != end("shade.lights"));
    assert_eq!(of(&dark).1, []);
    // The sky's light read of a giver of cells alone, which gives none on demand.
    let mut unlit = bare("spine");
    unlit.instances.push(instance_of("cells", "stated_cells"));
    unlit.edges.retain(|e| e.to != end("shade.sky"));
    unlit.edges.push(link("cells.changes", "shade.sky"));
    assert_eq!(of(&unlit).1, []);
}

/// Valid sampled pipelines grown from one node a check of it alone runs.
const DRAWING: usize = 4;

/// Pipelines grown from the node `MR_CHECK_NODE` names ([`sample_from`]: each holds it,
/// however large the library), of the first seeds until [`DRAWING`] were valid, at most
/// [`SEEDS`], run as the whole run's test runs its seeds (`scripts/check.py node NAME`).
/// None valid fails: it ran in no sampled pipeline. A generator, which feeds pipelines from
/// outside, is in none.
#[test]
#[ignore = "run by `scripts/check.py node NAME`"]
fn sampled_pipelines_drawing_one_node() {
    let name = std::env::var("MR_CHECK_NODE").expect("MR_CHECK_NODE names a node");
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let c = lib.node(&name).unwrap_or_else(|| panic!("`{name}` is no node"));
    if mr_core::meta::meaning(&lib, &c) == Some(Meaning::Generator) {
        println!("one node: a generator, which none is drawn for");
        return;
    }
    let mut t = Tally::default();
    let mut seeds = vec![];
    for seed in 0..SEEDS {
        if t.valid == DRAWING {
            break;
        }
        if let Some(g) = sample_from(&lib, &name, seed) {
            let sizes = sized(&g, seed);
            one_pipeline(&mut t, seed, g, sizes);
            seeds.push(seed);
        }
    }
    println!(
        "one node: {} pipelines grown from it, valid {}, ran {}, {} findings",
        seeds.len(),
        t.valid,
        t.ran,
        t.findings.len()
    );
    said_left_out(&t);
    assert!(t.valid > 0 || !t.unopened.is_empty(), "{name}: no valid pipeline of {} grown from it by {SEEDS} seeds: it ran in no sampled pipeline", seeds.len());
    assert!(t.findings.is_empty(), "{name}: {} findings:\n{}", t.findings.len(), t.findings.join("\n"));
}

/// However many nodes its type has, a named one is in every pipeline grown from it: planted
/// beside 200 copies of itself, with a stored output of its own or (one giving none) shown
/// through what reads it; the pipeline is the seed's own. A generator is drawn as no node instance.
#[test]
fn a_named_node_is_drawn_however_large_the_library() {
    let mut lib = mr_parts::library();
    let made = lib.made();
    let stored = |stored: bool| {
        let gives = |p: &&mr_core::meta::MadeNode| p.meaning == Some(Meaning::Compared) && p.node.outputs.iter().any(|o| o.stored_form().is_some()) == stored;
        made.parts.iter().find(gives).expect("such a technique").name
    };
    let names = [stored(true), stored(false)];
    let generator = made.parts.iter().find(|p| p.meaning == Some(Meaning::Generator)).expect("a generator").name;
    for name in names {
        let make = lib.listed(name).unwrap().1.clone();
        lib.nodes_mut().extend((0..200).map(|i| (&*format!("planted_{name}_{i}").leak(), make.clone())));
    }
    for name in names {
        for seed in 0..4 {
            let g = sample_from(&lib, name, seed).unwrap_or_else(|| panic!("{name}: no pipeline of seed {seed}"));
            assert_eq!(g.instances[0].node, name);
            assert!(!g.outputs.is_empty(), "{name}, seed {seed}: shows nothing");
            assert_eq!(Some(g), sample_from(&lib, name, seed), "{name}, seed {seed}");
        }
    }
    assert_eq!(sample_from(&lib, generator, 0), None);
}

/// Each pipeline [`REPLAY`] holds runs, at its sizes and fed values of its seed, with no finding.
#[test]
fn every_held_pipeline_gives_no_finding() {
    let _keep = mr_core::Keep::new();
    let mut t = Tally::default();
    for h in REPLAY {
        let (g, sizes) = h.read();
        println!("held pipeline of seed {}, found: {}", h.seed, h.found);
        one_pipeline(&mut t, h.seed, g, sizes);
    }
    println!("{} held, valid {}, ran {}, refused in a region {}, {} outputs not judged", REPLAY.len(), t.valid, t.ran, t.refused_in_region, t.unjudged);
    said_left_out(&t);
    assert!(t.findings.is_empty(), "{} findings:\n{}", t.findings.len(), t.findings.join("\n"));
}

/// A finding says its pipeline as the entry to paste: every entry held is, word for word, what a
/// finding of its pipeline prints, and the one of [`LATE_TONE`] runs. So has every pipeline of the
/// seeds sampled by default such an entry, of names this file has, but those using a port their
/// node's type does not name, said to be by name.
#[test]
fn a_finding_pasted_holds_its_pipeline_and_runs() {
    let _keep = mr_core::Keep::new();
    let this = include_str!("sampled.rs");
    for h in REPLAY.iter().chain(LEFT_OUT) {
        let (g, sizes) = h.read();
        let entry = held(h.found, h.seed, &g, &sizes).unwrap();
        assert!(this.contains(&entry), "seed {}: not held as a finding prints it:\n{entry}", h.seed);
    }
    let lib = mr_parts::library();
    let mut by_value = 0;
    for seed in 0..SEEDS {
        let g = sample(&lib, seed);
        match compiled(&g) {
            Ok(text) => {
                by_value += 1;
                for used in text.lines().filter(|l| l.starts_with("use ")) {
                    assert!(used == "use mr_core::pipeline::{Build, Pipeline};" || used.starts_with("use mr_parts::parts::"), "seed {seed}: {used}");
                }
            }
            Err(why) => {
                println!("seed {seed}: by name: {why}");
                assert!(why.starts_with("the node type of "), "seed {seed}: {why}");
                assert!(held("planted", seed, &g, &[]).unwrap().starts_with("    // By name, no pipeline: "), "seed {seed}");
            }
        }
    }
    println!("{by_value} of {SEEDS} seeds by value");
    assert!(by_value > 0);
    let h = REPLAY.iter().find(|h| h.seed == LATE_TONE).expect("its pipeline");
    let (g, sizes) = h.read();
    let mut t = Tally::default();
    finding(&mut t, h.seed, &g, &sizes, format!("{}\nsaid on a second line", h.found));
    assert!(t.findings[0].ends_with(&held(h.found, h.seed, &g, &sizes).unwrap()), "{}", t.findings[0]);
    let mut t = Tally::default();
    one_pipeline(&mut t, h.seed, g, sizes);
    assert_eq!(t.ran, 1, "it runs");
    assert!(t.findings.is_empty(), "{}", t.findings.join("\n"));
}

/// An entry of [`LEFT_OUT`] leaves its seed out while the seed draws its pipeline, and is a
/// finding once the seed draws another.
#[test]
fn a_seed_left_out_for_a_pipeline_it_no_longer_draws_is_a_finding() {
    let lib = mr_parts::library();
    let g = sample(&lib, 0);
    // Entries of seeds 0 and 1, each holding what seed 0 draws.
    let entry = |seed: u64| Held { found: "planted", seed, sizes: "-", pipeline: |_| {} };
    let mut t = Tally::default();
    assert_eq!(left_out(&mut t, &[entry(0)], |_| g.clone()), [0]);
    assert!(t.findings.is_empty(), "{}", t.findings.join("\n"));
    assert_ne!(sample(&lib, 1), g, "seeds 0 and 1 draw different pipelines");
    assert_eq!(left_out(&mut t, &[entry(1)], |_| g.clone()), [1]);
    assert_eq!(t.findings.len(), 1);
    assert!(t.findings[0].starts_with("seed 1 no longer draws the pipeline this entry is about"), "{}", t.findings[0]);
}

/// A pipeline refused for a provider not giving the parts its readers read is drawn again, and the
/// one kept is a pipeline the part rule accepts: planted, no output of the library giving a part
/// on demand, the first [`REFUSED`] seeds whose first attempt is so refused (how many of
/// the library's own are, printed).
#[test]
fn a_pipeline_refused_for_parts_not_given_is_drawn_again() {
    const REFUSED: usize = 4;
    let refused = |g: &BuiltPipeline, lib: &Library| mr_core::members::as_compiled(g, lib).is_err_and(|e| e.iter().any(|e| e.why == mr_core::Why::PartsNotGiven));
    let once = |seed: &u64, lib: &Library| draws(lib, *seed, INSTANCES).next().is_some_and(|g| refused(&g, lib));
    let mut lib = mr_parts::library();
    println!("of the library itself: {} of {SEEDS} seeds", (0..SEEDS).filter(|s| once(s, &lib)).count());
    for (_, make) in lib.nodes_mut() {
        let own = make.clone();
        *make = mr_core::node_maker(move || {
            let mut c = own();
            c.outputs.iter_mut().for_each(|o| o.gives.clear());
            c
        });
    }
    let seeds: Vec<u64> = (0..20 * SEEDS).filter(|s| once(s, &lib)).take(REFUSED).collect();
    println!("planted: seeds {seeds:?} refused at first");
    assert_eq!(seeds.len(), REFUSED);
    for seed in seeds {
        let g = sample(&lib, seed);
        assert_eq!(g, sample(&lib, seed), "seed {seed} draws the same pipeline twice");
        assert!(!refused(&g, &lib), "seed {seed}: kept, and refused\n{g}");
    }
}

/// A node more changes the pipelines it is drawn into and no other: planted, copies of a
/// technique (as many as its type has nodes, so that some are drawn) and of a
/// generator its type then lists too. Every attempt at a pipeline not holding a copy is the one
/// drawn without them, and no pipeline changes for a generator more, which is an input node as
/// those before it.
#[test]
fn a_node_more_changes_only_the_pipelines_it_is_drawn_into() {
    let lib = mr_parts::library();
    let made = lib.made();
    let of = |m: Meaning| made.parts.iter().find(|p| p.meaning == Some(m) && p.node.outputs[0].stored.is_some()).expect("such a part");
    let changed = |more: &Library| {
        let holds = |g: &BuiltPipeline| g.instances.iter().any(|n| n.node.starts_with("planted_more"));
        let mut changed = 0;
        for seed in 0..SEEDS {
            for (now, was) in draws(more, seed, INSTANCES).zip(draws(&lib, seed, INSTANCES)).take(2) {
                assert!(now == was || holds(&now), "seed {seed}: changed, and holds no copy\n{was}\n{now}");
            }
            changed += usize::from(sample(more, seed) != sample(&lib, seed));
        }
        changed
    };
    let technique = of(Meaning::Compared);
    let copies = made.of_type(made.type_name(technique).unwrap()).count();
    let mut more = lib.clone();
    let make = lib.listed(technique.name).unwrap().1.clone();
    more.nodes_mut().extend((0..copies).map(|i| (&*format!("planted_more_{i}").leak(), make.clone())));
    let n = changed(&more);
    println!("{copies} copies of `{}` more: {n} of {SEEDS} pipelines changed, each holding one", technique.name);
    assert!(n > 0, "no copy drawn");

    let generator = of(Meaning::Generator);
    let ty = generator.node.outputs[0].typed();
    let mut more = lib.clone();
    let make = lib.listed(generator.name).unwrap().1.clone();
    more.nodes_mut().insert(0, ("planted_more", make));
    let listing = move |p: &mut Port| {
        if p.typed() == ty {
            p.generators = Box::leak([&["planted_more"], p.generators].concat().into_boxed_slice());
        }
    };
    more.edges_mut().iter_mut().flat_map(|(_, ports)| ports).for_each(listing);
    for (_, make) in more.nodes_mut() {
        let own = make.clone();
        *make = mr_core::node_maker(move || {
            let mut c = own();
            c.inputs.iter_mut().for_each(listing);
            c
        });
    }
    assert_eq!(changed(&more), 0, "a generator more");
}
