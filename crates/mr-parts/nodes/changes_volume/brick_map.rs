//! A storage in two levels: a top grid over the bricks (aligned cubes of 4 cells a side) the
//! bounds touch, each entry empty or naming a brick of 64 cells in a pool. A lookup goes down
//! both levels; with its type's cursor it remembers the brick it went down to last, so lookups
//! along a ray inside one brick skip the top level. It offers `empty` (brick by brick) and the
//! cursor.
//!
//! What a volume handed out makes it copy, where one is still held as changes come: the pool where
//! a cell changes (a word per cell of every brick it has a place for: 256 bytes a brick), and the
//! top level (a word per brick of the bounds) where a brick becomes empty or non-empty, each whole.
use std::sync::Arc;

use crate::edges::voxel_volume::{self, VoxelVolume};
use crate::nodes::changes_volume::{In, Out, kept::{self, Buffer, Extent, Layout}};
use mr_core::{Node, Cursor, CursorValue};

/// The box, and the bricks it touches.
#[derive(Clone, Copy, Default)]
struct Laid {
    /// The bounds of the non-empty cells: lowest cell and cells a side (none: zero). Within a
    /// batch, first those of the cells it leaves and the ones it brings.
    min: [i32; 3],
    size: [i32; 3],
    /// The bricks the box touches: the lowest (a cell's coordinates divided by 4, rounded
    /// down) and how many a side.
    bmin: [i32; 3],
    bsize: [i32; 3],
}

impl Laid {
    /// The place of brick `b` in the top level.
    fn brick(&self, b: [i32; 3]) -> Option<usize> {
        let r = [0, 1, 2].map(|i| b[i] - self.bmin[i]);
        (0..3)
            .all(|i| r[i] >= 0 && r[i] < self.bsize[i])
            .then(|| ((r[2] * self.bsize[1] + r[1]) * self.bsize[0] + r[0]) as usize)
    }
}

/// The volume: what lookups read of the storage, owned with whoever else holds it.
#[derive(Clone, Default)]
pub struct Bricks {
    laid: Laid,
    /// Per brick, row by row: 0 if empty, else 1 + its place in `pool`.
    top: Arc<[u32]>,
    /// 64 materials per place, row by row inside its brick; a free place is all zero.
    pool: Arc<Vec<u32>>,
}

/// The storage: its volume, and what only the changes read.
#[derive(Default)]
pub struct BrickMap {
    volume: Bricks,
    /// Per place in the pool, its non-empty cells (0: free).
    counts: Vec<u32>,
    /// The free places of the pool, reused before it grows.
    free: Vec<u32>,
    /// Words of the top level and the pool written by changes (re-laying the top level not counted).
    touched: u64,
    /// The bounds of the non-empty cells.
    extent: Extent,
}

/// Where the last lookup went down to: the brick and `known` = 1 + its top entry (0: none
/// yet). All zero words: the start.
#[derive(Clone, Copy)]
struct At {
    brick: [i32; 3],
    known: u32,
}

impl CursorValue for At {
    const WORDS: usize = 4;
    fn load(w: &[u32]) -> At {
        At { brick: [w[0] as i32, w[1] as i32, w[2] as i32], known: w[3] }
    }
    fn store(self, w: &mut [u32]) {
        w[..3].copy_from_slice(&self.brick.map(|v| v as u32));
        w[3] = self.known;
    }
}

impl Bricks {
    /// The box set to `min` and `size` (holding every non-empty cell); the top level laid
    /// anew, entry by entry, only where the bricks it touches change. The pool stays as it is.
    fn relay(&mut self, min: [i32; 3], size: [i32; 3]) {
        let bmin = min.map(|v| v >> 2);
        let last = |a: usize| (min[a] + size[a] - 1) >> 2;
        let bsize = [0, 1, 2].map(|a| if size[a] == 0 { 0 } else { last(a) - bmin[a] + 1 });
        (self.laid.min, self.laid.size) = (min, size);
        if (bmin, bsize) == (self.laid.bmin, self.laid.bsize) {
            return;
        }
        let mut top = vec![0; (bsize[0] * bsize[1] * bsize[2]) as usize];
        for z in 0..bsize[2] {
            for y in 0..bsize[1] {
                for x in 0..bsize[0] {
                    let b = [bmin[0] + x, bmin[1] + y, bmin[2] + z];
                    top[((z * bsize[1] + y) * bsize[0] + x) as usize] = self.entry(b);
                }
            }
        }
        (self.laid.bmin, self.laid.bsize, self.top) = (bmin, bsize, top.into());
    }

    /// The top level's entry of brick `b` (0: empty).
    fn entry(&self, b: [i32; 3]) -> u32 {
        self.laid.brick(b).map_or(0, |i| self.top[i])
    }

    /// The material of `cell` in the brick of entry `e`.
    fn cell(&self, e: u32, cell: [i32; 3]) -> u16 {
        if e == 0 { 0 } else { self.pool[(e as usize - 1) * 64 + local(cell)] as u16 }
    }

    /// The cursor at brick `b`, gone down to anew unless it is there already.
    fn at(&self, b: [i32; 3], at: &mut Cursor) -> At {
        let c: At = at.get();
        if c.known != 0 && c.brick == b {
            return c;
        }
        let c = At { brick: b, known: 1 + self.entry(b) };
        at.put(c);
        c
    }
}

/// A cell's place inside its brick.
fn local(c: [i32; 3]) -> usize {
    let l = c.map(|v| (v & 3) as usize);
    (l[2] * 4 + l[1]) * 4 + l[0]
}

impl VoxelVolume for Bricks {
    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        (self.laid.min, [0, 1, 2].map(|a| self.laid.min[a] + self.laid.size[a]))
    }
    fn material(&self, cell: [i32; 3]) -> u16 {
        self.cell(self.entry(cell.map(|v| v >> 2)), cell)
    }
    /// Every brick the box meets inside the bounds is empty.
    fn empty(&self, lo: [i32; 3], hi: [i32; 3]) -> bool {
        let (blo, bhi) = self.bounds();
        let (a, b) = ([0, 1, 2].map(|i| lo[i].max(blo[i])), [0, 1, 2].map(|i| hi[i].min(bhi[i])));
        if (0..3).any(|i| b[i] <= a[i]) {
            return true;
        }
        let (p, q) = (a.map(|v| v >> 2), b.map(|v| (v - 1) >> 2));
        (p[2]..=q[2]).all(|z| (p[1]..=q[1]).all(|y| (p[0]..=q[0]).all(|x| self.entry([x, y, z]) == 0)))
    }
    fn material_at(&self, cell: [i32; 3], at: &mut Cursor) -> u16 {
        let c = self.at(cell.map(|v| v >> 2), at);
        self.cell(c.known - 1, cell)
    }
    /// A box that is one brick resumes from the cursor; any other is asked anew.
    fn empty_at(&self, lo: [i32; 3], hi: [i32; 3], at: &mut Cursor) -> bool {
        let b = lo.map(|v| v >> 2);
        if (0..3).any(|i| hi[i] - lo[i] != 4 || b[i] << 2 != lo[i]) {
            return self.empty(lo, hi);
        }
        self.at(b, at).known == 1
    }
}

/// The volume's functions in WGSL from the words [`Layout::words`] gives. Bindings: min and
/// size, lowest brick and bricks a side; the top level; the pool.
const WGSL: &str = "
@group(0) @binding($bind.0) var<storage, read_write> $self.box: array<i32, 12>;
@group(0) @binding($bind.1) var<storage, read_write> $self.top: array<u32>;
@group(0) @binding($bind.2) var<storage, read_write> $self.pool: array<u32>;
struct $self.volume.cursor { brick: vec3<i32>, known: u32 }
fn $self.entry(b: vec3<i32>) -> u32 {
    let r = b - vec3<i32>($self.box[6], $self.box[7], $self.box[8]);
    let n = vec3<i32>($self.box[9], $self.box[10], $self.box[11]);
    if (any(r < vec3<i32>(0)) || any(r >= n)) { return 0u; }
    return $self.top[u32((r.z * n.y + r.y) * n.x + r.x)];
}
fn $self.cell(e: u32, cell: vec3<i32>) -> u32 {
    if (e == 0u) { return 0u; }
    let l = cell & vec3<i32>(3);
    return $self.pool[(e - 1u) * 64u + u32((l.z * 4 + l.y) * 4 + l.x)];
}
fn $self.at(b: vec3<i32>, at: ptr<function, $self.volume.cursor>) {
    if ((*at).known == 0u || any((*at).brick != b)) {
        *at = $self.volume.cursor(b, 1u + $self.entry(b));
    }
}
fn $self.volume.bounds_min() -> vec3<i32> {
    return vec3<i32>($self.box[0], $self.box[1], $self.box[2]);
}
fn $self.volume.bounds_max() -> vec3<i32> {
    return $self.volume.bounds_min() + vec3<i32>($self.box[3], $self.box[4], $self.box[5]);
}
fn $self.volume.material(cell: vec3<i32>) -> u32 {
    return $self.cell($self.entry(cell >> vec3<u32>(2u)), cell);
}
fn $self.volume.empty(lo: vec3<i32>, hi: vec3<i32>) -> bool {
    let a = max(lo, $self.volume.bounds_min());
    let b = min(hi, $self.volume.bounds_max());
    if (any(b <= a)) { return true; }
    let p = a >> vec3<u32>(2u);
    let q = (b - vec3<i32>(1)) >> vec3<u32>(2u);
    for (var z = p.z; z <= q.z; z++) {
        for (var y = p.y; y <= q.y; y++) {
            for (var x = p.x; x <= q.x; x++) {
                if ($self.entry(vec3<i32>(x, y, z)) != 0u) { return false; }
            }
        }
    }
    return true;
}
fn $self.volume.material_at(cell: vec3<i32>, at: ptr<function, $self.volume.cursor>) -> u32 {
    $self.at(cell >> vec3<u32>(2u), at);
    return $self.cell((*at).known - 1u, cell);
}
fn $self.volume.empty_at(lo: vec3<i32>, hi: vec3<i32>, at: ptr<function, $self.volume.cursor>) -> bool {
    let b = lo >> vec3<u32>(2u);
    if (any(hi - lo != vec3<i32>(4)) || any((b << vec3<u32>(2u)) != lo)) { return $self.volume.empty(lo, hi); }
    $self.at(b, at);
    return (*at).known == 1u;
}
";

impl Layout for BrickMap {
    type Volume = Bricks;
    #[inline]
    fn volume(&self) -> Bricks {
        self.volume.clone()
    }
    /// The box just holding `lo` to `hi` and the cells held.
    fn reach(&mut self, lo: [i32; 3], hi: [i32; 3]) {
        let (min, size) = self.extent.reaching(lo, hi);
        self.volume.relay(min, size);
    }
    /// Per change its cell's word in the pool, and the brick's top entry where the brick becomes
    /// empty or non-empty (its place freed or taken).
    fn apply(&mut self, changes: impl Iterator<Item = ([i32; 3], u16)>) {
        let laid = self.volume.laid;
        let (mut top, mut pool) = (Buffer::of(&mut self.volume.top), Buffer::of(&mut self.volume.pool));
        for (cell, m) in changes {
            let Some(b) = laid.brick(cell.map(|v| v >> 2)) else { continue };
            let e = top[b] as usize;
            let old = if e == 0 { 0 } else { pool[(e - 1) * 64 + local(cell)] as u16 };
            if old == m {
                continue;
            }
            if (old == 0) != (m == 0) {
                self.extent.count(cell, m != 0);
            }
            let place = if e != 0 {
                e - 1
            } else {
                let place = self.free.pop().map_or_else(
                    || {
                        pool.write().extend([0; 64]);
                        self.counts.push(0);
                        self.counts.len() - 1
                    },
                    |p| p as usize,
                );
                top.write()[b] = place as u32 + 1;
                self.touched += 1;
                place
            };
            pool.write()[place * 64 + local(cell)] = m as u32;
            self.touched += 1;
            if old == 0 {
                self.counts[place] += 1;
            } else if m == 0 {
                self.counts[place] -= 1;
                if self.counts[place] == 0 {
                    top.write()[b] = 0;
                    self.free.push(place as u32);
                    self.touched += 1;
                }
            }
        }
    }
    /// The box shrunk to the cells' bounds.
    fn settle(&mut self) {
        let (min, size) = self.extent.bounds();
        self.volume.relay(min, size);
    }
    fn words(&self) -> Vec<Vec<u32>> {
        let Bricks { laid, top, pool } = &self.volume;
        let header = [laid.min, laid.size, laid.bmin, laid.bsize].concat().into_iter().map(|v| v as u32).collect();
        vec![header, top.to_vec(), pool.to_vec()]
    }
}

pub fn node() -> Node {
    kept::node::<BrickMap>(
        crate::edges::the_world::port(In::changes).reads("volume").strategies(crate::edges::the_world::strategy::stated()),
        voxel_volume::port(Out::volume).offers("empty").offers("cursor"),
        Some(WGSL),
    )
}

#[cfg(test)]
#[path = "tests/brick_map.rs"]
mod tests;
