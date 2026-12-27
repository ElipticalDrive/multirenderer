//! A generator of material colours for the checks of components: each frame a list of `count`
//! random colours, each component from 0 to 1 drawn as [`crate::random`] says (every bit
//! random; now and then exactly 0 or 1). `seed` chooses them; each frame's list is new.
use std::sync::Arc;

use crate::edges::the_world::materials::{self, Material};
use crate::random::{self, hash, number};
use crate::setting;
use crate::nodes::materials_source::Out;
use mr_core::{Component, Domain, DynNode, FnDecl, Io, Knobs, OutputRole, Read, Write};

struct Node {
    seed: u32,
    count: u32,
    frame: u32,
}

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        let s = random::of_frame(self.seed, self.frame);
        let r = |i: u32| number(hash(s ^ i), 0.0, 1.0, &[0.0, 1.0]);
        let list = (0..self.count).map(|k| Material { colour: [0, 1, 2].map(|c| r(3 * k + c)) }).collect();
        self.frame += 1;
        io.write::<materials::Value>(Out::materials, Arc::new(list));
    }
}

pub type Is<'s> = crate::nodes::materials_source::MaterialsSource<'s>;

pub fn component() -> Component {
    Component {
        outputs: vec![crate::edges::the_world::port(Out::materials).gives("materials.colours")],
        knobs: vec![setting::seed(1.0, "which colours"), setting::count("count", 8.0, (0.0, 1024.0), "materials coloured")],
        functions: vec![FnDecl {
            reads: vec![Read::State],
            writes: vec![Write::State, Out::materials.write(mr_core::Out::Emit)],
            apis: vec!["scalar"],
            ..FnDecl::new("materials", Domain::Once)
        }],
        meta: &[("is", "generator")],
        ..Component::new(
            "Random material colours, for the checks of components.",
            mr_core::node_maker(|k: &Knobs| Box::new(Node { seed: k.get("seed") as u32, count: k.get("count") as u32, frame: 0 })),
        )
    }
}
