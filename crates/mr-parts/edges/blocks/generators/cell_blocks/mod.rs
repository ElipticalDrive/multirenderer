//! The reference of a world's boxes: every non-empty cell its own block of one cell, from the last
//! cell to the first, so that of two side by side the first given is not the lesser cell and a
//! reader that takes the one is told from a reader that takes the other. The cut that merges nothing.
mod known;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::edges::{
    blocks::{self, Block},
    the_world::geometry,
};
use mr_core::{Component, DynNode, Io};

#[derive(Default)]
struct Node(BTreeMap<[i32; 3], u16>);

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        let changes: &geometry::Value = io.input(0);
        geometry::Cells::apply(&mut self.0, changes);
        let out = self.0.iter().rev().map(|(&cell, &material)| Block { cell, extent: [1, 1, 1], material }).collect();
        io.put::<blocks::Value>(0, Arc::new(out));
    }
}

/// The reference, as the component of its node type declares it.
pub fn reference() -> Component {
    Component {
        inputs: vec![crate::edges::the_world::port("changes").reads("geometry").passive().asynchronous()],
        outputs: vec![blocks::port("blocks")],
        functions: vec![geometry::from_changes("boxes")],
        meta: &[("is", "reference")],
        known: mr_core::known_maker(known::answers),
        ..Component::new(
            "Reference: every non-empty cell its own box of one cell.",
            mr_core::node_maker(|_| Box::new(Node::default())),
        )
    }
}

pub type Is<'s> = crate::nodes::changes_blocks::ChangesBlocks<'s>;

/// The generator the type lists: the reference itself, so that its known answers vouch for what
/// it feeds.
pub fn component() -> Component {
    Component { meta: &[("is", "generator")], ..reference() }
}
