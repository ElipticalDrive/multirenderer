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
//! empty value nor a stored form ([`unstated`]): of the edge types it declares. It refuses likewise
//! one leaving unsaid what is said back over its edges, what is called over them, or how a value is
//! sent.
mod carried;
mod source;
mod standing;

pub(crate) use carried::{carried, hears, is_asked, said_by, wired, with_told};
pub use carried::{told, told_of};
pub use source::{Answer, Answers, Request, Source, Sourced, Sources};
pub(crate) use standing::{Hearer, Standing};

use crate::model::is_at;
use crate::structure::{BuiltStructure, Timing};
use crate::{Component, Invalid, Library, Out, Port, SaidBack, Why, Write};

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
        // One member of a whole crosses as the whole does.
        let whole = |p: &Port| crate::groups::output(structure, lib, &e.from).ok().filter(|f| f.taken_by(p).is_some());
        let port = port.map(|p| whole(&p).unwrap_or(p));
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

/// Why `lib` refuses what its edge types, and the types of their members, leave unsaid of their
/// edges, each fact of each type by its name: the mode, or asynchronous edges claimed with neither
/// an empty value nor a stored form to hold between two arrivals; what is said back; what makes a value well
/// formed; how a value is sent or why it is not; and, of a type whose outputs give functions to call, which those are. (A
/// type of members leaves all but its mode to them.)
pub(crate) fn unstated(lib: &Library) -> Vec<String> {
    let made = lib.made();
    let gives = |c: &Component, p: &Port| {
        let writes = c.functions.iter().flat_map(|f| &f.writes);
        writes.filter_map(|w| match *w {
            Write::Output { port, how: Out::Callable } => c.outputs.get(port),
            _ => None,
        }).any(|o| o.typed() == p.ty)
    };
    let of = |name: &str, p: &Port| {
        let mut wrong = vec![];
        match p.modes {
            None => wrong.push("states no mode (`Port::modes`): whether its edges are synchronous or asynchronous where a program says nothing, and whether it supports the other".to_string()),
            Some(m) if m.takes(true) && p.empty.is_none() && p.stored.is_none() && !p.has_members() => {
                wrong.push(format!("states that it is {} and has neither an empty value nor a stored form, one of which an asynchronous edge needs", m.said()));
            }
            Some(_) => {}
        }
        if !p.has_members() {
            if matches!(p.back, SaidBack::Unsaid) {
                wrong.push("does not say what is said back over its edges (`Port::back`), or that nothing is (`Port::nothing_back`)".into());
            }
            if p.stored.is_some_and(|s| s.checks.is_none()) {
                wrong.push("does not say what makes a value of it well formed (`Stored::checks`), or that any is".into());
            }
            let called = made.parts.iter().any(|c| gives(&c.component, p));
            if called && p.called().next().is_none() {
                wrong.push("does not say what may be called over its edges (`Port::functions`), and a component gives functions of it to be called".into());
            } else if p.stored.is_none() && p.streamings.is_empty() && p.called().next().is_none() && p.never_sent.is_none() {
                wrong.push("does not say how a value of it is sent (`Port::stored`), or why none is (`Port::never_sent`)".into());
            }
        }
        wrong.into_iter().map(|w| format!("edge type `{name}`: {} {w}", p.category_name())).collect::<Vec<_>>()
    };
    let mut seen: Vec<Port> = vec![];
    let mut all = vec![];
    for (name, ports) in lib.edges() {
        for p in ports {
            let before = seen.len();
            crate::meta::with_members(p, &mut seen);
            all.extend(seen[before..].iter().flat_map(|p| of(name, p)));
        }
    }
    all
}
