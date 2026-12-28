//! Shades a view's hits: what is done with the surfaces a ray meets and the light at them, each asked
//! of another node, so any technique finding one goes with any finding the others. Its definition:
//! the colour of a surface is its own (`edges::surface_colour`) times the light on it: the light of
//! the side it looks to (`edges::side_light`), dimmed by how open the sky is there
//! (`edges::sky_openness`), plus the light the world's lights bring straight there
//! (`edges::direct_light`), plus what arrives from other surfaces (`edges::arriving_light`), the last
//! two asked, as the first, at the hit point: the camera's ray for the pixel at the hit's `t`, moved off
//! the face along the hit's orientation (`sky::direct::point`). A miss shows the sky. Light is
//! asked for with the feature lighting alone: without it a surface shows its own colour, a miss
//! black. How open the sky is is asked with occlusion, the light arriving with bounces; as the first
//! approximates the second, with both the sky is taken as open. With transparency the camera's ray goes on
//! through the surfaces letting light through, a query asked again behind each, every surface met
//! shaded so and weighted by the light let through before it and held back by it. With media between
//! surfaces too, the light from behind the first surface is taken away and scattered in by the media
//! it crosses on the way there, as another node says they do (`edges::medium_stretch`); those before
//! the first surface are not the shading's.
//!
//! Its nodes share their inputs ([`ports`]) and what the camera's ray goes on through ([`panes`],
//! [`Behind`]); a technique's way through the surfaces is [`through`], the references'
//! `ray_query::panes::through`.
use crate::edges::{
    arriving_light,
    camera, camera_data, direct_light,
    field,
    medium_stretch::{self, Gathered, Stretches, exact},
    ray_query::{self, Full, Hit, RayQuery, Set, laid, bodies::{self, Walk, cells, stretches}, panes::{Met, Panes, Passes, Way}},
    side_light, sky_openness, surface_colour,
    the_world::{lighting::sky::{self, Lights}, materials::{self, pictures, transmission}},
};
use crate::featured::{BOUNCES, LIGHTING, MEDIA, MEDIA_BETWEEN_SURFACES, MESH_TEXTURES, OCCLUSION, TRANSPARENCY};
use crate::image::Rgb;
use crate::list;
use mr_core::{Knobs, Members, MetaField, OwnFacts, Port, Ray};

mr_core::node_type! {
    LitShading: "Shades a view's hits, asking other node instances for the surfaces and the light: the colour of the surface met times the light on it, that of the side it looks to, dimmed where asked for by how open the sky is there, plus that of the world's lights, plus where asked for what arrives from other surfaces; through surfaces letting light through the media between them, taken from another node instance too; the sky on a miss; without lighting the surface's colour as it is, black on a miss.";
    takes {
        hits: laid::Value,
        view: camera_data::View,
        camera: camera::Value,
        surface: surface_colour::Value,
        sky: Lights,
        direct: direct_light::Value,
        side: side_light::Value,
    }
    roles {
        openness: sky_openness::Value,
        arriving: arriving_light::Value,
        stretch: medium_stretch::Value,
        query: ray_query::Value,
        pictures: pictures::Value,
        transmission: transmission::Value,
    }
    gives { colour: field::Value<Rgb> }
    of { colour: [view] }
    cases { camera::EDGE }
    fields: &[MetaField::IS_COMPARED],
}

/// What a node of this type states of the roles not every one has: the query asked again is of
/// the data the hits are of, and with bounces nothing shows of occlusion.
pub(crate) fn own() -> OwnFacts {
    OwnFacts::default().same([In::hits, In::query]).hides(BOUNCES.name, [OCCLUSION.name])
}

/// The inputs of a node of this type: the hits (their orientation where lit, textured or let
/// through, what a surface's colour is asked with, `ray_query::seeing`, and with transparency where
/// the ray leaves what it hit), the view, the camera, the colours of surfaces; only with lighting the
/// sky's light, the lights' and the side's; how open the sky is (with occlusion too) and the light
/// arriving from other surfaces (with bounces too); what the media do over a stretch (only with
/// media between surfaces; whether there are media the view says); and only with transparency the
/// query (its hits holding their orientation, where the ray leaves them and with textures on meshes
/// their place in the texture map), the light let through and the pictures refining it.
pub(crate) fn ports() -> Vec<Port> {
    let hits = [LIGHTING, pictures::TEXTURES, TRANSPARENCY].into_iter()
        .fold(field::parted::<ray_query::Hits>(In::hits), |hits, with| hits.reads_with(ray_query::ORIENTATION, with))
        .reads_with(ray_query::EXIT, TRANSPARENCY);
    let query = ray_query::port(In::query).reads_with(ray_query::ORIENTATION, TRANSPARENCY).reads_with(ray_query::EXIT, TRANSPARENCY)
        .reads_with(ray_query::MAPPED, MESH_TEXTURES);
    vec![
        ray_query::seeing(hits),
        camera_data::port(In::view).reads(MEDIA.name),
        camera::port(In::camera),
        surface_colour::port(In::surface),
        sky::lit::port(In::sky).only_with(LIGHTING),
        direct_light::port(In::direct).only_with(LIGHTING),
        side_light::port(In::side).only_with(LIGHTING),
        sky_openness::port(In::openness).only_with(LIGHTING).only_with(OCCLUSION).optional(),
        arriving_light::port(In::arriving).only_with(LIGHTING).only_with(BOUNCES).optional(),
        medium_stretch::port(In::stretch).only_with(MEDIA_BETWEEN_SURFACES).optional(),
        query.only_with(TRANSPARENCY).optional(),
        materials::pictures_port(),
        transmission::reading(In::transmission).goes_on(list::any::<transmission::Transmission>(), "every material opaque"),
    ]
}

/// The output of a node of this type: what its surfaces' colours and its lights' light support (a
/// picture, a light's extent), its colour does too.
pub(crate) fn colour() -> Port {
    field::port::<Rgb>(Out::colour).carries(In::surface).carries(In::direct)
}

/// What the camera's rays go on through, at most `layers` surfaces each: `query` asked again behind
/// each, the light `list` lets through refined by the textures `pics`; none without `list`
/// (transparency off).
#[inline]
pub fn panes<'a, Q: ?Sized>(
    query: &'a Q, list: Option<&'a transmission::Value>, pics: Option<pictures::Shown<'a>>, layers: u32,
) -> Option<Panes<'a, Q, impl Passes>> {
    list.map(|list| Panes::new(query, layers, transmission::lets(list, pics)))
}

/// How far a node of this type made with `k` follows the camera's ray behind what lets light through
/// (`camera_data::far`): only with transparency; without it it asks no query, and 0.
pub fn far(k: &Knobs) -> f32 {
    if k.with(TRANSPARENCY.name) { camera_data::far(k) } else { 0.0 }
}

/// How far the media between surfaces are gathered by a node of this type made with `k`
/// (`bodies::far`): only with media between surfaces, and where its view asks for media.
pub fn media(k: &Knobs) -> Option<f32> {
    (k.with(MEDIA_BETWEEN_SURFACES.name) && k.holds(In::view, MEDIA.name)).then(|| bodies::far(k))
}

/// The media behind the first surface a pixel's ray meets, for a shading going on through surfaces:
/// who says what they do, asked along `ray`, pixel `px`'s.
pub struct Behind<'a, M: ?Sized> {
    pub stretch: &'a M,
    pub ray: &'a Ray,
    pub px: [u32; 2],
    /// How far along it they are gathered.
    pub far: f32,
}

impl<M: Stretches + ?Sized> Behind<'_, M> {
    /// The light `gathered` up to a cell the ray came from (`walk`), farther by the media before the
    /// next it met, `way`.
    #[inline]
    pub fn on(&self, walk: &mut Walk, way: &Way, gathered: &mut Gathered) {
        walk.meets(way.from, &way.h, |from, length, which| gathered.through(&self.stretch.seen(self.ray, from, length, which, self.px)));
    }

    /// The light `c` leaving surface `i` (from 1 on) of those `met` along the ray as it arrives at
    /// the one before it, for the references: through the stretches between them ([`stretches`]),
    /// the farthest first, each asked for its bounds rounded to f32 once, in f64.
    pub fn arrives(&self, met: &[Met], i: usize, c: [f64; 3]) -> [f64; 3] {
        let cells = cells(met.iter().flat_map(|m| m.crossed.iter().chain([&m.way])).map(|way| &way.h), self.far);
        let at = |i: usize| met[..=i].iter().map(|m| m.crossed.len() + 1).sum::<usize>() - 1;
        let between = stretches(&cells[at(i - 1)..at(i)], cells[at(i)].from);
        between.iter().rev().fold(c, |c, s| exact(self.stretch, self.ray, [s.from, s.to], s.which, self.px, c))
    }
}

/// The media behind the first surface along `ray`, pixel `px`'s, as `stretch` says they do: only
/// where it is given and the view asks for them, as far as `media` says ([`media()`]).
#[inline]
pub fn between<'a, M: Stretches + ?Sized>(stretch: Option<&'a M>, media: Option<f32>, ray: &'a Ray, px: [u32; 2]) -> Option<Behind<'a, M>> {
    stretch.zip(media).map(|(stretch, far)| Behind { stretch, ray, px, far })
}

/// Front to back along the camera's ray: the colour `shade(hit)` gives each surface met
/// (a miss too), each weighted by the share of light let through by the surfaces before
/// it and by the share it does not let through itself ([`Panes::share`]), the next found behind each
/// letting light through ([`Panes::each`]) as far as `far` along the ray ([`far()`]), until a
/// surface lets nothing through, the sky, or `panes.layers` surfaces were met; the light let
/// through the last of those is lost. With `media` what lies behind the first surface is seen
/// through the media between it and the first. Each step an f32 one ([`Gathered`]). Without `panes`
/// (transparency off): `shade(h)` alone.
pub fn through<O: Members, I: Set, Q: RayQuery<I> + ?Sized, S: Passes, M: Stretches + ?Sized>(
    h: &Hit<O>, ray: &Ray, far: f32, panes: Option<&Panes<Q, S>>, media: Option<&Behind<M>>, shade: impl Fn(&Hit<Full>) -> Rgb,
) -> Rgb {
    let way = Way::first(h.kept_in(Full::NONE));
    let Some(panes) = panes else { return shade(&way.h) };
    let (mut walk, mut light) = (media.map(|m| (m, Walk::behind(&way.h, m.far))), Gathered::EYE);
    let mut first = true;
    panes.each(ray, way, far, |way, surface| {
        if let Some((media, walk)) = walk.as_mut().filter(|_| !std::mem::take(&mut first)) {
            media.on(walk, way, &mut light);
        }
        if surface {
            light.surface(*shade(&way.h), panes.share(&way.h));
        }
        light.left != [0.0; 3]
    });
    Rgb(light.out)
}
