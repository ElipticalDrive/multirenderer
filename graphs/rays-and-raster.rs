//! One world found two ways at once: by a ray per pixel through its cells and by drawing its
//! faces, each shaded alike and handed out as a picture of its own, `rays` and `raster`, to be
//! held against each other. Nothing is lost by either.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesFaces, ChangesVolume, FaceHits, FaintestLights, LightsOfDay, QueryHits, Shading,
    ViewCamera, ViewReaches, VolumeQuery, WorldSource,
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
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let prim = s.add(QueryHits::Primary).named("prim");
        let exposed = s.add(ChangesFaces::ExposedFaces).named("exposed");
        let raster = s.add(FaceHits::FaceRaster).named("raster");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let cast = s.add(Shading::FaceShade).named("cast");
        let drawn = s.add(Shading::FaceShade).named("drawn");
        cam.view(view);
        day.lights(world.lights);
        store.changes(world.cells);
        walk.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        exposed.changes(world.cells);
        raster.camera(cam.camera);
        raster.faces(exposed.faces);
        raster.view(view);
        raster.view_reach(view_reach.view_reach);
        cast.hits(prim.hits);
        cast.materials(world.colours);
        cast.sky(world.sky);
        cast.lights(day.lights);
        cast.view(view);
        cast.faintest(faintest.faintest);
        drawn.hits(raster.hits);
        drawn.materials(world.colours);
        drawn.sky(world.sky);
        drawn.lights(day.lights);
        drawn.view(view);
        drawn.faintest(faintest.faintest);
        s.output(cast.colour).named("rays");
        s.output(drawn.colour).named("raster");
    }
}
