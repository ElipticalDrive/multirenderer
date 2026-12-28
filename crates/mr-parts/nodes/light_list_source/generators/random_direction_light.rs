//! A generator of lights for the checks of nodes: each run one direction light of
//! angular size 0, toward a random direction in the
//! upper half of space (+y up: y from 1/16 to 1, x and z from -1 to 1, the vector then scaled to
//! length 1) and a random strength per number of a colour from 0 to 1, each number drawn as
//! [`crate::random`] says (now and then exactly 0 or 1 for the strength). `seed` chooses them.
use std::sync::Arc;

use crate::edges::the_world::lighting::lights::{self, Light};
use crate::random::{self, hash, number};
use crate::setting;
use crate::nodes::light_list_source::Out;
use mr_core::Node;

struct NodeInstance {
    seed: u32,
    run: u32,
}

#[mr_macros::functions]
impl NodeInstance {
    /// One light, another each run.
    #[function(gives = Out::lights)]
    fn lights(&mut self) -> lights::Value {
        let s = random::of_run(self.seed, self.run);
        let r = |i: u32, lo: f32, specials: &[f32]| number(hash(s ^ i), lo, 1.0, specials);
        self.run += 1;
        let d = [r(0, -1.0, &[]), r(1, 1.0 / 16.0, &[]), r(2, -1.0, &[])];
        let light = Light::direction(lights::unit(d), [3, 4, 5].map(|i| r(i, 0.0, &[0.0, 1.0])), 1.0, 0.0);
        Arc::new(vec![light])
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        outputs: vec![crate::edges::the_world::port(Out::lights).gives("lighting.lights")],
        knobs: vec![setting::seed(1.0, "which light")],
        ..Node::new(
            mr_core::instance_maker(|k| Box::new(NodeInstance { seed: k.get("seed") as u32, run: 0 })),
        )
    })
}
