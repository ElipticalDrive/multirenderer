//! Feeding a pipeline from outside. A generator ([`crate::Meaning::Generator`]) makes values for
//! the input nodes of a pipeline; it is no node instance of the pipeline it feeds. A [`Generated`]
//! is a pipeline whose sources are input nodes, with the generators feeding them, generators
//! reading only generators: what is shown and counted is the pipeline; what is compiled and run is
//! the two joined ([`Generated::joined`]), so a generator may run where the pipeline does, on any
//! device.

use crate::pipeline::{EdgeSpec, End, BuiltPipeline, GroupSpec, INPUT_PORT, InputSpec, InstanceSpec};
use crate::Library;

/// A pipeline and the generators feeding its input nodes.
#[derive(Clone, Debug, PartialEq)]
pub struct Generated {
    /// The pipeline: what feeds it from outside comes in by input nodes.
    pub pipeline: BuiltPipeline,
    /// The generators, each node instance at its place among the joined pipeline's node instances.
    pub generators: Vec<(usize, InstanceSpec)>,
    /// The edges between generators, each at its place among the joined pipeline's edges.
    pub between: Vec<(usize, EdgeSpec)>,
    /// Per input node the pipeline holds for a generator, the generator's output feeding it.
    pub feeds: Vec<(String, End)>,
}

impl Generated {
    /// `pipeline`, nothing feeding it from outside yet.
    pub fn new(pipeline: BuiltPipeline) -> Generated {
        Generated { pipeline, generators: vec![], between: vec![], feeds: vec![] }
    }

    /// Whether node instance `id` is a generator feeding the pipeline.
    fn is_generator(&self, id: &str) -> bool {
        self.generators.iter().any(|(_, n)| n.id == id)
    }

    /// Adds node instance `n`: into the feed where it is a `generator`, else into the pipeline;
    /// either way last among the joined pipeline's node instances.
    pub fn instance(&mut self, n: InstanceSpec, generator: bool) {
        if generator {
            self.generators.push((self.pipeline.instances.len() + self.generators.len(), n));
        } else {
            self.pipeline.instances.push(n);
        }
    }

    /// Adds edge `e`, last among the joined pipeline's edges: between generators in the feed; from
    /// a generator to a node instance of the pipeline from the input node the generator's output
    /// feeds ([`Generated::input`]). A generator reads only generators: an edge from the pipeline
    /// to one is a fault of the caller.
    pub fn edge(&mut self, lib: &Library, mut e: EdgeSpec) {
        match (self.is_generator(&e.from.instance), self.is_generator(&e.to.instance)) {
            (true, true) => self.between.push((self.pipeline.edges.len() + self.between.len(), e)),
            (true, false) => {
                e.from = self.input(lib, &e.from);
                self.pipeline.edges.push(e);
            }
            (false, true) => panic!("generator `{}` reads `{}`: a generator reads only generators", e.to.instance, e.from.instance),
            (false, false) => self.pipeline.edges.push(e),
        }
    }

    /// Adds group `g`, a member that is a generator's output by the input node it feeds.
    pub fn group(&mut self, lib: &Library, mut g: GroupSpec) {
        for (_, from) in &mut g.members {
            if self.is_generator(&from.instance) {
                *from = self.input(lib, from);
            }
        }
        self.pipeline.groups.push(g);
    }

    /// Adds pipeline output `name` showing `end`, a generator's output by the input node it feeds.
    pub fn output(&mut self, lib: &Library, name: String, end: End) {
        let end = if self.is_generator(&end.instance) { self.input(lib, &end) } else { end };
        self.pipeline.outputs.push((name, end));
    }

    /// The end of the input node `INSTANCE_PORT` generator output `from` feeds, of the output's
    /// type; added where not yet.
    fn input(&mut self, lib: &Library, from: &End) -> End {
        let name = format!("{}_{}", from.instance, from.port);
        if !self.feeds.iter().any(|(n, _)| *n == name) {
            let node = &self.generators.iter().find(|(_, n)| n.id == from.instance).expect("a generator").1.node;
            let made = lib.made();
            let ty = made.part(node).and_then(|p| p.node.outputs.iter().find(|o| o.name == from.port)).map_or(String::new(), |o| o.category_name());
            self.pipeline.inputs.push(InputSpec { name: name.clone(), ty, fields: vec![], knobs: vec![], places: Default::default() });
            self.feeds.push((name.clone(), from.clone()));
        }
        End { instance: name, port: INPUT_PORT.into() }
    }

    /// Copies `way`'s node instances and edges (as joined) into this, their ids prefixed with
    /// `prefix`, each generator staying one; gives the id of its node instance `id`.
    pub(crate) fn splice(&mut self, lib: &Library, way: &Generated, prefix: &str, id: &str) -> String {
        let renamed = |s: &str| format!("{prefix}{s}");
        let joined = way.joined();
        for n in &joined.instances {
            let generator = way.is_generator(&n.id);
            self.instance(InstanceSpec { id: renamed(&n.id), ..n.clone() }, generator);
        }
        for g in &joined.groups {
            let mut g = g.clone();
            g.name = renamed(&g.name);
            g.members.iter_mut().for_each(|(_, from)| from.instance = renamed(&from.instance));
            self.group(lib, g);
        }
        for e in &joined.edges {
            let mut e = e.clone();
            e.from.instance = renamed(&e.from.instance);
            e.to.instance = renamed(&e.to.instance);
            self.edge(lib, e);
        }
        renamed(id)
    }

    /// The pipeline and its generators as one, as compiled and run: each input node fed so gone,
    /// what read it reading the generator's output.
    pub fn joined(&self) -> BuiltPipeline {
        let mut g = self.pipeline.clone();
        let fed = |end: &End| self.feeds.iter().find(|(n, _)| *n == end.instance).map(|(_, from)| from.clone());
        for i in &g.inputs {
            if let Some(from) = fed(&End { instance: i.name.clone(), port: INPUT_PORT.into() }).filter(|_| !i.fields.is_empty()) {
                g.stated.push((from, i.fields.clone()));
            }
        }
        g.inputs.retain(|i| fed(&End { instance: i.name.clone(), port: INPUT_PORT.into() }).is_none());
        for e in &mut g.edges {
            if let Some(from) = fed(&e.from) {
                e.from = from;
            }
        }
        for (_, end) in g.outputs.iter_mut().chain(g.groups.iter_mut().flat_map(|g| &mut g.members)) {
            if let Some(from) = fed(end) {
                *end = from;
            }
        }
        for (i, n) in &self.generators {
            g.instances.insert(*i, n.clone());
        }
        for (i, e) in &self.between {
            g.edges.insert(*i, e.clone());
        }
        g
    }
}
