//! Sections in lockstep: where an asynchronous edge between two sections the scheduler runs makes
//! no difference to any value, its two sections are one, the edge an ordinary one inside it.
//!
//! Two sections are in lockstep where the reading one has work only when the writing one finished
//! a value, and each such value is one run of it: nothing else ever gives it anything new, what
//! it gives depends on that value alone, and nothing but it takes the writing section's values.
//! Then running the reader directly after the writer, in the writer's run, gives for each value the
//! writer makes the very value the two sections apart give for it, in the same order. What two
//! sections apart may give besides is one value made of no value at all (the reader's first run,
//! where none was there yet, on its input's empty value; its functions pure, it runs again only
//! once one is): whether that happens is the schedule's, so no value is owed to it, and in lockstep
//! it does not happen.
//!
//! Which sections in lockstep are merged is a compile-time option ([`Merge`]): none; those on the
//! cores of one unit (the default: a placement the pipeline states is kept, each unit a domain of
//! control of its own); or those on units of one machine too, which one compiled section holds,
//! each node instance still running on its unit's cores, only that the two sections run at once
//! lost. Units of two machines meet only through gates, which stay apart. A writing section that
//! makes outputs stays apart too: the caller takes them at its own pace.
//!
//! [`apart`] is the whole rule, read from the pipeline and from what its node instances state of
//! themselves before anything is compiled. The pipeline is split again with the edges it lets go
//! made ordinary ([`crate::asynchronous`]), so whatever holds within a section (order, placement,
//! the rules of fusion, observing) holds across them, by the same code, and a chain of any length
//! is one section.
use std::collections::HashSet;

use crate::{Node, Merge, asynchronous::{AsyncEdge, SectionId}, pipeline::{BuiltPipeline, Timing}};

/// A pipeline as split, for [`apart`].
pub(crate) struct Parts<'a> {
    pub(crate) pipeline: &'a BuiltPipeline,
    /// Per node instance of the pipeline, its section.
    pub(crate) of: &'a [SectionId],
    /// Every asynchronous edge between two sections.
    pub(crate) edges: &'a [AsyncEdge],
    /// What a node instance of the pipeline declares.
    pub(crate) node: &'a dyn Fn(usize) -> Option<Node>,
    pub(crate) is_gate: &'a dyn Fn(usize) -> bool,
    pub(crate) is_input: &'a dyn Fn(usize) -> bool,
    /// The cores the producer of that index runs on ([`crate::scheduler`]).
    pub(crate) home: &'a dyn Fn(usize) -> usize,
    /// The joining section joining what a node instance (by id) makes, if one does.
    pub(crate) joined: &'a dyn Fn(&str) -> Option<String>,
    /// Where the functions a node instance's section holds of it run, the node instance's others in
    /// another section ([`crate::pipeline::Half`]); none of any other node instance.
    pub(crate) held_on: &'a dyn Fn(usize) -> Option<String>,
    /// Which sections in lockstep are merged.
    pub(crate) merge: Merge,
}

impl Parts<'_> {
    fn instances(&self, part: SectionId) -> impl Iterator<Item = usize> {
        self.of.iter().enumerate().filter(move |&(_, &p)| p == part).map(|(n, _)| n)
    }

    /// The sections of `e`'s source and of its reader.
    fn ends(&self, e: &AsyncEdge) -> (SectionId, SectionId) {
        (self.of[e.from], self.of[e.to])
    }

    /// Whether what `from` finishes reaches `to` through asynchronous edges.
    fn reaches(&self, from: SectionId, to: SectionId) -> bool {
        let (mut seen, mut next) = (HashSet::from([from]), vec![from]);
        while let Some(at) = next.pop() {
            next.extend(self.edges.iter().map(|e| self.ends(e)).filter(|ends| ends.0 == at).map(|ends| ends.1).filter(|&p| seen.insert(p)));
        }
        seen.contains(&to)
    }
}

/// Why the two sections asynchronous edge `e` joins stay apart: they are not provably in lockstep,
/// or merging them is not asked for; `None` where they run as one. It speaks of the two sections,
/// so says the same of every edge from the one to the other.
pub(crate) fn apart(parts: &Parts, e: &AsyncEdge) -> Option<String> {
    let why = unmerged(parts, e);
    match parts.merge {
        Merge::Off => Some(why.unwrap_or_else(|| "they are in lockstep, but the option `merge` is off".into())),
        _ => why,
    }
}

/// Why the two sections `e` joins are not to be merged at a setting of [`Merge`] merging some.
fn unmerged(parts: &Parts, e: &AsyncEdge) -> Option<String> {
    let pipeline = parts.pipeline;
    let id = |n: usize| &pipeline.instances[n].id;
    let source = |e: &AsyncEdge| id(e.from);
    let (writer, reader) = parts.ends(e);
    let (Some(from), Some(to)) = (writer, reader) else {
        return Some("the caller asks for its part's values at its own pace".into());
    };
    // The pipeline placed them apart: each runs under the control of its own unit.
    if parts.merge != Merge::Machine && (parts.home)(from) != (parts.home)(to) {
        return Some("its two parts run on the cores of two units".into());
    }
    let gate = |part| parts.instances(part).any(parts.is_gate);
    if gate(reader) || parts.instances(writer).all(parts.is_gate) {
        return Some("it passes a gate, whose waits cannot be known in advance".into());
    }
    if parts.instances(writer).all(parts.is_input) {
        return Some(format!("the caller sets `{}` at its own pace", source(e)));
    }
    // Back to the writer: each would need the other's value first.
    if parts.reaches(reader, writer) {
        return Some("its two parts are on a cycle".into());
    }
    let between = || parts.edges.iter().filter(|d| parts.ends(d) == (writer, reader));
    if let Some(join) = between().find_map(|d| (parts.joined)(source(d))) {
        return Some(format!("it carries what the {join} joins, the one place that waits"));
    }
    // More than one lets the writer run ahead of its reader: asked for on the edge, used.
    if let Some(d) = between().find(|d| d.waiting != Some(1)) {
        let most = d.waiting.map_or("any number".into(), |n| n.to_string());
        return Some(format!("{most} of the values of `{}` may wait: it may run ahead of its reader", source(d)));
    }
    if let Some(d) = parts.edges.iter().find(|d| parts.of[d.to] == reader && parts.of[d.from] != writer) {
        return Some(format!("its reader's part also reads `{}`, made at another pace", source(d)));
    }
    if let Some(d) = parts.edges.iter().find(|d| parts.of[d.from] == writer && parts.of[d.to] != reader) {
        let by = id(d.to);
        return Some(format!("its writer's part is also read by `{by}`, at another pace"));
    }
    // What the writer's section makes for the caller, the caller takes at its own pace.
    let makes = |(_, e): &&(String, crate::pipeline::End)| parts.instances(writer).any(|n| pipeline.instances[n].id == e.instance);
    if let Some((name, _)) = pipeline.outputs.iter().find(makes) {
        return Some(format!("its writer's part also makes the output `{name}`, which the caller takes at its own pace"));
    }
    // An input node is in every section reading it.
    let at = |instance: &str| pipeline.instances.iter().position(|m| m.id == instance);
    let input_read = pipeline.edges.iter().filter(|e| !e.timing.is_asynchronous()).find_map(|e| {
        let (from, to) = (at(&e.from.instance)?, at(&e.to.instance)?);
        ((parts.is_input)(from) && parts.of[to] == reader).then_some(from)
    });
    if let Some(n) = input_read {
        return Some(format!("its reader's part reads `{}`, which the caller sets at its own pace", id(n)));
    }
    // A reader keeping something from run to run is another after a run on no value.
    let within = |n: &str| pipeline.instances.iter().position(|m| m.id == n).is_some_and(|n| parts.of[n] == reader);
    let mut own = pipeline.edges.iter().filter(|e| within(&e.from.instance) && within(&e.to.instance));
    if let Some(e) = own.find(|e| e.timing == Timing::Late || e.timing.is_asynchronous()) {
        return Some(format!("its reader's part keeps the value of `{}` from run to run", e.from.instance));
    }
    parts.instances(reader).find_map(|n| {
        // A node instance of an unknown node is refused where its section is checked.
        let declared = (parts.node)(n)?;
        let f = declared.functions.iter().find(|f| !f.pure || f.writes_state())?;
        Some(format!("`{}.{}` states no purity: it may keep something from run to run", id(n), f.name))
    })
}

/// Sections that would hold functions of one node instance on different engines are not merged, in
/// lockstep or not: a node instance is on one engine in a pipeline, and a function of it is on
/// another processor than its others only as another section. `said` is what [`apart`] says of each
/// edge of the pipeline; the edges of every set of sections that would run as one and hold such
/// functions are said to stay apart, with that reason. Decided over the whole set, not edge by
/// edge: two sections holding such functions may be joined through a third.
pub(crate) fn on_one_engine(parts: &Parts, said: &mut [Option<Result<(), String>>]) {
    let merged = |said: &[Option<Result<(), String>>], e: &AsyncEdge| said[e.edge] == Some(Ok(()));
    let pipeline = parts.pipeline;
    // Per node instance holding such functions: the node instance they are of, and where they run.
    let held: Vec<(usize, &str, String)> = (0..pipeline.instances.len())
        .filter_map(|n| Some((n, pipeline.half(&pipeline.instances[n].id)?.of.as_str(), (parts.held_on)(n)?)))
        .collect();
    if held.is_empty() {
        return;
    }
    // Per section, the first of those it runs as one with.
    let ends = |e: &AsyncEdge| Some((parts.of[e.from]?, parts.of[e.to]?));
    let count = parts.of.iter().flatten().max().map_or(0, |k| k + 1);
    let mut one: Vec<usize> = (0..count).collect();
    for _ in 0..count {
        for (a, b) in parts.edges.iter().filter(|e| merged(said, e)).filter_map(ends) {
            let least = one[a].min(one[b]);
            (one[a], one[b]) = (least, least);
        }
    }
    let set = |n: usize| parts.of[n].map(|k| one[k]);
    for (k, (a, of, on)) in held.iter().enumerate() {
        let Some((_, _, other)) = held[..k].iter().find(|(b, instance, other)| instance == of && other != on && set(*b) == set(*a) && set(*a).is_some()) else { continue };
        let why = format!(
            "they would hold functions of `{of}` that run on different engines ({other}; {on}), and a node instance is on one engine in a pipeline"
        );
        for e in parts.edges.iter().filter(|e| ends(e).is_some_and(|(x, _)| Some(one[x]) == set(*a))) {
            if merged(said, e) {
                said[e.edge] = Some(Err(why.clone()));
            }
        }
    }
}
