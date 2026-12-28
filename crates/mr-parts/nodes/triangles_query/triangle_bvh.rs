//! Rays against a mesh ([`crate::tree_mesh`]) through a bounding volume hierarchy ([`tree`])
//! built over the triangles' boxes, split at the median of their centres.
use crate::box_tree as tree;
use crate::nodes::triangles_query::two_level;
use crate::tree_mesh::{Rule, boxes};

pub fn node() -> mr_core::Node {
    two_level::node(rule())
}

fn rule() -> Rule<tree::Tree> {
    Rule {
        knobs: vec![],
        build: |c, _| tree::build(&boxes(c)),
    }
}

#[cfg(test)]
#[path = "tests/triangle_bvh.rs"]
mod tests;
