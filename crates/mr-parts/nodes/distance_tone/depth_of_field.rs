//! Post-processing: depth of field on one finished image, led by each pixel's distance (the t of
//! its hit) against the knob `focus`. A pixel's reach r is the number of whole k in 1 ..= R with
//! |t - focus| >= k `range`, R the whole part of `reach` held to 0 ..= 4: the same as
//! min(R, floor(|t - focus| / `range`)) for exact numbers, and where `range` is 0 or less (or
//! a pixel is a miss, its material 0) the largest, R. The subtraction, the products k `range`
//! and the comparisons are f32 (each correctly rounded, alike in scalar code and WGSL; no
//! division, which WGSL need not round correctly). The output is per channel the exact mean
//! ([`field::window::square_mean`], [`field::mean::Exact`]) of the (2 r + 1)^2 pixels of the
//! square window centred on the pixel, weights equal, a pixel beyond the image's edge the
//! edge's own and one past the colours' end black, rounded once to the nearest f32, ties to
//! even; r 0 gives the pixel back bit for bit through the same arithmetic (but -0, given as
//! +0). It is the gather form by the centre's own reach: each pixel blurs by its own distance
//! alone, so a far pixel's blur takes in near pixels beside it and a near one keeps sharp over
//! a blurred far background (near pixels are not kept from bleeding over far ones, nor far ones
//! from bleeding under near ones). Against the reference, which picks r from f64 by a
//! division and a floor, only the choice of r can differ: where |t - focus| lies within
//! rounding steps of a multiple of `range`.
use std::sync::Arc;

use crate::edges::{
    camera_data,
    field::{self, Field},
    ray_query::{self, Hit, Members, laid},
};
use crate::image::Rgb;
use crate::nodes::distance_tone::{In, Out};
use mr_core::{Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole};

pub struct NodeInstance {
    /// The knob `focus`, in f32.
    focus: f32,
    /// The knob `range`, in f32.
    range: f32,
    /// The largest reach R, from the knob `reach`.
    reach: u32,
}

/// The reach of a pixel whose hit is `h`: the k in 1 ..= R with |t - focus| >= k range, all R
/// on a miss or with range 0 or less.
#[inline]
fn reach<S: Members>(instance: &NodeInstance, h: &Hit<S>) -> u32 {
    if h.material == 0 || instance.range <= 0.0 {
        return instance.reach;
    }
    let d = (h.t - instance.focus).abs();
    (1..=instance.reach).filter(|&k| d >= k as f32 * instance.range).count() as u32
}

/// The output at pixel `px` of `colours`, an image `size` large, its hit `h`.
#[inline]
fn blur<S: Members>(instance: &NodeInstance, colours: &[Rgb], px: [u32; 2], size: [u32; 2], h: &Hit<S>) -> Rgb {
    field::window::square_mean(colours, px, size, reach(instance, h))
}

const WGSL: &str = concat!(
    "\n",
    field::window::square_mean_wgsl!("colour"),
    "fn $self.blurred(px: vec2<u32>, screen: vec2<u32>, h: $type.hits) -> Rgb {
    let most = i32(min(f32($knob.reach), 4.0));
    let range = f32($knob.range);
    var r = most;
    if h.material != 0u && range > 0.0 {
        let d = abs(h.t - f32($knob.focus));
        r = 0;
        for (var k = 1; k <= most; k++) {
            if d >= f32(k) * range {
                r = k;
            }
        }
    }
    let o = $self.square_mean(px, r, screen);
    return Rgb(o.x, o.y, o.z);
}
"
);

/// `blur` per pixel, for scalar code built together, its hits holding `S`.
#[inline]
pub fn blurred<S: Members>(instance: &NodeInstance, px: [u32; 2], size: [u32; 2], colours: &field::Value<Rgb>, h: &Hit<S>) -> Rgb {
    blur(instance, &colours.values, px, size, h)
}
ray_query::holdings!(blurred<>(instance: &NodeInstance, px: [u32; 2], size: [u32; 2], colours: &field::Value<Rgb>, h: &Hit<O>)
    -> Rgb);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let colours: field::Value<Rgb> = io.read::<field::Value<Rgb>>(In::colour).clone();
        let hits: laid::Value = io.read::<laid::Value>(In::hits).clone();
        let size = io.extent;
        let at = |px: [u32; 2]| hits.get((px[1] * size[0] + px[0]) as usize);
        let out = Field::from_fn(io, |px| blur(self, &colours.values, px, size, &at(px)));
        io.write::<field::Value<Rgb>>(Out::colour, Arc::new(out));
    }
}

pub fn node() -> Node {
    Node {
        inputs: vec![field::port::<Rgb>(In::colour), field::parted::<ray_query::Hits>(In::hits), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour)],
        knobs: vec![field::focus::focus(16.0), field::focus::range(8.0), field::focus::reach(2.0)],
        functions: vec![FnDecl {
            reads: vec![In::colour.read(Access::AtAny), In::hits.read(Access::AtOwn)],
            writes: vec![Out::colour.write(mr_core::Out::One)],
            apis: vec!["scalar", "wgsl"],
            ..FnDecl::new("blurred", Domain::Grid(In::view.extent(&camera_data::PIXELS)))
        }],
        code: vec![("wgsl", WGSL), ("scalar", ray_query::holdings_code!("blurred", "hits"))],
        loss: mr_core::Loss::Rounding(&[("cpu", 0), ("gpu", 0)]),
        ..Node::new(mr_core::instance_maker(|k| {
            Box::new(NodeInstance {
                focus: k.get("focus") as f32,
                range: k.get("range") as f32,
                reach: (k.get("reach") as u32).clamp(0, field::focus::MOST),
                
            })
        }))
    }
}

#[cfg(test)]
#[path = "tests/depth_of_field.rs"]
mod tests;
