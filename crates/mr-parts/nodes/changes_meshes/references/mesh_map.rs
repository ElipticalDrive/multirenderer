//! The reference storage of a world's meshes: the triangles and the copies each in an ordered map by
//! their numbers, listed anew every run. Simple enough to trust.
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::edges::the_world::meshes::{self, Change, instances::{self, Instance}, triangles::{self, Coordinates, Cornered, Full, Triangle}};
use crate::nodes::changes_meshes::{In, Out, storage};
use mr_core::{Node, Members, PartBits, Set, known::{Expect, Known, KnownRun, given}};

#[derive(Default)]
struct NodeInstance {
    triangles: BTreeMap<u32, Triangle<Full>>,
    copies: BTreeMap<u32, Instance>,
    /// The parts the triangles it gives hold.
    held: PartBits,
}

/// Sets what `map` has at `number`, or takes it away.
fn set<T>(map: &mut BTreeMap<u32, T>, number: u32, to: Option<T>) {
    match to {
        Some(to) => map.insert(number, to),
        None => map.remove(&number),
    };
}

#[mr_macros::functions]
impl NodeInstance {
    /// The changes taken in.
    #[function]
    fn update(&mut self, changes: &meshes::Value) {
        for change in changes.iter() {
            match *change {
                Change::Triangle(number, to) => set(&mut self.triangles, number, to),
                Change::Copy(number, to) => set(&mut self.copies, number, to),
            }
        }
    }
    /// The mesh.
    #[function(gives = Out::triangles)]
    fn triangles(&self) -> triangles::Value {
        let all: Vec<Triangle<Full>> = self.triangles.values().copied().collect();
        let plain = all.iter().map(triangles::to).collect();
        triangles::holding(self.held, plain, |k, _| all[k].parts.get::<Coordinates>())
    }
    /// Its placements.
    #[function(gives = Out::instances)]
    fn instances(&self) -> instances::Value {
        Arc::new(self.copies.values().copied().collect())
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", storage(Node {
        known: mr_core::known_maker(answers),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { held: triangles::held_out(k, Out::triangles), ..Default::default() })))
    }))
}

/// Triangle of `material`, showing the picture of that number.
fn of(material: u16) -> Triangle<Full> {
    let x = f32::from(material);
    let parts = Full::NONE.with::<Coordinates>(|| Cornered { picture: material.into(), at: [[0.0, 0.0], [1.0, 0.0], [0.0, x]] });
    Triangle { corners: [[x, 0.0, 0.0], [x, 1.0, 0.0], [x, 0.0, 1.0]], material, parts }
}

/// A copy moved along x.
fn moved(x: f32) -> Instance {
    let mut by = Instance::IDENTITY;
    by.m[0][3] = x;
    by
}

/// Known answers, derived by hand: each list holds the last that was said of each number, in the order
/// of the numbers, and none that is gone.
fn answers() -> Vec<Known> {
    use Change::{Copy, Triangle as Tri};
    let run = |changes: Vec<Change>, mesh: &[Triangle<Full>], copies: &[f32]| KnownRun {
        inputs: vec![given(meshes::Value::of(changes, Full::BITS))],
        expect: vec![
            Some(Expect::stored(triangles::Value::of(mesh))),
            Some(Expect::stored::<instances::Value>(Arc::new(copies.iter().map(|&x| moved(x)).collect()))),
        ],
    };
    vec![
        Known {
            name: "pieces set out of order, then moved, taken away and come between",
            at: vec![],
            runs: vec![
                run(vec![Tri(5, Some(of(2))), Copy(1, Some(moved(4.0))), Tri(0, Some(of(1))), Copy(0, Some(moved(9.0)))], &[of(1), of(2)], &[9.0, 4.0]),
                // Between the two a third; the first copy gone, the other moved.
                run(vec![Tri(3, Some(of(3))), Copy(0, None), Copy(1, Some(moved(5.0)))], &[of(1), of(3), of(2)], &[5.0]),
                // The last of another material now, the first gone.
                run(vec![Tri(5, Some(of(7))), Tri(0, None)], &[of(3), of(7)], &[5.0]),
                run(vec![], &[of(3), of(7)], &[5.0]),
            ],
        },
        Known {
            name: "a triangle and a copy of one number are two pieces",
            at: vec![],
            runs: vec![
                run(vec![Tri(2, Some(of(4))), Copy(2, Some(moved(1.0)))], &[of(4)], &[1.0]),
                run(vec![Tri(2, None), Copy(7, None)], &[], &[1.0]),
            ],
        },
    ]
}
