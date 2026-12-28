//! A storage of a world's meshes keeping the lists it gives: each stays the very list it was until a
//! piece of its kind changes, so whoever builds something over it sees at once that nothing did.
//!
//! What it costs: a run that changes a piece makes that piece's list anew, all that is held of it
//! gone through once; and what is built over that list, as the trees of a query are, is built anew
//! over all that is held. A list given before stays what it was with whoever holds it, so what one
//! change copies is the whole list of its kind: ten words a triangle, twelve a copy. Both grow with
//! what is held, not with the world: with a wish for the boxes
//! that matter they are as large as what lies there. A run changing nothing costs nothing.
use std::sync::Arc;

use crate::edges::the_world::meshes::{self, Change, instances::{self, Instance}, triangles::{self, Coordinates, Full, Triangle}};
use crate::nodes::changes_meshes::{In, Out, storage};
use mr_core::{Node, Members, PartBits};

/// Pieces of one kind, by number, in their order.
struct Listed<T>(Vec<(u32, T)>);

impl<T: Copy> Listed<T> {
    /// Takes in `changes`, each of another piece; whether there were any.
    fn take(&mut self, mut changes: Vec<(u32, Option<T>)>) -> bool {
        if changes.is_empty() {
            return false;
        }
        changes.sort_unstable_by_key(|c| c.0);
        let was = std::mem::take(&mut self.0);
        self.0.reserve(was.len() + changes.len());
        let mut left = was.into_iter().peekable();
        for (number, to) in changes {
            while let Some(before) = left.next_if(|p| p.0 < number) {
                self.0.push(before);
            }
            left.next_if(|p| p.0 == number);
            self.0.extend(to.map(|to| (number, to)));
        }
        self.0.extend(left);
        true
    }
}

struct NodeInstance {
    triangles: Listed<Triangle<Full>>,
    copies: Listed<Instance>,
    /// The lists as given.
    mesh: triangles::Value,
    placed: instances::Value,
    /// The parts the triangles it gives hold.
    held: PartBits,
}

#[mr_macros::functions]
impl NodeInstance {
    /// The changes taken in, each list made anew where one is of it.
    #[function]
    fn update(&mut self, changes: &meshes::Value) {
        let (mut mesh, mut copies) = (vec![], vec![]);
        for change in changes.iter() {
            match *change {
                Change::Triangle(number, to) => mesh.push((number, to)),
                Change::Copy(number, to) => copies.push((number, to)),
            }
        }
        if self.triangles.take(mesh) {
            let all = &self.triangles.0;
            let plain = all.iter().map(|t| triangles::to(&t.1)).collect();
            self.mesh = triangles::holding(self.held, plain, |k, _| all[k].1.parts.get::<Coordinates>());
        }
        if self.copies.take(copies) {
            self.placed = Arc::new(self.copies.0.iter().map(|c| c.1).collect());
        }
    }
    /// The mesh.
    #[function(gives = Out::triangles)]
    fn triangles(&self) -> triangles::Value {
        self.mesh.clone()
    }
    /// Its placements.
    #[function(gives = Out::instances)]
    fn instances(&self) -> instances::Value {
        self.placed.clone()
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", storage(Node::new(mr_core::instance_maker(|k| {
        let held = triangles::held_out(k, Out::triangles);
        let mesh = triangles::holding(held, vec![], |_, _| None);
        Box::new(NodeInstance { triangles: Listed(vec![]), copies: Listed(vec![]), mesh, placed: Arc::default(), held })
    }))))
}

#[cfg(test)]
#[path = "tests/mesh_lists.rs"]
mod tests;
