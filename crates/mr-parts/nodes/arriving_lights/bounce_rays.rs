//! The light arriving from other surfaces by one bounce ray: it leaves the point along a direction
//! drawn per pixel and run from `seed`, as densely as the cosine of its angle to the surface's
//! orientation (`arriving_lights::drawn`), as far as the knob `reach` says, and brings what it meets
//! gives back: the sky's light on a miss, else the surface's colour times the light on it, the side's
//! plus the lights', each asked of the node instance connected for it (the colour at the place the ray
//! met the face or the hit states, `ray_query::spot_on`). With the feature `transparency` the ray
//! goes on through the surfaces it meets that let light through, up to `layers` of them (a knob), as
//! the camera's does (`ray_query::panes`): each brings its shaded colour, a miss the sky's, times the
//! share it does not let through itself and the shares the ones before it do, nearest first, each step
//! an f32 one. Without it every surface stops the ray.
use crate::edges::{
    arriving_light::Arriving,
    direct_light::Direct,
    medium_stretch::Gathered,
    ray_query::{Behind, Finds, Hit, Orientation, Placed, RayQuery, Reach, panes::{Panes, Way, layers, layers_knob}},
    side_light::Side,
    surface_colour::Surface,
    the_world::{lighting::sky::{Lights, direct::{at, point}, knobs}, materials::{Kept, pictures, transmission}},
};
use crate::featured::FRACTIONAL_COORDINATES;
use crate::nodes::arriving_lights::{self, Asking, In, Out};
use mr_core::{Members, Node, Ray};

/// The node: its seed, how far its rays go, the most surfaces met along one, the view's number
/// (how many runs `advance` began), what surfaces are asked by
/// and whether pictures are read at the coordinates stated.
pub struct NodeInstance {
    seed: u32,
    reach: f32,
    layers: u32,
    run: u32,
    asking: Asking,
    fractional: bool,
}

/// The light one bounce of the run brings, asked at any point.
pub struct Bounce<C, D, S, Q> {
    sky: [f32; 3],
    surface: C,
    direct: D,
    side: S,
    query: Q,
    asking: Asking,
    pictures: Kept,
    transmission: Option<transmission::Value>,
    seed: u32,
    reach: f32,
    layers: u32,
    run: u32,
}

impl<C: Surface, D: Direct, S: Side, Q: Finds> Bounce<C, D, S, Q> {
    /// The light what `ray` met as `h` gives back, for pixel `px`: a miss the sky's.
    #[inline]
    fn given<O: Members>(&self, h: &Hit<O>, ray: &Ray, px: [u32; 2]) -> [f32; 3] {
        if h.material == 0 {
            return self.sky;
        }
        let m = h.part::<Orientation>();
        let c = self.surface.colour(&self.asking.spot(h, ray, m));
        let from = point(at(ray, h.t), m);
        let (side, straight) = (self.side.side(from, m, px), self.direct.direct(from, m, px));
        [0, 1, 2].map(|k| c[k] * (side[k] + straight[k]))
    }
}

impl<C: Surface, D: Direct, S: Side, Q: Finds> Arriving for Bounce<C, D, S, Q> {
    #[inline]
    fn arriving(&self, p: [f32; 3], n: [f32; 3], px: [u32; 2]) -> [f32; 3] {
        let ray = Ray { origin: p, dir: arriving_lights::drawn(self.seed, px, self.run, n) };
        let Some(list) = &self.transmission else {
            let met: Option<Hit<Placed>> = self.query.cast(&ray, Reach::to(self.reach));
            return met.map_or(self.sky, |h| self.given(&h, &ray, px));
        };
        let panes = Panes::new(&self.query, self.layers, transmission::lets(list, self.pictures.seen().textures()));
        let mut light = Gathered::EYE;
        panes.each::<Behind>(&ray, Way::first(panes.met::<Behind>(&ray, Reach::to(self.reach))), self.reach, |way, surface| {
            if surface {
                light.surface(self.given(&way.h, &ray, px), panes.share(&way.h));
            }
            light.left != [0.0; 3]
        });
        light.out
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// A new run begins: its bounces drawn anew.
    #[function]
    #[inline]
    pub fn advance(&mut self) {
        self.run = self.run.wrapping_add(1);
    }

    /// Its light.
    #[function(gives = Out::arriving)]
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn arriving<C: Surface, D: Direct, S: Side, Q: Finds>(
        &self, sky: &Lights, surface: C, direct: D, side: S, query: Q, pictures: Option<&pictures::Value>, transmission: Option<&transmission::Value>,
    ) -> Bounce<C, D, S, Q> {
        Bounce {
            sky: sky.sky, surface, direct, side, query,
            asking: self.asking, pictures: Kept::of(pictures, self.fractional), transmission: transmission.cloned(),
            seed: self.seed, reach: self.reach, layers: self.layers, run: self.run,
        }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: arriving_lights::ports(),
        outputs: vec![arriving_lights::arriving()],
        knobs: vec![knobs::bounces::seed(1.0), knobs::bounces::reach(8.0), layers_knob(8.0)],
        ..Node::new(mr_core::instance_maker(|k| {
            Box::new(NodeInstance { seed: k.get("seed") as u32, reach: k.get("reach") as f32, layers: layers(k), run: 0, asking: Asking::of(k), fractional: k.with(FRACTIONAL_COORDINATES.name) })
        }))
    }))
}
