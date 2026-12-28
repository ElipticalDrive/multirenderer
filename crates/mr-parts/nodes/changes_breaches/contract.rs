//! Probes world changes for breaches of their contract: the reference of world-change sources.
use crate::edges::{contract, the_world::volume};
use mr_core::MetaField;

mr_core::node_type! {
    ChangesBreaches: "Probes world changes for breaches of their contract: the reference of world-change sources.";
    takes { changes: volume::Value }
    gives { breaches: contract::Value }
    fields: &[MetaField::IS_REFERENCE],
}
