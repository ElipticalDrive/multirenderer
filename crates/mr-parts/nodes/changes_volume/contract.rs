//! A volume kept up to date by its changes, which gives out what it holds where that is asked:
//! saving a world is an operation of its storage.
use crate::edges::{
    voxel_volume,
    the_world::{volume, world_state},
};
use mr_core::MetaField;

mr_core::node_type! {
    ChangesVolume: "A volume kept up to date by its changes; asked for `held`, it gives in every run, of what `asked` names, the cells not held yet of every box wanted, where they lie in one aligned cube of the unit the asker states or it states none, each non-empty one once with its material, box by box, each sorted by (z, y, x), and after them this run's changes to what is held or wanted, but what those cells say already, and those clearing a cell the asker may hold; with nothing bound there everything is wanted; `state` says which boxes were given, as of which value of the edge, of each other wanted the first by (z, y, x) of the cubes its cells lie in, and the first holding a cell `asked` says nothing of; `heuristic` says which boxes matter, for a strategy that goes by it.";
    takes { changes: volume::Value }
    roles { asked: world_state::Value, heuristic: world_state::Value }
    gives { volume: voxel_volume::Value }
    roles { held: volume::Value, state: world_state::Value }
    of { volume: [changes] }
    fields: &[MetaField::IS_COMPARED],
}
