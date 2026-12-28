//! The pieces of a world's meshes as their source keeps them ([`Piece`]), so that it gives them box
//! by box as it gives cells ([`super::super::parted`]).
//!
//! A copy lies in every box its bounds meet, and is given once, by its number, whichever of them it was
//! wanted for. Of a mesh standing once each triangle lies where its own bounds do, as the one copy places
//! them. Of a mesh of several copies any copy needs all of it: its triangles lie nowhere themselves,
//! come whole with the first copy given and go with the last. With no copy none is needed.
use std::collections::{BTreeMap, BTreeSet};

use mr_core::Element;

use super::super::parted::{Keeps, Piece, among, read};
use super::instances::{Instance, placed_box};
use super::triangles::Triangle;
use super::{COPY, TRIANGLE, WORDS, gone_words};
use crate::box_tree::grow;
use crate::boxes::{Cuboid, meet};

/// Which piece: its kind and its number.
type Id = (u32, u32);

/// A piece as it stands, and where it lies.
#[derive(Clone, Copy, Debug)]
pub struct Lying {
    id: Id,
    /// Its numbers and its material, as its stored form has them; none: it is gone.
    is: Option<[u32; WORDS - 3]>,
    /// The cells its bounds meet; none: it lies nowhere itself.
    cells: Option<Cuboid>,
}

/// One said alike, wherever it lies: what a reader is told of it.
impl PartialEq for Lying {
    fn eq(&self, other: &Lying) -> bool {
        (self.id, self.is) == (other.id, other.is)
    }
}

impl Piece for Lying {
    type Id = Id;
    type Kept = Pieces;
    const WORDS: usize = WORDS;

    fn read(w: &[u32]) -> Lying {
        let is = (w[2] != 0).then(|| w[3..WORDS].try_into().expect("the words of one"));
        Lying { id: (w[0], w[1]), is, cells: None }
    }

    fn write(&self, words: &mut Vec<u32>) {
        let mut of = gone_words([self.id.0, self.id.1]);
        if let Some(is) = self.is {
            of[2] = 1;
            of[3..].copy_from_slice(&is);
        }
        words.extend(of);
    }

    fn id(&self) -> Id {
        self.id
    }

    fn lies(&self) -> Option<Cuboid> {
        self.cells
    }

    fn is_gone(&self) -> bool {
        self.is.is_none()
    }

    fn gone(id: Id) -> Lying {
        Lying { id, is: None, cells: None }
    }
}

/// The cells `by` places a box of bounds in: at least one, the last there is for what lies past it.
fn cells(by: &Instance, [lo, hi]: [[f32; 3]; 2]) -> Cuboid {
    let (lo, hi) = placed_box(by, lo, hi);
    (lo.map(|c| (c.floor() as i32).min(i32::MAX - 1)), hi.map(|c| (c.floor() as i32).saturating_add(1)))
}

/// Pieces, those lying somewhere found by the aligned cube the lowest cell of each lies in, of a side
/// no less than the piece's own: so those of a box are sought in few cubes, however large some are.
///
/// Those of a world, told by its feed ([`Keeps::takes`]), are laid where they lie: all triangles
/// anew where a mesh standing once moves, all copies where the mesh's bounds change.
#[derive(Default)]
pub struct Pieces {
    all: BTreeMap<Id, Lying>,
    /// By the side of the cubes, as a shift.
    cubes: BTreeMap<u32, BTreeMap<[i32; 3], BTreeSet<Id>>>,
    /// How many copies there are.
    copies: usize,
    /// Of a world: the bounds of its mesh, and its copy where that is the only one.
    bounds: Option<[[f32; 3]; 2]>,
    only: Option<Lying>,
    /// Of a world: its mesh was given whole with its copies, and the triangles changed since.
    whole: bool,
    later: BTreeSet<Id>,
}

/// The least side of the cubes, as a shift.
const LEAST: u32 = 4;

/// The side, as a shift, of the cubes a piece over `cells` is found by.
fn shift((lo, hi): Cuboid) -> u32 {
    let side = (0..3).map(|a| lo[a].abs_diff(hi[a])).max().unwrap_or(0);
    (u32::BITS - side.saturating_sub(1).leading_zeros()).max(LEAST)
}

/// The cube of the side `shift` tells that `cell` lies in.
fn cube(cell: [i64; 3], shift: u32) -> [i32; 3] {
    cell.map(|c| (c >> shift) as i32)
}

impl Pieces {
    fn triangles(&self) -> impl Iterator<Item = &Lying> {
        self.all.range((TRIANGLE, 0)..(COPY, 0)).map(|p| p.1)
    }

    fn placements(&self) -> impl Iterator<Item = &Lying> {
        self.all.range((COPY, 0)..).map(|p| p.1)
    }

    /// Where the piece `p` of a world lies.
    fn laid(&self, p: &Lying) -> Option<Cuboid> {
        let is = p.is.as_ref()?;
        match p.id.0 {
            TRIANGLE => self.only.and_then(|by| Some(cells(&placement(by.is.as_ref()?), bounds(is)))),
            _ => self.bounds.map(|b| cells(&placement(is), b)),
        }
    }
}

/// The placement a copy's words state.
fn placement(is: &[u32]) -> Instance {
    Element::read(&is[..Instance::WORDS])
}

/// The bounds of the triangle whose words are `is`.
fn bounds(is: &[u32]) -> [[f32; 3]; 2] {
    let corner = |c: usize| [0, 1, 2].map(|a| f32::from_bits(is[3 * c + a]));
    let mut bounds = [corner(0); 2];
    [1, 2].into_iter().for_each(|c| grow(&mut bounds, &[corner(c); 2]));
    bounds
}

impl Keeps<Lying> for Pieces {
    fn at(&self, id: Id) -> Lying {
        self.all.get(&id).copied().unwrap_or(Lying::gone(id))
    }

    fn set(&mut self, piece: Lying) -> Lying {
        let id = piece.id;
        let had = if piece.is_gone() { self.all.remove(&id) } else { self.all.insert(id, piece) };
        if id.0 == COPY {
            self.copies = self.copies + usize::from(!piece.is_gone()) - usize::from(had.is_some());
        }
        let place = |cells: Cuboid| (shift(cells), cube(cells.0.map(i64::from), shift(cells)));
        let (from, to) = (had.and_then(|p| p.cells).map(place), piece.cells.map(place));
        if from != to {
            if let Some((shift, at)) = from {
                let cubes = self.cubes.get_mut(&shift).expect("where it was put");
                let there = cubes.get_mut(&at).expect("where it was put");
                there.remove(&id);
                if there.is_empty() {
                    cubes.remove(&at);
                }
            }
            if let Some((shift, at)) = to {
                self.cubes.entry(shift).or_default().entry(at).or_default().insert(id);
            }
        }
        had.unwrap_or(Lying::gone(id))
    }

    fn within(&self, at: Cuboid) -> Vec<Lying> {
        if (0..3).any(|a| at.0[a] >= at.1[a]) {
            return vec![];
        }
        let sought = self.cubes.iter().flat_map(|(&shift, cubes)| {
            // One reaching into the box begins less than a side before it.
            let from = cube(at.0.map(|c| i64::from(c) + 1 - (1i64 << shift)), shift);
            among(cubes, from, cube(at.1.map(|c| i64::from(c) - 1), shift))
        });
        let pieces = sought.flatten().map(|&id| self.at(id));
        pieces.filter(|p| p.cells.is_some_and(|cells| meet(&cells, &at))).collect()
    }

    fn all(&self) -> Vec<Lying> {
        self.all.values().copied().collect()
    }

    fn takes(&mut self, words: &[u32]) -> Vec<Lying> {
        let mut touched = BTreeSet::new();
        for piece in read::<Lying>(words) {
            touched.insert(piece.id);
            self.set(piece);
        }
        if touched.first().is_some_and(|id| id.0 == TRIANGLE) {
            let whole = self.triangles().filter_map(|t| Some(bounds(t.is.as_ref()?)));
            let whole = whole.reduce(|mut all, b| { grow(&mut all, &b); all });
            if self.bounds != whole {
                self.bounds = whole;
                touched.extend(self.placements().map(|p| p.id));
            }
        }
        let only = self.placements().next().copied().filter(|_| self.copies == 1);
        if self.only != only {
            self.only = only;
            touched.extend(self.triangles().map(|p| p.id));
        }
        for id in &touched {
            let piece = self.at(*id);
            if !piece.is_gone() {
                self.set(Lying { cells: self.laid(&piece), ..piece });
            }
        }
        if self.whole {
            self.later.extend(touched.range((TRIANGLE, 0)..(COPY, 0)));
        }
        touched.into_iter().map(|id| self.at(id)).collect()
    }

    /// The triangles of a mesh of several copies, whole while any copy is held, and none after.
    fn beside(&mut self, held: &Pieces) -> Vec<Lying> {
        let whole = self.copies > 1 && held.copies > 0;
        let later = std::mem::take(&mut self.later);
        match (std::mem::replace(&mut self.whole, whole), whole) {
            (true, true) => later.into_iter().map(|id| self.at(id)).collect(),
            (false, true) => {
                let none = held.triangles().filter(|t| !self.all.contains_key(&t.id)).map(|t| Lying::gone(t.id));
                none.chain(self.triangles().copied()).collect()
            }
            // What lies somewhere itself by now was given for that.
            (true, false) => held.triangles().filter(|t| t.cells.is_none()).map(|t| Lying::gone(t.id)).collect(),
            (false, false) => vec![],
        }
    }
}

/// The mesh `triangles` gives and the placements `instances` gives, value by value whole in the
/// stored forms of these two, as changes, each piece's number its place in its list: of each value
/// the pieces that are not as they were.
pub fn changes(mut triangles: crate::Feed, mut instances: crate::Feed) -> crate::Feed {
    let mut was = [vec![], vec![]];
    Box::new(move || {
        let mut changes = vec![];
        for (kind, (now, was)) in (TRIANGLE..).zip([triangles(), instances()].into_iter().zip(&mut was)) {
            let of = |list: &[u32], k: usize| -> Option<[u32; WORDS]> {
                let size = if kind == TRIANGLE { <Triangle>::WORDS } else { Instance::WORDS };
                let item = list.get(k * size..(k + 1) * size)?;
                let mut piece = gone_words([kind, k as u32]);
                piece[2] = 1;
                if let (TRIANGLE, Some((material, corners))) = (kind, item.split_last()) {
                    piece[3..][..corners.len()].copy_from_slice(corners);
                    piece[WORDS - 1] = *material;
                } else {
                    piece[3..][..size].copy_from_slice(item);
                }
                Some(piece)
            };
            if now != *was {
                for k in 0.. {
                    let (before, after) = (of(was, k), of(&now, k));
                    if before.is_none() && after.is_none() {
                        break;
                    } else if before != after {
                        changes.extend(after.unwrap_or(gone_words([kind, k as u32])));
                    }
                }
                *was = now;
            }
        }
        changes
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::parted::Parted;
    use super::super::super::world_state::{self, Entry, Mark, State};
    use super::super::{instances::placed, triangles::meet::meet as met};
    use super::*;
    use crate::Clock;

    /// How many copies the world of copies has, on a square of places [`APART`] apart; as many
    /// triangles a side has the mesh standing once.
    const COUNT: u32 = 900;
    const APART: i32 = 7;

    /// A mesh and its placements as of a value.
    type Whole = (Vec<Triangle>, Vec<Instance>);

    fn triangle(corners: [[f32; 3]; 3], material: u16) -> Triangle {
        Triangle { corners, material, parts: super::super::triangles::none() }
    }

    /// Of a mesh of two triangles, of no whole bounds, copies each turned or stretched its own way, one
    /// a hundred cells long, some moving, and the last tenth there in every other value alone. Every
    /// fourth value the mesh is another.
    fn copies(value: u32) -> Whole {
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
        let high = if value.is_multiple_of(4) { 4.6 } else { 2.6 };
        let corners = [[[0.3, 0.2, 0.1], [2.7, 0.4, 1.2], [0.5, high, 2.9]], [[2.7, 0.4, 1.2], [0.5, high, 2.9], [3.4, 3.1, 0.6]]];
        (corners.into_iter().zip(1..).map(|(c, m)| triangle(c, m)).collect(), (0..count).map(one).collect())
    }

    /// A mesh of as many triangles standing once, some changed with each value, moved every fourth.
    fn once(value: u32) -> Whole {
        let one = |k: u32| {
            let (x, z) = ((((k % 30) as i32 - 15) * APART) as f32, (((k / 30) as i32 - 15) * APART) as f32);
            let high = if k.is_multiple_of(13) { value as f32 / 4.0 } else { 1.5 };
            triangle([[x, 0.25, z], [x + 9.5, high, z + 1.0], [x + 2.0, 0.5, z + 7.5]], 1 + k as u16 % 9)
        };
        let mut by = Instance::IDENTITY;
        by.m[0][3] = (value / 4) as f32 * 2.5;
        ((0..COUNT).map(one).collect(), vec![by])
    }

    /// The mesh standing once, and in turn none, one, two and all of the world's copies.
    fn now_and_then(value: u32) -> Whole {
        let ((mut mesh, _), (_, mut placed)) = (once(value), copies(value));
        mesh.truncate(40);
        placed.truncate([1, 2, 900, 1, 0, 3, 0][value as usize % 7]);
        (mesh, placed)
    }

    /// The world whose values `whole` says, as changes.
    fn fed(whole: fn(u32) -> Whole) -> crate::Feed {
        fn list<T: Element>(all: &[T]) -> Vec<u32> {
            let mut words = vec![];
            all.iter().for_each(|t| t.write(&mut words));
            words
        }
        let (mut a, mut b) = (0, 0);
        changes(Box::new(move || { a += 1; list(&whole(a).0) }), Box::new(move || { b += 1; list(&whole(b).1) }))
    }

    type Held = BTreeMap<Id, [u32; WORDS - 3]>;

    /// What of the world `whole` the box `at` is to hold, each piece tried.
    fn truth((mesh, placed): &Whole, at: &Cuboid) -> Held {
        let words = |id: Id, numbers: Vec<f32>, material: u16| {
            let mut is = [0; WORDS - 3];
            is.iter_mut().zip(numbers).for_each(|(w, n)| *w = n.to_bits());
            is[WORDS - 4] = material.into();
            (id, is)
        };
        let of_corners = |corners: &[[f32; 3]]| [f32::min as fn(f32, f32) -> f32, f32::max].map(|of| [0, 1, 2].map(|a| corners.iter().map(|c| c[a]).reduce(of).unwrap()));
        let all: Vec<[f32; 3]> = mesh.iter().flat_map(|t| t.corners).collect();
        let lies = |by: &Instance, corners: &[[f32; 3]]| meet(&cells(by, of_corners(corners)), at);
        let copies: Held = (0..).zip(placed).filter(|(_, by)| lies(by, &all)).map(|(k, by)| words((COPY, k), by.m.concat(), 0)).collect();
        let wanted = |t: &Triangle| if let [by] = &placed[..] { lies(by, &t.corners) } else { !copies.is_empty() };
        let mesh = (0..).zip(mesh).filter(|(_, t)| wanted(t)).map(|(k, t)| words((TRIANGLE, k), t.corners.concat(), t.material));
        mesh.chain(copies.clone()).collect()
    }

    /// The nearest that a way from `o` along `d` meets of the pieces `held`.
    fn nearest(held: &Held, o: [f32; 3], d: [f32; 3]) -> Option<(f32, u16)> {
        let (mesh, copies): (Vec<_>, Vec<_>) = held.iter().partition(|p| p.0.0 == TRIANGLE);
        let mesh: Vec<Triangle> = mesh.iter().map(|(_, is)| {
            let n = |k: usize| f32::from_bits(is[k]);
            triangle([0, 3, 6].map(|k| [n(k), n(k + 1), n(k + 2)]), is[WORDS - 4] as u16)
        }).collect();
        let all = copies.iter().flat_map(|(_, by)| mesh.iter().map(|t| t.moved(|p| placed(&placement(&by[..]), p))));
        let hits = all.filter_map(|t| Some((met(&t, o, d, crate::reach::Reach { from: 0.0, to: 1.0 })?.0, t.material)));
        hits.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    fn entry(mark: Mark, (lo, hi): Cuboid) -> Entry {
        Entry { lo, hi, info: 0, priority: 0.0, mark, as_of: 0 }
    }

    fn says(serial: u32, entries: Vec<Entry>) -> Vec<u32> {
        State { serial, entries, ..State::default() }.words()
    }

    fn told(parted: &Parted<Lying>, mark: Mark) -> Vec<Cuboid> {
        let all = world_state::collect(parted.told()).state().expect("a state").entries;
        all.iter().filter(|e| e.mark == mark).map(|e| (e.lo, e.hi)).collect()
    }

    /// The source of the world `new` feeds, made, nothing wanted of it yet.
    fn made(new: crate::NewFeed) -> Parted<Lying> {
        let mut parted = Parted::<Lying>::of_world(new, Default::default(), Clock::default());
        parted.in_parts(true);
        let far = ([9000; 3], [9001; 3]);
        parted.wanted(&says(1, vec![entry(Mark::Wanted, far)]));
        assert!(parted.next(true).is_empty(), "nothing is made yet, or nothing lies there");
        while !told(&parted, Mark::Given).contains(&far) {
            std::thread::yield_now();
            assert!(parted.next(false).is_empty(), "a region with none is given, as empty");
        }
        parted
    }

    /// Two boxes that meet, of odd sides, going through the world `whole` and back, what they leave let
    /// go: at each step, once as time stands still and once as the world goes on, what is held is
    /// what lies in them, each piece named once and only where it is not as it was, and a ray within
    /// them meets what it meets in the whole world. Gives how much of it was held at most.
    fn goes_through(new: crate::NewFeed, whole: fn(u32) -> Whole) -> usize {
        let everywhere = ([i32::MIN; 3], [i32::MAX; 3]);
        let mut parted = made(new);
        let (mut held, mut value, mut seed, mut hits, mut most) = (Held::new(), 1, 3u64, 0, 0);
        for (step, x) in (-110..=90).step_by(25).chain((-110..=90).rev().step_by(25)).enumerate() {
            let at: Cuboid = ([x, -3, -40], [x + 31, 8, 21]);
            let halves = [(at.0, [x + 17, 8, 21]), ([x + 13, -3, -40], at.1)];
            parted.wanted(&says(step as u32 + 2, halves.map(|h| entry(Mark::Wanted, h)).into_iter().chain([entry(Mark::LetGo, everywhere)]).collect()));
            for tick in [false, true] {
                value += u32::from(tick);
                let mut named = BTreeSet::new();
                for p in read::<Lying>(&parted.next(tick)) {
                    assert!(named.insert(p.id), "step {step}: {:?} given twice", p.id);
                    assert_ne!(held.get(&p.id).copied(), p.is, "step {step}: {:?} given again", p.id);
                    match p.is {
                        Some(is) => _ = held.insert(p.id, is),
                        None => _ = held.remove(&p.id),
                    }
                }
                let now = whole(value);
                assert_eq!(held, truth(&now, &at), "step {step}, tick {tick}");
                assert_eq!(told(&parted, Mark::Given).len(), 2, "step {step}: what was let go is forgotten");
                most = most.max(held.len());
                let all = truth(&now, &everywhere);
                for _ in 0..30 {
                    let mut point = || [0, 1, 2].map(|a| at.0[a] as f32 + (at.1[a] - at.0[a]) as f32 * (mr_seeded::next(&mut seed) % 1000) as f32 / 1000.0);
                    let (o, to) = (point(), point());
                    let d = [0, 1, 2].map(|a| to[a] - o[a]);
                    let want = nearest(&all, o, d);
                    assert_eq!(nearest(&held, o, d), want, "step {step}");
                    hits += u32::from(want.is_some());
                }
            }
        }
        assert!(hits > 20, "only {hits} rays met a triangle");
        most
    }

    #[test]
    fn a_box_going_through_holds_the_copies_in_it_and_their_mesh() {
        let most = goes_through(|_| fed(copies), copies);
        assert!(most < COUNT as usize / 4, "{most}");
    }

    #[test]
    fn a_box_going_through_a_mesh_standing_once_holds_the_triangles_in_it() {
        let most = goes_through(|_| fed(once), once);
        assert!(most < COUNT as usize / 4, "{most}");
    }

    #[test]
    fn a_mesh_standing_once_and_then_several_times_is_held_as_either() {
        goes_through(|_| fed(now_and_then), now_and_then);
    }

    /// All wanted, all is given that any copy needs, what lies past the last cell too.
    #[test]
    fn all_there_is_is_given_where_all_is_wanted() {
        fn far(_: u32) -> Whole {
            let mut by = Instance::IDENTITY;
            by.m[0][3] = 3e9;
            (vec![triangle([[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], 1)], vec![by])
        }
        let mut kept = Pieces::default();
        assert_eq!(kept.takes(&fed(far)()).len(), 2);
        assert_eq!(kept.within(([i32::MIN; 3], [i32::MAX; 3])).len(), 2);
    }

    /// Information the pieces are not is told as what cannot ever be given, and so is a region where
    /// nothing provides any.
    #[test]
    fn a_region_nothing_gives_is_told_so() {
        let at = ([0; 3], [9; 3]);
        let mut parted = made(|_| fed(copies));
        parted.wanted(&says(2, vec![Entry { info: 2, ..entry(Mark::Wanted, at) }]));
        assert_eq!((parted.next(false), told(&parted, Mark::CannotEver)), (vec![], vec![at]));
        let mut none = Parted::<Lying>::of(vec![], Clock::default());
        none.wanted(&says(1, vec![entry(Mark::Wanted, at)]));
        assert_eq!((none.next(true), told(&none, Mark::CannotEver)), (vec![], vec![at]));
    }

    /// The pieces of a box are those each tried gives, for boxes and pieces of any size, up to the
    /// ends of the numbers a cell has.
    #[test]
    fn the_pieces_of_a_box_are_found() {
        let mut seed = 11u64;
        let mut r = |m: u32| mr_seeded::next(&mut seed) % m;
        let mut cuboid = || {
            let side = [3u32, 40, 5000, 1 << 31][r(4) as usize];
            let lo = [0; 3].map(|_| if side > 5000 { r(u32::MAX) as i32 } else { r(200) as i32 - 100 });
            (lo, lo.map(|c| c.saturating_add((r(side) as i32).saturating_add(1))))
        };
        let (mut kept, mut all) = (Pieces::default(), BTreeMap::new());
        for k in 0..2000 {
            let id = (k % 2, k % 300);
            let piece = if k % 7 == 0 { Lying::gone(id) } else { Lying { id, is: Some([k; WORDS - 3]), cells: Some(cuboid()) } };
            let had = kept.set(piece);
            let was = if piece.is_gone() { all.remove(&id) } else { all.insert(id, piece) };
            assert_eq!(had, was.unwrap_or(Lying::gone(id)));
            let at = cuboid();
            let found: BTreeSet<Id> = kept.within(at).into_iter().map(|p| p.id).collect();
            let tried: BTreeSet<Id> = all.values().filter(|p| meet(&p.cells.unwrap(), &at)).map(|p| p.id).collect();
            assert_eq!(found, tried);
        }
    }
}
