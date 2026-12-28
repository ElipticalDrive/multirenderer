//! Holds how far from the eye the world's media are seen, for every node asking it.
use crate::edges::media_reach;
use mr_core::MetaField;

mr_core::node_type! {
    MediaReaches: "Holds how far from the eye the world's media are seen, for every node asking it.";
    takes {}
    gives { media_reach: media_reach::Value }
    fields: &[MetaField::IS_SOURCE],
}
