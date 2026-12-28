//! Post-processing: ordered dithering to 8 bits per channel. Each channel `c`, taken into
//! [0, 1], becomes the level `floor(255 c + t)`, `t` = (M + 1/2) / 16 with M the pixel's entry
//! of the 4x4 Bayer matrix (by its column and row modulo 4), so flat areas between two levels
//! become a fixed pattern of both whose mean is the colour. M is found from the bits of the
//! column x and row y (bits of x ^ y and of y interleaved, low bits highest) instead of the
//! table. Worked in f32 (255 c rounded, then the sum): where 255 c + t falls within a rounding
//! of a whole number the level may differ from the f64 reference's by one. A NaN channel is
//! outside the accepted inputs.
use crate::edges::{
    camera_data,
    colour8::Rgb8,
    field,
};
use crate::image::Rgb;
use crate::nodes::quantised::{In, Out};
use mr_core::Node;

/// The 4x4 Bayer matrix's entry at pixel `px`, from the bits of x ^ y and y.
#[inline]
fn bayer(px: [u32; 2]) -> u32 {
    let (v, y) = (px[0] ^ px[1], px[1]);
    (v & 1) << 3 | (y & 1) << 2 | (v & 2) | (y >> 1 & 1)
}

/// The threshold at pixel `px`.
#[inline]
fn noise(px: [u32; 2]) -> f32 {
    (bayer(px) as f32 + 0.5) / 16.0
}

/// The colour `c` at pixel `px` dithered to 8 bits per channel.
#[inline]
fn level(px: [u32; 2], c: &Rgb) -> Rgb8 {
    Rgb8::dithered(c, noise(px))
}

const WGSL: &str = concat!(
    "
fn $self.bayer(px: vec2<u32>) -> u32 {
    let v = px.x ^ px.y;
    let y = px.y;
    return ((v & 1u) << 3u) | ((y & 1u) << 2u) | (v & 2u) | ((y >> 1u) & 1u);
}
fn $self.noise(px: vec2<u32>) -> f32 {
    return (f32($self.bayer(px)) + 0.5) / 16.0;
}
",
    crate::edges::colour8::dithered_wgsl!()
);

pub struct NodeInstance;

/// `dithered` per pixel, for scalar code built together.
#[inline]
pub fn dithered(_: &NodeInstance, px: [u32; 2], _: [u32; 2], c: &Rgb) -> Rgb8 {
    level(px, c)
}

crate::called::called!(NodeInstance, field::map::run, (In::colour, Out::colour), dithered);

pub fn node() -> Node {
    Node {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb8>(Out::colour).carries(In::colour)],
        functions: vec![field::map::function("dithered", In::colour, In::view, Out::colour, &camera_data::PIXELS)],
        code: vec![("wgsl", WGSL), ("scalar", concat!(module_path!(), "::{dithered}"))],
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    }
}

#[cfg(test)]
#[path = "tests/dither.rs"]
mod tests;
