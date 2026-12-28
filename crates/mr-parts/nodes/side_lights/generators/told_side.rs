//! The light of a surface's side, told by a plain function of the point, the orientation and the pixel,
//! for the checks of its readers (`crate::light_at::Told`, from 3/16 up).
use crate::edges::{camera_data::View, side_light::{self, Side}};
use crate::light_at::{Told, told_wgsl};
use crate::nodes::side_lights::{self, In, Out};
use mr_core::Node;

const WGSL: &str = told_wgsl!("side.side", "0.1875");

/// The same natively.
pub struct Falls(Told);

impl Side for Falls {
    #[inline]
    fn side(&self, p: [f32; 3], n: [f32; 3], px: [u32; 2]) -> [f32; 3] {
        self.0.at(p, n, px)
    }
}

pub struct NodeInstance;

#[mr_macros::functions]
impl NodeInstance {
    /// Its light.
    #[function(gives = Out::side)]
    #[inline]
    pub fn side(&self, view: &View) -> Falls {
        Falls(Told::of(0.1875, view.eye[0]))
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: side_lights::ports(),
        outputs: vec![side_light::port(Out::side)],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    })
}
