//! The reference of vignettes: each pixel's colour scaled by max(0, 1 - s d²), d² = (u² + v²) / 2
//! with u, v the pixel's centre at (2x + 1 - w) / w across the image (1 at the corners), `s`
//! the knob `strength`. Its output, the contract, is worked in f32 in this order (`strength`
//! read as f32), each quotient, product and sum one correctly rounded operation; beside it, its
//! truth: the same worked in f64 and rounded to f32 once.
mod known;

use crate::edges::field::knobs::corners;
use crate::edges::{camera_data, field};
use crate::image::Rgb;
use crate::nodes::tone::{In, Out};
use crate::real::Real;
use mr_core::{Node, InputRole};

struct NodeInstance {
    strength: f64,
}

impl NodeInstance {
    /// The colour `c` of pixel `x`, `y` in an image `w` x `h`, vignetted.
    fn pixel<R: Real>(&self, c: Rgb, [x, y, w, h]: [u32; 4]) -> Rgb {
        let (fw, fh) = (R::of(w as f64), R::of(h as f64));
        let (one, two) = (R::of(1.0), R::of(2.0));
        let u = (R::of(x as f64) * two + one - fw) / fw;
        let v = (R::of(y as f64) * two + one - fh) / fh;
        let k = (one - R::of(self.strength) * ((u * u + v * v) * R::of(0.5))).max(R::of(0.0));
        Rgb(c.map(|c| (R::of(c as f64) * k).f32()))
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour, vignetted, in f32.
    #[function(gives = Out::colour)]
    fn vignetted(&self, extent: [u32; 2], colour: impl field::Each<Rgb>) -> impl Fn([u32; 2]) -> Rgb {
        let colour = colour.own();
        let [w, h] = extent;
        move |[x, y]| self.pixel::<f32>(colour([x, y]), [x, y, w, h])
    }
    /// The same in f64, rounded once.
    #[function(truth_of = Out::colour)]
    fn truth(&self, extent: [u32; 2], colour: impl field::Each<Rgb>) -> impl Fn([u32; 2]) -> Rgb {
        let colour = colour.own();
        let [w, h] = extent;
        move |[x, y]| self.pixel::<f64>(colour([x, y]), [x, y, w, h])
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour).sized(In::view.extent(&camera_data::PIXELS)), field::port::<Rgb>(crate::truth::Out::truth).carries(In::colour).truth_of(Out::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![corners::strength(0.5)],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { strength: k.get("strength") })))
    })
}
