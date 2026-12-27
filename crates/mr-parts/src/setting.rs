//! A knob declared on one line by its nature, whoever declares it: a component, a world. Each states its range,
//! which is no clamp: what a value outside it makes is the declaring part's to say.
use mr_core::{KnobDecl, Spacing};

/// A whole number walked evenly: a count, or one with 0 for none.
pub(crate) const fn count(name: &'static str, default: f64, range: (f64, f64), doc: &'static str) -> KnobDecl {
    KnobDecl { step: 1.0, ..share(name, default, range, doc) }
}

/// A whole number over orders of magnitude, walked in ratio: an edge, a distance, both ends
/// above 0.
pub(crate) const fn size(name: &'static str, default: f64, range: (f64, f64), doc: &'static str) -> KnobDecl {
    KnobDecl { spacing: Spacing::Logarithmic, ..count(name, default, range, doc) }
}

/// Any number over orders of magnitude, walked in ratio: a distance, a brightness, both ends above 0.
pub(crate) const fn scale(name: &'static str, default: f64, range: (f64, f64), doc: &'static str) -> KnobDecl {
    KnobDecl { spacing: Spacing::Logarithmic, ..share(name, default, range, doc) }
}

/// Any number of its range, walked evenly: a share, an angle.
pub(crate) const fn share(name: &'static str, default: f64, range: (f64, f64), doc: &'static str) -> KnobDecl {
    KnobDecl { name, default: Some(default), doc, range: Some(range), ..KnobDecl::NONE }
}

/// How many cells a world changes each value after the first.
pub(crate) const fn edits(default: f64, doc: &'static str) -> KnobDecl {
    count("edits", default, (0.0, 1024.0), doc)
}

/// Which of the random choices of what declares it: any whole number, all alike, the range only
/// where a slider goes and a check tries.
pub(crate) const fn seed(default: f64, doc: &'static str) -> KnobDecl {
    count("seed", default, (0.0, 255.0), doc)
}
