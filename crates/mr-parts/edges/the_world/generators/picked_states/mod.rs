//! A generator of what one side of a world's edge asks of the other, for the checks of components:
//! each frame one of the states picked by hand below, naming boxes of cells about the worlds the
//! geometry's generators make. `seed` chooses where among them it starts.
use crate::edges::the_world::world_state::{self, Cuboid, Entry, Mark, State};
use crate::picked;
use crate::nodes::state_source::Out;
use mr_core::{Component, FnDecl};

/// The states, each with why it is there.
fn states() -> picked::Cases<world_state::Value> {
    let boxes: Vec<(&'static str, Vec<Cuboid>)> = vec![
        ("a box of odd sides across the origin", vec![([-3, -5, -1], [4, 2, 6])]),
        ("all of the world and more", vec![([-70, -65, -90], [71, 64, 33])]),
        ("a box aligned to parts of 4 and 8 cells", vec![([-8, -8, -8], [0, 8, 8])]),
        ("one cell", vec![([0; 3], [1; 3])]),
        ("no box: nothing is asked for", vec![]),
        ("a plate one cell thick, ending within the world", vec![([-10, -4, -9], [7, -3, 3])]),
        ("a box where no cell is", vec![([40, 41, 42], [47, 44, 43])]),
        ("all numbers a cell has", vec![([i32::MIN; 3], [i32::MAX; 3])]),
        ("a box of no extent on one axis", vec![([-4, 1, -4], [4, 1, 4])]),
        ("two boxes, the first alone the one asked for", vec![([-1, -2, -7], [8, 9, 2]), ([-9; 3], [9; 3])]),
        ("a box turned about, its end before its beginning", vec![([5; 3], [-5; 3])]),
    ];
    let entry = |(lo, hi)| Entry { lo, hi, info: 0, priority: 1.0, mark: Mark::Wanted, as_of: 0 };
    let state = |k: usize, of: Vec<Cuboid>| State { serial: k as u32 + 1, as_of: 3 * k as u32, entries: of.into_iter().map(entry).collect(), ..State::default() };
    let stated = boxes.into_iter().enumerate().map(|(k, (why, of))| (why, state(k, of).value()));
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
