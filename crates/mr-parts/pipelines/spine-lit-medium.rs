//! The spine seen through the world's media lit by its lights: light shafts by lit_medium over the
//! stretches of the camera's rays through_media walks. The share of each light a hit or a point of
//! a medium sees is found by one node, by shadow rays through the same walk.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesVolume, DirectLights, FaintestLights, LightReaches, LightShares, LitShading,
    MediaReaches, Medium, MediumStretches, QueryHits, SideLights, SurfaceColours, ViewCamera,
    ViewReaches, VolumeQuery,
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
        let media_reach = s.add(MediaReaches::FarthestMedia).named("media_reach");
        let prim = s.add(QueryHits::Primary).named("prim");
        let share = s.add(LightShares::LightRays).named("share");
        let surface = s.add(SurfaceColours::MaterialColour).named("surface");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let direct = s.add(DirectLights::LightsSummed).named("direct");
        let side = s.add(SideLights::SkySide).named("side");
        let shade = s.add(LitShading::LitShade).named("shade");
        let shafts = s.add(MediumStretches::LitMedium).named("shafts");
        let seen = s.add(Medium::ThroughMedia).named("seen");
        cam.view(view);
        store.changes(world);
        walk.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        share.hits(prim.hits);
        share.camera(cam.camera);
        share.lights(world);
        share.query(walk.query);
        share.view(view);
        share.light_reach(light_reach.light_reach);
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
        shade.hits(prim.hits);
        shade.sky(world);
        shade.surface(surface.surface);
        shade.direct(direct.direct);
        shade.side(side.side);
        shade.camera(cam.camera);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        shade.view(view);
        shafts.media(world);
        shafts.view(view);
        shafts.faintest(faintest.faintest);
        shafts.camera(cam.camera);
        shafts.sky(world);
        shafts.lights(world);
        shafts.light_textures(world);
        shafts.share(share.share);
        seen.colour(shade.colour);
        seen.view(view);
        seen.media_reach(media_reach.media_reach);
        seen.camera(cam.camera);
        seen.query(walk.query);
        seen.stretch(shafts.stretch);
        seen.pictures(world);
        seen.transmission(world);
        s.output(seen.colour).named("image");
    }
}
