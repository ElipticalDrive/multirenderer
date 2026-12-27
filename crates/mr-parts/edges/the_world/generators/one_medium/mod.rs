//! A list of media for the checks of the readers of a world's media: one medium around the
//! cells ([`Medium::everywhere`]), of density `density` per unit of distance (by default 0.02),
//! scattering all it takes away, none in any cell; the same each frame.
use std::sync::Arc;

use crate::edges::the_world::lighting::media::{self, Medium};
use crate::nodes::media_source::Out;
use mr_core::{Component, Domain, DynNode, FnDecl, Io, KnobDecl, OutputRole};

struct Node(Medium);

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write::<media::Value>(Out::media, Arc::new(vec![self.0]));
    }
}

pub type Is<'s> = crate::nodes::media_source::MediaSource<'s>;

pub fn component() -> Component {
    let density = KnobDecl { name: "density", default: Some(0.02), doc: "the medium's density per unit of distance", range: Some((0.0, 2.0)), ..Default::default() };
    Component {
        outputs: vec![crate::edges::the_world::port(Out::media).gives("lighting.media")],
        knobs: vec![density],
        functions: vec![FnDecl {
            writes: vec![Out::media.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("media", Domain::Once)
        }],
        meta: &[("is", "generator")],
        ..Component::new(
            "One medium around the cells, of a density, scattering all it takes away: the media for the checks of their readers.",
            mr_core::node_maker(|k| Box::new(Node(Medium::everywhere(k.get("density") as f32)))),
        )
    }
}
