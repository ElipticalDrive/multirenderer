//! The reference of the light of a surface's side, as plainly as it is stated: the sky's light on the
//! side the surface looks to, and each ambient light of the list of which some colour is at least as
//! strong as the view lets count, summed in f64.
mod known;

use crate::edges::{
    side_light::{self, Side},
    the_world::lighting::{lights::{self, LightKind}, sky::Lights},
};
use crate::nodes::side_lights::{self, In, Out};
use mr_core::Node;

/// The node: how strong a light counts (`lights::faintest`).
pub struct NodeInstance {
    faintest: f32,
}

/// The light, asked at any point.
pub struct Stated {
    sky: Lights,
    lights: lights::Value,
    faintest: f32,
}

impl Side for Stated {
    fn side(&self, _: [f32; 3], n: [f32; 3], _: [u32; 2]) -> [f32; 3] {
        let mut sum = [f64::from(self.sky.side(n)); 3];
        for light in self.lights.iter().filter(|l| l.kind == LightKind::Ambient) {
            let strength = light.strength();
            if strength.iter().any(|&c| c >= self.faintest) {
                sum = [0, 1, 2].map(|k| sum[k] + f64::from(strength[k]));
            }
        }
        sum.map(|s| s as f32)
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// The light.
    #[function(gives = Out::side)]
    pub fn side(&self, sky: &Lights, lights: &lights::Value) -> Stated {
        Stated { sky: *sky, lights: lights.clone(), faintest: self.faintest }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: side_lights::ports(),
        outputs: vec![side_light::port(Out::side)],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { faintest: lights::faintest(k) })))
    })
}
