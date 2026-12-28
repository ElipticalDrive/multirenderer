//! Post-processing: a vignette, darkening each pixel by its distance from the image's centre.
//! With the pixel's centre at u, v in (-1, 1) across the image's width and height (u =
//! (2x + 1 - w) / w), its squared distance d² = (u² + v²) / 2 is 1 at the corners, and its colour is
//! scaled by max(0, 1 - s d²), `s` the knob `strength` (0: unchanged; 1: corners black).
//! Colours are scaled as they are, negative ones too. Worked in f32 in this order, each
//! quotient, product and sum one correctly rounded operation (in WGSL the quotients by `divide`
//! and the sums by `exact_sum2`, which no compiler fuses into a product): the words of its
//! reference.
use crate::edges::field::knobs::corners;
use crate::edges::{
    camera_data,
    field,
};
use crate::image::Rgb;
use crate::nodes::tone::{In, Out};
use mr_core::{Node, InputRole};

/// The scale of pixel `px` of an image `size` large at strength `s`.
#[inline]
fn scale(px: [u32; 2], size: [u32; 2], s: f32) -> f32 {
    let at = |i: usize| (2.0 * px[i] as f32 + 1.0 - size[i] as f32) / size[i] as f32;
    let (u, v) = (at(0), at(1));
    (1.0 - s * ((u * u + v * v) * 0.5)).max(0.0)
}

const WGSL: &str = concat!(
    field::mean::exact_wgsl!(),
    field::divide::divide_wgsl!(),
    "
fn $self.vignetted(px: vec2<u32>, screen: vec2<u32>, c: Rgb) -> Rgb {
    let size = vec2<f32>(screen);
    let uv = 2.0 * vec2<f32>(px) + 1.0 - size;
    let u = $self.divide(uv.x, size.x);
    let v = $self.divide(uv.y, size.y);
    let d = $self.exact_sum2(u * u, v * v) * 0.5;
    let k = max($self.exact_sum2(1.0, -(f32($knob.strength) * d)), 0.0);
    return Rgb(c.x * k, c.y * k, c.z * k);
}
"
);

pub struct NodeInstance {
    /// The knob `strength`.
    s: f32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour, darkened by where it lies.
    #[function(gives = Out::colour)]
    #[inline]
    pub fn vignetted(&self, extent: [u32; 2], colour: impl field::Each<Rgb>) -> impl Fn([u32; 2]) -> Rgb + Sync {
        let colour = colour.own();
        move |px| {
            let k = scale(px, extent, self.s);
            Rgb(colour(px).map(|c| c * k))
        }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![corners::strength(0.5)],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { s: k.get("strength") as f32 })))
    })
}

#[cfg(test)]
#[path = "tests/vignette.rs"]
mod tests;
