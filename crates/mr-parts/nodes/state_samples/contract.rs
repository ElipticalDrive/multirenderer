//! A world state sampled at the samples of a view.
use crate::edges::{camera_data, field, the_world::world_state};
use mr_core::MetaField;

mr_core::node_type! {
    StateSamples: "A world state sampled at the samples of a view: what it says of some cells.";
    takes { state: world_state::Value, view: camera_data::View }
    gives { samples: field::Value<world_state::Sample> }
    fields: &[MetaField::IS_PROBE],
}
