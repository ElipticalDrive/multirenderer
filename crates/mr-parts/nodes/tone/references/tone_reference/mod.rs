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
use mr_core::{Node, FnDecl};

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

crate::called::called!(
    NodeInstance, field::map::run_with_truth, (In::colour, Out::colour),
    |instance, _, _, c: &Rgb| Rgb(c.map(|c| instance.channel::<f32>(c))),
    |instance, _, _, c: &Rgb| Rgb(c.map(|c| instance.channel::<f64>(c)))
);

pub fn node() -> Node {
    Node {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour), field::port::<Rgb>(crate::truth::Out::truth).carries(In::colour).truth_of(Out::colour)],
        knobs: vec![white::white(2.0)],
        functions: field::map::with_truth(FnDecl { apis: vec!["scalar"], ..field::map::function("toned", In::colour, In::view, Out::colour, &camera_data::PIXELS) }),
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { white: k.get("white") })))
    }
}
