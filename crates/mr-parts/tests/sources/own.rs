//! A renderer built through its host in the tests with a component of its own: the world's
//! exposed faces met by each pixel's ray through a grid, the nearest wins, shaded, then taken
//! along the tone curve `own_curve`, a component this program defines.
use std::any::TypeId;

use mr_core::{
    Component, DynNode, FnDecl, Io, KnobDecl,
    structure::{Build, Structure},
};
use mr_parts::{
    edges::{camera_data, field},
    image::Rgb,
    nodes::tone::{In, Out, Tone},
};

/// The colour the renderer brings to 1.
pub const WHITE: f64 = 4.0;

/// Channel `c` along the curve that brings `white` to 1: c (1 + c / white²) / (1 + c), a negative
/// one taken as 0, in f32, each operation rounded once.
pub fn curved(c: f32, white: f64) -> f32 {
    let (c, w) = (c.max(0.0), white as f32);
    c * (1.0 + c / (w * w)) / (1.0 + c)
}

/// A node of `own_curve`: the colour its knob brings to 1.
struct Node {
    white: f64,
}

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        field::map::run(self, io, (In::colour, Out::colour), |node, _, _, c: &Rgb| Rgb(c.map(|c| curved(c, node.white))));
    }
}

/// A node of `own_curve` bringing `white` to 1.
pub fn node(white: f64) -> Box<dyn DynNode> {
    Box::new(Node { white })
}

/// The component this program defines: a tone curve, compared with the library's reference of
/// it.
pub fn component() -> Component {
    let white = KnobDecl {
        name: "white",
        default: Some(2.0),
        doc: "the colour brought to 1",
        range: Some((0.5, 16.0)),
        ..KnobDecl::NONE
    };
    Component {
        is: Some(TypeId::of::<Tone>()),
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour)],
        knobs: vec![white],
        functions: vec![FnDecl { apis: vec!["scalar"], ..field::map::function("curved", In::colour, In::view, Out::colour, &camera_data::PIXELS) }],
        tested: mr_core::tested_by(mr_parts::parts::Tone::ToneReference),
        ..Component::new(
            "A tone curve of the program's own: each channel c >= 0 to c (1 + c / white²) / (1 + c).",
            mr_core::node_maker(|k| node(k.get("white"))),
        )
    }
}

/// The renderer.
#[derive(Default)]
pub struct Renderer;

impl Build for Renderer {
    /// Builds it in `s`.
    fn build(&self, s: &Structure) {
        let view = s.input("camera data")
            .named("view")
            .field("w", 320)
            .field("h", 200)
            .field("lighting", 1)
            .field("media", 0);
        let world = s.input("world").named("world");
        let cam = s.node("pinhole_camera").named("cam");
        let exposed = s.node("exposed_faces").named("exposed");
        let raster = s.node("face_raster").named("raster");
        let shade = s.node("face_shade").named("shade");
        let outline = s.node("edge_outline").named("outline");
        let curve = s.own_node("own_curve", component).named("curve").knob("white", WHITE);
        cam.read("view", view);
        exposed.read("changes", world);
        raster.read("camera", cam.out("camera"));
        raster.read("faces", exposed.out("faces"));
        shade.read("hits", raster.out("hits"));
        shade.read("materials", world);
        shade.read("sky", world);
        shade.read("lights", world);
        raster.read("view", view);
        shade.read("view", view);
        outline.read("colour", shade.out("colour"));
        outline.read("view", view);
        curve.read("colour", outline.out("colour"));
        curve.read("view", view);
        s.output(outline.out("colour")).named("image");
        s.output(curve.out("colour")).named("toned");
    }
}
