//! The probe of cameras: the ray through every pixel, stored, so two cameras can be compared.
use crate::edges::{
    camera_data,
    camera::{self, Camera, Sample},
    field,
};
use crate::nodes::camera_samples::{In, Out};
use mr_core::{Node, InputRole};

pub struct NodeInstance;

#[mr_macros::functions]
impl NodeInstance {
    /// The ray through each pixel.
    #[function(gives = Out::rays)]
    #[inline]
    pub fn rays(&self, extent: [u32; 2], camera: impl Camera) -> impl Fn([u32; 2]) -> Sample {
        move |px| Sample(camera.ray(px, extent).ray)
    }
}

const WGSL: &str = "
fn $self.rays(px: vec2<u32>, screen: vec2<u32>) -> RaySample {
    let r = $camera.ray(px, screen);
    return RaySample(r.origin.x, r.origin.y, r.origin.z, r.dir.x, r.dir.y, r.dir.z);
}
";

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![camera::port(In::camera), camera_data::port(In::view)],
        outputs: vec![field::port::<Sample>(Out::rays).sized(In::view.extent(&camera_data::PIXELS))],
        code: vec![("wgsl", WGSL)],
        probes: Some(0),
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    })
}
