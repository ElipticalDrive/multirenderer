//! The share of each of a world's lights seen from any point: how much of it nothing in between
//! stops. Its definition: the share of rays from the point towards the light (across its extent: a
//! direction light's angular size, a point's diameter, an area light's edges) meeting nothing
//! before it (`lights::reach`), a ray through surfaces letting light through bringing the product
//! of the shares they let through; of an ambient light, which comes from no place, always the
//! whole. It takes the view, its hits and its camera for techniques working once a run on what is
//! seen (a map fitted to it); one casting its rays where it is asked reads none of them, and what
//! no function reads is not made for it.
//!
//! Its nodes casting rays share their inputs ([`ports`], [`ports_through`]), what a point's share
//! is found from ([`Around`]) and the rays towards a light ([`panes`]); the references the same as
//! plainly as it is stated ([`exact`]).

pub(crate) use super::panes::seen_wgsl;

use crate::edges::{
    camera, camera_data, field,
    light_reach,
    light_share,
    ray_query::{self, Finds, laid, panes::{Panes, Passes}},
    the_world::{
        lighting::lights::{self, Light},
        materials::{self, Kept, transmission},
    },
};
use crate::featured::{COLOURED_SHADOWS, TRANSPARENCY};
use mr_core::{MetaField, Port};

mr_core::node_type! {
    LightShares: "The share of each of the world's lights seen from any point: of the rays from it towards the light, across its extent, what nothing in between stops.";
    takes {
        hits: laid::Value,
        view: camera_data::View,
        camera: camera::Value,
        lights: lights::Value,
        light_reach: light_reach::Value,
        query: ray_query::Value,
    }
    roles { pictures: materials::pictures::Value, transmission: transmission::Value }
    same { [hits, query] }
    gives { share: light_share::Value }
    fields: &[MetaField::IS_COMPARED],
}

/// The inputs of a node of this type taking no transparency; the lights read
/// by `lights` (a port of [`lights::reading`] or [`lights::across`]).
pub(crate) fn ports(lights: Port) -> Vec<Port> {
    vec![field::parted::<ray_query::Hits>(In::hits), camera_data::port(In::view), camera::port(In::camera), lights, light_reach::port(In::light_reach), ray_query::port(In::query)]
}

/// The inputs of a node going on through surfaces letting light through: [`ports`], the lights
/// read across their extent, the query read as one whose hits hold their orientation and where the
/// ray leaves them with transparency; after them the pictures refining what a surface lets through
/// and the light let through, which with coloured shadows is followed per colour.
pub(crate) fn ports_through() -> Vec<Port> {
    let mut inputs = ports(lights::across(In::lights));
    let query = inputs.pop().expect("the query, last");
    inputs.push(query.reads_with(ray_query::ORIENTATION, TRANSPARENCY).reads_with(ray_query::EXIT, TRANSPARENCY));
    inputs.push(materials::pictures_port());
    inputs.push(transmission::reading(In::transmission).reads_with("materials.transmission", COLOURED_SHADOWS));
    inputs
}

/// What a point's share is found from: the world's lights, the query between a point and each and,
/// where it is given the light surfaces let through, what its rays go on through.
pub struct Around<Q> {
    lights: lights::Value,
    pub query: Q,
    pictures: Kept,
    transmission: Option<transmission::Value>,
    layers: u32,
    /// How far a light with a direction alone reaches (`edges::light_reach`).
    pub far: f32,
}

impl<Q: Finds> Around<Q> {
    /// Of `lights`, those with a direction alone reaching as far as `far`, and `query`, every
    /// surface stopping a ray.
    #[inline]
    pub fn of(lights: &lights::Value, query: Q, far: f32) -> Around<Q> {
        Around { lights: lights.clone(), query, pictures: Kept::default(), transmission: None, layers: 1, far }
    }

    /// Its rays going on through at most `layers` surfaces as `transmission`, refined by `pictures`,
    /// says they let light through; given none, every surface stops them.
    #[inline]
    pub fn through(self, pictures: Kept, transmission: Option<&transmission::Value>, layers: u32) -> Around<Q> {
        Around { pictures, transmission: transmission.cloned(), layers, ..self }
    }

    /// Light `which` of the world's list; past it, none.
    #[inline]
    pub fn light(&self, which: usize) -> Option<Light> {
        self.lights.get(which).copied()
    }

    /// What its rays go on through.
    #[inline]
    pub fn panes(&self) -> Option<Panes<'_, Q, impl Passes>> {
        let (list, pics) = (self.transmission.as_ref()?, self.pictures.seen().textures());
        Some(Panes::new(&self.query, self.layers, transmission::lets(list, pics)))
    }
}
