//! The reference of quantising a view's colours to 8 bits: ordered dithering by the 4x4 Bayer
//! matrix, written out as a table, one pixel at a time: each channel taken into [0, 1], in f64,
//! to floor(255 c + (M + 1/2) / 16), M the table's entry at the pixel's column and row modulo 4.
mod known;

use crate::edges::{
    camera_data,
    colour8::Rgb8,
    field,
};
use crate::image::Rgb;
use crate::nodes::quantised::{In, Out};
use mr_core::{Node, InputRole};

const BAYER: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

struct NodeInstance;

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour, dithered.
    #[function(gives = Out::colour)]
    fn dithered(&self, colour: impl field::Each<Rgb>) -> impl Fn([u32; 2]) -> Rgb8 {
        let colour = colour.own();
        move |[x, y]| {
            let m = BAYER[y as usize % 4][x as usize % 4] as f64;
            let level = |c: f32| ((c as f64).clamp(0.0, 1.0) * 255.0 + (m + 0.5) / 16.0).floor().min(255.0) as u8;
            Rgb8::of(colour([x, y]).map(level))
        }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb8>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS))],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    })
}
