//! The light of a surface's side, in f32: the sky's there (`Lights::side`) and the ambient lights',
//! summed exactly and rounded once (`lights::ambient`).
use crate::edges::{
    side_light::{self, Side},
    the_world::lighting::{lights, sky::Lights},
};
use crate::nodes::side_lights::{self, In, Out};
use mr_core::Node;

const WGSL: &str = concat!(
    lights::ambient_wgsl!(),
    "
fn $self.side.side(p: vec3<f32>, n: vec3<f32>, px: vec2<u32>) -> vec3<f32> {
    return $self.ambient(vec3<f32>(lights_side($any.sky(0u), n)), vec3<f32>(1.0));
}
"
);

/// Its light, asked at any point.
pub struct Given {
    sky: Lights,
    lights: lights::Value,
    faintest: f32,
}

impl Side for Given {
    #[inline]
    fn side(&self, _: [f32; 3], n: [f32; 3], _: [u32; 2]) -> [f32; 3] {
        lights::ambient([self.sky.side(n); 3], [1.0; 3], &self.lights, self.faintest)
    }
}

/// The node: how strong a light counts (`lights::faintest`).
pub struct NodeInstance {
    faintest: f32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// Its light.
    #[function(gives = Out::side)]
    #[inline]
    pub fn side(&self, sky: &Lights, lights: &lights::Value) -> Given {
        Given { sky: *sky, lights: lights.clone(), faintest: self.faintest }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: side_lights::ports(),
        outputs: vec![side_light::port(Out::side)],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { faintest: lights::faintest(k) })))
    })
}
