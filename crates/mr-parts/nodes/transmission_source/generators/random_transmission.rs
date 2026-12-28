//! A generator of the share of light materials let through, for the checks of nodes: each
//! run a list of `count` random numbers from 0 to 1 drawn as [`crate::random`] says (every bit
//! random; now and then exactly 0 or 1). `seed` chooses them; each run's list is new.
use std::sync::Arc;

use crate::edges::the_world::materials::transmission::{self, Transmission};
use crate::random::{self, hash, number};
use crate::setting;
use crate::nodes::transmission_source::Out;
use mr_core::{Node, Domain, DynInstance, FnDecl, Io, Knobs, OutputRole, Read, Write};

struct NodeInstance {
    seed: u32,
    count: u32,
    run: u32,
}

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let s = random::of_run(self.seed, self.run);
        let list = (0..self.count).map(|k| Transmission { share: number(hash(s ^ k), 0.0, 1.0, &[0.0, 1.0]) }).collect();
        self.run += 1;
        io.write::<transmission::Value>(Out::transmission, Arc::new(list));
    }
}

pub fn node() -> Node {
    Node {
        outputs: vec![crate::edges::the_world::port(Out::transmission).gives("materials.transmission")],
        knobs: vec![setting::seed(1.0, "which numbers"), setting::count("count", 8.0, (0.0, 1024.0), "materials given one")],
        functions: vec![FnDecl {
            reads: vec![Read::State],
            writes: vec![Write::State, Out::transmission.write(mr_core::Out::Emit)],
            apis: vec!["scalar"],
            ..FnDecl::new("transmission", Domain::Once)
        }],
        ..Node::new(
            mr_core::instance_maker(|k: &Knobs| Box::new(NodeInstance { seed: k.get("seed") as u32, count: k.get("count") as u32, run: 0 })),
        )
    }
}
