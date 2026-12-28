//! How far from the eye the world's media are seen, its knob: one node instance holds it for all
//! following a ray through them.
use crate::nodes::media_reaches::Out;

crate::held::node! {
    media_reach: media_reach.far = scale("distance", 128.0, (1.0, 65536.0), "how far from the eye the world's media are seen; beyond it they take away and add no light")
        in "scalar", "wgsl"
}
