//! How far from the eye things are seen, its knob: one node instance holds it for all following a
//! pixel's ray.
use crate::nodes::view_reaches::Out;

crate::held::node! {
    view_reach: view_reach.far = scale("distance", 1000.0, (1.0, 65536.0), "how far from the eye things are seen, also behind what lets light through; beyond it is the sky")
        in "scalar", "wgsl"
}
