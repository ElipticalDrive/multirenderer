//! Quadtree discovery: screen tiles split round by round (the discoverer's children come back to
//! its own tiles, iterated) until single pixels, which ask the walk.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesVolume, FaintestLights, LightsOfDay, Shading, TiledHits, ViewCamera, ViewReaches,
    ViewTiles, VolumeQuery, WorldSource,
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
        let seed = s.add(ViewTiles::ScreenTiles).named("seed");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let disc = s.add(TiledHits::QuadtreeDiscover).named("disc");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade");
        cam.view(view);
        day.lights(world.lights);
        store.changes(world.cells);
        walk.volume(store.volume);
        disc.volume(store.volume);
        disc.camera(cam.camera);
        disc.query(walk.query);
        disc.first(seed.tiles);
        disc.tiles(disc.children.iterated());
        shade.hits(disc.hits);
        shade.materials(world.colours);
        shade.sky(world.sky);
        shade.lights(day.lights);
        seed.view(view);
        disc.view(view);
        disc.view_reach(view_reach.view_reach);
        shade.view(view);
        shade.faintest(faintest.faintest);
        s.output(shade.colour).named("image");
    }
}
