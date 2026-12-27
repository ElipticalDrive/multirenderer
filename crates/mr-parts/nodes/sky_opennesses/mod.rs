//! How open the sky is at any point of a surface: the share of the sky's light on the surface's
//! side the surfaces near do not hide. Its definition: of rays leaving the point into the side the
//! surface looks to, a short way, the share meeting nothing, a ray through surfaces letting light
//! through bringing the product of the shares they let through, as one towards a light does (of a
//! colour its mean: the one number of a light's share, `edges::light_share`); of a surface with no
//! orientation, 1.
//!
//! Its components share their inputs ([`ports`]), their function's reads ([`function`]), what a
//! point's openness is found from ([`Around`]) and the run ([`run`]).
use crate::edges::{
    camera_data,
    ray_query::{self, Finds, panes::{Panes, Passes}},
    sky_openness::{self, Openness},
    the_world::materials::{self, Kept, pictures, transmission::{self, Transparent}},
};
use crate::featured::TRANSPARENCY;
use mr_core::{Access, Domain, FnDecl, InputRole, Io, Members, MetaField, OutputRole, Port};

mr_core::node_type! {
    SkyOpennesses: "How open the sky is at any point of a surface: of rays leaving it into the side the surface looks to, a short way, the share meeting nothing.";
    takes {
        view: camera_data::View,
        query: ray_query::Value,
    }
    may_take {
        pictures: pictures::Value,
        transmission: transmission::Value,
    }
    gives { openness: sky_openness::Value }
    form: &[MetaField::IS_COMPARED],
}

/// The inputs of a component of this type: the view, the query (with transparency
/// its hits holding their orientation and where the ray leaves them), the pictures refining what a
/// surface lets through and the light let through.
pub(crate) fn ports() -> Vec<Port> {
    vec![
        camera_data::port(In::view),
        ray_query::port(In::query).reads_with(ray_query::ORIENTATION, TRANSPARENCY).reads_with(ray_query::EXIT, TRANSPARENCY),
        materials::pictures_port(),
        transmission::reading(In::transmission),
    ]
}

/// The open function `openness` of a component taking [`ports`], in `apis`: what it reads.
pub(crate) fn function(apis: Vec<&'static str>) -> FnDecl {
    FnDecl {
        reads: vec![In::query.read(Access::Calls), In::pictures.read(Access::AtAny), In::transmission.read(Access::AtAny)],
        writes: vec![Out::openness.write(mr_core::Out::Callable)],
        apis,
        ..FnDecl::new("openness", Domain::Open)
    }
}

/// What a point's openness is found from: the query around it and, as the features `F` say, what
/// its rays go on through.
pub struct Around<Q, F> {
    pub query: Q,
    features: F,
    pictures: Kept,
    transmission: Option<transmission::Value>,
}

impl<Q: Finds, F: Members> Around<Q, F> {
    /// Of the inputs of [`ports`], those existing only with a feature given with it.
    #[inline]
    pub fn of(query: Q, features: F, pictures: Kept, transmission: Option<&transmission::Value>) -> Around<Q, F> {
        Around { query, features, pictures, transmission: transmission.cloned() }
    }

    /// What its rays go on through, at most `layers` surfaces each: only with transparency.
    #[inline]
    pub fn panes(&self, layers: u32) -> Option<Panes<'_, Q, impl Passes>> {
        if !self.features.holds::<Transparent>() {
            return None;
        }
        let (list, pics) = (self.transmission.as_ref()?, self.pictures.seen().textures());
        Some(Panes::new(&self.query, layers, transmission::lets(list, pics)))
    }
}

/// The run of a node made with the features `f`: what `openness` (its element function) makes of the
/// inputs [`ports`], handed over on output `port` as its dynamic form.
pub fn run<F: Members, S: Openness + Send + Sync + 'static>(
    io: &mut Io, port: impl OutputRole, f: F, openness: impl Fn(ray_query::Asked, Kept, Option<&transmission::Value>) -> S,
) {
    let query = ray_query::input(io, In::query);
    let pictures = Kept::read(io, &f, In::pictures);
    let transmission = f.holds::<Transparent>().then(|| io.read_if::<transmission::Value>(In::transmission)).flatten();
    let made = openness(query, pictures, transmission);
    sky_openness::put(io, port, made);
}
