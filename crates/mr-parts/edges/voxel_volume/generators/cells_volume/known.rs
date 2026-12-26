//! Known answers, derived by hand: a cell holds the material of its last change (0 empties
//! it); a cell never changed is empty; the bounds hold every non-empty cell; what it holds is each
//! non-empty cell once, by z, then y, then x.
use std::sync::Arc;

use crate::edges::{
    voxel_volume,
    the_world::geometry::{self, Change},
};
use mr_core::known::{Expect, Frame, Known, given};

/// The changes `changes`, then the materials `asked` of cells and all that is `held`.
fn frame(changes: Vec<([i32; 3], u16)>, asked: Vec<([i32; 3], u16)>, held: Vec<([i32; 3], u16)>) -> Frame {
    let value = |cells: Vec<([i32; 3], u16)>| -> geometry::Value { Arc::new(cells.into_iter().map(Change::from).collect()) };
    let expect = vec![Some(voxel_volume::answers(asked)), Some(Expect::stored(value(held))), None];
    Frame { inputs: vec![given(value(changes)), None], expect }
}

pub fn answers() -> Vec<Known> {
    vec![
        Known {
            name: "cells set, then one emptied and one changed",
            at: vec![],
            frames: vec![
                // Set [0,0,0] to 1 and [2,1,0] to 4; [1,0,0] and [5,5,5] never set.
                frame(vec![([0, 0, 0], 1), ([2, 1, 0], 4)], vec![([0, 0, 0], 1), ([2, 1, 0], 4), ([1, 0, 0], 0), ([5, 5, 5], 0)], vec![([0, 0, 0], 1), ([2, 1, 0], 4)]),
                // [2,1,0] emptied, [0,0,0] now 2.
                frame(vec![([2, 1, 0], 0), ([0, 0, 0], 2)], vec![([0, 0, 0], 2), ([2, 1, 0], 0)], vec![([0, 0, 0], 2)]),
            ],
        },
        Known {
            name: "negative coordinates",
            at: vec![],
            // Only [-3,0,-1] set, to 5; its neighbours and the origin empty.
            frames: vec![frame(vec![([-3, 0, -1], 5)], vec![([-3, 0, -1], 5), ([0, 0, 0], 0), ([-3, 1, -1], 0)], vec![([-3, 0, -1], 5)])],
        },
        Known {
            name: "what is held, whatever the order it came in",
            at: vec![],
            frames: vec![
                // Below z 0 first; of z 0, y 0 before y 2; of that row, x 1 before x 3.
                frame(
                    vec![([3, 0, 0], 1), ([0, 2, 0], 2), ([1, 0, 0], 3), ([9, 9, -1], 4)],
                    vec![],
                    vec![([9, 9, -1], 4), ([1, 0, 0], 3), ([3, 0, 0], 1), ([0, 2, 0], 2)],
                ),
                // Nothing changed: the same again, all of it.
                frame(vec![], vec![], vec![([9, 9, -1], 4), ([1, 0, 0], 3), ([3, 0, 0], 1), ([0, 2, 0], 2)]),
            ],
        },
    ]
}
