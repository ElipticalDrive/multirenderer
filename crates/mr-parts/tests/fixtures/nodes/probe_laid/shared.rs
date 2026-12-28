//! What the type's nodes share: a node giving one number, and its declaration but for what its
//! JSON says.
use super::Out;
use crate::edges::probe_edge::{self, ProbeValue};
use mr_core::{Node, Domain, DynInstance, FnDecl, Io, OutputRole};

struct NodeInstance(u32);

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write::<ProbeValue>(Out::value, ProbeValue(self.0));
    }
}

/// A node giving `value` by the function `name`.
pub fn giving(name: &'static str, value: u32) -> Node {
    Node {
        outputs: vec![probe_edge::port(Out::value)],
        functions: vec![FnDecl {
            writes: vec![Out::value.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new(name, Domain::Once)
        }],
        doc: "",
        ..Node::new(mr_core::instance_maker(move |_| Box::new(NodeInstance(value))))
    }
}
