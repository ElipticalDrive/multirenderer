//! A generator of changes to a world's meshes for the checks of nodes: a few triangles and copies near
//! the origin, by the scripts picked by hand below, a run of one after another, a script as long as
//! the run of a check. `seed` chooses the script it starts with. The scripts after the first are set
//! upon what those before left, where a run goes on that long. With texture coordinates, a triangle
//! shows picture (its number) mod 5 (0: none).
use crate::edges::the_world::meshes::{self, Change, instances::Instance, triangles::{self, Coordinates, Cornered, Full, Triangle}};
use crate::nodes::meshes_source::Out;
use crate::picked;
use mr_core::{Node, FnDecl, Members, Set};

/// Triangle `number` at `x`, of `material`.
fn triangle(number: u32, x: f32, material: u16) -> Change {
    let corners = [[x, 0.25, -1.5], [x + 3.0, 1.0, -0.5], [x + 0.5, 3.5, 1.75]];
    let at = [0, 1, 2].map(|c| [number as f32 / 4.0, c as f32 / 2.0]);
    let parts = Full::NONE.with::<Coordinates>(|| Cornered { picture: number % 5, at });
    Change::Triangle(number, Some(Triangle { corners, material, parts }))
}

/// Copy `number`, twice as high, moved by `x`.
fn copy(number: u32, x: f32) -> Change {
    let mut by = Instance::IDENTITY;
    (by.m[0][3], by.m[1][1]) = (x, 2.0);
    Change::Copy(number, Some(by))
}

/// The runs of the scripts, one script after another, each with why it is there.
fn runs() -> Vec<(&'static str, Vec<Change>)> {
    use Change::{Copy, Triangle};
    vec![
        ("a mesh standing once, its pieces in no order of their numbers", vec![triangle(6, 4.0, 3), copy(0, 0.0), triangle(1, -2.0, 1), triangle(3, 0.0, u16::MAX)]),
        ("one moved, one before all and one between them, one after", vec![triangle(3, 0.5, 2), triangle(0, -5.0, 4), triangle(2, 1.0, 5), triangle(9, 6.0, 6)]),
        ("a triangle gone, a second copy", vec![Triangle(1, None), copy(4, 8.0)]),
        ("every triangle gone, the copies left", [0, 2, 3, 6, 9].map(|k| Triangle(k, None)).to_vec()),
        // From two copies of nothing, or from nothing.
        ("copies before there is a mesh, one of the largest number", vec![copy(u32::MAX, -7.0), copy(2, 3.0)]),
        ("nothing changed", vec![]),
        ("the mesh, a copy moved, one gone", vec![triangle(8, 0.0, 1), triangle(7, 2.0, 2), copy(2, 3.5), Copy(u32::MAX, None)]),
        ("gone what never was, and a triangle said again as it is", vec![Triangle(5, None), Copy(1, None), triangle(8, 0.0, 1)]),
        // From nothing.
        ("nothing in the world yet", vec![]),
        ("a triangle and no copy", vec![triangle(0, 0.0, 1)]),
        ("a copy of its number", vec![copy(0, 1.0)]),
        ("all of it gone, another in its place", vec![Triangle(0, None), Copy(0, None), triangle(1, 0.0, 2), copy(1, 0.0)]),
    ]
}

fn changes(held: mr_core::PartBits) -> picked::Cases<meshes::Value> {
    runs().into_iter().map(|(why, changes)| (why, meshes::Value::of(changes, held))).collect()
}

pub fn node() -> Node {
    picked::node(
        meshes::port(Out::changes).gives(triangles::COORDINATES),
        FnDecl { apis: vec!["scalar"], ..picked::give(mr_core::Out::Emit) },
        1.0,
        vec![],
        |k| changes(triangles::held_out(k, Out::changes)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use mr_core::scoring::Sampling;

    /// A check meets every run, each run of it a whole script from its start, and no run names a piece
    /// twice.
    #[test]
    fn a_check_meets_every_script_from_its_start() {
        let all = changes(0);
        picked::holds(&all);
        let length = Sampling::default().runs;
        assert_eq!(all.len() % length, 0);
        for seed in Sampling::default().seeds {
            assert_eq!(picked::which(seed, 0, all.len()) % length, 0, "seed {seed} starts within a script");
        }
        for (why, changes) in &all {
            let pieces: std::collections::BTreeSet<_> = changes.iter().map(Change::id).collect();
            assert_eq!(pieces.len(), changes.len(), "{why}");
        }
    }
}
