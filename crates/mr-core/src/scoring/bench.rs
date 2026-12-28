//! What the checks are made with ([`Bench`]): a library, and beside it what no part of it says of
//! itself, for a check alone asks it: the known answers of its nodes, the cases a node is checked by
//! beyond what its inputs' types are fed, and which nodes make the values an edge type is fed.
use std::collections::{BTreeSet, HashMap};
use std::ops::{Deref, DerefMut};

use crate::known::{Known, MakeKnown, known_maker};
use crate::meta::MadeNode;
use crate::scoring::OwnCases;
use crate::{Library, Meaning, Node, Port};

/// A library to be checked, with what its checks need beside it. It is that library wherever one is
/// asked for.
#[derive(Clone)]
pub struct Bench {
    lib: Library,
    known: HashMap<&'static str, MakeKnown>,
    own: HashMap<&'static str, Vec<OwnCases>>,
    /// By an edge type's name ([`Port::category_name`]), the nodes feeding it.
    feeds: HashMap<String, Vec<&'static str>>,
}

impl Deref for Bench {
    type Target = Library;
    fn deref(&self) -> &Library {
        &self.lib
    }
}

impl DerefMut for Bench {
    fn deref_mut(&mut self) -> &mut Library {
        &mut self.lib
    }
}

/// A library of which nothing is known: no answers, no cases, no edge type fed.
impl From<Library> for Bench {
    fn from(lib: Library) -> Bench {
        Bench { lib, known: HashMap::new(), own: HashMap::new(), feeds: HashMap::new() }
    }
}

impl Bench {
    /// The library alone.
    pub fn library(&self) -> &Library {
        &self.lib
    }

    /// The library alone, what checks it left.
    pub fn into_library(self) -> Library {
        self.lib
    }

    /// It, node `node` having the known answers `known` gives, in place of any it had.
    pub fn knowing(mut self, node: &'static str, known: impl Fn() -> Vec<Known> + Send + Sync + 'static) -> Bench {
        self.known.insert(node, known_maker(known));
        self
    }

    /// It, node `node` checked by the cases `own` too, one list an input at most, in place of any.
    pub fn owning(mut self, node: &'static str, own: Vec<OwnCases>) -> Bench {
        self.own.insert(node, own);
        self
    }

    /// It, the edge type of `port` fed by the nodes `by`, in place of any: of those giving what an
    /// input reads, the first feeds it in every run, each other in a run of its own. One may be made
    /// from others' values (the hits of a query along a camera's rays).
    pub fn feeding(mut self, port: &Port, by: &[&'static str]) -> Bench {
        self.feeds.insert(port.category_name(), by.to_vec());
        self
    }

    /// What gives the known answers of node `node` ([`crate::known`]): a reference is trusted through
    /// them. None where it has none.
    pub fn known(&self, node: &str) -> MakeKnown {
        self.known.get(node).cloned().unwrap_or_else(|| known_maker(Vec::new))
    }

    /// The nodes having known answers, by name.
    pub fn answered(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.known.keys().copied()
    }

    /// The cases of its own node `node` is checked by.
    pub fn own(&self, node: &str) -> &[OwnCases] {
        self.own.get(node).map_or(&[], |o| o)
    }

    /// The nodes feeding an input of the type of `port`, by name: a node added to the library feeds
    /// nobody until it is named so. Of a type fed by none that is a member of another, those of that
    /// one, each of which gives one of its members.
    pub fn feeds(&self, port: &Port) -> &[&'static str] {
        let named = |name: &str| self.feeds.get(name).map(Vec::as_slice);
        named(&port.category_name()).or_else(|| self.of_whole(&port.category_name())).unwrap_or(&[])
    }

    /// The nodes feeding the type of members, itself fed, that has the member of name `name`, to any
    /// depth.
    fn of_whole(&self, name: &str) -> Option<&[&'static str]> {
        fn holds(port: &Port, name: &str) -> bool {
            let members = port.parts.as_ref().filter(|_| port.has_members()).map_or(0, |p| p.parts.len());
            (0..members).map(|k| port.member(k)).any(|m| m.category_name() == name || holds(&m, name))
        }
        let made = self.lib.made();
        let ports = made.edges.iter().chain(made.parts.iter().flat_map(|p| p.node.inputs.iter().chain(&p.node.outputs)));
        let whole = ports.filter(|p| p.has_members()).find(|p| self.feeds.contains_key(&p.category_name()) && holds(p, name))?;
        self.feeds.get(&whole.category_name()).map(Vec::as_slice)
    }

    /// Why no check of node `name` (`c`) is made, if none is: the library refuses it
    /// ([`crate::meta::refusal`]), or the cases of its own.
    pub fn refusal(&self, name: &str, c: &Node) -> Option<String> {
        let own = || self.own(name).iter().find_map(|o| o.refused(self, name, c).map(|why| format!("node `{name}` states cases of its own for `{}`: {why}", o.input)));
        crate::meta::refusal(self, name, c).or_else(own)
    }

    /// What no check could feed, or would be fed otherwise than is said, each in plain words: an input
    /// of a type fed by no node giving it, a node named as feeding a type that is no generator of the
    /// library, a generator feeding none that states not why ([`Node::unlisted`]), or one stating so
    /// though it feeds one; and what is known of a node the library has not. Asked of a whole
    /// library (one made for a test may hold types nothing is checked with).
    pub fn unfed(&self) -> Vec<String> {
        let made = self.lib.made();
        let mut out: Vec<String> = vec![];
        let mut say = |why: String| {
            if !out.contains(&why) {
                out.push(why);
            }
        };
        let generators = |p: &Port| -> Vec<&MadeNode> { self.feeds(p).iter().filter_map(|g| made.part(g)).filter(|q| q.meaning == Some(Meaning::Generator)).collect() };
        let mut types: Vec<(&String, &Vec<&'static str>)> = self.feeds.iter().collect();
        types.sort();
        for (ty, by) in types {
            for g in by.iter().filter(|g| made.part(g).is_none_or(|q| q.meaning != Some(Meaning::Generator))) {
                say(format!("edge type `{ty}` is fed by `{g}`, which is no generator of the library"));
            }
        }
        for p in &made.parts {
            for i in &p.node.inputs {
                if !generators(i).iter().any(|q| q.node.outputs.iter().any(|o| o.typed() == i.typed())) {
                    say(format!("node `{}`: its input `{}` is of edge type `{}`, which no generator giving it feeds: no check can feed it", p.name, i.name, i.category_name()));
                }
            }
        }
        let named: BTreeSet<&str> = self.feeds.values().flatten().copied().collect();
        for p in &made.parts {
            let forgotten = p.meaning == Some(Meaning::Generator) && !named.contains(p.name);
            match p.node.unlisted {
                None if forgotten => say(format!("generator `{}` feeds no edge type, so no check is fed by it, and it states not why (`Node::unlisted`)", p.name)),
                Some(_) if !forgotten => say(format!("node `{}` states why it feeds no edge type, but it is no generator or feeds one", p.name)),
                _ => {}
            }
        }
        let mut strange: Vec<&str> = self.known.keys().chain(self.own.keys()).copied().filter(|n| made.part(n).is_none()).collect();
        strange.sort_unstable();
        strange.into_iter().for_each(|n| say(format!("`{n}` has known answers or cases of its own, and is no node of the library")));
        out
    }
}
