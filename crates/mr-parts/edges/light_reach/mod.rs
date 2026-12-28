//! How far a thing may stand from a point and still hide a light with a direction from it, in units
//! of distance: held by one node instance and asked by every node casting rays towards the world's
//! lights, the references too. A light with a place hides behind what stands before it, however
//! far.
crate::held::edge! {
    /// What an edge of this type answers.
    trait LightReach {
        /// How far a ray towards a light with a direction alone goes.
        fn far;
    }
    "light reach", "How far from a point a thing may stand and still shadow it from a light that has a direction alone, as the sun.", from "farthest_shadow" in "scalar"
}
