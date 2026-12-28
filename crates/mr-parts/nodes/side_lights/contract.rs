//! The light a surface takes from the side it looks to, as if nothing lay near it: the sky's light on
//! that side, every colour alike, plus the strength of each of the world's lights falling on
//! everything alike (an ambient one) that counts, some colour of it reaching the
//! faintest that counts (`lights::faintest`).
use crate::edges::{
    camera_data, faintest_light, side_light,
    the_world::lighting::{lights, sky::{self, Lights}},
};
use crate::list;
use mr_core::{MetaField, Port};

mr_core::node_type! {
    SideLights: "The light a surface takes from the side it looks to, as if nothing lay near it: the sky's light on that side and the ambient lights.";
    takes { view: camera_data::View, sky: Lights, lights: lights::Value, faintest: faintest_light::Value }
    gives { side: side_light::Value }
    fields: &[MetaField::IS_COMPARED],
}

/// The inputs of a node of this type: the view, the sky's light, the lights and how faint one
/// counts.
pub(crate) fn ports() -> Vec<Port> {
    vec![camera_data::port(In::view), sky::lit::port(In::sky), lights::reading(In::lights).goes_on(list::any::<lights::Light>(), "the sky's light alone"), faintest_light::port(In::faintest)]
}
