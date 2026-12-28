use crate::edges::ray_query::{RayQuery, Set};
use crate::edges::voxel_volume;
use super::*;
use crate::edges::ray_query::{Full, Orientation, axis_hit, nearest_cell_in};
use mr_core::{No, Off, On};
use std::sync::Arc;

const CELLS: [[i32; 3]; 2] = [[0, 0, 1], [1, 1, 0]];

/// The hit of a ray in the bounds `[0, 2)` per axis holding [`CELLS`], by each walk, which
/// must be the bits of the reference's stepping.
fn cast(origin: [f32; 3], dir: [f32; 3]) -> Option<Hit<Full>> {
    let cells = CELLS.map(|c| (c, 1)).to_vec();
    let ray = Ray { origin, dir };
    let want = nearest_cell_in(&cells, &ray, Reach::to(1000.0), Rules::STEPPED, Full::NONE);
    let volume: voxel_volume::Value = Arc::new(voxel_volume::Given { bounds: ([0; 3], [2; 3]), cells });
    let plain = Walk::over(volume.clone(), 0, Off(Off(No)));
    let got: Option<Hit<Full>> = plain.cast(&ray, Reach::to(1000.0));
    let skipping = Walk::over(volume, 0, On(Off(No)));
    let skipping: Option<Hit<Full>> = skipping.cast(&ray, Reach::to(1000.0));
    let bits = |h: Option<Hit<Full>>| h.map(|h| (h.t.to_bits(), h.cell, h.part::<Orientation>().map(f32::to_bits)));
    assert_eq!(bits(got), bits(want), "{ray:?}");
    assert_eq!(bits(skipping), bits(want), "{ray:?}, skipping");
    got
}

/// A ray starting on the bounds' upper face z = 2: it is outside (each axis [lo, hi)), so
/// going down it enters [0, 0, 1] across that face at t = (2 - 2) / -1 = -0; going up, or
/// along the face, it never meets the bounds. On the lower face z = 0 it is inside.
#[test]
fn a_ray_starting_on_the_face_of_the_bounds() {
    assert_eq!(cast([0.5, 0.5, 2.0], [0.0, 0.0, -1.0]), Some(axis_hit(-0.0, [0, 0, 1], [0, 0, 1], 1)));
    assert_eq!(cast([0.5, 0.5, 2.0], [0.0, 0.0, 1.0]), None);
    assert_eq!(cast([0.5, 0.5, 2.0], [0.25, 0.0, 0.0]), None);
    assert_eq!(cast([1.5, 1.5, 0.0], [0.0, 0.0, 1.0]), Some(axis_hit(0.0, [1, 1, 0], [0, 0, 0], 1)));
}

/// Entering the bounds through an edge, x is crossed before y: from (3, 3, 0.5) along
/// (-1, -1, 0) at t = 1 into [1, 1, 0], last across y. From (1, -1, 1.5) along (-1, 1, 0)
/// at t = 1 the ray crosses x = 0, the bounds' own face, before it enters across y: a miss.
#[test]
fn a_ray_entering_the_bounds_through_an_edge() {
    assert_eq!(cast([3.0, 3.0, 0.5], [-1.0, -1.0, 0.0]), Some(axis_hit(1.0, [1, 1, 0], [0, 1, 0], 1)));
    assert_eq!(cast([1.0, -1.0, 1.5], [-1.0, 1.0, 0.0]), None);
}

/// Rays from a generator of fixed seed, a third of them on a grid of quarters (so that
/// faces are met at once), from inside and outside the bounds `[-1, 5)` of random cells:
/// the hits of the walk, plain and asking `empty` (of the volume's side and of the knob's),
/// are the reference's, bit by bit.
#[test]
fn random_rays_hit_what_the_references_stepping_hits() {
    let mut seed = 12345u64;
    let mut random = move || mr_seeded::below(&mut seed, 1000) as f32 / 1000.0;
    let rules = Rules::STEPPED;
    let bits = |h: Option<Hit<Full>>| h.map(|h| (h.t.to_bits(), h.cell, h.part::<Orientation>().map(f32::to_bits)));
    for k in 0..3000 {
        let mut cells: Vec<([i32; 3], u16)> = (0..40).map(|_| ([0; 3].map(|_| (random() * 6.0) as i32 - 1), 1)).collect();
        cells.sort_by_key(|c| (c.0[2], c.0[1], c.0[0]));
        cells.dedup_by_key(|c| c.0);
        let snap = |v: f32| if k % 3 == 0 { (v * 4.0).round() / 4.0 } else { v };
        let origin = [0; 3].map(|_| snap(random() * 12.0 - 3.0));
        let dir = [0; 3].map(|_| snap(random() * 2.0 - 1.0));
        let ray = Ray { origin, dir };
        let want = nearest_cell_in(&cells, &ray, Reach::to(1000.0), rules, Full::NONE);
        let volume: voxel_volume::Value = Arc::new(voxel_volume::Given { bounds: ([-1; 3], [5; 3]), cells });
        let plain: Option<Hit<Full>> = Walk::over(volume.clone(), 0, Off(Off(No))).cast(&ray, Reach::to(1000.0));
        let skipping: Option<Hit<Full>> = Walk::over(volume.clone(), 0, On(Off(No))).cast(&ray, Reach::to(1000.0));
        let sided: Option<Hit<Full>> = Walk::over(volume, 1 << (k % 3), On(Off(No))).cast(&ray, Reach::to(1000.0));
        assert_eq!(bits(sided), bits(want), "{ray:?}, side {}", 1 << (k % 3));
        assert_eq!(bits(plain), bits(want), "{ray:?}");
        assert_eq!(bits(skipping), bits(want), "{ray:?}, skipping");
    }
}

/// A volume stating its own side: every box asked `empty` (answering "cannot say").
struct Sided(i32, std::sync::Mutex<Vec<([i32; 3], [i32; 3])>>);

impl VoxelVolume for Sided {
    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        ([-20; 3], [20; 3])
    }
    fn material(&self, cell: [i32; 3]) -> u16 {
        (cell == [17, 3, -9]) as u16
    }
    fn empty(&self, lo: [i32; 3], hi: [i32; 3]) -> bool {
        self.1.lock().unwrap().push((lo, hi));
        false
    }
    fn empty_side(&self) -> i32 {
        self.0
    }
}

/// The skipping walk asks `empty` of aligned cubes of the side its volume states, or the
/// knob gives (rounded down to a power of two), each once as the ray enters it, and hits what the plain walk hits.
#[test]
fn it_asks_empty_of_cubes_of_the_side_its_volume_states() {
    let ray = Ray { origin: [-30.0, -1.3, 2.2], dir: [47.5, 4.8, -10.7] };
    for (states, knob, side) in [(1, 0, 1), (2, 0, 2), (8, 0, 8), (16, 0, 16), (8, 2, 2), (2, 16, 16), (8, 7, 4)] {
        let volume = Sided(states, Default::default());
        let plain: Option<Hit<Full>> = Walk::over(&volume, knob, Off(Off(No))).cast(&ray, Reach::to(1000.0));
        let skipping: Option<Hit<Full>> = Walk::over(&volume, knob, On(Off(No))).cast(&ray, Reach::to(1000.0));
        assert_eq!(skipping.map(|h| h.cell), Some([17, 3, -9]), "side {side}");
        assert_eq!(skipping.map(|h| h.cell), plain.map(|h| h.cell));
        let asked = volume.1.into_inner().unwrap();
        assert!(asked.len() > 1);
        for (lo, hi) in asked.iter() {
            assert!((0..3).all(|a| hi[a] - lo[a] == side && lo[a].rem_euclid(side) == 0), "{lo:?} {hi:?}");
        }
        let mut distinct = asked.clone();
        distinct.dedup();
        assert_eq!(distinct, asked, "each cube asked once");
    }
}
