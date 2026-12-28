//! The light arriving from other surfaces, told by a plain function of the point, the orientation
//! and the pixel, for the checks of its readers (`crate::light_at::Told`, from 1/2 up).
use crate::edges::{
    arriving_light::Arriving,
    camera_data::View,
    ray_query,
};
use crate::light_at::{Told, told_wgsl};
use crate::nodes::arriving_lights;
use crate::nodes::arriving_lights::{In, Out};
use mr_core::{Node, Role};

const WGSL: &str = told_wgsl!("arriving.arriving", "0.5");

/// The same natively.
pub struct Arrives(Told);

impl Arriving for Arrives {
    #[inline]
    fn arriving(&self, p: [f32; 3], n: [f32; 3], px: [u32; 2]) -> [f32; 3] {
        self.0.at(p, n, px)
    }
}

pub struct NodeInstance;

#[mr_macros::functions]
impl NodeInstance {
    /// Its light.
    #[function(gives = Out::arriving)]
    #[inline]
    pub fn arriving(&self, view: &View) -> Arrives {
        Arrives(Told::of(0.5, view.eye[0]))
    }
}

pub fn node() -> Node {
    // It brings nothing with a feature: no pictures, no hit's place in the texture map.
    let mut inputs = arriving_lights::ports();
    inputs.retain(|p| ![In::pictures, In::transmission, In::query].iter().any(|role| role.name() == p.name));
    inputs.push(ray_query::port(In::query));
    NodeInstance::node("scalar", Node {
        inputs,
        outputs: vec![arriving_lights::arriving()],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    })
}
