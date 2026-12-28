//! Makes world changes.
use crate::edges::{contract, the_world::volume};
use mr_core::MetaField;

mr_core::node_type! {
    ChangesSource: "Makes world changes.";
    takes {}
    gives { changes: volume::Value }
    checked_by { (volume::Value) -> (contract::Value) }
    fields: &[MetaField::IS_SOURCE],
}
