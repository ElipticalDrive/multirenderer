//! Makes changes to a world's meshes.
use crate::edges::the_world::meshes;
use mr_core::MetaField;

mr_core::node_type! {
    MeshesSource: "Makes changes to a world's meshes.";
    takes {}
    gives { changes: meshes::Value }
    fields: &[MetaField::IS_SOURCE],
}
