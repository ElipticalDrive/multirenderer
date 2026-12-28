//! A generator of fields of colour for the checks of nodes: per pixel three random
//! channels in [0, 4) drawn as [`crate::random`] says (every bit random; now and then exactly
//! 0, 1 or 2), over the grid of the camera data's pixels. `seed` chooses them.
use crate::edges::{
    camera_data,
    field,
};
use crate::image::Rgb;
use crate::random::{hash, number};
use crate::setting;
use crate::nodes::view_colours::{In, Out};
use mr_core::{Node, InputRole};

struct NodeInstance {
    seed: u32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour, drawn by its number.
    #[function(gives = Out::colour)]
    fn colour(&self, extent: [u32; 2]) -> impl Fn([u32; 2]) -> Rgb {
        let (s, w) = (hash(self.seed), extent[0]);
        move |px| {
            let i = px[1] * w + px[0];
            Rgb([0, 1, 2].map(|k| number(hash(s ^ (3 * i + k)), 0.0, 4.0, &[0.0, 1.0, 2.0])))
        }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![camera_data::port(In::view)],
        outputs: vec![field::port::<Rgb>(Out::colour).sized(In::view.extent(&camera_data::PIXELS))],
        knobs: vec![setting::seed(1.0, "which colours")],
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { seed: k.get("seed") as u32 })))
    })
}
