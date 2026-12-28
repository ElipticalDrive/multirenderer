//! The light the world's lights bring to a surface, told by a plain function of the point, the
//! orientation and the pixel, for the checks of its readers (`crate::light_at::Told`, from 5/16 up).
use crate::edges::{camera_data::View, direct_light::Direct, light_share};
use crate::light_at::{Told, told_wgsl};
use crate::nodes::direct_lights::{self, In, Out};
use mr_core::{Node, Role};

const WGSL: &str = told_wgsl!("direct.direct", "0.3125");

/// The same natively.
pub struct Brings(Told);

impl Direct for Brings {
    #[inline]
    fn direct(&self, p: [f32; 3], n: [f32; 3], px: [u32; 2]) -> [f32; 3] {
        self.0.at(p, n, px)
    }
}

pub struct NodeInstance;

#[mr_macros::functions]
impl NodeInstance {
    /// Its light.
    #[function(gives = Out::direct)]
    #[inline]
    pub fn direct(&self, view: &View) -> Brings {
        Brings(Told::of(0.3125, view.eye[0]))
    }
}

pub fn node() -> Node {
    // It brings nothing with a feature: no textures of the lights, the shares one number.
    let mut inputs = direct_lights::ports();
    inputs.retain(|p| ![In::light_textures.name(), In::share.name()].contains(&p.name));
    inputs.push(light_share::port(In::share));
    NodeInstance::node("scalar", Node {
        inputs,
        outputs: vec![direct_lights::direct()],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    })
}
