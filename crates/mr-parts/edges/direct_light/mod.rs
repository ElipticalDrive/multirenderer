//! The light the world's lights bring straight to a point of a surface, per colour, by whatever
//! technique sums it: what the surface gives back is its colour times that, beside the light of
//! the sky's side and what arrives from other surfaces. An open function, asked at any point (already
//! off the face it lies on) with the orientation of the surface there.
use crate::featured::LIGHT_DIRECT;
use mr_core::{Category, Port, Role};

crate::formed::closure! {
    /// What an edge of direct light answers, as a provider writes it.
    trait Direct {
        /// The light the lights bring at `p` off a surface oriented `n`, per colour, for pixel `px` (what
        /// a technique drawing its rays draws them by).
        fn direct(p: [f32; 3] => TRIPLE, n: [f32; 3] => TRIPLE, px: [u32; 2] => PIXEL) -> [f32; 3] => TRIPLE;
    }
}

/// A port carrying the light of the world's lights at a point. It states no empty value: light nobody
/// sums is not none, so it is never carried late.
pub fn port(role: impl Role) -> Port {
    Port::of::<Value>(role.name()).modes(mr_core::asking::Modes::SYNCHRONOUS).nothing_back()
        .code("scalar", concat!(module_path!(), "::{open}"))
        .functions(FUNCTIONS)
        .category(Category::new("direct light", "Asked at a point of a surface, the light the world's lights bring straight to it.").carrying(&[LIGHT_DIRECT]))
        .generators(&["told_direct"])
}

pub fn edge_type() -> crate::EdgeType {
    crate::EdgeType::of(port)
}
