//! A choice: one of the ways something is done, picked by the mode of a knob, with knobs of its own.
//!
//! Who states one is a type, for every node instance calling it (its ways into a raw stream,
//! [`crate::Way`]), a node, for an input of its own (its strategies, [`crate::strategy`]), or a
//! pipeline, for one node instance of its own ([`crate::pipeline::NodeInstance::choice`]). A node
//! instance's choices of one knob are those stated, then those given it: the knob's modes in that
//! order, the knobs of every one the node instance's own, those of a choice not picked doing
//! nothing. So a pipeline's own is picked, set and read back as a stated one is, and no code tells
//! the two apart.
//!
//! A pipeline names the choices given a node instance ([`crate::pipeline::InstanceSpec::choices`])
//! and the library it is compiled with holds them under those names
//! ([`Library::choices`](crate::Library::choices)), as it holds the nodes a compiled pipeline
//! defines: what the library's own parts are is not changed by them.
use std::any::{Any, TypeId};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::wire::kept;
use crate::{KnobDecl, Knobs, Mode, Port};

/// One of the values of a knob whose modes are ways of doing something: see the module.
#[derive(Clone)]
pub struct Choice {
    knob: &'static str,
    name: &'static str,
    knobs: &'static [KnobDecl],
    /// What it reads beside what the node does by itself.
    inputs: Arc<[Port]>,
    /// Whether picking it adds nothing to the node: it is what the node does by itself.
    idle: bool,
    /// The type stating it: which choice it is, in this process.
    of: TypeId,
    does: Arc<dyn Any + Send + Sync>,
}

/// What a choice declared by a pipeline run in another process is of: its code is there.
struct Elsewhere;

impl Choice {
    /// The mode `name` of the knob `knob`, stated by the type `T`, with the knobs `knobs`; `does`:
    /// what the code reading the knob calls.
    pub fn new<T: 'static>(knob: &'static str, name: &'static str, knobs: &'static [KnobDecl], does: impl Any + Send + Sync) -> Choice {
        Choice { knob, name, knobs, inputs: Arc::new([]), idle: false, of: TypeId::of::<T>(), does: Arc::new(does) }
    }
    /// It, reading `inputs`, each an optional input of the node by its name; nothing is bound to one
    /// but what the pipeline binds.
    pub fn reading(self, inputs: &'static [fn() -> Port]) -> Choice {
        Choice { inputs: inputs.iter().map(|p| p().optional()).collect(), ..self }
    }
    /// It, being what the node does by itself: a node it is picked for runs nothing for it.
    pub fn idle(self) -> Choice {
        Choice { idle: true, ..self }
    }
    /// One as its declaration says it, reading `inputs`, its code running in another process only.
    pub(crate) fn declared(knob: &'static str, name: &'static str, knobs: &'static [KnobDecl], inputs: Vec<Port>, idle: bool) -> Choice {
        Choice { inputs: inputs.into_iter().map(Port::optional).collect(), idle, ..Choice::new::<Elsewhere>(knob, name, knobs, ()) }
    }
    /// The knob it is a mode of.
    pub fn knob(&self) -> &'static str {
        self.knob
    }
    /// Its name, one of its own among the choices of its knob.
    pub fn name(&self) -> &'static str {
        self.name
    }
    /// Its parameters, knobs of the node.
    pub fn knobs(&self) -> &'static [KnobDecl] {
        self.knobs
    }
    /// The inputs it adds to the node, each optional ([`Choice::reading`]).
    pub fn inputs(&self) -> impl Iterator<Item = Port> + '_ {
        self.inputs.iter().cloned()
    }
    /// Whether picking it adds nothing to the node ([`Choice::idle`]).
    pub fn is_idle(&self) -> bool {
        self.idle
    }
    /// What it does, a `D`; none where it is of another knob or its code runs in another process.
    pub fn does<D: Any>(&self) -> Option<&D> {
        self.does.downcast_ref()
    }
}

/// Two are one where one type states them.
impl PartialEq for Choice {
    fn eq(&self, other: &Choice) -> bool {
        let said = |c: &Choice| (c.of, c.knob, c.name, c.knobs);
        said(self) == said(other)
    }
}

/// `the KNOB `NAME``.
impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "the {} `{}`", self.knob, self.name)
    }
}

impl std::fmt::Debug for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("Choice").field("knob", &self.knob).field("name", &self.name).field("knobs", &self.knobs).finish_non_exhaustive()
    }
}

/// The knobs of a node having the choices `all` of the knob `knob`, which does what `doc` says: that
/// knob, at first the first of them, then each one's own. None where there is no choice.
pub(crate) fn knobs(knob: &'static str, doc: &'static str, all: &[Choice]) -> Vec<KnobDecl> {
    if all.is_empty() {
        return vec![];
    }
    let which = KnobDecl { name: knob, default: Some(0.0), doc, modes: modes(all.iter().map(|c| c.name).collect()), step: 1.0, ..KnobDecl::NONE };
    let own = |c: &Choice| {
        let name = c.name;
        c.knobs.iter().map(move |k| KnobDecl { doc: if k.doc.is_empty() { "" } else { kept(&format!("of the {knob} `{name}`: {}", k.doc)) }, ..*k })
    };
    std::iter::once(which).chain(all.iter().flat_map(own)).collect()
}

/// Which of `count` choices of the knob `knob` the values `knobs` pick, or why none.
pub(crate) fn chosen(knob: &str, count: usize, knobs: &Knobs) -> Result<usize, String> {
    let value = knobs.get(knob);
    (0..count).find(|k| *k as f64 == value).ok_or_else(|| format!("states {count} {knob}s, and none is numbered {value}"))
}

/// The modes named `names`, numbered in their order; those of the same names are kept once.
fn modes(names: Vec<&'static str>) -> &'static [Mode] {
    static ALL: Mutex<BTreeMap<Vec<&'static str>, &'static [Mode]>> = Mutex::new(BTreeMap::new());
    let mut all = ALL.lock().unwrap_or_else(PoisonError::into_inner);
    all.entry(names).or_insert_with_key(|names| {
        names.iter().enumerate().map(|(k, &name)| Mode { value: k as f64, name }).collect::<Vec<_>>().leak()
    })
}
