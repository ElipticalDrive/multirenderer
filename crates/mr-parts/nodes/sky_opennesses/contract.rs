//! How open the sky is at any point of a surface: the share of the sky's light on the surface's
//! side the surfaces near do not hide. Its definition: of rays leaving the point into the side the
//! surface looks to, a short way, the share meeting nothing, a ray through surfaces letting light
//! through bringing the product of the shares they let through, as one towards a light does (of a
//! colour its mean: the one number of a light's share, `edges::light_share`); of a surface with no
//! orientation, 1.
//!
//! Its nodes share their inputs ([`ports`]) and what a point's openness is found from ([`Around`]).
use crate::edges::{
    camera_data,
    ray_query::{self, Finds, panes::{Panes, Passes}},
    sky_openness,
    the_world::materials::{self, Kept, pictures, transmission},
};
use crate::featured::TRANSPARENCY;
use mr_core::{MetaField, Port};

mr_core::node_type! {
    SkyOpennesses: "How open the sky is at any point of a surface: of rays leaving it into the side the surface looks to, a short way, the share meeting nothing.";
    takes {
        view: camera_data::View,
        query: ray_query::Value,
    }
    roles { pictures: pictures::Value, transmission: transmission::Value }
    gives { openness: sky_openness::Value }
    fields: &[MetaField::IS_COMPARED],
}

/// The inputs of a node of this type: the view, the query (with transparency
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

/// What a point's openness is found from: the query around it and, where it is given the light
/// surfaces let through, what its rays go on through.
pub struct Around<Q> {
    pub query: Q,
    pictures: Kept,
    transmission: Option<transmission::Value>,
}

impl<Q: Finds> Around<Q> {
    /// Of the inputs of [`ports`], those existing only with a feature given with it.
    #[inline]
    pub fn of(query: Q, pictures: Kept, transmission: Option<&transmission::Value>) -> Around<Q> {
        Around { query, pictures, transmission: transmission.cloned() }
    }

    /// What its rays go on through, at most `layers` surfaces each.
    #[inline]
    pub fn panes(&self, layers: u32) -> Option<Panes<'_, Q, impl Passes>> {
        let (list, pics) = (self.transmission.as_ref()?, self.pictures.seen().textures());
        Some(Panes::new(&self.query, layers, transmission::lets(list, pics)))
    }
}
