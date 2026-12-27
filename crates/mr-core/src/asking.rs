//! How what an edge carries is asked for and handed over. Here: the mode of an edge, and a source
//! outside the structure ([`Source`]).
//!
//! Every edge type states, once, in its own declaration, the mode its edges have where a program
//! says nothing, synchronous or asynchronous, and whether it supports the other ([`Modes`],
//! [`Port::modes`](fn@crate::Port::modes)). No node type and no input states one. An edge of a
//! program that says nothing has its type's default; one marked has what it says, where its
//! type supports that, and is refused else, before any code is made, by its name and its type's
//! ([`modes`]). A late or an iterated edge is a synchronous one of another run or round. The
//! library refuses a type stating none, and one claiming asynchronous edges that has neither an
//! empty value nor a stored form ([`unstated`]): of the edge types it declares.
mod carried;
mod source;
mod standing;

pub(crate) use carried::{carried, hears, is_asked, said_by, wired, with_told};
pub use carried::{told, told_of};
pub use source::{Answer, Answers, Request, Source, Sourced, Sources};
pub(crate) use standing::{Hearer, Standing};

use crate::model::is_at;
use crate::structure::{BuiltStructure, Timing};
use crate::{Invalid, Library, Why};

/// The modes of an edge type: its default, and whether it supports the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    /// Whether an edge of it that says nothing is asynchronous.
    pub asynchronous: bool,
    /// Whether an edge of it may say the other mode.
    pub other: bool,
}

impl Modes {
    /// Synchronous, and nothing else: what is small, or read with others of one view.
    pub const SYNCHRONOUS: Modes = Modes { asynchronous: false, other: false };
    /// Asynchronous, and nothing else: a world.
    pub const ASYNCHRONOUS: Modes = Modes { asynchronous: true, other: false };

    /// It, supporting the other mode too where a program says so.
    pub const fn or_other(self) -> Modes {
        Modes { other: true, ..self }
    }

    /// Whether an edge of the type may be asynchronous (`asynchronous`) or synchronous.
    pub fn takes(self, asynchronous: bool) -> bool {
        self.other || self.asynchronous == asynchronous
    }

    /// It, as said of a type.
    pub fn said(self) -> &'static str {
        match (self.asynchronous, self.other) {
            (false, false) => "synchronous only",
            (true, false) => "asynchronous only",
            (false, true) => "synchronous unless an edge says otherwise",
            (true, true) => "asynchronous unless an edge says otherwise",
        }
    }
}

/// Gives every edge of `structure` that says nothing the default mode of its type, and refuses
/// each one marked as its type does not support, by the edge and the type. An edge of a type
/// stating no modes is left as it is.
pub(crate) fn modes(structure: &mut BuiltStructure, lib: &Library) -> Vec<Invalid> {
    let mut refused = vec![];
    for k in 0..structure.edges.len() {
        let e = &structure.edges[k];
        let node = structure.nodes.iter().find(|n| n.id == e.to.node);
        let port = node.and_then(|n| lib.component(&n.component)).and_then(|c| c.inputs.into_iter().find(|p| is_at(p.name, &e.to.port)));
        let Some((port, modes)) = port.and_then(|p| Some((p.category_name(), p.modes?))) else { continue };
        let said = match &e.timing {
            Timing::InRun { fuse: None, said: false } => None,
            Timing::Asynchronous { .. } => Some(true),
            _ => Some(false),
        };
        match said {
            None if modes.asynchronous => structure.edges[k].timing = Timing::asynchronous(),
            Some(asynchronous) if !modes.takes(asynchronous) => {
                let mark = e.timing.mark().unwrap_or("synchronous");
                let why = format!("marked `{mark}`, and it carries {port}, whose type states that it is {}", modes.said());
                refused.push(Invalid::new(Why::TypeMismatch, structure.edge_said(e), why));
                let to = e.to.clone();
                structure.refused.push(to);
            }
            _ => {}
        }
    }
    refused
}

/// Why `lib` refuses its edge types for their modes, each by its name: one states none, or claims
/// asynchronous edges with neither an empty value nor a stored form to hold between two arrivals
/// (a type of members aside, whose members each have theirs).
pub(crate) fn unstated(lib: &Library) -> Vec<String> {
    let of = |name: &str, p: &crate::Port| match p.modes {
        None => Some(format!("edge type `{name}`: {} states no mode (`Port::modes`): whether its edges are synchronous or asynchronous where a program says nothing, and whether it supports the other", p.category_name())),
        Some(m) if m.takes(true) && p.empty.is_none() && p.stored.is_none() && !p.parts.as_ref().is_some_and(|q| q.members) => {
            Some(format!("edge type `{name}`: {} states that it is {} and has neither an empty value nor a stored form, one of which an asynchronous edge needs", p.category_name(), m.said()))
        }
        Some(_) => None,
    };
    lib.edges().iter().flat_map(|(name, ports)| ports.iter().filter_map(move |p| of(name, p))).collect()
}
