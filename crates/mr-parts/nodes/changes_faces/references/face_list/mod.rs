//! The reference whose declaration and code stand in the type's own directory, as its generator
//! shares them ([`crate::nodes::changes_faces::generators::every_face`], which says what it is).

pub fn node() -> mr_core::Node {
    crate::nodes::changes_faces::generators::every_face::reference()
}
