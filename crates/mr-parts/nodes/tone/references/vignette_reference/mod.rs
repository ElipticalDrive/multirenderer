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
use mr_core::{Node, FnDecl};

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

crate::called::called!(
    NodeInstance, field::map::run_with_truth, (In::colour, Out::colour),
    |instance, [x, y], [w, h], c: &Rgb| instance.pixel::<f32>(*c, [x, y, w, h]),
    |instance, [x, y], [w, h], c: &Rgb| instance.pixel::<f64>(*c, [x, y, w, h])
);

pub fn node() -> Node {
    Node {
        inputs: vec![field::port::<Rgb>(In::colour), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour), field::port::<Rgb>(crate::truth::Out::truth).carries(In::colour).truth_of(Out::colour)],
        knobs: vec![corners::strength(0.5)],
        functions: field::map::with_truth(FnDecl { apis: vec!["scalar"], ..field::map::function("vignetted", In::colour, In::view, Out::colour, &camera_data::PIXELS) }),
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { strength: k.get("strength") })))
    }
}
