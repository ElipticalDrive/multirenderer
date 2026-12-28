//! Rasterised faces: the world's exposed faces scattered into the screen, nearest wins, then
//! shading by face direction.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesFaces, FaceHits, FaintestLights, LightsOfDay, Shading, ViewCamera, ViewReaches,
    WorldSource,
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
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let exposed = s.add(ChangesFaces::ExposedFaces).named("exposed");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let raster = s.add(FaceHits::FaceRaster).named("raster");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade");
        cam.view(view);
        day.lights(world.lights);
        exposed.changes(world.cells);
        raster.camera(cam.camera);
        raster.faces(exposed.faces);
        shade.hits(raster.hits);
        shade.materials(world.colours);
        shade.sky(world.sky);
        shade.lights(day.lights);
        raster.view(view);
        raster.view_reach(view_reach.view_reach);
        shade.view(view);
        shade.faintest(faintest.faintest);
        s.output(shade.colour).named("image");
    }
}
