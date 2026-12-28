//! A world's changes given in parts: [`Parted`], one source for every world and for a pipeline's
//! own ([`mr_core::asking::Source`]). Of the boxes its readers want it gives each as asked, the ones that matter most first, and
//! says with every value which it gave and which it cannot ([`world_state`]). By readers stating a unit
//! a box is given as any storage gives it ([`Asked::lies`]): where its cells lie in one aligned cube
//! of it, whichever providers have them; of any other it says where the first lie. What the boxes hold it
//! has of its providers, a chain in which each hands on what it lacks: the world's feed, or a
//! pipeline's own (what is in memory, a disk, a generator, a server). What lies in a box is any
//! [`Piece`]: a cell, or what lies over several boxes, which is given once.
//!
//! Nothing waits: a provider gives what it has ready and says *not now* of the rest, which is asked
//! of it again whenever the source is while it is wanted. Time moves with the ticks of the clock
//! alone ([`crate::Clock`]): what is asked between two is given of the world as it stands. A world's own feed, which makes all of its cells
//! before the first is had, makes them on a thread of its own ([`OfFeed`]).
//!
//! A box given stays given, its later changes given as they are made: what the readers hold is at
//! every value what the providers have, in the boxes told as given and nowhere else. One its readers
//! let go ([`Mark::LetGo`]) is forgotten, unless they want it or hold any of it, and what lies in no
//! other is given as gone: what a source and its readers keep is what is wanted, not all that ever was.
//! Of a world made
//! anew by other settings nothing is given yet: it says from which value on what it gave before is no
//! more ([`Mark::LetGo`]), so who asks for a world in pieces asks for all of it again.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, atomic::{AtomicU32, Ordering::Relaxed}};
use std::thread::JoinHandle;

use mr_core::Element;

use super::volume::Change;
use super::world_state::{self, Entry, Mark, State};
use mr_core::asking::{Answers, Request, Source};

use crate::Clock;
use crate::boxes::{Asked, Cuboid, covered, is_in, meet};
use crate::feed::{After, Parting};

/// How many pieces one value gives, but for the box that goes past them: a box is given whole.
const AT_ONCE: usize = 1 << 15;

/// What a world holds that lies somewhere, as a value says it of one: there from now on, or gone.
pub trait Piece: Copy + PartialEq + Send + 'static {
    /// Which it is, whatever becomes of it.
    type Id: Copy + Ord + Send;
    /// Pieces, found by where they lie.
    type Kept: Keeps<Self>;
    /// The words of its stored form.
    const WORDS: usize;
    fn read(words: &[u32]) -> Self;
    fn write(&self, words: &mut Vec<u32>);
    fn id(&self) -> Self::Id;
    /// The box of cells it lies in, of any of which it is part; none: it is gone, or lies nowhere
    /// itself ([`Keeps::beside`]).
    fn lies(&self) -> Option<Cuboid>;
    /// Whether it is gone.
    fn is_gone(&self) -> bool {
        self.lies().is_none()
    }
    /// The piece `id`, gone.
    fn gone(id: Self::Id) -> Self;
}

/// Pieces of a world, each once.
pub trait Keeps<P: Piece>: Default + Send + 'static {
    /// The piece `id` as it is, gone where it holds none.
    fn at(&self, id: P::Id) -> P;
    /// Holds `piece` in the place of what it was, which it gives.
    fn set(&mut self, piece: P) -> P;
    /// The pieces lying in the box `at`, one lying partly in it too.
    fn within(&self, at: Cuboid) -> Vec<P>;
    /// All pieces, also those lying nowhere themselves.
    fn all(&self) -> Vec<P> {
        self.within(EVERYWHERE)
    }
    /// Takes in the changes a world's feed gives, `words` their stored form: the pieces that are, or
    /// lie, otherwise than before, as they are now.
    fn takes(&mut self, words: &[u32]) -> Vec<P> {
        let changes: Vec<P> = read(words).collect();
        changes.iter().for_each(|c| _ = self.set(*c));
        changes
    }
    /// As [`Provider::beside`].
    fn beside(&mut self, _held: &Self) -> Vec<P> {
        vec![]
    }
    /// As [`Provider::first`].
    fn first(&self, _within: Cuboid, _side: i32, _known: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
        None
    }
}

/// What gives what lies in boxes, or hands them on.
pub trait Provider<P: Piece = Change>: Send {
    /// What changed since it was last asked this, once a value, in the boxes it gave: each piece at
    /// most once. It may name others, which count for nothing.
    fn changed(&mut self) -> Vec<P> {
        vec![]
    }
    /// What lies in the box `asked`, of whatever sides, as it is after the changes it gave last.
    /// It answers at once: what takes long it does elsewhere, saying [`Answer::NotNow`] meanwhile.
    fn give(&mut self, asked: &Entry) -> Answer<P>;
    /// What is to be otherwise with its readers beside what lies in the boxes given, once they hold
    /// `held`: what lies nowhere itself and is needed, or no more, for what does.
    fn beside(&mut self, _held: &P::Kept) -> Vec<P> {
        vec![]
    }
    /// Where cells it holds of the box `within` lie, also those a provider before it has: of the
    /// aligned cubes of `side` cells a side the first by (z, y, x) with one of which `known` does not
    /// say that it is known; none where there is none, or it cannot tell: whoever asks then wants the
    /// rest whole.
    fn first(&self, _within: Cuboid, _side: i32, _known: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
        None
    }
}

/// What a provider answers of a box.
pub enum Answer<P = Change> {
    /// What lies in it, all else of the box being empty.
    Has(Vec<P>),
    /// It will have it, and not yet: to be asked again.
    NotNow,
    /// It does not have it: the provider behind it is asked.
    Lacks,
}

/// Gives the boxes its readers want (see the module's documentation); all there is, while they want
/// all.
pub struct Parted<P: Piece = Change> {
    /// Nearest first.
    providers: Vec<Box<dyn Provider<P>>>,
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
    /// The boxes forgotten of which its readers keep something, lying in a box wanted too.
    left: Vec<Cuboid>,
    /// What was forgotten and its next value says gone, as it was.
    let_go: Before<P>,
    /// What of the wanted is not given, each with what is said of it: why, or where its first cells
    /// lie.
    unmet: Vec<(Entry, Entry)>,
    /// What its readers hold.
    held: P::Kept,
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
    /// What its values took away since it was last asked for those one by one: its readers may not
    /// have had that.
    gone: BTreeSet<P::Id>,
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
fn first<P: Piece>(providers: &[Box<dyn Provider<P>>], within: Cuboid, side: i32, known: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
    let all = providers.iter().filter_map(|p| p.first(within, side, known));
    all.min_by_key(|&([x, y, z], _)| [z, y, x])
}

/// The pieces a value touches, each as it was before.
type Before<P> = BTreeMap<<P as Piece>::Id, P>;

impl<P: Piece> Parted<P> {
    /// Of `providers`, each asked for what those before it lack, its values going by `clock`
    /// ([`crate::Feeder::clock`]).
    pub fn of(providers: Vec<Box<dyn Provider<P>>>, clock: Clock) -> Parted<P> {
        Parted::after(providers, After::default(), clock)
    }

    /// It, giving at most `pieces` a value (cells, of a volume), but for the box that goes past them.
    pub fn at_once(self, pieces: usize) -> Parted<P> {
        Parted { at_once: pieces.max(1), ..self }
    }

    fn after(providers: Vec<Box<dyn Provider<P>>>, after: After, clock: Clock) -> Parted<P> {
        let mut held = P::Kept::default();
        read::<P>(&after.held).for_each(|c| _ = held.set(c));
        let wanted = vec![entry(EVERYWHERE, Mark::Wanted, 0)];
        let (given, unmet, gone, said) = (BTreeMap::new(), vec![], BTreeSet::new(), vec![]);
        let (count, at_once, at, world, request) = (after.count, AT_ONCE, 0, None, None);
        Parted { providers, at_once, count, wanted, asked: Asked::default(), ahead: None, given, left: vec![], let_go: Before::new(), unmet, held, heard: true, begun: false, since: None, clock, at, world, less: false, request, gone, said, answered: false }
    }

    /// A world's feed made by `new`, at the settings of `clock`'s world.
    pub(super) fn of_world(new: crate::NewFeed, after: After, clock: Clock) -> Parted<P> {
        let set = clock.settings();
        let feed = OfFeed { new, settings: set.values, asked: Arc::default(), making: None, made: None };
        Parted { world: Some((new, set.times)), at: set.since, ..Parted::after(vec![Box::new(feed)], after, clock) }
    }

    /// Its readers hold `piece` as it is here from this value on.
    fn put(&mut self, piece: P, before: &mut Before<P>) {
        let had = self.held.set(piece);
        before.entry(piece.id()).or_insert(had);
    }

    /// The box `at` holds `pieces` and nothing else, given by provider `by`.
    fn take(&mut self, at: Cuboid, by: usize, pieces: Vec<P>, before: &mut Before<P>) {
        let now: BTreeMap<_, _> = pieces.into_iter().filter(|p| lies_in(p, &at)).map(|p| (p.id(), p)).collect();
        for gone in self.held.within(at).into_iter().map(|p| p.id()).filter(|id| !now.contains_key(id)) {
            self.put(P::gone(gone), before);
        }
        now.into_values().for_each(|p| self.put(p, before));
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
    fn give(&mut self, before: &mut Before<P>) {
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
                    Some((by, Answer::Has(pieces))) => {
                        room = room.saturating_sub(pieces.len());
                        self.take(at, by, pieces, before);
                    }
                    Some(_) => self.unmet.push(unmet(Mark::NotNow)),
                    None => self.unmet.push(unmet(Mark::CannotEver)),
                }
            }
            self.wanted.push(asked);
        }
    }

    /// Whether `piece` lies in a box provider `by` gave.
    fn is_given(&self, by: usize, piece: &P) -> bool {
        self.given.iter().any(|(at, g)| g.by == by && lies_in(piece, at))
    }

    /// Forgets the boxes given that its readers let go, want no longer whole and hold nothing of; what
    /// lies in none left its next value says gone. Wanted again, they are given again. What lies in a
    /// box wanted, not given yet, its readers keep: it is forgotten once that box is not wanted either.
    fn forget(&mut self) {
        let Asked { wanted, held, let_go, may_hold, .. } = &self.asked;
        let stays = |at: &Cuboid| covered(*at, wanted) || held.iter().chain(may_hold).any(|b| meet(b, at));
        let gone: Vec<Cuboid> = self.given.keys().copied().filter(|at| covered(*at, let_go) && !stays(at)).collect();
        gone.iter().for_each(|at| _ = self.given.remove(at));
        self.left.extend(gone);
        let wanted = wanted.clone();
        self.leave(&wanted);
    }

    /// What lies in the boxes forgotten and in none given its next value says gone, but for what lies
    /// in one of `kept`, which its readers keep as it was.
    fn leave(&mut self, kept: &[Cuboid]) {
        for at in std::mem::take(&mut self.left) {
            let mut stays = false;
            for piece in self.held.within(at) {
                if self.given.keys().any(|b| lies_in(&piece, b)) {
                    continue;
                } else if kept.iter().any(|b| lies_in(&piece, b)) {
                    stays = true;
                } else {
                    let had = self.held.set(P::gone(piece.id()));
                    self.let_go.entry(piece.id()).or_insert(had);
                }
            }
            self.left.extend(stays.then_some(at));
        }
    }
}

impl<P: Piece> Parted<P> {
    /// Its next value: what its providers changed with the clock's tick (`tick`; without, no time
    /// moves) in the boxes given, and what is wanted, ready and not given yet. Of a world whose
    /// settings were set since the last, the first of the world they make, which takes away what
    /// its readers hold of the one before; what they want stands.
    pub(super) fn next(&mut self, tick: bool) -> Vec<u32> {
        if let Some((new, _)) = self.world.filter(|w| tick && w.1 != self.clock.settings().times) {
            let after = After { held: words(self.held.all()), count: self.count };
            let (wanted, asked, gone, let_go) = (std::mem::take(&mut self.wanted), std::mem::take(&mut self.asked), std::mem::take(&mut self.gone), std::mem::take(&mut self.let_go));
            let (heard, less, request, at, answered) = (self.heard, self.less, self.request, self.at, self.answered);
            let since = Some(self.count.wrapping_add(1));
            *self = Parted { wanted, asked, gone, let_go, heard, less, request, since, at, answered, at_once: self.at_once, ..Parted::of_world(new, after, self.clock.clone()) };
        }
        let mut before = std::mem::take(&mut self.let_go);
        if !std::mem::replace(&mut self.begun, true) {
            before.extend(self.held.all().into_iter().map(|p| (p.id(), p)));
            self.held = P::Kept::default();
        }
        if tick {
            (self.at, self.count) = (self.at.wrapping_add(1), self.count.wrapping_add(1));
            for by in 0..self.providers.len() {
                for piece in self.providers[by].changed() {
                    if self.is_given(by, &piece) {
                        self.put(piece, &mut before);
                    } else if self.is_given(by, &self.held.at(piece.id())) {
                        // Gone, or gone to where nothing was given.
                        self.put(P::gone(piece.id()), &mut before);
                    }
                }
            }
        }
        self.give(&mut before);
        for by in 0..self.providers.len() {
            self.providers[by].beside(&self.held).into_iter().for_each(|p| self.put(p, &mut before));
        }
        self.ahead = self.look_ahead();
        let now = before.into_iter().map(|(id, had)| (had, self.held.at(id)));
        let now: Vec<P> = now.filter(|(had, p)| had != p).map(|(_, p)| p).collect();
        self.gone.extend(now.iter().filter(|p| p.is_gone()).map(P::id));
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
        self.asked = Asked::stated(Some(&state.value()));
        self.forget();
        self.wanted.sort_by(|a, b| b.priority.total_cmp(&a.priority));
    }

    /// Whether from its next value on its readers say what they want (`asked`; until they do, none
    /// of it is known) or want all, as at first.
    pub(super) fn in_parts(&mut self, asked: bool) {
        self.wanted = if asked { vec![] } else { vec![entry(EVERYWHERE, Mark::Wanted, 0)] };
        (self.heard, self.asked) = (!asked, Asked::default());
    }

    /// Its readers say `wants` from now on (none: they want all; empty: nothing said yet).
    fn hears(&mut self, wants: Option<&[u32]>) {
        let less = wants.is_some_and(|w| !w.is_empty());
        if !less || !self.less {
            self.in_parts(wants.is_some());
        }
        self.less = less;
        if let Some(said) = wants.filter(|_| less) {
            self.wanted(said);
        }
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

impl<P: Piece> Source for Parted<P> {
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
        // Readers that hold nothing any more keep nothing: what lies in no box given is as it was.
        if wanted.anew {
            self.leave(&[]);
        }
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
            // What was forgotten and not said yet is so said too.
            self.gone.extend(std::mem::take(&mut self.let_go).into_keys());
            let now = if first { values.remove(0) } else {
                let gone = self.gone.iter().map(|&id| self.held.at(id)).filter(P::is_gone);
                words(gone.chain(self.held.all()))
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

/// Whether `piece` is there and lies in the box `at`.
fn lies_in<P: Piece>(piece: &P, at: &Cuboid) -> bool {
    piece.lies().is_some_and(|lies| meet(&lies, at))
}

/// The pieces of a stored form, and the stored form of pieces.
pub(super) fn read<P: Piece>(words: &[u32]) -> impl Iterator<Item = P> {
    words.chunks_exact(P::WORDS).map(P::read)
}

pub(super) fn words<P: Piece>(pieces: impl IntoIterator<Item = P>) -> Vec<u32> {
    let mut words = vec![];
    pieces.into_iter().for_each(|p| p.write(&mut words));
    words
}

impl Piece for Change {
    type Id = [i32; 3];
    type Kept = Cubes;
    const WORDS: usize = <Change as Element>::WORDS;
    fn read(words: &[u32]) -> Change {
        Element::read(words)
    }
    fn write(&self, words: &mut Vec<u32>) {
        Element::write(self, words);
    }
    fn id(&self) -> [i32; 3] {
        self.cell
    }
    fn lies(&self) -> Option<Cuboid> {
        (self.material != 0).then(|| (self.cell, self.cell.map(|c| c.saturating_add(1))))
    }
    fn gone(cell: [i32; 3]) -> Change {
        Change { cell, material: 0 }
    }
}

/// What stands at the aligned cubes `from` to `to`, that among them, by their places.
pub(super) fn among<T>(all: &BTreeMap<[i32; 3], T>, from: [i32; 3], to: [i32; 3]) -> Vec<&T> {
    let many = (0..3).fold(1u64, |n, a| n.saturating_mul((i64::from(to[a]) - i64::from(from[a]) + 1).max(0) as u64));
    if many > all.len() as u64 {
        let of = |at: &[i32; 3]| (0..3).all(|a| (from[a]..=to[a]).contains(&at[a]));
        return all.iter().filter(|c| of(c.0)).map(|c| c.1).collect();
    }
    let cubes = (from[0]..=to[0]).flat_map(|x| (from[1]..=to[1]).flat_map(move |y| (from[2]..=to[2]).map(move |z| [x, y, z])));
    cubes.filter_map(|c| all.get(&c)).collect()
}

/// Full cells, found by the cube of [`SIDE`] a side they lie in: those of a box without going over
/// all.
#[derive(Default)]
pub struct Cubes(BTreeMap<[i32; 3], BTreeMap<[i32; 3], u16>>);

const SIDE: i32 = 16;

/// The cube `cell` lies in.
fn cube(cell: [i32; 3]) -> [i32; 3] {
    cell.map(|c| c.div_euclid(SIDE))
}

impl Keeps<Change> for Cubes {
    fn at(&self, cell: [i32; 3]) -> Change {
        Change { cell, material: self.0.get(&cube(cell)).and_then(|c| c.get(&cell)).copied().unwrap_or(0) }
    }

    fn set(&mut self, Change { cell, material }: Change) -> Change {
        let at = cube(cell);
        let cells = self.0.entry(at).or_default();
        let had = if material == 0 { cells.remove(&cell) } else { cells.insert(cell, material) };
        if cells.is_empty() {
            self.0.remove(&at);
        }
        Change { cell, material: had.unwrap_or(0) }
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
                let left = cells.keys().filter(|&&c| is_in(c, &within)).map(|&c| (of(c), c)).filter(|(at, c)| first.is_none_or(|f| *at < f) && !known(one(*c, 1)));
                first = left.map(|c| c.0).min().or(first);
            }
        }
        first.map(|[z, y, x]| one([x, y, z].map(|c| c.saturating_mul(side)), side))
    }

    fn within(&self, at: Cuboid) -> Vec<Change> {
        let (lo, hi) = at;
        if (0..3).any(|a| lo[a] >= hi[a]) {
            return vec![];
        }
        let cubes = among(&self.0, cube(lo), cube(hi.map(|c| c - 1)));
        let cells = cubes.into_iter().flatten().filter(|c| is_in(*c.0, &at));
        cells.map(|(&cell, &material)| Change { cell, material }).collect()
    }
}

/// A world's feed as a provider: it has every box, once the world is made. That takes as long as the
/// world is large, so its first value is made on a thread of its own, and what changed meanwhile:
/// once made, it is as of as many values as were asked for, like one that was there at once.
struct OfFeed<P: Piece> {
    new: crate::NewFeed,
    settings: Vec<f64>,
    /// How many values were asked for.
    asked: Arc<AtomicU32>,
    making: Option<JoinHandle<Made<P>>>,
    made: Option<Made<P>>,
}

/// A world as of the value `count` of its feed.
struct Made<P: Piece> {
    feed: crate::Feed,
    holds: P::Kept,
    count: u32,
}

impl<P: Piece> Made<P> {
    /// The next value taken in: its changes.
    fn step(&mut self) -> Vec<P> {
        let changes = (self.feed)();
        self.count += 1;
        self.holds.takes(&changes)
    }

    /// Goes on to the value `asked` tells, which may rise meanwhile.
    fn reach(&mut self, asked: &AtomicU32) {
        while self.count < asked.load(Relaxed) {
            self.step();
        }
    }
}

impl<P: Piece> Provider<P> for OfFeed<P> {
    fn changed(&mut self) -> Vec<P> {
        self.asked.fetch_add(1, Relaxed);
        if let Some(made) = &mut self.made {
            return made.step();
        }
        let (new, settings, asked) = (self.new, &self.settings, &self.asked);
        let making = self.making.get_or_insert_with(|| {
            let (settings, asked) = (settings.clone(), asked.clone());
            let make = move || {
                let mut made = Made { feed: new(&settings), holds: P::Kept::default(), count: 0 };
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

    fn give(&mut self, asked: &Entry) -> Answer<P> {
        // Asked between two values too: the world may be made by now.
        self.take_made();
        self.made.as_ref().map_or(Answer::NotNow, |m| Answer::Has(m.holds.within((asked.lo, asked.hi))))
    }

    fn beside(&mut self, held: &P::Kept) -> Vec<P> {
        self.made.as_mut().map_or(vec![], |m| m.holds.beside(held))
    }

    fn first(&self, within: Cuboid, side: i32, known: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
        self.made.as_ref()?.holds.first(within, side, known)
    }
}

impl<P: Piece> OfFeed<P> {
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

impl<P: Piece> Provider<P> for Made<P> {
    fn changed(&mut self) -> Vec<P> {
        self.step()
    }
    fn give(&mut self, asked: &Entry) -> Answer<P> {
        Answer::Has(self.holds.within((asked.lo, asked.hi)))
    }
    fn beside(&mut self, held: &P::Kept) -> Vec<P> {
        self.holds.beside(held)
    }
    fn first(&self, within: Cuboid, side: i32, known: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
        self.holds.first(within, side, known)
    }
}

/// What makes a world's feed, from its first value on.
pub type Begins = Box<dyn Fn() -> crate::Feed + Send>;

/// What of a world lies in space, given by a node inside a pipeline as its readers ask over the edge:
/// value by value, all of it while none says what it wants, else by [`Parted`] what the boxes wanted
/// hold and its readers have not.
pub struct Living<P: Piece = Change> {
    begins: Begins,
    join: mr_core::ChangesJoin,
    /// How many values of its feed were given.
    count: u32,
    /// What its readers said last (none: nobody says anything).
    said: Option<Vec<u32>>,
    given: Option<Way<P>>,
}

/// How a world is given.
enum Way<P: Piece> {
    Whole(crate::Feed),
    Parted(Box<Parted<P>>),
}

impl<P: Piece> Living<P> {
    /// The world whose feed `begins` makes, its values of the type of `port`.
    pub fn of(begins: Begins, port: fn(mr_core::PortRole) -> mr_core::Port) -> Living<P> {
        let join = port(mr_core::PortRole::UNNAMED).changes.expect("a type of changes");
        Living { begins, join, count: 0, said: None, given: None }
    }

    /// `values`, made one after another, as one.
    fn joined(&self, mut values: Vec<Vec<u32>>) -> Vec<u32> {
        if values.len() == 1 {
            return values.remove(0);
        }
        let mut one = vec![];
        (self.join)(&values.iter().map(Vec::as_slice).collect::<Vec<_>>(), &mut one);
        one
    }

    /// What its readers are to have beside what they hold, by `asked`, what they say, at the value
    /// `at` of its feed (from 1, never falling).
    pub fn give(&mut self, asked: Option<&world_state::Value>, at: u32) -> Vec<u32> {
        // Where nothing new is said the last wish stands; before the first, that nothing is said
        // yet is a wish too.
        let said = asked.map(|a| a.state().map(|s| s.words()).or_else(|| self.said.clone()).unwrap_or_default());
        if said.is_some() && !matches!(self.given, Some(Way::Parted(_))) {
            let held = if self.count > 0 { self.all() } else { vec![] };
            let mut made = Made::<P> { feed: (self.begins)(), holds: P::Kept::default(), count: 0 };
            (0..self.count).for_each(|_| _ = made.step());
            let parted = Parted::after(vec![Box::new(made)], After { held, count: self.count }, Clock::default());
            // Nobody asks again for what one value leaves out.
            self.given = Some(Way::Parted(Box::new(parted.at_once(usize::MAX))));
            self.said = None;
        }
        let begins = &self.begins;
        let steps = at.saturating_sub(self.count);
        self.count += steps;
        let values = match self.given.get_or_insert_with(|| Way::Whole(begins())) {
            Way::Whole(feed) => (0..steps).map(|_| feed()).collect(),
            Way::Parted(parted) => {
                if self.said != said {
                    parted.hears(said.as_deref());
                }
                let values: Vec<_> = if steps == 0 { vec![parted.next(false)] } else { (0..steps).map(|_| parted.next(true)).collect() };
                parted.gone.clear();
                values
            }
        };
        self.said = said;
        self.joined(values)
    }

    /// All its readers hold, as changes from nothing.
    pub fn all(&self) -> Vec<u32> {
        match &self.given {
            Some(Way::Parted(parted)) => words(parted.held.all()),
            _ => {
                let mut feed = (self.begins)();
                self.joined((0..self.count).map(|_| feed()).collect())
            }
        }
    }

    /// What is said of what they hold: nothing where they say nothing.
    pub fn told(&self) -> world_state::Value {
        match &self.given {
            Some(Way::Parted(parted)) if self.said.is_some() => world_state::collect(parted.told()),
            _ => world_state::Value::default(),
        }
    }
}

/// How a world's changes of type `V`, each a piece `P`, are given in parts: by [`Parted`].
pub(super) fn parting<P: Piece, V: 'static>() -> Parting {
    Parting {
        ty: std::any::TypeId::of::<V>(),
        new: |new, clock| Box::new(Parted::<P>::of_world(new, After::default(), clock)),
        whole: |count| {
            let entries = vec![entry(EVERYWHERE, Mark::Given, count)];
            State { serial: count, as_of: count, entries, ..State::default() }.words()
        },
    }
}
