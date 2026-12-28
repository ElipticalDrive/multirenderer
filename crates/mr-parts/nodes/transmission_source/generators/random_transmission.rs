//! A generator of the share of light materials let through, for the checks of nodes: each
//! run a list of `count` random numbers from 0 to 1 drawn as [`crate::random`] says (every bit
//! random; now and then exactly 0 or 1). `seed` chooses them; each run's list is new.
use std::sync::Arc;

use crate::edges::the_world::materials::transmission::{self, Transmission};
use crate::random::{self, hash, number};
use crate::setting;
use crate::nodes::transmission_source::Out;
use mr_core::{Node, Knobs};

struct NodeInstance {
    seed: u32,
    count: u32,
    run: u32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// Numbers drawn anew each run.
    #[function(gives = Out::transmission)]
    fn transmission(&mut self) -> transmission::Value {
        let s = random::of_run(self.seed, self.run);
        let list = (0..self.count).map(|k| Transmission { share: number(hash(s ^ k), 0.0, 1.0, &[0.0, 1.0]) }).collect();
        self.run += 1;
        Arc::new(list)
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        outputs: vec![crate::edges::the_world::port(Out::transmission).gives("materials.transmission")],
        knobs: vec![setting::seed(1.0, "which numbers"), setting::count("count", 8.0, (0.0, 1024.0), "materials given one")],
        ..Node::new(
            mr_core::instance_maker(|k: &Knobs| Box::new(NodeInstance { seed: k.get("seed") as u32, count: k.get("count") as u32, run: 0 })),
        )
    })
}
