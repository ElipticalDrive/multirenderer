//! The spine: a camera and a world, one voxel storage, a walk, primary rays, and shading under the
//! world's lights and sky, the share of each light a hit sees found by rays through the same walk.
//! Where the view asks for occlusion or bounces, how open the sky is at a hit and the light
//! arriving there from other surfaces are found by rays too. Where it asks for transparency, all of
//! them go on through surfaces letting light through.
use mr_core::structure::{Build, Structure};
use mr_parts::parts::{
    ArrivingLights, ChangesVolume, LightShares, LitShading, QueryHits, SkyOpennesses, ViewCamera,
    VolumeQuery,
};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Structure) {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200);
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        let prim = s.add(QueryHits::Primary).named("prim");
        let share = s.add(LightShares::LightRays).named("share");
        let openness = s.add(SkyOpennesses::AmbientOcclusion).named("openness");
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
        openness.query(walk.query);
        openness.transmission(world);
        openness.view(view);
        arriving.materials(world);
        arriving.sky(world);
        arriving.lights(world);
        arriving.light_textures(world);
        arriving.query(walk.query);
        arriving.share(share.share);
        arriving.transmission(world);
        arriving.view(view);
        shade.hits(prim.hits);
        shade.materials(world);
        shade.sky(world);
        shade.lights(world);
        shade.light_textures(world);
        shade.camera(cam.camera);
        shade.share(share.share);
        shade.openness(openness.openness);
        shade.arriving(arriving.arriving);
        shade.query(walk.query);
        shade.transmission(world);
        prim.view(view);
        shade.view(view);
        s.output(shade.colour).named("image");
    }
}
