//! Ray queries answered by the GPU's ray-query hardware: one box per non-empty cell in an
//! acceleration structure, each box met exactly. It holds its world: a forest.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesQuery, FaintestLights, LightsOfDay, QueryHits, Shading, ViewCamera, ViewReaches,
    WorldSource,
};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let gpu = s.unit(&["gpu"]).named("gpu");
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200);
        let world = s.add(WorldSource::Forest).named("world");
        let day = s.add(LightsOfDay::SunAtHour).named("day");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let cells = s.add(ChangesQuery::HardwareCellQuery).named("cells");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let prim = s.add(QueryHits::Primary).named("prim").within(gpu);
        let faintest = s.add(FaintestLights::LeastLight).named("faintest").within(gpu);
        let shade = s.add(Shading::FaceShade).named("shade").within(gpu);
        cam.view(view);
        day.lights(world.lights);
        cells.changes(world.cells);
        prim.query(cells.query);
        prim.camera(cam.camera);
        shade.hits(prim.hits);
        shade.materials(world.colours);
        shade.sky(world.sky);
        shade.lights(day.lights);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        shade.view(view);
        shade.faintest(faintest.faintest);
        s.output(shade.colour).named("image");
    }
}
