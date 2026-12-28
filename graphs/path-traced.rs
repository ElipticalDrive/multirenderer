//! Light followed by chance, gathered over runs: rays moved within their pixels and one bounce to
//! the light other surfaces send, both drawn anew each run, a ray to each light, and without
//! bounces how open the sky is along directions that stay, averaged with the runs before over a
//! late edge. Lossy: one bounce and no more, noise that the averaging lessens and never ends (the
//! less a new run weighs in `kept`, the calmer), and a trail behind what moves.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ArrivingLights, ChangesVolume, ColourHistory, DirectLights, FaintestLights, LightShares,
    LitShading, QueryHits, SideLights, SkyOpennesses, SurfaceColours, ViewCamera, VolumeQuery,
};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s
            .input("camera data")
            .named("view")
            .field("w", 320)
            .field("h", 200)
            .field("bounces", 1)
            .field("occlusion", 1);
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        let rays = s.add(QueryHits::JitteredRays).named("rays");
        let share = s.add(LightShares::LightRays).named("share");
        let openness = s.add(SkyOpennesses::AmbientOcclusion).named("openness");
        let surface = s.add(SurfaceColours::MaterialColour).named("surface");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let direct = s.add(DirectLights::LightsSummed).named("direct");
        let side = s.add(SideLights::SkySide).named("side");
        let arriving = s.add(ArrivingLights::BounceRays).named("arriving");
        let shade = s.add(LitShading::LitShade).named("shade");
        let kept = s.add(ColourHistory::TemporalAccumulate).named("kept");
        cam.view(view);
        store.changes(world);
        walk.volume(store.volume);
        rays.camera(cam.camera);
        rays.query(walk.query);
        rays.view(view);
        openness.query(walk.query);
        openness.view(view);
        surface.materials(world);
        surface.view(view);
        direct.lights(world);
        direct.light_textures(world);
        direct.share(share.share);
        direct.view(view);
        direct.faintest(faintest.faintest);
        side.sky(world);
        side.lights(world);
        side.view(view);
        side.faintest(faintest.faintest);
        arriving.sky(world);
        arriving.surface(surface.surface);
        arriving.direct(direct.direct);
        arriving.side(side.side);
        arriving.query(walk.query);
        arriving.view(view);
        share.hits(rays.hits);
        share.camera(rays.camera);
        share.lights(world);
        share.query(walk.query);
        share.view(view);
        shade.hits(rays.hits);
        shade.sky(world);
        shade.surface(surface.surface);
        shade.direct(direct.direct);
        shade.side(side.side);
        shade.camera(rays.camera);
        shade.query(walk.query);
        shade.view(view);
        shade.openness(openness.openness);
        shade.arriving(arriving.arriving);
        kept.colour(shade.colour);
        kept.last(kept.colour.late());
        kept.view(view);
        s.output(kept.colour).named("image");
    }
}
