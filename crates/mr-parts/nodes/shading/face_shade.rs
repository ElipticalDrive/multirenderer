//! Shading by material and face direction only, by the look the world states: no shadows. Sky
//! where nothing was hit. Without the feature `lighting` (not requested by its view): the
//! material's colour as it is, black on a miss; the ports `sky` and `lights` then do not exist, so
//! nothing need feed them (with the feature, they must be connected). With the feature `textures`
//! (pictures fed on the port `pictures`): the surface's colour is the texel at the place on the
//! side hit where its material has a picture there, in place of the flat colour, lit alike.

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

/// The colour per pixel, in WGSL.
const WGSL: &str = shading::wgsl!(
    "vec3<f32>(l.r, l.g, l.b)",
    "c"
);

/// The node: how it reads pictures and whether it is lit.
pub struct NodeInstance {
    reading: materials::Reading,
    lighting: bool,
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour: lit, the sky on a miss and the colour times the light on the face's
    /// side and of the ambient lights; unlit (then neither the lights, the sky nor how faint one counts are given), black
    /// and the colour as it is.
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
        inputs: shading::ports(sky::lit::port(In::sky)),
        outputs: vec![shading::colour()],
        code: vec![("wgsl", WGSL)],
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { reading: materials::Reading::of(k), lighting: k.with(LIGHTING.name) })),
        )
    }))
}
