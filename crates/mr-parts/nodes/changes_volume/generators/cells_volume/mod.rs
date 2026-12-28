//! The reference storage: every non-empty cell in an ordered map, its bounds found by looking
//! at every cell. Simple enough to trust.
#[cfg(test)]
#[path = "../../tests/cells_volume.rs"]
mod tests;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::boxes::{Asked, Cuboid};
use crate::edges::{
    voxel_volume::{self, VoxelVolume, kept},
    the_world::{volume, world_state},
};
use crate::nodes::changes_volume::{In, Out};
use mr_core::Node;

#[derive(Clone, Default)]
pub struct Cells(BTreeMap<[i32; 3], u16>);

impl VoxelVolume for Cells {
    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        voxel_volume::enclosing(self.0.keys().copied())
    }
    fn material(&self, cell: [i32; 3]) -> u16 {
        self.0.get(&cell).copied().unwrap_or(0)
    }
}

#[derive(Default)]
pub struct NodeInstance(Arc<Cells>);

fn inside(c: &[i32; 3], (lo, hi): Cuboid) -> bool {
    (0..3).all(|a| lo[a] <= c[a] && c[a] < hi[a])
}

impl NodeInstance {
    /// The first cube, of those `asked` is by, of its cells in the box `within` that lie in no box
    /// `passed` tells of.
    fn first(&self, asked: &Asked, within: Cuboid, passed: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
        let cells = self.0.0.keys().filter(|&c| inside(c, within) && !passed(kept::one(*c)));
        cells.map(|&c| asked.cube(c)).min().map(|cube| Asked::cells(cube, asked.side()))
    }
}

#[mr_macros::functions]
impl NodeInstance {
    /// Its cells, as the changes make them.
    #[function]
    fn update(&mut self, changes: &volume::Value) {
        let cells = Arc::make_mut(&mut self.0);
        volume::Cells::apply(&mut cells.0, changes);
    }

    /// Its volume.
    #[function(gives = Out::volume)]
    #[inline]
    pub fn volume(&self) -> Arc<Cells> {
        self.0.clone()
    }

    /// Of what it holds, what is asked of it and this run's changes to that: what follows from
    /// these, so a call for readers that begin over is as any other.
    #[function(gives = Out::held)]
    fn held(&self, asked: Option<&world_state::Value>, changes: &volume::Value) -> volume::Value {
        let asked = <volume::Value as kept::Changes>::asked(asked);
        let left = asked.left(|b, passed| self.first(&asked, b, passed));
        let held = |b| self.0.0.iter().filter(|(c, _)| inside(c, b)).map(|(&c, &m)| (c, m)).collect();
        let given = asked.given(&left, held, changes.iter().map(|c| (c.cell, c.material)));
        Arc::new(given.into_iter().map(volume::Change::from).collect())
    }

    /// Which boxes that is of, and what is left.
    #[function(gives = Out::state)]
    fn state(&self, asked: Option<&world_state::Value>) -> world_state::Value {
        let boxes = <volume::Value as kept::Changes>::asked(asked);
        let first = |b, passed: &dyn Fn(Cuboid) -> bool| self.first(&boxes, b, passed);
        world_state::answered(asked, &boxes.left(first), boxes.next(first))
    }
}

/// The reference, as the node of its node type declares it.
pub fn reference() -> Node {
    let changes = crate::edges::the_world::port(In::changes).reads("volume").strategies(crate::edges::the_world::strategy::stated());
    let mut node = NodeInstance::node("scalar", Node {
        outputs: vec![voxel_volume::port(Out::volume), voxel_volume::kept::held_port(&changes), voxel_volume::kept::state_port(&changes)],
        inputs: vec![changes.clone(), voxel_volume::kept::asked_port(&changes)],
        own: kept::own_facts(),
        asks: kept::asking(&changes),
        ..Node::new(mr_core::instance_maker(|_| Box::<NodeInstance>::default()))
    });
    // As the storages state it ([`kept::giving_held`]): what it holds and is asked says it all.
    node.functions.iter_mut().filter(|f| f.name == "held" || f.name == "state").for_each(|f| f.anew = true);
    node
}

/// The generator that feeds the type: the reference itself, so that its known answers vouch for what
/// it feeds.
pub fn node() -> Node {
    reference()
}
