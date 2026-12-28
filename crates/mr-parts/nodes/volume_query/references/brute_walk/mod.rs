//! A reference walk: tests the ray against every non-empty cell's box and keeps the nearest
//! (the edge type's shared reference walk).
mod known;
#[cfg(test)]
#[path = "../../tests/brute_walk.rs"]
mod tests;

use crate::edges::{
    ray_query::{self, Allowed, Finds, Hit, Members, Reach, Rules},
    voxel_volume::{self, VoxelVolume},
};
use crate::nodes::volume_query::{In, Out};
use mr_core::{Node, Ray};

/// The cells, and how a ray meets them where it touches faces, edges or corners.
pub struct Cells(ray_query::Binned, Allowed);

impl Finds for Cells {
    fn find<O: Members>(&self, ray: &Ray, reach: Reach, none: O) -> Option<Hit<O>> {
        ray_query::nearest_cell_by(&self.0, ray, reach, &self.1, none)
    }
}

/// How corner cases are decided.
pub struct NodeInstance(Allowed);

/// Every non-empty cell of `volume` in its bounds.
fn filled<V: VoxelVolume + ?Sized>(volume: &V) -> Vec<([i32; 3], u16)> {
    let (lo, hi) = volume.bounds();
    let mut cells = vec![];
    for z in lo[2]..hi[2] {
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                let m = volume.material([x, y, z]);
                if m != 0 {
                    cells.push(([x, y, z], m));
                }
            }
        }
    }
    cells
}

#[mr_macros::functions]
impl NodeInstance {
    /// Its query, made once from the volume.
    #[function(gives = Out::query)]
    #[inline]
    pub fn cast(&self, volume: impl VoxelVolume) -> Cells {
        Cells(filled(&volume).into(), self.0.clone())
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![voxel_volume::port(In::volume)],
        outputs: vec![ray_query::port(Out::query).gives(ray_query::ORIENTATION)],
        knobs: vec![ray_query::CONTACT.knob(0.0), ray_query::CROSSING.knob(0.0), ray_query::TIE.knob(0.0), ray_query::rank_knob(0.0)],
        known: mr_core::known_maker(known::answers),
        cases: Rules::cases(),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance(Allowed::of(k)))))
    })
}
