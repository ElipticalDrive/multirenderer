//! A renderer built as a box in the tests, its picture made on a GPU: ray queries answered there
//! and shaded there; the hits are an output of it too.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesVolume, FaintestLights, QueryHits, Shading, ViewCamera, ViewReaches, VolumeQuery,
};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let gpu = s.unit(&["gpu"]).named("gpu");
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200).field("lighting", 1);
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam").within(gpu);
        let store = s.add(ChangesVolume::DenseGrid).named("store").within(gpu);
        let walk = s.add(VolumeQuery::Dda).named("walk").within(gpu);
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let prim = s.add(QueryHits::Primary).named("prim").within(gpu);
        let faintest = s.add(FaintestLights::LeastLight).named("faintest").within(gpu);
        let shade = s.add(Shading::FaceShade).named("shade").within(gpu);
        cam.view(view);
        store.changes(world);
        walk.volume(store.volume);
        prim.query(walk.query);
        prim.camera(cam.camera);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        shade.hits(prim.hits);
        shade.materials(world);
        shade.sky(world);
        shade.lights(world);
        shade.view(view);
        shade.faintest(faintest.faintest);
        s.output(shade.colour).named("image");
        s.output(prim.hits).named("hits");
    }
}
