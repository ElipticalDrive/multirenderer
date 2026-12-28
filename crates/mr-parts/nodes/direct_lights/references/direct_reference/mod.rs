//! The reference of the light the world's lights bring to a point of a surface, as plainly as it is
//! stated: light after light, passed over where no direction leads towards it, where every colour of its
//! strength at the point is fainter than the view lets count, or where the surface does not look
//! towards it; else its strength times n . d times its share seen from there, each an f32 one as the
//! lights and the shares state them, summed in f64.
mod known;

use crate::edges::{
    direct_light::Direct,
    light_share::{self, Shares},
    the_world::{lighting::lights::{self, LightKind}, materials::pictures},
};
use crate::featured::COLOURED_SHADOWS;
use crate::nodes::direct_lights::{self, In, Out};
use mr_core::Node;

/// The node: how strong a light counts (`lights::faintest`) and whether a share is one per colour.
pub struct NodeInstance {
    faintest: f32,
    coloured: bool,
}

/// The light, asked at any point.
pub struct Stated<L> {
    lights: lights::Value,
    textures: Option<pictures::Value>,
    share: L,
    faintest: f32,
    coloured: bool,
}

impl<L: Shares> Direct for Stated<L> {
    fn direct(&self, p: [f32; 3], n: [f32; 3], px: [u32; 2]) -> [f32; 3] {
        let mut sum = [0.0f64; 3];
        for (which, light) in self.lights.iter().enumerate() {
            let strength = lights::strength(light, p, self.textures.as_deref());
            if light.kind == LightKind::Ambient || strength.iter().all(|&c| c < self.faintest) {
                continue;
            }
            let d = lights::toward(light, p);
            let facing = n[0] * d[0] + n[1] * d[1] + n[2] * d[2];
            if facing > 0.0 {
                let share = light_share::per_colour(&self.share, self.coloured, p, which, px);
                sum = [0, 1, 2].map(|k| sum[k] + f64::from(strength[k] * (facing * share[k])));
            }
        }
        sum.map(|s| s as f32)
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// The light.
    #[function(gives = Out::direct)]
    pub fn direct<L: Shares>(&self, lights: &lights::Value, light_textures: Option<&pictures::Value>, share: L) -> Stated<L> {
        Stated { lights: lights.clone(), textures: light_textures.cloned(), share, faintest: self.faintest, coloured: self.coloured }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: direct_lights::ports(),
        outputs: vec![direct_lights::direct()],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { faintest: lights::faintest(k), coloured: k.with(COLOURED_SHADOWS.name) })))
    }))
}

#[cfg(test)]
#[path = "../../tests/direct_reference.rs"]
mod tests;
