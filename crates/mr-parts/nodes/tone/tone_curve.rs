//! Post-processing: a tone curve over a field of colour, each channel `c` (negative ones taken
//! as 0) mapped to `c (1 + c / w²) / (1 + c)`, `w` the knob `white`: 0 stays 0, `w` becomes 1,
//! brighter ones go above 1 ever more slowly. Only additions, products and quotients of f32,
//! in this order, each correctly rounded (the WGSL divides by `field::divide`, its own division
//! being up to 2.5 units in the last place off): every API gives the same words, those of the
//! reference's f32 contract, a few rounding steps from its truth in f64.
use crate::edges::field::knobs::white;
use crate::edges::{
    camera_data,
    field,
};
use crate::image::Rgb;
use crate::nodes::tone::{In, Out};
use mr_core::Node;

/// One channel through the curve whose white is `w2` squared.
#[inline]
fn channel(c: f32, w2: f32) -> f32 {
    let c = if c > 0.0 { c } else { 0.0 };
    c * (1.0 + c / w2) / (1.0 + c)
}

const WGSL: &str = concat!(
    field::divide::divide_wgsl!(),
    "
fn $self.channel(c0: f32) -> f32 {
    let w = f32($knob.white);
    let w2 = w * w;
    let c = select(0.0, c0, c0 > 0.0);
    return $self.divide(c * (1.0 + $self.divide(c, w2)), 1.0 + c);
}
",
    field::map::channels!("toned")
);

pub struct NodeInstance {
    /// The knob `white`, squared.
    w2: f32,
}

/// `toned` per pixel, for scalar code built together.
impl NodeInstance {
    #[inline]
    pub fn toned(instance: &Self, _: [u32; 2], _: [u32; 2], c: &Rgb) -> Rgb {
        Rgb(c.map(|c| channel(c, instance.w2)))
    }
}

crate::called::called!(NodeInstance, field::map::run, (In::colour, Out::colour), NodeInstance::toned);

pub fn node() -> Node {
    Node {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour)],
        knobs: vec![white::white(2.0)],
        functions: vec![field::map::function("toned", In::colour, In::view, Out::colour, &camera_data::PIXELS)],
        code: vec![("wgsl", WGSL), ("scalar", concat!(module_path!(), "::{NodeInstance::toned}"))],
        ..Node::new(mr_core::instance_maker(|k| {
            let w = k.get("white") as f32;
            Box::new(NodeInstance { w2: w * w })
        }))
    }
}
