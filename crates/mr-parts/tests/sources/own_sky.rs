//! A renderer built through its host in the tests with a source of its own: the faces of
//! `own.rs`'s renderer lit by `own_sky`, a source this pipeline defines (a still evening sky,
//! reading nothing), beside the world's ambient light, not by the world's own sky, and taken
//! along a curve of its own, `own_curve`.
use std::any::TypeId;

use mr_core::{
    Node, Domain, DynInstance, FnDecl, Io, pipeline::{Build, Pipeline}, OutputRole,
};
use mr_parts::{
    edges::the_world::{self, lighting::sky::Lights},
    nodes::lights_source,
};
use mr_parts::parts::{ChangesFaces, FaceHits, FaintestLights, Shading, ViewCamera, ViewReaches, WorldSource};

mr_core::roles! { in { colour, view } out { sky, colour } }

#[allow(dead_code)]
#[path = "own.rs"]
pub mod own;

/// The sky `own_sky` gives: an evening's, its light on faces stronger from above.
pub fn lights() -> Lights {
    Lights { sky: [0.8, 0.55, 0.35], sides: [0.2, 0.2, 0.35, 0.05, 0.25, 0.15] }
}

/// A node of `own_sky`.
struct Sky;

impl DynInstance for Sky {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write::<Lights>(Out::sky, lights());
    }
}

/// The source this pipeline defines: the sky, the same every run.
pub fn sky() -> Node {
    Node {
        is: Some(TypeId::of::<lights_source::In>()),
        outputs: vec![the_world::port(Out::sky).gives("lighting.sky")],
        functions: vec![FnDecl {
            writes: vec![Out::sky.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("lights", Domain::Once)
        }],
        doc: "A still evening sky, its light on faces stronger from above.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Sky)))
    }
}

/// The renderer: its colours taken along `own_curve`.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200).field("lighting", 1);
        let world = s.add(WorldSource::Forest).named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let exposed = s.add(ChangesFaces::ExposedFaces).named("exposed");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let raster = s.add(FaceHits::FaceRaster).named("raster");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade");
        let sky = s.own_instance("own_sky", sky).named("sky");
        let curve = s.own_instance("own_curve", own::node).named("curve").knob("white", own::WHITE);
        cam.view(view);
        exposed.changes(world.cells);
        raster.camera(cam.camera);
        raster.faces(exposed.faces);
        shade.hits(raster.hits);
        shade.materials(world.colours);
        shade.lights(world.lights);
        shade.sky(sky.out(Out::sky));
        raster.view(view);
        raster.view_reach(view_reach.view_reach);
        shade.view(view);
        shade.faintest(faintest.faintest);
        curve.read(In::colour, shade.colour);
        curve.read(In::view, view);
        s.output(shade.colour).named("image");
        s.output(curve.out(Out::colour)).named("toned");
    }
}
