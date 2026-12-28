//! A renderer built through its host in the tests: the world's exposed faces scattered, nearest
//! wins, then shaded.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{ChangesFaces, FaceHits, FaintestLights, Shading, ViewCamera, ViewReaches};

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
            .field("lighting", 1);
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let exposed = s.add(ChangesFaces::ExposedFaces).named("exposed");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let raster = s.add(FaceHits::FaceRaster).named("raster");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade");
        cam.view(view);
        exposed.changes(world);
        raster.camera(cam.camera);
        raster.faces(exposed.faces);
        shade.hits(raster.hits);
        shade.materials(world);
        shade.sky(world);
        shade.lights(world);
        raster.view(view);
        raster.view_reach(view_reach.view_reach);
        shade.view(view);
        shade.faintest(faintest.faintest);
        s.output(shade.colour).named("image");
    }
}
