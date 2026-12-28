//! A node of one file.
use super::shared::giving;

pub fn node() -> mr_core::Node {
    mr_core::Node {
        knobs: vec![mr_core::KnobDecl { name: "by", default: Some(1.0), doc: "a knob nothing reads", range: Some((1.0, 2.0)), ..mr_core::KnobDecl::NONE }],
        ..giving("laid_one", 7)
    }
}

#[cfg(test)]
#[path = "tests/laid_one.rs"]
mod tests;
