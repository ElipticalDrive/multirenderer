//! The spine through panes: the walk of cells (where a ray leaves a cell given by its type),
//! primary rays, the share of each light by rays through the panes, per colour, and shading front
//! to back through surfaces letting light through, the walk asked again behind each.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesQuery, DirectLights, FaintestLights, LightReaches, LightShares, LightsOfDay, LitShading,
    QueryHits, SideLights, SurfaceColours, ViewCamera, ViewReaches, WorldSource,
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
        let world = s.add(WorldSource::GlassShell).named("world");
        let day = s.add(LightsOfDay::SunAtHour).named("day");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let cells = s.add(ChangesQuery::CellWalk).named("cells");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let light_reach = s.add(LightReaches::FarthestShadow).named("light_reach");
        let rays = s.add(QueryHits::Primary).named("rays");
        let share = s.add(LightShares::LightRays).named("share");
        let surface = s.add(SurfaceColours::MaterialColour).named("surface");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let direct = s.add(DirectLights::LightsSummed).named("direct");
        let side = s.add(SideLights::SkySide).named("side");
        let shade = s.add(LitShading::LitShade).named("shade");
        cam.view(view);
        day.lights(world.lights);
        cells.changes(world.cells);
        rays.camera(cam.camera);
        rays.query(cells.query);
        rays.view(view);
        rays.view_reach(view_reach.view_reach);
        share.hits(rays.hits);
        share.camera(cam.camera);
        share.lights(day.lights);
        share.query(cells.query);
        share.pictures(world.pictures);
        share.transmission(world.transmission);
        share.view(view);
        share.light_reach(light_reach.light_reach);
        surface.materials(world.colours);
        surface.pictures(world.pictures);
        surface.view(view);
        direct.lights(day.lights);
        direct.light_textures(world.pictures);
        direct.share(share.share);
        direct.view(view);
        direct.faintest(faintest.faintest);
        side.sky(world.sky);
        side.lights(day.lights);
        side.view(view);
        side.faintest(faintest.faintest);
        shade.hits(rays.hits);
        shade.sky(world.sky);
        shade.surface(surface.surface);
        shade.direct(direct.direct);
        shade.side(side.side);
        shade.pictures(world.pictures);
        shade.transmission(world.transmission);
        shade.camera(cam.camera);
        shade.query(cells.query);
        shade.view(view);
        shade.view_reach(view_reach.view_reach);
        s.output(shade.colour).named("image");
    }
}
