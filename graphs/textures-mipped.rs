//! Textures read at the size they are seen: every texture's smaller copies made once by a node of
//! their own, the shading reading the copies whose texels are as large as the pixel's footprint.
//! Lossy: a texture seen at a slant is blurred along its long side unless more samples are asked
//! for.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesVolume, FaintestLights, LightsOfDay, PicturesLevels, QueryHits, Shading, ViewCamera,
    ViewReaches, VolumeQuery, WorldSource,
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
        let world = s.add(WorldSource::Forest).named("world");
        let day = s.add(LightsOfDay::SunAtHour).named("day");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let prim = s.add(QueryHits::Primary).named("prim");
        let levels = s.add(PicturesLevels::PictureLevels).named("levels");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade");
        cam.view(view);
        day.lights(world.lights);
        store.changes(world.cells);
        walk.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        levels.pictures(world.pictures);
        shade.hits(prim.hits);
        shade.materials(world.colours);
        shade.sky(world.sky);
        shade.lights(day.lights);
        shade.view(view);
        shade.faintest(faintest.faintest);
        shade.pictures(world.pictures);
        shade.levels(levels.levels);
        s.output(shade.colour).named("image");
    }
}
