//! A generator's pinhole camera, posed anew each run: what the generators of cameras share,
//! each stating the pose of a run.
use std::sync::Arc;

use super::{PINHOLE_WGSL, Pinhole};
use mr_core::{KnobDecl, Knobs, Node, Port};

mr_core::roles! { out { camera: super::Value } }

/// The camera of a run, by its number (0 the first).
pub(crate) type Poses = Box<dyn Fn(u32) -> Pinhole + Send>;

pub struct NodeInstance {
    poses: Poses,
    run: u32,
    camera: Arc<Pinhole>,
}

#[mr_macros::functions]
impl NodeInstance {
    /// A new run begins: its camera posed.
    #[function]
    fn r#move(&mut self) {
        self.camera = Arc::new((self.poses)(self.run));
        self.run += 1;
    }

    /// Its camera.
    #[function(gives = Out::camera)]
    #[inline]
    pub fn camera(&self) -> Arc<Pinhole> {
        self.camera.clone()
    }

    #[state]
    fn words_version(&self) -> u64 {
        self.run as u64
    }
    /// The camera, then the run (which the code does not read).
    #[state]
    fn words(&self) -> Vec<Vec<u32>> {
        let mut words = self.camera.words();
        words.push(self.run);
        vec![words]
    }
    #[state]
    fn takes_words(&self) -> bool {
        true
    }
    #[state]
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        let mut words = words.into_iter().next().expect("the camera's binding");
        self.run = words.pop().expect("the run");
        self.camera = Arc::new(Pinhole::of_words(&words));
    }
}

/// The generator giving on `output`, its output `camera`, the camera `poses` makes of its knobs, a
/// new one each run.
pub(crate) fn node(output: Port, knobs: Vec<KnobDecl>, poses: fn(&Knobs) -> Poses) -> Node {
    NodeInstance::node("scalar", Node {
        outputs: vec![output],
        knobs,
        code: vec![("wgsl", PINHOLE_WGSL)],
        ..Node::new(mr_core::instance_maker(move |k| {
            let poses = poses(k);
            let camera = Arc::new(poses(0));
            Box::new(NodeInstance { poses, run: 0, camera })
        }))
    })
}
