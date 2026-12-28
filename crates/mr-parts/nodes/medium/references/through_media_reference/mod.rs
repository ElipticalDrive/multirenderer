//! The reference of the view's colours seen through the world's media (node type `medium`): per
//! pixel the cells the camera's ray meets are listed, the query asked again behind each that lets
//! light through where it is met (`medium::Follows`), up to `cells` of them (a knob); the stretches between the eye
//! and the last of them stated from that list (`ray_query::bodies::stretches`: the space around
//! the cells, each body of touching cells of one material), their bounds in f64; and the colour c
//! given brought from the farthest to the eye, in f64, rounded once: at each stretch times what its
//! medium keeps plus what it adds, as the node giving them says. Without the feature `media` the
//! colour as it is. A ray meeting an edge of cells exactly (the corner case [`EDGE`]) meets the
//! cells of the side it is cast on all along, or is answered on any.
mod known;

use crate::edges::{
    camera::{Camera, EDGE},
    media_reach::MediaReach,
    medium_stretch::{Stretches, exact},
    ray_query::{self, Finds, Full, Hit, beside, bodies::{Stretch, cells, stretches}, panes::{Passes, leaving}},
    the_world::materials::{pictures, transmission},
};
use crate::formed::Each;
use crate::image::Rgb;
use crate::nodes::medium::{self, Follows, In, Out};
use crate::through::Through;
use mr_core::{Node, Ray};

/// The node: how it follows a ray.
pub struct NodeInstance {
    follows: Follows,
    /// Whether a ray meeting an edge exactly is answered on any side of it, else as it is cast.
    any_side: bool,
    rank: usize,
}

impl NodeInstance {
    /// What the ray meets in turn, each letting light through but perhaps the last (a miss the end
    /// of the media), and whether that one ends the ray (else the count did).
    fn met<Q: Finds + ?Sized>(&self, ray: &Ray, query: &Q, far: f32, lets: &impl Passes) -> (Vec<Hit<Full>>, bool) {
        let (mut asked, mut met) = (0.0, Vec::<Hit<Full>>::new());
        for _ in 0..self.follows.cells {
            let h = self.follows.met(query, ray, asked, far);
            let on = self.follows.goes_on(lets, ray, met.last(), &h);
            met.push(h);
            if !on {
                return (met, true);
            }
            asked = leaving(&h);
        }
        (met, false)
    }

    /// [`NodeInstance::walked`] with the query's answers along the ray as cast, or where that is
    /// left free on each side of an edge `through`, the ray without rounding, meets exactly.
    #[allow(clippy::too_many_arguments)]
    fn seen<Q: Finds + ?Sized, M: Stretches + ?Sized>(
        &self, px: [u32; 2], c: Rgb, ray: &Ray, through: impl Fn() -> Option<Through>, query: &Q, stretch: &M, far: f32, lets: &impl Passes,
    ) -> Rgb {
        let free = if self.any_side { through() } else { None };
        beside::on_each_side(query, far, free, self.rank, |q| self.walked(px, c, ray, q, stretch, far, lets))
    }

    /// The colour `c` of pixel `px` seen along `ray` through the media up to `far`, crossed before
    /// the first thing `query` meets that `lets` says light does not go on behind.
    #[allow(clippy::too_many_arguments)]
    fn walked<Q: Finds + ?Sized, M: Stretches + ?Sized>(&self, px: [u32; 2], c: Rgb, ray: &Ray, query: &Q, stretch: &M, far: f32, lets: &impl Passes) -> Rgb {
        let (met, ends) = self.met(ray, query, far, lets);
        let eye = Stretch { from: 0.0, to: 0.0, which: 0 };
        let mut crossed: Vec<Stretch> = [eye].into_iter().chain(cells(&met, far)).collect();
        let last = crossed[crossed.len() - 1];
        if ends {
            crossed.pop();
        }
        let way = stretches(&crossed, if ends { last.from } else { last.to });
        let seen = way.iter().rev().fold(c.map(f64::from), |c, s| exact(stretch, ray, [s.from, s.to], s.which, px, c));
        Rgb(seen.map(|x| x as f32))
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour: the one given, seen along the camera's ray through the world's media where
    /// the node is made with them (then what they do over a stretch and how far they are followed
    /// are given, and the light the materials let through and the textures refining it), else as it
    /// is.
    #[function(gives = Out::colour)]
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn through(
        &self,
        extent: [u32; 2],
        colour: impl Each<Rgb>,
        camera: impl Camera,
        query: impl Finds,
        stretch: Option<impl Stretches>,
        media_reach: Option<impl MediaReach>,
        pictures: Option<&pictures::Value>,
        transmission: Option<&transmission::Value>,
    ) -> impl Fn([u32; 2]) -> Rgb {
        let colour = colour.own();
        let media = stretch.zip(media_reach).zip(transmission).filter(|_| self.follows.media).map(|((m, far), list)| (m, far.far(), list));
        move |px| {
            let c = colour(px);
            media.as_ref().map_or(c, |(m, far, list)| self.seen(px, c, &camera.ray(px, extent), || camera.exact(px, extent), &query, m, *far, &self.follows.lets(list, pictures)))
        }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: medium::ports(),
        outputs: vec![medium::colour()],
        own: medium::own(),
        knobs: vec![medium::cells_knob(64.0), EDGE.knob(0.0), ray_query::rank_knob(0.0)],
        known: mr_core::known_maker(known::answers),
        cases: mr_core::Cases { covers: vec![mr_core::Covers::of(EDGE)], rank: Some(ray_query::RANK), ..Default::default() },
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { follows: Follows::of(k), any_side: k.get("ray_through_cell_edge") > 0.0, rank: k.get("rank") as usize })),
        )
    }))
}

#[cfg(test)]
#[path = "../../tests/through_media_reference.rs"]
mod tests;
