//! Brings a picture from the size of one view to that of another. What its nodes share:
//! their ports ([`inputs`]).
use crate::edges::{camera_data, field};
use crate::image::Rgb;
use mr_core::{MetaField, Port};

mr_core::node_type! {
    Resampled: "Brings the colours of one view's pixels to the size of another view.";
    takes { colour: field::Value<Rgb>, from: camera_data::View, to: camera_data::View }
    same { [colour, from] }
    gives { colour: field::Value<Rgb> }
    of { colour: [to] }
    fields: &[MetaField::IS_COMPARED],
}

/// The inputs of a node of the type: the colours, the view whose pixels they are, and the
/// view whose size they are brought to.
pub fn inputs() -> Vec<Port> {
    vec![field::port::<Rgb>(In::colour), camera_data::port(In::from), camera_data::port(In::to)]
}
