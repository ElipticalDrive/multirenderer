//! Post-processing: dark outlines along the edges of one finished image, after Sobel. The lumas
//! of a pixel's 3x3 window (`field::luma`; a pixel beyond the image's edge the edge's own, one
//! past the colours' end black), l0 to l8 row by row from the top left, give the two Sobel sums
//! gx = ((l2 - l0) + 2 (l5 - l3)) + (l8 - l6) and gy = ((l6 - l0) + 2 (l7 - l1)) + (l8 - l2),
//! added in this order in the scalar code and the WGSL alike, and the measure |gx| + |gy| (no
//! square root); the pixel is darkened to c · (1 - `strength` · min(measure, 1)). `strength` 0
//! gives the input back exactly. Worked in f32; the weights are powers of two, so only the order of the additions and the lumas'
//! products (fused into one step or not) part it from its reference, by rounding steps.
use crate::edges::field::knobs::outline;
use crate::edges::{camera_data, field};
use crate::image::Rgb;
use crate::nodes::tone::{In, Out};
use mr_core::{Node, InputRole};

/// The outlined colour of pixel `px` of `colours`, an image `size` large, at `strength`.
#[inline]
fn outline(colours: &[Rgb], px: [u32; 2], size: [u32; 2], strength: f32) -> Rgb {
    let window = field::window::gather(colours, px, size);
    let c = window[4];
    let l = window.map(field::luma);
    let gx = ((l[2] - l[0]) + 2.0 * (l[5] - l[3])) + (l[8] - l[6]);
    let gy = ((l[6] - l[0]) + 2.0 * (l[7] - l[1])) + (l[8] - l[2]);
    let keep = 1.0 - strength * (gx.abs() + gy.abs()).min(1.0);
    Rgb(c.map(|v| v * keep))
}

const WGSL: &str = concat!(
    "\n",
    field::luma_wgsl!("colour"),
    "fn $self.outlined(px: vec2<u32>, screen: vec2<u32>) -> Rgb {
    let c = $self.at(px, 0, 0, screen);
    let strength = f32($knob.strength);
    var l: array<f32, 9>;
    for (var i = 0; i < 9; i++) {
        l[i] = $self.luma(px, i % 3 - 1, i / 3 - 1, screen);
    }
    let gx = ((l[2] - l[0]) + 2.0 * (l[5] - l[3])) + (l[8] - l[6]);
    let gy = ((l[6] - l[0]) + 2.0 * (l[7] - l[1])) + (l[8] - l[2]);
    let r = c * (1.0 - strength * min(abs(gx) + abs(gy), 1.0));
    return Rgb(r.x, r.y, r.z);
}
"
);

pub struct NodeInstance {
    /// The knob `strength`, 0 to 1.
    strength: f32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour, darkened by the edges in its window.
    #[function(gives = Out::colour)]
    #[inline]
    pub fn outlined(&self, extent: [u32; 2], colour: &field::Value<Rgb>) -> impl Fn([u32; 2]) -> Rgb + Sync {
        move |px| outline(&colour.values, px, extent, self.strength)
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![outline::strength(1.0)],
        code: vec![("wgsl", WGSL)],
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { strength: k.get("strength").clamp(0.0, 1.0) as f32 })),
        )
    })
}

#[cfg(test)]
#[path = "tests/edge_outline.rs"]
mod tests;
