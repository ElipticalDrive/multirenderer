//! A component the binding tests add to a copy of the tree; it uses the probe edge type.
use crate::edges::probe_edge::{self, ProbeValue};
use mr_core::{Component, DynNode, FnDecl, Io, OutputRole};

mr_core::roles! { out { value } }

struct Probe;

impl DynNode for Probe {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::value, ProbeValue(7));
    }
}

pub type Is<'s> = crate::nodes::probe_node::ProbeNode<'s>;

pub fn component() -> Component {
    Component {
        outputs: vec![probe_edge::port(Out::value)],
        functions: vec![FnDecl {
            writes: vec![Out::value.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("produce", mr_core::Domain::Once)
        }],
        meta: &[("is", "fixture"), ("made", "constant")],
        ..Component::new("Produces the probe value.", mr_core::node_maker(|_| Box::new(Probe)))
    }
}
