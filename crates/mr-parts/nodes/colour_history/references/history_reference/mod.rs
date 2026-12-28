//! The reference of blends of a view's colours with the run before's: each channel to
//! `last + w (c - last)` with `w` the knob `weight` read as an f32 (as the techniques read
//! it, so they agree at every knob value), exactly (an f64 expansion of `last`,
//! `w c` and `-w last`, each product with its error by a fused multiply-add) and rounded to f32
//! once ([`field::mean::rounded_sum`]); the colour itself where the view does not go on from the
//! run before's ([`colour_history`](crate::nodes::colour_history)).
mod known;

use crate::edges::field::knobs::history;
use crate::edges::{
    camera_data::{self, View, motion},
    field,
};
use crate::image::Rgb;
use crate::nodes::colour_history::{In, Out};
use mr_core::{Node, InputRole};

struct NodeInstance {
    /// The knob `weight` as an f32, read as the techniques read it.
    weight: f32,
    /// The knob `tolerance`, read so too, and the terms of a view's motion followed.
    tolerance: f32,
    terms: usize,
    /// The view of the run before, and how far off it this run's leads back: infinitely where there is
    /// none.
    before: Option<View>,
    off: f32,
}

impl NodeInstance {
    fn channel(&self, c: f32, l: f32) -> f32 {
        let (c, l, w) = (f64::from(c), f64::from(l), f64::from(self.weight));
        let (wc, wl) = (w * c, w * l);
        field::mean::rounded_sum(&[l, wc, w.mul_add(c, -wc), -wl, -w.mul_add(l, -wl)])
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// How far this run's view leads back from the one before.
    #[function]
    fn follow(&mut self, view: &View) {
        self.off = self.before.replace(*view).map_or(f32::INFINITY, |before| view.off(&before, self.terms));
    }
    /// Each pixel's colour blended with the last run's.
    #[function(gives = Out::colour)]
    fn blended(&self, colour: impl field::Each<Rgb>, last: impl field::Each<Rgb>) -> impl Fn([u32; 2]) -> Rgb {
        let (colour, last) = (colour.own(), last.own());
        move |px| {
            let (c, l) = (colour(px), last(px));
            if !(self.off <= self.tolerance) {
                return c;
            }
            Rgb([0, 1, 2].map(|i| self.channel(c[i], l[i])))
        }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![field::port::<Rgb>(In::colour), crate::nodes::colour_history::last(), crate::nodes::colour_history::view()],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![history::weight(0.25), history::tolerance()],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { weight: k.get("weight") as f32, tolerance: k.get("tolerance") as f32, terms: motion::terms(k), before: None, off: 0.0 })))
    })
}
