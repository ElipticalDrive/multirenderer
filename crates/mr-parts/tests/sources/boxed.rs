//! A renderer built as a box in the tests: the world's exposed faces scattered, nearest wins, then
//! shaded, and the picture handed on by a node of its own that crashes when its knob says so.
use std::any::TypeId;

use mr_core::{
    InputRole, KnobDecl, Node,
    pipeline::{Build, Pipeline},
};
use mr_parts::{
    edges::{camera_data, field},
    image::Rgb,
    nodes::tone::{In, Out, Tone},
    parts::{self, ChangesFaces, FaceHits, FaintestLights, Shading, ViewCamera, ViewReaches},
};

/// A node of `crashing`: whether it crashes, by its knob.
struct NodeInstance(bool);

#[mr_parts::functions]
impl NodeInstance {
    /// Each pixel's colour as it is.
    #[function(gives = Out::colour)]
    fn handed_on(&self, colour: impl field::Each<Rgb>) -> impl Fn([u32; 2]) -> Rgb {
        assert!(!self.0, "crashed as its knob says");
        colour.own()
    }
}

/// The node this pipeline defines: its input as it is.
fn node() -> Node {
    let crash = KnobDecl { name: "crash", default: Some(0.0), doc: "1: it crashes when next called", range: Some((0.0, 1.0)), ..KnobDecl::NONE };
    NodeInstance::node("scalar", Node {
        is: Some(TypeId::of::<Tone>()),
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![crash],
        tested: mr_core::tested_by(parts::Tone::ToneReference),
        doc: "A picture as it is, or a crash.",
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance(k.get("crash") == 1.0))))
    })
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
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let raster = s.add(FaceHits::FaceRaster).named("raster");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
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
        raster.view_reach(view_reach.view_reach);
        shade.view(view);
        shade.faintest(faintest.faintest);
        handed.read(In::colour, shade.colour);
        handed.read(In::view, view);
        s.output(handed.out(Out::colour)).named("image");
    }
}
