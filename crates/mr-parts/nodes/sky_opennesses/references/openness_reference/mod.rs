//! The reference of how open the sky is at a point, as plainly as it is stated ([`Rays`]'s
//! `open`): of the `occlusion_rays` rays the technique casts ([`directions::occlusion`]), the share
//! meeting nothing up to the knob `reach` (in units of a cube's diagonal, as long as each is); 1 for
//! a surface with no orientation. With the feature `transparency` the surfaces a ray meets are
//! listed, up to `layers` of them, and the ray brings the product in f64 of the shares they let
//! through, each the mean of its colours, as one towards a light does
//! (`ray_query::panes::exactly`). Beside it the truth those few rays estimate: the same share over
//! every direction of the surface's side ([`directions::about`], as dense as the cosine to its
//! orientation), each ray as long in the world as a diagonal's.
mod known;
#[cfg(test)]
#[path = "../../tests/openness_reference.rs"]
mod tests;

use crate::edges::{
    light_share,
    ray_query::{Exiting, Finds, Plain, panes::{exactly, layers, layers_knob}},
    sky_openness::{self, Openness},
    the_world::{lighting::sky::knobs, materials::{self, Kept, pictures, transmission}},
};
use crate::directions;
use crate::featured::TRANSPARENCY;
use crate::nodes::sky_opennesses::{self, Around, In, Out};
use mr_core::{Node, Ray};

/// The node: its occlusion rays per point, how far each goes, the most surfaces met along one and
/// whether pictures are read at the coordinates stated.
pub struct NodeInstance {
    rays: u32,
    reach: f32,
    layers: u32,
    /// How pictures refine what surfaces let through, and whether these let any through.
    pictures: Option<bool>,
    transparency: bool,
}

/// The mean over the rays from `p` along `ways`, up to `reach`, through at most `layers` surfaces, of
/// the share of light going along each.
fn mean<Q: Finds>(a: &Around<Q>, p: [f32; 3], ways: impl ExactSizeIterator<Item = [f32; 3]>, reach: f32, layers: u32) -> f32 {
    let (panes, all) = (a.panes(layers), ways.len());
    let along = |dir| {
        let [open] = exactly::<Plain, Q, Exiting, Q, _, 1>(&a.query, panes.as_ref(), &Ray { origin: p, dir }, reach, light_share::exactly);
        open
    };
    (ways.map(along).sum::<f64>() / all as f64) as f32
}

/// Its openness, asked at any point: its rays per point, how far each goes and the most surfaces met
/// along one.
pub struct Rays<Q>(Around<Q>, u32, f32, u32);

impl<Q: Finds> Openness for Rays<Q> {
    /// Over the rays [`directions::occlusion`] gives.
    fn open(&self, p: [f32; 3], n: [f32; 3], _: [u32; 2]) -> f32 {
        if n == [0.0; 3] {
            return 1.0;
        }
        let Rays(around, rays, reach, layers) = self;
        mean(around, p, (0..*rays as usize).map(|i| directions::occlusion(*rays, i as u32, n)), *reach, *layers)
    }
}

/// The truth, asked at any point: how far a ray goes, in the world's unit, and the most
/// surfaces met along one.
pub struct Whole<Q>(Around<Q>, f32, u32);

impl<Q: Finds> Openness for Whole<Q> {
    fn open(&self, p: [f32; 3], n: [f32; 3], _: [u32; 2]) -> f32 {
        if n == [0.0; 3] {
            return 1.0;
        }
        mean(&self.0, p, directions::about(n), self.1, self.2)
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Its openness: the light surfaces let through and the pictures refining it are given only
    /// with transparency and textures.
    #[function(gives = Out::openness)]
    #[inline]
    pub fn openness<Q: Finds>(&self, query: Q, pictures: Option<&pictures::Value>, transmission: Option<&transmission::Value>) -> Rays<Q> {
        Rays(Around::of(query, Kept::asked(pictures, self.pictures), transmission.filter(|_| self.transparency)), self.rays, self.reach, self.layers)
    }

    /// Its truth: a diagonal is sqrt 3 long, a direction of the truth 1.
    #[function(truth_of = Out::openness)]
    #[inline]
    pub fn truth<Q: Finds>(&self, query: Q, pictures: Option<&pictures::Value>, transmission: Option<&transmission::Value>) -> Whole<Q> {
        Whole(Around::of(query, Kept::asked(pictures, self.pictures), transmission.filter(|_| self.transparency)), self.reach * directions::DIAGONAL, self.layers)
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: sky_opennesses::ports(),
        outputs: vec![sky_openness::port(Out::openness), sky_openness::port(crate::truth::Out::truth).truth_of(Out::openness)],
        knobs: vec![knobs::occlusion_rays::occlusion_rays(4.0), knobs::occlusion_rays::reach(2.0), layers_knob(8.0)],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| {
            Box::new(NodeInstance {
                rays: (k.get("occlusion_rays") as u32).clamp(1, 8),
                reach: k.get("reach") as f32,
                layers: layers(k),
                pictures: materials::refining(k),
                transparency: k.with(TRANSPARENCY.name),
            })
        }))
    }))
}
