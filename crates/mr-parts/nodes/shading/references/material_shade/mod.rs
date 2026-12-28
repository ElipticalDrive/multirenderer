//! The reference of shading hits by the look the world states: the colour of the hit's material
//! (as the materials type states it) times the light on the side the face looks to (a hit
//! with no normal, from inside a cell, as facing up); the sky on a miss. Without lighting: the
//! material's colour as it is, black on a miss. With textures (pictures fed): in place of the
//! flat colour the texel at the place on the side hit, where the material has a picture there.
//! With mip levels too (levels fed): the texel of the level the ray's footprint at the hit
//! chooses, as every shader reads pictures (`materials::Seen::surface`).
mod known;

use crate::edges::{
    faintest_light::FaintestLight,
    the_world::lighting::{lights::{self, Light}, sky::{self, Lights}},
    the_world::materials::{self, levels, pictures},
    ray_query::{Hit, Orientation},
};
use crate::featured::LIGHTING;
use crate::formed::Each;
use crate::image::Rgb;
use crate::nodes::shading::{self, In, Out};
use mr_core::{Members, Node};

/// The node: how it reads pictures and whether it is lit.
pub struct NodeInstance {
    reading: materials::Reading,
    lighting: bool,
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour: lit, the sky on a miss and the colour times the light on the face's
    /// side and of the ambient lights; unlit (then neither the lights, the sky nor how faint one
    /// counts are given), black and the colour as it is. With levels, the texel of the level the
    /// ray's footprint chooses.
    #[function(gives = Out::colour)]
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn colour<O: Members>(
        &self,
        hits: impl Each<Hit<O>>,
        materials: &materials::Value,
        lights: Option<&lights::Value>,
        sky: Option<&Lights>,
        faintest: Option<impl FaintestLight>,
        pictures: Option<&pictures::Value>,
        levels: Option<&levels::Value>,
    ) -> impl Fn([u32; 2]) -> Rgb {
        let hit = hits.own();
        let lights: &[Light] = lights.filter(|_| self.lighting).map_or(&[], |l| l);
        let sky = sky.copied().filter(|_| self.lighting);
        let faintest = shading::faintest(faintest.filter(|_| self.lighting));
        move |px| {
            let (h, seen) = (&hit(px), self.reading.seen(pictures, levels));
            let (surface, n) = (|| seen.surface(h, materials), || h.part::<Orientation>());
            sky::lit::colour(h.material, sky, lights, faintest, |sky| sky, surface, n, |c, _| c)
        }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: shading::ports(crate::edges::the_world::port(In::sky).reads("lighting.sky")),
        outputs: vec![shading::colour()],
        known: mr_core::known_maker(known::answers),
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { reading: materials::Reading::of(k), lighting: k.with(LIGHTING.name) })),
        )
    }))
}
