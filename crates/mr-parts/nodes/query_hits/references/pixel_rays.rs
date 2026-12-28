//! The reference whose declaration and code stand in the type's own directory, as its generator
//! shares them ([`crate::nodes::query_hits::generators::pixel_hits`], which says what it is).

pub fn node() -> mr_core::Node {
    crate::nodes::query_hits::generators::pixel_hits::reference()
}
