//! One world found two ways at once: by a ray per pixel through its cells and by drawing its
//! faces, each shaded alike and handed out as a picture of its own, `rays` and `raster`, to be
//! held against each other. Nothing is lost by either.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesFaces, ChangesVolume, FaceHits, FaintestLights, QueryHits, Shading, ViewCamera,
    ViewReaches, VolumeQuery,
};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200);
        let world = s.input("world").named("world");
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
        store.changes(world);
        walk.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        exposed.changes(world);
        raster.camera(cam.camera);
        raster.faces(exposed.faces);
        raster.view(view);
        raster.view_reach(view_reach.view_reach);
        cast.hits(prim.hits);
        cast.materials(world);
        cast.sky(world);
        cast.lights(world);
        cast.view(view);
        cast.faintest(faintest.faintest);
        drawn.hits(raster.hits);
        drawn.materials(world);
        drawn.sky(world);
        drawn.lights(world);
        drawn.view(view);
        drawn.faintest(faintest.faintest);
        s.output(cast.colour).named("rays");
        s.output(drawn.colour).named("raster");
    }
}
