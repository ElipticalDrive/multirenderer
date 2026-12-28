//! The reference storage of a world's meshes: the triangles and the copies each in an ordered map by
//! their numbers, listed anew every run. Simple enough to trust.
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::edges::the_world::meshes::{self, Change, instances::{self, Instance}, triangles::{self, Coordinates, Full, Triangle}};
use crate::nodes::changes_meshes::{In, Out, storage};
use mr_core::{Node, Members, PartBits};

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
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance { held: triangles::held_out(k, Out::triangles), ..Default::default() })))
    }))
}
