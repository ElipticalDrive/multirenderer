//! A generator of lights and sky for the checks of nodes: each run a random sky colour
//! and six random side lights, each number from 0 to 1 drawn as [`crate::random`] says (every
//! bit random; now and then exactly 0 or 1). `seed` chooses them.
use crate::edges::the_world::lighting::sky::Lights;
use crate::random::{self, hash, number};
use crate::setting;
use crate::nodes::lights_source::Out;
use mr_core::Node;

struct NodeInstance {
    seed: u32,
    run: u32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// Lights drawn anew each run.
    #[function(gives = Out::sky)]
    fn lights(&mut self) -> Lights {
        let s = random::of_run(self.seed, self.run);
        let r = |i: u32| number(hash(s ^ i), 0.0, 1.0, &[0.0, 1.0]);
        self.run += 1;
        Lights { sky: [0, 1, 2].map(r), sides: [3, 4, 5, 6, 7, 8].map(r) }
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        outputs: vec![crate::edges::the_world::port(Out::sky).gives("lighting.sky")],
        knobs: vec![setting::seed(1.0, "which lights")],
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { seed: k.get("seed") as u32, run: 0 })),
        )
    })
}
