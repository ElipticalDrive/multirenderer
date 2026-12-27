//! An edge type the binding tests add to a copy of the tree.
use mr_core::{Category, Port, Role};

pub struct ProbeValue(pub u32);

/// A port carrying the probe value.
pub fn port(role: impl Role) -> Port {
    Port::of::<ProbeValue>(role.name()).modes(mr_core::asking::Modes::SYNCHRONOUS).nothing_back().never_sent("a probe's number stays where it is made").category(Category::new("probe value", "A number of a probe."))
}

pub fn edge_type() -> crate::EdgeType {
    crate::EdgeType::of(port)
}
