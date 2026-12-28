//! The technique whose declaration and code stand in the type's own directory, as its
//! generator shares them ([`crate::nodes::triangles_query::generators::tried_query`], which says what it is).

pub fn node() -> mr_core::Node {
    crate::nodes::triangles_query::generators::tried_query::technique()
}
