//! Siblings: nodes of one node type doing one job alike, each for one API ([`Node::api`]), known
//! together by their stem ([`Node::stem`]); the build says both by the file `STEM-API.rs` a node
//! stands in, listed as `STEM_API`. A pipeline names a sibling, or their stem: then the compiler
//! takes the one whose API a device of the node instance's place reaches (`compile/siblings.rs`),
//! and what is asked of the stem before that, its ports and knobs, is what any of them has
//! ([`Library::node`]).
//!
//! A node instance of one sibling is asked its open functions in the API of another too: that
//! one's code of them runs over the state the instance keeps ([`Library::beside_siblings`]), and a
//! stem split over devices of several APIs runs each share by the sibling there. Both are said to
//! the compiler as one node with code for several APIs, the form every node had before it could
//! have siblings: what makes one node of several is this file, and nothing else does.
use super::*;

/// A node instance of a sibling having no native code, whose open functions another sibling's object
/// answers natively: every other question is its own object's.
struct Answered {
    own: Box<dyn DynInstance>,
    other: Box<dyn DynInstance>,
    /// Per function of the node instance's, the other's of that name it is answered by.
    by: std::sync::Arc<Vec<Option<usize>>>,
}

impl DynInstance for Answered {
    fn call(&mut self, function: usize, io: &mut Io) {
        match self.by.get(function).copied().flatten() {
            Some(theirs) => self.other.call(theirs, io),
            None => self.own.call(function, io),
        }
    }
    fn coded(&mut self) -> &mut dyn Any {
        self.other.coded()
    }
    fn words_version(&self) -> u64 {
        self.own.words_version()
    }
    fn words(&self) -> Vec<Vec<u32>> {
        self.own.words()
    }
    fn words_since(&self, since: u64) -> Vec<Option<Vec<u32>>> {
        self.own.words_since(since)
    }
    fn grow(&mut self, read: &mut dyn FnMut(usize) -> Vec<u32>) -> Option<Vec<Vec<u32>>> {
        self.own.grow(read)
    }
    fn grow_reads(&self) -> Vec<usize> {
        self.own.grow_reads()
    }
    fn refusal_reads(&self) -> Vec<usize> {
        self.own.refusal_reads()
    }
    fn refused(&self, read: &mut dyn FnMut(usize) -> Vec<u32>) -> Option<String> {
        self.own.refused(read)
    }
    // Both hold the state, so both take it.
    fn takes_words(&self) -> bool {
        self.own.takes_words() && self.other.takes_words()
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        self.other.take_words(words.clone());
        self.own.take_words(words);
    }
}

impl Node {
    /// Whether it is what a stem is known as, no node by itself.
    pub(crate) fn is_stem(&self) -> bool {
        self.stem.is_some() && self.api.is_none()
    }

    /// Whether it is written for one API and has a function of that: such are run there or refused.
    /// What an edge type gives it to say back what it wants, running apart, is none.
    pub(crate) fn keeps_to_its_api(&self) -> bool {
        self.api.is_some_and(|own| self.functions.iter().any(|f| f.apis.contains(&own)))
    }

    /// Whether `other` is a sibling of it keeping its state in the same layout: what the one
    /// left there the other goes on from.
    pub(crate) fn goes_on_as(&self, other: &Node) -> bool {
        self.stem.is_some() && self.stem == other.stem && self.layout.is_some() && self.layout == other.layout
    }

    /// It with the code its sibling `other` has of its functions `of`, each run there as here over
    /// one state; `native`: whether `other` is for a native API and it is not. Or what keeps the two
    /// from being one node there.
    fn with_code_of(mut self, other: &Node, native: bool, of: impl Fn(&FnDecl) -> bool) -> Result<Node, String> {
        let api = other.api.expect("a sibling is for one API");
        let mut by = vec![None; self.functions.len()];
        for (k, f) in self.functions.iter().enumerate().filter(|(_, f)| of(f)) {
            let theirs = other.functions.iter().position(|g| g.name == f.name && g.apis.contains(&api));
            let Some(theirs) = theirs else { return Err(format!("has no function `{}`", f.name)) };
            let g = &other.functions[theirs];
            let named = |c: &Node, f: &FnDecl| {
                let reads = f.reads.iter().filter_map(|r| match *r {
                    Read::Input { input, .. } => c.inputs.get(input).map(|p| p.name),
                    _ => None,
                });
                let writes = f.writes.iter().filter_map(|w| match *w {
                    Write::Output { port, .. } => c.outputs.get(port).map(|p| p.name),
                    _ => None,
                });
                reads.chain(writes).collect::<Vec<_>>()
            };
            let facts = |f: &FnDecl| (f.domain, f.reads.clone(), f.writes.clone(), f.pure, f.band, f.formed.is_some());
            if facts(f) != facts(g) || named(&self, f) != named(other, g) {
                return Err(format!("states otherwise what its function `{}` runs over, reads or writes", f.name));
            }
            if (f.reads_state() || f.writes_state()) && !self.goes_on_as(other) {
                return Err("names no layout of its state that both keep".into());
            }
            by[k] = Some(theirs);
        }
        if by.iter().all(Option::is_none) {
            return Ok(self);
        }
        // Its code is chosen by the knobs of the node instance.
        if let Some(k) = other.knobs.iter().find(|k| !self.knobs.iter().any(|own| own.name == k.name)) {
            return Err(format!("has a knob `{}` more", k.name));
        }
        for (f, theirs) in self.functions.iter_mut().zip(&by).filter_map(|(f, k)| Some((f, (*k)?))) {
            f.apis.push(api);
            // What native code takes beside its inputs, that code says.
            if native {
                (f.formed, f.anew) = (other.functions[theirs].formed, other.functions[theirs].anew);
            }
        }
        self.code.extend(other.code(api).map(|code| (api, code)));
        if native {
            let (own, others, by) = (self.new.clone(), other.new.clone(), std::sync::Arc::new(by));
            self.new = instance_maker(move |k| Box::new(Answered { own: own(k), other: others(k), by: by.clone() }));
        }
        Ok(self)
    }
}

impl Library {
    /// The nodes of the stem `stem`, one per API it has one for, in the order of the library's APIs.
    pub fn siblings(&self, stem: &str) -> Vec<Node> {
        let mut all: Vec<Node> = vec![];
        for (api, _) in self.apis() {
            let Some((name, f)) = self.listed(&format!("{stem}_{api}")) else { continue };
            let c = self.declaration(name, f);
            if c.stem == Some(stem) && c.api == Some(*api) && all.first().is_none_or(|a| a.is == c.is) {
                all.push(c);
            }
        }
        all
    }

    /// Whether API `api` calls native code.
    fn is_native(&self, api: Option<&str>) -> bool {
        self.apis().iter().any(|(name, a)| Some(*name) == api && a.facts.native)
    }

    /// The siblings of `stem` as one node, if there are any: the native one first, with the ports and
    /// knobs any of them has, one that not every one has optional; and with the code of each that is
    /// one node with it, as a stem split over their devices is run ([`Library::apart`]).
    pub(crate) fn stem(&self, stem: &str) -> Option<Node> {
        let mut all = self.siblings(stem);
        all.sort_by_key(|c| !self.is_native(c.api));
        let mut one = all.first()?.clone();
        for c in &all[1..] {
            one = one.clone().with_code_of(c, false, |_| true).unwrap_or(one);
        }
        for c in &all {
            for (own, theirs) in [(&mut one.inputs, &c.inputs), (&mut one.outputs, &c.outputs)] {
                let lacks = |ports: &[Port], p: &Port| !ports.iter().any(|q| q.name == p.name);
                own.iter_mut().filter(|p| lacks(theirs, p)).for_each(|p| p.need = Need::Optional);
                let more: Vec<Port> = theirs.iter().filter(|p| lacks(own, p)).cloned().map(Port::optional).collect();
                own.extend(more);
            }
            let more: Vec<KnobDecl> = c.knobs.iter().filter(|k| !one.knobs.iter().any(|own| own.name == k.name)).copied().collect();
            one.knobs.extend(more);
        }
        Some(Node { api: None, listed: one.stem, ..one })
    }

    /// Why the siblings `all` cannot run one node instance in shares, if so: every function of
    /// theirs must be the same work, whichever runs it.
    pub(crate) fn apart(&self, all: &[&Node]) -> Option<String> {
        let mut all = all.to_vec();
        all.sort_by_key(|c| !self.is_native(c.api));
        let name = |c: &Node| c.listed.unwrap_or_default();
        let (one, rest) = all.split_first()?;
        rest.iter().find_map(|c| {
            let ports = |a: &[Port], b: &[Port]| a.iter().map(|p| p.name).eq(b.iter().map(|p| p.name));
            if !ports(&one.inputs, &c.inputs) || !ports(&one.outputs, &c.outputs) || one.functions.len() != c.functions.len() {
                return Some(format!("`{}` and `{}` state other inputs, outputs or functions", name(one), name(c)));
            }
            let why = (*one).clone().with_code_of(c, false, |_| true).err()?;
            Some(format!("beside `{}`, `{}` {why}", name(one), name(c)))
        })
    }

    /// `c`, a sibling as a pipeline runs it, with the code of each other sibling that can run its open
    /// functions over its state: callers in that one's API ask them there. One that cannot is left
    /// out, and such a caller is refused as one of a node without code for its API.
    pub(crate) fn beside_siblings(&self, mut c: Node) -> Node {
        let (Some(stem), Some(api)) = (c.stem, c.api) else { return c };
        for other in self.siblings(stem).iter().filter(|o| o.api != Some(api)) {
            let native = self.is_native(other.api);
            // The object of a native sibling is what its own code is called on.
            if native && self.is_native(Some(api)) {
                continue;
            }
            c = c.clone().with_code_of(other, native, |f| f.domain == Domain::Open).unwrap_or(c);
        }
        c
    }
}
