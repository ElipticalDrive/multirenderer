//! What open functions handed between pipelines are made over, as data ([`HandedClosure`]): how they
//! are made again stands in [`crate::asynchronous`].
use crate::wire::{self, Wire};

/// What a source hands on for one output read asynchronously: the stored form of one of its
/// pipeline's outputs (by name; an observed edge's: the observation's), or, for open functions,
/// the state words of the node instances they are made over (the source and every node instance
/// they call, in [`Called`] order, by id), then the stored words of the values they read (node
/// instance id, input), and the knobs those node instances' state was made with (see
/// [`CompiledPipeline::closure_words`]).
#[derive(Clone)]
pub(crate) enum Gift {
    Stored(String),
    Open(Vec<String>, Vec<(String, usize)>, Vec<(String, usize)>),
}

impl Gift {
    /// The output whose stored form it is, if it is one.
    pub(crate) fn stored(&self) -> Option<&String> {
        match self {
            Gift::Stored(name) => Some(name),
            Gift::Open(..) => None,
        }
    }
}

/// A node instance of those open functions handed between pipelines are made over, as the pipeline
/// reading them makes it again ([`closure`]): its id where it runs, its node and knobs,
/// per input it calls, the node instance (index among them) and output called, and per input
/// holding a stored value its open functions read, which value (numbered over all the node
/// instances, each value once: [`values`]); and the outputs of it called through a late or
/// asynchronous edge, which hold their type's empty value where that edge has none ([`empties`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Called {
    pub(crate) id: String,
    /// The pipeline's node instance it is (made again or not).
    pub(crate) origin: String,
    pub(crate) node: String,
    pub(crate) knobs: Vec<(String, f64)>,
    /// The features it is made without.
    pub(crate) without: Vec<&'static str>,
    pub(crate) calls: Vec<(usize, usize, usize)>,
    pub(crate) reads: Vec<(usize, usize)>,
    pub(crate) empties: Vec<usize>,
    /// What its ports hold of their types' sections ([`crate::parts`]).
    pub(crate) held: crate::parts::Held,
}

/// The outputs of the node instances made over `called` that may hold their type's empty value
/// (node instance id, output): whether each does crosses after the stored values' words.
pub(crate) fn empties(called: &[Called]) -> Vec<(String, usize)> {
    called.iter().flat_map(|c| c.empties.iter().map(|&o| (c.id.clone(), o))).collect()
}

/// The stored values the open functions made over `called` read, each once, as the node instance
/// (id) and input that read it first: whose words cross after the node instances'.
pub(crate) fn values(called: &[Called]) -> Vec<(String, usize)> {
    let mut out: Vec<Option<(String, usize)>> = vec![];
    for c in called {
        for &(input, v) in &c.reads {
            if out.len() <= v {
                out.resize(v + 1, None);
            }
            out[v].get_or_insert_with(|| (c.id.clone(), input));
        }
    }
    out.into_iter().map(|v| v.expect("every value numbered is read")).collect()
}

/// What open functions handed between pipelines are made over.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HandedClosure {
    /// Their node instance, then every node instance they call, at any depth ([`closure`]).
    pub(crate) instances: Vec<Called>,
    /// The output of the first one (its index) they are the value of.
    pub(crate) output: usize,
}

impl HandedClosure {
    /// What a source hands on for them.
    pub(crate) fn gift(&self) -> Gift {
        Gift::Open(self.instances.iter().map(|n| n.id.clone()).collect(), values(&self.instances), empties(&self.instances))
    }

    /// Itself, the node instances it is made over named as `id` names them where its source holds
    /// them.
    pub(crate) fn named(mut self, id: impl Fn(&str) -> String) -> HandedClosure {
        self.instances.iter_mut().for_each(|n| n.id = id(&n.id));
        self
    }

    /// Itself in a message to another machine, field by field.
    pub(crate) fn put(&self, m: wire::Out) -> wire::Out {
        let pairs = |m: wire::Out, l: &[(usize, usize)]| l.iter().fold(m.u64(l.len() as u64), |m, p| m.u64(p.0 as u64).u64(p.1 as u64));
        let bits = |m: wire::Out, l: &[(&'static str, crate::PartBits)]| l.iter().fold(m.u64(l.len() as u64), |m, p| p.1.put(m.str(p.0)));
        self.instances.iter().fold(m.u64(self.output as u64).u64(self.instances.len() as u64), |m, c| {
            let m = m.str(&c.id).str(&c.origin).str(&c.node);
            let m = c.knobs.iter().fold(m.u64(c.knobs.len() as u64), |m, k| m.str(&k.0).f64(k.1));
            let m = c.without.iter().fold(m.u64(c.without.len() as u64), |m, f| m.str(f));
            let m = c.calls.iter().fold(m.u64(c.calls.len() as u64), |m, x| m.u64(x.0 as u64).u64(x.1 as u64).u64(x.2 as u64));
            let m = pairs(m, &c.reads);
            let m = c.empties.iter().fold(m.u64(c.empties.len() as u64), |m, o| m.u64(*o as u64));
            let m = bits(bits(m, &c.held.inputs), &c.held.outputs);
            c.held.knobs.iter().fold(m.u64(c.held.knobs.len() as u64), |m, k| m.str(k.0).f64(k.1))
        })
    }

    /// What [`HandedClosure::put`] wrote.
    pub(crate) fn take(m: &mut wire::In) -> std::io::Result<HandedClosure> {
        fn list<T>(m: &mut wire::In, one: impl Fn(&mut wire::In) -> std::io::Result<T>) -> std::io::Result<Vec<T>> {
            (0..m.u64()?).map(|_| one(m)).collect()
        }
        let n = |m: &mut wire::In| m.u64().map(|v| v as usize);
        let output = n(m)?;
        let instances = list(m, |m| {
            Ok(Called {
                id: m.str()?,
                origin: m.str()?,
                node: m.str()?,
                knobs: list(m, |m| Ok((m.str()?, m.f64()?)))?,
                without: list(m, wire::In::name)?,
                calls: list(m, |m| Ok((n(m)?, n(m)?, n(m)?)))?,
                reads: list(m, |m| Ok((n(m)?, n(m)?)))?,
                empties: list(m, n)?,
                held: crate::parts::Held {
                    inputs: list(m, |m| Ok((m.name()?, crate::PartBits::take(m)?)))?,
                    outputs: list(m, |m| Ok((m.name()?, crate::PartBits::take(m)?)))?,
                    knobs: list(m, |m| Ok((m.name()?, m.f64()?)))?,
                },
            })
        })?;
        Ok(HandedClosure { instances, output })
    }
}
