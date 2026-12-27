//! What a storage holds asked for in pieces ([`InPieces`]), the two sides alone, each value between
//! them on its way as long as a test says: by hand, and with changes drawn at random overtaking the
//! pieces and what is asked.
use std::collections::BTreeMap;

use crate::edges::the_world::{
    geometry,
    in_pieces::InPieces,
    strategy::{EVERYWHERE, Strategy},
    world_state::{self, Cuboid, Entry, Hints, Mark, State},
};
use crate::edges::voxel_volume::{VoxelVolume, kept::{self, Asked, Changes}};
use mr_core::Knobs;

type Cells = BTreeMap<[i32; 3], u16>;

const LO: i32 = i32::MIN;
const HI: i32 = i32::MAX;

/// What the strategy says it wants, told `told`, the boxes `matter` named to it, if any are.
fn says(by: &mut InPieces, told: &State, matter: Option<&State>, piece: i32) -> State {
    let knobs = Knobs { values: vec![("piece", piece.into())], ..Knobs::default() };
    let entries = by.wants(&State::default(), told, &[matter], &knobs);
    State { hints: by.hints(Hints::default()), entries, ..State::default() }
}

fn marked(state: &State, mark: Mark) -> Vec<Cuboid> {
    state.entries.iter().filter(|e| e.mark == mark).map(|e| (e.lo, e.hi)).collect()
}

/// Cells in three cubes of 4: about the origin, one below it along x, one far off along z. The
/// first asked for is where the first cell there can be lies; then always up to where the next
/// cells are, what was passed over with them; then all that is left; then nothing but the changes.
#[test]
fn it_asks_up_to_where_the_next_cells_lie() {
    let mut by = InPieces::default();
    let given = |of: &State, next: Option<Cuboid>| {
        let entry = |(lo, hi), mark| Entry { lo, hi, info: 0, priority: 0.0, mark, as_of: 1 };
        let given = marked(of, Mark::Wanted).into_iter().map(|b| entry(b, Mark::Given));
        State { entries: given.chain(next.map(|b| entry(b, Mark::Held))).collect(), ..State::default() }
    };
    let mut said = says(&mut by, &State::default(), None, 4);
    let corner = ([LO; 3], [LO + 4; 3]);
    assert_eq!((said.hints.unit, marked(&said, Mark::Wanted), marked(&said, Mark::Held)), (4, vec![corner], vec![]));
    let mut then = |next, wanted: Vec<Cuboid>, held: Vec<Cuboid>| {
        said = says(&mut by, &given(&said, next), None, 4);
        assert_eq!((marked(&said, Mark::Wanted), marked(&said, Mark::Held)), (wanted, held), "up to {next:?}");
        // Told nothing new, it wants the same.
        assert_eq!(says(&mut by, &State::default(), None, 4), said);
    };
    then(
        Some(([-4, 0, 0], [0, 4, 4])),
        vec![
            ([LO + 4, LO, LO], [HI, LO + 4, LO + 4]),
            ([LO, LO + 4, LO], [HI, HI, LO + 4]),
            ([LO, LO, LO + 4], [HI, HI, 0]),
            ([LO, LO, 0], [HI, 0, 4]),
            ([LO, 0, 0], [0, 4, 4]),
        ],
        vec![corner],
    );
    then(Some(([0; 3], [4; 3])), vec![([0; 3], [4; 3])], vec![([LO; 3], [HI, HI, 0]), ([LO, LO, 0], [HI, 0, 4]), ([LO, 0, 0], [0, 4, 4])]);
    then(
        Some(([0, 0, 400], [4, 4, 404])),
        vec![([4, 0, 0], [HI, 4, 4]), ([LO, 4, 0], [HI, HI, 4]), ([LO, LO, 4], [HI, HI, 400]), ([LO, LO, 400], [HI, 0, 404]), ([LO, 0, 400], [4, 4, 404])],
        vec![([LO; 3], [HI, HI, 0]), ([LO, LO, 0], [HI, 0, 4]), ([LO, 0, 0], [4, 4, 4])],
    );
    then(
        None,
        vec![([4, 0, 400], [HI, 4, 404]), ([LO, 4, 400], [HI, HI, 404]), ([LO, LO, 404], [HI; 3])],
        vec![([LO; 3], [HI, HI, 400]), ([LO, LO, 400], [HI, 0, 404]), ([LO, 0, 400], [4, 4, 404])],
    );
    then(None, vec![], vec![EVERYWHERE]);
}

/// Of boxes that matter the first is gone through first, nothing about it asked for or named; one
/// gone through is held, one that matters no more is held as far as it was given, once what is on its
/// way is, and one mattering again is gone through again, what is held of it not given twice.
#[test]
fn the_boxes_that_matter_are_gone_through_one_by_one() {
    let mut by = InPieces::default();
    // Of 3 cells along x from -1 to 2, so cut at 0; and one far from it, mattering less.
    let (row, far): (Cuboid, Cuboid) = (([-1, 0, 0], [2, 1, 4]), ([0, 0, 398], [1, 1, 402]));
    let matter = |boxes: &[Cuboid]| {
        let entry = |(k, &(lo, hi)): (usize, &Cuboid)| Entry { lo, hi, info: 0, priority: k as f32, mark: Mark::Seen, as_of: 0 };
        State { entries: boxes.iter().enumerate().map(entry).collect(), ..State::default() }
    };
    let told = |given: &[Cuboid], next: Option<Cuboid>| {
        let entry = |&(lo, hi): &Cuboid, mark| Entry { lo, hi, info: 0, priority: 0.0, mark, as_of: 1 };
        State { entries: given.iter().map(|b| entry(b, Mark::Given)).chain(next.iter().map(|b| entry(b, Mark::Held))).collect(), ..State::default() }
    };
    let of = |s: &State| (marked(s, Mark::Wanted), marked(s, Mark::Held));
    let (left, right) = (([-1, 0, 0], [0, 1, 4]), ([0, 0, 0], [2, 1, 4]));
    let first = says(&mut by, &State::default(), Some(&matter(&[far, row])), 4);
    assert_eq!(of(&first), (vec![left], vec![]));
    let about = marked(&first, Mark::LetGo);
    for (cell, named) in [([-2, 0, 0], true), ([2, 0, 0], true), ([0, 1, 0], true), ([0, 0, 398], true), ([1, 0, 3], false), ([-1, 0, 0], false)] {
        let holds = |b: &&Cuboid| (0..3).all(|a| (b.0[a]..b.1[a]).contains(&cell[a]));
        assert_eq!(about.iter().filter(holds).count(), usize::from(named), "{cell:?}");
    }
    // Before the left is given only the far one matters: it is waited for.
    assert_eq!(of(&says(&mut by, &State::default(), Some(&matter(&[far])), 4)), (vec![left], vec![]));
    let gone = says(&mut by, &told(&[left], Some(([0; 3], [4; 3]))), Some(&matter(&[far])), 4);
    assert_eq!(of(&gone), (vec![([0, 0, 398], [1, 1, 400])], vec![left]));
    // It is given, with nothing left of the cubes; then the row, again, to its end.
    let far_left = ([0, 0, 398], [1, 1, 400]);
    let rest = says(&mut by, &told(&[far_left], None), Some(&matter(&[far, row])), 4);
    assert_eq!(of(&rest), (vec![([0, 0, 400], [1, 1, 402])], vec![far_left, left]));
    let again = says(&mut by, &told(&[([0, 0, 400], [1, 1, 402])], None), Some(&matter(&[far, row])), 4);
    assert_eq!(of(&again), (vec![left], vec![left, far]));
    let end = says(&mut by, &told(&[left], None), Some(&matter(&[far, row])), 4);
    assert_eq!(of(&end), (vec![right], vec![left, left, far]));
    let done = says(&mut by, &told(&[right], None), Some(&matter(&[far, row])), 4);
    assert_eq!(of(&done), (vec![], vec![far, row]));
}

/// A storage's side alone: its cells, answering by the rule every storage does.
#[derive(Default)]
struct Holds(Cells);

impl VoxelVolume for Holds {
    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        let of = |a: usize| self.0.keys().map(move |c| c[a]);
        ([0, 1, 2].map(|a| of(a).min().unwrap_or(0)), [0, 1, 2].map(|a| of(a).max().map_or(0, |v| v + 1)))
    }
    fn material(&self, cell: [i32; 3]) -> u16 {
        self.0.get(&cell).copied().unwrap_or(0)
    }
    fn empty(&self, lo: [i32; 3], hi: [i32; 3]) -> bool {
        !self.0.keys().any(|c| (0..3).all(|a| (lo[a]..hi[a]).contains(&c[a])))
    }
}

/// A batch of changes: no cell twice.
fn drawn(seed: &mut u64, held: &Cells, reach: i32) -> Cells {
    let mut below = |n: u32| mr_seeded::below(seed, n) as i32;
    let mut changes = Cells::new();
    for _ in 0..below(6) {
        // Half of them to cells held, so that many are cleared.
        let one = match below(2) {
            0 if !held.is_empty() => *held.keys().nth(below(held.len() as u32) as usize).expect("one of them"),
            _ => [0; 3].map(|_| below(2 * reach as u32) - reach),
        };
        changes.insert(one, below(4) as u16);
    }
    changes
}

/// With cells set, changed and cleared in every run, in pieces given, on their way and to come,
/// what is asked and what is given each on its way for any number of runs, several values taken as
/// one: at every value taken what the reader holds is what the storage held then, in all it says it
/// holds; no value has a cell twice; and once all is held and nothing changes, the two are the same.
#[test]
fn no_change_overtaking_a_piece_is_lost() {
    for round in 0..300u64 {
        let mut seed = 7 + round;
        let (piece, reach) = ([1, 3, 4, 8][round as usize % 4], [6, 20][round as usize % 2]);
        let (mut by, mut storage, mut reader) = (InPieces::default(), Holds::default(), Cells::new());
        for _ in 0..30 {
            let more = drawn(&mut seed, &storage.0, reach);
            storage.0.extend(more.into_iter().filter(|c| c.1 != 0));
        }
        let mut asked = says(&mut by, &State::default(), None, piece);
        let (mut standing, mut on_its_way) = (world_state::Value::default(), vec![]);
        let mut runs = 0;
        loop {
            runs += 1;
            assert!(runs < 5_000, "round {round}: it comes to no end");
            let changes = if runs < 60 { drawn(&mut seed, &storage.0, reach) } else { Cells::new() };
            for (&cell, &material) in &changes {
                if material == 0 { storage.0.remove(&cell) } else { storage.0.insert(cell, material) };
            }
            if mr_seeded::below(&mut seed, 3) == 0 {
                standing = asked.value();
            }
            let wants = <geometry::Value as Changes>::asked(Some(&standing));
            let given = wants.given(|b| kept::held(&storage, b), changes.iter().map(|(&c, &m)| (c, m)));
            let cells: Cells = given.iter().copied().collect();
            assert_eq!(cells.len(), given.len(), "round {round}, run {runs}: a cell twice");
            on_its_way.push((cells, world_state::answered(Some(&standing), kept::next(&storage, &wants)), storage.0.clone()));
            if mr_seeded::below(&mut seed, 3) != 0 {
                continue;
            }
            let (_, told, then) = on_its_way.last().cloned().expect("one just given");
            for (cell, material) in on_its_way.drain(..).flat_map(|v| v.0) {
                if material == 0 { reader.remove(&cell) } else { reader.insert(cell, material) };
            }
            asked = says(&mut by, &told.state().expect("a state"), None, piece);
            let held = marked(&asked, Mark::Held);
            assert!(held.len() <= 3, "round {round}, run {runs}: {held:?}");
            let within = |all: &Cells| -> Cells {
                let is_held = |c: &[i32; 3]| held.iter().any(|b| (0..3).all(|a| (b.0[a]..b.1[a]).contains(&c[a])));
                all.iter().filter(|c| is_held(c.0)).map(|(c, m)| (*c, *m)).collect()
            };
            assert_eq!(within(&reader), within(&then), "round {round}, run {runs}");
            if runs > 60 && held == [EVERYWHERE] {
                assert_eq!(reader, storage.0, "round {round}");
                break;
            }
        }
    }
}

/// However far apart its cells lie, and where there is none, what a storage holds is given in as many
/// answers as pieces have a cell, and two more: the first, of no cell, and what is left at the end.
#[test]
fn empty_space_costs_no_run() {
    for cells in [vec![], vec![[0; 3]], vec![[-1_000_000, 3, 9], [2, 900_000, 9], [2, 900_001, 9], [500_000, -7, 1 << 29]]] {
        let storage = Holds(cells.iter().map(|&c| (c, 1)).collect());
        let (mut by, mut told, mut answers) = (InPieces::default(), State::default(), 0);
        let mut reader = vec![];
        loop {
            let asked = says(&mut by, &told, None, 16).value();
            let wants = <geometry::Value as Changes>::asked(Some(&asked));
            if wants.wanted.is_empty() {
                break;
            }
            reader.extend(wants.given(|b| kept::listed(&storage, b, storage.0.len(), storage.0.iter().map(|(c, m)| (*c, *m))), std::iter::empty()));
            told = world_state::answered(Some(&asked), kept::next(&storage, &wants)).state().expect("a state");
            answers += 1;
        }
        let pieces: std::collections::BTreeSet<_> = cells.iter().map(|&c| Asked { side: 16, ..Asked::default() }.cube(c)).collect();
        assert_eq!((reader.len(), answers), (cells.len(), pieces.len() + 2), "{cells:?}");
    }
}
