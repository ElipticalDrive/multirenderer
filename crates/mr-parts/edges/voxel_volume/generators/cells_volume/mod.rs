//! The reference storage: every non-empty cell in an ordered map, its bounds found by looking
//! at every cell. Simple enough to trust.
#[cfg(test)]
mod forgetful;
mod known;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::boxes::{Asked, Cuboid};
use crate::edges::{
    voxel_volume::{self, VoxelVolume, kept},
    the_world::{geometry, world_state},
};
use crate::nodes::changes_volume::{In, Out};
use mr_core::{Access, Component, Domain, DynNode, FnDecl, InputRole, Io, OutputRole, Read, Write};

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
pub struct Node(Arc<Cells>);

/// Its volume, for scalar code built together and its node's own `call` alike.
#[inline]
pub fn volume(node: &Node) -> Arc<Cells> {
    node.0.clone()
}

fn inside(c: &[i32; 3], (lo, hi): Cuboid) -> bool {
    (0..3).all(|a| lo[a] <= c[a] && c[a] < hi[a])
}

impl Node {
    /// The first cube, of those `asked` is by, of its cells in the box `within` that lie in no box
    /// `passed` tells of.
    fn first(&self, asked: &Asked, within: Cuboid, passed: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
        let cells = self.0.0.keys().filter(|&c| inside(c, within) && !passed(kept::one(*c)));
        cells.map(|&c| asked.cube(c)).min().map(|cube| Asked::cells(cube, asked.side()))
    }
}

impl DynNode for Node {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            let changes: &geometry::Value = io.read(In::changes);
            let cells = Arc::make_mut(&mut self.0);
            geometry::Cells::apply(&mut cells.0, changes);
        } else if f == 1 {
            voxel_volume::give(io, Out::volume, volume(self));
        } else if f == 3 {
            let said = io.read_if::<world_state::Value>(In::asked);
            let asked = <geometry::Value as kept::Changes>::asked(said);
            let first = |b, passed: &dyn Fn(Cuboid) -> bool| self.first(&asked, b, passed);
            io.write(Out::state, world_state::answered(said, &asked.left(first), asked.next(first)));
        } else {
            let asked = <geometry::Value as kept::Changes>::asked(io.read_if(In::asked));
            let left = asked.left(|b, passed| self.first(&asked, b, passed));
            let held = |b| self.0.0.iter().filter(|(c, _)| inside(c, b)).map(|(&c, &m)| (c, m)).collect();
            let changes = io.read::<geometry::Value>(In::changes);
            let given = asked.given(&left, held, changes.iter().map(|c| (c.cell, c.material)));
            io.write::<geometry::Value>(Out::held, Arc::new(given.into_iter().map(geometry::Change::from).collect()));
        }
    }
}

/// The reference, as the component of its node type declares it.
pub fn reference() -> Component {
    let changes = crate::edges::the_world::port(In::changes).reads("geometry").strategies(crate::edges::the_world::strategy::stated());
    Component {
        outputs: vec![voxel_volume::port(Out::volume), voxel_volume::kept::held_port(&changes), voxel_volume::kept::state_port(&changes)],
        inputs: vec![changes.clone(), voxel_volume::kept::asked_port(&changes)],
        own: kept::own_facts(),
        functions: [
            FnDecl {
                reads: vec![In::changes.read(Access::AtAny), Read::State],
                writes: vec![Write::State],
                apis: vec!["scalar"],
                ..FnDecl::new("update", Domain::Once)
            },
            FnDecl {
                reads: vec![Read::State],
                writes: vec![Out::volume.write(mr_core::Out::Callable)],
                apis: vec!["scalar"],
                ..FnDecl::new("volume", Domain::Open)
            },
        ]
        .into_iter()
        .chain(voxel_volume::kept::giving_held(vec!["scalar"]))
        .collect(),
        code: vec![("scalar", concat!(module_path!(), "::{volume}"))],
        meta: &[("is", "reference")],
        known: mr_core::known_maker(known::answers),
        asks: kept::asking(&changes),
        ..Component::new(
            "Reference storage: an ordered map of the non-empty cells.",
            mr_core::node_maker(|_| Box::<Node>::default()),
        )
    }
}

pub type Is<'s> = crate::nodes::changes_volume::ChangesVolume<'s>;

/// The generator the type lists: the reference itself, so that its known answers vouch for what
/// it feeds.
pub fn component() -> Component {
    Component { meta: &[("is", "generator")], ..reference() }
}
