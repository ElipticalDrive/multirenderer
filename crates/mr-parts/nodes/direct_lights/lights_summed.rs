//! The light of the world's lights, each step an f32 one, the lights' terms summed exactly and rounded
//! once (`lights::summed`).
use crate::edges::{
    direct_light::Direct,
    light_share::{self, Shares},
    the_world::{lighting::lights, materials::pictures},
};
use crate::featured::COLOURED_SHADOWS;
use crate::nodes::direct_lights::{self, In, Out};
use mr_core::Node;

const WGSL: &str = concat!(
    lights::sum_wgsl!("lights", ", px: vec2<u32>, n: vec3<f32>", ", px, n"),
    "
fn $self.direct.direct(p: vec3<f32>, n: vec3<f32>, px: vec2<u32>) -> vec3<f32> {
    return $self.light_sum(p, vec3<f32>(0.0), vec3<f32>(1.0), px, n);
}
// n . d times the light's share seen from p, 0 where n . d is not above 0; of an ambient light none.
fn $self.share(which: u32, li: Light, p: vec3<f32>, px: vec2<u32>, n: vec3<f32>) -> vec3<f32> {
    if (!light_placed(li)) { return vec3<f32>(0.0); }
    let d = light_toward(li, p);
    let facing = n.x * d.x + n.y * d.y + n.z * d.z;
    if (facing > 0.0) { return vec3<f32>(facing * $self.seen(px, p, which)); }
    return vec3<f32>(0.0);
}
$holds share.colour
fn $self.seen(px: vec2<u32>, p: vec3<f32>, which: u32) -> vec3<f32> { return $share.share(p, which, px).yzw; }
$else
fn $self.seen(px: vec2<u32>, p: vec3<f32>, which: u32) -> f32 { return $share.share(p, which, px); }
$end
"
);

/// The node: how strong a light counts (`lights::faintest`) and whether a share is one per colour.
pub struct NodeInstance {
    faintest: f32,
    coloured: bool,
}

/// Its light, asked at any point.
pub struct Summed<L> {
    lights: lights::Kept,
    share: L,
    faintest: f32,
    coloured: bool,
}

impl<L: Shares> Direct for Summed<L> {
    #[inline]
    fn direct(&self, p: [f32; 3], n: [f32; 3], px: [u32; 2]) -> [f32; 3] {
        lights::summed([0.0; 3], [1.0; 3], self.lights.lit(), p, self.faintest, |which, light| {
            if !light.placed() {
                return [0.0; 3];
            }
            let d = lights::toward(light, p);
            let facing = n[0] * d[0] + n[1] * d[1] + n[2] * d[2];
            if facing > 0.0 { light_share::per_colour(&self.share, self.coloured, p, which, px).map(|share| facing * share) } else { [0.0; 3] }
        })
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Its light.
    #[function(gives = Out::direct)]
    #[inline]
    pub fn direct<L: Shares>(&self, lights: &lights::Value, light_textures: Option<&pictures::Value>, share: L) -> Summed<L> {
        Summed { lights: lights::Kept::of(lights, light_textures), share, faintest: self.faintest, coloured: self.coloured }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: direct_lights::ports(),
        outputs: vec![direct_lights::direct()],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { faintest: lights::faintest(k), coloured: k.with(COLOURED_SHADOWS.name) })))
    }))
}
