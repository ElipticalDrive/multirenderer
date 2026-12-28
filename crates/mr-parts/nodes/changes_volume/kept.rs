//! What the storages kept by a batch of changes share, written once: their node instance (the
//! layout, and a count of the updates that changed it) with its functions, the update over the
//! batch, the words its code holds and when they change, the cells it holds of a box asked for
//! given out ([`held`]), what runs the strategy picked for it ([`asking`]), and the declaration of
//! their node ([`node`]). A storage states only its layout ([`Layout`]): how its changes apply,
//! what it needs to grow first and to finish a batch, its words, the volume it hands out and, if
//! its code updates on the GPU, how it grows and is made from its words there.
//!
//! The volume handed out owns what it reads: a layout keeps each of its buffers in an [`Arc`] of
//! its own, and its volume shares those it reads. So any number of them are read in parallel while
//! the storage takes in what comes next; it then copies the buffers it writes that one of them
//! still holds, each whole, and no other ([`Buffer`]).
use std::{collections::BTreeMap, sync::Arc};

use super::{In, Out};
use crate::boxes::{Asked, Cuboid, cube};
use crate::edges::{
    the_world::{volume, world_state},
    voxel_volume::VoxelVolume,
};
use mr_core::{Access, InputRole, MakeAsking, Node, OutputRole, Port, Read, Role};

/// A storage's layout: how a batch of changes keeps it, and the volume it answers. It lets go of
/// the cells that left: after a batch bringing cells outside its box, its memory and its bounds
/// ([`VoxelVolume::bounds`]) are those of the cells now held, up to a constant factor (a pool may
/// keep the room of its fullest moment).
pub trait Layout: Default + Send + Sync + 'static {
    /// The volume it hands out, owning what its lookups read.
    type Volume: VoxelVolume + Send + Sync + 'static;
    /// Its volume as it stands: its buffers shared, none copied.
    fn volume(&self) -> Self::Volume;
    /// Before a batch's non-empty changes, its clearings applied: made to hold every cell from
    /// `lo` to `hi` (both included), those changes' extremes, beside the cells still held, at
    /// once rather than per new extreme.
    fn reach(&mut self, lo: [i32; 3], hi: [i32; 3]) {
        let _ = (lo, hi);
    }
    /// Changes applied, in order: each cell holds its material (0: empty) from now on. Those of a
    /// batch come in two calls, its clearings and the others; a buffer none of them changes is not
    /// written, so not copied for a volume holding it.
    fn apply(&mut self, changes: impl Iterator<Item = ([i32; 3], u16)>);
    /// After a batch: what its changes left to do.
    fn settle(&mut self) {}
    /// The contents of its code's bindings ([`mr_core::DynInstance::words`]).
    fn words(&self) -> Vec<Vec<u32>>;
    /// Its code updating on the GPU: the layout grown to hold what the update needed, if it
    /// asked for more room (`read(K)`: binding K as the update left it); `false`: nothing to
    /// grow ([`mr_core::DynInstance::grow`]).
    fn grow(&mut self, read: &mut dyn FnMut(usize) -> Vec<u32>) -> bool {
        let _ = read;
        false
    }
    /// The bindings [`Layout::grow`] reads to decide ([`mr_core::DynInstance::grow_reads`]).
    fn grow_reads() -> Vec<usize> {
        vec![]
    }
    /// Every non-empty cell it holds of the box `asked` with its material, each once, in any
    /// order: by default asked of its volume ([`held`]). A layout whose cells may lie far apart and
    /// which offers no `empty` states its own, over what its lookups read ([`listed`]), as does one
    /// that gives a box aligned to its own parts faster.
    fn held(&self, asked: Cuboid) -> Vec<([i32; 3], u16)> {
        held(&self.volume(), asked)
    }
    /// Of the aligned cubes of `side` cells a side the first by (z, y, x) holding a cell of the box
    /// `within` that lies in no box `passed` tells of. By default asked of its volume ([`first`]); a
    /// layout stating its own `held` for what its cells lie apart states this too.
    fn first(&self, within: Cuboid, side: i32, passed: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
        first(&self.volume(), within, side, passed)
    }
    /// Whether it is made from its code's words ([`Layout::of_words`]).
    const TAKES_WORDS: bool = false;
    /// The layout its code's words say, where [`Layout::TAKES_WORDS`]
    /// ([`mr_core::DynInstance::take_words`]).
    fn of_words(words: Vec<Vec<u32>>) -> Self {
        let _ = words;
        unreachable!("a layout not made from its words")
    }
}

/// What a layout keeps in an [`Arc`] of its own: a slice where its length stands from one laying to
/// the next, a vector where changes make it longer.
pub trait Piece {
    /// It to write: in place, or copied first where another holds it.
    fn own(shared: &mut Arc<Self>) -> &mut Self;
}

impl<T: Clone> Piece for [T] {
    fn own(shared: &mut Arc<Self>) -> &mut Self {
        Arc::make_mut(shared)
    }
}

/// Copied with room to grow: the changes it is copied for may add to it, and would copy it again.
impl<T: Clone> Piece for Vec<T> {
    fn own(shared: &mut Arc<Self>) -> &mut Self {
        if Arc::get_mut(shared).is_none() {
            let mut own = Vec::with_capacity(shared.len() + shared.len() / 8);
            own.extend_from_slice(shared);
            *shared = Arc::new(own);
        }
        Arc::get_mut(shared).expect("its own")
    }
}

/// A buffer of a layout while changes are applied to it: read as it stands, and from its first write
/// on the layout's alone, copied then where a volume handed out holds it ([`Piece::own`], asked
/// that once and not at each write). One no change writes is copied by none.
pub struct Buffer<'a, B: ?Sized> {
    shared: Option<&'a mut Arc<B>>,
    own: Option<&'a mut B>,
}

impl<'a, B: Piece + ?Sized> Buffer<'a, B> {
    pub fn of(shared: &'a mut Arc<B>) -> Self {
        Buffer { shared: Some(shared), own: None }
    }
    /// The buffer to write.
    #[inline]
    pub fn write(&mut self) -> &mut B {
        if self.own.is_none() {
            self.first();
        }
        self.own.as_mut().expect("written before")
    }
    #[cold]
    fn first(&mut self) {
        self.own = self.shared.take().map(B::own);
    }
}

impl<B: ?Sized> std::ops::Deref for Buffer<'_, B> {
    type Target = B;
    #[inline]
    fn deref(&self) -> &B {
        match &self.own {
            Some(own) => own,
            None => self.shared.as_ref().expect("not written before"),
        }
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
        if ((mark == 2u || (all_of_it && (mark == 1u || mark == 7u || mark == 9u))) && all($self.asked_lo(k) <= lo) && all(hi <= $self.asked_hi(k))) { return true; }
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
    if (!$self.in_pieces() || $self.mark(i) == 9u) { return vec4<i32>(0); }
    let one = $self.first(i, vec4<i32>(0));
    if (one.w == 0 || $self.first(i, one).w == 0) { return vec4<i32>(0); }
    return one;
}
fn $self.next() -> vec4<i32> {
    for (var k = 0u; k < $self.entries(); k++) {
        if ($self.is_asked(k)) { return $self.first($self.entries(), vec4<i32>(0)); }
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
                    if ((mark == 2u || ($self.is_asked(k) && k < i)) && $self.within(cell, k) && (mark == 2u || $self.is_given(k, given))) { before = true; break; }
                }
                if (!before) { $emit.held($type.held(x, y, z, material)); }
            }
        }
    }
}
fn $self.held() {
    var given: array<u32, 8>;
    for (var i = 0u; i < min($self.entries(), 256u); i++) {
        if ($self.is_asked(i) && $self.left(i).w == 0) { given[i / 32u] |= 1u << (i % 32u); }
    }
    for (var i = 0u; i < $self.entries(); i++) {
        if ($self.is_asked(i) && $self.is_given(i, &given)) { $self.held_of(i, &given); }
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
            if (mark == 1u || mark == 9u) {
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

/// A storage's node instance: its layout, and a count of the updates that changed it.
#[derive(Default)]
pub struct Kept<T>(pub(super) T, u64);

/// What a storage taking its changes at the port `changes` is with what runs its strategies
/// ([`Node::asks`](field@Node::asks)), as the type of those changes states it for any
/// receiver ([`Port::asked_by`]).
pub fn asking(changes: &Port) -> Option<MakeAsking> {
    own(changes).asked_by.map(|by| by().runs)
}

impl<T: Layout> Kept<T> {
    /// The node instance holding `layout` (one made by its knobs), no update yet.
    pub fn new(layout: T) -> Kept<T> {
        Kept(layout, 0)
    }
}

#[mr_macros::functions]
impl<T: Layout> Kept<T> {
    /// A batch of changes taken in: its clearings (in any order the same, no cell being changed
    /// twice), then, grown once to hold its non-empty cells beside those left, the rest, then
    /// settled. So it is never laid over both where cells were and where they go. Nothing
    /// changes for an empty batch.
    #[function]
    pub(super) fn update(&mut self, changes: &volume::Value) {
        if changes.is_empty() {
            return;
        }
        let Kept(layout, version) = self;
        *version += 1;
        let of = |empty: bool| changes.iter().map(|c| (c.cell, c.material)).filter(move |c| (c.1 == 0) == empty);
        layout.apply(of(true));
        let extremes = of(false).map(|c| (c.0, c.0)).reduce(|a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))));
        if let Some((lo, hi)) = extremes {
            layout.reach(lo, hi);
        }
        layout.apply(of(false));
        layout.settle();
    }

    /// Its volume.
    #[function(gives = Out::volume)]
    #[inline]
    pub fn volume(&self) -> T::Volume {
        self.0.volume()
    }

    /// Of what it holds, what is asked of it and this run's changes to that ([`Asked::given`]).
    #[function(gives = Out::held)]
    fn held(&self, asked: Option<&world_state::Value>, changes: &volume::Value) -> volume::Value {
        let asked = Asked::stated(asked);
        let left = asked.left(|b, passed| self.0.first(b, asked.side(), passed));
        let given = asked.given(&left, |b| self.0.held(b), changes.iter().map(|c| (c.cell, c.material)));
        crate::list::collect(given.into_iter().map(volume::Change::from).collect())
    }

    /// Which boxes that is of, and what is left ([`world_state::answered`]).
    #[function(gives = Out::state)]
    fn state(&self, asked: Option<&world_state::Value>) -> world_state::Value {
        let boxes = Asked::stated(asked);
        let first = |b, passed: &dyn Fn(Cuboid) -> bool| self.0.first(b, boxes.side(), passed);
        world_state::answered(asked, &boxes.left(first), boxes.next(first))
    }

    #[state]
    fn words_version(&self) -> u64 {
        self.1
    }
    #[state]
    fn words(&self) -> Vec<Vec<u32>> {
        self.0.words()
    }
    #[state]
    fn grow(&mut self, read: &mut dyn FnMut(usize) -> Vec<u32>) -> Option<Vec<Vec<u32>>> {
        self.0.grow(read).then(|| {
            self.1 += 1;
            self.0.words()
        })
    }
    #[state]
    fn grow_reads(&self) -> Vec<usize> {
        T::grow_reads()
    }
    #[state]
    fn takes_words(&self) -> bool {
        T::TAKES_WORDS
    }
    #[state]
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        (self.0, self.1) = (T::of_words(words), self.1 + 1);
    }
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
/// ([`Asked::stated`]), as whoever reads that says it; unbound, everything. It holds what is asked
/// while that stands: the storage keeps nothing of it, so what is asked for next is the asker's to
/// know.
pub fn asked_port(changes: &Port) -> Port {
    said_port(changes, In::asked).hears(Out::held.name()).standing_asked()
}

/// Its output `state`: which boxes `held` gives, as of which value of the edge, and where the next
/// cells lie ([`world_state::answered`]).
pub fn state_port(changes: &Port) -> Port {
    said_port(changes, Out::state).says(Out::held.name())
}

/// `node`, of a storage: its functions `held` and `state` said to give again what readers that begin
/// over lack. What they give follows from what is held and what is asked, so a call for such
/// readers is as any other, asked by who holds nothing
/// ([`Port::asked_lacking`](fn@Port::asked_lacking)).
pub fn giving_held(mut node: Node) -> Node {
    let gives = [Out::held.name(), Out::state.name()];
    node.functions.iter_mut().filter(|f| gives.contains(&f.name)).for_each(|f| f.anew = true);
    node
}

/// A storage's node: inputs `changes` (`changes`, a port of the world's changes) and `asked`
/// ([`asked_port`]); outputs `volume` (`volume`, a port of that type with what it offers), `held`,
/// what is asked for of what it holds, and `state`, which boxes those are, as of which value of the
/// edge, and where its next cells lie; the functions of [`Kept`], its volume's in scalar code and,
/// where it has that, in `wgsl`; and what runs its strategies ([`asking`]). A text in WGSL with a
/// function `$self.update` updates the storage there, `held` and `state` then given there too.
pub fn node<T: Layout>(changes: Port, volume: Port, wgsl: Option<&'static str>) -> Node {
    // The layout by its path, which a build names the function through.
    let layout = std::any::type_name::<T>();
    let scalar = format!("{}::{{Kept::<{layout}>::volume}}", module_path!()).leak();
    let updates = wgsl.is_some_and(|w| w.contains("fn $self.update("));
    let vacant = VACANT_WGSL[usize::from(!volume.offers.contains(&"empty"))];
    let wgsl = wgsl.map(|w| if updates { &*[w, vacant, world_state::ASKED_WGSL, HELD_WGSL].concat().leak() } else { w });
    let node = Node {
        asks: asking(&changes),
        own: own_facts(),
        outputs: vec![volume, held_port(&changes), state_port(&changes)],
        inputs: vec![changes.clone(), asked_port(&changes)],
        code: wgsl.map(|w| ("wgsl", w)).into_iter().collect(),
        ..Node::new(mr_core::instance_maker(|_| Box::new(Kept::<T>::default())))
    };
    let node = giving_held(node.formed(Kept::<T>::forms(), "scalar", Some(scalar)));
    if updates { by_the_change(node) } else { node }
}

/// `node`, whose text in WGSL updates the storage once per change and puts what it gives of it into
/// `held` and `state` item by item: its functions so declared, as one form is stated for all of a
/// function's texts. Those in Rust take the whole batch in their one call either way.
fn by_the_change(mut node: Node) -> Node {
    for f in &mut node.functions {
        match f.name {
            "update" => (f.domain, f.reads) = (In::changes.items(), vec![In::changes.read(Access::AtOwn), Read::State]),
            "held" => f.writes = vec![Out::held.write(mr_core::Out::Emit)],
            "state" => f.writes = vec![Out::state.write(mr_core::Out::Emit)],
            _ => continue,
        }
        f.formed = None;
    }
    node
}

/// What a storage giving `held` states of it: it is of the changes, as its volume is.
pub fn own_facts() -> mr_core::OwnFacts {
    mr_core::OwnFacts::default().of(Out::held, [In::changes])
}

#[cfg(test)]
#[path = "tests/kept.rs"]
mod tests;
