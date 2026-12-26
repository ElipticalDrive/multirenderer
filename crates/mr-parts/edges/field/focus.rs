//! The knobs of a blur led by each pixel's distance against a distance in focus, written once
//! for depth of field and its reference: `focus`, `range` and `reach` (each a function of the
//! default its node states), the largest reach [`MOST`].
use mr_core::KnobDecl;

/// The largest reach a pixel takes.
pub(crate) const MOST: u32 = 4;

/// The knob `focus`.
pub(crate) const fn focus(default: f64) -> KnobDecl {
    KnobDecl {
        name: "focus",
        default: Some(default),
        doc: "the distance in focus: a pixel whose hit lies this far away keeps sharp",
        ..KnobDecl::NONE
    }
}

/// The knob `range`.
pub(crate) const fn range(default: f64) -> KnobDecl {
    KnobDecl {
        name: "range",
        default: Some(default),
        doc: "the distance, above 0, over which the blur grows by one pixel of reach: a pixel's reach is the whole part of |distance - focus| / range, at most reach (range 0 or less: every pixel the largest)",
        ..KnobDecl::NONE
    }
}

/// The knob `reach`.
pub(crate) const fn reach(default: f64) -> KnobDecl {
    KnobDecl {
        name: "reach",
        default: Some(default),
        doc: "the largest reach r, 0 to 4 (whole; held to 4, the window its exact means are sized for): a pixel takes the mean of the (2 r + 1)^2 pixels around it; a miss takes the largest",
        range: Some((0.0, 4.0)),
        step: 1.0,
        ..KnobDecl::NONE
    }
}
