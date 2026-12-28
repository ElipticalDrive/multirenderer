//! What feeds the type where a check reads it.
use mr_core::{Port, PortRole};

pub fn fed() -> Vec<(Port, &'static [&'static str])> {
    vec![
        (super::port(PortRole::UNNAMED), &["picked_camera", "random_camera"]),
    ]
}
