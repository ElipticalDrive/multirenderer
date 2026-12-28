//! A mesh standing many times in a world of cells: one hierarchy over the mesh, one over its
//! copies, a ray carried into each copy's own space, the nearer of mesh and cells kept. A copy
//! costs its twelve numbers. The mesh and where its copies stand enter as inputs (here one
//! triangle, moved once). Nothing is lost but rounding.
use mr_core::pipeline::{Build, Pipeline};
use mr_parts::parts::{
    ChangesVolume, FaintestLights, LightsOfDay, QueryHits, QueryPair, Shading, TrianglesQuery,
    ViewCamera, ViewReaches, VolumeQuery, WorldSource,
};

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200);
        let mesh = s
            .input("triangles")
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
        let copies = s
            .input("instances")
            .named("copies")
            .field("m00", 1)
            .field("m11", 1)
            .field("m22", 1)
            .field("m03", 3)
            .field("m13", 2)
            .field("m23", -3);
        let world = s.add(WorldSource::Forest).named("world");
        let day = s.add(LightsOfDay::SunAtHour).named("day");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        let tris = s.add(TrianglesQuery::TriangleBvh).named("tris");
        let join = s.add(QueryPair::QueryJoin).named("join");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let prim = s.add(QueryHits::Primary).named("prim");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade");
        cam.view(view);
        day.lights(world.lights);
        store.changes(world.cells);
        walk.volume(store.volume);
        tris.triangles(mesh);
        tris.instances(copies);
        join.query(walk.query.numbered(0));
        join.query(tris.query.numbered(1));
        prim.camera(cam.camera);
        prim.query(join.query);
        prim.view(view);
        prim.view_reach(view_reach.view_reach);
        shade.hits(prim.hits);
        shade.materials(world.colours);
        shade.sky(world.sky);
        shade.lights(day.lights);
        shade.view(view);
        shade.faintest(faintest.faintest);
        s.output(shade.colour).named("image");
    }
}
