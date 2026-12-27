//! A probe of how open the sky is for the checks of components: one point per pixel, off a side of a
//! cell drawn within `range` cells each side of the origin, with that side's orientation, one in
//! eight with none (`crate::random::off_a_face`); what the pixel is answered there. `seed` chooses
//! the points.
use std::sync::Arc;

use crate::edges::{
    camera_data,
    field::{self, Field},
    sky_openness::{self, Openness, Sample},
};
use crate::random::off_a_face;
use crate::setting;
use crate::nodes::openness_samples::{In, Out};
use mr_core::{Access, Component, Domain, DynNode, FnDecl, InputRole, Io, OutputRole};

const WGSL: &str = concat!(
    crate::random::hash_wgsl!(),
    crate::random::exact_wgsl!(),
    crate::random::off_a_face_wgsl!(),
    "fn $self.samples(px: vec2<u32>, screen: vec2<u32>) -> OpennessSample {
    let at = $self.off_a_face(px.y * screen.x + px.x, u32($knob.seed), max(u32($knob.range), 1u));
    return OpennessSample($openness.open(at[0], at[1], px));
}
"
);

pub struct Node {
    seed: u32,
    range: u32,
}

/// The sample at pixel `px`, for scalar code built together (what is asked compiled in where the
/// build gives it as its provider's own value) and its node's own `call` alike.
#[inline]
pub fn samples<S: Openness + ?Sized>(node: &Node, px: [u32; 2], extent: [u32; 2], openness: &S) -> Sample {
    let (p, n) = off_a_face(px[1] * extent[0] + px[0], node.seed, node.range);
    Sample(openness.open(p, n, px))
}

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (openness, extent) = (io.read::<sky_openness::Value>(In::openness).clone(), io.extent);
        let out = Field::from_fn(io, |px| samples(self, px, extent, &*openness));
        io.write::<field::Value<Sample>>(Out::samples, Arc::new(out));
    }
}

pub type Is<'s> = crate::nodes::openness_samples::OpennessSamples<'s>;

pub fn component() -> Component {
    Component {
        inputs: vec![sky_openness::port(In::openness), camera_data::port(In::view)],
        outputs: vec![field::port::<Sample>(Out::samples)],
        knobs: vec![setting::seed(1.0, "which points"), setting::size("range", 12.0, (1.0, 65536.0), "points are drawn within this many cells of the origin")],
        functions: vec![FnDecl {
            reads: vec![In::openness.read(Access::Calls)],
            writes: vec![Out::samples.write(mr_core::Out::One)],
            apis: vec!["scalar", "wgsl"],
            ..FnDecl::new("samples", Domain::Grid(In::view.extent(&camera_data::PIXELS)))
        }],
        code: vec![("wgsl", WGSL), ("scalar", concat!(module_path!(), "::{samples}"))],
        meta: &[("is", "probe")],
        probes: Some(0),
        ..Component::new(
            "Samples how open the sky is: how much of the sky each random point off a face sees.",
            mr_core::node_maker(|k| Box::new(Node { seed: k.get("seed") as u32, range: (k.get("range") as u32).max(1) })),
        )
    }
}
