//! Post-processing: the image blended with the last run's result, each channel to
//! `last + w (c - last)` with `w` the knob `weight` (the new run's share): wired as the
//! pipelines keep a value from the last run, its output back to its input `last` by a late edge.
//! Where there is no last run (the first run, or after the view's size changed) the late edge
//! gives the run's own colours, so the history begins with the picture as it is. Colours are
//! blended as they are, negative ones too, each channel by the family's exact blend rounded once
//! ([`crate::blend::blend`]).
//!
//! What the node cannot state: that `last` must be its own output of the run before (any
//! colours of the same view may be wired there); that is the pipeline's edge, not the node's.
use crate::edges::field::knobs::history;
use crate::blend::blend;
use crate::edges::{
    camera_data,
    field,
};
use crate::image::Rgb;
use crate::nodes::colour_history;
use crate::nodes::colour_history::{In, Out};
use mr_core::{Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole};

const WGSL: &str = concat!(
    crate::blend::blend_wgsl!(),
    "
fn $self.blended(px: vec2<u32>, screen: vec2<u32>, c: Rgb, last: Rgb) -> Rgb {
    let w = f32($knob.weight);
    return Rgb($self.blend(c.x, last.x, w), $self.blend(c.y, last.y, w), $self.blend(c.z, last.z, w));
}
"
);

pub struct NodeInstance {
    /// The knob `weight`.
    w: f32,
}

/// `blended` per pixel, for scalar code built together.
#[inline]
pub fn blended(instance: &NodeInstance, _: [u32; 2], _: [u32; 2], c: &Rgb, last: &Rgb) -> Rgb {
    Rgb([0, 1, 2].map(|i| blend(c[i], last[i], instance.w)))
}

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let last = field::Value::<Rgb>::clone(io.read(In::last));
        let of = |[w, _]: [u32; 2], [x, y]: [u32; 2]| &last.values[(y * w + x) as usize];
        field::map::run(self, io, (colour_history::In::colour, colour_history::Out::colour), |instance, px, size, c| blended(instance, px, size, c, of(size, px)));
    }
}

pub fn node() -> Node {
    Node {
        inputs: vec![field::port::<Rgb>(In::colour), colour_history::last(), camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).carries(In::colour)],
        knobs: vec![history::weight(0.25)],
        functions: vec![FnDecl {
            reads: vec![In::colour.read(Access::AtOwn), In::last.read(Access::AtOwn)],
            writes: vec![Out::colour.write(mr_core::Out::One)],
            apis: vec!["scalar", "wgsl"],
            ..FnDecl::new("blended", Domain::Grid(In::view.extent(&camera_data::PIXELS)))
        }],
        code: vec![("wgsl", WGSL), ("scalar", concat!(module_path!(), "::{blended}"))],
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { w: k.get("weight") as f32 })))
    }
}

#[cfg(test)]
mod tests {
    use crate::image::Rgb;
    use super::{NodeInstance, blended};
    use crate::edges::field::mean::rounded_sum;
    use crate::same_bits::{Made, same_bits};

    /// Per pixel, each channel is `last + w c - w last` (each product exact in f64) rounded
    /// once, as the reference gives it; a black last image gives `w` times the colour.
    #[test]
    fn each_channel_the_exact_blend() {
        let make = |m: &mut Made, _: usize| {
            let c = [m.tie(-1.0, 2.0), m.tie(-1.0, 2.0), m.tie(-1.0, 2.0)];
            let last = if m.chance(1, 4) { c } else { [m.tie(-1.0, 2.0), m.tie(0.0, 2.0), 0.0] };
            (c, last, [0.25_f32, 0.1, 1.0, 0.0][m.below(4) as usize])
        };
        let ours = |(c, l, w): &([f32; 3], [f32; 3], f32)| blended(&NodeInstance { w: *w }, [0; 2], [1; 2], &Rgb(*c), &Rgb(*l)).map(f32::to_bits);
        let reference = |(c, l, w): &([f32; 3], [f32; 3], f32)| {
            [0, 1, 2].map(|k| {
                let (c, l, w) = (f64::from(c[k]), f64::from(l[k]), f64::from(*w));
                rounded_sum(&[l, w * c, -w * l]).to_bits()
            })
        };
        same_bits(3000, 11, make, ours, reference);
        assert_eq!(blended(&NodeInstance { w: 0.25 }, [0; 2], [1; 2], &Rgb([1.0, 2.0, -1.0]), &Rgb([0.0; 3])), Rgb([0.25, 0.5, -0.25]));
    }
}
