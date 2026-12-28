//! The colours of surfaces asked where rays met them, one per sample of a view.
use crate::edges::{arriving_light, camera_data, field, surface_colour};
use mr_core::MetaField;

mr_core::node_type! {
    SurfaceSamples: "The colours of surfaces asked where rays met them, one per sample of a view.";
    takes { surface: surface_colour::Value, view: camera_data::View }
    gives { samples: field::Value<arriving_light::Sample> }
    fields: &[MetaField::IS_PROBE],
}
