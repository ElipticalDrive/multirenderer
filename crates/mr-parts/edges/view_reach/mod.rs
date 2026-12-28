//! How far the camera's ray goes, in units of its direction, from the eye to all it meets, also behind
//! what lets light through: held by one node instance and asked by every node finding what a pixel
//! sees and by the shading going on behind it, the references too.
crate::held::edge! {
    /// What an edge of this type answers.
    trait ViewReach {
        /// How far along its ray a pixel sees.
        fn far;
    }
    "view reach", "How far from the eye things are seen, also behind what lets light through.", from "farthest_seen" in "scalar"
}
