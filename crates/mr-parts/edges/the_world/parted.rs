//! A world's changes given in parts: [`Parted`], one source for every world and for a program's
//! own ([`mr_core::asking::Source`]). Of the boxes its readers want it gives each as asked, the ones that matter most first, and
//! says with every value which it gave and which it cannot ([`world_state`]). By readers stating a unit
//! a box is given as any storage gives it ([`Asked::lies`]): where its cells lie in one aligned cube
//! of it, whichever providers have them; of any other it says where the first lie. What the boxes hold it
//! has of its providers, a chain in which each hands on what it lacks: the world's feed, or a
//! program's own (what is in memory, a disk, a generator, a server).
//!
//! Nothing waits: a provider gives what it has ready and says *not now* of the rest, which is asked
//! of it again whenever the source is while it is wanted. Time moves with the ticks of the clock
//! alone ([`crate::Clock`]): what is asked between two is given of the world as it stands. A world's own feed, which makes all of its cells
//! before the first is had, makes them on a thread of its own ([`OfFeed`]).
//!
//! A box given stays given, its later changes given as they are made: what the readers hold is at
//! every value what the providers have, in the boxes told as given and nowhere else. Of a world made
//! anew by other settings nothing is given yet: it says from which value on what it gave before is no
//! more ([`Mark::LetGo`]), so who asks for a world in pieces asks for all of it again.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, atomic::{AtomicU32, Ordering::Relaxed}};
use std::thread::JoinHandle;

use mr_core::Element;

use super::geometry::{self, Change};
use super::world_state::{self, Cuboid, Entry, Mark, State};
use mr_core::asking::{Answers, Request, Source};

use crate::Clock;
use crate::edges::voxel_volume::kept::{Asked, Changes};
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
    /// Where cells it holds of the box `within` lie, also those a provider before it has: of the
    /// aligned cubes of `side` cells a side the first by (z, y, x) with one of which `known` does not
    /// say that it is known; none where there is none, or it cannot tell: whoever asks then wants the
    /// rest whole.
    fn first(&self, _within: Cuboid, _side: i32, _known: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
        None
    }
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
    /// All its readers said with that, as every storage is asked.
    asked: Asked,
    /// The box the next cells lie in, where its readers go through it in pieces.
    ahead: Option<Cuboid>,
    /// The boxes given, none within another.
    given: BTreeMap<Cuboid, Given>,
    /// What of the wanted is not given, each with what is said of it: why, or where its first cells
    /// lie.
    unmet: Vec<(Entry, Entry)>,
    /// What its readers hold.
    held: Cubes,
    /// What its readers want is known: they said it, or want all.
    heard: bool,
    /// Its first value was given: before it, what they hold is of what was before.
    begun: bool,
    /// The value that began the world it gives, in place of one given before it; none: the first.
    since: Option<u32>,
    /// The clock its values go by, and the ticks they are made up to.
    clock: Clock,
    at: u32,
    /// Of a world: what makes its feed, and how often its settings were set as this one was made.
    world: Option<(crate::NewFeed, u32)>,
    /// Its readers say what they want, as it was last asked, and the number of that request.
    less: bool,
    request: Option<u32>,
    /// The cells its values emptied since it was last asked for those one by one: its readers may not
    /// have had that.
    gone: BTreeSet<[i32; 3]>,
    /// What it said with the last value it gave; whether it gave any.
    said: Vec<u32>,
    answered: bool,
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

/// The first by (z, y, x) of the cubes `providers` say their cells lie in ([`Provider::first`]).
fn first(providers: &[Box<dyn Provider>], within: Cuboid, side: i32, known: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
    let all = providers.iter().filter_map(|p| p.first(within, side, known));
    all.min_by_key(|&([x, y, z], _)| [z, y, x])
}

fn is_in(cell: [i32; 3], (lo, hi): Cuboid) -> bool {
    (0..3).all(|a| (lo[a]..hi[a]).contains(&cell[a]))
}

/// The cells a value touches, each with the material it had before.
type Before = BTreeMap<[i32; 3], u16>;

impl Parted {
    /// Of `providers`, each asked for what those before it lack, its values going by `clock`
    /// ([`crate::Feeder::clock`]).
    pub fn of(providers: Vec<Box<dyn Provider>>, clock: Clock) -> Parted {
        Parted::after(providers, After::default(), clock)
    }

    /// It, giving at most `cells` cells a value, but for the box that goes past them.
    pub fn at_once(self, cells: usize) -> Parted {
        Parted { at_once: cells.max(1), ..self }
    }

    fn after(providers: Vec<Box<dyn Provider>>, after: After, clock: Clock) -> Parted {
        let mut held = Cubes::default();
        changes(&after.held).for_each(|c| _ = held.set(c));
        let wanted = vec![entry(EVERYWHERE, Mark::Wanted, 0)];
        let (given, unmet, gone, said) = (BTreeMap::new(), vec![], BTreeSet::new(), vec![]);
        let (count, at_once, at, world, request) = (after.count, AT_ONCE, 0, None, None);
        Parted { providers, at_once, count, wanted, asked: Asked::default(), ahead: None, given, unmet, held, heard: true, begun: false, since: None, clock, at, world, less: false, request, gone, said, answered: false }
    }

    /// A world's feed made by `new`, at the settings of `clock`'s world.
    fn of_world(new: crate::NewFeed, after: After, clock: Clock) -> Parted {
        let set = clock.settings();
        let feed = OfFeed { new, settings: set.values, asked: Arc::default(), making: None, made: None };
        Parted { world: Some((new, set.times)), at: set.since, ..Parted::after(vec![Box::new(feed)], after, clock) }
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
            let unmet = |mark| (asked, Entry { mark, as_of: self.count, ..asked });
            // Of a box the changes tell its cells, no information apart.
            if asked.info != 0 {
                self.unmet.push(unmet(Mark::CannotEver));
            } else if room == 0 && !self.has(at) {
                self.unmet.push(unmet(Mark::NotNow));
            } else if self.has(at) {
                // Given before, its changes since with them.
            } else if let Some(cube) = self.asked.lies(at, |b, known| first(&self.providers, b, self.asked.side(), known)) {
                self.unmet.push((asked, entry(cube, Mark::Held, self.count)));
            } else {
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

impl Parted {
    /// Its next value: what its providers changed with the clock's tick (`tick`; without, no time
    /// moves) in the boxes given, and what is wanted, ready and not given yet. Of a world whose
    /// settings were set since the last, the first of the world they make, which takes away what
    /// its readers hold of the one before; what they want stands.
    pub(super) fn next(&mut self, tick: bool) -> Vec<u32> {
        if let Some((new, _)) = self.world.filter(|w| tick && w.1 != self.clock.settings().times) {
            let after = After { held: words(self.held.within(EVERYWHERE)), count: self.count };
            let (wanted, asked, gone) = (std::mem::take(&mut self.wanted), std::mem::take(&mut self.asked), std::mem::take(&mut self.gone));
            let (heard, less, request, at, answered) = (self.heard, self.less, self.request, self.at, self.answered);
            let since = Some(self.count.wrapping_add(1));
            *self = Parted { wanted, asked, gone, heard, less, request, since, at, answered, at_once: self.at_once, ..Parted::of_world(new, after, self.clock.clone()) };
        }
        let mut before = Before::new();
        if !std::mem::replace(&mut self.begun, true) {
            before = self.held.within(EVERYWHERE).into_iter().map(|c| (c.cell, c.material)).collect();
            self.held = Cubes::default();
        }
        if tick {
            (self.at, self.count) = (self.at.wrapping_add(1), self.count.wrapping_add(1));
            for by in 0..self.providers.len() {
                for c in self.providers[by].changed() {
                    if self.given.iter().any(|(&at, g)| g.by == by && is_in(c.cell, at)) {
                        self.put(c, &mut before);
                    }
                }
            }
        }
        self.give(&mut before);
        self.ahead = self.look_ahead();
        let now = before.into_iter().map(|(cell, had)| (had, Change { cell, material: self.held.at(cell) }));
        let now: Vec<Change> = now.filter(|(had, c)| *had != c.material).map(|(_, c)| c).collect();
        self.gone.extend(now.iter().filter(|c| c.material == 0).map(|c| c.cell));
        words(now)
    }

    /// The first box by (z, y, x) of the unit its readers state with cells they said nothing of.
    fn look_ahead(&self) -> Option<Cuboid> {
        let side = self.asked.unit?;
        self.asked.next(|b, known| first(&self.providers, b, side, known))
    }

    /// What is wanted now, in place of all that was before: what was not given yet and is wanted no
    /// more is given no more. The newest heard stands; what several readers want came as one.
    pub(super) fn wanted(&mut self, said: &[u32]) {
        let Some(mut state) = world_state::collect(said.to_vec()).state() else { return };
        self.heard = true;
        self.wanted = state.entries.iter().filter(|e| e.mark == Mark::Wanted).copied().collect();
        // Of the cells: what is said of other information says nothing of them.
        state.entries.retain(|e| e.info == 0);
        self.asked = <geometry::Value as Changes>::asked(Some(&state.value()));
        self.wanted.sort_by(|a, b| b.priority.total_cmp(&a.priority));
    }

    /// Whether from its next value on its readers say what they want (`asked`; until they do, none
    /// of it is known) or want all, as at first.
    pub(super) fn in_parts(&mut self, asked: bool) {
        self.wanted = if asked { vec![] } else { vec![entry(EVERYWHERE, Mark::Wanted, 0)] };
        (self.heard, self.asked) = (!asked, Asked::default());
    }

    /// Every box given, of each other wanted that it cannot be given, now or ever, or where its first
    /// cells lie, where the next cells lie, and since when what was given of the world before is no
    /// more.
    pub(super) fn told(&self) -> Vec<u32> {
        let given = self.given.iter().map(|(&at, g)| entry(at, Mark::Given, g.as_of));
        let ahead = self.ahead.map(|at| entry(at, Mark::Held, self.count));
        let before = self.since.map(|since| entry(EVERYWHERE, Mark::LetGo, since));
        let entries = given.chain(self.unmet.iter().map(|u| u.1)).chain(ahead).chain(before).collect();
        State { serial: self.count, as_of: self.count, entries, ..State::default() }.words()
    }

    /// Gives `value`, saying what is so of the boxes with it.
    fn answer(&mut self, value: Vec<u32>, to: &mut Answers) {
        (self.said, self.answered) = (self.told(), true);
        to.give(value, self.said.clone());
    }
}

impl Source for Parted {
    /// A value for each tick of the clock since it was last asked; between two, what is wanted,
    /// ready and not given yet, of the world as it stands, and nothing where that is nothing new.
    /// Its first answer, and the one for readers that hold nothing any more, is all they are to
    /// hold now. Before the first tick there is no world to give of.
    fn asked(&mut self, wanted: &Request, to: &mut Answers) {
        let less = wanted.wants.is_some();
        if less != self.less {
            self.less = less;
            self.in_parts(less);
        }
        // A newer request stands in the place of the older, one in which nothing is said yet too: what
        // was wanted before is no more.
        if self.request != Some(wanted.number) {
            match wanted.wants.as_deref() {
                Some([]) => self.in_parts(true),
                Some(said) => self.wanted(said),
                None => {}
            }
        }
        self.request = Some(wanted.number);
        let ticks = self.clock.ticks();
        let whole = !self.answered || wanted.anew;
        let mut values = vec![];
        // Asked for the next values, its readers took those before.
        if self.at != ticks && !whole {
            self.gone.clear();
        }
        while self.at != ticks {
            values.push(self.next(true));
        }
        if self.at == 0 {
            return;
        }
        if whole {
            // The one value made is all there is, the first; else all held, and before it what went
            // that a reader who heard the rest may not know of.
            let first = values.len() == 1 && !self.answered;
            let now = if first { values.remove(0) } else {
                let gone = self.gone.iter().filter(|&&cell| self.held.at(cell) == 0).map(|&cell| Change { cell, material: 0 });
                words(gone.chain(self.held.within(EVERYWHERE)))
            };
            return self.answer(now, to);
        }
        if values.is_empty() {
            let loaded = self.next(false);
            if !loaded.is_empty() || self.told() != self.said {
                self.answer(loaded, to);
            }
        }
        values.into_iter().for_each(|v| self.answer(v, to));
    }

    /// A box of which it said where the first cells lie is not on its way: its readers are to want less.
    fn settled(&self) -> bool {
        let done = |w: &Entry| self.unmet.iter().any(|(u, said)| said.mark != Mark::NotNow && (u.lo, u.hi, u.info) == (w.lo, w.hi, w.info));
        self.heard && self.wanted.iter().all(|w| done(w) || w.info == 0 && self.has((w.lo, w.hi)))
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

    /// The aligned cube of `side` cells a side, the first by (z, y, x), with a full cell of the box
    /// `within` that is not `known`.
    fn first(&self, within: Cuboid, side: i32, known: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
        let of = |[x, y, z]: [i32; 3]| [z, y, x].map(|c| c.div_euclid(side));
        let one = |c: [i32; 3], side: i32| (c, c.map(|v| v.saturating_add(side)));
        let mut first: Option<[i32; 3]> = None;
        for (at, cells) in &self.0 {
            let lo = at.map(|c| c * SIDE);
            // No cell of a cube is of one before that of its lowest.
            let apart = (0..3).any(|a| lo[a].saturating_add(SIDE) <= within.0[a] || within.1[a] <= lo[a]);
            if !apart && first.is_none_or(|f| of(lo) < f) && !known(one(lo, SIDE)) {
                let left = cells.keys().filter(|&&c| is_in(c, within)).map(|&c| (of(c), c)).filter(|(at, c)| first.is_none_or(|f| *at < f) && !known(one(*c, 1)));
                first = left.map(|c| c.0).min().or(first);
            }
        }
        first.map(|[z, y, x]| one([x, y, z].map(|c| c.saturating_mul(side)), side))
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
        let _ = making;
        self.take_made();
        // Nothing of it was given yet, so none of its changes are missed.
        vec![]
    }

    fn give(&mut self, asked: &Entry) -> Answer {
        // Asked between two values too: the world may be made by now.
        self.take_made();
        self.made.as_ref().map_or(Answer::NotNow, |m| Answer::Cells(m.cells.within((asked.lo, asked.hi))))
    }

    fn first(&self, within: Cuboid, side: i32, known: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
        self.made.as_ref()?.cells.first(within, side, known)
    }
}

impl OfFeed {
    /// Takes the world from the thread making it, once that is done, as of the value asked for
    /// last.
    fn take_made(&mut self) {
        if self.making.as_ref().is_some_and(JoinHandle::is_finished) {
            // What making it failed by is this one's failure, as where it is made in place.
            let made = self.making.take().expect("just seen").join();
            let mut made = made.unwrap_or_else(|failed| std::panic::resume_unwind(failed));
            made.reach(&self.asked);
            self.made = Some(made);
        }
    }
}

/// How a world's changes to the cells are given in parts: by [`Parted`].
pub(super) fn parting() -> Parting {
    Parting {
        ty: std::any::TypeId::of::<geometry::Value>(),
        new: |new, clock| Box::new(Parted::of_world(new, After::default(), clock)),
        whole: |count| {
            let entries = vec![entry(EVERYWHERE, Mark::Given, count)];
            State { serial: count, as_of: count, entries, ..State::default() }.words()
        },
    }
}
