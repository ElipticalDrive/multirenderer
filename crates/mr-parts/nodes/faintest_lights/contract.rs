//! Holds how faint a light still counts, for every node asking it.
use crate::edges::faintest_light;
use mr_core::MetaField;

mr_core::node_type! {
    FaintestLights: "Holds how faint a light still counts, for every node asking it.";
    takes {}
    gives { faintest: faintest_light::Value }
    fields: &[MetaField::IS_SOURCE],
}
