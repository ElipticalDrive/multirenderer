//! Shows a world's lights at a day: what the hour, the place and the day of the year change of them,
//! apart from the world, so that another hour makes nothing else of it again.
use crate::edges::the_world::lighting::lights;
use mr_core::MetaField;

mr_core::node_type! {
    LightsOfDay: "Gives a world's lights as they are at an hour of a day.";
    takes { lights: lights::Value }
    gives { lights: lights::Value }
    fields: &[MetaField::IS_COMPARED],
}
