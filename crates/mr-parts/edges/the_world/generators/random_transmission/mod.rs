//! A generator of the share of light materials let through, for the checks of components: each
//! frame a list of `count` random numbers from 0 to 1 drawn as [`crate::random`] says (every bit
//! random; now and then exactly 0 or 1). `seed` chooses them; each frame's list is new.
use std::sync::Arc;

use crate::edges::the_world::materials::transmission::{self, Transmission};
use crate::random::{self, hash, number};
use crate::setting;
use crate::nodes::transmission_source::Out;
use mr_core::{Component, Domain, DynNode, FnDecl, Io, Knobs, OutputRole, Read, Write};

struct Node {
    seed: u32,
    count: u32,
    frame: u32,
}

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        let s = random::of_frame(self.seed, self.frame);
        let list = (0..self.count).map(|k| Transmission { share: number(hash(s ^ k), 0.0, 1.0, &[0.0, 1.0]) }).collect();
        self.frame += 1;
        io.write::<transmission::Value>(Out::transmission, Arc::new(list));
    }
}

pub type Is<'s> = crate::nodes::transmission_source::TransmissionSource<'s>;

pub fn component() -> Component {
    Component {
        outputs: vec![crate::edges::the_world::port(Out::transmission).gives("materials.transmission")],
        knobs: vec![setting::seed(1.0, "which numbers"), setting::count("count", 8.0, (0.0, 1024.0), "materials given one")],
        functions: vec![FnDecl {
            reads: vec![Read::State],
            writes: vec![Write::State, Out::transmission.write(mr_core::Out::Emit)],
            apis: vec!["scalar"],
            ..FnDecl::new("transmission", Domain::Once)
        }],
        meta: &[("is", "generator")],
        ..Component::new(
            "Random shares of light the materials let through, for the checks of components.",
            mr_core::node_maker(|k: &Knobs| Box::new(Node { seed: k.get("seed") as u32, count: k.get("count") as u32, frame: 0 })),
        )
    }
}
