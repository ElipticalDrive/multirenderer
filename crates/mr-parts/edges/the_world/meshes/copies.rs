//! The copies of a world's mesh as pieces of it ([`Piece`]), so that a source gives them box by box
//! as it gives cells ([`super::super::parted`]): a copy lies in every box its bounds meet, and is given
//! once, by its number in the world's list, whichever of them it was wanted for.
//!
//! The mesh itself lies nowhere apart from its copies: any one of them needs all of it, and with none
//! none of it is needed.
use std::collections::{BTreeMap, BTreeSet};

use mr_core::Element;

use super::super::parted::{Keeps, Piece, among, words};
use super::instances::{Instance, placed_box};
use super::triangles::Triangle;
use crate::box_tree::grow;
use crate::boxes::{Cuboid, meet};

/// The copy of a number in the world's list, as it stands from now on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Copied {
    pub number: u32,
    /// None: there is none of this number.
    pub placed: Option<Placed>,
}

/// Where a copy stands: the cells its bounds meet, and its placement, its numbers as bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub cells: Cuboid,
    by: [u32; Instance::WORDS],
}

impl Placed {
    /// The copy `by` places of a mesh within `bounds`.
    pub fn of(by: &Instance, [lo, hi]: [[f32; 3]; 2]) -> Placed {
        let (lo, hi) = placed_box(by, lo, hi);
        let mut words = Vec::with_capacity(Instance::WORDS);
        by.write(&mut words);
        // A cast to a cell ends at the last there is.
        let cells = (lo.map(|c| c.floor() as i32), hi.map(|c| (c.floor() as i32).saturating_add(1)));
        Placed { cells, by: words.try_into().expect("the words of one") }
    }

    /// The placement.
    pub fn instance(&self) -> Instance {
        Element::read(&self.by)
    }
}

impl Piece for Copied {
    type Id = u32;
    type Kept = Copies;
    /// Its number, whether it is there, its cells and its placement.
    const WORDS: usize = 8 + Instance::WORDS;

    fn read(words: &[u32]) -> Copied {
        let cell = |k: usize| [0, 1, 2].map(|a| words[k + a] as i32);
        let placed = || Placed { cells: (cell(2), cell(5)), by: words[8..].try_into().expect("the words of one") };
        Copied { number: words[0], placed: (words[1] != 0).then(placed) }
    }

    fn write(&self, words: &mut Vec<u32>) {
        let (there, cells, by) = self.placed.map_or((0, ([0; 3], [0; 3]), [0; Instance::WORDS]), |p| (1, p.cells, p.by));
        words.extend([self.number, there]);
        words.extend(cells.0.iter().chain(&cells.1).map(|&c| c as u32));
        words.extend(by);
    }

    fn id(&self) -> u32 {
        self.number
    }

    fn lies(&self) -> Option<Cuboid> {
        self.placed.map(|p| p.cells)
    }

    fn gone(number: u32) -> Copied {
        Copied { number, placed: None }
    }
}

/// Copies, found by the aligned cube the lowest cell of each lies in, of a side no less than the
/// copy's own: so those of a box are sought in few cubes, however large some are.
#[derive(Default)]
pub struct Copies {
    all: BTreeMap<u32, Placed>,
    /// By the side of the cubes, as a shift.
    cubes: BTreeMap<u32, BTreeMap<[i32; 3], BTreeSet<u32>>>,
}

/// The least side of the cubes, as a shift.
const LEAST: u32 = 4;

/// The side, as a shift, of the cubes a copy over `cells` is found by.
fn shift((lo, hi): Cuboid) -> u32 {
    let side = (0..3).map(|a| lo[a].abs_diff(hi[a])).max().unwrap_or(0);
    (u32::BITS - side.saturating_sub(1).leading_zeros()).max(LEAST)
}

/// The cube of the side `shift` tells that `cell` lies in.
fn cube(cell: [i64; 3], shift: u32) -> [i32; 3] {
    cell.map(|c| (c >> shift) as i32)
}

impl Keeps<Copied> for Copies {
    fn at(&self, number: u32) -> Copied {
        Copied { number, placed: self.all.get(&number).copied() }
    }

    fn set(&mut self, Copied { number, placed }: Copied) -> Copied {
        let had = match placed {
            Some(p) => self.all.insert(number, p),
            None => self.all.remove(&number),
        };
        let place = |p: Placed| (shift(p.cells), cube(p.cells.0.map(i64::from), shift(p.cells)));
        let (from, to) = (had.map(place), placed.map(place));
        if from != to {
            if let Some((shift, at)) = from {
                let cubes = self.cubes.get_mut(&shift).expect("where it was put");
                let there = cubes.get_mut(&at).expect("where it was put");
                there.remove(&number);
                if there.is_empty() {
                    cubes.remove(&at);
                }
            }
            if let Some((shift, at)) = to {
                self.cubes.entry(shift).or_default().entry(at).or_default().insert(number);
            }
        }
        Copied { number, placed: had }
    }

    fn within(&self, at: Cuboid) -> Vec<Copied> {
        if (0..3).any(|a| at.0[a] >= at.1[a]) {
            return vec![];
        }
        let sought = self.cubes.iter().flat_map(|(&shift, cubes)| {
            // One reaching into the box begins less than a side before it.
            let from = cube(at.0.map(|c| i64::from(c) + 1 - (1i64 << shift)), shift);
            among(cubes, from, cube(at.1.map(|c| i64::from(c) - 1), shift))
        });
        let copies = sought.flatten().map(|&number| self.at(number));
        copies.filter(|c| c.lies().is_some_and(|cells| meet(&cells, &at))).collect()
    }
}

/// The copies `instances` places of the mesh `triangles` gives, value by value in the stored forms of
/// these two, as changes: of each value the copies that are not as they were. Of a mesh of no
/// triangle there are none.
pub fn copies(mut triangles: crate::Feed, mut instances: crate::Feed) -> crate::Feed {
    let mut was: Vec<Copied> = vec![];
    Box::new(move || {
        let mut bounds: Option<[[f32; 3]; 2]> = None;
        for corner in triangles().as_chunks::<{ Triangle::WORDS }>().0.iter().flat_map(|t| Triangle::read(t).corners) {
            grow(bounds.get_or_insert([corner; 2]), &[corner; 2]);
        }
        let list = instances();
        let one = |(k, by): (usize, &[u32; Instance::WORDS])| Copied { number: k as u32, placed: bounds.map(|b| Placed::of(&Instance::read(by), b)) };
        let now: Vec<Copied> = list.as_chunks::<{ Instance::WORDS }>().0.iter().enumerate().map(one).collect();
        let differ = now.iter().copied().filter(|c| was.get(c.number as usize).map_or(c.placed.is_some(), |w| w != c));
        let gone = was.iter().skip(now.len()).filter(|c| c.placed.is_some()).map(|c| Copied::gone(c.number));
        let changes = words(differ.chain(gone));
        was = now;
        changes
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::parted::Parted;
    use super::super::super::world_state::{self, Entry, Mark, State};
    use super::super::{instances, triangles::{Value, meet::meet as met}};
    use super::*;
    use crate::Clock;
    use crate::tree_mesh::Items;

    /// How many copies the world has, on a square of cells [`APART`] apart.
    const COUNT: u32 = 900;
    const APART: i32 = 7;

    /// A mesh of two triangles, of no whole bounds.
    fn mesh() -> Value {
        <Value as Items>::read(&triangles()())
    }

    fn triangles() -> crate::Feed {
        let corners = [[0.3f32, 0.2, 0.1, 2.7, 0.4, 1.2, 0.5, 2.6, 2.9], [2.7, 0.4, 1.2, 0.5, 2.6, 2.9, 3.4, 3.1, 0.6]];
        let words: Vec<u32> = corners.iter().zip(1..).flat_map(|(c, m)| c.map(f32::to_bits).into_iter().chain([m])).collect();
        Box::new(move || words.clone())
    }

    /// The copies as of value `value`: each turned or stretched its own way, one a hundred cells long,
    /// some moving, and the last tenth there in every other value alone.
    fn list(value: u32) -> Vec<Instance> {
        let count = if value.is_multiple_of(2) { COUNT } else { COUNT - COUNT / 10 };
        let one = |k: u32| {
            let (x, z) = ((k % 30) as i32 - 15, (k / 30) as i32 - 15);
            let mut by = Instance::IDENTITY;
            by.m[0][0] = [1.0, -1.0, 2.5][k as usize % 3];
            by.m[1][2] = [0.0, 0.75][k as usize % 2];
            if k == 77 {
                by.m[0][0] = 40.0;
            }
            let moved = if k.is_multiple_of(11) { value as f32 * 1.5 } else { 0.0 };
            for (a, at) in [(x * APART) as f32, 0.5, (z * APART) as f32 + moved].into_iter().enumerate() {
                by.m[a][3] = at;
            }
            by
        };
        (0..count).map(one).collect()
    }

    fn world(_: &[f64]) -> crate::Feed {
        let mut value = 0;
        let instances = move || {
            value += 1;
            let mut words = vec![];
            list(value).iter().for_each(|i| i.write(&mut words));
            words
        };
        copies(triangles(), Box::new(instances))
    }

    /// What of the world lies in the box `at` as of value `value`, each copy tried.
    fn truth(value: u32, at: &Cuboid) -> BTreeMap<u32, Placed> {
        let corners = mesh().iter().flat_map(|t| t.corners).collect::<Vec<_>>();
        let bounds = [f32::min as fn(f32, f32) -> f32, f32::max].map(|of| [0, 1, 2].map(|a| corners.iter().map(|c| c[a]).reduce(of).unwrap()));
        let all = list(value).into_iter().enumerate().map(|(k, by)| (k as u32, Placed::of(&by, bounds)));
        all.filter(|(_, p)| meet(&p.cells, at)).collect()
    }

    /// The nearest that a way from one point of the box `at` to another meets of `copies`.
    fn nearest(copies: impl Iterator<Item = Instance>, at: &Cuboid, r: &mut dyn FnMut(u32) -> u32) -> Option<(f32, u16)> {
        let mut point = || [0, 1, 2].map(|a| at.0[a] as f32 + (at.1[a] - at.0[a]) as f32 * r(1000) as f32 / 1000.0);
        let (o, to) = (point(), point());
        let d = [0, 1, 2].map(|a| to[a] - o[a]);
        let mesh = mesh();
        let all = copies.flat_map(|by| mesh.iter().map(move |t| t.moved(|p| instances::placed(&by, p))).collect::<Vec<_>>());
        let hits = all.filter_map(|t| Some((met(&t, o, d, crate::reach::Reach { from: 0.0, to: 1.0 })?.0, t.material)));
        hits.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    fn entry(mark: Mark, (lo, hi): Cuboid) -> Entry {
        Entry { lo, hi, info: 0, priority: 0.0, mark, as_of: 0 }
    }

    fn says(serial: u32, entries: Vec<Entry>) -> Vec<u32> {
        State { serial, entries, ..State::default() }.words()
    }

    fn told(parted: &Parted<Copied>, mark: Mark) -> Vec<Cuboid> {
        let all = world_state::collect(parted.told()).state().expect("a state").entries;
        all.iter().filter(|e| e.mark == mark).map(|e| (e.lo, e.hi)).collect()
    }

    /// The source of [`world`], made, nothing wanted of it yet; and its value.
    fn made() -> (Parted<Copied>, u32) {
        let mut parted = Parted::<Copied>::of_world(world, Default::default(), Clock::default());
        parted.in_parts(true);
        let far = ([9000; 3], [9001; 3]);
        parted.wanted(&says(1, vec![entry(Mark::Wanted, far)]));
        assert!(parted.next(true).is_empty(), "nothing is made yet, or nothing lies there");
        while !told(&parted, Mark::Given).contains(&far) {
            std::thread::yield_now();
            assert!(parted.next(false).is_empty(), "a region with none is given, as empty");
        }
        (parted, 1)
    }

    /// A box going through a world of copies and back, what it leaves let go: at each step what is
    /// held is what lies in the box, each copy given once however many of the box's halves it lies
    /// in and again only once let go or moved, and a ray within the box meets what it meets in the
    /// whole world. What the source keeps is that much too.
    #[test]
    fn a_box_going_through_holds_the_copies_in_it() {
        let (mut parted, mut value) = made();
        let (mut held, mut seed, mut hits) = (BTreeMap::<u32, Placed>::new(), 3u64, 0);
        let mut r = |m: u32| mr_seeded::next(&mut seed) % m;
        for (step, x) in (-110..=90).step_by(25).chain((-110..=90).rev().step_by(25)).enumerate() {
            // Two boxes that meet, of odd sides.
            let at: Cuboid = ([x, -3, -40], [x + 31, 8, 21]);
            let halves = [(at.0, [x + 17, 8, 21]), ([x + 13, -3, -40], at.1)];
            let everywhere = ([i32::MIN; 3], [i32::MAX; 3]);
            parted.wanted(&says(step as u32 + 2, halves.map(|h| entry(Mark::Wanted, h)).into_iter().chain([entry(Mark::LetGo, everywhere)]).collect()));
            held.retain(|_, p| meet(&p.cells, &at));
            // Once as time stands still, once as the world goes on.
            for tick in [false, true] {
                value += u32::from(tick);
                let given = parted.next(tick);
                let mut named = BTreeSet::new();
                for c in given.as_chunks::<{ Copied::WORDS }>().0.iter().map(|w| Copied::read(w)) {
                    assert!(named.insert(c.number), "step {step}: copy {} given twice", c.number);
                    assert_ne!(held.get(&c.number).copied(), c.placed, "step {step}: copy {} given again", c.number);
                    match c.placed {
                        Some(p) => _ = held.insert(c.number, p),
                        None => _ = held.remove(&c.number),
                    }
                }
                let truth = truth(value, &at);
                assert!(!truth.is_empty() && truth.len() < COUNT as usize / 4, "step {step}: {}", truth.len());
                assert_eq!(held, truth, "step {step}, tick {tick}");
                assert_eq!(told(&parted, Mark::Given).len(), 2, "step {step}: what was let go is forgotten");
                let whole = list(value);
                for _ in 0..40 {
                    let from = r(u32::MAX);
                    let ray = |copies: &mut dyn Iterator<Item = Instance>| {
                        let mut s = u64::from(from);
                        nearest(copies, &at, &mut |m| mr_seeded::next(&mut s) % m)
                    };
                    let (got, want) = (ray(&mut held.values().map(Placed::instance)), ray(&mut whole.iter().copied()));
                    assert_eq!(got, want, "step {step}");
                    hits += u32::from(want.is_some());
                }
            }
        }
        assert!(hits > 50, "only {hits} rays met a copy");
    }

    /// Information the copies are not is told as what cannot ever be given, and so is a region where
    /// nothing provides any.
    #[test]
    fn a_region_nothing_gives_is_told_so() {
        let at = ([0; 3], [9; 3]);
        let (mut parted, _) = made();
        parted.wanted(&says(2, vec![Entry { info: 2, ..entry(Mark::Wanted, at) }]));
        assert_eq!((parted.next(false), told(&parted, Mark::CannotEver)), (vec![], vec![at]));
        let mut none = Parted::<Copied>::of(vec![], Clock::default());
        none.wanted(&says(1, vec![entry(Mark::Wanted, at)]));
        assert_eq!((none.next(true), told(&none, Mark::CannotEver)), (vec![], vec![at]));
    }

    /// The copies of a box are those each tried gives, for boxes and copies of any size, up to the
    /// ends of the numbers a cell has.
    #[test]
    fn the_copies_of_a_box_are_found() {
        let mut seed = 11u64;
        let mut r = |m: u32| mr_seeded::next(&mut seed) % m;
        let mut cuboid = || {
            let side = [3u32, 40, 5000, 1 << 31][r(4) as usize];
            let lo = [0; 3].map(|_| if side > 5000 { r(u32::MAX) as i32 } else { r(200) as i32 - 100 });
            (lo, lo.map(|c| c.saturating_add((r(side) as i32).saturating_add(1))))
        };
        let (mut kept, mut all) = (Copies::default(), BTreeMap::new());
        for k in 0..2000 {
            let number = k % 300;
            let placed = (k % 7 != 0).then(|| Placed { cells: cuboid(), by: [k; Instance::WORDS] });
            let had = kept.set(Copied { number, placed }).placed;
            let was = if let Some(p) = placed { all.insert(number, p) } else { all.remove(&number) };
            assert_eq!(had, was);
            let at = cuboid();
            let found: BTreeMap<u32, Placed> = kept.within(at).into_iter().map(|c| (c.number, c.placed.expect("there"))).collect();
            let tried: BTreeMap<u32, Placed> = all.iter().filter(|(_, p)| meet(&p.cells, &at)).map(|(k, p)| (*k, *p)).collect();
            assert_eq!(found, tried);
        }
    }
}
