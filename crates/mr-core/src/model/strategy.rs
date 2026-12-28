//! The strategies the receiver of an edge answered back states, and the knobs they give its node:
//! what each means stands in [`crate::strategy`].
use crate::{Choice, Node, Receiver};

/// The knob of a node saying which of its strategies.
pub const STRATEGY: &str = "strategy";

/// The input of `c` that states strategies, by its index, and those.
pub(crate) fn stated(c: &Node) -> Option<(usize, &[Choice])> {
    c.inputs.iter().enumerate().find_map(|(i, p)| match &p.receiver {
        Some(Receiver::Strategies(all)) => Some((i, &all[..])),
        _ => None,
    })
}

/// Whether knob `knob` of `c` says which strategy, or is one's own: what it changes is what is said
/// back over an edge, never what the node gives.
pub fn is_of(c: &Node, knob: &str) -> bool {
    stated(c).is_some_and(|(_, all)| knob == STRATEGY || all.iter().any(|s| s.knobs().iter().any(|k| k.name == knob)))
}

/// The knobs of the strategies `all`.
pub(crate) fn knobs(all: &[Choice]) -> Vec<crate::KnobDecl> {
    crate::choice::knobs(STRATEGY, "which strategy says what of its edge the node instance wants", all)
}

/// `c` with the knobs of the strategies it states, where it has not got them.
pub(crate) fn with_knobs(mut c: Node) -> Node {
    if let Some((_, all)) = stated(&c).filter(|_| !c.knobs.iter().any(|k| k.name == STRATEGY)) {
        let own = knobs(all);
        c.knobs.extend(own);
    }
    c
}
