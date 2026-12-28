//! What every storage kept by a batch of changes shares, written once: its node (the layout
//! shared with built code, and a count of the updates that changed it), the update over the
//! batch, the words its code holds and when they change, the cells it holds of a box asked for
//! given out ([`held`]), what runs the strategy picked for it ([`asking`]), and its functions'
//! declarations. A storage states only its layout
//! ([`Layout`]): how one change applies, what it needs to grow first and to finish a batch, its
//! words, what each output gives of it and, if its code updates on the GPU, how it grows and is
//! made from its words there.
use std::{any::Any, collections::BTreeMap, sync::Arc};

use super::VoxelVolume;
use mr_core::{Access, Component, Domain, DynNode, FnDecl, InputRole, Io, MakeAsking, OutputRole, Port, Read, Role, Write};

mr_core::roles! { in { changes, asked } out { volume, held, state } }

/// A box of cells: its lowest, and the cell past its highest on each axis.
pub type Cuboid = ([i32; 3], [i32; 3]);

/// What a storage is asked for: it gives the cells of what is wanted and is not held yet, and this
/// run's changes to all that is wanted or held; so it need know nothing of who asks, nor of what it
/// gave before.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    pub wanted: Vec<Cuboid>,
    /// Given before.
    pub held: Vec<Cuboid>,
    /// What the asker has no need of.
    pub let_go: Vec<Cuboid>,
    /// Where the asker may hold cells from before: those cleared there are given.
    pub may_hold: Vec<Cuboid>,
    /// The side of the aligned cubes it is asked for by: a box wanted is given only where its cells
    /// lie in one of them. None: every box is given whole.
    pub unit: Option<i32>,
}

/// Whether `cell` lies in the box `of`.
fn is_in(cell: [i32; 3], of: &Cuboid) -> bool {
    (0..3).all(|a| (of.0[a]..of.1[a]).contains(&cell[a]))
}

/// All there is.
const ALL: Cuboid = ([i32::MIN; 3], [i32::MAX; 3]);

/// The aligned cube of `side` cells a side `cell` lies in, z first.
fn cube([x, y, z]: [i32; 3], side: i32) -> [i32; 3] {
    [z, y, x].map(|v| v.div_euclid(side))
}

/// Whether the box `of` lies in one of `all`.
fn covered<'a>(of: Cuboid, all: impl IntoIterator<Item = &'a Cuboid>) -> bool {
    all.into_iter().any(|b| (0..3).all(|a| b.0[a] <= of.0[a] && of.1[a] <= b.1[a]))
}

impl Asked {
    /// Every cell there is wanted, none held.
    pub fn everything() -> Asked {
        Asked { wanted: vec![ALL], ..Asked::default() }
    }

    /// The value of `held` in a run taking in `changes`, `held` giving the cells of a box and `left`
    /// what is not given ([`Asked::left`]): box by box as wanted, the cells of each by (z, y, x), one
    /// of several boxes with the first; then of the changes, in their order, those to what is held or
    /// wanted, but what the cells given say already, and those clearing a cell that may be held.
    pub fn given(&self, left: &[Option<Cuboid>], held: impl Fn(Cuboid) -> Vec<([i32; 3], u16)>, changes: impl Iterator<Item = ([i32; 3], u16)>) -> Vec<([i32; 3], u16)> {
        let holds = |all: &[Cuboid], cell| all.iter().any(|b| is_in(cell, b));
        let of = |is_left: bool| self.wanted.iter().zip(left).filter(move |w| w.1.is_some() == is_left).map(|w| *w.0).collect::<Vec<_>>();
        let (whole, not) = (of(false), of(true));
        let mut given = vec![];
        for (k, &b) in whole.iter().enumerate() {
            let mut cells = held(b);
            cells.retain(|c| !holds(&self.held, c.0) && !holds(&whole[..k], c.0));
            cells.sort_unstable_by_key(|&([x, y, z], _)| [z, y, x]);
            given.extend(cells);
        }
        given.extend(changes.filter(|&(cell, material)| match holds(&whole, cell) {
            _ if holds(&self.held, cell) => true,
            true => material == 0,
            false => holds(&not, cell) || material == 0 && holds(&self.may_hold, cell),
        }));
        given
    }

    /// Where the cells of the box `of` not held yet lie in more than one cube of the unit, the first of
    /// these: such a box, wanted, is not given. `first` finds the first cube of a box with a cell no
    /// passed box holds ([`Layout::first`]).
    pub fn lies(&self, of: Cuboid, first: impl Fn(Cuboid, &dyn Fn(Cuboid) -> bool) -> Option<Cuboid>) -> Option<Cuboid> {
        self.unit?;
        let one = first(of, &|b| covered(b, &self.held))?;
        first(of, &|b| covered(b, self.held.iter().chain([&one]))).map(|_| one)
    }

    /// Of each box wanted that is not given, where its first cells lie ([`Asked::lies`]).
    pub fn left(&self, first: impl Fn(Cuboid, &dyn Fn(Cuboid) -> bool) -> Option<Cuboid>) -> Vec<Option<Cuboid>> {
        self.wanted.iter().map(|&b| self.lies(b, &first)).collect()
    }

    /// Where the first cells lie that nothing is said of, `first` as [`Asked::left`] takes it; none
    /// where nothing is wanted.
    pub fn next(&self, first: impl Fn(Cuboid, &dyn Fn(Cuboid) -> bool) -> Option<Cuboid>) -> Option<Cuboid> {
        let named = |of| covered(of, self.wanted.iter().chain(&self.held).chain(&self.let_go));
        (!self.wanted.is_empty()).then(|| first(ALL, &named)).flatten()
    }

    /// The side of the cubes cells are named by: the unit, one cell where none is stated.
    pub fn side(&self) -> i32 {
        self.unit.unwrap_or(1)
    }

    /// The aligned cube of `cell` ([`Asked::side`]), z first: they are gone through in this order.
    pub fn cube(&self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        cube([x, y, z], self.side())
    }

    /// The cells of the cube `cube`.
    pub fn cells([z, y, x]: [i32; 3], side: i32) -> Cuboid {
        let whole = |v: i64| v.clamp(i32::MIN.into(), i32::MAX.into()) as i32;
        let at = |more: i64| [x, y, z].map(|v| whole((i64::from(v) + more) * i64::from(side)));
        (at(0), at(1))
    }
}

/// A batch of changes as a storage takes it: each cell with its new material (0: cleared). A
/// frame's changes are a set: no cell twice.
pub trait Changes: Any + Send + Sync {
    /// What is said back over their edge ([`Port::back`]), by which a storage is asked for boxes of
    /// what it holds and says which it gave.
    type Said: Any + Send + Sync;
    /// What is asked for by `asked`, the input of that name: everything where nothing is bound
    /// there; nothing where it states nothing.
    fn asked(asked: Option<&Self::Said>) -> Asked;
    /// What a storage says of the cells it gives for `asked`: `left` of the boxes wanted
    /// ([`Asked::left`]), `next` the box its next cells lie in ([`Asked::next`]).
    fn answered(asked: Option<&Self::Said>, left: &[Option<Cuboid>], next: Option<Cuboid>) -> Self::Said;
    /// Both in WGSL, of the input `asked` and the output `state` of the node whose code it joins: what
    /// is asked for, entry by entry, and the function `state`, which calls `$self.left` and `$self.next`.
    const SAID_WGSL: &'static str;
    fn each(&self) -> impl Iterator<Item = ([i32; 3], u16)> + '_;
    /// The batch setting `cells`, no cell twice.
    fn of(cells: Vec<([i32; 3], u16)>) -> Self;
}

/// A storage's layout: the volume it answers and how a batch of changes keeps it. It lets go of
/// the cells that left: after a batch bringing cells outside its box, its memory and its bounds
/// ([`VoxelVolume::bounds`]) are those of the cells now held, up to a constant factor (a pool may
/// keep the room of its fullest moment).
pub trait Layout: VoxelVolume + Clone + Default + Send + Sync + 'static {
    /// The changes it is kept by (the value at its input).
    type By: Changes;
    /// Before a batch's non-empty changes, its clearings applied: made to hold every cell from
    /// `lo` to `hi` (both included), those changes' extremes, beside the cells still held, at
    /// once rather than per new extreme.
    fn reach(&mut self, lo: [i32; 3], hi: [i32; 3]) {
        let _ = (lo, hi);
    }
    /// One change applied: `cell` holds `material` (0: empty) from now on.
    fn apply(&mut self, cell: [i32; 3], material: u16);
    /// After a batch, given it: what its changes left to do (a layout made afresh from its
    /// cells, or what the batch as a whole decides: whether it fits, which parts to write
    /// again).
    fn settle(&mut self, changes: &Self::By) {
        let _ = changes;
    }
    /// The contents of its code's bindings ([`DynNode::words`]).
    fn words(&self) -> Vec<Vec<u32>>;
    /// Its code updating on the GPU: the layout grown to hold what the update needed, if it
    /// asked for more room (`read(K)`: binding K as the update left it); `false`: nothing to
    /// grow ([`DynNode::grow`]).
    fn grow(&mut self, read: &mut dyn FnMut(usize) -> Vec<u32>) -> bool {
        let _ = read;
        false
    }
    /// The bindings [`Layout::grow`] reads to decide ([`DynNode::grow_reads`]).
    fn grow_reads() -> Vec<usize> {
        vec![]
    }
    /// Every non-empty cell it holds of the box `asked` with its material, each once, in any
    /// order: by default asked of its volume ([`held`]). A layout whose cells may lie far apart and
    /// which offers no `empty` states its own, over what its lookups read ([`listed`]), as does one
    /// that gives a box aligned to its own parts faster.
    fn held(&self, asked: Cuboid) -> Vec<([i32; 3], u16)> {
        held(self, asked)
    }
    /// Of the aligned cubes of `side` cells a side the first by (z, y, x) holding a cell of the box
    /// `within` that lies in no box `passed` tells of. By default asked of its volume ([`first`]); a
    /// layout stating its own `held` for what its cells lie apart states this too.
    fn first(&self, within: Cuboid, side: i32, passed: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
        first(self, within, side, passed)
    }
    /// Its value at output `port`, a view of the layout (by default those of [`component`]: the
    /// volume; what its input `asked` asks for, [`Asked::given`]; and what that is,
    /// [`Changes::answered`]).
    fn give(io: &mut Io, port: Out, layout: Arc<Self>) {
        match port {
            Out::volume => super::give(io, port, layout),
            Out::held => {
                let asked = Self::By::asked(io.read_if(In::asked));
                let left = asked.left(|b, passed| layout.first(b, asked.side(), passed));
                let given = asked.given(&left, |b| layout.held(b), io.read::<Self::By>(In::changes).each());
                io.write(port, Self::By::of(given));
            }
            Out::state => {
                let said = io.read_if(In::asked);
                let asked = Self::By::asked(said);
                let first = |b, passed: &dyn Fn(Cuboid) -> bool| layout.first(b, asked.side(), passed);
                io.write(port, Self::By::answered(said, &asked.left(first), asked.next(first)));
            }
        }
    }
    /// Whether it is made from its code's words ([`Layout::of_words`]).
    const TAKES_WORDS: bool = false;
    /// The layout its code's words say, where [`Layout::TAKES_WORDS`] ([`DynNode::take_words`]).
    fn of_words(words: Vec<Vec<u32>>) -> Self {
        let _ = words;
        unreachable!("a layout not made from its words")
    }
}

/// Every non-empty cell of `volume` in the box `asked` with its material, by what any volume
/// answers: the box within its bounds divided into aligned cubes, those it says are empty passed
/// over, the others halved down to the side it answers best at, there each cell asked.
pub fn held<V: VoxelVolume + ?Sized>(volume: &V, asked: Cuboid) -> Vec<([i32; 3], u16)> {
    let (min, max) = within(volume, asked);
    let mut cells = vec![];
    if (0..3).any(|a| max[a] <= min[a]) {
        return cells;
    }
    // In i64: a cube about the bounds may reach past the cells' numbers.
    let (min, max) = (min.map(i64::from), max.map(i64::from));
    let longest = (0..3).map(|a| max[a] - min[a]).max().unwrap_or(1) as u64;
    let least = i64::from(volume.empty_side().max(1));
    let side = (longest.next_power_of_two() as i64).max(least);
    let mut cubes = vec![];
    let first = min.map(|v| v & -side);
    let along = |a: usize| (first[a]..max[a]).step_by(side as usize);
    for z in along(2) {
        for y in along(1) {
            cubes.extend(along(0).map(|x| ([x, y, z], side)));
        }
    }
    while let Some((at, side)) = cubes.pop() {
        let (lo, hi) = ([0, 1, 2].map(|a| at[a].max(min[a])), [0, 1, 2].map(|a| (at[a] + side).min(max[a])));
        if (0..3).any(|a| hi[a] <= lo[a]) {
            continue;
        }
        let whole = |v: i64| v.clamp(i32::MIN.into(), i32::MAX.into()) as i32;
        if volume.empty(at.map(whole), at.map(|v| whole(v + side))) {
            continue;
        }
        if side > least {
            let half = side / 2;
            cubes.extend((0..8).map(|k| ([0, 1, 2].map(|a| at[a] + half * (k >> a & 1)), half)));
            continue;
        }
        for z in lo[2]..hi[2] {
            for y in lo[1]..hi[1] {
                let row = (lo[0]..hi[0]).map(|x| [x, y, z].map(|v| v as i32));
                cells.extend(row.map(|c| (c, volume.material(c))).filter(|c| c.1 != 0));
            }
        }
    }
    cells
}

/// [`Layout::first`] by what any volume answers: the cubes its bounds and the box meet halved along
/// z, then y, then x, those it says are empty and those passed over left out whole, so cells lying
/// far apart cost no look at each cube between them.
pub fn first<V: VoxelVolume + ?Sized>(volume: &V, asked: Cuboid, side: i32, passed: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
    let (min, max) = within(volume, asked);
    if (0..3).any(|a| max[a] <= min[a]) {
        return None;
    }
    // Ranges of cubes, z first; those last looked at at the end.
    let (from, to) = (cube(min, side), cube(max.map(|v| v - 1), side));
    let mut left = vec![[0, 1, 2].map(|a| (from[a], to[a]))];
    while let Some(at) = left.pop() {
        let (lo, hi) = (Asked::cells(at.map(|r| r.0), side).0, Asked::cells(at.map(|r| r.1), side).1);
        let (lo, hi) = ([0, 1, 2].map(|a| lo[a].max(min[a])), [0, 1, 2].map(|a| hi[a].min(max[a])));
        if passed((lo, hi)) || volume.empty(lo, hi) {
            continue;
        }
        if let Some(a) = (0..3).find(|&a| at[a].0 < at[a].1) {
            let middle = at[a].0 + (at[a].1.abs_diff(at[a].0) / 2) as i32;
            let (mut before, mut after) = (at, at);
            (before[a].1, after[a].0) = (middle, middle + 1);
            left.extend([after, before]);
        } else if (lo[2]..hi[2]).any(|z| (lo[1]..hi[1]).any(|y| (lo[0]..hi[0]).any(|x| volume.material([x, y, z]) != 0 && !passed(one([x, y, z]))))) {
            return Some(Asked::cells(at.map(|r| r.0), side));
        }
    }
    None
}

/// The box of `cell` alone.
pub fn one(cell: [i32; 3]) -> Cuboid {
    (cell, cell.map(|v| v.saturating_add(1)))
}

/// The box `asked` within the bounds of `volume`.
fn within<V: VoxelVolume + ?Sized>(volume: &V, asked: Cuboid) -> Cuboid {
    let (min, max) = volume.bounds();
    ([0, 1, 2].map(|a| min[a].max(asked.0[a])), [0, 1, 2].map(|a| max[a].min(asked.1[a])))
}

/// [`held`] of a volume that lists its non-empty cells with their materials, `count` of them:
/// those of the list in the box, or the volume asked at each cell of a box of fewer.
pub fn listed<V: VoxelVolume>(volume: &V, asked: Cuboid, count: usize, cells: impl Iterator<Item = ([i32; 3], u16)>) -> Vec<([i32; 3], u16)> {
    let (lo, hi) = within(volume, asked);
    let side = |a: usize| (i64::from(hi[a]) - i64::from(lo[a])).max(0) as u128;
    if side(0) * side(1) * side(2) < count as u128 {
        return held(volume, asked);
    }
    cells.filter(|(c, _)| (0..3).all(|a| (lo[a]..hi[a]).contains(&c[a]))).collect()
}

/// [`Asked::given`], [`Asked::left`] and [`Asked::next`] in WGSL, for a storage whose state lives
/// where its code runs, the cells of the boxes given one after another in the one call the function
/// is, stretches the volume says are empty passed over. So its time grows with what is given: seconds
/// for a full world of 256 cells a side asked for whole, where a call may meet its time limit and the
/// run fail, naming it. A large world is asked for in pieces
/// ([`crate::edges::the_world::in_pieces`]): then a box is given only where its cells lie in one cube.
const HELD_WGSL: &str = "
fn $self.within(cell: vec3<i32>, i: u32) -> bool {
    return all($self.asked_lo(i) <= cell) && all(cell < $self.asked_hi(i));
}
fn $self.told(lo: vec3<i32>, hi: vec3<i32>, i: u32) -> bool {
    let all_of_it = i == $self.entries();
    for (var k = 0u; k < $self.entries(); k++) {
        let mark = $self.mark(k);
        if ((mark == 2u || (all_of_it && (mark == 1u || mark == 7u))) && all($self.asked_lo(k) <= lo) && all(hi <= $self.asked_hi(k))) { return true; }
    }
    return false;
}
fn $self.passed(lo: vec3<i32>, hi: vec3<i32>, i: u32, but: vec4<i32>) -> bool {
    if (but.w != 0 && all(but.xyz <= lo) && all(hi - but.xyz <= vec3<i32>($self.asked_side()))) { return true; }
    return $self.told(lo, hi, i) || $self.vacant(lo, hi);
}
fn $self.first(i: u32, but: vec4<i32>) -> vec4<i32> {
    var least = $self.volume.bounds_min();
    var past = $self.volume.bounds_max();
    if (i < $self.entries()) {
        least = max(least, $self.asked_lo(i));
        past = min(past, $self.asked_hi(i));
    }
    if (any(past <= least)) { return vec4<i32>(0); }
    let side = $self.asked_side();
    let start = least - ((least % side) + side) % side;
    for (var z = start.z; z < past.z; z += side) {
        let lz = max(z, least.z);
        let hz = min(z + side, past.z);
        if ($self.passed(vec3<i32>(least.xy, lz), vec3<i32>(past.xy, hz), i, but)) { continue; }
        for (var y = start.y; y < past.y; y += side) {
            let ly = max(y, least.y);
            let hy = min(y + side, past.y);
            if ($self.passed(vec3<i32>(least.x, ly, lz), vec3<i32>(past.x, hy, hz), i, but)) { continue; }
            for (var x = start.x; x < past.x; x += side) {
                let lo = vec3<i32>(max(x, least.x), ly, lz);
                let hi = vec3<i32>(min(x + side, past.x), hy, hz);
                if ($self.passed(lo, hi, i, but)) { continue; }
                for (var cz = lo.z; cz < hi.z; cz++) {
                    for (var cy = lo.y; cy < hi.y; cy++) {
                        for (var cx = lo.x; cx < hi.x; cx++) {
                            let cell = vec3<i32>(cx, cy, cz);
                            if ($self.volume.material(cell) != 0u && !$self.told(cell, cell + 1, i)) { return vec4<i32>(x, y, z, 1); }
                        }
                    }
                }
            }
        }
    }
    return vec4<i32>(0);
}
fn $self.left(i: u32) -> vec4<i32> {
    if (!$self.in_pieces()) { return vec4<i32>(0); }
    let one = $self.first(i, vec4<i32>(0));
    if (one.w == 0 || $self.first(i, one).w == 0) { return vec4<i32>(0); }
    return one;
}
fn $self.next() -> vec4<i32> {
    for (var k = 0u; k < $self.entries(); k++) {
        if ($self.mark(k) == 1u) { return $self.first($self.entries(), vec4<i32>(0)); }
    }
    return vec4<i32>(0);
}
fn $self.is_given(i: u32, given: ptr<function, array<u32, 8>>) -> bool {
    if (i < 256u) { return ((*given)[i / 32u] >> (i % 32u) & 1u) != 0u; }
    return $self.left(i).w == 0;
}
fn $self.held_of(i: u32, given: ptr<function, array<u32, 8>>) {
    let lo = max($self.asked_lo(i), $self.volume.bounds_min());
    let hi = min($self.asked_hi(i), $self.volume.bounds_max());
    if (any(hi <= lo)) { return; }
    for (var z = lo.z; z < hi.z; z++) {
        if (z == lo.z || (z & 7) == 0) {
            let past = min(hi.z, (z | 7) + 1);
            if ($self.vacant(vec3<i32>(lo.xy, z), vec3<i32>(hi.xy, past))) { z = past - 1; continue; }
        }
        for (var y = lo.y; y < hi.y; y++) {
            if (y == lo.y || (y & 7) == 0) {
                let past = min(hi.y, (y | 7) + 1);
                if ($self.vacant(vec3<i32>(lo.x, y, z), vec3<i32>(hi.x, past, z + 1))) { y = past - 1; continue; }
            }
            for (var x = lo.x; x < hi.x; x++) {
                let cell = vec3<i32>(x, y, z);
                let material = $self.volume.material(cell);
                if (material == 0u) { continue; }
                var before = false;
                for (var k = 0u; k < $self.entries(); k++) {
                    let mark = $self.mark(k);
                    if ((mark == 2u || (mark == 1u && k < i)) && $self.within(cell, k) && (mark == 2u || $self.is_given(k, given))) { before = true; break; }
                }
                if (!before) { $emit.held($type.held(x, y, z, material)); }
            }
        }
    }
}
fn $self.held() {
    var given: array<u32, 8>;
    for (var i = 0u; i < min($self.entries(), 256u); i++) {
        if ($self.mark(i) == 1u && $self.left(i).w == 0) { given[i / 32u] |= 1u << (i % 32u); }
    }
    for (var i = 0u; i < $self.entries(); i++) {
        if ($self.mark(i) == 1u && $self.is_given(i, &given)) { $self.held_of(i, &given); }
    }
    for (var c = 0u; c < $count.changes; c++) {
        let change = $any.changes(c);
        var held = false;
        var whole = false;
        var not_whole = false;
        var cleared = false;
        for (var k = 0u; k < $self.entries(); k++) {
            let mark = $self.mark(k);
            if (mark == 7u || !$self.within(vec3<i32>(change.cx, change.cy, change.cz), k)) { continue; }
            if (mark == 2u) { held = true; break; }
            if (mark == 8u) { cleared = change.material == 0u; }
            if (mark == 1u) {
                if ($self.is_given(k, &given)) { whole = true; } else { not_whole = true; }
            }
        }
        if (held || (whole && change.material == 0u) || (!whole && (not_whole || cleared))) { $emit.held(change); }
    }
}
";

/// Whether the volume says a box is empty, in WGSL: where it offers that, and where it does not.
const VACANT_WGSL: [&str; 2] = [
    "fn $self.vacant(lo: vec3<i32>, hi: vec3<i32>) -> bool { return $self.volume.empty(lo, hi); }\n",
    "fn $self.vacant(lo: vec3<i32>, hi: vec3<i32>) -> bool { return false; }\n",
];

/// The bounds of a set of cells kept by the changes: per axis, the cells at each coordinate.
#[derive(Clone, Default)]
pub struct Extent([BTreeMap<i32, u32>; 3]);

impl Extent {
    /// The extent of `cells`.
    pub fn of(cells: impl Iterator<Item = [i32; 3]>) -> Self {
        let mut e = Extent::default();
        cells.for_each(|c| e.count(c, true));
        e
    }
    /// `cell` gained (`true`) or lost by the set.
    pub fn count(&mut self, cell: [i32; 3], gained: bool) {
        for (a, at) in self.0.iter_mut().enumerate() {
            let n = at.entry(cell[a]).or_insert(0);
            if gained {
                *n += 1;
            } else {
                *n -= 1;
                if *n == 0 {
                    at.remove(&cell[a]);
                }
            }
        }
    }
    /// The lowest and the highest cell (none: no cells).
    pub fn ends(&self) -> Option<([i32; 3], [i32; 3])> {
        let ends = self.0.each_ref().map(|c| c.first_key_value().zip(c.last_key_value()));
        if ends.iter().any(|e| e.is_none()) {
            return None;
        }
        let ends = ends.map(|e| e.map(|(lo, hi)| (*lo.0, *hi.0)).unwrap());
        Some((ends.map(|e| e.0), ends.map(|e| e.1)))
    }
    /// The lowest cell and the cells a side (none: zeros).
    pub fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        self.ends().map_or(([0; 3], [0; 3]), |(lo, hi)| (lo, [0, 1, 2].map(|a| hi[a] - lo[a] + 1)))
    }
    /// The box as a volume says it ([`VoxelVolume::bounds`]; none: zeros).
    pub fn span(&self) -> ([i32; 3], [i32; 3]) {
        self.ends().map_or(([0; 3], [0; 3]), |(lo, hi)| (lo, hi.map(|v| v + 1)))
    }
    /// The lowest cell and the cells a side of the box just holding the cells and those from
    /// `lo` to `hi` (both included).
    pub fn reaching(&self, lo: [i32; 3], hi: [i32; 3]) -> ([i32; 3], [i32; 3]) {
        let (l, h) = self.ends().unwrap_or((lo, hi));
        let min = [0, 1, 2].map(|a| l[a].min(lo[a]));
        (min, [0, 1, 2].map(|a| h[a].max(hi[a]) - min[a] + 1))
    }
}

/// A storage's node: its layout, shared with the values it gives, and a count of the updates
/// that changed it.
#[derive(Default)]
pub struct Kept<T>(Arc<T>, u64);

/// What a storage taking its changes at the port `changes` is with what runs its strategies
/// ([`Component::asks`](field@Component::asks)), as the type of those changes states it for any
/// receiver ([`Port::asked_by`]).
pub fn asking(changes: &Port) -> Option<MakeAsking> {
    own(changes).asked_by.map(|by| by().runs)
}

impl<T: Layout> Kept<T> {
    /// The node holding `layout` (one made by its knobs), no update yet.
    pub fn new(layout: T) -> Kept<T> {
        Kept(Arc::new(layout), 0)
    }
    /// Its volume, for scalar code built together and its node's own `call` alike.
    #[inline]
    pub fn volume(&self) -> Arc<T> {
        self.0.clone()
    }
    /// The layout to change; the words change with it.
    pub fn layout(&mut self) -> &mut T {
        self.1 += 1;
        Arc::make_mut(&mut self.0)
    }
    /// A batch of changes applied: its clearings (in any order the same, no cell being changed
    /// twice), then, grown once to hold its non-empty cells beside those left, the rest, then
    /// settled. So it is never laid over both where cells were and where they go. Nothing
    /// changes for an empty batch.
    pub fn update(&mut self, changes: &T::By) {
        if changes.each().next().is_none() {
            return;
        }
        let layout = self.layout();
        for (cell, _) in changes.each().filter(|c| c.1 == 0) {
            layout.apply(cell, 0);
        }
        let solid = changes.each().filter(|c| c.1 != 0).map(|c| (c.0, c.0));
        let extremes = solid.reduce(|a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))));
        if let Some((lo, hi)) = extremes {
            layout.reach(lo, hi);
        }
        for (cell, material) in changes.each().filter(|c| c.1 != 0) {
            layout.apply(cell, material);
        }
        layout.settle(changes);
    }
}

impl<T: Layout> DynNode for Kept<T> {
    fn call(&mut self, f: usize, io: &mut Io) {
        match f {
            0 => self.update(io.read(In::changes)),
            f => T::give(io, [Out::volume, Out::held, Out::state][f - 1], self.volume()),
        }
    }
    fn words_version(&self) -> u64 {
        self.1
    }
    fn words(&self) -> Vec<Vec<u32>> {
        self.0.words()
    }
    fn grow(&mut self, read: &mut dyn FnMut(usize) -> Vec<u32>) -> Option<Vec<Vec<u32>>> {
        let mut grown = (*self.0).clone();
        grown.grow(read).then(|| {
            (self.0, self.1) = (Arc::new(grown), self.1 + 1);
            self.words()
        })
    }
    fn grow_reads(&self) -> Vec<usize> {
        T::grow_reads()
    }
    fn takes_words(&self) -> bool {
        T::TAKES_WORDS
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        (self.0, self.1) = (Arc::new(T::of_words(words)), self.1 + 1);
    }
}

/// Where a storage's update runs.
#[derive(Clone, Copy)]
pub enum Update {
    /// Once a frame over the whole batch, on the host.
    Once,
    /// Once per change, on the host or in its WGSL code (`$self.update`).
    PerChange,
}

/// The type of the changes a storage takes at its input `changes`: by itself where they are a
/// member of the value bound there.
fn own(changes: &Port) -> Port {
    changes.standing().unwrap_or_else(|| changes.clone())
}

/// The output `held` of a storage kept by what its input `changes` takes: of the type of that
/// input's changes.
pub fn held_port(changes: &Port) -> Port {
    Port { name: Out::held.name(), within: vec![], reads: vec![], receiver: None, ..own(changes) }
}

/// The port of a storage, by its role, of what is said back over the edge of its input `changes`.
fn said_port(changes: &Port, role: impl Role) -> Port {
    let said = own(changes).back.port().expect("a storage's changes are answered back");
    Port { name: role.name(), ..said(mr_core::PortRole::UNNAMED) }
}

/// The input `asked` of a storage kept by what its input `changes` takes: what `held` is to give
/// ([`Changes::asked`]), as whoever reads that says it; unbound, everything. It holds what is asked
/// while that stands: the storage keeps nothing of it, so what is asked for next is the asker's to
/// know.
pub fn asked_port(changes: &Port) -> Port {
    said_port(changes, In::asked).hears(Out::held.name()).standing_asked()
}

/// Its output `state`: which boxes `held` gives, as of which value of the edge, and where the next
/// cells lie ([`Changes::answered`]).
pub fn state_port(changes: &Port) -> Port {
    said_port(changes, Out::state).says(Out::held.name())
}

/// The functions giving a storage's outputs `held` and `state`, from its input `asked` and, the
/// first, this run's changes, in `apis`, where its state is.
pub fn giving_held(apis: Vec<&'static str>) -> [FnDecl; 2] {
    let asked = In::asked.read(Access::AtAny);
    let gives = |port: Out| vec![port.write(mr_core::Out::Emit)];
    [
        FnDecl { reads: vec![asked, In::changes.read(Access::AtAny), Read::State], writes: gives(Out::held), apis: apis.clone(), ..FnDecl::new("held", Domain::Once) },
        FnDecl { reads: vec![asked, Read::State], writes: gives(Out::state), apis, ..FnDecl::new("state", Domain::Once) },
    ]
}

/// A storage's component: inputs `changes` (`changes`, a port of [`Layout::By`]) and `asked`
/// ([`asked_port`]); outputs `volume` (`volume`, a port of this type with what it offers), `held`,
/// what is asked for of what it holds, and `state`, which boxes those are, as of which value of the
/// edge, and where its next cells lie; functions `update` (where [`Update`] says), `volume`,
/// in scalar code ([`Kept::volume`]) and in `wgsl` where it has that, `held`, where the update
/// runs, and `state`; and what runs its strategies ([`asking`]).
pub fn component<T: Layout>(
    doc: &'static str,
    changes: Port,
    volume: Port,
    update: Update,
    wgsl: Option<&'static str>,
) -> Component {
    // The layout by its path, which a build names the function through.
    let layout = std::any::type_name::<T>();
    let scalar = format!("{}::{{Kept::<{layout}>::volume}}", module_path!()).leak();
    let wgsl = wgsl.map(|w| match update {
        Update::Once => w,
        Update::PerChange => &*[w, VACANT_WGSL[usize::from(!volume.offers.contains(&"empty"))], T::By::SAID_WGSL, HELD_WGSL].concat().leak(),
    });
    let code = wgsl.map(|w| ("wgsl", w)).into_iter().chain([("scalar", &*scalar)]).collect();
    let asks = asking(&changes);
    let (asked, held, state) = (asked_port(&changes), held_port(&changes), state_port(&changes));
    let mut c = component_of::<T>(doc, changes, vec![volume], update, code);
    c.functions.extend(giving_held(c.functions[0].apis.clone()));
    c.inputs.push(asked);
    c.outputs.extend([held, state]);
    Component { asks, own: own_facts(), ..c }
}

/// What a storage giving `held` states of it: it is of the changes, as its volume is.
pub(crate) fn own_facts() -> mr_core::OwnFacts {
    mr_core::OwnFacts::default().of(Out::held, [In::changes])
}

/// A storage's component of several outputs, each a view of its layout ([`Layout::give`]):
/// as [`component`], with per output a function of the output's name. Its functions run in the
/// APIs `code` has code for (an update over the whole batch by its node alone, in scalar).
pub(crate) fn component_of<T: Layout>(
    doc: &'static str,
    changes: Port,
    outputs: Vec<Port>,
    update: Update,
    code: Vec<(&'static str, &'static str)>,
) -> Component {
    // In one order whatever the code's.
    let mut stated: Vec<&'static str> = code.iter().map(|(api, _)| *api).collect();
    stated.sort_unstable();
    let open = outputs.iter().map(|o| FnDecl {
        reads: vec![Read::State],
        writes: vec![o.role().write(mr_core::Out::Callable)],
        apis: stated.clone(),
        ..FnDecl::new(o.name, Domain::Open)
    });
    let (domain, how, apis) = match update {
        Update::Once => (Domain::Once, Access::AtAny, vec!["scalar"]),
        Update::PerChange => (In::changes.items(), Access::AtOwn, stated.clone()),
    };
    Component {
        inputs: vec![changes],
        functions: [FnDecl {
            reads: vec![In::changes.read(how), Read::State],
            writes: vec![Write::State],
            apis,
            ..FnDecl::new("update", domain)
        }]
        .into_iter()
        .chain(open)
        .collect(),
        outputs,
        code,
        ..Component::new(doc, mr_core::node_maker(|_| Box::new(Kept::<T>::default())))
    }
}

/// `layout` kept by a batch of changes, as its node keeps it (for the storages' tests).
#[cfg(test)]
pub(crate) fn updated<T: Layout>(layout: &mut T, changes: &T::By) {
    let mut node = Kept::new(std::mem::take(layout));
    node.update(changes);
    let volume = node.volume();
    drop(node);
    *layout = Arc::unwrap_or_clone(volume);
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use crate::edges::voxel_volume;
    use mr_core::{Component, DynNode, Io, known};

    /// One node called through every node made of its component, so kept from call to call.
    struct Shared(Arc<Mutex<Option<Box<dyn DynNode>>>>);

    impl DynNode for Shared {
        fn call(&mut self, function: usize, io: &mut Io) {
            self.0.lock().unwrap().as_mut().expect("made").call(function, io);
        }
    }

    /// Every component of the library giving a volume of the world's changes alone says bounds of
    /// the cells now held, not of every cell it ever held: over a window of 8 cells a side moving
    /// on by 7 along each axis, one cell of it staying, and at last jumping far away, they hold
    /// the window and at most four times its cells.
    #[test]
    fn a_volume_lets_go_of_the_cells_that_left() {
        const SIDE: i32 = 8;
        let window = |at: i32| (0..SIDE * SIDE * SIDE).map(move |k| [k % SIDE, k / SIDE % SIDE, k / SIDE / SIDE].map(|v| at + v));
        let mut places: Vec<i32> = (-8..8).map(|k| 7 * k).collect();
        places.push(1000);
        let (mut shown, mut wrong) = (0, vec![]);
        for (name, make) in crate::library().components() {
            let c = make();
            let Some((input, others)) = c.inputs.split_first() else { continue };
            if others.iter().any(|p| p.need != mr_core::Need::Optional) {
                continue;
            }
            let unbound = vec![None; others.len()];
            let input = input.standing().unwrap_or_else(|| input.clone());
            let Some(volume) = c.outputs.iter().position(|o| o.typed() == voxel_volume::port(mr_core::PortRole::UNNAMED).typed()) else { continue };
            let (Some(stored), true) = (input.stored, input.changes.is_some()) else { continue };
            let (node, make) = (Arc::new(Mutex::new(None)), c.new.clone());
            let new = mr_core::node_maker(move |knobs| {
                node.lock().unwrap().get_or_insert_with(|| make(knobs));
                Box::new(Shared(node.clone()))
            });
            let c = Component { new, ..c };
            let mut before: Option<i32> = None;
            for &at in &places {
                let inside = |place: i32, cell: [i32; 3]| cell.iter().all(|v| (place..place + SIDE).contains(v));
                let gone = before.iter().flat_map(|&b| window(b)).filter(|&cell| !inside(at, cell)).map(|cell| (cell, 0));
                let come = window(at).filter(|&cell| before.is_none_or(|b| !inside(b, cell))).map(|cell| (cell, 1));
                let words: Vec<u32> = gone.chain(come).flat_map(|([x, y, z], m)| [x as u32, y as u32, z as u32, m]).collect();
                let changes = (stored.download)(&words, None, stored.held);
                let given = known::call(&c, &[&[Some(&changes)][..], &unbound].concat()).unwrap_or_else(|e| panic!("{name}: {e}"));
                let said = given[volume].as_ref().and_then(|v| v.downcast_ref::<voxel_volume::Value>()).expect("a volume");
                let (lo, hi) = said.bounds();
                assert!((0..3).all(|a| lo[a] <= at && hi[a] >= at + SIDE), "{name} at {at}: {lo:?} to {hi:?}");
                let cells: i64 = (0..3).map(|a| (hi[a] - lo[a]) as i64).product();
                if cells > 4 * (SIDE as i64).pow(3) {
                    wrong.push(format!("{name} at {at}: {lo:?} to {hi:?}"));
                    break;
                }
                before = Some(at);
            }
            shown += 1;
        }
        println!("{shown} components");
        assert!(wrong.is_empty(), "{wrong:#?}");
        assert!(shown > 0, "no component gives a volume of changes");
    }
}
