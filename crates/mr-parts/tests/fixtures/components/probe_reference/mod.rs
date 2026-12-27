//! The reference of the probe node type, which the binding tests add to a copy of the tree.
use crate::edges::probe_edge;
use crate::nodes::probe_node::Out;
use mr_core::{Component, Domain, DynNode, FnDecl, Io, OutputRole};

struct Node;

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write::<probe_edge::ProbeValue>(Out::value, probe_edge::ProbeValue(7));
    }
}

pub type Is<'s> = crate::nodes::probe_node::ProbeNode<'s>;

pub fn component() -> Component {
    Component {
        outputs: vec![probe_edge::port(Out::value)],
        functions: vec![FnDecl {
            writes: vec![Out::value.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("probe_reference", Domain::Once)
        }],
        meta: &[("is", "reference"), ("made", "constant")],
        ..Component::new("Reference: gives the probe value.", mr_core::node_maker(|_| Box::new(Node)))
    }
}
