//! The reference of resampling by the mean over an area: with a picture `w` wide brought to one
//! `W` wide, both are laid over a line of `w W` units, pixel `i` of the picture on `i W` to
//! `(i + 1) W` and pixel `x` of the new one on `x w` to `(x + 1) w`; what they share is the weight
//! of the one in the other, along each side, and the weights of the two sides multiply. The mean is
//! the exact sum of the weighted colours over the weights' sum, rounded once
//! ([`rounded`](field::mean::rounded)). A picture of no pixels gives black.
mod known;

use crate::edges::{camera_data::{self, View}, field};
use crate::image::Rgb;
use crate::nodes::resampled::{In, Out};
use mr_core::{Node, InputRole};

struct NodeInstance;

/// The pixels of a side of `from` that pixel `x` of one of `to` shares some of, each with how much.
fn shared(x: u32, from: u32, to: u32) -> Vec<(usize, i32)> {
    let [x, from, to] = [x, from, to].map(i64::from);
    let of = |i: i64| ((i + 1) * to).min((x + 1) * from) - (i * to).max(x * from);
    (0..from).map(|i| (i as usize, of(i) as i32)).filter(|&(_, w)| w > 0).collect()
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each new pixel's mean.
    #[function(gives = Out::colour)]
    fn mean(&self, extent: [u32; 2], colour: &field::Value<Rgb>, from: &View) -> impl Fn([u32; 2]) -> Rgb {
        move |px| {
            let (columns, rows) = (shared(px[0], from.w, extent[0]), shared(px[1], from.h, extent[1]));
            Rgb([0, 1, 2].map(|k| {
                let at = |i: usize, j: usize| field::any(&colour.values, j * from.w as usize + i)[k];
                let all: Vec<(f32, i32)> = rows.iter().flat_map(|&(j, v)| columns.iter().map(move |&(i, w)| (at(i, j), v * w))).collect();
                field::mean::rounded(&all)
            }))
        }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: crate::nodes::resampled::inputs(),
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::to.extent(&camera_data::PIXELS))],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    })
}
