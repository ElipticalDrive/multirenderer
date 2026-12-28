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
use crate::edges::{
    camera_data,
    field,
    ray_query::{self, Hit, Members},
};
use crate::image::Rgb;
use crate::nodes::distance_tone::{In, Out};
use mr_core::{Node, InputRole};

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

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour, blurred by its hit's distance.
    #[function(gives = Out::colour)]
    #[inline]
    pub fn blurred<S: Members>(&self, extent: [u32; 2], colour: &field::Value<Rgb>, hits: impl field::Each<Hit<S>>) -> impl Fn([u32; 2]) -> Rgb + Sync {
        let hit = hits.own();
        move |px| blur(self, &colour.values, px, extent, &hit(px))
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![field::port::<Rgb>(In::colour), field::parted::<ray_query::Hits>(In::hits), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![field::focus::focus(16.0), field::focus::range(8.0), field::focus::reach(2.0)],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|k| {
            Box::new(NodeInstance {
                focus: k.get("focus") as f32,
                range: k.get("range") as f32,
                reach: (k.get("reach") as u32).clamp(0, field::focus::MOST),
                
            })
        }))
    })
}

#[cfg(test)]
#[path = "tests/depth_of_field.rs"]
mod tests;
