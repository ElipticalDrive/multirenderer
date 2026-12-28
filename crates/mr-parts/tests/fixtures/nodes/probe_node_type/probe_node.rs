//! A node the binding tests add to a copy of the tree, as `scripts/new_node.py --type` writes one:
//! it uses the probe edge type and names its reference by its value.
use crate::edges::probe_edge;
use crate::nodes::probe_node_type::Out;
use mr_core::{Node, Domain, DynInstance, FnDecl, Io, OutputRole};

struct NodeInstance;

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write::<probe_edge::ProbeValue>(Out::value, probe_edge::ProbeValue(7));
    }
}

pub fn node() -> Node {
    Node {
        outputs: vec![probe_edge::port(Out::value)],
        functions: vec![FnDecl {
            writes: vec![Out::value.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("probe_node", Domain::Once)
        }],
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    }
}
