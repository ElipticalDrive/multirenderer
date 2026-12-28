//! A generator of changes to a world's meshes for the checks of nodes. Its first run: `count` random
//! triangles, their corners within 8 cells of the origin, and a quarter as many copies, each stretched
//! and moved. Each run after: `edits` changes to random pieces of up to twice these numbers, about half
//! of them taking the piece away, each piece at most once. `seed` chooses all of it.
use std::collections::BTreeSet;

use crate::edges::the_world::meshes::{self, COPY, Change, TRIANGLE, instances::Instance, triangles::{self, Coordinates, Cornered, Full, Triangle}};
use crate::nodes::meshes_source::Out;
use crate::random::{self, hash};
use crate::setting;
use mr_core::{Node, Knobs, Members, PartBits, Set};

struct NodeInstance {
    seed: u32,
    count: u32,
    edits: u32,
    /// The parts its triangles hold.
    held: PartBits,
    run: u32,
    /// All it gave, joined.
    given: mr_core::GivenSoFar,
}

impl NodeInstance {
    /// The `i`-th random number of this run.
    fn random(&self, i: u32) -> u32 {
        hash(random::of_run(self.seed, self.run) ^ i)
    }

    /// The piece `number` of `kind`, made of the random numbers from 32 `i` on.
    fn piece(&self, kind: u32, number: u32, i: u32) -> Change {
        let r = |j: u32| self.random(32 * i + j);
        let at = |j: u32| random::uniform(r(j), -8.0, 8.0);
        if kind == COPY {
            let by = Instance { m: std::array::from_fn(|a| std::array::from_fn(|c| if c == 3 { at(a as u32) } else if c == a { at(3 + a as u32) / 4.0 } else { 0.0 })) };
            return Change::Copy(number, Some(by));
        }
        let corners = std::array::from_fn(|c| std::array::from_fn(|a| at(3 * c as u32 + a as u32)));
        let quarter = |j: u32| (r(j) % 13) as f32 / 4.0 - 1.0;
        let coordinates = || Cornered { picture: r(10) % 5, at: std::array::from_fn(|c| [quarter(11 + 2 * c as u32), quarter(12 + 2 * c as u32)]) };
        Change::Triangle(number, Some(Triangle { corners, material: 1 + r(9) as u16 % 7, parts: Full::NONE.with::<Coordinates>(coordinates) }))
    }

    /// The changes of this run.
    fn of_run(&self) -> Vec<Change> {
        let copies = self.count.div_ceil(4);
        if self.run == 0 {
            let all = (0..self.count).map(|k| (TRIANGLE, k)).chain((0..copies).map(|k| (COPY, k)));
            return all.zip(0..).map(|((kind, k), i)| self.piece(kind, k, i)).collect();
        }
        let mut seen = BTreeSet::new();
        let edit = |i: u32| {
            let r = |j: u32| self.random(32 * i + 20 + j);
            let (kind, of) = if r(0).is_multiple_of(4) { (COPY, copies) } else { (TRIANGLE, self.count) };
            let number = r(1) % (2 * of).max(1);
            seen.insert((kind, number)).then(|| match (r(2).is_multiple_of(2), kind) {
                (true, COPY) => Change::Copy(number, None),
                (true, _) => Change::Triangle(number, None),
                _ => self.piece(kind, number, i),
            })
        };
        (0..self.edits).filter_map(edit).collect()
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// The changes of one run after another.
    #[function(gives = Out::changes)]
    fn changes(&mut self, anew: &mr_core::Anew) -> meshes::Value {
        if anew.is() {
            return self.given.all();
        }
        let changes = self.of_run();
        self.run += 1;
        self.given.keep(meshes::Value::of(changes, self.held))
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        outputs: vec![meshes::port(Out::changes).gives(triangles::COORDINATES)],
        knobs: vec![
            setting::seed(1.0, "which sample"),
            setting::count("count", 24.0, (0.0, 1024.0), "triangles of the first run"),
            setting::count("edits", 12.0, (0.0, 1024.0), "changes a run after the first"),
        ],
        ..Node::new(mr_core::instance_maker(|k: &Knobs| {
            let held = triangles::held_out(k, Out::changes);
            let given = mr_core::GivenSoFar::new(meshes::port(Out::changes).holding(held));
            Box::new(NodeInstance { seed: k.get("seed") as u32, count: k.get("count") as u32, edits: k.get("edits") as u32, held, run: 0, given })
        }))
    })
}
