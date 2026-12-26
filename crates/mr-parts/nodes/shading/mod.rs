//! Shades a view's hits with materials, the sky's light on a face by its side and the ambient
//! lights of the list; the others, of which it would ask how much is seen from a point, are
//! `lit_shading`'s. Its components share their first inputs ([`ports`]), their function's reads
//! ([`function`]), the run over a node's rows ([`run`]), the WGSL around their colour ([`wgsl!`])
//! and, with the shaders of `lit_shading`, what they read of pictures and how (`materials::Seen`).
use std::sync::Arc;

use crate::edges::{
    camera_data,
    field::{self, Field},
    the_world::{self, lighting::{lights::{self, Light}, sky::{self, Lights}}, materials::{self, Seen, levels, pictures}},
    ray_query::{self, Held, Hit, laid},
};
use crate::image::Rgb;
use mr_core::{
    Access, Members, Extent, Domain, FnDecl, Io, MetaField, Out, Port, Read, Write,
};

mr_core::node_type! {
    Shading: "Shades a view's hits with materials and lights.";
    takes { hits: laid::Value, view: camera_data::View, materials: materials::Value, lights: lights::Value, sky: sky::Lights }
    may_take { pictures: pictures::Value, levels: levels::Value }
    gives { colour: field::Value<Rgb> }
    of { colour: [view] }
    form: &[MetaField::IS_COMPARED],
}

/// The inputs a component of this type reads first, in this order: `hits` (orientation where
/// lit or textured, and what a read of pictures takes, `ray_query::seeing`), `view`, `materials`
/// (their colours), `lights` (their ambient ones shown) and `sky` (as the component reads it), both
/// only with lighting, then the
/// pictures' (`materials::seen_ports`). A component with further inputs adds them after these.
pub(crate) fn ports(sky: Port) -> Vec<Port> {
    let hits = field::parted::<ray_query::Hits>("hits")
        .reads_with(ray_query::ORIENTATION, sky::LIGHTING)
        .reads_with(ray_query::ORIENTATION, pictures::TEXTURES);
    let lit = [lights::reading("lights"), sky].map(|port| port.only_with(sky::LIGHTING));
    let mine = [ray_query::seeing(hits), camera_data::port("view"), the_world::port("materials").reads("materials.colours")];
    mine.into_iter().chain(lit).chain(materials::seen_ports()).collect()
}

/// The input of the first of the pictures' ports.
const PICTURES: usize = 5;

/// The function `colour` over the view's pixels, reading [`ports`], in `apis`.
pub fn function(apis: Vec<&'static str>) -> FnDecl {
    FnDecl {
        reads: vec![
            Read::Input { input: 0, how: Access::AtOwn },
            Read::Input { input: 2, how: Access::AtAny },
            Read::Input { input: 3, how: Access::AtAny },
            Read::Input { input: 4, how: Access::AtAny },
        ]
        .into_iter()
        .chain(materials::seen_reads(PICTURES))
        .collect(),
        writes: vec![Write::Output { port: 0, how: Out::One }],
        apis,
        ..FnDecl::new("colour", Domain::Grid(Extent { input: 1, shape: &camera_data::PIXELS }))
    }
}

/// Runs a node made with the features `features`: `shade(px, hit, list, lights, features,
/// seen)` per pixel (the hit holding what its field holds, the lights none without lighting, `seen`
/// the pictures as the features chose), read from [`ports`], written to the output `colour`.
pub fn run<F: Members>(
    io: &mut Io, features: F, shade: impl Fn([u32; 2], &Hit<Held>, &[materials::Material], &[Light], &F, Seen) -> Rgb,
) {
    let hits: laid::Value = io.input::<laid::Value>(0).clone();
    let list: &materials::Value = io.input(2);
    let f = features.with::<sky::Lit>(|| *io.input::<Lights>(4));
    let lights: &[Light] = io.input_if::<lights::Value>(3).map_or(&[], |l| l);
    let seen = Seen::read(io, &f, PICTURES);
    let extent = io.extent;
    let w = extent[0] as usize;
    let at = |px: [u32; 2]| hits.get(px[1] as usize * w + px[0] as usize);
    let out = Field::from_fn(io, |px| shade(px, &at(px), list, lights, &f, seen));
    io.put::<field::Value<Rgb>>(0, Arc::new(out));
}

/// The WGSL of a component of this type, for `concat!`: the read of pictures
/// (`materials::seen_wgsl!`), then `sky::lit::colour_wgsl!(miss, then)`.
macro_rules! wgsl {
    ($miss:literal, $then:literal) => {
        concat!(
            $crate::edges::the_world::materials::seen_wgsl!("hits"),
            $crate::edges::the_world::lighting::sky::lit::colour_wgsl!($miss, $then)
        )
    };
}
pub(crate) use wgsl;

