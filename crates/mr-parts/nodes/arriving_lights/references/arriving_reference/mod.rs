//! The reference of the light arriving from other surfaces, as plainly as it is stated ([`Brought`]'s
//! `arriving`): from the point along the direction drawn for the pixel and run as densely as the
//! cosine to its orientation ([`arriving_lights::drawn`]), up to the knob `reach`: the sky's light where
//! it meets nothing, else what it meets gives back: that surface's colour times the light of the side
//! it looks to and of the world's lights at p + d t moved off it, each asked of the node instance
//! connected for it, summed and multiplied in f64. It is stopped by every surface, but with the
//! feature `transparency` the surfaces it meets through those letting light through are listed, up to
//! `layers` of them, and composited from the farthest in f64 (`ray_query::panes::through`), as along
//! the camera's ray. Beside it the truth that one ray estimates: the mean of the same light over every
//! direction of the surface's side ([`directions::about`], as dense as the cosine to its orientation;
//! over the whole sphere where it has none), as far as the view's lights reach (`lights::far`),
//! whatever the pixel, run and seed.
mod known;

use crate::directions;
use crate::edges::{
    arriving_light::Arriving,
    direct_light::Direct,
    ray_query::{Behind, Finds, Full, Hit, Orientation, Placed, RayQuery, Reach, panes::{Panes, layers, layers_knob, through}},
    side_light::Side,
    surface_colour::Surface,
    the_world::{lighting::{lights, sky::{Lights, direct::{at, point}, knobs}}, materials::{Kept, pictures, transmission}},
};
use crate::featured::FRACTIONAL_COORDINATES;
use crate::image::Rgb;
use crate::nodes::arriving_lights::{self, Asking, In, Out};
use mr_core::{Node, Port, Ray};

/// The node: its seed, how far its rays go, the most surfaces met along one, the view's number
/// (how many runs `advance` began), how far the truth's rays go, as far as the lights of the view
/// reach, what surfaces are asked by and whether pictures are read at the coordinates stated.
pub struct NodeInstance {
    seed: u32,
    reach: f32,
    layers: u32,
    run: u32,
    far: f32,
    asking: Asking,
    fractional: bool,
}

/// Which directions the light is found along: the one drawn for the pixel by the seed in the
/// run, as far as the reach says; or every one, the truth, as `far` as the view's lights reach.
enum Along {
    Drawn { seed: u32, reach: f32, run: u32 },
    All { far: f32 },
}

/// The light arriving, asked at any point.
pub struct Brought<C, D, S, Q> {
    sky: [f32; 3],
    surface: C,
    direct: D,
    side: S,
    query: Q,
    asking: Asking,
    pictures: Kept,
    transmission: Option<transmission::Value>,
    layers: u32,
    along: Along,
}

impl<C: Surface, D: Direct, S: Side, Q: Finds> Brought<C, D, S, Q> {
    /// The light what `ray` met as `h` gives back, for pixel `px`: a miss the sky's.
    fn given(&self, h: &Hit<Full>, ray: &Ray, px: [u32; 2]) -> [f32; 3] {
        if h.material == 0 {
            return self.sky;
        }
        let m = h.part::<Orientation>();
        let c = self.surface.colour(&self.asking.spot(h, ray, m));
        let off = point(at(ray, h.t), m);
        let (side, straight) = (self.side.side(off, m, px), self.direct.direct(off, m, px));
        [0, 1, 2].map(|k| (f64::from(c[k]) * (f64::from(side[k]) + f64::from(straight[k]))) as f32)
    }

    /// The light coming back along `ray` up to `reach`, for pixel `px`.
    fn back(&self, ray: &Ray, reach: f32, px: [u32; 2]) -> [f32; 3] {
        let Some(list) = &self.transmission else {
            let met: Option<Hit<Placed>> = self.query.cast(ray, Reach::to(reach));
            return self.given(&met.map_or(Hit::MISS, |h| h.to()), ray, px);
        };
        let panes = Panes::new(&self.query, self.layers, transmission::lets(list, self.pictures.seen().textures()));
        let first = panes.met::<Behind>(ray, Reach::to(reach));
        through::<_, Behind, _, _>(&first, ray, Some(&panes), reach, |_, _, c| c, |h| Rgb(self.given(h, ray, px))).0
    }
}

impl<C: Surface, D: Direct, S: Side, Q: Finds> Arriving for Brought<C, D, S, Q> {
    /// The mean over every direction is summed in f64. What direction i of them meets is asked for
    /// pixel (i, 0), not the asker's: a technique drawing places across a light by the pixel then
    /// draws others for each direction, the same for every asker.
    fn arriving(&self, p: [f32; 3], n: [f32; 3], px: [u32; 2]) -> [f32; 3] {
        match self.along {
            Along::Drawn { seed, reach, run } => {
                self.back(&Ray { origin: p, dir: arriving_lights::drawn(seed, px, run, n) }, reach, px)
            }
            Along::All { far } => {
                let ways = directions::about(n);
                let all = ways.len() as f64;
                let sum = (0..).zip(ways).fold([0.0; 3], |sum, (i, dir)| {
                    let light = self.back(&Ray { origin: p, dir }, far, [i, 0]);
                    [0, 1, 2].map(|k| sum[k] + f64::from(light[k]))
                });
                sum.map(|s| (s / all) as f32)
            }
        }
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// A new run begins: its bounces drawn anew.
    #[function]
    pub fn advance(&mut self) {
        self.run = self.run.wrapping_add(1);
    }

    /// Its light.
    #[function(gives = Out::arriving)]
    #[allow(clippy::too_many_arguments)]
    pub fn arriving<C: Surface, D: Direct, S: Side, Q: Finds>(
        &self, sky: &Lights, surface: C, direct: D, side: S, query: Q, pictures: Option<&pictures::Value>, transmission: Option<&transmission::Value>,
    ) -> Brought<C, D, S, Q> {
        let along = Along::Drawn { seed: self.seed, reach: self.reach, run: self.run };
        Brought { sky: sky.sky, surface, direct, side, query, asking: self.asking, pictures: Kept::of(pictures, self.fractional), transmission: transmission.cloned(), layers: self.layers, along }
    }

    /// Its truth.
    #[function(truth_of = Out::arriving)]
    #[allow(clippy::too_many_arguments)]
    pub fn truth<C: Surface, D: Direct, S: Side, Q: Finds>(
        &self, sky: &Lights, surface: C, direct: D, side: S, query: Q, pictures: Option<&pictures::Value>, transmission: Option<&transmission::Value>,
    ) -> Brought<C, D, S, Q> {
        let along = Along::All { far: self.far };
        Brought { sky: sky.sky, surface, direct, side, query, asking: self.asking, pictures: Kept::of(pictures, self.fractional), transmission: transmission.cloned(), layers: self.layers, along }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: arriving_lights::ports(),
        outputs: vec![arriving_lights::arriving(), Port { name: "truth", ..arriving_lights::arriving() }.truth_of(Out::arriving)],
        knobs: vec![knobs::bounces::seed(1.0), knobs::bounces::reach(8.0), layers_knob(8.0)],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|k| {
            Box::new(NodeInstance {
                seed: k.get("seed") as u32,
                reach: k.get("reach") as f32,
                layers: layers(k),
                run: 0,
                far: lights::far(k),
                asking: Asking::of(k),
                fractional: k.with(FRACTIONAL_COORDINATES.name),
            })
        }))
    }))
}

#[cfg(test)]
#[path = "../../tests/arriving_reference.rs"]
mod tests;
