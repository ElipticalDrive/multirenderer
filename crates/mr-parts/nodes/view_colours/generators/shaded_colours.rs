//! A generator of fields of colour like rendered ones, for the checks of nodes: per pixel
//! and channel an albedo times a light, the light a sum of a direct share and an ambient one,
//! each factor drawn as [`crate::random`] says and every product and sum rounded in f32, so the
//! values carry low bits as shading leaves them (where `random_colours` lies on a grid of
//! 2^-22, on which sums and differences are often exact); in [0, 4), over the grid of the
//! camera data's pixels. Tried by every reader of the type in a run of its own.
use std::sync::Arc;

use crate::edges::{
    camera_data,
    field::{self, Field},
};
use crate::image::Rgb;
use crate::random::{hash, number};
use crate::setting;
use crate::nodes::view_colours::{In, Out};
use mr_core::{Node, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole};

struct NodeInstance {
    seed: u32,
}

/// Channel `k` of pixel `i` of seed word `s`: albedo times (direct times facing plus ambient),
/// below 4.
pub(crate) fn shaded(s: u32, i: u32, k: u32) -> f32 {
    let draw = |n: u32, lo: f32, hi: f32| number(hash(s ^ (12 * i + 4 * k + n)), lo, hi, &[lo, hi.next_down()]);
    let (albedo, direct, facing, ambient) = (draw(0, 0.0, 1.0), draw(1, 0.0, 3.0), draw(2, 0.0, 1.0), draw(3, 0.0, 1.0));
    (albedo * (direct * facing + ambient)).min(4f32.next_down())
}

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (s, w) = (hash(self.seed), io.extent[0]);
        let out = Field::from_fn(io, |px| Rgb([0, 1, 2].map(|k| shaded(s, px[1] * w + px[0], k))));
        io.write::<field::Value<Rgb>>(Out::colour, Arc::new(out));
    }
}

pub fn node() -> Node {
    Node {
        inputs: vec![camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour)],
        knobs: vec![setting::seed(1.0, "which colours")],
        functions: vec![FnDecl {
            writes: vec![Out::colour.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("colour", Domain::Grid(In::view.extent(&camera_data::PIXELS)))
        }],
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { seed: k.get("seed") as u32 })))
    }
}

#[cfg(test)]
#[path = "../tests/shaded_colours.rs"]
mod tests;
