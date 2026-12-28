//! How faint a light still counts, in stops below white (n: strength 2^-n), a whole number: held by
//! one node instance and asked by every node lit by the world's lights (`lights::faintest`), the
//! references too. Lights nobody says so of are not all lights.
crate::held::edge! {
    /// What an edge of this type answers.
    trait FaintestLight {
        /// The stops below white a light's strength at a point may lie and still count there.
        fn stops;
    }
    "faintest light", "How many stops below white a light's strength at a point may lie and still count there.", from "least_light" in "scalar"
}
