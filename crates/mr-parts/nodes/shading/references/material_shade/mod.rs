//! The reference of shading hits by the look the world states: the colour of the hit's material
//! (as the materials type states it) times the light on the side the face looks to (a hit
//! with no normal, from inside a cell, as facing up); the sky on a miss. Without lighting: the
//! material's colour as it is, black on a miss. With textures (pictures fed): in place of the
//! flat colour the texel at the place on the side hit, where the material has a picture there.
//! With mip levels too (levels fed): the texel of the level the ray's footprint at the hit
//! chooses, as every shader reads pictures (`materials::Seen::surface`).
mod known;

use crate::edges::{
    field,
    the_world::lighting::{lights::{self, Light}, sky},
    the_world::materials,
    ray_query::{Hit, Orientation},
};
use crate::nodes::shading::Out;
use crate::nodes::shading::In;
use mr_core::{Members, Node, DynInstance, Has, Io, Nil};
use crate::image::Rgb;
use crate::nodes::shading;

/// The features it supports, every one held.
type Features = Has<sky::Lit, materials::Features<Nil>>;

/// The colour of a hit, made with the features `F`: lit, the sky on a miss and the colour times
/// the light on the face's side; unlit, black and the colour as it is. With levels, the texel of
/// the level the ray's footprint chooses.
fn colour<S: Members, F: Members>(h: &Hit<S>, list: &[materials::Material], lights: &[Light], faintest: f32, f: &F, seen: materials::Seen) -> Rgb {
    let surface = || seen.surface(h, list);
    let n = || h.part::<Orientation>();
    let lit = f.get::<sky::Lit>();
    sky::lit::colour(h.material, lit, lights, faintest, |sky| sky, surface, n, |c, _| c)
}

/// The node: how strong an ambient light counts (`lights::faintest`) and the features it is made
/// with.
struct NodeInstance {
    faintest: f32,
    features: mr_core::Chosen<Features>,
}

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        shading::run(io, self.features, |_, h, list, lights, f, seen| colour::<_, _>(h, list, lights, self.faintest, f, seen))
    }
}

pub fn node() -> Node {
    crate::featured::by_view(Node {
        inputs: shading::ports(crate::edges::the_world::port(In::sky).reads("lighting.sky")),
        outputs: vec![field::port::<Rgb>(Out::colour)],
        functions: vec![shading::function(vec!["scalar"])],
        known: mr_core::known_maker(known::answers),
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { faintest: lights::faintest(k), features: mr_core::made_with::<Features>(k) })),
        )
    })
}
