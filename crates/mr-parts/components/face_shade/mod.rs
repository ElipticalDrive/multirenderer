//! Shading by material and face direction only, by the look the world states: no shadows. Sky
//! where nothing was hit. Without the feature `lighting` (not requested by its view): the
//! material's colour as it is, black on a miss; the ports `sky` and `lights` then do not exist, so
//! nothing need feed them (with the feature, they must be connected). With the feature `textures`
//! (pictures fed on the port `pictures`): the surface's colour is the texel at the place on the
//! side hit where its material has a picture there, in place of the flat colour, lit alike.

use crate::edges::{
    field,
    the_world::lighting::{lights::{self, Light}, sky::{self, Lights}},
    the_world::materials,
    ray_query::{self, Hit, Orientation},
};
use crate::nodes::shading::Out;
use crate::nodes::shading::In;
use mr_core::{Members, Component, DynNode, Io};
use crate::image::Rgb;
use crate::nodes::shading;

/// The function per pixel, made with the features `F`: lit, the sky on a miss and the colour
/// times the light on the face's side and of the ambient lights; unlit, black and the colour as it
/// is.
#[inline]
fn shade<O: Members, F: Members>(h: &Hit<O>, list: &[materials::Material], lights: &[Light], faintest: f32, f: &F, seen: materials::Seen) -> Rgb {
    let surface = || seen.surface(h, list);
    let n = || h.part::<Orientation>();
    let lit = f.get::<sky::Lit>();
    sky::lit::colour(h.material, lit, lights, faintest, |sky| sky, surface, n, |c, _| c)
}

/// The same per pixel, in WGSL.
const WGSL: &str = shading::wgsl!(
    "vec3<f32>(l.r, l.g, l.b)",
    "c"
);

/// The node: how strong an ambient light counts (`lights::faintest`) and the features it is made
/// with.
pub struct Node {
    faintest: f32,
    features: mr_core::Chosen<holds::Features>,
}

/// `colour` per pixel, for scalar code built together, its hits holding `O`, made with the
/// features `F` (given last).
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn colour<O: Members, F: Members>(
    node: &Node, _: [u32; 2], _: [u32; 2], h: &Hit<O>, list: &materials::Value, ls: Option<&lights::Value>, f: F, seen: materials::Seen,
) -> Rgb {
    shade::<_, _>(h, list, ls.map_or(&[], |l| l), node.faintest, &f, seen)
}
materials::seen_holdings!([ray_query::holdings] colour<>(node: &Node, px: [u32; 2], extent: [u32; 2], h: &Hit<O>, list: &materials::Value,
    ls: Option<&lights::Value>) -> Rgb; [lighting: sky::Lit => l: &Lights]);

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        shading::run(io, self.features, |_, h, list, lights, f, seen| shade::<_, _>(h, list, lights, self.faintest, f, seen))
    }
}

pub type Is<'s> = crate::nodes::shading::Shading<'s>;

pub fn component() -> Component {
    crate::featured::by_view(Component {
        inputs: shading::ports(sky::lit::port(In::sky)),
        outputs: vec![field::port::<Rgb>(Out::colour)],
        functions: vec![shading::function(vec!["scalar", "wgsl"])],
        code: vec![
            ("wgsl", WGSL),
            ("scalar", materials::seen_code!([ray_query::holdings_code] ("colour", "hits"); [lighting])),
        ],
        tested: mr_core::tested_by(crate::parts::Shading::MaterialShade),
        ..Component::new(
            "Colour from the material, times the light on the face's side and of the ambient lights; sky on a miss. Unlit: the material's colour, black on a miss.",
            mr_core::node_maker(|k| Box::new(Node { faintest: lights::faintest(k), features: mr_core::made_with::<holds::Features>(k) })),
        )
    })
}
