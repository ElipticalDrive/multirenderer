//! Post-processing: the image blended with the last run's result, each channel to
//! `last + w (c - last)` with `w` the knob `weight` (the new run's share): wired as the
//! pipelines keep a value from the last run, its output back to its input `last` by a late edge.
//! Where there is no last run (the first run, or after the view's size changed) the late edge
//! gives the run's own colours, so the history begins with the picture as it is; where the view does
//! not go on from the one read last ([`colour_history`]), it gives them itself. Colours are
//! blended as they are, negative ones too, each channel by the family's exact blend rounded once
//! ([`crate::blend::blend`]).
//!
//! What the node cannot state: that `last` must be its own output of the run before (any
//! colours of the same view may be wired there); that is the pipeline's edge, not the node's.
use crate::edges::field::knobs::history;
use crate::blend::blend;
use crate::edges::{
    camera_data::{self, View, motion},
    field,
};
use crate::image::Rgb;
use crate::nodes::colour_history;
use crate::nodes::colour_history::{In, Out};
use mr_core::{Node, InputRole, Knobs};

const WGSL: &str = concat!(
    crate::blend::blend_wgsl!(),
    motion::camera_at_wgsl!(),
    "
// The view read last: its eye, the point looked at, its moment, and whether there is one; then
// whether the history starts over.
@group(0) @binding($bind.0) var<storage, read_write> $self.seen: array<u32, 9>;
fn $self.follow() {
    let now = $any.view(0u);
    let eye = bitcast<vec3<f32>>(vec3<u32>($self.seen[0], $self.seen[1], $self.seen[2]));
    let to = bitcast<vec3<f32>>(vec3<u32>($self.seen[3], $self.seen[4], $self.seen[5]));
    let off = $self.off(",
    motion::moving_wgsl!("now"),
    ", eye, to, $self.seen[6]);
    $self.seen[8] = select(1u, 0u, $self.seen[7] == 1u && off <= f32($knob.tolerance));
    $self.seen[0] = bitcast<u32>(now.x); $self.seen[1] = bitcast<u32>(now.y); $self.seen[2] = bitcast<u32>(now.z);
    $self.seen[3] = bitcast<u32>(now.tx); $self.seen[4] = bitcast<u32>(now.ty); $self.seen[5] = bitcast<u32>(now.tz);
    $self.seen[6] = now.moment; $self.seen[7] = 1u;
}
fn $self.blended(px: vec2<u32>, screen: vec2<u32>, c: Rgb, last: Rgb) -> Rgb {
    if ($self.seen[8] == 1u) { return c; }
    let w = f32($knob.weight);
    return Rgb($self.blend(c.x, last.x, w), $self.blend(c.y, last.y, w), $self.blend(c.z, last.z, w));
}
"
);

pub struct NodeInstance {
    /// The knob `weight`.
    w: f32,
    /// The knob `tolerance`, and the terms of a view's motion followed.
    tolerance: f32,
    terms: usize,
    /// The view read last.
    seen: Option<View>,
    /// None was, or it did not lead to this run's: the history starts over.
    jumped: bool,
    /// How many views were read.
    version: u64,
}

impl NodeInstance {
    fn new(k: &Knobs) -> NodeInstance {
        NodeInstance { w: k.get("weight") as f32, tolerance: k.get("tolerance") as f32, terms: motion::terms(k), seen: None, jumped: false, version: 0 }
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Whether the run's view goes on from the one read last; it is the one read last from now on.
    #[function]
    fn follow(&mut self, view: &View) {
        let on = |seen: &View| view.off(seen, self.terms) <= self.tolerance;
        self.jumped = !self.seen.as_ref().is_some_and(on);
        self.seen = Some(*view);
        self.version += 1;
    }
    /// Each pixel's colour blended with the last run's.
    #[function(gives = Out::colour)]
    #[inline]
    pub fn blended(&self, colour: impl field::Each<Rgb>, last: impl field::Each<Rgb>) -> impl Fn([u32; 2]) -> Rgb + Sync {
        let (colour, last) = (colour.own(), last.own());
        move |px| {
            let c = colour(px);
            if self.jumped {
                return c;
            }
            let l = last(px);
            Rgb([0, 1, 2].map(|i| blend(c[i], l[i], self.w)))
        }
    }
    #[state]
    fn words_version(&self) -> u64 {
        self.version
    }
    #[state]
    fn words(&self) -> Vec<Vec<u32>> {
        let seen = self.seen.unwrap_or(View::EMPTY);
        let place = seen.eye.iter().chain(&seen.target).map(|f| f.to_bits());
        vec![place.chain([seen.motion.moment, u32::from(self.seen.is_some()), u32::from(self.jumped)]).collect()]
    }
    #[state]
    fn takes_words(&self) -> bool {
        true
    }
    #[state]
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        let w = &words[0];
        let f = |i: usize| f32::from_bits(w[i]);
        let mut seen = View { eye: [f(0), f(1), f(2)], target: [f(3), f(4), f(5)], ..View::EMPTY };
        seen.motion.moment = w[6];
        (self.seen, self.jumped) = ((w[7] == 1).then_some(seen), w[8] == 1);
        self.version += 1;
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![field::port::<Rgb>(In::colour), colour_history::last(), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![history::weight(0.25), history::tolerance()],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance::new(k))))
    })
}

#[cfg(test)]
#[path = "tests/temporal_accumulate.rs"]
mod tests;
