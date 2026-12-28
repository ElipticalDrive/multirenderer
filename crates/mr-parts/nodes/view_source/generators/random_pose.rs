//! A generator of camera data for the checks of nodes: an output of `w` by `h`, and each
//! run an eye at a random place within `distance` cells of the origin, looking at a random
//! point within 4 cells of it, never straight up or down, through a camera of a field of view
//! between 30 and 90 degrees, a lens shift between -1 and 1 and a height between 8 and 64 cells,
//! and a random view's number (given where a reader reads it). `seed` chooses them.
use crate::edges::camera_data::{self, View};
use crate::setting;
use crate::nodes::view_source::Out;
use mr_core::{Node, Domain, DynInstance, FnDecl, Io, OutputRole, Read, Write};
use crate::random::{self, hash};

struct NodeInstance {
    seed: u32,
    distance: f32,
    /// The output's size, the same every run.
    size: [u32; 2],
    run: u32,
}

impl NodeInstance {
    fn view(&self) -> View {
        let s = random::of_run(self.seed, self.run);
        let r = |i: u32| random::unit(hash(s ^ i));
        let [eye, mut target] = random::eye_and_target(s, self.distance);
        // Never straight up or down: the target at least a cell away across the ground.
        if (target[0] - eye[0]).hypot(target[2] - eye[2]) < 1.0 {
            target[0] = eye[0] + 1.0;
        }
        View { eye, target, w: self.size[0], h: self.size[1], fov: 30.0 + 60.0 * r(6), shift: 2.0 * r(7) - 1.0, height: 8.0 + 56.0 * r(9), number: hash(s ^ 8) }
    }
}

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write::<View>(Out::view, self.view());
        self.run += 1;
    }
}

pub fn node() -> Node {
    Node {
        outputs: vec![camera_data::port(Out::view).gives(camera_data::NUMBER).within(camera_data::ODD, &[("w", 33.0), ("h", 33.0)])],
        knobs: vec![
            setting::seed(1.0, "which poses and lenses"),
            setting::share("distance", 30.0, (1.0, 1024.0), "eyes within this many cells of the origin"),
            setting::size("w", 33.0, (1.0, 4096.0), "the output's width"),
            setting::size("h", 31.0, (1.0, 4096.0), "the output's height"),
        ],
        functions: vec![FnDecl {
            reads: vec![Read::State],
            writes: vec![Write::State, Out::view.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("view", Domain::Once)
        }],
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { seed: k.get("seed") as u32, distance: k.get("distance") as f32, size: [k.get("w") as u32, k.get("h") as u32], run: 0 })),
        )
    }
}
