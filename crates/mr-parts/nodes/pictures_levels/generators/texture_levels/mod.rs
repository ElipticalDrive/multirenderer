//! The levels of means of a world's textures, once each time they change: of each texture its
//! levels, each half the size of the one before, a texel the exact mean of the 2 by 2 under it
//! (an odd size's last column or row averaged alone), down to one texel, as the levels type
//! states them (`levels::made`). What the shaders taking pictures read to show a texture far
//! away by the mean of its texels under the pixel, with the feature mip levels. The levels are
//! made by their definition: it is the reference of its type.
mod known;

use std::sync::Arc;

use crate::edges::the_world::{self, materials::{levels, pictures}};
use crate::nodes::pictures_levels::{In, Out};
use mr_core::{Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole};

struct NodeInstance;

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let made = levels::made(io.read::<pictures::Value>(In::pictures));
        io.write::<levels::Value>(Out::levels, Arc::new(made));
    }
}

/// The reference, as the node of its node type declares it.
pub fn reference() -> Node {
    Node {
        inputs: vec![the_world::port(In::pictures).reads("materials.pictures").goes_on(pictures::THERE, "no levels of that texture")],
        outputs: vec![levels::output(Out::levels)],
        functions: vec![FnDecl {
            reads: vec![In::pictures.read(Access::AtAny)],
            writes: vec![Out::levels.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("levels", Domain::Once)
        }],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    }
}

/// The generator the type lists: the reference itself, so that its known answers vouch for what
/// it feeds.
pub fn node() -> Node {
    reference()
}
