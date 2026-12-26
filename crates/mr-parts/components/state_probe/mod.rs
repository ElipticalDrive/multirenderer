//! A probe of world states for the checks of components: per pixel a random cell and what the
//! state says of it ([`Sample`]), so two states compare by what they say, however their boxes are
//! cut. Each fifth of the pixels asks twice as far around the origin as the one before, the nearest
//! up to `range` cells: a state may be about the few cells of a small world and about all that
//! is around it. `seed` chooses the cells.
use std::sync::Arc;

use crate::edges::{
    camera_data,
    field::{self, Field},
    the_world::world_state::{self, Sample},
};
use crate::random::hash;
use mr_core::{Access, Component, Domain, DynNode, Extent, FnDecl, Io, KnobDecl, Out, Read, Write};

struct Node {
    seed: u32,
    range: u32,
}

impl Node {
    /// The cell asked at index `i`.
    fn cell(&self, i: u32) -> [i32; 3] {
        let (s, range) = (hash(self.seed), self.range << (i % 5));
        [0, 1, 2].map(|a| (hash(s ^ (3 * i + a)) % (2 * range)) as i32 - range as i32)
    }
}

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        let state = io.input::<world_state::Value>(0).state();
        let width = io.extent[0];
        let cells: Vec<_> = io.places().map(|px| self.cell(px[1] * width + px[0])).collect();
        io.put::<field::Value<Sample>>(0, Arc::new(Field { values: Sample::of(state.as_ref(), &cells) }));
    }
}

pub type Is<'s> = crate::nodes::state_samples::StateSamples<'s>;

pub fn component() -> Component {
    let whole = |name, default, range, doc| KnobDecl { name, default: Some(default), doc, range, step: 1.0, ..Default::default() };
    Component {
        inputs: vec![world_state::port("state"), camera_data::port("view")],
        outputs: vec![field::port::<Sample>("samples")],
        knobs: vec![
            whole("seed", 1.0, None, "which cells"),
            whole("range", 12.0, Some((1.0, 65536.0)), "the nearest cells sampled lie within this many of the origin"),
        ],
        functions: vec![FnDecl {
            reads: vec![Read::Input { input: 0, how: Access::AtAny }],
            writes: vec![Write::Output { port: 0, how: Out::One }],
            apis: vec!["scalar"],
            ..FnDecl::new("samples", Domain::Grid(Extent { input: 1, shape: &camera_data::PIXELS }))
        }],
        meta: &[("is", "probe")],
        probes: Some(0),
        ..Component::new(
            "Samples a world state: what it says of random cells near the origin and far from it.",
            mr_core::node_maker(|k| Box::new(Node { seed: k.get("seed") as u32, range: k.get("range") as u32 })),
        )
    }
}
