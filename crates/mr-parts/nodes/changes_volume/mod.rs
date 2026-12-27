//! A volume kept up to date by its changes, which gives out what it holds where that is asked:
//! saving a world is an operation of its storage.
use crate::edges::{
    voxel_volume::{self, kept::Asked},
    the_world::{geometry, world_state::{self, Cuboid, Mark, State}},
};
use mr_core::MetaField;

#[cfg(test)]
mod pieces;
#[cfg(test)]
mod saved;
#[cfg(test)]
mod wanted;

mr_core::node_type! {
    ChangesVolume: "A volume kept up to date by its changes; asked for `held`, it gives in every run, of what `asked` names, the cells not held yet of every box wanted, where they lie in one aligned cube of the unit the asker states or it states none, each non-empty one once with its material, box by box, each sorted by (z, y, x), and after them this run's changes to what is held or wanted, but what those cells say already, and those clearing a cell the asker may hold; with nothing bound there everything is wanted; `state` says which boxes were given, as of which value of the edge, of each other wanted the first by (z, y, x) of the cubes its cells lie in, and the first holding a cell `asked` says nothing of; `heuristic` says which boxes matter, for a strategy that goes by it.";
    takes { changes: geometry::Value }
    roles { asked: world_state::Value, heuristic: world_state::Value }
    gives { volume: voxel_volume::Value }
    roles { held: geometry::Value, state: world_state::Value }
    of { volume: [changes], held: [changes] }
    form: &[MetaField::IS_COMPARED],
}

/// The world's changes are what a storage of this type is kept by.
impl voxel_volume::kept::Changes for geometry::Value {
    fn each(&self) -> impl Iterator<Item = ([i32; 3], u16)> + '_ {
        self.iter().map(|c| (c.cell, c.material))
    }
    type Said = world_state::Value;
    fn asked(asked: Option<&world_state::Value>) -> Asked {
        let Some(asked) = asked else { return Asked::everything() };
        let Some(State { hints, entries, .. }) = asked.state() else { return Asked::default() };
        let of = |mark| entries.iter().filter(|e| e.mark == mark).map(|e| (e.lo, e.hi)).collect();
        Asked { wanted: of(Mark::Wanted), held: of(Mark::Held), let_go: of(Mark::LetGo), may_hold: of(Mark::MayHold), unit: (hints.unit != 0).then(|| hints.side()) }
    }
    fn answered(asked: Option<&world_state::Value>, left: &[Option<Cuboid>], next: Option<Cuboid>) -> world_state::Value {
        world_state::answered(asked, left, next)
    }
    const SAID_WGSL: &'static str = world_state::ASKED_WGSL;
    fn of(cells: Vec<([i32; 3], u16)>) -> Self {
        crate::list::collect(cells.into_iter().map(geometry::Change::from).collect())
    }
}
