//! Features lost at a node instance though what it declares says it does them: read through a part
//! nothing on the path gives, or needing an input left unconnected for what is requested
//! ([`unmet`]).
//!
//! A part a type gives by itself ([`crate::Follows`]) reaches its reader whether or not a node
//! instance gives it, so the reader's code alone does not say that a feature reading it is done. It
//! is done where what writes the value gives the part, and where nothing could: the value lacks
//! what the part is made of. It could be given where a node of the library, taking a value of the
//! type and handing it on with the part, reads of it with the same feature parts the value's writer
//! gives itself. There the feature is lost. So it is at a node instance that gives the part and
//! does the feature by an input nothing feeds: it stands there giving none.
use std::collections::{HashMap, HashSet};

use super::{is_bound, unfed_by, writers};
use crate::parts::Held;
use crate::pipeline::{BuiltPipeline, EdgeSpec};
use crate::{Node, Feature, Library, Parts, Port, Said};

/// A feature a node instance reads through a part that nothing gives, where something could, or
/// does only by an input nothing feeds.
#[derive(Clone)]
pub(super) struct Ungiven {
    /// The node instance losing it.
    pub instance: usize,
    pub feature: &'static str,
    /// Where, as said: the edge out of the node instance not giving the part, or the input.
    pub at: String,
    /// Why it is lost there, as said.
    pub why: String,
}

/// Every feature a node instance of `pipeline` reads through a part nothing gives, where something
/// could (see the module's text): of each read, traced back through the outputs carrying it.
pub(super) fn ungiven(pipeline: &BuiltPipeline, comps: &[Option<Node>], lib: &Library) -> Vec<Ungiven> {
    let mut out = vec![];
    for (n, c) in comps.iter().enumerate() {
        let Some(c) = c else { continue };
        for input in &c.inputs {
            for &(part, feature) in &input.reads {
                let Some(feature) = feature else { continue };
                let reads = |lacks: String| {
                    format!("where `{}` does it by the part `{part}` of its input `{}`: {lacks}", pipeline.instances[n].id, input.name)
                };
                let lost = lacking(pipeline, comps, lib, (n, input), part, feature);
                let ungiven = |(edge, lacks): (EdgeSpec, String)| Ungiven {
                    instance: n,
                    feature: feature.name,
                    at: format!("{} -> {}", edge.from, edge.to),
                    why: reads(lacks),
                };
                out.extend(lost.map(ungiven));
            }
        }
    }
    out
}

/// Every feature a node instance loses by an input it can do without but while features are
/// requested together ([`Port::needed_while`](fn@Port::needed_while)), left unconnected: where one
/// of them is not requested, that one, which cannot be added; where each is, the last. `held`: what
/// each node instance's inputs hold of what is requested ([`crate::parts::stated`]).
pub(super) fn unmet(pipeline: &BuiltPipeline, comps: &[Option<Node>], held: &HashMap<String, Held>) -> Vec<Ungiven> {
    let mut out = vec![];
    for (n, c) in comps.iter().enumerate() {
        let (Some(c), id) = (c, &pipeline.instances[n].id) else { continue };
        let requested = |f: &str| {
            let of = |p: &Port| p.parts.as_ref().is_some_and(|t| t.stated.contains(&f) && held.get(id).is_some_and(|h| h.input(p.name) & t.bits([f]) != 0));
            c.inputs.iter().any(of)
        };
        for input in c.inputs.iter().filter(|i| !i.needed_while.is_empty() && !is_bound(pipeline, n, i.name)) {
            let (met, open): (Vec<&Said>, Vec<&Said>) = input.needed_while.iter().partition(|s| s.holds(requested, |_| None));
            let last = |of: &[&Said]| of.iter().rev().find_map(|s| if let Said::Requested(f) = s { Some(*f) } else { None });
            let lost = match open[..] {
                [] => last(&met),
                [_] => last(&open),
                _ => None,
            };
            let asked = input.needed_while.iter().filter_map(|s| if let Said::Requested(f) = s { Some(*f) } else { None });
            let why = format!("which `{id}` needs where {} are requested together, and nothing is connected to it", super::named(asked));
            out.extend(lost.map(|feature| Ungiven { instance: n, feature, at: format!("{id}.{}", input.name), why }));
        }
    }
    out
}

/// The first edge, going back from input `input` of node instance `n`, whose writer does not give
/// `part`, read with `feature`, where it could be given; and what is lacking, as said.
fn lacking(
    pipeline: &BuiltPipeline,
    comps: &[Option<Node>],
    lib: &Library,
    (n, input): (usize, &Port),
    part: &'static str,
    feature: Feature,
) -> Option<(EdgeSpec, String)> {
    let mut todo = writers(pipeline, comps, n, input.name);
    let mut seen = HashSet::new();
    while let Some((edge, at)) = todo.pop() {
        if !seen.insert(at) {
            continue;
        }
        let (m, c) = (at.0, comps[at.0].as_ref()?);
        let (id, out) = (&pipeline.instances[m].id, &c.outputs[at.1]);
        if out.gives.contains(&part) {
            let by = unfed_by(c, |i| is_bound(pipeline, m, i)).into_iter().find(|(_, features)| features.contains(feature.name));
            if let Some((by, _)) = by {
                return Some((edge.clone(), format!("`{id}` gives it only by its input `{}`, which nothing feeds", by.name)));
            }
            continue;
        }
        if !out.carries.is_empty() {
            todo.extend(out.carries.iter().flat_map(|i| writers(pipeline, comps, m, i)));
        } else if out.given_bits(out.parts.as_ref().map_or(0, |p: &Parts| p.bits([part]))) != 0
            && let Some((giver, from)) = giver(lib, out, part, feature)
        {
            let from = super::named(from);
            let lacks = format!("`{id}` gives none, though it gives {from}, of which `{giver}` placed after it gives it");
            return Some((edge.clone(), lacks));
        }
    }
    None
}

/// The first node of the library that gives `part` of a value as `out` writes it, handed on
/// by it, and the parts it reads of that value with `feature` to do so, all given by `out` itself.
fn giver(lib: &Library, out: &Port, part: &str, feature: Feature) -> Option<(&'static str, Vec<&'static str>)> {
    lib.made().parts.iter().find_map(|p| {
        let c = &p.node;
        let giving = c.outputs.iter().filter(|o| o.ty == out.ty && o.gives.contains(&part));
        let taken = giving.flat_map(|o| &o.carries).filter_map(|name| c.inputs.iter().find(|i| i.name == *name && i.ty == out.ty));
        taken.into_iter().find_map(|input| {
            let read: Vec<&str> = input.reads.iter().filter(|(_, f)| *f == Some(feature)).map(|(r, _)| *r).collect();
            (!read.is_empty() && read.iter().all(|r| out.gives.contains(r))).then_some((p.name, read))
        })
    })
}
