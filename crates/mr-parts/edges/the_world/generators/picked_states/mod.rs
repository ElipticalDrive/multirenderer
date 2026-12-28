//! A generator of what one side of a world's edge asks of the other, for the checks of components:
//! each frame one of the states picked by hand below, naming boxes of cells about the worlds the
//! geometry's generators make. `seed` chooses where among them it starts.
use crate::boxes::Cuboid;
use crate::edges::the_world::world_state::{self, Entry, Hints, Mark, State};
use crate::picked;
use crate::nodes::state_source::Out;
use mr_core::{Component, FnDecl};

/// Why a state is there, the side of the cubes its next cells are named by, and its boxes.
type Stated = (&'static str, u32, Vec<(Mark, Cuboid)>);

/// The states, each with why it is there.
fn states() -> picked::Cases<world_state::Value> {
    use Mark::{Held, LetGo, MayHold, Wanted};
    // What lies below the origin along z, and above it.
    let (low, high) = (([-70, -65, -90], [71, 64, -2]), ([-70, -65, 3], [71, 64, 33]));
    let boxes: Vec<Stated> = vec![
        ("a box of odd sides across the origin", 1, vec![(Wanted, ([-3, -5, -1], [4, 2, 6]))]),
        ("all of the world and more", 0, vec![(Wanted, ([-70, -65, -90], [71, 64, 33]))]),
        ("a box aligned to parts of 4 and 8 cells, all else left", 16, vec![(Wanted, ([-8, -8, -8], [0, 8, 8]))]),
        ("one cell", 3, vec![(Wanted, ([0; 3], [1; 3]))]),
        ("no box: nothing is asked for", 0, vec![]),
        ("a plate one cell thick, ending within the world, what is below held, what is above maybe", 8, vec![(Wanted, ([-10, -4, -9], [7, -3, 3])), (Held, low), (MayHold, high)]),
        ("a box where no cell is, all below of no need", 4, vec![(Wanted, ([40, 41, 42], [47, 44, 43])), (LetGo, low)]),
        ("all numbers a cell has, no unit stated", 0, vec![(Wanted, ([i32::MIN; 3], [i32::MAX; 3]))]),
        ("a box of no extent on one axis, and one turned about, its end before its beginning", 5, vec![(Wanted, ([-4, 1, -4], [4, 1, 4])), (Wanted, ([5; 3], [-5; 3]))]),
        ("two boxes that meet, a cell of both given once, but what is held of them", 5, vec![(Wanted, ([-1, -2, -7], [8, 9, 2])), (Wanted, ([-9; 3], [9; 3])), (Held, low), (LetGo, high)]),
        ("boxes held, none wanted: what changes there alone", 16, vec![(Held, low), (Held, high)]),
    ];
    let entry = |(mark, (lo, hi))| Entry { lo, hi, info: 0, priority: 1.0, mark, as_of: 0 };
    let state = |k: usize, unit, of: Vec<(Mark, Cuboid)>| {
        let hints = Hints { unit, ..Hints::default() };
        State { serial: k as u32 + 1, as_of: 3 * k as u32, hints, entries: of.into_iter().map(entry).collect() }
    };
    let stated = boxes.into_iter().enumerate().map(|(k, (why, unit, of))| (why, state(k, unit, of).value()));
    stated.chain([("nothing stated", world_state::Value::default())]).collect()
}

pub type Is<'s> = crate::nodes::state_source::StateSource<'s>;

pub fn component() -> Component {
    picked::component(
        "What is asked of a world's edge picked by hand, a state a frame.",
        world_state::port(Out::state),
        FnDecl { apis: vec!["scalar"], ..picked::give(mr_core::Out::Emit) },
        1.0,
        vec![],
        |_| states(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_meets_every_state() {
        picked::holds(&states());
        assert!(states().iter().all(|(why, s)| s.state().is_some() || *why == "nothing stated"));
    }
}
