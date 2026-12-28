//! Known answers, derived by hand: every side of a non-empty cell whose neighbour across that
//! side is empty, with the cell's material; cells keep their material from run to run.
use std::sync::Arc;

use crate::edges::{
    faces::{self, Face},
    the_world::volume::{self, Change},
};
use mr_core::known::{KnownRun, Known, given};

const SIDES: [[i8; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

/// The sides of `cell` with the normals `sides`.
fn sides(cell: [i32; 3], material: u16, sides: &[[i8; 3]]) -> Vec<Face> {
    sides.iter().map(|&normal| Face { cell, normal, material }).collect()
}

fn run(changes: Vec<([i32; 3], u16)>, faces: Vec<Face>) -> KnownRun {
    let changes: volume::Value = Arc::new(changes.into_iter().map(|(cell, material)| Change { cell, material }).collect());
    KnownRun { inputs: vec![given(changes)], expect: vec![Some(faces::known::answers(faces))] }
}

pub fn answers() -> Vec<Known> {
    let all_but = |n: [i8; 3]| SIDES.iter().copied().filter(|&s| s != n).collect::<Vec<_>>();
    vec![
        Known {
            name: "a cell, a neighbour hiding one side of each, the first removed",
            at: vec![],
            runs: vec![
                // A [0,0,0] (1) alone: its six sides.
                run(vec![([0, 0, 0], 1)], sides([0, 0, 0], 1, &SIDES)),
                // B [1,0,0] (2) added: A's +x and B's -x face each other; the other ten remain.
                run(vec![([1, 0, 0], 2)], [sides([0, 0, 0], 1, &all_but([1, 0, 0])), sides([1, 0, 0], 2, &all_but([-1, 0, 0]))].concat()),
                // A removed: B's six sides.
                run(vec![([0, 0, 0], 0)], sides([1, 0, 0], 2, &SIDES)),
            ],
        },
        Known {
            name: "cells meeting only along an edge hide nothing",
            at: vec![],
            // [0,0,0] and [1,1,0] (3) share an edge, no side: all twelve sides.
            runs: vec![run(vec![([0, 0, 0], 3), ([1, 1, 0], 3)], [sides([0, 0, 0], 3, &SIDES), sides([1, 1, 0], 3, &SIDES)].concat())],
        },
    ]
}
