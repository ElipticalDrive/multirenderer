//! Makes a world's media.
use crate::edges::the_world::materials::media;
use mr_core::MetaField;

mr_core::node_type! {
    MediaSource: "Makes a world's media.";
    takes {}
    gives { media: media::Value }
    fields: &[MetaField::IS_SOURCE],
}
