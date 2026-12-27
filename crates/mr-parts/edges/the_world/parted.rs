//! A world's changes given in parts: [`Parted`], one supplier for every world and for a program's
//! own. Of the boxes its readers want it gives each as asked, the ones that matter most first, and
//! says with every value which it gave and which it cannot ([`world_state`]). What the boxes hold it
//! has of its providers, a chain in which each hands on what it lacks: the world's feed, or a
//! program's own (what is in memory, a disk, a generator, a server).
//!
//! Nothing waits: a provider gives what it has ready and says *not now* of the rest, which is asked
//! of it again with every value while it is wanted. A world's own feed, which makes all of its cells
//! before the first is had, makes them on a thread of its own ([`OfFeed`]).
//!
//! A box given stays given, its later changes given as they are made: what the readers hold is at
//! every value what the providers have, in the boxes told as given and nowhere else.
use std::collections::BTreeMap;
use std::sync::{Arc, atomic::{AtomicU32, Ordering::Relaxed}};
use std::thread::JoinHandle;

use mr_core::Element;

use super::geometry::{self, Change};
use super::world_state::{self, Cuboid, Entry, Mark, State};
use crate::Supplier;
use crate::feed::{After, Parting};

/// How many cells one value gives, but for the box that goes past them: a box is given whole.
const AT_ONCE: usize = 1 << 15;

/// What gives the cells of boxes, or hands them on.
pub trait Provider: Send {
    /// What changed since it was last asked this, once a value, in the boxes it gave: each cell at
    /// most once. It may name cells of others, which count for nothing.
    fn changed(&mut self) -> Vec<Change> {
        vec![]
    }
    /// The cells of the box `asked`, of whatever sides, as they are after the changes it gave last.
    /// It answers at once: what takes long it does elsewhere, saying [`Answer::NotNow`] meanwhile.
    fn give(&mut self, asked: &Entry) -> Answer;
}

/// What a provider answers of a box.
pub enum Answer {
    /// The cells it holds, all others of the box being empty.
    Cells(Vec<Change>),
    /// It will have it, and not yet: to be asked again.
    NotNow,
    /// It does not have it: the provider behind it is asked.
    Lacks,
}

/// Gives the boxes its readers want (see the module's documentation); all there is, while they want
/// all.
pub struct Parted {
    /// Nearest first.
    providers: Vec<Box<dyn Provider>>,
    at_once: usize,
    /// The number of its newest value.
    count: u32,
    /// The boxes wanted, those that matter most first.
    wanted: Vec<Entry>,
    /// The boxes given, none within another.
    given: BTreeMap<Cuboid, Given>,
    /// What of the wanted is not given, and why.
    unmet: Vec<Entry>,
    /// What its readers hold.
    held: Cubes,
    /// What its readers want is known: they said it, or want all.
    heard: bool,
    /// Its first value was given: before it, what they hold is of what was before.
    begun: bool,
}

/// All there is.
const EVERYWHERE: Cuboid = ([i32::MIN; 3], [i32::MAX; 3]);

/// Of a box given: the provider that gave it, and with which value.
struct Given {
    by: usize,
    as_of: u32,
}

/// What is so (`mark`) of the box `at`, all its information.
fn entry(at: Cuboid, mark: Mark, as_of: u32) -> Entry {
    Entry { lo: at.0, hi: at.1, info: 0, priority: 0.0, mark, as_of }
}

fn is_in(cell: [i32; 3], (lo, hi): Cuboid) -> bool {
    (0..3).all(|a| (lo[a]..hi[a]).contains(&cell[a]))
}

/// The cells a value touches, each with the material it had before.
type Before = BTreeMap<[i32; 3], u16>;

impl Parted {
    /// Of `providers`, each asked for what those before it lack.
    pub fn of(providers: Vec<Box<dyn Provider>>) -> Parted {
        Parted::after(providers, After::default())
    }

    /// It, giving at most `cells` cells a value, but for the box that goes past them.
    pub fn at_once(self, cells: usize) -> Parted {
        Parted { at_once: cells.max(1), ..self }
    }

    fn after(providers: Vec<Box<dyn Provider>>, after: After) -> Parted {
        let mut held = Cubes::default();
        changes(&after.held).for_each(|c| _ = held.set(c));
        let wanted = vec![entry(EVERYWHERE, Mark::Wanted, 0)];
        Parted { providers, at_once: AT_ONCE, count: after.count, wanted, given: BTreeMap::new(), unmet: vec![], held, heard: true, begun: false }
    }

    /// Its readers hold `change` from this value on.
    fn put(&mut self, change: Change, before: &mut Before) {
        let had = self.held.set(change);
        before.entry(change.cell).or_insert(had);
    }

    /// The box `at` holds `cells` and nothing else, given by provider `by`.
    fn take(&mut self, at: Cuboid, by: usize, cells: Vec<Change>, before: &mut Before) {
        let now: BTreeMap<_, _> = cells.into_iter().filter(|c| is_in(c.cell, at)).map(|c| (c.cell, c.material)).collect();
        for gone in self.held.within(at).into_iter().filter(|c| !now.contains_key(&c.cell)) {
            self.put(Change { material: 0, ..gone }, before);
        }
        now.into_iter().for_each(|c| self.put(c.into(), before));
        let whole = entry(at, Mark::Given, self.count);
        self.given.retain(|&other, _| !whole.covers(&entry(other, Mark::Given, 0)));
        self.given.insert(at, Given { by, as_of: self.count });
    }

    /// Whether the box `at` lies in one given.
    fn has(&self, at: Cuboid) -> bool {
        let asked = entry(at, Mark::Wanted, 0);
        self.given.contains_key(&at) || self.given.keys().any(|&g| entry(g, Mark::Given, 0).covers(&asked))
    }

    /// Gives what is wanted, ready and not given yet, the most that matters first, up to what one
    /// value gives.
    fn give(&mut self, before: &mut Before) {
        let mut room = self.at_once;
        self.unmet.clear();
        for asked in std::mem::take(&mut self.wanted) {
            let at = (asked.lo, asked.hi);
            let unmet = |mark| Entry { mark, as_of: self.count, ..asked };
            // Of a box the changes tell its cells, no information apart.
            if asked.info != 0 {
                self.unmet.push(unmet(Mark::CannotEver));
            } else if room == 0 && !self.has(at) {
                self.unmet.push(unmet(Mark::NotNow));
            } else if !self.has(at) {
                let answers = self.providers.iter_mut().map(|p| p.give(&asked)).enumerate();
                match { answers }.find(|a| !matches!(a.1, Answer::Lacks)) {
                    Some((by, Answer::Cells(cells))) => {
                        room = room.saturating_sub(cells.len());
                        self.take(at, by, cells, before);
                    }
                    Some(_) => self.unmet.push(unmet(Mark::NotNow)),
                    None => self.unmet.push(unmet(Mark::CannotEver)),
                }
            }
            self.wanted.push(asked);
        }
    }
}

impl Supplier for Parted {
    fn next(&mut self) -> Vec<u32> {
        self.count = self.count.wrapping_add(1);
        let mut before = Before::new();
        if !std::mem::replace(&mut self.begun, true) {
            before = self.held.within(EVERYWHERE).into_iter().map(|c| (c.cell, c.material)).collect();
            self.held = Cubes::default();
        }
        for by in 0..self.providers.len() {
            for c in self.providers[by].changed() {
                if self.given.iter().any(|(&at, g)| g.by == by && is_in(c.cell, at)) {
                    self.put(c, &mut before);
                }
            }
        }
        self.give(&mut before);
        let now = before.into_iter().map(|(cell, had)| (had, Change { cell, material: self.held.at(cell) }));
        words(now.filter(|(had, c)| *had != c.material).map(|(_, c)| c))
    }

    fn held(&mut self) -> Vec<u32> {
        words(self.held.within(EVERYWHERE))
    }

    /// What is wanted now, in place of all that was before: what was not given yet and is wanted no
    /// more is given no more. The newest heard stands; what several readers want came as one.
    fn wanted(&mut self, said: &[u32]) {
        let Some(state) = world_state::collect(said.to_vec()).state() else { return };
        self.heard = true;
        self.wanted = state.entries.into_iter().filter(|e| e.mark == Mark::Wanted).collect();
        self.wanted.sort_by(|a, b| b.priority.total_cmp(&a.priority));
    }

    fn in_parts(&mut self, asked: bool) {
        self.wanted = if asked { vec![] } else { vec![entry(EVERYWHERE, Mark::Wanted, 0)] };
        self.heard = !asked;
    }

    fn settled(&self) -> bool {
        let never = |w: &Entry| self.unmet.iter().any(|u| u.mark == Mark::CannotEver && (u.lo, u.hi, u.info) == (w.lo, w.hi, w.info));
        self.heard && self.wanted.iter().all(|w| never(w) || w.info == 0 && self.has((w.lo, w.hi)))
    }

    /// Every box given, and of each other wanted that it cannot be given, now or ever.
    fn told(&mut self) -> Vec<u32> {
        let given = self.given.iter().map(|(&at, g)| entry(at, Mark::Given, g.as_of));
        let entries = given.chain(self.unmet.iter().copied()).collect();
        State { serial: self.count, as_of: self.count, entries, ..State::default() }.words()
    }
}

/// The changes of a stored form, and the stored form of changes.
fn changes(words: &[u32]) -> impl Iterator<Item = Change> {
    words.as_chunks::<{ Change::WORDS }>().0.iter().map(|w| Change::read(w))
}

fn words(changes: impl IntoIterator<Item = Change>) -> Vec<u32> {
    let mut words = vec![];
    changes.into_iter().for_each(|c| c.write(&mut words));
    words
}

/// Full cells, found by the cube of [`SIDE`] a side they lie in: those of a box without going over
/// all.
#[derive(Default)]
struct Cubes(BTreeMap<[i32; 3], BTreeMap<[i32; 3], u16>>);

const SIDE: i32 = 16;

/// The cube `cell` lies in.
fn cube(cell: [i32; 3]) -> [i32; 3] {
    cell.map(|c| c.div_euclid(SIDE))
}

impl Cubes {
    /// The material of `cell`, 0 where it is empty.
    fn at(&self, cell: [i32; 3]) -> u16 {
        self.0.get(&cube(cell)).and_then(|c| c.get(&cell)).copied().unwrap_or(0)
    }

    /// Makes the change; gives the material the cell had.
    fn set(&mut self, Change { cell, material }: Change) -> u16 {
        let at = cube(cell);
        let cells = self.0.entry(at).or_default();
        let had = if material == 0 { cells.remove(&cell) } else { cells.insert(cell, material) };
        if cells.is_empty() {
            self.0.remove(&at);
        }
        had.unwrap_or(0)
    }

    /// The full cells of the box `at`.
    fn within(&self, at: Cuboid) -> Vec<Change> {
        let (lo, hi) = at;
        if (0..3).any(|a| lo[a] >= hi[a]) {
            return vec![];
        }
        let (from, to) = (cube(lo), cube(hi.map(|c| c - 1)));
        let inside = |cells: &BTreeMap<[i32; 3], u16>| -> Vec<Change> {
            cells.iter().filter(|c| is_in(*c.0, at)).map(|(&cell, &material)| Change { cell, material }).collect()
        };
        let many = (0..3).fold(1u64, |n, a| n.saturating_mul((i64::from(to[a]) - i64::from(from[a]) + 1) as u64));
        if many > self.0.len() as u64 {
            let past = to.map(|c| c + 1);
            return self.0.iter().filter(|c| is_in(*c.0, (from, past))).flat_map(|c| inside(c.1)).collect();
        }
        let cubes = (from[0]..=to[0]).flat_map(|x| (from[1]..=to[1]).flat_map(move |y| (from[2]..=to[2]).map(move |z| [x, y, z])));
        cubes.filter_map(|c| self.0.get(&c)).flat_map(inside).collect()
    }
}

/// A world's feed as a provider: it has every box, once the world is made. That takes as long as the
/// world is large, so its first value is made on a thread of its own, and what changed meanwhile:
/// once made, it is as of as many values as were asked for, like one that was there at once.
struct OfFeed {
    new: crate::NewFeed,
    settings: Vec<f64>,
    /// How many values were asked for.
    asked: Arc<AtomicU32>,
    making: Option<JoinHandle<Made>>,
    made: Option<Made>,
}

/// A world as of the value `count` of its feed.
struct Made {
    feed: crate::Feed,
    cells: Cubes,
    count: u32,
}

impl Made {
    /// The next value taken in: its changes.
    fn step(&mut self) -> Vec<Change> {
        let changes: Vec<Change> = changes(&(self.feed)()).collect();
        changes.iter().for_each(|c| _ = self.cells.set(*c));
        self.count += 1;
        changes
    }

    /// Goes on to the value `asked` tells, which may rise meanwhile.
    fn reach(&mut self, asked: &AtomicU32) {
        while self.count < asked.load(Relaxed) {
            self.step();
        }
    }
}

impl Provider for OfFeed {
    fn changed(&mut self) -> Vec<Change> {
        self.asked.fetch_add(1, Relaxed);
        if let Some(made) = &mut self.made {
            return made.step();
        }
        let (new, settings, asked) = (self.new, &self.settings, &self.asked);
        let making = self.making.get_or_insert_with(|| {
            let (settings, asked) = (settings.clone(), asked.clone());
            let make = move || {
                let mut made = Made { feed: new(&settings), cells: Cubes::default(), count: 0 };
                made.reach(&asked);
                made
            };
            std::thread::Builder::new().name("a world made".into()).spawn(make).expect("a thread making a world")
        });
        if making.is_finished() {
            // What making it failed by is this one's failure, as where it is made in place.
            let made = self.making.take().expect("just seen").join();
            let mut made = made.unwrap_or_else(|failed| std::panic::resume_unwind(failed));
            made.reach(&self.asked);
            self.made = Some(made);
        }
        // Nothing of it was given yet, so none of its changes are missed.
        vec![]
    }

    fn give(&mut self, asked: &Entry) -> Answer {
        self.made.as_ref().map_or(Answer::NotNow, |m| Answer::Cells(m.cells.within((asked.lo, asked.hi))))
    }
}

/// How a world's changes to the cells are given in parts: by [`Parted`].
pub(super) fn parting() -> Parting {
    Parting {
        ty: std::any::TypeId::of::<geometry::Value>(),
        new: |new, settings, after| {
            let feed = OfFeed { new, settings, asked: Arc::default(), making: None, made: None };
            Box::new(Parted::after(vec![Box::new(feed)], after))
        },
        whole: |count| {
            let entries = vec![entry(EVERYWHERE, Mark::Given, count)];
            State { serial: count, as_of: count, entries, ..State::default() }.words()
        },
    }
}
