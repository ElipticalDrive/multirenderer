//! How far from a point a thing may stand and still shadow it, its knob: one node instance holds it
//! for all casting rays towards the lights.
use crate::nodes::light_reaches::Out;

crate::held::node! {
    light_reach: light_reach.far = scale("distance", 1000.0, (1.0, 65536.0), "how far from a point a thing may stand and still shadow it from a light that has a direction alone, as the sun")
        in "scalar", "wgsl"
}
