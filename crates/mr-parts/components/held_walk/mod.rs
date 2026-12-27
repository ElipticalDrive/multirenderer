//! Goes over what a storage holds, a box a run: the boxes asked for (`asked`; unbound,
//! everything), those of the highest priority first, each cut along aligned cubes of `piece` cells a
//! side. A cube of no cell is passed over, so cells lying far apart cost no run between them.
//!
//! It holds the place, and the storage nothing of it. What it asks for comes in a later run, told
//! by the number of the asking the storage says it answers; the next box is asked for then. It takes
//! in the same changes as the storage: of those, each to a cell of a piece already given is given
//! again, cleared cells too; one to a cell of the piece on its way is given with that, over what the
//! storage gave of it; one elsewhere is in a piece to come. So whichever of the two takes a change
//! first, what is given comes to be what the storage holds. It keeps a bit a cell of the cubes
//! holding one, and lets go of a cube whose last cell leaves: one coming there later is a piece
//! again.
mod known;

use std::collections::{BTreeMap, BTreeSet, btree_map::Entry as Place};
use std::sync::Arc;

use crate::edges::the_world::{
    self,
    geometry::{self, Change},
    world_state::{self, Cuboid, Entry, Hints, Mark, State},
};
use crate::edges::voxel_volume::kept::held_port;
use crate::nodes::held_pieces::{In, Out};
use mr_core::{
    Role,
    Access, Component, Domain, DynNode, FnDecl, InputRole, Io, KnobDecl, OutputRole, Port, Read,
    Spacing, Write,
};

/// The knob `piece`'s default: the largest power of two at which every storage, wherever its state
/// is, gave a piece full of cells within a frame of a 60th of a second; at twice it the slowest took
/// two.
const PIECE: f64 = 16.0;
/// The largest side a piece has: the bits kept of a cube grow with it cubed.
const MOST: i32 = 256;

/// An aligned cube by its place in cubes, z first: the order they are given in.
type Cube = [i32; 3];

/// Which cells of a cube are set, a bit each, and how many.
struct Set {
    cells: Vec<u64>,
    count: u32,
}

impl Set {
    fn new(side: i32) -> Set {
        Set { cells: vec![0; (side as usize).pow(3).div_ceil(64)], count: 0 }
    }

    /// The cell of place `at` set, or not.
    fn put(&mut self, at: usize, set: bool) {
        let (word, bit) = (&mut self.cells[at / 64], 1 << (at % 64));
        if (*word & bit != 0) != set {
            *word ^= bit;
            if set { self.count += 1 } else { self.count -= 1 }
        }
    }
}

/// A box asked for, and how far it is given.
struct Asked {
    of: Entry,
    /// The cubes meeting it whose cells are yet to be given, and those given.
    rest: BTreeSet<Cube>,
    given: BTreeSet<Cube>,
}

struct Node {
    /// The side of a piece.
    side: i32,
    /// Its runs, and the values of the edge it took in that changed something.
    runs: u32,
    values: u32,
    /// The cubes holding a cell.
    set: BTreeMap<Cube, Set>,
    /// The boxes asked for, those to be given first before the others.
    boxes: Vec<Asked>,
    /// The piece asked for and not come yet: its cube, and the number it is asked under.
    now: Option<(Cube, Entry, u32)>,
    /// The changes taken in to cells given or on their way, not given again yet.
    came: Vec<Change>,
    /// The changes given again in this run.
    again: Vec<Change>,
}

/// What is asked for where nothing says it: everything.
fn everything() -> Entry {
    let (lo, hi) = world_state::asked(None).expect("everything");
    Entry { lo, hi, info: 0, priority: 0.0, mark: Mark::Wanted, as_of: 0 }
}

/// The part of the box of `of` within `cube`, of `side` cells a side, if they meet.
fn within(of: &Entry, cube: Cube, side: i32) -> Option<Cuboid> {
    let [z, y, x] = cube.map(|c| i64::from(c) * i64::from(side));
    let at = [x, y, z];
    let lo = [0, 1, 2].map(|a| at[a].max(of.lo[a].into()) as i32);
    let hi = [0, 1, 2].map(|a| (at[a] + i64::from(side)).min(of.hi[a].into()) as i32);
    (0..3).all(|a| lo[a] < hi[a]).then_some((lo, hi))
}

impl Asked {
    /// Nothing of it given yet, `set` the cubes holding what there is to give.
    fn new(of: Entry, set: &BTreeMap<Cube, Set>, side: i32) -> Asked {
        Asked { rest: set.keys().copied().filter(|&c| within(&of, c, side).is_some()).collect(), of, given: BTreeSet::new() }
    }

    fn holds(&self, cell: [i32; 3]) -> bool {
        (0..3).all(|a| (self.of.lo[a]..self.of.hi[a]).contains(&cell[a]))
    }
}

impl Node {
    /// The cube holding `cell`, and the cell's place in it.
    fn cube(&self, [x, y, z]: [i32; 3]) -> (Cube, usize) {
        let at = [z, y, x].map(|v| v.rem_euclid(self.side) as usize);
        let side = self.side as usize;
        ([z, y, x].map(|v| v.div_euclid(self.side)), (at[0] * side + at[1]) * side + at[2])
    }

    /// Takes in this run's changes.
    fn take(&mut self, changes: &[Change]) {
        self.values = self.values.wrapping_add(u32::from(!changes.is_empty()));
        for &c in changes {
            let (cube, at) = self.cube(c.cell);
            if self.boxes.iter().any(|b| b.given.contains(&cube) && b.holds(c.cell)) {
                self.came.push(c);
            }
            match (self.set.entry(cube), c.material) {
                (Place::Vacant(_), 0) => {}
                (Place::Vacant(new), _) => {
                    new.insert(Set::new(self.side)).put(at, true);
                    for b in self.boxes.iter_mut().filter(|b| within(&b.of, cube, self.side).is_some()) {
                        b.rest.insert(cube);
                    }
                }
                (Place::Occupied(mut set), material) => {
                    set.get_mut().put(at, material != 0);
                    if set.get().count == 0 {
                        set.remove();
                        for b in &mut self.boxes {
                            b.rest.remove(&cube);
                            b.given.remove(&cube);
                        }
                    }
                }
            }
        }
    }

    /// Takes in what is asked for and, where the piece asked for came (`state`: which asking the
    /// storage answered last), goes on to the next, in a run bringing no change too.
    fn next(&mut self, state: &world_state::Value, asked: Option<&world_state::Value>) {
        self.runs = self.runs.wrapping_add(1);
        self.now = self.now.filter(|now| state.state().is_none_or(|s| s.serial != now.2));
        // What changed of the piece on its way is given over it, not before it.
        let on_its_way = self.now.map(|now| now.0);
        let came = std::mem::take(&mut self.came);
        (self.came, self.again) = came.into_iter().partition(|c| Some(self.cube(c.cell).0) == on_its_way);
        match asked {
            None if self.boxes.is_empty() => self.ask(vec![everything()]),
            None => {}
            // One stating nothing leaves what was asked before.
            Some(asked) => {
                if let Some(state) = asked.state() {
                    self.ask(state.entries.into_iter().filter(|e| e.mark == Mark::Wanted).collect());
                }
            }
        }
        if self.now.is_none() {
            self.now = self.boxes.iter_mut().find_map(|b| {
                let cube = b.rest.pop_first()?;
                b.given.insert(cube);
                let (lo, hi) = within(&b.of, cube, self.side).expect("kept where they meet");
                Some((cube, Entry { lo, hi, ..b.of }, self.runs))
            });
        }
    }

    /// The boxes `wanted` are those asked for from now on, each once; one asked for before keeps
    /// its place, and one no more asked for loses it.
    fn ask(&mut self, mut wanted: Vec<Entry>) {
        wanted.sort_by(|a, b| b.priority.total_cmp(&a.priority));
        let mut before = std::mem::take(&mut self.boxes);
        for of in wanted {
            let same = |b: &Asked| (b.of.lo, b.of.hi) == (of.lo, of.hi);
            if self.boxes.iter().any(same) {
                continue;
            }
            let asked = match before.iter().position(same) {
                Some(k) => Asked { of, ..before.swap_remove(k) },
                None => Asked::new(of, &self.set, self.side),
            };
            self.boxes.push(asked);
        }
    }

    /// What it asks the storage for in this run.
    fn asks(&self) -> world_state::Value {
        let serial = self.now.map_or(self.runs, |now| now.2);
        State { serial, as_of: self.values, hints: Hints::default(), entries: self.now.into_iter().map(|now| now.1).collect() }.value()
    }

    /// The cells `held` the storage gave, and the changes to those given: a cell of both as the
    /// newest of those left it (a cell twice in a frame's changes is no set).
    fn piece(&self, held: &geometry::Value) -> geometry::Value {
        if self.again.is_empty() {
            return held.clone();
        }
        let again: BTreeMap<[i32; 3], Change> = self.again.iter().map(|c| (c.cell, *c)).collect();
        let held = held.iter().filter(|c| !again.contains_key(&c.cell));
        Arc::new(held.chain(again.values()).copied().collect())
    }

    /// What is given so far, all as of the value of the edge taken in last: of a box all of which
    /// is, the box; of another, those of its pieces that hold a cell yet.
    fn given(&self) -> world_state::Value {
        let as_of = self.values;
        let on_its_way = self.now.map(|now| now.0);
        let entries = self.boxes.iter().flat_map(|b| {
            let given = move |(lo, hi)| Entry { lo, hi, mark: Mark::Given, as_of, ..b.of };
            let all = b.rest.is_empty() && !on_its_way.is_some_and(|c| b.given.contains(&c));
            let whole = all.then(|| given((b.of.lo, b.of.hi)));
            let pieces = b.given.iter().filter(move |&&c| !all && Some(c) != on_its_way);
            whole.into_iter().chain(pieces.filter_map(move |&c| within(&b.of, c, self.side)).map(given))
        });
        State { serial: self.runs, as_of, hints: Hints::default(), entries: entries.collect() }.value()
    }
}

impl DynNode for Node {
    fn call(&mut self, f: usize, io: &mut Io) {
        match f {
            0 => self.take(io.read::<geometry::Value>(In::changes)),
            1 => {
                self.next(io.read(In::state), io.read_if(In::asked));
                io.write(Out::asks, self.asks());
            }
            2 => io.write(Out::piece, self.piece(io.read(In::held))),
            _ => io.write(Out::given, self.given()),
        }
    }
}

pub type Is<'s> = crate::nodes::held_pieces::HeldPieces<'s>;

pub fn component() -> Component {
    let reads = |role: In| role.read(Access::AtAny);
    let gives = |role: Out| role.write(mr_core::Out::Emit);
    let of_state = |name, inputs: &[In], to| FnDecl { reads: inputs.iter().map(|&i| reads(i)).chain([Read::State]).collect(), writes: vec![gives(to)], apis: vec!["scalar"], ..FnDecl::new(name, Domain::Once) };
    let changes = the_world::port(In::changes).reads("geometry").passive();
    Component {
        outputs: vec![world_state::port(Out::asks), Port { name: Out::piece.name(), ..held_port(&changes) }, world_state::port(Out::given)],
        inputs: vec![
            changes.clone(),
            the_world::port(In::held).reads("geometry").passive(),
            world_state::port(In::state),
            world_state::port(In::asked).optional(),
        ],
        knobs: vec![KnobDecl {
            name: "piece",
            default: Some(PIECE),
            doc: "the most cells a side of a piece: a run gives one, and a larger one holds the storage longer",
            range: Some((1.0, MOST as f64)),
            step: 1.0,
            spacing: Spacing::Logarithmic,
            ..KnobDecl::NONE
        }],
        functions: vec![
            // Apart from `ask`, which reads what each run of it moves and so runs in every one: a
            // function reading changes need not run where none come.
            FnDecl { reads: vec![reads(In::changes), Read::State], writes: vec![Write::State], apis: vec!["scalar"], ..FnDecl::new("take", Domain::Once) },
            FnDecl { reads: vec![reads(In::state), reads(In::asked), Read::State], writes: vec![Write::State, gives(Out::asks)], apis: vec!["scalar"], ..FnDecl::new("ask", Domain::Once) },
            of_state("piece", &[In::held], Out::piece),
            of_state("given", &[], Out::given),
        ],
        meta: &[("is", "reference")],
        known: mr_core::known_maker(known::answers),
        ..Component::new(
            "What a storage holds, a box a run, and every change since to what was given.",
            mr_core::node_maker(|k| {
                let side = (k.get("piece") as i32).clamp(1, MOST);
                Box::new(Node { side, runs: 0, values: 0, set: BTreeMap::new(), boxes: vec![], now: None, came: vec![], again: vec![] })
            }),
        )
    }
}
