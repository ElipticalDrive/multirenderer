//! The reference face set: the world's cells kept from its changes, and every side of a
//! solid cell whose neighbour there is empty, found by looking at every cell.
mod known;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::edges::{
    faces::{self, Face},
    the_world::volume::{self, SIDES, beside},
};
use crate::nodes::changes_faces::{In, Out};
use mr_core::{Node, DynInstance, Io};

#[derive(Default)]
struct NodeInstance(BTreeMap<[i32; 3], u16>);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let changes: &volume::Value = io.read(In::changes);
        volume::Cells::apply(&mut self.0, changes);
        let mut faces = vec![];
        for (&cell, &material) in &self.0 {
            for normal in SIDES {
                if !self.0.contains_key(&beside(cell, normal)) {
                    faces.push(Face { cell, normal, material });
                }
            }
        }
        io.write::<faces::Value>(Out::faces, Arc::new(faces));
    }
}

/// The reference, as the node of its node type declares it.
pub fn reference() -> Node {
    Node {
        inputs: vec![crate::edges::the_world::port(In::changes).reads("volume").passive()],
        outputs: vec![faces::port(Out::faces)],
        functions: vec![volume::from_changes("faces", In::changes, Out::faces)],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance::default())))
    }
}

/// The generator the type lists: the reference itself, so that its known answers vouch for what
/// it feeds.
pub fn node() -> Node {
    reference()
}
