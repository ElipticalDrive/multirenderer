//! The probe of cameras: the ray through every pixel, stored, so two cameras can be compared.
use std::sync::Arc;

use crate::edges::{
    camera_data,
    camera::{self, Camera, Sample},
    field::{self, Field},
};
use crate::nodes::camera_samples::{In, Out};
use mr_core::{Access, Component, Domain, DynNode, FnDecl, InputRole, Io, OutputRole};

pub struct Node;

/// The ray through pixel `px`, for scalar code built together (the camera compiled in where the
/// build gives it as its provider's own value) and its node's own `call` alike.
#[inline]
pub fn rays<C: Camera + ?Sized>(_: &Node, px: [u32; 2], extent: [u32; 2], cam: &C) -> Sample {
    Sample(cam.ray(px, extent).ray)
}

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        let cam: &camera::Value = io.read(In::camera);
        let screen = io.extent;
        let out = Field::from_fn(io, |px| rays(self, px, screen, &**cam));
        io.write::<field::Value<Sample>>(Out::rays, Arc::new(out));
    }
}

const WGSL: &str = "
fn $self.rays(px: vec2<u32>, screen: vec2<u32>) -> RaySample {
    let r = $camera.ray(px, screen);
    return RaySample(r.origin.x, r.origin.y, r.origin.z, r.dir.x, r.dir.y, r.dir.z);
}
";

pub type Is<'s> = crate::nodes::camera_samples::CameraSamples<'s>;

pub fn component() -> Component {
    Component {
        inputs: vec![camera::port(In::camera), camera_data::port(In::view)],
        outputs: vec![field::port::<Sample>(Out::rays)],
        functions: vec![FnDecl {
            reads: vec![In::camera.read(Access::Calls)],
            writes: vec![Out::rays.write(mr_core::Out::One)],
            apis: vec!["scalar", "wgsl"],
            ..FnDecl::new("rays", Domain::Grid(In::view.extent(&camera_data::PIXELS)))
        }],
        code: vec![("wgsl", WGSL), ("scalar", concat!(module_path!(), "::{rays}"))],
        meta: &[("is", "probe")],
        probes: Some(0),
        ..Component::new(
            "Probe of cameras: the ray through every pixel.",
            mr_core::node_maker(|_| Box::new(Node)),
        )
    }
}
