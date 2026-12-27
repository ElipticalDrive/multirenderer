//! Known answers, derived by hand, for pieces of 4 cells a side.
use std::sync::Arc;

use crate::edges::the_world::{
    geometry::{self, Change},
    world_state::{self, Cuboid, Entry, Mark, State},
};
use mr_core::known::{Expect, Frame, Known, given};

type Cells = Vec<([i32; 3], u16)>;

fn cells(of: Cells) -> geometry::Value {
    Arc::new(of.into_iter().map(Change::from).collect())
}

/// The state number `serial` as of `as_of`, of `boxes` marked `mark` as of `each`, the first of
/// the highest priority, 0.
fn state(serial: u32, as_of: u32, each: u32, mark: Mark, boxes: Vec<Cuboid>) -> world_state::Value {
    let entry = |(k, (lo, hi)): (usize, Cuboid)| Entry { lo, hi, info: 0, priority: 0.0 - k as f32, mark, as_of: each };
    State { serial, as_of, entries: boxes.into_iter().enumerate().map(entry).collect(), ..State::default() }.value()
}

/// Of a run: its changes, what the storage gives of the box asked for before, the number of the
/// asking that answers, and what is asked of the node (none: nothing bound); then what the node is to
/// give: what it asks for, what it gave so far and the piece.
type Run = (Cells, Cells, u32, Option<world_state::Value>, [world_state::Value; 2], Cells);

fn frame((changes, held, answers, asked, [asks, whole], piece): Run) -> Frame {
    Frame {
        inputs: vec![given(cells(changes)), given(cells(held)), given(state(answers, 0, 0, Mark::Held, vec![])), asked.and_then(given)],
        expect: vec![Some(Expect::stored(asks)), Some(Expect::stored(cells(piece))), Some(Expect::stored(whole))],
    }
}

pub fn answers() -> Vec<Known> {
    let all = ([i32::MIN; 3], [i32::MAX; 3]);
    let wanted = |serial, as_of, boxes| state(serial, as_of, 0, Mark::Wanted, boxes);
    let done = |serial, as_of, boxes| state(serial, as_of, as_of, Mark::Given, boxes);
    // Cells in three cubes of 4: about the origin, one below it along x, one far off along z.
    let first = vec![([1, 0, 3], 5), ([-1, 0, 0], 6), ([0, 0, 400], 7), ([2, 2, 2], 8)];
    let (below, origin, far) = (([-4, 0, 0], [0, 4, 4]), ([0; 3], [4; 3]), ([0, 0, 400], [4, 4, 404]));
    // A box of 3 cells along x from -1 to 2, so cut at 0, one cell high; and one about the far cell.
    let (row, about) = (([-1, 0, 0], [2, 1, 4]), ([0, 0, 398], [1, 1, 402]));
    vec![
        Known {
            name: "everything, cube by cube, and the changes after",
            at: vec![("piece", "4")],
            frames: vec![
                // By z, y, x: the cube below first, which nothing answers yet.
                frame((first.clone(), vec![], 0, None, [wanted(1, 1, vec![below]), done(1, 1, vec![])], vec![])),
                // It comes, its one cell cleared since: given so, and a piece no more. One of a cube
                // to come changed, left to it.
                frame((
                    vec![([-1, 0, 0], 0), ([1, 0, 3], 9), ([1, 1, 401], 3)],
                    vec![([-1, 0, 0], 6)],
                    1,
                    None,
                    [wanted(2, 2, vec![origin]), done(2, 2, vec![])],
                    vec![([-1, 0, 0], 0)],
                )),
                // Not come yet: asked for still, under the number it was; what changes of it waits.
                frame((vec![([2, 2, 2], 5)], vec![], 1, None, [wanted(2, 3, vec![origin]), done(3, 3, vec![])], vec![])),
                frame((
                    vec![],
                    vec![([2, 2, 2], 8), ([1, 0, 3], 9)],
                    2,
                    None,
                    [wanted(4, 3, vec![far]), done(4, 3, vec![origin])],
                    vec![([1, 0, 3], 9), ([2, 2, 2], 5)],
                )),
                // The last cube, so all of it is given; a change to what was given goes on.
                frame((
                    vec![([2, 2, 2], 1)],
                    vec![([0, 0, 400], 7), ([1, 1, 401], 3)],
                    4,
                    None,
                    [wanted(5, 4, vec![]), done(5, 4, vec![all])],
                    vec![([0, 0, 400], 7), ([1, 1, 401], 3), ([2, 2, 2], 1)],
                )),
                frame((vec![([2, 2, 2], 4)], vec![], 5, None, [wanted(6, 5, vec![]), done(6, 5, vec![all])], vec![([2, 2, 2], 4)])),
            ],
        },
        Known {
            name: "the boxes asked for, cut at the cubes",
            at: vec![("piece", "4")],
            frames: vec![
                frame((first, vec![], 0, Some(wanted(1, 0, vec![row])), [wanted(1, 1, vec![([-1, 0, 0], [0, 1, 4])]), done(1, 1, vec![])], vec![])),
                // A cell of a cube given, outside the box: not of what was given. The state states
                // nothing: what was asked stands.
                frame((
                    vec![([-1, 1, 0], 2)],
                    vec![([-1, 0, 0], 6)],
                    1,
                    Some(world_state::Value::default()),
                    [wanted(2, 2, vec![([0, 0, 0], [2, 1, 4])]), done(2, 2, vec![([-1, 0, 0], [0, 1, 4])])],
                    vec![([-1, 0, 0], 6)],
                )),
                // Another box asked for beside it: the first keeps its place, all of it given.
                frame((
                    vec![],
                    vec![([1, 0, 3], 5)],
                    2,
                    Some(wanted(2, 0, vec![row, about])),
                    [State { serial: 3, as_of: 2, entries: vec![Entry { lo: [0, 0, 400], hi: [1, 1, 402], info: 0, priority: -1.0, mark: Mark::Wanted, as_of: 0 }], ..State::default() }.value(), done(3, 2, vec![row])],
                    vec![([1, 0, 3], 5)],
                )),
                frame((vec![], vec![([0, 0, 400], 7)], 3, Some(world_state::Value::default()), [wanted(4, 2, vec![]), done(4, 2, vec![row, about])], vec![([0, 0, 400], 7)])),
                // None asked for: nothing is given, nor given again.
                frame((vec![([1, 0, 3], 0)], vec![], 4, Some(wanted(3, 0, vec![])), [wanted(5, 3, vec![]), done(5, 3, vec![])], vec![([1, 0, 3], 0)])),
                frame((vec![([1, 0, 3], 4)], vec![], 5, Some(wanted(3, 0, vec![])), [wanted(6, 4, vec![]), done(6, 4, vec![])], vec![])),
            ],
        },
    ]
}
