//! Holds how far from a point a thing may stand and still shadow it, for every node asking it.
use crate::edges::light_reach;
use mr_core::MetaField;

mr_core::node_type! {
    LightReaches: "Holds how far from a point a thing may stand and still shadow it, for every node asking it.";
    takes {}
    gives { light_reach: light_reach::Value }
    fields: &[MetaField::IS_SOURCE],
}
