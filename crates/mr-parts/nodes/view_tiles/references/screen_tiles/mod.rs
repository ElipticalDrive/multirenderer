//! The reference whose declaration and code stand in the type's own directory, as its generator
//! shares them ([`crate::nodes::view_tiles::generators::image_tiles`], which says what it is).

pub fn node() -> mr_core::Node {
    crate::nodes::view_tiles::generators::image_tiles::reference()
}
