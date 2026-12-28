//! The spine through panes: the walk of cells (where a ray leaves a cell given by its type),
//! primary rays, the share of each light by rays through the panes, per colour, and shading front
//! to back through surfaces letting light through, the walk asked again behind each.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesQuery, DirectLights, FaintestLights, LightShares, LitShading, QueryHits, SideLights,
    SurfaceColours, ViewCamera,
};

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
            .field("coloured_shadows", 1);
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let cells = s.add(ChangesQuery::CellWalk).named("cells");
        let rays = s.add(QueryHits::Primary).named("rays");
        let share = s.add(LightShares::LightRays).named("share");
        let surface = s.add(SurfaceColours::MaterialColour).named("surface");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let direct = s.add(DirectLights::LightsSummed).named("direct");
        let side = s.add(SideLights::SkySide).named("side");
        let shade = s.add(LitShading::LitShade).named("shade");
        cam.view(view);
        cells.changes(world);
        rays.camera(cam.camera);
        rays.query(cells.query);
        rays.view(view);
        share.hits(rays.hits);
        share.camera(cam.camera);
        share.lights(world);
        share.query(cells.query);
        share.pictures(world);
        share.transmission(world);
        share.view(view);
        surface.materials(world);
        surface.pictures(world);
        surface.view(view);
        direct.lights(world);
        direct.light_textures(world);
        direct.share(share.share);
        direct.view(view);
        direct.faintest(faintest.faintest);
        side.sky(world);
        side.lights(world);
        side.view(view);
        side.faintest(faintest.faintest);
        shade.hits(rays.hits);
        shade.sky(world);
        shade.surface(surface.surface);
        shade.direct(direct.direct);
        shade.side(side.side);
        shade.pictures(world);
        shade.transmission(world);
        shade.camera(cam.camera);
        shade.query(cells.query);
        shade.view(view);
        s.output(shade.colour).named("image");
    }
}
