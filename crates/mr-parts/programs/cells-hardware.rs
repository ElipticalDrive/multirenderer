//! Ray queries answered by the GPU's ray-query hardware: one box per non-empty cell in an
//! acceleration structure, each box met exactly.
use mr_core::structure::{Build, Structure};
use mr_parts::parts::{ChangesQuery, QueryHits, Shading, ViewCamera};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Structure) {
        let gpu = s.unit(&["gpu"]).named("gpu");
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200);
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let cells = s.add(ChangesQuery::HardwareCellQuery).named("cells");
        let prim = s.add(QueryHits::Primary).named("prim").within(gpu);
        let shade = s.add(Shading::FaceShade).named("shade").within(gpu);
        cam.view(view);
        cells.changes(world);
        prim.query(cells.query);
        prim.camera(cam.camera);
        shade.hits(prim.hits);
        shade.materials(world);
        shade.sky(world);
        shade.lights(world);
        prim.view(view);
        shade.view(view);
        s.output(shade.colour).named("image");
    }
}
