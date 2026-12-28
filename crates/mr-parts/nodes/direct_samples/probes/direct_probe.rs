//! A probe of the light the world's lights bring to a surface for the checks of nodes: one point per pixel,
//! off a side of a cell drawn within `range` cells each side of the origin, with that side's
//! orientation, one in eight with none (`crate::random::off_a_face`); what the pixel is answered
//! there. `seed` chooses the points.
use crate::edges::{
    camera_data,
    field,
    arriving_light::Sample,
    direct_light::{self, Direct},
};
use crate::random::off_a_face;
use crate::setting;
use crate::nodes::direct_samples::{In, Out};
use mr_core::{Node, InputRole};

const WGSL: &str = concat!(
    crate::random::hash_wgsl!(),
    crate::random::exact_wgsl!(),
    crate::random::off_a_face_wgsl!(),
    "fn $self.samples(px: vec2<u32>, screen: vec2<u32>) -> ColourSample {
    let at = $self.off_a_face(px.y * screen.x + px.x, u32($knob.seed), max(u32($knob.range), 1u));
    let c = $direct.direct(at[0], at[1], px);
    return ColourSample(c.x, c.y, c.z);
}
"
);

pub struct NodeInstance {
    seed: u32,
    range: u32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// The sample at each pixel.
    #[function(gives = Out::samples)]
    #[inline]
    pub fn samples(&self, extent: [u32; 2], direct: impl Direct) -> impl Fn([u32; 2]) -> Sample {
        move |px| {
            let (p, n) = off_a_face(px[1] * extent[0] + px[0], self.seed, self.range);
            Sample(direct.direct(p, n, px))
        }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![direct_light::port(In::direct), camera_data::port(In::view)],
        outputs: vec![field::port::<Sample>(Out::samples).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![setting::seed(1.0, "which points"), setting::size("range", 12.0, (1.0, 65536.0), "points are drawn within this many cells of the origin")],
        code: vec![("wgsl", WGSL)],
        probes: Some(0),
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { seed: k.get("seed") as u32, range: (k.get("range") as u32).max(1) })),
        )
    })
}
