//! The knobs a lighting technique and its reference both have, written once for both: each knob's
//! name, meaning, range and steps are the same words for the technique and its reference. Its
//! default is no part of it: each knob is a function of the default, which the node having it states.
use mr_core::KnobDecl;

/// The knobs of occlusion rays.
pub(crate) mod occlusion_rays {
    use super::*;

    /// The knob `occlusion_rays`.
    pub(crate) const fn occlusion_rays(default: f64) -> KnobDecl {
        KnobDecl {
            name: "occlusion_rays",
            default: Some(default),
            doc: "how many occlusion rays per hit (1 to 8, whole)",
            range: Some((1.0, 8.0)),
            step: 1.0,
            spacing: mr_core::Spacing::Logarithmic,
            ..KnobDecl::NONE
        }
    }

    /// The knob `reach`.
    pub(crate) const fn reach(default: f64) -> KnobDecl {
        KnobDecl {
            name: "reach",
            default: Some(default),
            doc: "how far an occlusion ray goes, in lengths of its direction (a cube's diagonal, sqrt 3)",
            range: Some((0.25, 64.0)),
            spacing: mr_core::Spacing::Logarithmic,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of soft shadows: rays towards places across each light's extent.
pub(crate) mod soft_shadows {
    use super::*;

    /// The knob `rays`.
    pub(crate) const fn rays(default: f64) -> KnobDecl {
        KnobDecl {
            name: "rays",
            default: Some(default),
            doc: "how many shadow rays per hit and light towards places across the light's extent, 1 to 16 (whole); a light of no extent takes one",
            range: Some((1.0, 16.0)),
            step: 1.0,
            spacing: mr_core::Spacing::Logarithmic,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of a lit medium (its density the world's media's).
pub(crate) mod lit_steps {
    use super::*;

    /// The knob `steps`.
    pub(crate) const fn steps(default: f64) -> KnobDecl {
        KnobDecl {
            name: "steps",
            default: Some(default),
            doc: "how many equal parts of the ray ask how much of each light is seen from their middle, 1 to 32 (whole)",
            range: Some((1.0, 32.0)),
            step: 1.0,
            spacing: mr_core::Spacing::Logarithmic,
            ..KnobDecl::NONE
        }
    }
}

/// The knobs of bounced rays.
pub(crate) mod bounces {
    use super::*;

    /// The knob `seed`.
    pub(crate) const fn seed(default: f64) -> KnobDecl {
        KnobDecl {
            name: "seed",
            default: Some(default),
            doc: "which bounces",
            step: 1.0,
            ..KnobDecl::NONE
        }
    }

    /// The knob `reach`.
    pub(crate) const fn reach(default: f64) -> KnobDecl {
        KnobDecl {
            name: "reach",
            default: Some(default),
            doc: "how far a bounce ray goes, in lengths of its direction, one long",
            range: Some((1.0, 1024.0)),
            spacing: mr_core::Spacing::Logarithmic,
            ..KnobDecl::NONE
        }
    }
}
