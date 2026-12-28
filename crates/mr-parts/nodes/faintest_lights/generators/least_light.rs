//! How faint a light still counts, its knob: one node instance holds it for all lit by the lights.
use crate::edges::faintest_light;
use crate::nodes::faintest_lights::Out;
use crate::setting;
use mr_core::Node;

const WGSL: &str = "fn $self.faintest.stops() -> f32 { return $knob.stops; }";

/// The node: the stops below white.
pub struct NodeInstance(f32);

#[mr_macros::functions]
impl NodeInstance {
    /// The number.
    #[function(gives = Out::faintest)]
    #[inline]
    pub fn faintest(&self) -> f32 {
        self.0
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        outputs: vec![faintest_light::port(Out::faintest)],
        knobs: vec![setting::count("stops", 16.0, (4.0, 24.0), "how many stops below white a light's strength at a point may lie and still count there")],
        code: vec![("wgsl", WGSL)],
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance(k.get("stops") as f32))))
    })
}
