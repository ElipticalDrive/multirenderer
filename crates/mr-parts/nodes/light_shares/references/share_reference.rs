//! The reference whose declaration and code stand in the type's own directory, as its generator
//! shares them ([`crate::nodes::light_shares::generators::sampled_shares`], which says what it is).

pub fn node() -> mr_core::Node {
    crate::nodes::light_shares::generators::sampled_shares::reference()
}
