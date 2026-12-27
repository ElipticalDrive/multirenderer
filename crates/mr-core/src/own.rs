//! What a node's functions read of the node itself ([`Port::reads_own`](fn@crate::Port::reads_own)):
//! the asynchronous edge from its own output the system makes for it, which no program states
//! ([`read`]).
use crate::structure::{BuiltStructure, EdgeSpec, End, Timing};
use crate::{Invalid, Library, Why};

/// What joins a structure for what its nodes read of themselves.
#[derive(Default)]
pub(crate) struct Own {
    pub(crate) edges: Vec<EdgeSpec>,
    /// The inputs given none, an edge of the structure entering them: refused.
    pub(crate) wired: Vec<End>,
    pub(crate) refused: Vec<Invalid>,
}

/// The edges by which the nodes of `structure` read what is their own: asynchronous ones, to each
/// input stating it that the node has as it is made. Such an input is bound by the system alone: one
/// an edge of the structure enters is given none, and is refused (the input, and why). Judged here,
/// of the structure as its program states it: the edge made is like any other from then on, an
/// ordinary one where its two parts run as one ([`crate::lockstep`]).
pub(crate) fn read(structure: &BuiltStructure, lib: &Library) -> Own {
    let mut own = Own::default();
    for node in &structure.nodes {
        let Some(decl) = crate::parts::component(lib, structure, node) else { continue };
        let (decl, ..) = crate::features::strip(decl, &structure.without(&node.id));
        let end = |port: &str| End { node: node.id.clone(), port: port.into() };
        for (input, of) in decl.inputs.iter().filter_map(|i| Some((i, i.reads_own?))) {
            let to = end(input.name);
            if !decl.outputs.iter().any(|p| p.name == of) {
                continue;
            }
            if let Some(e) = structure.edges.iter().find(|e| e.to == to) {
                let why = format!("`{to}` reads `{}.{of}`, its own node's, by the system alone: leave it unconnected", node.id);
                own.refused.push(Invalid::new(Why::Twice, structure.edge_said(e), why));
                own.wired.push(to);
                continue;
            }
            own.edges.push(EdgeSpec { from: end(of), to, timing: Timing::asynchronous(), gates: vec![], observe: None, places: node.places.clone() });
        }
    }
    own
}
