//! Sees a view's shaded colours through the world's media: per pixel, the colour some surface
//! technique gave, changed along the camera's ray from the eye to what it met by the media on the
//! way. What a medium does to the light over a stretch of the ray it takes from another node
//! (`edges::medium_stretch`), so any medium goes with any surface technique; what it says itself is
//! which stretches the ray crosses (`ray_query::bodies`), found by asking the query again behind
//! every cell whose material lets light through, up to one that does not, the end of the media or a
//! number of cells. Where the view does not ask for transparency the first cell met ends it, and so
//! where it asks for media between surfaces: then the shading, whose hits its query is to meet too,
//! sees those behind the first surface itself. Whether light goes on behind a cell is asked as every
//! ray's going on through surfaces is (`ray_query::panes`): of a surface its material's number and
//! its texture at the place met, of a cell within a body its number alone. Its output is a colour in the form, as every
//! shading's.
//!
//! Its components share their inputs ([`ports`]), their element function ([`function`]), how a ray
//! is followed ([`Follows`], [`cells_knob`]).
use std::sync::Arc;

use crate::edges::{
    camera, camera_data,
    field::{self, Field},
    medium_stretch,
    ray_query::{self, Asked, Finds, Full, Hit, RayQuery, Reach, bodies, panes::Passes},
    the_world::{self, materials::{pictures::{self, Shown}, transmission::{self, Transmission}}},
};
use crate::featured::{FRACTIONAL_COORDINATES, MEDIA, MEDIA_BETWEEN_SURFACES, TEXTURES, TRANSPARENCY};
use crate::image::Rgb;
use mr_core::{
    Access, Domain, ElementPart, FnDecl, InputRole, Io, Members, MetaField, OutputRole, OwnFacts, Port,
    Ray, Said, TypePart,
};

mr_core::node_type! {
    Medium: "Sees a view's shaded colours through the world's media: the colour changed along the camera's ray up to what the query meets, by what another node says a medium does over each stretch of it.";
    takes {
        colour: field::Value<Rgb>,
        view: camera_data::View,
        camera: camera::Value,
        query: ray_query::Value,
    }
    roles {
        stretch: medium_stretch::Value,
        pictures: pictures::Value,
        transmission: transmission::Value,
    }
    gives { colour: field::Value<Rgb> }
    of { colour: [view] }
    cases { camera::EDGE }
    form: &[MetaField::IS_COMPARED],
}

/// What a component of this type states of the features not every one has: with media between
/// surfaces it sees none behind the first, so nothing shows of what lets light through.
pub(crate) fn own() -> OwnFacts {
    OwnFacts::default().hides(MEDIA_BETWEEN_SURFACES.name, [TRANSPARENCY.name, TEXTURES.name, FRACTIONAL_COORDINATES.name, CELLS.name])
}

/// The inputs of a component of this type: the shaded colours, the view, the camera,
/// the query, and what the media do over a stretch, the textures refining the light let through and
/// the light the materials let through, all read only with the feature `media`: a view asking it is
/// refused where nobody gives the stretches or the light let through, and where nobody gives the
/// textures only if it asks too for what they may refine ([`REFINED`]). Whether the view goes on
/// through surfaces, with media between them and with textures, it reads as the view says it: what
/// the colour given shows of each is its shading's to support. Which side of a cell its rays meet it
/// reads only where a texture may say something there.
pub(crate) fn ports() -> Vec<Port> {
    vec![
        field::port::<Rgb>(In::colour),
        camera_data::port(In::view).reads(TRANSPARENCY.name).reads(MEDIA_BETWEEN_SURFACES.name)
            .reads(TEXTURES.name).reads(FRACTIONAL_COORDINATES.name),
        camera::port(In::camera),
        ray_query::port(In::query).reads(ray_query::EXIT).reads_while(ray_query::ORIENTATION, REFINED),
        medium_stretch::port(In::stretch).only_with(MEDIA).optional(),
        the_world::port(In::pictures).reads("materials.pictures").only_with(MEDIA).needed_while(REFINED)
            .goes_on(pictures::THERE, "no texture on that side"),
        the_world::port(In::transmission).reads("materials.transmission").only_with(MEDIA).optional(),
    ]
}

/// What a view says for which a texture may refine what the cells a node of this type goes on behind
/// let through.
const REFINED: &[Said] = &[
    Said::Requested(MEDIA.name),
    Said::Requested(TRANSPARENCY.name),
    Said::Requested(TEXTURES.name),
    Said::Unrequested(MEDIA_BETWEEN_SURFACES.name),
];

/// The output of a component of this type: what the colour given supports, it does too.
pub(crate) fn colour() -> Port {
    field::port::<Rgb>(Out::colour).carries(In::colour)
}

/// The element function `through` of a component of this type, per pixel of the view, in `apis`.
pub(crate) fn function(apis: Vec<&'static str>) -> FnDecl {
    let called = [In::camera, In::query, In::stretch].map(|role| role.read(Access::Calls));
    let reads = [In::colour.read(Access::AtOwn)].into_iter().chain(called).chain([In::pictures, In::transmission].map(|role| role.read(Access::AtAny)));
    FnDecl {
        reads: reads.collect(),
        writes: vec![Out::colour.write(mr_core::Out::One)],
        apis,
        ..FnDecl::new("through", Domain::Grid(In::view.extent(&camera_data::PIXELS)))
    }
}

/// [`MEDIA`] as a member of the set of features a node is made with (`crate::featured`).
pub struct Mediated;

impl ElementPart for Mediated {
    const PART: TypePart = crate::featured::part(MEDIA);
    type Value = ();
    const NONE: () = ();
}

/// The knob `cells` of a component of this type ([`Follows`]), its default left to each.
const CELLS: mr_core::KnobDecl = mr_core::KnobDecl {
    name: "cells",
    doc: "the most cells met along one ray, 1 or more (whole); behind the last of them no medium is seen",
    range: Some((1.0, 1024.0)),
    step: 1.0,
    spacing: mr_core::Spacing::Logarithmic,
    only_with: Some(TRANSPARENCY.name),
    ..mr_core::KnobDecl::NONE
};

/// [`CELLS`] of a component stating its default; its technique and its reference have it alike.
pub(crate) fn cells_knob(default: f64) -> mr_core::KnobDecl {
    mr_core::KnobDecl { default: Some(default), ..CELLS }
}

/// How a node follows a ray through the cells letting light through: up to `cells` of them, as
/// `far` as media are gathered (`bodies::far`), and only where it goes `on` behind the first, the
/// view asking for transparency and not for media between surfaces, by textures too where it asks
/// for them.
#[derive(Clone, Copy)]
pub struct Follows {
    pub cells: u32,
    pub far: f32,
    on: bool,
    /// Whether textures refine what is let through, and then whether at the coordinates stated.
    textures: Option<bool>,
}

impl Follows {
    /// As a node of this type made with `k` does.
    pub fn of(k: &mr_core::Knobs) -> Follows {
        let asks = |f: mr_core::Feature| k.holds(In::view, f.name);
        let on = asks(TRANSPARENCY) && !asks(MEDIA_BETWEEN_SURFACES);
        let textures = asks(TEXTURES).then(|| asks(FRACTIONAL_COORDINATES));
        Follows { cells: (k.get("cells") as u32).max(1), far: bodies::far(k), on, textures }
    }

    /// What the cells met let through, of the numbers `list` and, where the view asks for them, the
    /// textures `pictures`.
    #[inline]
    pub fn lets<'a>(&self, list: &'a [Transmission], pictures: Option<&'a pictures::Value>) -> impl Passes + 'a {
        transmission::lets(list, Shown::asked(pictures, self.textures))
    }

    /// What `ray` meets of `query` from `from` along it on; a miss where that is nothing before the
    /// media end.
    #[inline]
    pub fn met<Q: Finds + ?Sized>(&self, query: &Q, ray: &Ray, from: f32) -> Hit<Full> {
        let reach = Reach { from, to: self.far };
        let met = if reach.some() { RayQuery::<Full>::cast(query, ray, reach) } else { None };
        met.unwrap_or(Hit::MISS)
    }

    /// Whether `ray` goes on behind `h`, met from where it left `before` on (none: the first met),
    /// of what `lets` says is let through.
    #[inline]
    pub fn goes_on(&self, lets: &impl Passes, ray: &Ray, before: Option<&Hit<Full>>, h: &Hit<Full>) -> bool {
        self.on && lets.goes_on(before, h, ray)
    }
}

/// What a node of this type asks for a pixel besides its colour and its ray.
pub struct Inputs<'a> {
    pub query: &'a Asked,
    pub stretch: &'a (dyn medium_stretch::Stretches + Send + Sync),
    pub pictures: Option<&'a pictures::Value>,
    pub list: &'a [Transmission],
    /// The camera, and the size of the frame its rays are cast for.
    pub camera: &'a camera::Value,
    pub extent: [u32; 2],
}

/// Runs a node made with the features `f`: per pixel `see(px, colour, ray, inputs)` (the ray the
/// camera's for the pixel) where the set holds [`Mediated`], else the colour as it is.
pub fn run(io: &mut Io, f: impl Members, see: impl Fn([u32; 2], Rgb, &Ray, &Inputs) -> Rgb) {
    let colours: field::Value<Rgb> = io.read::<field::Value<Rgb>>(In::colour).clone();
    let extent = io.extent;
    let at = |px: [u32; 2]| colours.values[(px[1] * extent[0] + px[0]) as usize];
    let given = io.read_if::<medium_stretch::Value>(In::stretch).zip(io.read_if::<transmission::Value>(In::transmission));
    let out = match given.filter(|_| f.holds::<Mediated>()) {
        Some((stretch, list)) => {
            let cam: &camera::Value = io.read(In::camera);
            let query = ray_query::input(io, In::query);
            let inputs = Inputs { query: &query, stretch: medium_stretch::open(stretch), pictures: io.read_if(In::pictures), list, camera: cam, extent };
            Field::from_fn(io, |px| see(px, at(px), &cam.ray(px, extent), &inputs))
        }
        None => Field::from_fn(io, at),
    };
    io.write::<field::Value<Rgb>>(Out::colour, Arc::new(out));
}
