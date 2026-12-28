//! Divides a view into tiles.
use crate::edges::{camera_data, tiles};
use mr_core::MetaField;

mr_core::node_type! {
    ViewTiles: "Divides a view into tiles.";
    takes { view: camera_data::View }
    gives { tiles: tiles::Value }
    fields: &[MetaField::IS_COMPARED],
}
