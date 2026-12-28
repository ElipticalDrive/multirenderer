//! A list of media for the checks of the readers of a world's media: one medium around the
//! cells ([`Medium::everywhere`]), of density `density` per unit of distance (by default 0.02),
//! scattering all it takes away, none in any cell; the same each run.
use std::sync::Arc;

use crate::edges::the_world::materials::media::{self, Medium};
use crate::nodes::media_source::Out;
use mr_core::{Node, Domain, DynInstance, FnDecl, Io, KnobDecl, OutputRole};

struct NodeInstance(Medium);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write::<media::Value>(Out::media, Arc::new(vec![self.0]));
    }
}

pub fn node() -> Node {
    let density = KnobDecl { name: "density", default: Some(0.02), doc: "the medium's density per unit of distance", range: Some((0.0, 2.0)), ..Default::default() };
    Node {
        outputs: vec![crate::edges::the_world::port(Out::media).gives("materials.media")],
        knobs: vec![density],
        functions: vec![FnDecl {
            writes: vec![Out::media.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("media", Domain::Once)
        }],
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance(Medium::everywhere(k.get("density") as f32)))),
        )
    }
}
