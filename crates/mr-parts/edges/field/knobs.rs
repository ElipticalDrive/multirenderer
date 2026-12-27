//! The knobs a filter over a field and its reference both have, written once for both: each knob's
//! name, meaning, range and steps are the same words for the technique and its reference. Its
//! default is no part of it: each knob is a function of the default, which the node having it states.
use mr_core::KnobDecl;

/// The knobs of a blend with the last frame.
pub(crate) mod history {
    use super::*;

    /// The knob `weight`.
    pub(crate) const fn weight(default: f64) -> KnobDecl {
        KnobDecl {
            name: "weight",
            default: Some(default),
            doc: "the new frame's share of the blend (1: no history)",
            range: Some((0.0, 1.0)),
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of an outline of edges.
pub(crate) mod outline {
    use super::*;

    /// The knob `strength`.
    pub(crate) const fn strength(default: f64) -> KnobDecl {
        KnobDecl {
            name: "strength",
            default: Some(default),
            doc: "how dark an edge is drawn, 0 to 1: a pixel kept at 1 - strength · min(|gx| + |gy|, 1) of itself (0: unchanged; 1: black where the measure reaches 1)",
            range: Some((0.0, 1.0)),
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a tone curve to a white point.
pub(crate) mod white {
    use super::*;

    /// The knob `white`.
    pub(crate) const fn white(default: f64) -> KnobDecl {
        KnobDecl {
            name: "white",
            default: Some(default),
            doc: "the brightness the curve maps to 1",
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of darkened corners.
pub(crate) mod corners {
    use super::*;

    /// The knob `strength`.
    pub(crate) const fn strength(default: f64) -> KnobDecl {
        KnobDecl {
            name: "strength",
            default: Some(default),
            doc: "how dark the corners become (1: black)",
            range: Some((0.0, 1.0)),
            ..KnobDecl::NONE
        }
    }
}

