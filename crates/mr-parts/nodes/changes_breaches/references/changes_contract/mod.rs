//! The reference of world-change sources: changes have nothing to be compared with, so this
//! only probes that each run's set keeps the contract of world changes
//! (`volume::breaches`, the test living with the edge type), one breach code per item.
mod known;

use std::sync::Arc;

use crate::nodes::changes_breaches::{In, Out};
use mr_core::scoring::Breach;
use crate::edges::{
    contract,
    the_world::volume::{self},
};
use mr_core::{Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole};

struct NodeInstance;

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let changes: &volume::Value = io.read(In::changes);
        let out: Vec<Breach> = volume::breaches(changes).into_iter().map(Breach).collect();
        io.write::<contract::Value>(Out::breaches, Arc::new(out));
    }
}

pub fn node() -> Node {
    Node {
        inputs: vec![crate::edges::the_world::port(In::changes).reads("volume").passive()],
        outputs: vec![contract::port(Out::breaches)],
        functions: vec![FnDecl {
            reads: vec![In::changes.read(Access::AtAny)],
            writes: vec![Out::breaches.write(mr_core::Out::Emit)],
            apis: vec!["scalar"],
            ..FnDecl::new("breaches", Domain::Once)
        }],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    }
}
