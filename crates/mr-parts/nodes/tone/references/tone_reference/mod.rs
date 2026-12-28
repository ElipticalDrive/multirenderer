//! The reference of tone curves over a field of colour: each channel `c` (negative ones taken
//! as 0) mapped to `c (1 + c / w²) / (1 + c)` with `w` the knob `white` and `w²` its square.
//! Its output, the contract, is worked in f32 in the order written (`white` read as f32), each
//! sum, product and quotient one correctly rounded operation; beside it, its truth: the same
//! worked in f64 and rounded to f32 once.
mod known;

use crate::edges::field::knobs::white;
use crate::edges::{
    camera_data,
    field,
};
use crate::image::Rgb;
use crate::nodes::tone::{In, Out};
use crate::real::Real;
use mr_core::{Node, InputRole};

struct NodeInstance {
    white: f64,
}

impl NodeInstance {
    fn channel<R: Real>(&self, c: f32) -> f32 {
        let (c, w) = (R::of(c as f64), R::of(self.white));
        let c = if c > R::of(0.0) { c } else { R::of(0.0) };
        let curved = c * (R::of(1.0) + c / (w * w));
        (curved / (R::of(1.0) + c)).f32()
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour through the curve, in f32.
    #[function(gives = Out::colour)]
    fn toned(&self, colour: impl field::Each<Rgb>) -> impl Fn([u32; 2]) -> Rgb {
        let colour = colour.own();
        move |px| Rgb(colour(px).map(|c| self.channel::<f32>(c)))
    }
    /// The same in f64, rounded once.
    #[function(truth_of = Out::colour)]
    fn truth(&self, colour: impl field::Each<Rgb>) -> impl Fn([u32; 2]) -> Rgb {
        let colour = colour.own();
        move |px| Rgb(colour(px).map(|c| self.channel::<f64>(c)))
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS)), field::port::<Rgb>(crate::truth::Out::truth).carries(In::colour).truth_of(Out::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![white::white(2.0)],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { white: k.get("white") })))
    })
}
