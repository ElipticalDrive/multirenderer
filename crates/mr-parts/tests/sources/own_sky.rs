//! A renderer built through its host in the tests with a source of its own: the faces of
//! `own.rs`'s renderer lit by `own_sky`, a source this program defines (a still evening sky,
//! reading nothing), beside the world's ambient light, not by the world's own sky, and taken
//! along a curve of its own, `own_curve`.
use std::any::TypeId;

use mr_core::{
    Component, Domain, DynNode, FnDecl, Io, structure::{Build, Structure}, OutputRole,
};
use mr_parts::{
    edges::the_world::{self, lighting::sky::Lights},
    nodes::lights_source::LightsSource,
};

mr_core::roles! { out { sky } }

#[allow(dead_code)]
#[path = "own.rs"]
pub mod own;

/// The sky `own_sky` gives: an evening's, its light on faces stronger from above.
pub fn lights() -> Lights {
    Lights { sky: [0.8, 0.55, 0.35], sides: [0.2, 0.2, 0.35, 0.05, 0.25, 0.15] }
}

/// A node of `own_sky`.
struct Sky;

impl DynNode for Sky {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write::<Lights>(Out::sky, lights());
    }
}

/// The source this program defines: the sky, the same every frame.
pub fn sky() -> Component {
    Component {
        is: Some(TypeId::of::<LightsSource>()),
        outputs: vec![the_world::port(Out::sky).gives("lighting.sky")],
        functions: vec![FnDecl {
            writes: vec![Out::sky.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("lights", Domain::Once)
        }],
        meta: &[("is", "technique")],
        ..Component::new("A still evening sky, its light on faces stronger from above.", mr_core::node_maker(|_| Box::new(Sky)))
    }
}

/// The renderer: its colours taken along `own_curve`.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Structure) {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200).field("lighting", 1);
        let world = s.input("world").named("world");
        let cam = s.node("pinhole_camera").named("cam");
        let exposed = s.node("exposed_faces").named("exposed");
        let raster = s.node("face_raster").named("raster");
        let shade = s.node("face_shade").named("shade");
        let sky = s.own_node("own_sky", sky).named("sky");
        let curve = s.own_node("own_curve", own::component).named("curve").knob("white", own::WHITE);
        cam.read("view", view);
        exposed.read("changes", world);
        raster.read("camera", cam.out("camera"));
        raster.read("faces", exposed.out("faces"));
        shade.read("hits", raster.out("hits"));
        shade.read("materials", world);
        shade.read("lights", world);
        shade.read("sky", sky.out("sky"));
        raster.read("view", view);
        shade.read("view", view);
        curve.read("colour", shade.out("colour"));
        curve.read("view", view);
        s.output(shade.out("colour")).named("image");
        s.output(curve.out("colour")).named("toned");
    }
}
