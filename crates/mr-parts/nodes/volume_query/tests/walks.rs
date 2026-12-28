use crate::edges::{
    ray_query::{self, Full, Hit, Reach, Rules, Set, nearest_cell_in},
    voxel_volume,
};
use mr_core::{
    Ray,
    known::{self, KnownRun, Known},
};
use std::sync::Arc;

type Asked = (Ray, Reach, Option<Hit<Full>>);

/// `v` moved `by` float steps.
fn nudged(v: f32, by: i32) -> f32 {
    (0..by.abs()).fold(v, |v, _| if by > 0 { v.next_up() } else { v.next_down() })
}

/// Cells around the edge through `corner` along axis `c`, within bounds two cells each way,
/// and rays passing that edge within a few float steps, each with the reference's hit. Half
/// the rays run diagonally, at one speed on the axes they move on; every third is asked from a
/// distance within a few float steps of the edge's, before it, at it or past it.
fn at_an_edge(corner: [i32; 3], c: usize, seed: &mut u64) -> (voxel_volume::Given, Vec<Asked>) {
    let mut random = |n: u32| mr_seeded::below(seed, n) as i32;
    let (a, b) = ((c + 1) % 3, (c + 2) % 3);
    let mut cells = vec![];
    for k in 0..4 {
        let mut cell = corner;
        cell[a] -= k & 1;
        cell[b] -= k >> 1;
        cell[c] += random(3) - 1;
        if random(2) == 0 {
            cells.push((cell, 1 + k as u16));
        }
    }
    cells.sort_by_key(|&(c, _)| [c[2], c[1], c[0]]);
    let rules = Rules::STEPPED;
    let asked = (0..64)
        .map(|k| {
            let mut target = corner.map(|v| v as f32);
            target[c] += random(1000) as f32 / 500.0 - 1.0;
            let diagonal = k % 2 == 0;
            let mut dir = [0; 3].map(|_| {
                let size = if diagonal { 1.0 } else { 0.25 + random(1000) as f32 / 1000.0 };
                if random(2) == 0 { size } else { -size }
            });
            if random(4) == 0 {
                dir[c] = 0.0;
            }
            let back = if diagonal { [0.5, 1.0, 0.25][random(3) as usize] } else { 0.25 + random(1000) as f32 / 600.0 };
            let mut origin = [0, 1, 2].map(|i| target[i] - dir[i] * back);
            let moved = if random(2) == 0 { a } else { b };
            origin[moved] = nudged(origin[moved], random(9) - 4);
            if !diagonal {
                dir = [0, 1, 2].map(|i| if dir[i] == 0.0 { 0.0 } else { target[i] - origin[i] });
            }
            let ray = Ray { origin, dir };
            let edge = if diagonal { back } else { 1.0 };
            let from = if k % 3 == 0 { nudged(edge, random(9) - 4) } else { 0.0 };
            let reach = Reach { from, to: 1000.0 };
            (ray, reach, nearest_cell_in(&cells, &ray, reach, rules, Full::NONE))
        })
        .collect();
    (voxel_volume::Given { bounds: (corner.map(|v| v - 2), corner.map(|v| v + 2)), cells }, asked)
}

/// A ray through the empty cell (0, 0, 0) that leaves it across x at t = 0.5 - 2^-25, just
/// before the y face (t = 0.5): the cell (-1, 0, 0) is next, though the y of the exit point
/// rounds to 1.
fn past_an_edge() -> (voxel_volume::Given, Vec<Asked>) {
    let cells = vec![([-1, 0, 0], 1)];
    let ray = Ray { origin: [0.5f32.next_down(), 0.5, 0.5], dir: [-1.0, 1.0, 0.0] };
    let rules = Rules::STEPPED;
    let want = nearest_cell_in(&cells, &ray, Reach::to(1000.0), rules, Full::NONE);
    assert!(want.is_some());
    (voxel_volume::Given { bounds: ([-1; 3], [5; 3]), cells }, vec![(ray, Reach::to(1000.0), want)])
}

/// Every technique of the type not lossy by design, found by the type and run natively:
/// its hits are the reference's stepping's for rays passing a cell's edge within a few float
/// steps, near the origin and at coordinates around 1000.
#[test]
fn every_query_hits_what_the_references_stepping_hits_at_edges() {
    let lib = crate::library();
    let made = lib.made();
    let walks: Vec<_> = made
        .of_type("volume_query")
        .filter(|p| !p.node.meta.contains(&("is", "reference")))
        .filter(|p| p.node.loss != mr_core::Loss::Design)
        .collect();
    assert!(!walks.is_empty());
    let mut seed = 12345u64;
    let mut cases = vec![past_an_edge()];
    for k in 0..300 {
        let base = [0, 1000, -1000][k / 3 % 3];
        let corner = [0; 3].map(|_| base + mr_seeded::below(&mut seed, 3) as i32 - 1);
        cases.push(at_an_edge(corner, k % 3, &mut seed));
    }
    let cases: Vec<Known> = cases
        .into_iter()
        .map(|(volume, asked)| {
            let volume: voxel_volume::Value = Arc::new(volume);
            let one_run = KnownRun { inputs: vec![known::given(volume)], expect: vec![Some(ray_query::known::answers(asked))] };
            Known { name: "rays at a cell's edge", at: vec![], runs: vec![one_run] }
        })
        .collect();
    let wrong: Vec<String> = walks
        .iter()
        .filter_map(|p| cases.iter().find_map(|k| known::run(&p.node, k).err()).map(|e| format!("{}: {e}", p.name)))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
