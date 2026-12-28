//! A mesh alone (spine-mesh without the voxels): the camera, the triangles from an input
//! node asked by the brute-force triangle query, its hits given their place in the texture map
//! (where the view asks for textures on meshes), primary rays, shading.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    FaintestLights, LightsOfDay, MappedQuery, QueryHits, Shading, TrianglesQuery, ViewCamera,
    ViewReaches, WorldSource,
};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200);
        let mesh = s.input("triangles")
            .named("mesh")
            .field("ax", 6)
            .field("ay", 1)
            .field("az", 6)
            .field("bx", 14)
            .field("by", 9)
            .field("bz", 4)
            .field("cx", 4)
            .field("cy", 7)
            .field("cz", 14)
            .field("material", 6);
        let world = s.add(WorldSource::Forest).named("world");
        let day = s.add(LightsOfDay::SunAtHour).named("day");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let tris = s.add(TrianglesQuery::TriangleQuery).named("tris");
        let mapped = s.add(MappedQuery::MappedByWeights).named("mapped");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let prim = s.add(QueryHits::Primary).named("prim");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade");
        cam.view(view);
        day.lights(world.lights);
        tris.triangles(mesh);
        mapped.inner(tris.query);
        mapped.triangles(mesh);
        mapped.view(view);
        prim.camera(cam.camera);
        prim.query(mapped.query);
        shade.hits(prim.hits);
        shade.materials(world.colours);
        shade.sky(world.sky);
        shade.lights(day.lights);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        shade.view(view);
        shade.faintest(faintest.faintest);
        s.output(shade.colour).named("image");
    }
}
