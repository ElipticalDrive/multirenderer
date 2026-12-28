//! A generator of world states for the checks of nodes: what a source might say of its world.
//! The first run states nothing; each later one names `count` random boxes of 1 to 12 cells a side
//! within 16 cells of the origin, three in four of them given, the others not to be had now or
//! ever, each since some value before the state's own. `seed` chooses them.
use crate::edges::the_world::world_state::{self, Entry, Mark, State};
use crate::random::{self, hash, unit};
use crate::setting;
use crate::nodes::state_source::Out;
use mr_core::{Node, Domain, DynInstance, FnDecl, Io, Knobs, OutputRole, Read, Write};

struct NodeInstance {
    seed: u32,
    count: u32,
    run: u32,
}

impl NodeInstance {
    /// The state of the image, none in the first.
    fn state(&self) -> world_state::Value {
        if self.run == 0 {
            return world_state::Value::default();
        }
        let s = random::of_run(self.seed, self.run);
        let entry = |k: u32| {
            let r = |i: u32| hash(s ^ (8 * k + i));
            let lo = [0, 1, 2].map(|a| (r(a) % 32) as i32 - 16);
            let hi = [0, 1, 2usize].map(|a| (lo[a] + 1 + (r(3 + a as u32) % 12) as i32).min(16));
            let mark = [Mark::Given, Mark::Given, Mark::Given, Mark::NotNow, Mark::Given, Mark::Given, Mark::Given, Mark::CannotEver][(r(6) % 8) as usize];
            Entry { lo, hi, info: 0, priority: unit(r(7)), mark, as_of: 1 + r(6) / 8 % self.run }
        };
        State { serial: self.run, as_of: self.run - 1, entries: (0..self.count).map(entry).collect(), ..State::default() }.value()
    }
}

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::state, self.state());
        self.run += 1;
    }
}

pub fn node() -> Node {
    Node {
        outputs: vec![world_state::port(Out::state)],
        knobs: vec![setting::seed(1.0, "which boxes"), setting::count("count", 48.0, (0.0, 1024.0), "boxes named in a run")],
        functions: vec![FnDecl {
            reads: vec![Read::State],
            writes: vec![Write::State, Out::state.write(mr_core::Out::Emit)],
            apis: vec!["scalar"],
            ..FnDecl::new("state", Domain::Once)
        }],
        ..Node::new(
            mr_core::instance_maker(|k: &Knobs| Box::new(NodeInstance { seed: k.get("seed") as u32, count: k.get("count") as u32, run: 0 })),
        )
    }
}
