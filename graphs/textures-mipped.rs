//! Textures read at the size they are seen: every texture's smaller copies made once by a node of
//! their own, the shading reading the copies whose texels are as large as the pixel's footprint.
//! Lossy: a texture seen at a slant is blurred along its long side unless more samples are asked
//! for.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesVolume, FaintestLights, PicturesLevels, QueryHits, Shading, ViewCamera, ViewReaches,
    VolumeQuery,
};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s
            .input("camera data")
            .named("view")
            .field("w", 320)
            .field("h", 200)
            .field("textures", 1)
            .field("mip_levels", 1)
            .field("footprint", 1);
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let prim = s.add(QueryHits::Primary).named("prim");
        let levels = s.add(PicturesLevels::PictureLevels).named("levels");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade");
        cam.view(view);
        store.changes(world);
        walk.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        levels.pictures(world);
        shade.hits(prim.hits);
        shade.materials(world);
        shade.sky(world);
        shade.lights(world);
        shade.view(view);
        shade.faintest(faintest.faintest);
        shade.pictures(world);
        shade.levels(levels.levels);
        s.output(shade.colour).named("image");
    }
}
