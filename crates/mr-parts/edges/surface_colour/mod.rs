//! The colour of a surface itself, whatever light falls on it, by whatever finds it: its
//! material's, a picture's on it. An open function, asked with where a ray met the surface
//! ([`Spot`], which a hit gives); of a spot only its material is said without the feature `textures`
//! ([`Spot::of`]).
use crate::featured::SURFACE_COLOUR;
use crate::spot::{self, Spot};
use mr_core::{Category, Port, Role};

crate::formed::closure! {
    /// What an edge of surface colours answers, as a provider writes it.
    trait Surface {
        /// The colour of the surface met at `at`, whose material is not 0.
        fn colour(at: &Spot => SPOT) -> [f32; 3] => TRIPLE;
    }
}

/// A port carrying the colours of surfaces. It states no empty value: a colour nobody finds is not
/// black, so it is never carried late.
pub fn port(role: impl Role) -> Port {
    Port::of::<Value>(role.name()).modes(mr_core::asking::Modes::SYNCHRONOUS).nothing_back()
        .code("wgsl", crate::side::WGSL)
        .code("wgsl", spot::WGSL)
        .code("scalar", concat!(module_path!(), "::{open}"))
        .functions(FUNCTIONS)
        .category(Category::new("surface colour", "Asked where a ray met a surface, the surface's own colour.").carrying(&[SURFACE_COLOUR]))
        .generators(&["told_surface"])
}

pub fn edge_type() -> crate::EdgeType {
    crate::EdgeType::of(port)
}
