//! The reference of a light's share, as plainly as it is stated ([`exact::sampled`]): with the
//! feature `extent` (its lights read `lights::across`) `rays` rays across the light, checking
//! rounding only: ray i towards d + x u + y v, d the light's direction and (u, v) its
//! `lights::extent`, (x, y) the pixel's place i on the light's shape (`lights::Shape::place` over
//! 2048), the direction computed in f64, rounded to f32 only as the ray is cast; the share in f64,
//! rounded to f32. A light of no extent, or without the feature: one ray along d. It takes the
//! technique's own places, so a score against it shows f32 rounding alone. Beside it the reference
//! gives the truth the places sample ([`exact::seen_fraction`]: rays across the whole shape,
//! whatever `rays` says), so a score also says how far a technique is from the share itself: a
//! technique drawing its places wrongly is far from it at any rounding. With the
//! feature `transparency` the surfaces a ray meets are listed, up to `layers` of them, and the
//! ray brings the product in f64 of the shares they let through, refined by their textures with
//! the feature `textures`; without it every surface stops a ray.
mod known;

use crate::edges::{
    light_reach::LightReach,
    light_share::{self, Shares},
    ray_query::{Exiting, Finds, Plain, panes::{layers, layers_knob}},
    the_world::{
        lighting::{lights, sky::knobs},
        materials::{self, Kept, pictures, transmission},
    },
};
use crate::featured::{EXTENT, TRANSPARENCY};
use crate::nodes::light_shares::{self, Around, In, Out, exact};
use mr_core::Node;

/// The most rays per point and light.
const MOST: u32 = 16;

/// The cells along each side of the shape the truth is told by, a ray each: 256 rays, 16 times the
/// most a technique casts, for the shares of a check by the ten thousand.
const TRUTH: u32 = 16;

/// The node: its rays per point and light, the most surfaces met along one, whether they are cast
/// across a light's extent and whether pictures are read at the coordinates stated.
pub struct NodeInstance {
    rays: u32,
    layers: u32,
    across: bool,
    /// How pictures refine what surfaces let through, and whether these let any through.
    pictures: Option<bool>,
    transparency: bool,
}

/// Its shares, asked at any point: by so many rays to the technique's places, or none said, the
/// truth: across the whole of a light.
pub struct Sampled<Q> {
    around: Around<Q>,
    rays: Option<u32>,
    across: bool,
}

impl<Q: Finds> Shares for Sampled<Q> {
    fn share<const N: usize>(&self, p: [f32; 3], which: usize, px: [u32; 2]) -> [f32; N] {
        let (a, across) = (&self.around, self.across);
        let Some(light) = a.light(which) else { return [0.0; N] };
        let panes = a.panes();
        let shares: [f64; N] = match self.rays {
            Some(rays) => {
                let places = (0..rays).map(|i| exact::drawn(lights::shape(&light).place(px, i)));
                exact::sampled::<Plain, Q, Exiting, Q, _, N>(&a.query, panes.as_ref(), p, &light, a.far, across, places)
            }
            None => exact::seen_fraction::<Plain, Q, Exiting, Q, _, N>(&a.query, panes.as_ref(), p, &light, a.far, across, TRUTH),
        };
        shares.map(|s| s as f32)
    }
}

impl NodeInstance {
    /// What a point's share is found from.
    #[inline]
    fn around<Q: Finds>(&self, lights: &lights::Value, far: f32, query: Q, pictures: Option<&pictures::Value>, transmission: Option<&transmission::Value>) -> Around<Q> {
        Around::of(lights, query, far).through(Kept::asked(pictures, self.pictures), transmission.filter(|_| self.transparency), self.layers)
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Its shares: the light surfaces let through and the pictures refining it are given only with
    /// transparency and textures.
    #[function(gives = Out::share)]
    #[inline]
    pub fn share<Q: Finds>(&self, lights: &lights::Value, light_reach: impl LightReach, query: Q, pictures: Option<&pictures::Value>, transmission: Option<&transmission::Value>) -> Sampled<Q> {
        Sampled { around: self.around(lights, light_reach.far(), query, pictures, transmission), rays: Some(self.rays), across: self.across }
    }

    /// Their truth.
    #[function(truth_of = Out::share)]
    #[inline]
    pub fn truth<Q: Finds>(&self, lights: &lights::Value, light_reach: impl LightReach, query: Q, pictures: Option<&pictures::Value>, transmission: Option<&transmission::Value>) -> Sampled<Q> {
        Sampled { around: self.around(lights, light_reach.far(), query, pictures, transmission), rays: None, across: self.across }
    }
}

/// The reference, as the node of its node type declares it: the contract and its truth, each
/// by a function of its own.
pub fn reference() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: light_shares::ports_through(),
        outputs: vec![
            light_share::port(Out::share).gives(light_share::COLOUR),
            light_share::port(crate::truth::Out::truth).gives(light_share::COLOUR).truth_of(Out::share),
        ],
        knobs: vec![knobs::soft_shadows::rays(8.0), layers_knob(8.0)],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| {
            Box::new(NodeInstance {
                rays: (k.get("rays") as u32).clamp(1, MOST),
                layers: layers(k),
                across: k.with(EXTENT.name),
                pictures: materials::refining(k),
                transparency: k.with(TRANSPARENCY.name),
            })
        }))
    }))
}

/// The generator the type lists: the reference's contract alone, so that its known answers vouch
/// for what it feeds.
pub fn node() -> Node {
    let mut node = reference();
    node.outputs.truncate(1);
    node.functions.truncate(1);
    node
}

#[cfg(test)]
#[path = "../../tests/sampled_shares.rs"]
mod tests;
