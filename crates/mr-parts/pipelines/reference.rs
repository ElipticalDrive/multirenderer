//! The reference nodes as a renderer of their own: reference nodes only (the camera, the
//! cells kept from the world's changes and each ray met with the nearest, each pixel's camera ray
//! asked, a colour per material under the world's lights).
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{ChangesQuery, FaintestLights, QueryHits, Shading, ViewCamera, ViewReaches};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200);
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeReference).named("cam");
        let cells = s.add(ChangesQuery::CellWalk).named("cells");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let rays = s.add(QueryHits::PixelRays).named("rays");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::MaterialShade).named("shade");
        cam.view(view);
        cells.changes(world);
        rays.camera(cam.camera);
        rays.query(cells.query);
        rays.view(view);
        rays.view_reach(view_reach.view_reach);
        shade.hits(rays.hits);
        shade.materials(world);
        shade.sky(world);
        shade.lights(world);
        shade.view(view);
        shade.faintest(faintest.faintest);
        s.output(shade.colour).named("image");
    }
}
