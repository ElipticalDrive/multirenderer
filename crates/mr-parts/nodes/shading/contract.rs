//! Shades a view's hits with materials, the sky's light on a face by its side and the ambient
//! lights of the list; the others, of which it would ask how much is seen from a point, are
//! `lit_shading`'s. Its nodes share their first inputs ([`ports`]), their function's reads
//! ([`function`]), the run over a node instance's rows ([`run`]), the WGSL around their colour
//! ([`wgsl!`]) and, with the shaders of `lit_shading`, what they read of pictures and how
//! (`materials::Seen`).
use std::sync::Arc;

use crate::edges::{
    camera_data,
    field::{self, Field},
    the_world::{self, lighting::{lights::{self, Light}, sky::{self, Lights}}, materials::{self, Seen, pictures}},
    ray_query::{self, Held, Hit, laid},
};
use crate::image::Rgb;
use crate::list;
use mr_core::{
    Access, InputRole, Members, Domain, FnDecl, Io, MetaField, OutputRole, Port,
};

mr_core::node_type! {
    Shading: "Shades a view's hits with materials and lights.";
    takes { hits: laid::Value, view: camera_data::View, materials: materials::Value, lights: lights::Value, sky: sky::Lights }
    roles { pictures: pictures::Value, levels: materials::levels::Value }
    gives { colour: field::Value<Rgb> }
    of { colour: [view] }
    fields: &[MetaField::IS_COMPARED],
}

/// The inputs a node of this type reads: `hits` (orientation where
/// lit or textured, and what a read of pictures takes, `ray_query::seeing`), `view`, `materials`
/// (their colours), `lights` (their ambient ones shown) and `sky` (as the node reads it), both
/// only with lighting, then the
/// pictures' (`materials::seen_ports`). A node with further inputs adds them after these.
pub(crate) fn ports(sky: Port) -> Vec<Port> {
    let hits = field::parted::<ray_query::Hits>(In::hits)
        .reads_with(ray_query::ORIENTATION, sky::LIGHTING)
        .reads_with(ray_query::ORIENTATION, pictures::TEXTURES);
    let lit = [lights::reading(In::lights).goes_on(list::any::<lights::Light>(), "the sky's light alone"), sky].map(|port| port.only_with(sky::LIGHTING));
    let mine = [ray_query::seeing(hits), camera_data::port(In::view), the_world::port(In::materials).reads("materials.colours").goes_on(list::any::<materials::Material>(), "black surfaces")];
    mine.into_iter().chain(lit).chain(materials::seen_ports()).collect()
}

/// The function `colour` over the view's pixels, reading [`ports`], in `apis`.
pub fn function(apis: Vec<&'static str>) -> FnDecl {
    FnDecl {
        reads: [In::hits.read(Access::AtOwn)]
            .into_iter()
            .chain([In::materials, In::lights, In::sky].map(|role| role.read(Access::AtAny)))
            .chain(materials::seen_reads())
            .collect(),
        writes: vec![Out::colour.write(mr_core::Out::One)],
        apis,
        ..FnDecl::new("colour", Domain::Grid(In::view.extent(&camera_data::PIXELS)))
    }
}

/// Runs a node made with the features `features`: `shade(px, hit, list, lights, features,
/// seen)` per pixel (the hit holding what its field holds, the lights none without lighting, `seen`
/// the pictures as the features chose), read from [`ports`], written to the output `colour`.
pub fn run<F: Members>(
    io: &mut Io, features: F, shade: impl Fn([u32; 2], &Hit<Held>, &[materials::Material], &[Light], &F, Seen) -> Rgb,
) {
    let hits: laid::Value = io.read::<laid::Value>(In::hits).clone();
    let list: &materials::Value = io.read(In::materials);
    let f = features.with::<sky::Lit>(|| *io.read::<Lights>(In::sky));
    let lights: &[Light] = io.read_if::<lights::Value>(In::lights).map_or(&[], |l| l);
    let seen = Seen::read(io, &f);
    let extent = io.extent;
    let w = extent[0] as usize;
    let at = |px: [u32; 2]| hits.get(px[1] as usize * w + px[0] as usize);
    let out = Field::from_fn(io, |px| shade(px, &at(px), list, lights, &f, seen));
    io.write::<field::Value<Rgb>>(Out::colour, Arc::new(out));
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

