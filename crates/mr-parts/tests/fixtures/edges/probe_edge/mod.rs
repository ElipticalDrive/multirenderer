//! An edge type the binding tests add to a copy of the tree.
use mr_core::{Category, Port};

pub struct ProbeValue(pub u32);

/// A port carrying the probe value.
pub fn port(name: &'static str) -> Port {
    Port::of::<ProbeValue>(name).modes(mr_core::asking::Modes::SYNCHRONOUS).category(Category::new("probe value", "A number of a probe."))
}

pub fn edge_type() -> crate::EdgeType {
    crate::EdgeType::of(port)
}
