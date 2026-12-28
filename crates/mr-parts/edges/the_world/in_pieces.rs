//! A strategy asking for a world's edge in pieces ([`InPieces`]): so a large world is saved, or a
//! storage filled, though one call may give only so much of it.
//!
//! It goes through a box along aligned cubes of `piece` cells a side, by (z, y, x). What it asks for
//! next reaches from the last piece to the cube the source said its next cells lie in: so empty
//! space costs no run, and a cell come there since is of what is asked for. All it was given it
//! says it holds, so every change to that goes on coming, one made while a piece is on its way too;
//! of a box gone through in this order that is at most three boxes, however many pieces it was.
//! Where the source says nothing of next cells, all that is left is asked for at once: there is
//! nothing more, or a source that cannot tell gives the rest whole. Of a box whose cells lie in more
//! than one cube, since more came meanwhile, a storage says where the first lie in place of giving
//! it: then no more is asked for than up to there. Where the source says that what it gave is no more,
//! its world being another, nothing is held and all is gone through from the start.
//!
//! Who asks may hold cells from before, wanted by another strategy or passed over as less was asked
//! for: these are not held in this sense until they were given, and until then each that is cleared
//! is asked to be told, wherever it lies; the piece says of all others what they are.
use crate::boxes::Cuboid;
use super::strategy::{EVERYWHERE, In, Strategy, by_what_matters};
use super::world_state::{self, Entry, Hints, Mark, State};
use mr_core::{KnobDecl, Knobs, Port, Spacing};

/// The knob `piece`'s default: the largest power of two at which every storage, wherever its state
/// is, gave a piece full of cells within a frame of a 60th of a second; at twice it the slowest took
/// two.
const PIECE: f64 = 16.0;

/// The knob `piece`.
const SIDE: &str = "piece";

/// Asks for the boxes the heuristic names, that which matters most first, or for everything where
/// none is bound, a piece after another; and for every change since to what it was given.
#[derive(Default)]
pub struct InPieces {
    /// The boxes gone through, or as far as they were, none within another.
    done: Vec<Cuboid>,
    now: Option<Going>,
    /// The side of the pieces last asked for, stated on when all is given: another asker of the same
    /// source is given pieces only where all state one unit.
    side: Option<u32>,
    /// The value since which, as the source said last, what it gave before is no more.
    since: Option<u32>,
}

/// An aligned cube by its place in cubes, z first: the order they are asked for in.
type Cube = [i64; 3];

/// A box being gone through.
struct Going {
    of: Entry,
    side: i64,
    /// The last cube given, or passed over as holding no cell; none yet.
    past: Option<Cube>,
    /// The last cube asked for.
    at: Cube,
    /// What is asked for and not given yet, and what of the box was given before.
    wanted: Vec<Cuboid>,
    held: Vec<Cuboid>,
}

/// The cube `cell` lies in.
fn cube([x, y, z]: [i32; 3], side: i64) -> Cube {
    [z, y, x].map(|v| i64::from(v).div_euclid(side))
}

/// Before every cube there is, and past every one.
const FIRST: i64 = i64::MIN;
const LAST: i64 = i64::MAX;

impl Going {
    fn new(of: Entry, side: i64) -> Going {
        let at = cube(of.lo, side);
        let mut going = Going { of, side, past: None, at, wanted: vec![], held: vec![] };
        going.wanted = going.up_to(at);
        going
    }

    /// What of its box lies in the cubes from the first to before the last of each of `ranges`,
    /// those of z first; where that is anything.
    fn part(&self, ranges: [(i64, i64); 3]) -> Option<Cuboid> {
        let [z, y, x] = ranges;
        let of = |a: usize, at: i64| at.saturating_mul(self.side).clamp(self.of.lo[a].into(), self.of.hi[a].into()) as i32;
        let (lo, hi) = ([of(0, x.0), of(1, y.0), of(2, z.0)], [of(0, x.1), of(1, y.1), of(2, z.1)]);
        (0..3).all(|a| lo[a] < hi[a]).then_some((lo, hi))
    }

    /// What of its box lies up to the cube `at`, that among it.
    fn up_to(&self, [z, y, x]: Cube) -> Vec<Cuboid> {
        let all = (FIRST, LAST);
        let parts = [[(FIRST, z), all, all], [(z, z + 1), (FIRST, y), all], [(z, z + 1), (y, y + 1), (FIRST, x + 1)]];
        parts.into_iter().filter_map(|p| self.part(p)).collect()
    }

    /// What of its box lies past the last cube given, up to the cube `to`, that among it; to its end
    /// without one.
    fn left(&self, to: Option<Cube>) -> Vec<Cuboid> {
        let Some([z, y, x]) = self.past else { return self.up_to(to.unwrap_or(self.at)) };
        let all = (FIRST, LAST);
        let row = |end| [(z, z + 1), (y, y + 1), (x + 1, end)];
        let rows = |end| [(z, z + 1), (y + 1, end), all];
        let parts = match to {
            Some([u, v, w]) if (u, v) == (z, y) => vec![row(w + 1)],
            Some([u, v, w]) if u == z => vec![row(LAST), rows(v), [(u, u + 1), (v, v + 1), (FIRST, w + 1)]],
            Some([u, v, w]) => vec![row(LAST), rows(LAST), [(z + 1, u), all, all], [(u, u + 1), (FIRST, v), all], [(u, u + 1), (v, v + 1), (FIRST, w + 1)]],
            None => vec![row(LAST), rows(LAST), [(z + 1, LAST), all, all]],
        };
        parts.into_iter().filter_map(|p| self.part(p)).collect()
    }

    /// Whether all it asked for is given, as `told` says, or cannot ever be.
    fn is_given(&self, told: &State) -> bool {
        let of = |lo, hi| Entry { lo, hi, ..self.of };
        self.wanted.iter().all(|&(lo, hi)| told.entries.iter().any(|t| matches!(t.mark, Mark::Given | Mark::CannotEver) && t.covers(&of(lo, hi))))
    }

    /// The first cube past the last given in which `told` says cells of its box lie.
    fn next(&self, told: &State) -> Option<Cube> {
        let cubes = told.entries.iter().filter(|e| e.mark == Mark::Held).map(|e| cube(e.lo, self.side));
        let of_it = |&[z, y, x]: &Cube| self.part([(z, z + 1), (y, y + 1), (x, x + 1)]).is_some();
        cubes.filter(|c| self.past.is_none_or(|p| *c > p)).filter(of_it).min()
    }

    /// Goes on past what was given, to where `told` says the next cells lie.
    fn on(&mut self, told: &State) {
        self.held = self.up_to(self.at);
        self.past = Some(self.at);
        let next = self.next(told);
        self.wanted = self.left(next);
        self.at = next.unwrap_or([LAST / 2 / self.side; 3]);
    }

    /// Wants no more than up to where `told` says the first cells lie, of what was too much to give.
    fn narrow(&mut self, told: &State) {
        if let Some(first) = self.next(told).filter(|c| *c < self.at) {
            (self.at, self.wanted) = (first, self.left(Some(first)));
        }
    }

    /// The space about its box: at most six boxes.
    fn about(&self) -> Vec<Cuboid> {
        let ((mut lo, mut hi), mut about) = (EVERYWHERE, vec![]);
        for a in (0..3).rev() {
            let (mut below, mut above) = ((lo, hi), (lo, hi));
            (below.1[a], above.0[a]) = (self.of.lo[a], self.of.hi[a]);
            about.extend([below, above].into_iter().filter(|b| b.0[a] < b.1[a]));
            (lo[a], hi[a]) = (self.of.lo[a], self.of.hi[a]);
        }
        about
    }
}

impl InPieces {
    /// Begins again where `told` says, and did not before, that what was given is no more: said with
    /// every value from then on, so heard whichever of them are taken.
    fn hear(&mut self, told: &State) {
        let since = told.entries.iter().find(|e| e.mark == Mark::LetGo).map(|e| e.as_of);
        if since.is_some() && since != self.since {
            (self.since, self.done) = (since, vec![]);
            self.now = self.now.take().map(|g| Going::new(g.of, g.side));
        }
    }

    /// The box `at` was given: it is held from now on.
    fn holds(&mut self, at: Cuboid) {
        let within = |a: &Cuboid, b: &Cuboid| (0..3).all(|k| b.0[k] <= a.0[k] && a.1[k] <= b.1[k]);
        if !self.done.iter().any(|d| within(&at, d)) {
            self.done.retain(|d| !within(d, &at));
            self.done.push(at);
        }
    }
}

impl Strategy for InPieces {
    const NAME: &'static str = "in_pieces";
    const KNOBS: &'static [KnobDecl] = &[KnobDecl {
        name: SIDE,
        default: Some(PIECE),
        doc: "the most cells a side of a piece: a run gives one, and a larger one holds its source longer",
        range: Some((1.0, 256.0)),
        step: 1.0,
        spacing: Spacing::Logarithmic,
        ..KnobDecl::NONE
    }];
    const INPUTS: &'static [fn() -> Port] = &[|| world_state::port(In::heuristic)];

    fn wants(&mut self, _: &State, told: &State, inputs: &[Option<&State>], knobs: &Knobs) -> Vec<Entry> {
        self.hear(told);
        let boxes = by_what_matters(told, inputs[0]);
        // What was asked for is waited for, whatever matters since: what of it came is held, or a
        // cell of it cleared later would stay.
        if let Some(going) = self.now.as_mut().filter(|g| !g.is_given(told)) {
            going.narrow(told);
        } else if let Some(going) = self.now.as_mut() {
            going.on(told);
            let wanted = boxes.iter().any(|b| (b.lo, b.hi) == (going.of.lo, going.of.hi));
            let (of, held) = ((going.of.lo, going.of.hi), going.held.clone());
            if going.wanted.is_empty() {
                (self.now, _) = (None, self.holds(of));
            } else if !wanted {
                (self.now, _) = (None, held.into_iter().for_each(|h| self.holds(h)));
            }
        }
        if self.now.is_none() {
            let held = |b: &Entry| self.done.iter().any(|&(lo, hi)| Entry { lo, hi, info: 0, ..*b }.covers(b));
            let side = (knobs.get(SIDE) as i64).max(1);
            self.now = boxes.into_iter().find(|b| !held(b) && (0..3).all(|a| b.lo[a] < b.hi[a])).map(|of| Going::new(of, side));
        }
        self.side = self.now.as_ref().map(|g| g.side as u32).or(self.side);
        let marked = |mark| move |(lo, hi): Cuboid| Entry { lo, hi, info: 0, priority: 0.0, mark, as_of: 0 };
        let mut said: Vec<Entry> = vec![];
        if let Some(going) = &self.now {
            said.extend(going.wanted.iter().map(|&(lo, hi)| Entry { lo, hi, mark: Mark::Wanted, ..going.of }));
            said.extend(going.held.iter().copied().map(marked(Mark::Held)));
            said.extend(going.about().into_iter().map(marked(Mark::LetGo)));
        }
        said.extend(self.done.iter().copied().map(marked(Mark::Held)));
        if !self.done.contains(&EVERYWHERE) {
            said.push(marked(Mark::MayHold)(EVERYWHERE));
        }
        said
    }

    fn hints(&self, own: Hints) -> Hints {
        Hints { unit: self.side.unwrap_or(own.unit), ..own }
    }
}
