//! A volume kept up to date by its changes, which gives out what it holds where that is asked:
//! saving a world is an operation of its storage.
use crate::edges::{
    voxel_volume,
    the_world::{geometry, world_state::{self, Cuboid}},
};
use mr_core::MetaField;

#[cfg(test)]
mod saved;

mr_core::node_type! {
    ChangesVolume: "A volume kept up to date by its changes; asked for `held`, it gives in every run what it holds then of the box `asked` names, or of everything, as the changes from nothing to it: each non-empty cell once with its material, sorted by (z, y, x); `state` says which box that is and as of which value of the edge.";
    takes { changes: geometry::Value }
    may_take { asked: world_state::Value }
    gives { volume: voxel_volume::Value }
    may_give { held: geometry::Value, state: world_state::Value }
    of { volume: [changes], held: [changes] }
    form: &[MetaField::IS_COMPARED],
}

/// The world's changes are what a storage of this type is kept by.
impl voxel_volume::kept::Changes for geometry::Value {
    fn each(&self) -> impl Iterator<Item = ([i32; 3], u16)> + '_ {
        self.iter().map(|c| (c.cell, c.material))
    }
    type Said = world_state::Value;
    fn asked(asked: Option<&world_state::Value>) -> Option<Cuboid> {
        world_state::asked(asked)
    }
    fn answered(asked: Option<&world_state::Value>) -> world_state::Value {
        world_state::answered(asked)
    }
    const SAID_WGSL: &'static str = world_state::ASKED_WGSL;
    fn of(cells: Vec<([i32; 3], u16)>) -> Self {
        crate::list::collect(cells.into_iter().map(geometry::Change::from).collect())
    }
}
