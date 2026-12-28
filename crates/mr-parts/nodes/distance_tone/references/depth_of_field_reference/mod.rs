//! The reference of depth of field on one finished image, by the pixel's distance (the t of its
//! hit) against `focus`: its reach r = min(R, floor(|t - focus| / `range`)) in f64 (t and the
//! knobs as given, one division and one floor), R the whole part of `reach` held to 0 ..= 4 (in
//! f32, as the knob is stated); a miss (material 0) or `range` 0 or less takes R. The output is
//! per channel the mean of the (2 r + 1)^2 pixels of the square window around the pixel
//! ([`field::window::square`]: a pixel beyond the image's edge the edge's own, one past the
//! colours' end black), weights equal, exact by f64 expansions and rounded once
//! ([`field::mean::rounded`]). Its loss against an f32 technique: only the choice of r, which
//! can differ where |t - focus| lies within rounding steps of a multiple of `range` (the
//! technique rounds the subtraction and the products k `range` in f32, here the division and
//! the subtraction are f64); the mean itself is the same correctly rounded number.
mod known;

use crate::edges::{
    camera_data,
    field,
    ray_query::{self, Hit, Members},
};
use crate::image::Rgb;
use crate::nodes::distance_tone::{In, Out};
use mr_core::{Node, InputRole};

struct NodeInstance {
    focus: f64,
    range: f64,
    /// The largest reach.
    most: i64,
}

impl NodeInstance {
    /// The reach of a pixel whose hit is `h`.
    fn reach<S: Members>(&self, h: &Hit<S>) -> i64 {
        if h.material == 0 || self.range <= 0.0 {
            return self.most;
        }
        let steps = ((f64::from(h.t) - self.focus).abs() / self.range).floor();
        if steps >= self.most as f64 { self.most } else { steps as i64 }
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour, blurred by its hit's distance.
    #[function(gives = Out::colour)]
    fn blurred<S: Members>(&self, extent: [u32; 2], colour: &field::Value<Rgb>, hits: impl field::Each<Hit<S>>) -> impl Fn([u32; 2]) -> Rgb {
        let hit = hits.own();
        let size = extent.map(i64::from);
        move |[x, y]| {
            let window = field::window::square(&colour.values, size, x.into(), y.into(), self.reach(&hit([x, y])));
            Rgb([0, 1, 2].map(|k| field::mean::rounded(&window.iter().map(|p| (p[k], 1)).collect::<Vec<_>>())))
        }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![field::port::<Rgb>(In::colour), field::parted::<ray_query::Hits>(In::hits), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![field::focus::focus(16.0), field::focus::range(8.0), field::focus::reach(2.0)],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| {
            Box::new(NodeInstance {
                focus: k.get("focus"),
                range: k.get("range"),
                most: i64::from((k.get("reach") as u32).clamp(0, field::focus::MOST)),
                
            })
        }))
    })
}
