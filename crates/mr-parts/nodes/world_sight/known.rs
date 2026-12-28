//! Known answers of the type, derived by hand: rays along +z from z = -2, unit directions, so a ray comes into
//! the cell at z = k at the distance k + 2 (0 for the one it starts in), and its priority is
//! 1 / (1 + that).
use std::sync::Arc;

use crate::edges::{
    camera::{self, Camera, Cast, Cone},
    camera_data::View,
    the_world::world_state::{Entry, Mark, State},
    view_reach,
    voxel_volume::{self, Given as Cells},
};
use mr_core::known::{Expect, KnownRun, Known, given};
use mr_core::Ray;

/// A camera whose pixel (i, j) looks along +z from (i + 0.5, j + 0.5, -2).
struct Along;

impl Camera for Along {
    fn ray(&self, px: [u32; 2], _: [u32; 2]) -> Cast {
        let ray = Ray { origin: [px[0] as f32 + 0.5, px[1] as f32 + 0.5, -2.0], dir: [0.0, 0.0, 1.0] };
        Cast { ray, cone: Cone { width: 0.0, spread: 0.0 } }
    }
}

/// What a source tells by its value 7: of each box, whether it gave it.
fn told(boxes: &[([i32; 3], [i32; 3], Mark)]) -> State {
    let entry = |&(lo, hi, mark)| Entry { lo, hi, info: 0, priority: 0.0, mark, as_of: 5 };
    State { serial: 7, as_of: 3, entries: boxes.iter().map(entry).collect(), ..State::default() }
}

/// The state of number `serial` made of the source's value `as_of`: the cubes of `side` cells at `lo`, each
/// come into at `t`.
fn seen(serial: u32, as_of: u32, side: i32, cubes: &[([i32; 3], f32)]) -> State {
    let entry = |&(lo, t): &([i32; 3], f32)| Entry { lo, hi: lo.map(|c| c + side), info: 0, priority: 1.0 / (1.0 + t), mark: Mark::Seen, as_of };
    State { serial, as_of, entries: cubes.iter().map(entry).collect(), ..State::default() }
}

/// A run of a view `w` wide and 1 high, over cells of which each is the wall of a pixel.
fn run(w: u32, cells: &[[i32; 3]], told: Option<State>, want: State) -> KnownRun {
    let camera: camera::Value = Arc::new(Along);
    let volume: voxel_volume::Value = Arc::new(Cells { bounds: ([0; 3], [2, 1, 9]), cells: cells.iter().map(|&c| (c, 1)).collect() });
    KnownRun {
        inputs: vec![given(camera), given(View { w, h: 1, ..View::EMPTY }), given(volume), told.and_then(|t| given(t.value())), given(view_reach::held(1000.0))],
        expect: vec![Some(Expect::stored(want.value()))],
    }
}

/// The answers, each at the settings `at` too: those at which a technique casts every pixel's ray.
pub fn answers(at: &[(&'static str, &'static str)]) -> Vec<Known> {
    let case = |name, side, runs| Known { name, at: std::iter::once(("side", side)).chain(at.iter().copied()).collect(), runs };
    let column = |to: i32| -> Vec<([i32; 3], f32)> { (-2..=to).map(|z| ([0, 0, z], (z + 2) as f32)).collect() };
    let walls = [[0, 0, 1], [0, 0, 4]];
    let far = told(&[([0, 0, 4], [1, 1, 5], Mark::Given), ([0, 0, 0], [1, 1, 3], Mark::NotNow)]);
    let both = told(&[([0, 0, 4], [1, 1, 5], Mark::Given), ([-3, 0, 0], [1, 2, 2], Mark::Given)]);
    vec![
        // The first of two walls ends it, the cell it stands in seen too; the second run's state is
        // the second said.
        case("a wall hides what is behind it", "1", vec![
            run(1, &walls, None, seen(1, 0, 1, &column(1))),
            run(1, &walls[1..], None, seen(2, 0, 1, &column(4))),
        ]),
        // Of the first wall it is told that it cannot be had now: a stand-in. Given, it hides.
        case("what was not given hides nothing", "1", vec![
            run(1, &walls, Some(far), seen(1, 7, 1, &column(4))),
            run(1, &walls, Some(both), seen(2, 7, 1, &column(1))),
        ]),
        // Cubes of 4: the one at z = -4 it starts in, the one at 0 come into at 2, holding the wall.
        case("boxes of a side", "4", vec![run(1, &walls, None, seen(1, 0, 4, &[([0, 0, -4], 0.0), ([0, 0, 0], 2.0)]))]),
        // Pixel 0's wall is at z = 0, pixel 1's at z = 4: of cubes of 4 both rays come into the first
        // two, pixel 1's alone into the third, at 6.
        case("what any ray sees, once", "4", vec![
            run(2, &[[0, 0, 0], [1, 0, 4]], None, seen(1, 0, 4, &[([0, 0, -4], 0.0), ([0, 0, 0], 2.0), ([0, 0, 4], 6.0)])),
        ]),
        case("a view of no pixels sees nothing", "4", vec![run(0, &walls, None, seen(1, 0, 4, &[]))]),
    ]
}
