//! A generator of material colours for the checks of nodes: each run a list of `count`
//! random colours, each node from 0 to 1 drawn as [`crate::random`] says (every bit
//! random; now and then exactly 0 or 1). `seed` chooses them; each run's list is new.
use std::sync::Arc;

use crate::edges::the_world::materials::{self, Material};
use crate::random::{self, hash, number};
use crate::setting;
use crate::nodes::materials_source::Out;
use mr_core::{Node, Knobs};

struct NodeInstance {
    seed: u32,
    count: u32,
    run: u32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// Colours drawn anew each run.
    #[function(gives = Out::materials)]
    fn materials(&mut self) -> materials::Value {
        let s = random::of_run(self.seed, self.run);
        let r = |i: u32| number(hash(s ^ i), 0.0, 1.0, &[0.0, 1.0]);
        let list = (0..self.count).map(|k| Material { colour: [0, 1, 2].map(|c| r(3 * k + c)) }).collect();
        self.run += 1;
        Arc::new(list)
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        outputs: vec![crate::edges::the_world::port(Out::materials).gives("materials.colours")],
        knobs: vec![setting::seed(1.0, "which colours"), setting::count("count", 8.0, (0.0, 1024.0), "materials coloured")],
        ..Node::new(
            mr_core::instance_maker(|k: &Knobs| Box::new(NodeInstance { seed: k.get("seed") as u32, count: k.get("count") as u32, run: 0 })),
        )
    })
}
