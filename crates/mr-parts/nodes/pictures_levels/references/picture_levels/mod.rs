//! The reference whose declaration and code stand in the type's own directory, as its generator
//! shares them ([`crate::nodes::pictures_levels::generators::texture_levels`], which says what it is).

pub fn node() -> mr_core::Node {
    crate::nodes::pictures_levels::generators::texture_levels::reference()
}
