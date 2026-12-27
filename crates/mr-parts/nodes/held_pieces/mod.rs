//! What a storage holds given in pieces, a run each: so a large world is saved, or handed to
//! another storage, though one call may give only so much of it.
use crate::edges::the_world::{geometry, world_state};
use mr_core::MetaField;

mr_core::node_type! {
    HeldPieces: "What a storage holds given in pieces, a run each: it asks the storage for a box (`asks`), which gives the cells of it (`held`) and says which asking they answer (`state`), whenever they come, and hands them on with every change since to a cell already given; so what it gave so far, joined in order, is what the storage holds of the boxes given.";
    takes { changes: geometry::Value, held: geometry::Value, state: world_state::Value }
    roles { asked }
    gives { asks: world_state::Value, piece: geometry::Value, given: world_state::Value }
    of { piece: [held, changes] }
    form: &[MetaField::IS_REFERENCE],
}
