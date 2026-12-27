//! Known answers, derived by hand: a cell holds the material of its last change (0 empties
//! it); a cell never changed is empty; the bounds hold every non-empty cell; what it holds is each
//! non-empty cell once, by z, then y, then x, then what changed that its reader may hold otherwise.
//! Asked for in pieces, it gives those cells of what is wanted that are not held, every change to
//! what is held, and where its next cells lie.
use std::sync::Arc;

use crate::edges::{
    voxel_volume,
    the_world::{geometry::{self, Change}, world_state::{self, Cuboid, Entry, Mark, State}},
};
use mr_core::known::{Expect, Frame, Known, given};

/// The changes `changes`, then the materials `asked` of cells and all that is `held`.
fn frame(changes: Vec<([i32; 3], u16)>, asked: Vec<([i32; 3], u16)>, held: Vec<([i32; 3], u16)>) -> Frame {
    let value = |cells: Vec<([i32; 3], u16)>| -> geometry::Value { Arc::new(cells.into_iter().map(Change::from).collect()) };
    let expect = vec![Some(voxel_volume::answers(asked)), Some(Expect::stored(value(held))), None];
    Frame { inputs: vec![given(value(changes)), None], expect }
}

/// The changes `changes` while `asked` is asked for, boxes and what is said of them, by cubes of 4;
/// then what is `held` of it, and the box the next cells lie in.
fn piece(changes: Vec<([i32; 3], u16)>, asked: &[(Cuboid, Mark)], held: Vec<([i32; 3], u16)>, next: Option<Cuboid>) -> Frame {
    let entry = |(lo, hi): Cuboid, mark, as_of| Entry { lo, hi, info: 0, priority: 0.0, mark, as_of };
    let of = |hints, entries| State { serial: 3, as_of: 2, hints, entries }.value();
    let hints = world_state::Hints { unit: 4, ..world_state::Hints::default() };
    let given_boxes = asked.iter().filter(|a| a.1 == Mark::Wanted).map(|a| entry(a.0, Mark::Given, 2));
    let state = given_boxes.chain(next.map(|b| entry(b, Mark::Held, 2))).collect();
    let mut frame = frame(changes, vec![], held);
    frame.inputs[1] = given(of(hints, asked.iter().map(|a| entry(a.0, a.1, 0)).collect()));
    frame.expect[2] = Some(Expect::stored(of(world_state::Hints::default(), state)));
    frame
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
                frame(vec![([2, 1, 0], 0), ([0, 0, 0], 2)], vec![([0, 0, 0], 2), ([2, 1, 0], 0)], vec![([0, 0, 0], 2), ([2, 1, 0], 0)]),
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
        Known {
            name: "asked for in pieces",
            at: vec![],
            frames: {
                let (first, second, third) = (([0; 3], [4; 3]), ([4, 0, 0], [8, 4, 4]), ([-4, 8, 4], [0, 12, 8]));
                vec![
                    // A cell in each of three cubes; the first wanted, the second next: before the
                    // third, which is of a higher z.
                    piece(
                        vec![([-1, 9, 5], 3), ([5, 0, 0], 2), ([1, 1, 1], 1)],
                        &[(first, Mark::Wanted)],
                        vec![([1, 1, 1], 1)],
                        Some(second),
                    ),
                    // The first held: its new cell and its cleared one come. Of the second, wanted,
                    // the cell, and that another was cleared; of the third no change yet.
                    piece(
                        vec![([1, 1, 1], 0), ([2, 0, 0], 4), ([6, 0, 0], 0), ([-1, 9, 6], 0)],
                        &[(first, Mark::Held), (second, Mark::Wanted)],
                        vec![([5, 0, 0], 2), ([1, 1, 1], 0), ([2, 0, 0], 4), ([6, 0, 0], 0)],
                        Some(third),
                    ),
                    // Nobody has need of the third: nothing is left.
                    piece(vec![], &[(first, Mark::Held), (second, Mark::Wanted), (third, Mark::LetGo)], vec![([5, 0, 0], 2)], None),
                    // Nothing wanted: the changes to what is held alone.
                    piece(vec![([5, 0, 0], 7), ([-1, 9, 5], 0)], &[(first, Mark::Held), (second, Mark::Held)], vec![([5, 0, 0], 7)], None),
                ]
            },
        },
    ]
}
