//! Holds how far from the eye things are seen, for every node asking it.
use crate::edges::view_reach;
use mr_core::MetaField;

mr_core::node_type! {
    ViewReaches: "Holds how far from the eye things are seen, for every node asking it.";
    takes {}
    gives { view_reach: view_reach::Value }
    fields: &[MetaField::IS_SOURCE],
}
