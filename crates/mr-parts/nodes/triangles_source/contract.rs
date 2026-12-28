//! Makes triangles.
use crate::edges::the_world::meshes::triangles;
use mr_core::MetaField;

mr_core::node_type! {
    TrianglesSource: "Makes triangles.";
    takes {}
    gives { triangles: triangles::Value }
    fields: &[MetaField::IS_SOURCE],
}
