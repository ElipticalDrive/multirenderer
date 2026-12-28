//! What feeds queries and the fields of their hits where a check reads them.
use mr_core::{Port, PortRole};

use crate::edges::field;

pub fn fed() -> Vec<(Port, &'static [&'static str])> {
    vec![
        // A walk with code on every device; cells, whose hits have an exit; triangles, whose faces
        // lie along no axis and whose hits have weights; and triangles with code on every device.
        (super::port(PortRole::UNNAMED), &["dda_query", "cells_query", "mesh_query", "tried_query"]),
        // What each query answers through a camera, every generator of a query in turn.
        (field::parted::<super::Hits>(PortRole::UNNAMED), &["pixel_hits"]),
    ]
}
