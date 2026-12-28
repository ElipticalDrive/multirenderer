//! A pinhole camera as the camera data gives it: an eye looking at a target, with the vertical field
//! of view and the lens shift the camera data holds.
use std::sync::Arc;

use crate::edges::{
    camera::{self, PINHOLE_WGSL, Pinhole},
    camera_data::{self, View},
};
use crate::nodes::view_camera::{In, Out};
use mr_core::{Node, DynInstance};

pub struct NodeInstance {
    camera: Arc<Pinhole>,
    version: u64,
}

#[mr_macros::functions]
impl NodeInstance {
    /// Its camera made as the view stands, new only where that changes it.
    #[function(afresh)]
    fn aim(&mut self, view: &View) {
        let aimed = Pinhole::looking(view.eye, view.target, view.fov, view.shift);
        if aimed.words() != self.camera.words() {
            self.camera = Arc::new(aimed);
            self.version += 1;
        }
    }
    /// Its camera.
    #[function(gives = Out::camera)]
    #[inline]
    pub fn camera(&self) -> Arc<Pinhole> {
        self.camera.clone()
    }
    #[state]
    fn words_version(&self) -> u64 {
        self.version
    }
    #[state]
    fn words(&self) -> Vec<Vec<u32>> {
        vec![self.camera.words()]
    }
    #[state]
    fn takes_words(&self) -> bool {
        true
    }
    #[state]
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        let words = words.into_iter().next().expect("the camera's binding");
        self.camera = Arc::new(Pinhole::of_words(&words));
        self.version += 1;
    }
}

fn new(_: &mr_core::Knobs) -> Box<dyn DynInstance> {
    let p = View::EMPTY;
    Box::new(NodeInstance { camera: Arc::new(Pinhole::looking(p.eye, p.target, p.fov, p.shift)), version: 0 })
}

/// `aim` in WGSL: the camera data made a camera as [`Pinhole::looking`] does, its axes as
/// `camera::aim_wgsl` finds them.
const AIM_WGSL: &str = camera::aim_wgsl!("    $self.p[12] = tan(radians(pose.fov) / 2.0); $self.p[13] = pose.shift;\n");

static CODE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| format!("{PINHOLE_WGSL}{AIM_WGSL}"));

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![camera_data::port(In::view)],
        outputs: vec![camera::port(Out::camera)],
        code: vec![("wgsl", CODE.as_str())],
        ..Node::new(mr_core::instance_maker(new))
    })
}
