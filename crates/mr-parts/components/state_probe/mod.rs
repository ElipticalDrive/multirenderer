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
use crate::setting;
use crate::nodes::state_samples::{In, Out};
use mr_core::{Access, Component, Domain, DynNode, FnDecl, InputRole, Io, OutputRole};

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
        let state = io.read::<world_state::Value>(In::state).state();
        let width = io.extent[0];
        let cells: Vec<_> = io.places().map(|px| self.cell(px[1] * width + px[0])).collect();
        io.write::<field::Value<Sample>>(Out::samples, Arc::new(Field { values: Sample::of(state.as_ref(), &cells) }));
    }
}

pub type Is<'s> = crate::nodes::state_samples::StateSamples<'s>;

pub fn component() -> Component {
    Component {
        inputs: vec![world_state::port(In::state), camera_data::port(In::view)],
        outputs: vec![field::port::<Sample>(Out::samples)],
        knobs: vec![
            setting::seed(1.0, "which cells"),
            setting::size("range", 12.0, (1.0, 65536.0), "the nearest cells sampled lie within this many of the origin"),
        ],
        functions: vec![FnDecl {
            reads: vec![In::state.read(Access::AtAny)],
            writes: vec![Out::samples.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("samples", Domain::Grid(In::view.extent(&camera_data::PIXELS)))
        }],
        meta: &[("is", "probe")],
        probes: Some(0),
        ..Component::new(
            "Samples a world state: what it says of random cells near the origin and far from it.",
            mr_core::node_maker(|k| Box::new(Node { seed: k.get("seed") as u32, range: k.get("range") as u32 })),
        )
    }
}
