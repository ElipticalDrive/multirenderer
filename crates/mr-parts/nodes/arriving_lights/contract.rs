//! The light arriving at any point of a surface from other surfaces and past them from the sky, one
//! bounce of it. Its definition: along a direction drawn per pixel and run into the side the
//! surface looks to, as densely as the cosine of its angle to the orientation ([`drawn`]), up to a
//! reach, the light the surface met there gives back, its colour (`edges::surface_colour`) times the
//! light on it, that of the side it looks to (`edges::side_light`) plus that of the world's lights
//! (`edges::direct_light`), each asked of another node just off it, so any technique finding one goes
//! with it; the sky where nothing is met. Where surfaces let light through (the feature
//! `transparency`) the light coming back is what the eye would see along that way: what each met
//! gives back times the share it stops, and what comes from behind it times the share it lets
//! through, per colour.
//!
//! Its nodes share their inputs ([`ports`]), the direction ([`drawn`]) and what a surface is asked by
//! ([`Asking`]).
use crate::edges::{
    arriving_light, camera_data, direct_light, light_reach,
    ray_query::{self, Hit},
    side_light, surface_colour,
    the_world::{lighting::sky::{self, direct}, materials::{self, pictures, transmission}},
};
use crate::directions;
use crate::featured::{MESH_TEXTURES, TEXTURES, TRANSPARENCY};
use crate::random::hash;
use crate::spot::{InPicture, Spot};
use mr_core::{Knobs, Members, MetaField, Port, Ray};

/// The direction off a surface oriented `n` drawn for pixel `px` in run `run` by `seed`, one
/// long: as dense as the cosine of its angle to n, so that the mean of the light along many is the
/// light arriving; over the whole sphere evenly where there is no orientation. A place (x, y) even
/// on the unit disc ([`direct::place`]), r from its centre, is lifted to the sphere's point
/// (2 x sqrt(1 - r^2), 2 y sqrt(1 - r^2), 1 - 2 r^2), as even there, and that turned about n
/// ([`directions::turned`]): no step but a root and a quotient is one devices round apart.
#[inline]
pub(crate) fn drawn(seed: u32, px: [u32; 2], one_run: u32, n: [f32; 3]) -> [f32; 3] {
    let [x, y] = direct::place(px, hash(seed ^ hash(one_run)));
    // Whole numbers below 2^23, so each step but the root and the product with it is exact.
    let (half, r2) = (direct::HALF as f32, (x * x + y * y) as f32);
    let up = 2.0 * (half * half - r2).sqrt() / (half * half);
    directions::turned(n, [x as f32 * up, y as f32 * up, 1.0 - 2.0 * r2 / (half * half)])
}

mr_core::node_type! {
    ArrivingLights: "The light arriving at any point of a surface from other surfaces, one bounce: what the surface met along a direction drawn per pixel and run gives back, its colour and the light on it taken from other node instances; the sky where nothing is met.";
    takes {
        view: camera_data::View,
        sky: sky::Lights,
        surface: surface_colour::Value,
        direct: direct_light::Value,
        side: side_light::Value,
        query: ray_query::Value,
        light_reach: light_reach::Value,
    }
    roles {
        pictures: pictures::Value,
        transmission: transmission::Value,
    }
    gives { arriving: arriving_light::Value }
    fields: &[MetaField::IS_COMPARED],
}

/// What of a surface met its colour is asked by, as the view asks: with textures the place on it, with
/// textures on meshes that in the texture map too, else its material alone.
#[derive(Clone, Copy)]
pub(crate) struct Asking {
    textures: bool,
    mesh_textures: bool,
}

impl Asking {
    /// Of a node made with `k`.
    pub fn of(k: &Knobs) -> Asking {
        Asking { textures: k.with(TEXTURES.name), mesh_textures: k.with(MESH_TEXTURES.name) }
    }

    /// The surface `ray` met as `h`, of orientation `m`.
    #[inline]
    pub fn spot<O: Members>(self, h: &Hit<O>, ray: &Ray, m: [f32; 3]) -> Spot {
        if !self.textures {
            return Spot::of(h.material);
        }
        let spot = ray_query::spot_on(h, ray, m);
        Spot { mapped: if self.mesh_textures { spot.mapped } else { InPicture::NONE }, ..spot }
    }
}

/// The inputs of a node of this type: the view, the sky's light, the colours of surfaces, the light of
/// the lights and of the side they look to, the query (its hits holding their orientation, and with
/// textures on meshes their place in the texture map, with transparency where the ray leaves them),
/// the pictures refining what a surface lets through, the light the materials let through, and how far
/// the lights reach, as far as the truth looks.
pub(crate) fn ports() -> Vec<Port> {
    vec![
        camera_data::port(In::view),
        sky::lit::port(In::sky),
        surface_colour::port(In::surface),
        direct_light::port(In::direct),
        side_light::port(In::side),
        ray_query::port(In::query).reads(ray_query::ORIENTATION).reads_with(ray_query::MAPPED, MESH_TEXTURES).reads_with(ray_query::EXIT, TRANSPARENCY),
        materials::pictures_port(),
        transmission::reading(In::transmission),
        light_reach::port(In::light_reach),
    ]
}

/// The output of a node of this type: what the colours and the light it asks for support (a picture, a
/// light's extent), the light brought does too.
pub(crate) fn arriving() -> Port {
    arriving_light::port(Out::arriving).carries(In::surface).carries(In::direct)
}

#[cfg(test)]
#[path = "tests/contract.rs"]
mod tests;
