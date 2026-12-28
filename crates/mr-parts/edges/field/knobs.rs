//! The knobs a filter over a field and its reference both have, written once for both: each knob's
//! name, meaning, range and steps are the same words for the technique and its reference. Its
//! default is no part of it: each knob is a function of the default, which the node having it states.
use mr_core::KnobDecl;

/// The knobs of a blend with the last run.
pub(crate) mod history {
    use super::*;

    /// The knob `weight`.
    pub(crate) const fn weight(default: f64) -> KnobDecl {
        KnobDecl {
            name: "weight",
            default: Some(default),
            doc: "the new run's share of the blend (1: no history)",
            range: Some((0.0, 1.0)),
            ..KnobDecl::NONE
        }
    }

    /// The knob `tolerance`: how far off a view may lead back and still go on. Its default is
    /// about what a pixel spans one unit away (60 degrees over 1080 pixels). Told, the motion of a
    /// camera flown by hand leads back to 6e-6 of a unit at most, on this knob's scale nothing; a
    /// turn by the keys at 165 views a second, untold, is 9e-3 off, a flight 6e-2.
    pub(crate) const fn tolerance() -> KnobDecl {
        let least = 1.0 / 65536.0;
        crate::setting::scale("tolerance", 1.0 / 1024.0, (least, 1024.0), "how far, in units of distance, the camera or the point one unit before it may stand from where the view's motion says it stood, for the history to go on")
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
        crate::setting::scale("white", default, (1.0, 64.0), "the brightness the curve maps to 1")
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

