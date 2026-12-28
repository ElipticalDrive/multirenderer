//! The faces of a world kept up to date by its changes.
use crate::edges::{faces, the_world::volume};
use mr_core::MetaField;

mr_core::node_type! {
    ChangesFaces: "The faces of a world kept up to date by its changes.";
    takes { changes: volume::Value }
    gives { faces: faces::Value }
    fields: &[MetaField::IS_COMPARED],
}
