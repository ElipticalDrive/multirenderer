//! What feeds how far things are seen where a check reads it: the one node holding it.
use mr_core::{Port, PortRole};

pub fn fed() -> Vec<(Port, &'static [&'static str])> {
    vec![(super::port(PortRole::UNNAMED), &["farthest_seen"])]
}
