//! The pipeline being split, and what is read of its node instances.
use std::collections::HashMap;

use crate::{Node, Library, gate::Gate, pipeline::{End, BuiltPipeline, InstanceSpec}, input::Input};

/// A pipeline being split, its gates and input nodes node instances of it.
pub(super) struct Whole<'a> {
    pub(super) pipeline: &'a BuiltPipeline,
    lib: &'a Library,
    pub(super) gates: &'a [Gate],
    inputs: &'a [Input],
    /// Per id, the first node instance of that id.
    index: HashMap<&'a str, usize>,
}

impl<'a> Whole<'a> {
    pub(super) fn new(pipeline: &'a BuiltPipeline, lib: &'a Library, gates: &'a [Gate], inputs: &'a [Input]) -> Whole<'a> {
        let index = pipeline.instances.iter().enumerate().rev().map(|(i, n)| (n.id.as_str(), i)).collect();
        Whole { pipeline, lib, gates, inputs, index }
    }

    /// The node instance of id `id`.
    pub(super) fn instance(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }

    /// The node instance `end` is an end at.
    pub(super) fn at(&self, end: &End) -> Option<usize> {
        self.instance(&end.instance)
    }

    pub(super) fn is_input(&self, n: usize) -> bool {
        self.inputs.iter().any(|i| i.instance == self.pipeline.instances[n].id)
    }

    pub(super) fn is_gate(&self, n: usize) -> bool {
        self.gates.iter().any(|g| g.instance == self.pipeline.instances[n].id)
    }

    /// Whether node instance `n` is a gate standing on an edge, not a far machine's run.
    pub(super) fn is_on_edge(&self, n: usize) -> bool {
        self.gates.iter().any(|g| g.instance == self.pipeline.instances[n].id && g.far().is_none())
    }

    /// Whether what node instance `n` gives follows from what it reads alone
    /// ([`Node::keeps_nothing`]), a far machine's run by all it runs there.
    pub(super) fn keeps_nothing(&self, n: usize) -> bool {
        let instance = &self.pipeline.instances[n];
        match self.gates.iter().find(|g| g.instance == instance.id).and_then(Gate::far) {
            Some(run) => run.keeps_nothing(),
            None => self.node(instance).is_some_and(|c| c.keeps_nothing()),
        }
    }

    /// Whether node instance `n` may ask for calls ([`Node::takes_timer`]); a far machine's run,
    /// whether all there that keep something may.
    pub(super) fn takes_timer(&self, n: usize) -> bool {
        let instance = &self.pipeline.instances[n];
        match self.gates.iter().find(|g| g.instance == instance.id).and_then(Gate::far) {
            Some(run) => run.is_timed(),
            None => self.node(instance).is_some_and(|c| c.takes_timer()),
        }
    }

    /// Whether node instance `n` is told that readers begin over ([`Node::takes_anew`]), a far
    /// machine's run as those there are.
    pub(super) fn takes_anew(&self, n: usize) -> bool {
        let instance = &self.pipeline.instances[n];
        match self.gates.iter().find(|g| g.instance == instance.id).and_then(Gate::far) {
            Some(run) => run.takes_anew(),
            None => self.node(instance).is_some_and(|c| c.takes_anew()),
        }
    }

    /// Whether an ordinary edge from `a` to `b` makes them one section's. An input node joins no
    /// sections by being read: whoever reads it, at whatever time, reads the value the caller set
    /// (the gates of its edge are that edge, so its section).
    pub(super) fn joins(&self, a: usize, b: usize) -> bool {
        !self.is_input(a) || self.is_on_edge(b)
    }

    /// What `instance` declares; none of an unknown node, refused by the pipeline it falls in.
    pub(super) fn node(&self, instance: &InstanceSpec) -> Option<Node> {
        match (self.gates.iter().find(|g| g.instance == instance.id), self.inputs.iter().find(|i| i.instance == instance.id)) {
            (Some(g), _) => Some(g.node(self.lib)),
            (_, Some(i)) => Some(i.node(self.lib)),
            _ => self.pipeline.declared(self.lib, instance),
        }
    }
}
