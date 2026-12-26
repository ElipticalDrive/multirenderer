//! The colours of the frame before, moved to this frame's pixels: each pixel's hit is a point of
//! the world, which the last frame's camera saw at some pixel; where that pixel hit the same cell
//! its colour is taken, elsewhere this frame's own. The structures wire it so: `last` from the
//! colour history's output over a late edge, `last_hits` from the hits over a late edge,
//! `last_camera` a second camera node fed the view by a late edge; the output goes to the colour
//! history's input
//! `last`, so every rejection technique after it works on reprojected colours.
//!
//! Its components share their inputs ([`ports`]), their function's reads ([`function`]) and the run
//! of their element functions ([`run`]).
use std::sync::Arc;

use crate::edges::{
    camera::{self, Camera},
    camera_data,
    field,
    ray_query::{self, Hit, laid},
};
use crate::image::Rgb;
use mr_core::{Access, Domain, Extent, FnDecl, Io, MetaField, Out, Port, Read, Write};

/// The inputs of every component of the type, in this order. Of `last`, where no frame came before,
/// this frame's own colours, as at a pixel whose hit the last frame did not see.
pub(crate) fn ports() -> Vec<Port> {
    vec![
        field::port::<Rgb>("colour"),
        field::port::<Rgb>("last").starts_as("colour"),
        field::parted::<ray_query::Hits>("hits"),
        field::parted::<ray_query::Hits>("last_hits"),
        camera::port("camera"),
        camera::port("last_camera"),
        camera_data::port("view"),
    ]
}

/// The function `moved` over the view's pixels, reading [`ports`], in `apis`.
pub(crate) fn function(apis: Vec<&'static str>) -> FnDecl {
    let how = [Access::AtOwn, Access::AtAny, Access::AtOwn, Access::AtAny, Access::Calls, Access::Calls];
    FnDecl {
        reads: how.into_iter().enumerate().map(|(input, how)| Read::Input { input, how }).collect(),
        writes: vec![Write::Output { port: 0, how: Out::One }],
        apis,
        ..FnDecl::new("moved", Domain::Grid(Extent { input: 6, shape: &camera_data::PIXELS }))
    }
}

/// A camera as a dynamic form reads it.
type Seeing = dyn Camera + Send + Sync;

/// The run of [`function`]: the field of `moved`, a component's element function, of each pixel, the
/// frame's size, its colour, the last colours, its hit, the last hits and the two cameras.
pub(crate) fn run<N>(
    node: &N, io: &mut Io,
    moved: impl Fn(&N, [u32; 2], [u32; 2], &Rgb, &field::Value<Rgb>, &Hit<ray_query::Held>, &laid::HitField, &Seeing, &Seeing) -> Rgb,
) {
    let (colours, last): (&field::Value<Rgb>, &field::Value<Rgb>) = (io.input(0), io.input(1));
    let (hits, last_hits): (&laid::Value, &laid::Value) = (io.input(2), io.input(3));
    let (cam, last_cam): (&camera::Value, &camera::Value) = (io.input(4), io.input(5));
    let screen = io.extent;
    let out = field::Field::from_fn(io, |px| {
        let i = px[1] as usize * screen[0] as usize + px[0] as usize;
        moved(node, px, screen, &colours.values[i], last, &hits.get(i), last_hits, &**cam, &**last_cam)
    });
    io.put::<field::Value<Rgb>>(0, Arc::new(out));
}

mr_core::node_type! {
    HistoryMoved: "Moves the colours of the frame before to the pixels of this frame at which what they show is seen now.";
    takes {
        colour: field::Value<Rgb>,
        last: field::Value<Rgb>,
        hits: ray_query::laid::Value,
        last_hits: ray_query::laid::Value,
        camera: camera::Value,
        last_camera: camera::Value,
        view: camera_data::View,
    }
    before { last_hits: hits, last_camera: camera }
    gives { colour: field::Value<Rgb> }
    of { colour: [view] }
    form: &[MetaField::IS_COMPARED],
}
