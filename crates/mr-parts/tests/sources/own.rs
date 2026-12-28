//! A renderer built through its host in the tests with a node of its own: the world's
//! exposed faces met by each pixel's ray through a grid, the nearest wins, shaded, then taken
//! along the tone curve `own_curve`, a node this pipeline defines.
use std::any::TypeId;

use mr_core::{
    Node, DynInstance, InputRole, KnobDecl,
    pipeline::{Build, Pipeline},
};
use mr_parts::{
    edges::{camera_data, field},
    image::Rgb,
    nodes::tone::{In, Out},
    parts::{self, ChangesFaces, FaceHits, FaintestLights, Shading, ViewCamera, ViewReaches},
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
struct NodeInstance {
    white: f64,
}

#[mr_parts::functions]
impl NodeInstance {
    /// Each pixel's colour along the curve.
    #[function(gives = Out::colour)]
    fn curved(&self, colour: impl field::Each<Rgb>) -> impl Fn([u32; 2]) -> Rgb {
        let colour = colour.own();
        move |px| Rgb(colour(px).map(|c| curved(c, self.white)))
    }
}

/// A node of `own_curve` bringing `white` to 1.
pub fn instance(white: f64) -> Box<dyn DynInstance> {
    Box::new(NodeInstance { white })
}

/// The node this pipeline defines: a tone curve, compared with the library's reference of
/// it.
pub fn node() -> Node {
    let white = KnobDecl {
        name: "white",
        default: Some(2.0),
        doc: "the colour brought to 1",
        range: Some((0.5, 16.0)),
        ..KnobDecl::NONE
    };
    NodeInstance::node("scalar", Node {
        is: Some(TypeId::of::<In>()),
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![white],
        tested: mr_core::tested_by(parts::Tone::ToneReference),
        doc: "A tone curve of the pipeline's own: each channel c >= 0 to c (1 + c / white²) / (1 + c).",
        ..Node::new(mr_core::instance_maker(|k| instance(k.get("white"))))
    })
}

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
            .field("lighting", 1)
            .field("media", 0);
        let world = s.add(parts::WorldSource::TestWorld).named("world");
        let day = s.add(parts::LightsOfDay::SunAtHour).named("day");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let exposed = s.add(ChangesFaces::ExposedFaces).named("exposed");
        let view_reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        let raster = s.add(FaceHits::FaceRaster).named("raster");
        let faintest = s.add(FaintestLights::LeastLight).named("faintest");
        let shade = s.add(Shading::FaceShade).named("shade");
        let outline = s.add(parts::Tone::EdgeOutline).named("outline");
        let curve = s.own_instance("own_curve", node).named("curve").knob("white", WHITE);
        day.lights(world.lights);
        cam.view(view);
        exposed.changes(world.cells);
        raster.camera(cam.camera);
        raster.faces(exposed.faces);
        shade.hits(raster.hits);
        shade.materials(world.colours);
        shade.sky(world.sky);
        shade.lights(day.lights);
        raster.view(view);
        raster.view_reach(view_reach.view_reach);
        shade.view(view);
        shade.faintest(faintest.faintest);
        outline.colour(shade.colour);
        outline.view(view);
        curve.read(In::colour, outline.colour);
        curve.read(In::view, view);
        s.output(outline.colour).named("image");
        s.output(curve.out(Out::colour)).named("toned");
    }
}
