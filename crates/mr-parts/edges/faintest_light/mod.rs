//! How faint a light still counts, in stops below white (n: strength 2^-n), a whole number: held by one
//! node instance and asked by every node lit by the world's lights (`lights::faintest`), the
//! references too. Its answer is the same whoever asks and whenever.
use mr_core::{Category, Port, Role};

crate::formed::closure! {
    /// What an edge of this type answers, as a provider writes it.
    trait FaintestLight {
        /// The stops below white a light's strength at a point may lie and still count there.
        fn stops() -> f32 => NUMBER;
    }
}

/// The number itself, as its holder gives it.
impl FaintestLight for f32 {
    #[inline]
    fn stops(&self) -> f32 {
        *self
    }
}

/// The value of an edge holding `stops`, for known answers.
pub fn held(stops: f32) -> Value {
    std::sync::Arc::new(stops)
}

/// A port carrying how faint a light still counts. It states no empty value: lights nobody says so
/// of are not all lights, so it is never carried late.
pub fn port(role: impl Role) -> Port {
    Port::of::<Value>(role.name()).modes(mr_core::asking::Modes::SYNCHRONOUS).nothing_back()
        .code("scalar", concat!(module_path!(), "::{open}"))
        .functions(FUNCTIONS)
        .category(Category::new("faintest light", "How many stops below white a light's strength at a point may lie and still count there."))
        .generators(&["least_light"])
}

pub fn edge_type() -> crate::EdgeType {
    crate::EdgeType::of(port)
}
