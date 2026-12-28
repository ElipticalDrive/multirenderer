//! The reference of world-change sources: changes have nothing to be compared with, so this
//! only probes that each run's set keeps the contract of world changes
//! (`volume::breaches`, the test living with the edge type), one breach code per item.
mod known;

use std::sync::Arc;

use crate::nodes::changes_breaches::{In, Out};
use mr_core::scoring::Breach;
use crate::edges::{
    contract,
    the_world::volume::{self},
};
use mr_core::Node;

struct NodeInstance;

#[mr_macros::functions]
impl NodeInstance {
    /// What the changes breach.
    #[function(gives = Out::breaches)]
    fn breaches(&self, changes: &volume::Value) -> contract::Value {
        let out: Vec<Breach> = volume::breaches(changes).into_iter().map(Breach).collect();
        Arc::new(out)
    }
}

pub fn node() -> Node {
    NodeInstance::node("scalar", Node {
        inputs: vec![crate::edges::the_world::port(In::changes).reads("volume").passive()],
        outputs: vec![contract::port(Out::breaches)],
        known: mr_core::known_maker(known::answers),
        ..Node::new(mr_core::instance_maker(|_| Box::new(NodeInstance)))
    })
}
