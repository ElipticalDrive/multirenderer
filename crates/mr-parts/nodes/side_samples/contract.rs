//! The light of the side a surface looks to asked at the samples of a view.
use crate::edges::{arriving_light, camera_data, side_light, field};
use mr_core::MetaField;

mr_core::node_type! {
    SideSamples: "The light of the side a surface looks to asked at the samples of a view.";
    takes { side: side_light::Value, view: camera_data::View }
    gives { samples: field::Value<arriving_light::Sample> }
    fields: &[MetaField::IS_PROBE],
}
