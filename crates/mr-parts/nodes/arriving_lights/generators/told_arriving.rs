//! The light arriving from other surfaces, told by a plain function of the point, the orientation
//! and the pixel, for the checks of its readers (`crate::light_at::Told`, from 1/2 up).
use crate::edges::{
    arriving_light::Arriving,
    camera_data::View,
    light_share, ray_query,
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
    // It brings nothing with a feature: no pictures, no textures of the lights, no hit's place in
    // the texture map, the shares one number.
    let mut inputs = arriving_lights::ports();
    inputs.retain(|p| ![In::pictures, In::transmission, In::light_textures].iter().any(|role| role.name() == p.name));
    for plain in [ray_query::port(In::query), light_share::port(In::share)] {
        let at = inputs.iter().position(|p| p.name == plain.name).expect("an input of every node of the type");
        inputs[at] = plain;
    }
    NodeInstance::node("scalar", Node {
        inputs,
        outputs: vec![arriving_lights::arriving()],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    })
}
