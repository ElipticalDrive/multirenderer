//! The world [`crate::worlds::forest`] made inside a pipeline, standing as it was made.
use mr_core::Node;

/// The settings that shape it.
const OWN: &[&str] = &["extent", "trees", "low", "high", "canopy", "leaves", "seed", "sun_size"];

pub fn node() -> Node {
    crate::nodes::world_source::made(crate::worlds::forest::world(), OWN)
}
