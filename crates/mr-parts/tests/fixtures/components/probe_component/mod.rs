//! A component the binding tests add to a copy of the tree, as `scripts/new_component.py --type` writes one:
//! it uses the probe edge type and names its reference by its value.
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
            ..FnDecl::new("probe_component", Domain::Once)
        }],
        meta: &[("made", "constant")],
        tested: mr_core::tested_by(crate::parts::ProbeNode::ProbeReference),
        ..Component::new("Gives the probe value.", mr_core::node_maker(|_| Box::new(Node)))
    }
}
