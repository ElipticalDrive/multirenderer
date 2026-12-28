//! Post-processing: the image blended with the last run's result, each channel to
//! `last + w (c - last)` with `w` the knob `weight` (the new run's share): wired as the
//! pipelines keep a value from the last run, its output back to its input `last` by a late edge.
//! Where there is no last run (the first run, or after the view's size changed) the late edge
//! gives the run's own colours, so the history begins with the picture as it is. Colours are
//! blended as they are, negative ones too, each channel by the family's exact blend rounded once
//! ([`crate::blend::blend`]).
//!
//! What the node cannot state: that `last` must be its own output of the run before (any
//! colours of the same view may be wired there); that is the pipeline's edge, not the node's.
use crate::edges::field::knobs::history;
use crate::blend::blend;
use crate::edges::{
    camera_data,
    field,
};
use crate::image::Rgb;
use crate::nodes::colour_history;
use crate::nodes::colour_history::{In, Out};
use mr_core::{Node, InputRole};

const WGSL: &str = concat!(
    crate::blend::blend_wgsl!(),
    "
fn $self.blended(px: vec2<u32>, screen: vec2<u32>, c: Rgb, last: Rgb) -> Rgb {
    let w = f32($knob.weight);
    return Rgb($self.blend(c.x, last.x, w), $self.blend(c.y, last.y, w), $self.blend(c.z, last.z, w));
}
"
);

pub struct NodeInstance {
    /// The knob `weight`.
    w: f32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour blended with the last run's.
    #[function(gives = Out::colour)]
    #[inline]
    pub fn blended(&self, colour: impl field::Each<Rgb>, last: impl field::Each<Rgb>) -> impl Fn([u32; 2]) -> Rgb + Sync {
        let (colour, last) = (colour.own(), last.own());
        move |px| {
            let (c, l) = (colour(px), last(px));
            Rgb([0, 1, 2].map(|i| blend(c[i], l[i], self.w)))
        }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![field::port::<Rgb>(In::colour), colour_history::last(), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![history::weight(0.25)],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { w: k.get("weight") as f32 })))
    })
}

#[cfg(test)]
#[path = "tests/temporal_accumulate.rs"]
mod tests;
