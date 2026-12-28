//! How far along the camera's ray the world's media are gathered, in units of distance: held by one
//! node instance and asked by every node following a ray through them (`ray_query::bodies`), the
//! references too. A stretch ends there, whether the ray meets something beyond it or nothing.
crate::held::edge! {
    /// What an edge of this type answers.
    trait MediaReach {
        /// How far along a ray media are gathered.
        fn far;
    }
    "media reach", "How far from the eye the world's media are seen.", from "farthest_media" in "scalar"
}
