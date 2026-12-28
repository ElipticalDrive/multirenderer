//! The spine shaded by face direction, with textures: a picture on the sides of blocks' materials,
//! the texel at the place hit in place of the flat colour (pictures fed by the world of textured
//! blocks).
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesVolume, FaintestLights, LightsOfDay, QueryHits, Shading, ViewCamera, ViewReaches,
    VolumeQuery, WorldSource,
};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s.input("camera data")
            .named("view")
            .field("w", 320)
            .field("h", 200)
            .field("textures", 1);
        let world = s.add(WorldSource::Textured).named("world");
        let day = s.add(LightsOfDay::SunAtHour).named("day");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let prim = s.add(QueryHits::Primary).named("prim");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade");
        cam.view(view);
        day.lights(world.lights);
        store.changes(world.cells);
        walk.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        shade.hits(prim.hits);
        shade.materials(world.colours);
        shade.sky(world.sky);
        shade.lights(day.lights);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        shade.view(view);
        shade.faintest(faintest.faintest);
        shade.pictures(world.pictures);
        s.output(shade.colour).named("image");
    }
}
