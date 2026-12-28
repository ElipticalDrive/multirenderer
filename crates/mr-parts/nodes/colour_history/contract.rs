//! Blends a view's colours with those given the run before (an output wired back to an input
//! by a late edge), one pixel with the same pixel.
//!
//! The history is of the view it was made of, which every node of the type keeps from run to run.
//! Where the view it is given does not lead back to that one by its own motion
//! ([`camera_data::View::off`], further than the knob `tolerance`), the camera jumped, or nobody says
//! how it moved: the history starts over, the run's own colours given as they are; so it does where
//! no view is known, in the first run or a node's made anew (a knob set). A run that never came, its
//! view told of no jump to anyone, changes nothing of this: what is compared is the view read last.
use crate::edges::{camera_data, field};
use crate::image::Rgb;
use mr_core::{MetaField, Port};

/// The input `last` of every node of the type: where no run came before, this run's own
/// colours, so a history begins with the picture as it is.
pub fn last() -> Port {
    field::port::<Rgb>(In::last).starts_as(In::colour)
}

/// The input `view` of every node of the type, checked on a camera that moves, and on views picked
/// by hand, each a jump from the one before.
pub fn view() -> Port {
    camera_data::port(In::view).generators(&["moving_pose", "picked_pose"])
}

/// What is done to the last run's colour before the blend: references and techniques are
/// compared within one value only (`none`: the history as given).
const REJECTION: MetaField = MetaField {
    name: "rejection",
    doc: "What is done to the last run's colour before the blend; the values are those its references state, each its own.",
    subtype: true,
    ..MetaField::NONE
};

mr_core::node_type! {
    ColourHistory: "Blends a view's colours with those given the run before, pixel by pixel.";
    takes { colour: field::Value<Rgb>, last: field::Value<Rgb>, view: camera_data::View }
    gives { colour: field::Value<Rgb> }
    of { colour: [view] }
    fields: &[MetaField::IS_COMPARED, REJECTION],
}
