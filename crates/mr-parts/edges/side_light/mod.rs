//! The light a surface takes from the side it looks to, per colour, as if nothing lay near it: the
//! sky's light there, and what falls on everything alike. What the surface gives back is its colour
//! times that, times how open the sky is there. An open function, asked at any point (already off
//! the face it lies on) with the orientation of the surface there.
use mr_core::{Category, Port, Role};

crate::formed::closure! {
    /// What an edge of side light answers, as a provider writes it.
    trait Side {
        /// The light of the side at `p` off a surface oriented `n`, per colour, for pixel `px` (what
        /// a technique drawing its rays draws them by).
        fn side(p: [f32; 3] => TRIPLE, n: [f32; 3] => TRIPLE, px: [u32; 2] => PIXEL) -> [f32; 3] => TRIPLE;
    }
}

/// A port carrying the light of a surface's side. It states no empty value: light nobody tells of is
/// not none, so it is never carried late.
pub fn port(role: impl Role) -> Port {
    Port::of::<Value>(role.name()).modes(mr_core::asking::Modes::SYNCHRONOUS).nothing_back()
        .code("scalar", concat!(module_path!(), "::{open}"))
        .functions(FUNCTIONS)
        .category(Category::new("side light", "Asked at a point of a surface, the light of the side it looks to, as if nothing lay near."))
        .generators(&["told_side"])
}

pub fn edge_type() -> crate::EdgeType {
    crate::EdgeType::of(port)
}
