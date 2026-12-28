//! A renderer built as a box in the tests: the world's exposed faces scattered, nearest wins, then
//! shaded, and the picture handed on by a node of its own that crashes when its knob says so.
use std::any::TypeId;

use mr_core::{
    DynInstance, FnDecl, Io, KnobDecl, Node,
    pipeline::{Build, Pipeline},
};
use mr_parts::{
    edges::{camera_data, field},
    image::Rgb,
    nodes::tone::{In, Out, Tone},
    parts::{self, ChangesFaces, FaceHits, Shading, ViewCamera},
};

/// A node of `crashing`: whether it crashes, by its knob.
struct NodeInstance(bool);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        assert!(!self.0, "crashed as its knob says");
        field::map::run(self, io, (In::colour, Out::colour), |_, _, _, c: &Rgb| *c);
    }
}

/// The node this pipeline defines: its input as it is.
fn node() -> Node {
    let crash = KnobDecl { name: "crash", default: Some(0.0), doc: "1: it crashes when next called", range: Some((0.0, 1.0)), ..KnobDecl::NONE };
    Node {
        is: Some(TypeId::of::<Tone>()),
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour)],
        knobs: vec![crash],
        functions: vec![FnDecl { apis: vec!["scalar"], ..field::map::function("handed_on", In::colour, In::view, Out::colour, &camera_data::PIXELS) }],
        tested: mr_core::tested_by(parts::Tone::ToneReference),
        doc: "A picture as it is, or a crash.",
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance(k.get("crash") == 1.0))))
    }
}

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Pipeline) {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200).field("lighting", 1);
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let exposed = s.add(ChangesFaces::ExposedFaces).named("exposed");
        let raster = s.add(FaceHits::FaceRaster).named("raster");
        let shade = s.add(Shading::FaceShade).named("shade");
        let handed = s.own_instance("crashing", node).named("handed");
        cam.view(view);
        exposed.changes(world);
        raster.camera(cam.camera);
        raster.faces(exposed.faces);
        shade.hits(raster.hits);
        shade.materials(world);
        shade.sky(world);
        shade.lights(world);
        raster.view(view);
        shade.view(view);
        handed.read(In::colour, shade.colour);
        handed.read(In::view, view);
        s.output(handed.out(Out::colour)).named("image");
    }
}
