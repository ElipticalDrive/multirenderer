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
use mr_core::{Access, Node, Domain, DynInstance, FnDecl, InputRole, Io, OutputRole, Ray};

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

/// Its query, for scalar code built together: made once from the volume, which is compiled in
/// where the build gives it as its provider's own value.
#[inline]
pub fn cast<V: VoxelVolume>(instance: &NodeInstance, volume: V) -> Cells {
    Cells(filled(&volume).into(), instance.0.clone())
}

impl DynInstance for NodeInstance {
    fn call(&mut self, _: usize, io: &mut Io) {
        let volume: &voxel_volume::Value = io.read(In::volume);
        ray_query::put(io, Out::query, cast(self, volume.clone()));
    }
}

pub fn node() -> Node {
    Node {
        inputs: vec![voxel_volume::port(In::volume)],
        outputs: vec![ray_query::port(Out::query).gives(ray_query::ORIENTATION)],
        knobs: vec![ray_query::CONTACT.knob(0.0), ray_query::CROSSING.knob(0.0), ray_query::TIE.knob(0.0), ray_query::rank_knob(0.0)],
        functions: vec![FnDecl {
            reads: vec![In::volume.read(Access::Calls)],
            writes: vec![Out::query.write(mr_core::Out::Callable)],
            apis: vec!["scalar"],
            ..FnDecl::new("cast", Domain::Open)
        }],
        code: vec![("scalar", concat!(module_path!(), "::{cast}"))],
        known: mr_core::known_maker(known::answers),
        cases: Rules::cases(),
        ..Node::new(mr_core::instance_maker(|k| Box::new(NodeInstance(Allowed::of(k)))))
    }
}
