//! A generator of world states for the checks of components: what a source might say of its world.
//! The first frame states nothing; each later one names `count` random boxes of 1 to 12 cells a side
//! within 16 cells of the origin, three in four of them given, the others not to be had now or
//! ever, each since some value before the state's own. `seed` chooses them.
use crate::edges::the_world::world_state::{self, Entry, Mark, State};
use crate::random::{self, hash, unit};
use crate::setting;
use crate::nodes::state_source::Out;
use mr_core::{Component, Domain, DynNode, FnDecl, Io, Knobs, OutputRole, Read, Write};

struct Node {
    seed: u32,
    count: u32,
    frame: u32,
}

impl Node {
    /// The state of the frame, none in the first.
    fn state(&self) -> world_state::Value {
        if self.frame == 0 {
            return world_state::Value::default();
        }
        let s = random::of_frame(self.seed, self.frame);
        let entry = |k: u32| {
            let r = |i: u32| hash(s ^ (8 * k + i));
            let lo = [0, 1, 2].map(|a| (r(a) % 32) as i32 - 16);
            let hi = [0, 1, 2usize].map(|a| (lo[a] + 1 + (r(3 + a as u32) % 12) as i32).min(16));
            let mark = [Mark::Given, Mark::Given, Mark::Given, Mark::NotNow, Mark::Given, Mark::Given, Mark::Given, Mark::CannotEver][(r(6) % 8) as usize];
            Entry { lo, hi, info: 0, priority: unit(r(7)), mark, as_of: 1 + r(6) / 8 % self.frame }
        };
        State { serial: self.frame, as_of: self.frame - 1, entries: (0..self.count).map(entry).collect(), ..State::default() }.value()
    }
}

impl DynNode for Node {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::state, self.state());
        self.frame += 1;
    }
}

pub type Is<'s> = crate::nodes::state_source::StateSource<'s>;

pub fn component() -> Component {
    Component {
        outputs: vec![world_state::port(Out::state)],
        knobs: vec![setting::seed(1.0, "which boxes"), setting::count("count", 48.0, (0.0, 1024.0), "boxes named in a frame")],
        functions: vec![FnDecl {
            reads: vec![Read::State],
            writes: vec![Write::State, Out::state.write(mr_core::Out::Emit)],
            apis: vec!["scalar"],
            ..FnDecl::new("state", Domain::Once)
        }],
        meta: &[("is", "generator")],
        ..Component::new(
            "What a source might say of its world, random boxes given or not, for the checks of components.",
            mr_core::node_maker(|k: &Knobs| Box::new(Node { seed: k.get("seed") as u32, count: k.get("count") as u32, frame: 0 })),
        )
    }
}
