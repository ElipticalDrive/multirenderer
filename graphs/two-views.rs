//! One world, two cameras: the picture and beside it a map, seen straight down by parallel rays,
//! both asking the one walk through the one store. Two outputs, `image` and `map`, each of its own
//! view input. Nothing is lost.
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
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200);
        let world = s.add(WorldSource::Forest).named("world");
        let day = s.add(LightsOfDay::SunAtHour).named("day");
        let above = s
            .input("camera data")
            .named("above")
            .field("w", 160)
            .field("h", 160)
            .field("x", 16)
            .field("y", 60)
            .field("z", 16)
            .field("tx", 16)
            .field("ty", 0)
            .field("tz", 16.01)
            .field("height", 40);
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let over = s.add(ViewCamera::OrthographicCamera).named("over");
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let prim = s.add(QueryHits::Primary).named("prim");
        let down = s.add(QueryHits::Primary).named("down");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade");
        let drawn = s.add(Shading::FaceShade).named("drawn");
        cam.view(view);
        day.lights(world.lights);
        store.changes(world.cells);
        walk.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        over.view(above);
        down.camera(over.camera);
        down.query(walk.query);
        down.view(above);
        down.view_reach(view_reach.view_reach);
        shade.hits(prim.hits);
        shade.materials(world.colours);
        shade.sky(world.sky);
        shade.lights(day.lights);
        shade.view(view);
        shade.faintest(faintest.faintest);
        drawn.hits(down.hits);
        drawn.materials(world.colours);
        drawn.sky(world.sky);
        drawn.lights(day.lights);
        drawn.view(above);
        drawn.faintest(faintest.faintest);
        s.output(shade.colour).named("image");
        s.output(drawn.colour).named("map");
    }
}
