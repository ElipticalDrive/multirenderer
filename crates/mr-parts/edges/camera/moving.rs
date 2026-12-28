//! A generator's pinhole camera, posed anew each run: what the generators of cameras share,
//! each stating the pose of a run.
use std::sync::Arc;

use super::{PINHOLE_WGSL, Pinhole};
use mr_core::{
    Node, Domain, DynInstance, FnDecl, Io, KnobDecl, Knobs, OutputRole, Port, Read, Write,
};

mr_core::roles! { out { camera } }

/// The camera of a run, by its number (0 the first).
pub(crate) type Poses = Box<dyn Fn(u32) -> Pinhole + Send>;

pub struct NodeInstance {
    poses: Poses,
    run: u32,
    camera: Arc<Pinhole>,
}

/// Its camera, for scalar code built together and its node's own `call` alike.
#[inline]
pub fn camera(instance: &NodeInstance) -> Arc<Pinhole> {
    instance.camera.clone()
}

impl DynInstance for NodeInstance {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            self.camera = Arc::new((self.poses)(self.run));
            self.run += 1;
        } else {
            super::give(io, Out::camera, camera(self));
        }
    }
    fn words_version(&self) -> u64 {
        self.run as u64
    }
    /// The camera, then the run (which the code does not read).
    fn words(&self) -> Vec<Vec<u32>> {
        let mut words = self.camera.words();
        words.push(self.run);
        vec![words]
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        let mut words = words.into_iter().next().expect("the camera's binding");
        self.run = words.pop().expect("the run");
        self.camera = Arc::new(Pinhole::of_words(&words));
    }
}

/// The generator giving on `output`, its output `camera`, the camera `poses` makes of its knobs, a
/// new one each run.
pub(crate) fn node(output: Port, knobs: Vec<KnobDecl>, poses: fn(&Knobs) -> Poses) -> Node {
    Node {
        outputs: vec![output],
        knobs,
        functions: vec![
            FnDecl {
                reads: vec![Read::State],
                writes: vec![Write::State],
                apis: vec!["scalar"],
                ..FnDecl::new("move", Domain::Once)
            },
            FnDecl {
                reads: vec![Read::State],
                writes: vec![Out::camera.write(mr_core::Out::Callable)],
                apis: vec!["scalar", "wgsl"],
                ..FnDecl::new("camera", Domain::Open)
            },
        ],
        code: vec![("wgsl", PINHOLE_WGSL), ("scalar", concat!(module_path!(), "::{camera}"))],
        ..Node::new(mr_core::instance_maker(move |k| {
            let poses = poses(k);
            let camera = Arc::new(poses(0));
            Box::new(NodeInstance { poses, run: 0, camera })
        }))
    }
}
