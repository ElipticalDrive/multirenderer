//! The light the world's lights bring asked at the samples of a view.
use crate::edges::{arriving_light, camera_data, direct_light, field};
use mr_core::MetaField;

mr_core::node_type! {
    DirectSamples: "The light the world's lights bring asked at the samples of a view.";
    takes { direct: direct_light::Value, view: camera_data::View }
    gives { samples: field::Value<arriving_light::Sample> }
    fields: &[MetaField::IS_PROBE],
}
