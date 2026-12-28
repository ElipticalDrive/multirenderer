//! What an asynchronous edge states: its knobs. What it does stands in [`crate::asynchronous`].
use crate::{KnobDecl, Spacing};

/// The knobs an asynchronous edge has.
pub(crate) const KNOBS: &[KnobDecl] = &[KnobDecl {
    name: "waiting",
    default: Some(1.0),
    doc: "how many finished values may wait on the edge (a whole number from 1, or inf)",
    range: Some((1.0, 64.0)),
    step: 1.0,
    spacing: Spacing::Logarithmic,
    ..KnobDecl::NONE
}];
