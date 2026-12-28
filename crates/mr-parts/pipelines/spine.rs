//! The spine: a camera and a world, one voxel storage, a walk, primary rays, and shading under the
//! world's lights and sky, the share of each light a hit sees found by rays through the same walk.
//! Where the view asks for occlusion or bounces, how open the sky is at a hit and the light
//! arriving there from other surfaces are found by rays too. Where it asks for transparency, all of
//! them go on through surfaces letting light through.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ArrivingLights, ChangesVolume, DirectLights, FaintestLights, LightReaches, LightShares,
    LitShading, QueryHits, SideLights, SkyOpennesses, SurfaceColours, ViewCamera, ViewReaches,
    VolumeQuery,
};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200);
        let world = s.input("world").named("world");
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
        store.changes(world);
        walk.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        share.hits(prim.hits);
        share.camera(cam.camera);
        share.lights(world);
        share.query(walk.query);
        share.transmission(world);
        share.view(view);
        share.light_reach(light_reach.light_reach);
        openness.query(walk.query);
        openness.transmission(world);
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
        arriving.transmission(world);
        arriving.view(view);
        arriving.light_reach(light_reach.light_reach);
        shade.hits(prim.hits);
        shade.sky(world);
        shade.surface(surface.surface);
        shade.direct(direct.direct);
        shade.side(side.side);
        shade.camera(cam.camera);
        shade.openness(openness.openness);
        shade.arriving(arriving.arriving);
        shade.query(walk.query);
        shade.transmission(world);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        shade.view(view);
        shade.view_reach(view_reach.view_reach);
        s.output(shade.colour).named("image");
    }
}
