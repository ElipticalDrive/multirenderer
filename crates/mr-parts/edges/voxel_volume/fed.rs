//! What feeds the type where a check reads it: the grid, with code on every device, offering `empty`;
//! and the cells in an ordered map, offering no optional function.
use mr_core::{Port, PortRole};

pub fn fed() -> Vec<(Port, &'static [&'static str])> {
    vec![
        (super::port(PortRole::UNNAMED), &["dense_volume", "cells_volume"]),
    ]
}
