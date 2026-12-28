//! A storage: one material per cell in a dense box laid anew around the non-empty cells when a
//! change falls outside it, and per
//! brick (an aligned cube, its side the knob `brick`) the number of its non-empty cells, by
//! which it offers its type's `empty` (is this whole box empty?) and states the side it
//! answers best at (`empty_side`).
//!
//! What a volume handed out makes it copy, where one is still held as changes come: the cells (two
//! bytes per cell of the box) where one changes, and the bricks' counts (four bytes a brick) where a
//! cell becomes empty or non-empty, each whole.
use std::sync::Arc;

use crate::edges::voxel_volume::{self, VoxelVolume};
use crate::setting;
use crate::nodes::changes_volume::{In, Out, kept::{self, Buffer, Kept, Layout}};
use mr_core::Node;

/// The knob `brick`'s default: the side of a brick, in cells.
const BRICK: f64 = 4.0;

/// The box, and the bricks it touches.
#[derive(Clone, Copy)]
struct Laid {
    min: [i32; 3],
    size: [i32; 3],
    /// The side of a brick as a shift (the side `1 << shift` cells); bricks are aligned to
    /// multiples of it.
    shift: u32,
    /// The bricks the box touches: the lowest brick's coordinates (a cell's divided by the
    /// side, rounded down) and how many a side.
    bmin: [i32; 3],
    bsize: [i32; 3],
}

impl Laid {
    /// The place among the counts of the brick holding `c`, a cell inside the box.
    fn brick(&self, c: [i32; 3]) -> usize {
        let b = [0, 1, 2].map(|a| (c[a] >> self.shift) - self.bmin[a]);
        ((b[2] * self.bsize[1] + b[1]) * self.bsize[0] + b[0]) as usize
    }

    /// The place of the cell `c`.
    fn index(&self, c: [i32; 3]) -> Option<usize> {
        let l = [c[0] - self.min[0], c[1] - self.min[1], c[2] - self.min[2]];
        (0..3).all(|a| l[a] >= 0 && l[a] < self.size[a]).then(|| ((l[2] * self.size[1] + l[1]) * self.size[0] + l[0]) as usize)
    }
}

/// The storage, and the volume it hands out alike: lookups read all of it.
#[derive(Clone)]
pub struct Grid {
    laid: Laid,
    /// Per cell of the box, row by row, its material.
    cells: Arc<[u16]>,
    /// Per brick, row by row, its non-empty cells.
    bricks: Arc<[u32]>,
}

impl Default for Grid {
    fn default() -> Grid {
        Grid::empty(BRICK as i32)
    }
}

impl Grid {
    /// No cell, its bricks `side` cells a side (rounded down to a power of two, at least 1).
    fn empty(side: i32) -> Grid {
        let shift = side.max(1).ilog2();
        let laid = Laid { min: [0; 3], size: [0; 3], shift, bmin: [0; 3], bsize: [0; 3] };
        Grid { laid, cells: Arc::default(), bricks: Arc::default() }
    }

    /// The grid from its first two bindings (min and size, the lowest brick and the bricks a
    /// side, the bricks' shift; one material per cell, perhaps with room to spare).
    fn of_words(header: &[u32], cells: Vec<u32>) -> Grid {
        let h: Vec<i32> = header.iter().map(|&w| w as i32).collect();
        let (min, size) = ([h[0], h[1], h[2]], [h[3], h[4], h[5]]);
        let cells = cells.into_iter().map(|w| w as u16).take((size[0] * size[1] * size[2]) as usize).collect();
        let mut grid = Grid::empty(1 << h[12]);
        (grid.laid.min, grid.laid.size, grid.cells) = (min, size, cells);
        grid.count_bricks();
        grid
    }

    /// The bricks counted afresh from the cells.
    fn count_bricks(&mut self) {
        let Laid { min, size, shift, .. } = self.laid;
        if self.cells.is_empty() {
            (self.laid.bmin, self.laid.bsize, self.bricks) = ([0; 3], [0; 3], Arc::default());
            return;
        }
        let bmin = min.map(|v| v >> shift);
        let bsize = [0, 1, 2].map(|a| ((min[a] + size[a] - 1) >> shift) - bmin[a] + 1);
        (self.laid.bmin, self.laid.bsize) = (bmin, bsize);
        let mut bricks = vec![0; (bsize[0] * bsize[1] * bsize[2]) as usize];
        for (cell, _) in self.solid() {
            bricks[self.laid.brick(cell)] += 1;
        }
        self.bricks = bricks.into();
    }

    /// Every non-empty cell and its material.
    fn solid(&self) -> impl Iterator<Item = ([i32; 3], u16)> + '_ {
        let Laid { min, size, .. } = self.laid;
        self.cells.iter().enumerate().filter(|(_, m)| **m != 0).map(move |(i, &m)| {
            let i = i as i32;
            ([min[0] + i % size[0], min[1] + i / size[0] % size[1], min[2] + i / (size[0] * size[1])], m)
        })
    }

    /// Where a cell from `lo` to `hi` (both included) is outside the box: the box laid anew,
    /// just holding those and the non-empty cells, which are copied.
    fn reach(&mut self, lo: [i32; 3], hi: [i32; 3]) {
        if self.laid.index(lo).is_some() && self.laid.index(hi).is_some() {
            return;
        }
        let (mut min, mut max) = (lo, hi.map(|v| v + 1));
        for (c, _) in self.solid() {
            min = [0, 1, 2].map(|a| min[a].min(c[a]));
            max = [0, 1, 2].map(|a| max[a].max(c[a] + 1));
        }
        let mut grown = Grid::empty(1 << self.laid.shift);
        (grown.laid.min, grown.laid.size) = (min, [0, 1, 2].map(|a| max[a] - min[a]));
        grown.cells = std::iter::repeat_n(0, grown.laid.size.map(|s| s as usize).iter().product()).collect();
        let cells = Arc::get_mut(&mut grown.cells).expect("just made");
        for (cell, material) in self.solid() {
            cells[grown.laid.index(cell).unwrap()] = material;
        }
        grown.count_bricks();
        *self = grown;
    }
}

impl VoxelVolume for Grid {
    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        (self.laid.min, [0, 1, 2].map(|a| self.laid.min[a] + self.laid.size[a]))
    }
    fn material(&self, cell: [i32; 3]) -> u16 {
        self.laid.index(cell).map_or(0, |i| self.cells[i])
    }
    /// Every brick the box meets inside the bounds holds no non-empty cell.
    fn empty(&self, lo: [i32; 3], hi: [i32; 3]) -> bool {
        let (blo, bhi) = self.bounds();
        let (a, b) = ([0, 1, 2].map(|i| lo[i].max(blo[i])), [0, 1, 2].map(|i| hi[i].min(bhi[i])));
        if (0..3).any(|i| b[i] <= a[i]) {
            return true;
        }
        let (p, q) = (self.laid.brick(a), [0, 1, 2].map(|i| ((b[i] - 1) >> self.laid.shift) - (a[i] >> self.laid.shift)));
        let (sx, sy) = (self.laid.bsize[0] as usize, (self.laid.bsize[0] * self.laid.bsize[1]) as usize);
        (0..=q[2] as usize).all(|z| (0..=q[1] as usize).all(|y| (0..=q[0] as usize).all(|x| self.bricks[p + z * sy + y * sx + x] == 0)))
    }
    /// Its bricks' side.
    fn empty_side(&self) -> i32 {
        1 << self.laid.shift
    }
}

/// The volume's functions and the update in WGSL. Bindings: min and size, the lowest brick
/// and the bricks a side, the bricks' shift; one material per cell (as `u32`); the box the update needs beyond
/// the grid's (min, max; empty when nothing fell outside), which [`Layout::grow`] reads; per
/// brick its non-empty cells.
const WGSL: &str = "
@group(0) @binding($bind.0) var<storage, read_write> $self.box: array<i32, 13>;
@group(0) @binding($bind.1) var<storage, read_write> $self.cells: array<u32>;
@group(0) @binding($bind.2) var<storage, read_write> $self.need: array<atomic<i32>, 6>;
@group(0) @binding($bind.3) var<storage, read_write> $self.bricks: array<atomic<u32>>;
fn $self.brick(c: vec3<i32>) -> u32 {
    let b = (c >> vec3<u32>(u32($self.box[12]))) - vec3<i32>($self.box[6], $self.box[7], $self.box[8]);
    return u32((b.z * $self.box[10] + b.y) * $self.box[9] + b.x);
}
fn $self.update(changes: Change) {
    let cell = vec3<i32>(changes.cx, changes.cy, changes.cz);
    let size = vec3<i32>($self.box[3], $self.box[4], $self.box[5]);
    let l = cell - $self.volume.bounds_min();
    if (any(l < vec3<i32>(0)) || any(l >= size)) {
        if (changes.material != 0u) {
            atomicMin(&$self.need[0], cell.x);
            atomicMin(&$self.need[1], cell.y);
            atomicMin(&$self.need[2], cell.z);
            atomicMax(&$self.need[3], cell.x + 1);
            atomicMax(&$self.need[4], cell.y + 1);
            atomicMax(&$self.need[5], cell.z + 1);
        }
        return;
    }
    let at = (l.z * size.y + l.y) * size.x + l.x;
    let old = $self.cells[at];
    $self.cells[at] = changes.material;
    // A run's changes are a set: no other call changes this cell.
    if ((old == 0u) != (changes.material == 0u)) {
        if (changes.material != 0u) {
            atomicAdd(&$self.bricks[$self.brick(cell)], 1u);
        } else {
            atomicSub(&$self.bricks[$self.brick(cell)], 1u);
        }
    }
}
fn $self.volume.bounds_min() -> vec3<i32> {
    return vec3<i32>($self.box[0], $self.box[1], $self.box[2]);
}
fn $self.volume.bounds_max() -> vec3<i32> {
    return $self.volume.bounds_min() + vec3<i32>($self.box[3], $self.box[4], $self.box[5]);
}
fn $self.volume.material(cell: vec3<i32>) -> u32 {
    let size = vec3<i32>($self.box[3], $self.box[4], $self.box[5]);
    let l = cell - $self.volume.bounds_min();
    if (any(l < vec3<i32>(0)) || any(l >= size)) { return 0u; }
    return $self.cells[(l.z * size.y + l.y) * size.x + l.x];
}
fn $self.volume.empty(lo: vec3<i32>, hi: vec3<i32>) -> bool {
    let a = max(lo, $self.volume.bounds_min());
    let b = min(hi, $self.volume.bounds_max());
    if (any(b <= a)) { return true; }
    let p = $self.brick(a);
    let s = vec3<u32>(u32($self.box[12]));
    let q = ((b - vec3<i32>(1)) >> s) - (a >> s);
    let sx = u32($self.box[9]);
    let sy = sx * u32($self.box[10]);
    for (var z = 0u; z <= u32(q.z); z++) {
        for (var y = 0u; y <= u32(q.y); y++) {
            for (var x = 0u; x <= u32(q.x); x++) {
                if (atomicLoad(&$self.bricks[p + z * sy + y * sx + x]) != 0u) { return false; }
            }
        }
    }
    return true;
}
fn $self.volume.empty_side() -> i32 {
    return 1 << u32($self.box[12]);
}
";

impl Layout for Grid {
    /// Behind one pointer: walks built together with it were measured slower with the box held by
    /// value.
    type Volume = Arc<Grid>;
    #[inline]
    fn volume(&self) -> Arc<Grid> {
        Arc::new(self.clone())
    }
    fn reach(&mut self, lo: [i32; 3], hi: [i32; 3]) {
        self.reach(lo, hi);
    }
    fn apply(&mut self, changes: impl Iterator<Item = ([i32; 3], u16)>) {
        let (mut cells, mut bricks) = (Buffer::of(&mut self.cells), Buffer::of(&mut self.bricks));
        for (cell, material) in changes {
            let Some(i) = self.laid.index(cell) else { continue };
            let old = cells[i];
            if old == material {
                continue;
            }
            cells.write()[i] = material;
            if (old == 0) != (material == 0) {
                let solid = &mut bricks.write()[self.laid.brick(cell)];
                if material == 0 { *solid -= 1 } else { *solid += 1 }
            }
        }
    }
    fn words(&self) -> Vec<Vec<u32>> {
        let laid = &self.laid;
        let mut header = [laid.min, laid.size, laid.bmin, laid.bsize].concat();
        header.push(laid.shift as i32);
        let header = header.into_iter().map(|v| v as u32).collect();
        let nothing = [i32::MAX; 3].into_iter().chain([i32::MIN; 3]).map(|v| v as u32).collect();
        vec![header, self.cells.iter().map(|&m| m as u32).collect(), nothing, self.bricks.to_vec()]
    }
    fn grow(&mut self, read: &mut dyn FnMut(usize) -> Vec<u32>) -> bool {
        let need: Vec<i32> = read(2).into_iter().map(|w| w as i32).collect();
        if (0..3).any(|a| need[a] >= need[a + 3]) {
            return false;
        }
        // The cells as the GPU has them, those left in a grid holding what the update needed.
        *self = Grid::of_words(&read(0), read(1));
        self.reach([need[0], need[1], need[2]], [need[3] - 1, need[4] - 1, need[5] - 1]);
        true
    }
    fn grow_reads() -> Vec<usize> {
        vec![2]
    }
    const TAKES_WORDS: bool = true;
    fn of_words(words: Vec<Vec<u32>>) -> Grid {
        let mut words = words.into_iter();
        let (header, cells) = (words.next().unwrap(), words.next().unwrap());
        Grid::of_words(&header, cells)
    }
}

/// The declaration of the technique `dense_grid` (a node of its own, in `nodes/`), made here
/// once for it and for this type's generator [`node`].
pub fn technique() -> Node {
    let kept = kept::node::<Grid>(
        crate::edges::the_world::port(In::changes).reads("volume").strategies(crate::edges::the_world::strategy::stated()),
        voxel_volume::port(Out::volume).offers("empty").offers("empty_side"),
        Some(WGSL),
    );
    Node {
        knobs: vec![setting::size("brick", BRICK, (1.0, 64.0), "the side of a brick, in cells (rounded down to a power of two, at least 1)")],
        new: mr_core::instance_maker(|k| Box::new(Kept::new(Grid::empty(k.get("brick") as i32)))),
        ..kept
    }
}

/// The generator of voxel volumes with code on every device the technique has, for the checks where no
/// reference of a node type giving the type has code where the input is read (a GPU): the
/// technique `dense_grid` itself, its one declaration ([`technique`]), as a generator. It may be
/// trusted because it is that technique: its own check against its reference vouches for it.
pub fn node() -> Node {
    technique()
}

#[cfg(test)]
#[path = "../tests/dense_volume.rs"]
mod tests;
