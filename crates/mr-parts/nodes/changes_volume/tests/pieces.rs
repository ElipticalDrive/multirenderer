//! What a storage holds asked for in pieces ([`InPieces`]), the two sides alone, each value between
//! them on its way as long as a test says: by hand, and with changes drawn at random overtaking the
//! pieces and what is asked.
use std::collections::BTreeMap;
use std::sync::Arc;

use mr_parts::boxes::{Asked, Cuboid};
use mr_parts::edges::the_world::{
    volume,
    in_pieces::InPieces,
    strategy::{self, EVERYWHERE, Strategy},
    world_state::{self, Entry, Hints, Mark, State},
};
use mr_parts::edges::voxel_volume::{VoxelVolume, kept::{self, Changes}};
use mr_core::Knobs;

type Cells = BTreeMap<[i32; 3], u16>;

/// The states of several makers as their edge joins them.
fn as_one(states: &[State]) -> world_state::Value {
    let (words, mut one): (Vec<_>, _) = (states.iter().map(State::words).collect(), vec![]);
    let join = world_state::port(mr_core::PortRole::UNNAMED).together.expect("joined where several make it");
    join(&words.iter().map(|w: &Vec<u32>| &w[..]).collect::<Vec<_>>(), &mut one);
    world_state::collect(one)
}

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

/// All that is left asked for at once, of which more came than is given at once: no more is wanted
/// than up to where its first cells are said to lie, once however often that is said, and then on to
/// the next; what is wanted no more is not held.
#[test]
fn it_wants_no_more_than_up_to_what_is_too_much_to_give() {
    let mut by = InPieces::default();
    let entry = |(lo, hi), mark| Entry { lo, hi, info: 0, priority: 0.0, mark, as_of: 1 };
    let told = |given: &[Cuboid], lie: &[Cuboid]| {
        let entries = given.iter().map(|&b| entry(b, Mark::Given)).chain(lie.iter().map(|&b| entry(b, Mark::Held)));
        State { entries: entries.collect(), ..State::default() }
    };
    let corner = ([LO; 3], [LO + 4; 3]);
    says(&mut by, &State::default(), None, 4);
    let rest = [([LO + 4, LO, LO], [HI, LO + 4, LO + 4]), ([LO, LO + 4, LO], [HI, HI, LO + 4]), ([LO, LO, LO + 4], [HI; 3])];
    let all = says(&mut by, &told(&[corner], &[]), None, 4);
    assert_eq!((marked(&all, Mark::Wanted), marked(&all, Mark::MayHold)), (rest.to_vec(), vec![EVERYWHERE]));
    // Of the last of the three it is too much.
    let first = ([4, 0, 0], [8, 4, 4]);
    let up_to = vec![rest[0], rest[1], ([LO, LO, LO + 4], [HI, HI, 0]), ([LO, LO, 0], [HI, 0, 4]), ([LO, 0, 0], [8, 4, 4])];
    for _ in 0..2 {
        let less = says(&mut by, &told(&rest[..2], &[first]), None, 4);
        assert_eq!((marked(&less, Mark::Wanted), marked(&less, Mark::Held)), (up_to.clone(), vec![corner]));
    }
    // More came before it meanwhile.
    let before = ([0, 0, -8], [4, 4, -4]);
    let less = says(&mut by, &told(&[], &[before, first]), None, 4);
    let wanted = marked(&less, Mark::Wanted);
    assert_eq!((wanted.len(), wanted.last()), (5, Some(&([LO, 0, -8], [4, 4, -4]))));
    let on = says(&mut by, &told(&wanted, &[first]), None, 4);
    assert_eq!(marked(&on, Mark::Wanted).last(), up_to.last());
    assert!(!marked(&on, Mark::Held).contains(&EVERYWHERE));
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

/// A storage's side alone: its cells and the box about them, answering by the rule every storage does.
struct Holds(Cells, Cuboid);

impl Holds {
    fn of(cells: Cells) -> Holds {
        let of = |a: usize| cells.keys().map(move |c| c[a]);
        let about = ([0, 1, 2].map(|a| of(a).min().unwrap_or(0)), [0, 1, 2].map(|a| of(a).max().map_or(0, |v| v + 1)));
        Holds(cells, about)
    }
}

impl VoxelVolume for Holds {
    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        self.1
    }
    fn material(&self, cell: [i32; 3]) -> u16 {
        self.0.get(&cell).copied().unwrap_or(0)
    }
    fn empty(&self, lo: [i32; 3], hi: [i32; 3]) -> bool {
        lo[0] >= hi[0] || !self.0.range([lo[0], LO, LO]..[hi[0], LO, LO]).any(|(c, _)| (1..3).all(|a| (lo[a]..hi[a]).contains(&c[a])))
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

/// Who asks for what a storage holds: its strategy, what it says, what it holds, and the run it began
/// in.
struct Asker {
    by: InPieces,
    says: State,
    holds: Cells,
    since: u32,
}

/// With cells set, changed and cleared in every run, in pieces given, on their way and to come, now
/// and then a world of many pieces at once, what is asked and what is given each on its way for any
/// number of runs, several values taken as one: at every value taken what each reader holds is what
/// the storage held then, in all it says it holds; no value has a cell twice; of no box wanted is more
/// given than the cells of one cube, beside the run's changes; and once all is held and nothing
/// changes, the two are the same. So it is too where the reader held the world before it asked in
/// pieces, and where another begins while the first is under way, or done.
#[test]
fn no_change_overtaking_a_piece_is_lost() {
    let mut came = 0;
    for round in 0..300u64 {
        let mut seed = 7 + round;
        let (piece, reach) = ([1, 3, 4, 8][round as usize % 4], [6, 20][round as usize % 2]);
        let (held_before, another) = (round / 8 % 2 == 1, round / 16 % 2 == 1);
        let mut cells = Cells::new();
        for _ in 0..30 {
            let more = drawn(&mut seed, &cells, reach);
            cells.extend(more.into_iter().filter(|c| c.1 != 0));
        }
        let mut storage = Arc::new(Holds::of(cells));
        let asker = |holds: Cells, since: u32| {
            let mut by = InPieces::default();
            Asker { says: says(&mut by, &State::default(), None, piece), by, holds, since }
        };
        let mut askers = vec![asker(if held_before { storage.0.clone() } else { Cells::new() }, 0)];
        // What stands was asked in the run beside it; what is on its way of which that is. A reader
        // holding the world had asked for it whole, as two boxes.
        let halves = [([LO; 3], [0, HI, HI]), ([0, LO, LO], [HI; 3])].map(|b| strategy::wanted(b, 0.0)).to_vec();
        let before = if held_before { State { entries: halves, ..State::default() }.value() } else { world_state::Value::default() };
        let (mut standing, mut asked_in, mut on_its_way) = (before, 0, vec![]);
        let begins = 1 + mr_seeded::below(&mut seed, 90);
        let mut runs = 0;
        loop {
            runs += 1;
            assert!(runs < 20_000, "round {round}: it comes to no end");
            if another && runs == begins {
                askers.push(asker(Cells::new(), runs));
            }
            let mut changes = if runs < 60 { drawn(&mut seed, &storage.0, reach) } else { Cells::new() };
            if runs < 60 && mr_seeded::below(&mut seed, 20) == 0 {
                came += 1;
                changes.extend((0..40).map(|_| ([0; 3].map(|_| mr_seeded::below(&mut seed, 2 * reach as u32) as i32 - reach), 5)));
            }
            if !changes.is_empty() {
                let mut cells = storage.0.clone();
                for (&cell, &material) in &changes {
                    if material == 0 { cells.remove(&cell) } else { cells.insert(cell, material) };
                }
                storage = Arc::new(Holds::of(cells));
            }
            // Once nothing changes no more is on its way than a run takes, or the end takes long.
            let still = runs > 100;
            if still || mr_seeded::below(&mut seed, 3) == 0 {
                let all: Vec<State> = askers.iter().map(|a| a.says.clone()).collect();
                (standing, asked_in) = (as_one(&all), runs);
            }
            let wants = <volume::Value as Changes>::asked(Some(&standing));
            let first = |b, passed: &dyn Fn(Cuboid) -> bool| kept::first(&*storage, b, wants.side(), passed);
            let left = wants.left(first);
            let given = wants.given(&left, |b| kept::held(&*storage, b), changes.iter().map(|(&c, &m)| (c, m)));
            let cells: Cells = given.iter().copied().collect();
            assert_eq!(cells.len(), given.len(), "round {round}, run {runs}: a cell twice");
            let cubes: std::collections::BTreeSet<_> = cells.keys().filter(|c| !changes.contains_key(*c)).map(|&c| wants.cube(c)).collect();
            assert!(wants.unit.is_none() || cubes.len() <= wants.wanted.len(), "round {round}, run {runs}: cells of {} cubes for {} boxes", cubes.len(), wants.wanted.len());
            on_its_way.push((cells, world_state::answered(Some(&standing), &left, wants.next(first)), storage.clone(), asked_in));
            if !still && mr_seeded::below(&mut seed, 3) != 0 {
                continue;
            }
            let values = std::mem::take(&mut on_its_way);
            let (_, told, then, of) = values.last().expect("one just given");
            let told = told.state().expect("a state");
            for a in &mut askers {
                for (&cell, &material) in values.iter().filter(|v| v.3 >= a.since).flat_map(|v| &v.0) {
                    if material == 0 { a.holds.remove(&cell) } else { a.holds.insert(cell, material) };
                }
                // Nothing is told to one that began since.
                if *of < a.since {
                    continue;
                }
                a.says = says(&mut a.by, &told, None, piece);
                let held = marked(&a.says, Mark::Held);
                assert!(held.len() <= 3, "round {round}, run {runs}: {held:?}");
                let within = |all: &Cells| -> Cells {
                    let is_held = |c: &[i32; 3]| held.iter().any(|b| (0..3).all(|a| (b.0[a]..b.1[a]).contains(&c[a])));
                    all.iter().filter(|c| is_held(c.0)).map(|(c, m)| (*c, *m)).collect()
                };
                assert_eq!(within(&a.holds), within(&then.0), "round {round}, run {runs}");
            }
            if runs > 100 && askers.iter().all(|a| marked(&a.says, Mark::Held) == [EVERYWHERE]) {
                askers.iter().for_each(|a| assert_eq!(a.holds, storage.0, "round {round}"));
                break;
            }
        }
    }
    assert!(came > 300, "{came} worlds of many pieces came");
}

/// However far apart its cells lie, and where there is none, what a storage holds is given in as many
/// answers as pieces have a cell, and two more: the first, of no cell, and what is left at the end.
#[test]
fn empty_space_costs_no_run() {
    for cells in [vec![], vec![[0; 3]], vec![[-1_000_000, 3, 9], [2, 900_000, 9], [2, 900_001, 9], [500_000, -7, 1 << 29]]] {
        let storage = Holds::of(cells.iter().map(|&c| (c, 1)).collect());
        let (mut by, mut told, mut answers) = (InPieces::default(), State::default(), 0);
        let mut reader = vec![];
        loop {
            let asked = says(&mut by, &told, None, 16).value();
            let wants = <volume::Value as Changes>::asked(Some(&asked));
            if wants.wanted.is_empty() {
                break;
            }
            let first = |b, passed: &dyn Fn(Cuboid) -> bool| kept::first(&storage, b, wants.side(), passed);
            let left = wants.left(first);
            reader.extend(wants.given(&left, |b| kept::listed(&storage, b, storage.0.len(), storage.0.iter().map(|(c, m)| (*c, *m))), std::iter::empty()));
            told = world_state::answered(Some(&asked), &left, wants.next(first)).state().expect("a state");
            answers += 1;
        }
        let pieces: std::collections::BTreeSet<_> = cells.iter().map(|&c| Asked { unit: Some(16), ..Asked::default() }.cube(c)).collect();
        assert_eq!((reader.len(), answers), (cells.len(), pieces.len() + 2), "{cells:?}");
    }
}
