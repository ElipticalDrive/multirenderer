//! How faint a light still counts, its knob: one node instance holds it for all lit by the lights.
use crate::nodes::faintest_lights::Out;

crate::held::node! {
    faintest: faintest_light.stops = count("stops", 16.0, (4.0, 24.0), "how many stops below white a light's strength at a point may lie and still count there")
        in "scalar", "wgsl"
}
