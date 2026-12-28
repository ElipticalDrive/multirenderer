//! Makes what one side of a world's edge says to the other.
use crate::edges::the_world::world_state;
use mr_core::MetaField;

mr_core::node_type! {
    StateSource: "Makes what one side of a world's edge says to the other.";
    takes {}
    gives { state: world_state::Value }
    fields: &[MetaField::IS_SOURCE],
}
