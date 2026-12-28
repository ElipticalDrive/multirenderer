//! Shades a view's hits with materials, the sky's light on a face by its side and the ambient
//! lights of the list; the others, of which it would ask how much is seen from a point, are
//! `lit_shading`'s. Its nodes share their first inputs ([`ports`]), the WGSL around their colour
//! ([`wgsl!`]) and, with the nodes of `surface_colours`, what they read of pictures and how
//! (`materials::Seen`).
use crate::edges::{
    camera_data,
    faintest_light::{self, FaintestLight},
    field,
    the_world::{self, lighting::{lights, sky}, materials::{self, pictures}},
    ray_query::{self, laid},
};
use crate::image::Rgb;
use crate::list;
use mr_core::{InputRole, MetaField, Port};

mr_core::node_type! {
    Shading: "Shades a view's hits with materials and lights.";
    takes { hits: laid::Value, view: camera_data::View, materials: materials::Value, lights: lights::Value, sky: sky::Lights, faintest: faintest_light::Value }
    roles { pictures: pictures::Value, levels: materials::levels::Value }
    gives { colour: field::Value<Rgb> }
    of { colour: [view] }
    fields: &[MetaField::IS_COMPARED],
}

/// The inputs a node of this type reads: `hits` (orientation where
/// lit or textured, and what a read of pictures takes, `ray_query::seeing`), `view`, `materials`
/// (their colours), `lights` (their ambient ones shown), `sky` (as the node reads it) and
/// `faintest`, these only with lighting, then the
/// pictures' (`materials::seen_ports`). A node with further inputs adds them after these.
pub(crate) fn ports(sky: Port) -> Vec<Port> {
    let hits = field::parted::<ray_query::Hits>(In::hits)
        .reads_with(ray_query::ORIENTATION, sky::LIGHTING)
        .reads_with(ray_query::ORIENTATION, pictures::TEXTURES);
    let lit = [lights::reading(In::lights).goes_on(list::any::<lights::Light>(), "the sky's light alone"), sky, faintest_light::port(In::faintest)].map(|port| port.only_with(sky::LIGHTING));
    let mine = [ray_query::seeing(hits), camera_data::port(In::view), the_world::port(In::materials).reads("materials.colours").goes_on(list::any::<materials::Material>(), "black surfaces")];
    mine.into_iter().chain(lit).chain(materials::seen_ports()).collect()
}

/// The strength from which on a light counts (`lights::faintest`); without lighting none is asked.
#[inline]
pub(crate) fn faintest(of: Option<impl FaintestLight>) -> f32 {
    of.map_or(0.0, |of| lights::faintest(of.stops()))
}

/// The output of a node of this type.
pub(crate) fn colour() -> Port {
    field::port::<Rgb>(Out::colour).sized(In::view.extent(&camera_data::PIXELS))
}

/// The WGSL of a node of this type, for `concat!`: the read of pictures
/// (`ray_query::spot_wgsl!`, `materials::seen_wgsl!`), then `sky::lit::colour_wgsl!(miss, then)`.
macro_rules! wgsl {
    ($miss:literal, $then:literal) => {
        concat!(
            "$with textures\n",
            $crate::edges::ray_query::spot_wgsl!("hits"),
            "$end\n",
            $crate::edges::the_world::materials::seen_wgsl!(),
            $crate::edges::the_world::lighting::sky::lit::colour_wgsl!($miss, $then)
        )
    };
}
pub(crate) use wgsl;

