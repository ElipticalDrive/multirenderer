//! The reference of shading, as plainly as it is stated. What the camera's ray meets is listed, with
//! the feature `transparency` through the surfaces letting light through (`ray_query::panes::met`),
//! without it the first alone, and composited back to front (`ray_query::panes::through`), with the
//! feature `media_between_surfaces` the light leaving a surface behind the first passing the media
//! between it and the one before (`lit_shading::Behind::arrives`). A miss is the sky's light, black without the
//! feature `lighting`. A surface is its own colour as it is without `lighting`, with it that colour
//! times the light on it: that of its side, with the feature `occlusion` as far as the sky is open
//! there; that the lights bring straight; and with the feature `bounces`, the sky then taken as open,
//! that arriving from other surfaces: each asked of the node instance connected for it, at the hit
//! point moved off the face; summed and multiplied in f64, and rounded once. Where the pixel's ray
//! meets an edge of cells exactly (the corner case [`EDGE`]) the hit point lies on it, and what is
//! asked there is asked on the side the ray is cast, or on any.
mod known;

use crate::edges::{
    arriving_light::Arriving,
    camera::{Camera, EDGE},
    camera_data,
    direct_light::Direct,
    field::Each,
    media_reach::MediaReach,
    medium_stretch::Stretches,
    ray_query::{self, Behind, Finds, Full, Hit, Orientation, panes::{layers, layers_knob, through}},
    side_light::Side,
    sky_openness::Openness,
    surface_colour::Surface,
    the_world::{lighting::sky::{Lights, direct::{at, point}}, materials::{Seen, pictures, transmission}},
    view_reach::ViewReach,
};
use crate::featured::{FRACTIONAL_COORDINATES, LIGHTING, TEXTURES};
use crate::image::Rgb;
use crate::nodes::lit_shading::{self, In, Out};
use crate::sides::{Plane, Turned, allowed, distinct, reached};
use crate::spot::Spot;
use crate::through::Through;
use mr_core::{InputRole, Members, Node, Ray};

/// The node: the most surfaces met along one ray, whether media between surfaces are
/// gathered (where its view asks for them), whether textures are asked for,
/// whether pictures are read at the coordinates stated, and of a ray meeting an edge exactly, whether it is answered on any side of it, else
/// as it is cast, and by which of the answers.
pub struct NodeInstance {
    layers: u32,
    media: bool,
    textures: bool,
    fractional: bool,
    any_side: bool,
    rank: usize,
}

/// The plane of the cell grid in which `ray` met `h`, a face of a cell; none where it met no such.
fn face_met(h: &Hit<Full>, ray: &Ray) -> Option<Plane> {
    let n = h.part::<Orientation>();
    let a = n.iter().position(|x| x.abs() == 1.0)?;
    let plane = (a, h.cell[a] + i32::from(n[a] > 0.0));
    (reached(ray, plane) == h.t).then_some(plane)
}

impl NodeInstance {
    /// What `see` makes of a pixel on a side of the edges its ray meets (none: as it is cast), its
    /// first hit `first` along it: as it is cast, or where that is left free on any side, `through`
    /// the ray without rounding.
    fn on_each_side(&self, first: f32, through: impl Fn() -> Option<Through>, see: impl Fn(Option<&Turned>) -> Rgb) -> Rgb {
        let cast = see(None);
        let free = if self.any_side { through() } else { None };
        let Some(through) = free.filter(|t| t.meets_an_edge(first + 1.0)) else { return cast };
        let answers = allowed(vec![cast], Turned::each(&through).map(|side| vec![see(Some(&side))]), distinct);
        ray_query::ranked(&answers, self.rank).unwrap_or(cast)
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Each pixel's colour; an input existing only with a feature is given with it.
    #[function(gives = Out::colour)]
    #[allow(clippy::too_many_arguments)]
    pub fn colour<O: Members>(
        &self,
        extent: [u32; 2],
        hits: impl Each<Hit<O>>,
        camera: impl Camera,
        surface: impl Surface,
        sky: Option<&Lights>,
        direct: Option<impl Direct>,
        side: Option<impl Side>,
        openness: Option<impl Openness>,
        arriving: Option<impl Arriving>,
        stretch: Option<impl Stretches>,
        query: Option<impl Finds>,
        pictures: Option<&pictures::Value>,
        transmission: Option<&transmission::Value>,
        view_reach: Option<impl ViewReach>,
        media_reach: Option<impl MediaReach>,
    ) -> impl Fn([u32; 2]) -> Rgb {
        let hit = hits.own();
        let far = view_reach.map_or(0.0, |r| r.far());
        let gathered = media_reach.filter(|_| self.media).map(|r| r.far());
        move |px| {
            let (first, ray) = (hit(px), &camera.ray(px, extent));
            // The colour of what was met as `h`, on the side `on` of an edge met exactly.
            let seen = |h: &Hit<Full>, on: Option<&Turned>| {
                if h.material == 0 {
                    return Rgb(sky.map_or([0.0; 3], |l| l.sky));
                }
                let c = surface.colour(&if self.textures { Spot::from(h) } else { Spot::of(h.material) });
                let (Some(direct), Some(side)) = (&direct, &side) else { return Rgb(c) };
                let n = h.part::<Orientation>();
                let p = point(at(ray, h.t), n);
                let p = on.zip(face_met(h, ray)).map_or(p, |(on, plane)| on.beside(plane, p));
                let open = match (&arriving, &openness) {
                    (None, Some(sky)) => sky.open(p, n, px),
                    _ => 1.0,
                };
                let (of_side, straight) = (side.side(p, n, px), direct.direct(p, n, px));
                let others = arriving.as_ref().map_or([0.0; 3], |a| a.arriving(p, n, px));
                Rgb([0, 1, 2].map(|k| {
                    let light = f64::from(of_side[k]) * f64::from(open) + f64::from(straight[k]) + f64::from(others[k]);
                    (f64::from(c[k]) * light) as f32
                }))
            };
            let lets = Seen::of(pictures, self.fractional, None).textures();
            let panes = query.as_ref().and_then(|q| lit_shading::panes(q, transmission, lets, self.layers));
            let media = lit_shading::between(stretch.as_ref(), gathered, ray, px);
            let arrives = |met: &[_], i, c| media.as_ref().map_or(c, |m| m.arrives(met, i, c));
            self.on_each_side(first.t, || camera.exact(px, extent), |on| {
                through::<_, Behind, _, _>(&first, ray, panes.as_ref(), far, arrives, |h| seen(h, on))
            })
        }
    }
}

pub fn node() -> Node {
    crate::featured::by_view(NodeInstance::node("scalar", Node {
        inputs: lit_shading::ports(),
        outputs: vec![lit_shading::colour().sized(In::view.extent(&camera_data::PIXELS))],
        own: lit_shading::own(),
        knobs: vec![layers_knob(8.0), EDGE.knob(0.0), ray_query::rank_knob(0.0)],
        known: mr_core::known_maker(known::answers),
        cases: mr_core::Cases { covers: vec![mr_core::Covers::of(EDGE)], rank: Some(ray_query::RANK), ..Default::default() },
        ..Node::new(mr_core::instance_maker(|k| {
            Box::new(NodeInstance {
                layers: layers(k),
                media: lit_shading::media(k),
                textures: k.with(TEXTURES.name),
                fractional: k.with(FRACTIONAL_COORDINATES.name),
                any_side: k.with(LIGHTING.name) && k.get("ray_through_cell_edge") > 0.0,
                rank: k.get("rank") as usize,
            })
        }))
    }))
}

#[cfg(test)]
#[path = "../../tests/lit_reference.rs"]
mod tests;
