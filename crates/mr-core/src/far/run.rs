//! What a pipeline puts on a far machine, as each end has it: there, the node instances of that
//! machine's units with an input node per value entering them and an output per value leaving them
//! ([`cut`]); here, one node instance of the system's own in the place of them all ([`Run`]), an
//! input per value entering and an output per value leaving, its one function, once a run, one shot
//! of the far side. So whatever orders the node instances of a pipeline orders the far machine's
//! among them.
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard, PoisonError, atomic::{AtomicBool, Ordering}},
    time::Instant,
};

use crate::{
    Access, Node, Domain, DynInstance, FnDecl, GridSize, InputElement, Invalid, Io, Knob, Library, Need, Port, Read, Shape, Why,
    asynchronous::{Gift, HandedClosure, Tap},
    compile::Arrivals,
    model::{Out, Write},
    of_system::Requests,
    scheduler::waiting,
    pipeline::{BuiltPipeline, EdgeSpec, End, INPUT_PORT, InputSpec, Opened, Timing},
    wire,
};
use super::{Fault, Lost, Session, identity};

/// The machine of node instance `instance` of `pipeline` (an input node's, a group's or one's the
/// compiler puts there is this one).
pub(crate) fn machine_of<'g>(pipeline: &'g BuiltPipeline, instance: &str) -> &'g crate::Machine {
    static THIS: crate::Machine = crate::Machine::This;
    match pipeline.instances.iter().find(|n| n.id == instance) {
        Some(n) => pipeline.topology.machine_of(n),
        _ => &THIS,
    }
}

/// `pipeline` with what stands on its far machines `lost` on the fallbacks they name
/// ([`crate::Fallback`]), else as it is: each node instance there on that unit, the topology the
/// same. A machine of `lost` naming none keeps its node instances.
pub(crate) fn diverted<'a>(pipeline: &BuiltPipeline, lost: impl IntoIterator<Item = &'a str>) -> BuiltPipeline {
    let mut out = pipeline.clone();
    for machine in lost {
        let Some(unit) = pipeline.topology.fallback(machine) else { continue };
        let there = pipeline.instances.iter().map(|n| pipeline.topology.machine_of(n).far() == Some(machine));
        out.instances.iter_mut().zip(there).filter(|n| n.1).for_each(|(n, _)| n.unit = Some(unit.name.clone()));
    }
    out
}

/// The id of the node instance here running section `section` of machine `machine`'s node instances
/// ([`sections`]; those after the first told apart by number): no name of a pipeline's, which
/// are words.
fn instance_of(machine: &str, section: usize) -> String {
    match section {
        0 => format!("far run of {machine}"),
        k => format!("far run of {machine} ({})", k + 1),
    }
}

/// The sections of machine `machine` in `pipeline` ([`crate::groups::direct`]): its node instances,
/// those joined by edges that are not asynchronous one section, in the order of their first node
/// instances. A section is run by a far run of its own, so what an asynchronous edge parts runs at
/// its own pace on a far machine as here.
pub(crate) fn sections(pipeline: &BuiltPipeline, machine: &str) -> Vec<Vec<String>> {
    let there = pipeline.instances.iter().filter(|n| machine_of(pipeline, &n.id).far() == Some(machine));
    let instances: Vec<&str> = there.map(|n| n.id.as_str()).collect();
    let at = |id: &str| instances.iter().position(|n| *n == id);
    // Per node instance, the first node instance of its section.
    let mut first: Vec<usize> = (0..instances.len()).collect();
    for e in pipeline.edges.iter().filter(|e| !e.timing.is_asynchronous()) {
        let Some(to) = at(&e.to.instance) else { continue };
        for from in pipeline.sources(&e.from).iter().filter_map(|s| at(&s.instance)) {
            let (a, b) = (first[from].min(first[to]), first[from].max(first[to]));
            first.iter_mut().filter(|f| **f == b).for_each(|f| *f = a);
        }
    }
    let of = |k: usize| (0..instances.len()).filter(|&j| first[j] == k).map(|j| instances[j].to_string()).collect();
    (0..instances.len()).filter(|&k| first[k] == k).map(of).collect()
}

/// The id of the node instance here running node instance `instance` of `pipeline`, where it is on
/// a far machine.
pub(crate) fn run_with(pipeline: &BuiltPipeline, instance: &str) -> Option<String> {
    let machine = machine_of(pipeline, instance).far()?;
    let sections = sections(&crate::groups::direct(pipeline), machine);
    Some(instance_of(machine, sections.iter().position(|s| s.iter().any(|n| n == instance))?))
}

/// Whether node instance `instance` is one of `instances`, a section's.
fn on(instances: &[String], instance: &str) -> bool {
    instances.iter().any(|n| n == instance)
}

/// Whether what `end` reads is made by `instances` alone (a group's, every member's).
fn made_on(pipeline: &BuiltPipeline, instances: &[String], end: &End) -> bool {
    pipeline.sources(end).iter().all(|s| on(instances, &s.instance))
}

/// Where output `from` of `pipeline` carries open functions: the node instances they are made over
/// (its node instance, then every node instance they call, at any depth, each once) and the edges
/// they call through, by index.
pub(crate) fn made_over(pipeline: &BuiltPipeline, lib: &Library, from: &End) -> Option<(Vec<String>, Vec<usize>)> {
    let node = |id: &str| crate::parts::node(lib, pipeline, pipeline.instances.iter().find(|n| n.id == id)?);
    let c = node(&from.instance)?;
    let o = c.outputs.iter().position(|p| p.name == from.port)?;
    if !c.functions.iter().any(|f| f.writes.contains(&Write::Output { port: o, how: Out::Callable })) {
        return None;
    }
    let (mut instances, mut edges) = (vec![from.instance.clone()], vec![]);
    let mut k = 0;
    while k < instances.len() {
        let c = node(&instances[k]);
        for f in c.iter().flat_map(|c| &c.functions).filter(|f| f.domain == Domain::Open) {
            for r in &f.reads {
                let Read::Input { input, how: Access::Calls } = *r else { continue };
                let port = &c.as_ref().expect("its function").inputs[input];
                for (j, e) in pipeline.edges.iter().enumerate() {
                    if e.to.instance == instances[k] && crate::lists::enters(port, &e.to.port) && !edges.contains(&j) {
                        edges.push(j);
                        if !instances.contains(&e.from.instance) {
                            instances.push(e.from.instance.clone());
                        }
                    }
                }
            }
        }
        k += 1;
    }
    Some((instances, edges))
}

/// An edge entering a far machine's node instances, and the input node its value is there.
#[derive(Clone)]
struct Enters {
    /// Its index in the pipeline.
    edge: usize,
    /// The input node's name: the output's (`cam.camera`), an input node's or a group's own.
    name: String,
    /// The port reading it, as the pipeline names it.
    port: String,
    /// The member of the output's type that port is of and takes alone (`PART`, `PART.SUB`:
    /// [`Port::member_of`]); empty where it takes the whole. Known to the caller's side ([`there`]).
    takes: &'static str,
}

/// The edges of `pipeline` ([`crate::groups::direct`]) entering `instances`, a section's. Those
/// with no mark reading one output are one input node there; any other has its own (its value may
/// be another in the same run), those of one output told apart by number. The timing and the gates
/// are kept here, so no name says them.
fn entering(pipeline: &BuiltPipeline, instances: &[String]) -> Vec<Enters> {
    // Per output, how many input nodes it has, and the one of the edges with no mark.
    let mut seen: HashMap<String, (usize, Option<String>)> = HashMap::new();
    let mut out = vec![];
    for (edge, e) in pipeline.edges.iter().enumerate() {
        if !on(instances, &e.to.instance) || made_on(pipeline, instances, &e.from) {
            continue;
        }
        let whole = e.from.port == INPUT_PORT && !pipeline.instances.iter().any(|n| n.id == e.from.instance);
        let output = if whole { e.from.instance.clone() } else { e.from.to_string() };
        let plain = e.timing.in_run() && e.gates.is_empty() && e.observe.is_none();
        let (count, shared) = seen.entry(output.clone()).or_default();
        let name = match shared.clone().filter(|_| plain) {
            Some(name) => name,
            None => {
                *count += 1;
                let name = if *count == 1 { output } else { format!("{output} ({count})") };
                if plain {
                    *shared = Some(name.clone());
                }
                name
            }
        };
        out.push(Enters { edge, name, port: e.to.port.clone(), takes: "" });
    }
    out
}

/// An input of a far machine's node instance hearing what is said over an edge ([`crate::asking`]),
/// and the input node its value is there where that crosses.
#[derive(Clone)]
struct Heard {
    end: End,
    /// The input node's name: no name of a pipeline's, which are words.
    name: String,
    ty: String,
}

/// What [`Heard::name`] begins with.
const HEARD: &str = "heard by ";

/// Whether input node `name` of a far machine's part holds what one of its node instances hears.
pub(super) fn is_heard(name: &str) -> bool {
    name.starts_with(HEARD)
}

/// What the `instances`, a section's, of `pipeline` may hear and say over their edges
/// ([`crate::asking`]): whether they do follows from the whole pipeline, which only the caller
/// compiles, so both ends name them all, and the caller tells which cross ([`Told`]).
fn heard_and_said(pipeline: &BuiltPipeline, lib: &Library, instances: &[String]) -> (Vec<Heard>, Vec<End>) {
    // By the node instances as made with their strategies: that side makes them alike, whichever is
    // picked.
    let with = crate::strategy::with_strategies(pipeline, lib, &[]).0;
    let (pipeline, lib) = with.as_ref().map_or((pipeline, lib), |(s, l)| (s, l));
    // And those made for the types bound to them.
    let ((pipeline, lib), _) = crate::split::typed(pipeline, lib);
    let (mut hears, mut says) = (vec![], vec![]);
    for n in pipeline.instances.iter().filter(|n| on(instances, &n.id)) {
        let Some(c) = lib.node(&n.node) else { continue };
        let end = |p: &Port| End { instance: n.id.clone(), port: p.name.into() };
        // One the pipeline itself says something to hears nothing else.
        let hearing = c.inputs.iter().filter(|p| p.hears.is_some() && !pipeline.edges.iter().any(|e| e.to == end(p)));
        hears.extend(hearing.map(|p| Heard { end: end(p), name: format!("{HEARD}{}", end(p)), ty: p.category_name() }));
        says.extend(c.outputs.iter().filter(|p| p.says.is_some()).map(end));
    }
    (hears, says)
}

/// The outputs of `instances`, a section's, something else of `pipeline`
/// ([`crate::groups::direct`]) reads, each once: another node instance, an output, or whoever
/// observes an edge between two of them; and those among `says`, what they say over their edges.
fn leaving(pipeline: &BuiltPipeline, instances: &[String], says: Vec<End>) -> Vec<End> {
    let read = pipeline.edges.iter().filter(|e| !on(instances, &e.to.instance) || e.observe.is_some()).map(|e| &e.from);
    let mut out: Vec<End> = says;
    for end in read.chain(pipeline.outputs.iter().map(|o| &o.1)).flat_map(|e| pipeline.sources(e)) {
        if on(instances, &end.instance) && !out.contains(&end) {
            out.push(end);
        }
    }
    out
}

/// `pipeline` (its nodes in `lib`) as far machine `machine` runs it, a pipeline per
/// section of it ([`sections`]), each run by a compiled pipeline of its own there: the section's
/// node instances, the machine's units on the machine running it (this one, there), each edge
/// between them; an input node for each value entering them, named by the output it is, of its type
/// and nothing more stated; and an output for each value leaving them, named by the output it
/// shows. The pipeline's input nodes all stand there by name and type, so that what a view asks of
/// the system ([`crate::of_system`]) is asked there too. Of open functions entering, the
/// nodes of the node instances they are made over are named ([`Opened`]): made again there, they
/// are code that machine runs. Refused where it has none of its units.
pub fn cut(pipeline: &BuiltPipeline, lib: &Library, machine: &str) -> Result<Vec<BuiltPipeline>, String> {
    let pipeline = &*crate::groups::direct(pipeline);
    let mut cuts = vec![];
    for instances in sections(pipeline, machine) {
        cuts.push(cut_of(pipeline, lib, machine, &instances)?);
    }
    match cuts.is_empty() {
        true => Err(format!("the pipeline has no unit on machine `{machine}`")),
        false => Ok(cuts),
    }
}

/// [`cut`] for the section `instances` of `pipeline`, its groups read directly.
fn cut_of(pipeline: &BuiltPipeline, lib: &Library, machine: &str, instances: &[String]) -> Result<BuiltPipeline, String> {
    let mut topology = pipeline.topology.clone();
    topology.units.retain(|u| pipeline.topology.machine(u).far() == Some(machine));
    if topology.units.is_empty() {
        return Err(format!("the pipeline has no unit on machine `{machine}`"));
    }
    topology.units.iter_mut().for_each(|u| u.machine = crate::Machine::This);
    // Where it does not answer is its caller's to see to.
    topology.fallbacks.clear();
    if topology.default.as_deref().is_some_and(|d| topology.unit(d).is_none()) {
        topology.default = None;
    }
    let entering = entering(pipeline, instances);
    let mut inputs: Vec<InputSpec> =
        pipeline.inputs.iter().map(|i| InputSpec { fields: vec![], knobs: vec![], ..i.clone() }).collect();
    // The generic parts made for the types bound to them: what one gives is of a known type.
    let news = entering.iter().any(|x| !inputs.iter().any(|i| i.name == x.name));
    let made = news.then(|| crate::split::typed(pipeline, lib).0);
    let mut opened: Vec<Opened> = vec![];
    for x in &entering {
        if inputs.iter().any(|i| i.name == x.name) {
            continue;
        }
        let e = &pipeline.edges[x.edge];
        if let Some((instances, _)) = made_over(pipeline, lib, &e.from) {
            let of = |id: &String| pipeline.instances.iter().find(|n| n.id == *id).map(|n| n.node.clone());
            let mut nodes: Vec<String> = instances.iter().filter_map(of).collect();
            nodes.sort_unstable();
            nodes.dedup();
            opened.push(Opened { name: x.name.clone(), nodes, over: None });
        }
        let port = made.as_ref().and_then(|(g, lib)| crate::groups::output(g, lib, &e.from).ok());
        // One of no known type is refused with the pipeline.
        let ty = port.map_or(String::new(), |p| p.category_name());
        inputs.push(InputSpec { name: x.name.clone(), ty, fields: vec![], knobs: vec![], places: e.places.clone() });
    }
    let (heard, says) = heard_and_said(pipeline, lib, instances);
    inputs.extend(heard.iter().map(|h| InputSpec { name: h.name.clone(), ty: h.ty.clone(), fields: vec![], knobs: vec![], places: Default::default() }));
    let hearing = heard.into_iter().map(|h| EdgeSpec {
        from: End { instance: h.name, port: INPUT_PORT.into() },
        to: h.end,
        timing: Timing::default(),
        gates: vec![],
        observe: None,
        places: Default::default(),
    });
    let enters = |k: usize| entering.iter().find(|x| x.edge == k);
    let edges = pipeline.edges.iter().enumerate().filter(|(_, e)| on(instances, &e.to.instance));
    let edges = edges.map(|(k, e)| match enters(k) {
        // Observed, its source is an output the caller reads by the observation's name.
        None => EdgeSpec { observe: None, ..e.clone() },
        Some(x) => EdgeSpec {
            from: End { instance: x.name.clone(), port: INPUT_PORT.into() },
            to: e.to.clone(),
            timing: Timing::default(),
            gates: vec![],
            observe: None,
            places: e.places.clone(),
        },
    });
    let whole = |g: &&crate::pipeline::GroupSpec| g.members.iter().all(|(_, m)| made_on(pipeline, instances, m));
    Ok(BuiltPipeline {
        topology,
        inputs,
        instances: pipeline.instances.iter().filter(|n| on(instances, &n.id)).cloned().collect(),
        groups: pipeline.groups.iter().filter(whole).cloned().collect(),
        edges: edges.chain(hearing).collect(),
        outputs: leaving(pipeline, instances, says).into_iter().map(|end| (end.to_string(), end)).collect(),
        places: pipeline.places.clone(),
        opened,
        // The pipeline's own knobs are its caller's to set.
        knobs: Default::default(),
        // Traced on that machine, of this part, by its own compiler.
        without: vec![],
        halves: vec![],
        held: vec![],
        asked: vec![],
        given: None,
        stated: vec![],
        back: vec![],
        gated: vec![],
        refused: vec![],
        // Of a check, which puts nothing on another machine.
        checked: false,
        unoffered: vec![],
    })
}

/// What a caller tells a far machine of the values crossing, beside the cut both have: what
/// follows from the whole pipeline, which only the caller compiles.
#[derive(Clone, Debug, Default)]
pub(crate) struct Told {
    /// The node instances of the cut that do not stand there: what features turned off leave unread
    /// ([`crate::features`]).
    left_out: Vec<String>,
    /// The knobs set on node instances of the cut since it was written: those of a node instance
    /// that is there only from now on; one that ran there already holds its own ([`Told::alike`]).
    knobs: Vec<Knob>,
    /// Per output read here, the parts of its type its value holds, by name.
    asked: Vec<(String, Vec<String>)>,
    /// Per input node given a value, the parts of its type that value holds.
    given: Vec<(String, Vec<String>)>,
    /// Per input node given a value, what the value states of the node instances it reaches, as the
    /// fields of an input node state it: the features requested ([`crate::Parts::stated`]) and the
    /// knobs they are made by ([`crate::InputKnob::recompiles`]).
    stated: Vec<(String, Vec<(String, f64)>)>,
    /// Per input node and per output of open functions, by name, what they are made over where
    /// they are made, as this pipeline has those node instances compiled: the other side makes them
    /// again.
    opened: Vec<(String, HandedClosure)>,
    /// What is said over the edges between two node instances of the cut ([`crate::asking`]): from
    /// which output, into which input, and when it arrives.
    said: Vec<(End, End, Arrives)>,
}

/// When what is said within a far machine's section arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arrives {
    InRun = 0,
    Late = 1,
    Asynchronously = 2,
}

/// `parts` held by the member `path` (itself where empty) of `whole` join `list`.
fn hold(list: &mut Vec<(String, Vec<String>)>, whole: &str, path: &str, parts: Vec<String>) {
    let k = list.iter().position(|(n, _)| n == whole).unwrap_or_else(|| {
        list.push((whole.into(), vec![]));
        list.len() - 1
    });
    let held = &mut list[k].1;
    // Each member on the way to it is held for it.
    let ends = path.match_indices('.').map(|(at, _)| at).chain((!path.is_empty()).then_some(path.len()));
    let on_the_way = ends.map(|at| path[..at].to_string());
    let parts = parts.into_iter().map(|p| if path.is_empty() { p } else { format!("{path}.{p}") });
    for part in on_the_way.chain(parts) {
        if !held.contains(&part) {
            held.push(part);
        }
    }
}

impl Told {
    /// Whether a far side running as told `other` runs as told this: a knob set is set there as it
    /// is, so none is told anew for it.
    pub(super) fn alike(&self, other: &Told) -> bool {
        let Told { left_out, knobs: _, asked, given, stated, opened, said } = self;
        (left_out, asked, given, stated, opened, said)
            == (&other.left_out, &other.asked, &other.given, &other.stated, &other.opened, &other.said)
    }

    /// Whether input node `name` is given a value of the same parts as told `other`.
    pub(super) fn holds_alike(&self, other: &Told, name: &str) -> bool {
        let of = |t: &Told| t.given.iter().find(|g| g.0 == name).map(|g| g.1.clone());
        of(self) == of(other)
    }

    pub(super) fn put(&self, m: wire::Out) -> wire::Out {
        let m = self.left_out.iter().fold(m.u64(self.left_out.len() as u64), |m, instance| m.str(instance));
        let m = self.knobs.iter().fold(m.u64(self.knobs.len() as u64), |m, (n, k, v)| m.str(n).str(k).f64(*v));
        let m = [&self.asked, &self.given].into_iter().fold(m, |m, list| {
            list.iter().fold(m.u64(list.len() as u64), |m, (name, parts)| {
                parts.iter().fold(m.str(name).u64(parts.len() as u64), |m, p| m.str(p))
            })
        });
        let m = self.stated.iter().fold(m.u64(self.stated.len() as u64), |m, (name, fields)| {
            fields.iter().fold(m.str(name).u64(fields.len() as u64), |m, (f, v)| m.str(f).f64(*v))
        });
        let m = self.opened.iter().fold(m.u64(self.opened.len() as u64), |m, (name, over)| over.put(m.str(name)));
        self.said.iter().fold(m.u64(self.said.len() as u64), |m, (from, to, arrives)| {
            [from, to].into_iter().fold(m, |m, end| m.str(&end.instance).str(&end.port)).u32(*arrives as u32)
        })
    }

    pub(super) fn take(m: &mut wire::In) -> std::io::Result<Told> {
        let strings = |m: &mut wire::In| (0..m.u64()?).map(|_| m.str()).collect::<std::io::Result<Vec<String>>>();
        let list = |m: &mut wire::In| {
            (0..m.u64()?).map(|_| Ok((m.str()?, strings(m)?))).collect::<std::io::Result<Vec<(String, Vec<String>)>>>()
        };
        let fields = |m: &mut wire::In| (0..m.u64()?).map(|_| Ok((m.str()?, m.f64()?))).collect::<std::io::Result<Vec<_>>>();
        let left_out = strings(m)?;
        let knobs = (0..m.u64()?).map(|_| Ok((m.str()?, m.str()?, m.f64()?))).collect::<std::io::Result<_>>()?;
        let (asked, given) = (list(m)?, list(m)?);
        let stated = (0..m.u64()?).map(|_| Ok((m.str()?, fields(m)?))).collect::<std::io::Result<_>>()?;
        let opened = (0..m.u64()?).map(|_| Ok((m.str()?, HandedClosure::take(m)?))).collect::<std::io::Result<_>>()?;
        let end = |m: &mut wire::In| Ok::<_, std::io::Error>(End { instance: m.str()?, port: m.str()? });
        let arrives = |m: &mut wire::In| match m.u32()? {
            0 => Ok(Arrives::InRun),
            1 => Ok(Arrives::Late),
            2 => Ok(Arrives::Asynchronously),
            n => Err(std::io::Error::other(format!("no way to arrive is numbered {n}"))),
        };
        let said = (0..m.u64()?).map(|_| Ok((end(m)?, end(m)?, arrives(m)?))).collect::<std::io::Result<_>>()?;
        Ok(Told { left_out, knobs, asked, given, stated, opened, said })
    }

    /// `cut` as its caller has it run: giving the outputs it reads, each holding what it holds
    /// there, and fed what it gives; an edge from an input node it gives no value (its source
    /// left out there by a feature) is left out here too, and so are the node instances it leaves
    /// out, with their edges, and the groups nothing reads without them.
    pub(super) fn tell(self, cut: &mut BuiltPipeline) {
        let left_out = |instance: &str| on(&self.left_out, instance);
        if !self.left_out.is_empty() {
            cut.instances.retain(|n| !left_out(&n.id));
            cut.edges.retain(|e| !left_out(&e.to.instance) && !left_out(&e.from.instance));
            let read = |g: &str, cut: &BuiltPipeline| {
                let within = cut.groups.iter().flat_map(|g| &g.members).map(|m| &m.1);
                cut.edges.iter().map(|e| &e.from).chain(within).any(|from| from.instance == g)
            };
            // One left out may have been all that read another.
            while let Some(k) = cut.groups.iter().position(|g| {
                g.members.iter().any(|(_, m)| left_out(&m.instance) || !stands(cut, &m.instance)) && !read(&g.name, cut)
            }) {
                cut.groups.remove(k);
            }
            cut.groups.iter_mut().for_each(|g| g.members.retain(|(_, m)| !left_out(&m.instance)));
        }
        for (instance, knob, value) in self.knobs {
            for n in cut.instances.iter_mut().filter(|n| n.id == instance) {
                n.knobs.retain(|(k, _)| *k != knob);
                n.knobs.push((knob.clone(), value));
            }
        }
        cut.outputs.retain(|(o, _)| self.asked.iter().any(|(n, _)| n == o));
        let fed = |instance: &str| self.given.iter().any(|(n, _)| n == instance);
        let inputs = &cut.inputs;
        cut.edges.retain(|e| fed(&e.from.instance) || !inputs.iter().any(|i| i.name == e.from.instance));
        for (name, fields) in self.stated {
            cut.inputs.iter_mut().filter(|i| i.name == name).for_each(|i| i.fields.extend(fields.iter().cloned()));
        }
        for (name, over) in self.opened {
            match cut.opened.iter_mut().find(|o| o.name == name) {
                Some(o) => o.over = Some(over),
                None => cut.opened.push(Opened { name, nodes: vec![], over: Some(over) }),
            }
        }
        cut.edges.extend(self.said.into_iter().map(|(from, to, arrives)| {
            let timing = match arrives {
                Arrives::InRun => Timing::default(),
                Arrives::Late => Timing::Late,
                Arrives::Asynchronously => Timing::asynchronous(),
            };
            EdgeSpec { from, to, timing, gates: vec![], observe: None, places: Default::default() }
        }));
        cut.asked = self.asked;
        cut.given = Some(self.given);
    }
}

/// Whether `instance` is a node instance, an input node or a group of `cut`.
fn stands(cut: &BuiltPipeline, instance: &str) -> bool {
    let groups = cut.groups.iter().map(|g| &g.name);
    cut.instances.iter().map(|n| &n.id).chain(cut.inputs.iter().map(|i| &i.name)).chain(groups).any(|n| n == instance)
}

/// What a pipeline puts on a far machine it names: one section of its node instances there.
pub(crate) struct There {
    machine: String,
    /// Which of the machine's sections ([`sections`]), and its node instances.
    section: usize,
    instances: Vec<String>,
    /// The knobs set on them since the pipeline was written.
    knobs: Vec<Knob>,
    /// What it runs, as that machine is asked ([`identity`]).
    identity: Arc<str>,
    /// Its input nodes having knobs of the system ([`crate::of_system`]).
    views: Vec<String>,
    entering: Vec<Enters>,
    heard: Vec<Heard>,
    leaving: Vec<End>,
}

impl There {
    /// The machine running it.
    pub(crate) fn machine(&self) -> &str {
        &self.machine
    }

    /// Whether node instance `instance` is one of its section.
    pub(crate) fn has(&self, instance: &str) -> bool {
        on(&self.instances, instance)
    }

    /// Its section's node instances.
    pub(crate) fn instances(&self) -> &[String] {
        &self.instances
    }

    /// The id of the node instance here running it.
    pub(crate) fn label(&self) -> &'static str {
        wire::kept(&instance_of(&self.machine, self.section))
    }
}

/// The member that alone is taken of what edge `edge` of `pipeline` carries, its reader of that
/// one's type; empty where the whole is.
fn taken(pipeline: &BuiltPipeline, lib: &Library, edge: &EdgeSpec) -> &'static str {
    let reader = pipeline.instances.iter().find(|n| n.id == edge.to.instance).and_then(|n| lib.node(&n.node));
    let port = reader.and_then(|c| c.inputs.into_iter().find(|p| p.name == edge.to.port));
    let whole = crate::groups::output(pipeline, lib, &edge.from).ok();
    let (Some(port), Some(whole)) = (port, whole) else { return "" };
    whole.member_of(port.declared_ty()).filter(|_| whole.declared_ty() != port.declared_ty()).unwrap_or_default()
}

/// What `pipeline` puts on each far machine it names, section by section, `knobs` set on its
/// node instances.
pub(crate) fn there(pipeline: &BuiltPipeline, lib: &Library, knobs: &[Knob]) -> Vec<There> {
    let direct = crate::groups::direct(pipeline);
    let mut all = vec![];
    if pipeline.topology.far_machines().is_empty() {
        return all;
    }
    // The generic parts made for the types bound to them: what one gives is of a known type.
    let ((typed, typed_lib), _) = crate::split::typed(&direct, lib);
    for m in pipeline.topology.far_machines() {
        let Ok(cuts) = cut(pipeline, lib, m) else { continue };
        for (section, (cut, instances)) in cuts.into_iter().zip(sections(&direct, m)).enumerate() {
            let views = cut.inputs.iter().filter(|i| !crate::features::stated_by(lib, &i.ty).is_empty());
            let (heard, says) = heard_and_said(&direct, lib, &instances);
            let entering = entering(&direct, &instances).into_iter();
            all.push(There {
                machine: m.into(),
                section,
                identity: identity(&cut, lib).into(),
                views: views.map(|i| i.name.clone()).collect(),
                entering: entering.map(|x| Enters { takes: taken(&typed, &typed_lib, &direct.edges[x.edge]), ..x }).collect(),
                heard,
                leaving: leaving(&direct, &instances, says),
                knobs: knobs.iter().filter(|k| on(&instances, &k.0)).cloned().collect(),
                instances,
            });
        }
    }
    all
}

/// What states the size of a grid of a node instance ([`GridSize`]), its input by name.
#[derive(Clone, Copy)]
pub(crate) enum StatedBy {
    Input(&'static str, &'static Shape),
    Knobs,
}

impl StatedBy {
    /// Size `e` of a function of `c`.
    pub(crate) fn of(c: &Node, e: GridSize) -> StatedBy {
        match e {
            GridSize::Extent { input, shape } => StatedBy::Input(c.inputs[input].name, shape),
            GridSize::Knobs(_) => StatedBy::Knobs,
        }
    }
}

/// How a node instance writes an output, and the grid it writes it over, where it states one.
#[derive(Clone, Copy)]
pub(crate) struct Written {
    pub(crate) how: Option<Out>,
    pub(crate) over: Option<StatedBy>,
}

impl Written {
    /// Output `port` of `c`.
    pub(crate) fn of(c: &Node, port: usize) -> Written {
        let how = c.functions.iter().flat_map(|f| &f.writes).find_map(|w| match *w {
            Write::Output { port: p, how } if p == port => Some(how),
            _ => None,
        });
        Written { how, over: c.functions.iter().find_map(|f| f.grid_written(&c.outputs, port)).map(|e| StatedBy::of(c, e)) }
    }
}

/// A grid of a node instance of a far run: what states its size there, and the size by the run's
/// own input for that value, once all its values are known ([`Run::settle`]; none: no value
/// entering it).
#[derive(Clone)]
pub(crate) struct GridThere {
    instance: String,
    by: StatedBy,
    here: Option<GridSize>,
}

/// What states its size, as messages say it.
impl std::fmt::Display for GridThere {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.by {
            StatedBy::Input(input, _) => write!(f, "`{}.{input}`", self.instance),
            StatedBy::Knobs => write!(f, "the knobs of `{}`", self.instance),
        }
    }
}

/// A value entering a far run: its port here, the input node it is there and what that is given.
#[derive(Clone)]
struct Entering {
    port: Port,
    name: String,
    element: InputElement,
    /// The ends reading it there.
    ends: Vec<End>,
    /// The input its reader states it starts as ([`Port::starts_as`](field@Port::starts_as)),
    /// where it enters over a late edge.
    starts_as: Option<End>,
    /// The grid its reader reads it over, where it enters over a late edge and its writer states
    /// none.
    grid: Option<GridThere>,
    /// Of open functions: what is handed on for them, the state of the node instances they are made
    /// over.
    open: Option<Gift>,
}

/// A value leaving a far run: its port here (named as the output there), and how it is written.
#[derive(Clone)]
struct Leaving {
    port: Port,
    /// The output there.
    end: End,
    how: Out,
    /// The grid it is written over there, where its writer states one.
    grid: Option<GridThere>,
    /// Of open functions: what they are made over there, made again here.
    open: Option<HandedClosure>,
}

/// A far machine's node instances as the compiler sees them here: one node instance of the system's
/// own. Its ports are named by the ends of those node instances they stand for (`far.numbers`), so
/// what is said of one says that.
#[derive(Clone)]
pub(crate) struct Run {
    machine: String,
    section: usize,
    identity: Arc<str>,
    views: Vec<String>,
    entering: Vec<Enters>,
    heard: Vec<Heard>,
    leaving: Vec<End>,
    /// Its node instances, and the features each is made without.
    instances: Vec<(String, Vec<&'static str>)>,
    /// Whether what they give follows from what enters alone ([`Node::keeps_nothing`]), no
    /// edge between them bringing the value of the run before.
    keeps_nothing: bool,
    /// Whether one of them asks for calls ([`Node::takes_timer`]).
    takes_timer: bool,
    /// Whether each of them asks for calls or keeps nothing, no such edge between them.
    timed: bool,
    /// Whether all the changes leaving it are made by node instances told that readers begin over
    /// ([`Node::takes_anew`]), directly or through others there that keep nothing and read no
    /// changes entering.
    takes_anew: bool,
    inputs: Vec<Entering>,
    outputs: Vec<Leaving>,
    told: Told,
    /// The fallback its machine names, by the unit's name.
    fallback: Option<String>,
    /// The connection to its machine, once made ([`Run::connect`]).
    session: Option<Arc<Session>>,
    /// The part of the pipeline asking it, and the connection the pipeline it was compiled anew
    /// from ran it over in that part, where it did.
    part: Asker,
    ran_over: Option<Arc<Session>>,
    /// Its values as those reading them here find them ([`Run::read_by`]), shared with its node
    /// instance.
    arrivals: Arc<Mutex<Arrivals>>,
}

/// A part of a pipeline that asks a far machine: a producer, by its node instances, or (none) the
/// main one.
pub(crate) type Asker = Option<Arc<BTreeSet<String>>>;

/// The connections a running pipeline's parts ask far machines over.
pub(crate) type Asked = Vec<(Asker, Arc<Session>)>;

/// `port` as a far run's named `name`: its type's own facts, none of what its node instance states.
fn port_named(port: &Port, name: &End) -> Port {
    Port {
        name: wire::kept(&name.to_string()),
        need: Need::Always,
        starts_as: None,
        within: vec![],
        offers: vec![],
        uses: vec![],
        only_with: vec![],
        carries: vec![],
        reads: vec![],
        gives: vec![],
        receiver: None,
        says: None,
        hears: None,
        ..port.clone()
    }
}

/// What member `end` is of the value at `whole` (nothing: that itself), its port `PORT.PART`
/// where that one's is `PORT` ([`crate::members`]); none where it is no member of it.
fn member<'a>(port: &'a str, whole: &str) -> Option<&'a str> {
    let rest = port.strip_prefix(whole)?;
    if rest.is_empty() { Some(rest) } else { rest.strip_prefix('.') }
}

/// [`Run::takes_anew`] of `there`, no edge between its node instances bringing the value of the run
/// before.
fn told_there(there: &There, pipeline: &BuiltPipeline, lib: &Library) -> bool {
    let of = |id: &str| pipeline.instances.iter().find(|n| n.id == id).and_then(|n| pipeline.declared(lib, n));
    let changes = |end: &End| of(&end.instance).is_some_and(|c| c.outputs.iter().any(|p| p.name == end.port && p.changes.is_some()));
    let mut ends: Vec<End> = there.leaving.iter().filter(|e| changes(e)).cloned().collect();
    let (mut told, mut i) = (false, 0);
    while let Some(end) = ends.get(i).cloned() {
        i += 1;
        let Some(c) = of(&end.instance).filter(|_| on(&there.instances, &end.instance)) else { return false };
        if c.takes_anew() {
            told = true;
        } else if c.keeps_nothing() {
            let read = pipeline.edges.iter().filter(|e| e.to.instance == end.instance).flat_map(|e| pipeline.sources(&e.from));
            let read: Vec<End> = read.filter(|s| changes(s) && !ends.contains(s)).collect();
            ends.extend(read);
        } else {
            return false;
        }
    }
    told
}

/// Made only by the system, from a [`Run`].
fn made_by_the_system(_: &crate::Knobs) -> Box<dyn DynInstance> {
    unreachable!("a far run's node instance is made by the system")
}

impl Run {
    /// What `there` is of `pipeline` as made for the features requested, no value crossing yet:
    /// the node instances that one leaves out ([`crate::features`]) stand there no more.
    pub(crate) fn of(there: &There, pipeline: &BuiltPipeline, lib: &Library) -> Run {
        let There { machine, section, instances, knobs, identity, views, entering, heard, leaving } = there;
        let left_out = instances.iter().filter(|id| !pipeline.instances.iter().any(|n| n.id == **id)).cloned().collect();
        let within = |e: &EdgeSpec| on(instances, &e.to.instance) && pipeline.sources(&e.from).iter().any(|s| on(instances, &s.instance));
        let late = pipeline.edges.iter().any(|e| (e.timing == Timing::Late || e.timing.is_asynchronous()) && within(e));
        let instances = pipeline.instances.iter().filter(|n| on(instances, &n.id));
        let same = |n| pipeline.declared(lib, n).is_some_and(|c| c.keeps_nothing());
        let takes_anew = !late && told_there(there, pipeline, lib);
        Run {
            takes_anew,
            keeps_nothing: !late && instances.clone().all(same),
            timed: !late && instances.clone().all(|n| same(n) || pipeline.declared(lib, n).is_some_and(|c| c.takes_timer())),
            takes_timer: instances.clone().any(|n| pipeline.declared(lib, n).is_some_and(|c| c.takes_timer())),
            instances: instances.map(|n| (n.id.clone(), pipeline.without(&n.id))).collect(),
            machine: machine.clone(),
            section: *section,
            identity: identity.clone(),
            views: views.clone(),
            entering: entering.clone(),
            heard: heard.clone(),
            leaving: leaving.clone(),
            inputs: vec![],
            outputs: vec![],
            told: Told { left_out, knobs: knobs.clone(), ..Told::default() },
            fallback: pipeline.topology.fallback(machine).map(|u| u.name.clone()),
            session: None,
            part: None,
            ran_over: None,
            arrivals: Arc::default(),
        }
    }

    /// The values leaving it, open functions apart: the output there each is of, its port here.
    pub(crate) fn values(&self) -> Vec<(&End, &Port)> {
        self.outputs.iter().filter(|o| o.open.is_none()).map(|o| (&o.end, &o.port)).collect()
    }

    /// Its values are read here as `arrivals` says.
    pub(crate) fn read_by(&self, arrivals: Arrivals) {
        *self.arrivals() = arrivals;
    }

    /// Its values are read from now on as those of `new`, the same run compiled anew.
    pub(crate) fn read_as(&self, new: &Run) {
        if !Arc::ptr_eq(&self.arrivals, &new.arrivals) {
            self.arrivals().read_as(&new.arrivals());
        }
    }

    /// Its values as those reading them here find them.
    pub(crate) fn arrivals(&self) -> MutexGuard<'_, Arrivals> {
        self.arrivals.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The id of its node instance.
    pub(crate) fn instance(&self) -> String {
        instance_of(&self.machine, self.section)
    }

    /// Whether it asks of its machine what `other` does, its node instances there made alike.
    pub(crate) fn asks_alike(&self, other: &Run) -> bool {
        self.told.alike(&other.told) && self.instances == other.instances
    }

    /// Whether node instance `instance` stands there.
    pub(crate) fn has(&self, instance: &str) -> bool {
        self.instances.iter().any(|n| n.0 == instance)
    }

    /// Whether what its node instances give follows from what enters alone.
    pub(crate) fn keeps_nothing(&self) -> bool {
        self.keeps_nothing
    }

    /// Whether all its node instances that keep something may ask for calls ([`crate::Timer`]).
    pub(crate) fn is_timed(&self) -> bool {
        self.timed
    }

    /// Whether it is told that readers of what it gives begin over ([`crate::Anew`]).
    pub(crate) fn takes_anew(&self) -> bool {
        self.takes_anew
    }

    /// Whether no node instance stands there: it is asked nothing.
    pub(crate) fn is_empty(&self) -> bool {
        self.instances.is_empty()
    }

    /// The ids of the node instances standing there.
    pub(crate) fn instances(&self) -> impl Iterator<Item = &String> {
        self.instances.iter().map(|n| &n.0)
    }

    /// The connection it runs over, once made.
    pub(crate) fn session(&self) -> Option<&Arc<Session>> {
        self.session.as_ref()
    }

    /// Its machine, where that names a fallback and is lost ([`Running::lost`]).
    pub(crate) fn lost(&self) -> Option<Lost> {
        let fallback = self.fallback.clone()?;
        self.session()?.lost().map(|lost| Lost { fallback: Some(fallback), ..lost })
    }

    /// The one of `running` that `part` asks what this asks over.
    fn over<'r>(&self, part: &Asker, running: &'r Asked) -> Option<&'r Arc<Session>> {
        let same = |s: &Session| s.at.machine == self.machine && s.identity == *self.identity;
        running.iter().find(|(p, s)| p == part && same(s)).map(|(_, s)| s)
    }

    /// Whether the pipeline now running over `running` asks this over what the one it was compiled
    /// beside did: else its node instances there would begin otherwise than they are to.
    pub(crate) fn goes_on(&self, running: &Asked) -> bool {
        self.over(&self.part, running).map(Arc::as_ptr) == self.ran_over.as_ref().map(Arc::as_ptr)
    }

    /// The node instances there making its outputs `ports`, each once, as messages say them.
    pub(crate) fn makers(&self, ports: &[Port]) -> String {
        let mut instances: Vec<&str> = vec![];
        for o in self.outputs.iter().filter(|o| ports.iter().any(|p| p.name == o.port.name)) {
            if !instances.contains(&o.end.instance.as_str()) {
                instances.push(&o.end.instance);
            }
        }
        instances.join(", ")
    }

    /// Whether edge `given` of the pipeline as given is one entering it.
    pub(crate) fn takes(&self, given: usize) -> bool {
        self.entering.iter().any(|x| x.edge == given)
    }

    /// Its input for the value of `port` read at `to` by the edge made of edge `given` of the
    /// pipeline as given, `reader` the port reading it there, `late` the edge's mark, `grid`
    /// the grid it is read over where it is fitted to that, and
    /// `knobs` those its reader is made by ([`crate::parts::Held::knobs`]); of open functions,
    /// `over` what they are made over, by the node instances holding their state here.
    pub(crate) fn enters(
        &mut self,
        given: usize,
        to: &End,
        port: &Port,
        (reader, late, grid): (&Port, bool, Option<StatedBy>),
        knobs: &[(&'static str, f64)],
        over: Option<HandedClosure>,
    ) -> End {
        let (whole, path) = match self.heard.iter().find(|h| h.end == *to) {
            Some(h) => (h.name.clone(), ""),
            None => {
                let x = self.entering.iter().find(|x| x.edge == given).expect("an edge entering it");
                let path = match (x.takes, member(&to.port, &x.port).unwrap_or_default()) {
                    (taken, "") => taken,
                    ("", within) => within,
                    (taken, within) => crate::members::name(taken, within),
                };
                (x.name.clone(), path)
            }
        };
        let name = if path.is_empty() { whole.clone() } else { format!("{whole}.{path}") };
        let k = self.inputs.iter().position(|i| i.name == name).unwrap_or_else(|| {
            hold(&mut self.told.given, &whole, path, crate::parts::given(port));
            let requests = crate::parts::names(port, port.held & !crate::parts::given_bits(port));
            let own = |k: &str| port.stored.is_some_and(|s| s.input_knobs.iter().any(|d| d.recompiles && d.knob.name == k));
            let stated = requests.into_iter().map(|f| (f, 1.0)).chain(knobs.iter().copied().filter(|k| own(k.0)));
            let within = |f: &str| if path.is_empty() { f.to_string() } else { format!("{path}.{f}") };
            let stated: Vec<(String, f64)> = stated.map(|(f, v)| (within(f), v)).collect();
            match self.told.stated.iter_mut().find(|(n, _)| *n == whole) {
                Some((_, all)) => all.extend(stated),
                None if stated.is_empty() => {}
                None => self.told.stated.push((whole.clone(), stated)),
            }
            let starts_as = reader.starts_as.filter(|_| late).map(|s| End { instance: to.instance.clone(), port: s.into() });
            let element = InputElement::given(&port.holding(0).category_name(), port, port.held);
            let open = over.as_ref().map(HandedClosure::gift);
            self.told.opened.extend(over.clone().map(|over| (name.clone(), over)));
            let grid = grid.map(|by| GridThere { instance: to.instance.clone(), by, here: None });
            self.inputs.push(Entering { port: port_named(port, to), name, element, ends: vec![], starts_as, grid, open });
            self.inputs.len() - 1
        });
        self.inputs[k].ends.push(to.clone());
        End { instance: self.instance(), port: self.inputs[k].port.name.into() }
    }

    /// Whether edge `e`, between two of its node instances, carries what is said over another
    /// ([`crate::asking`]): then it is made there, as this side tells it.
    pub(crate) fn says_within(&mut self, e: &EdgeSpec) -> bool {
        let said = self.heard.iter().any(|h| h.end == e.to);
        if said {
            let arrives = match e.timing {
                Timing::Late => Arrives::Late,
                Timing::Asynchronous { .. } => Arrives::Asynchronously,
                Timing::InRun { .. } | Timing::Iterated => Arrives::InRun,
            };
            self.told.said.push((e.from.clone(), e.to.clone(), arrives));
        }
        said
    }

    /// Its output for output `from` of one of its node instances, whose port is `port`, written as
    /// `written` says; of open functions, `over` what they are made over there.
    pub(crate) fn leaves(&mut self, from: &End, port: &Port, written: Written, over: Option<HandedClosure>) -> End {
        let made = port_named(port, from);
        let name = made.name;
        if !self.outputs.iter().any(|o| o.port.name == name) {
            let mut whole = self.leaving.iter().filter(|s| s.instance == from.instance);
            let of = whole.find_map(|s| Some((s, member(&from.port, &s.port)?)));
            let (whole, path) = of.expect("an output read here");
            // The whole is asked to hold the member, and in it what the member holds.
            hold(&mut self.told.asked, &whole.to_string(), path, crate::parts::given(port));
            let how = match over {
                Some(_) => Out::Callable,
                None => written.how.filter(|o| *o == Out::Emit).unwrap_or(Out::One),
            };
            self.told.opened.extend(over.clone().map(|over| (whole.to_string(), over)));
            let grid = written.over.map(|by| GridThere { instance: from.instance.clone(), by, here: None });
            self.outputs.push(Leaving { port: made, end: from.clone(), how, grid, open: over });
        }
        End { instance: self.instance(), port: name.into() }
    }

    /// Once all its values are known: each entering late whose reader states what it starts as
    /// starts as that input's value here, and each grid is stated by the input here that states it
    /// there. Refused where what a late value starts as, or the size it is fitted to, is no value
    /// entering it; of a grid leaving it, the size is known as it ran.
    pub(crate) fn settle(&mut self) -> Vec<Invalid> {
        let mut refused = vec![];
        let ends: Vec<(&'static str, Vec<End>)> = self.inputs.iter().map(|i| (i.port.name, i.ends.clone())).collect();
        let here = |g: &GridThere| {
            let StatedBy::Input(name, shape) = g.by else { return None };
            let stating = |e: &End| e.instance == g.instance && e.port == name;
            let input = ends.iter().position(|(_, ends)| ends.iter().any(stating))?;
            Some(GridSize::Extent { input, shape })
        };
        self.outputs.iter_mut().filter_map(|o| o.grid.as_mut()).for_each(|g| g.here = here(g));
        for i in &mut self.inputs {
            if let Some(g) = &mut i.grid {
                g.here = here(g);
                if g.here.is_none() {
                    refused.push(Invalid::new(Why::NotBuilt, i.port.name, format!(
                        "over a late edge it is fitted to a grid of the size stated by {g}, no value carried to \
                         machine `{}`: not built; have its writer state its grid, or make the size on another machine",
                        self.machine
                    )));
                }
            }
            let Some(start) = &i.starts_as else { continue };
            i.port.starts_as = ends.iter().find(|(_, ends)| ends.contains(start)).map(|(name, _)| *name);
            if i.port.starts_as.is_none() {
                refused.push(Invalid::new(Why::NotBuilt, i.port.name, format!(
                    "over a late edge it starts as `{start}`, whose value is not carried to machine `{}` for \
                     it alone: not built; put what makes both on one machine",
                    self.machine
                )));
            }
        }
        refused
    }

    /// The machine running it.
    pub(crate) fn machine(&self) -> &str {
        &self.machine
    }

    /// Its outputs over a grid whose size no value entering states, by index: known as it ran.
    pub(crate) fn sized_there(&self) -> impl Iterator<Item = (usize, &GridThere)> {
        let grids = self.outputs.iter().enumerate().filter_map(|(k, o)| Some((k, o.grid.as_ref()?)));
        grids.filter(|(_, g)| g.here.is_none())
    }

    /// Its declaration: one function once a run, reading every value entering and writing every
    /// one leaving, with no code of its own, so run by any native API. Open functions entering
    /// are read by no function: the pipeline gives it the state they are made over as it runs;
    /// those leaving are the open functions of the node instances the pipeline makes again here
    /// ([`Run::opened`]), its own standing for them and never called.
    pub(crate) fn node(&self, lib: &Library) -> Node {
        let apis: Vec<&'static str> = lib.native_apis();
        let stored = (0..self.inputs.len()).filter(|&k| self.inputs[k].open.is_none());
        let writes = |open: bool| -> Vec<Write> {
            let outputs = self.outputs.iter().enumerate().filter(|(_, o)| o.open.is_some() == open);
            // One value over a grid is that grid whole, by the run's one call.
            let how = |o: &Leaving| match (o.how, o.grid.as_ref().and_then(|g| g.here)) {
                (Out::One, Some(e)) => Out::Whole(e),
                (how, _) => how,
            };
            outputs.map(|(port, o)| Write::Output { port, how: how(o) }).collect()
        };
        let mut functions = vec![FnDecl {
            reads: stored.map(|input| Read::Input { input, how: Access::AtAny }).collect(),
            writes: writes(false),
            apis: apis.clone(),
            pure: false,
            ..FnDecl::new("run", Domain::Once)
        }];
        if self.outputs.iter().any(|o| o.open.is_some()) {
            functions.push(FnDecl { writes: writes(true), apis, ..FnDecl::new("arrived", Domain::Open) });
        }
        Node {
            inputs: self.inputs.iter().map(|i| i.port.clone()).collect(),
            outputs: self.outputs.iter().map(|o| o.port.clone().handed_on()).collect(),
            functions,
            doc: "Runs a far machine's node instances, once a run.",
            ..Node::new(crate::instance_maker(made_by_the_system))
        }
    }

    /// Per open function entering it: its input, and what the pipeline hands on for it as the
    /// run begins ([`Running::give_open`], in this order).
    pub(crate) fn gifts(&self) -> Vec<(usize, Gift)> {
        self.inputs.iter().enumerate().filter_map(|(k, i)| Some((k, i.open.clone()?))).collect()
    }

    /// Per output carrying open functions: its index, what they are made over there, and where
    /// their state words are found as the run ends ([`Running::left_open`]).
    pub(crate) fn opened(&self) -> Vec<(usize, HandedClosure, Tap)> {
        let open = self.outputs.iter().enumerate().filter_map(|(k, o)| Some((k, o.open.clone()?)));
        open.enumerate().map(|(at, (k, over))| (k, over, Tap::Run(self.instance(), at))).collect()
    }

    /// Connects to its machine, told what the values hold, waiting for each answer as long as
    /// `wait` says ([`crate::Options::machine_wait`]), asked by `part`. Of a pipeline compiled anew
    /// from one running over `running`: over the connection that part ran it over; a part that ran
    /// it over none has the node instances there begin as it does, over one of its own.
    pub(crate) fn connect(&mut self, wait: u32, part: Asker, running: Option<&Asked>) -> Result<(), Fault> {
        self.ran_over = running.and_then(|r| self.over(&part, r)).cloned();
        self.part = part;
        // One held already is told what these hold as this pipeline takes over, or runs first.
        let of = (&*self.machine, self.section, &*self.identity, &self.told, wait);
        let session = match (running, &self.ran_over) {
            (Some(_), None) => Session::open(of.0, of.1, of.2, of.3, of.4).map(Arc::new),
            (_, Some(s)) if s.ended().is_none() => {
                s.at.wait.store(wait, Ordering::Relaxed);
                Ok(s.clone())
            }
            _ => Session::of(of.0, of.1, of.2, of.3, of.4),
        };
        self.session = Some(session.map_err(|f| self.named(f))?);
        Ok(())
    }

    /// `fault`, a machine lost said with the fallback it names.
    fn named(&self, fault: Fault) -> Fault {
        match fault {
            Fault::Lost(lost) => Fault::Lost(Lost { fallback: self.fallback.clone(), ..lost }),
            refused => refused,
        }
    }

    /// Its node instance, its machine connected to.
    pub(crate) fn running(&self, requests: &Arc<Requests>) -> Box<dyn DynInstance> {
        let session = self.session.clone().expect("connected to before any code is made");
        let (run, requests) = (self.clone(), requests.clone());
        Box::new(Running { run, session, requests, extents: vec![], entering: vec![], left: vec![], due: None, awaits: AtomicBool::new(false), own_waits: false })
    }
}

/// A far run's node instance.
pub(crate) struct Running {
    run: Run,
    session: Arc<Session>,
    requests: Arc<Requests>,
    /// Per output, the grid its last value was written over there.
    extents: Vec<Option<[u32; 2]>>,
    /// Per open function entering, the state words it is made over, as the pipeline gave them.
    entering: Vec<Vec<u32>>,
    /// Per open function leaving, the state words it is made over there, as the last shot gave
    /// them.
    left: Vec<Vec<u32>>,
    /// When a node instance there asked to be called next.
    due: Option<Instant>,
    /// Whether all there wait for a call, as the last shot told, nothing there changed since.
    awaits: AtomicBool,
    /// Whether one there is to hear something of its own yet, as the last shot told.
    own_waits: bool,
}

impl Running {
    /// The machine whose node instances it runs.
    pub(crate) fn machine(&self) -> &str {
        &self.run.machine
    }

    /// Whether a node instance there may ask for calls ([`crate::Timer`]).
    pub(crate) fn takes_timer(&self) -> bool {
        self.run.takes_timer
    }

    /// [`Run::takes_anew`].
    pub(crate) fn takes_anew(&self) -> bool {
        self.run.takes_anew
    }

    /// When one there asked to be called next, as the last shot told.
    pub(crate) fn due(&self) -> Option<Instant> {
        self.due
    }

    /// Whether all there that keep something wait for a call they asked for, as the last shot told:
    /// asked again before that is due, given nothing new, it would give what it gave. Not where
    /// something there was changed since.
    pub(crate) fn awaits_calls(&self) -> bool {
        self.run.timed && self.awaits.load(Ordering::Relaxed)
    }

    /// Whether something waits there for the node instance it is of ([`crate::CompiledPipeline::holds_all`]),
    /// as the last shot told.
    pub(crate) fn own_waits(&self) -> bool {
        self.own_waits
    }

    /// Something there is changed: it is to be asked, whatever waits.
    fn changed(&self) {
        self.awaits.store(false, Ordering::Relaxed);
    }

    /// Whether its machine names a fallback.
    pub(crate) fn falls_back(&self) -> bool {
        self.run.fallback.is_some()
    }

    /// Its machine, where that names a fallback and is lost as far as this side can tell without
    /// asking it or waiting ([`Session::lost`]).
    pub(crate) fn lost(&self) -> Option<Lost> {
        self.run.lost()
    }

    /// Whether a node instance there, of those both have, is made without other features than in
    /// `other`.
    pub(crate) fn made_otherwise(&self, other: &Running) -> bool {
        let was = |id: &String| other.run.instances.iter().find(|n| n.0 == *id);
        self.run.instances.iter().any(|(id, without)| was(id).is_some_and(|w| w.1 != *without))
    }

    /// Refused where the same node instances ran in `was` over a connection ended since: this one's
    /// began anew there, and would go on with a state that is gone.
    pub(crate) fn goes_on_from(&self, was: &Running) -> Result<(), String> {
        let (now, before) = (&self.session, &was.session);
        match before.ended().filter(|_| !Arc::ptr_eq(now, before) && self.run.identity == was.run.identity) {
            Some(why) => Err(format!("{}: {why}, the state of its node instances with it", before.at())),
            None => Ok(()),
        }
    }

    /// What it runs there.
    pub(crate) fn run(&self) -> &Run {
        &self.run
    }

    /// Whether node instance `instance` runs there.
    pub(crate) fn has(&self, instance: &str) -> bool {
        self.run.has(instance)
    }

    /// Sets a knob of a node instance there ([`Session::set_knob`]).
    pub(crate) fn set_knob(&self, instance: &str, knob: &str, value: f64) -> Result<(), String> {
        self.changed();
        self.session.set_knob(instance, knob, value)
    }

    /// Has the far side go on as this run asks of it, `otherwise` its inputs (by index) whose
    /// values are made otherwise from now on ([`Session::tell`]).
    pub(crate) fn tell(&self, otherwise: &[usize]) -> Result<(), String> {
        self.changed();
        let otherwise: Vec<String> = otherwise.iter().map(|&k| self.run.inputs[k].name.clone()).collect();
        self.session.tell(&self.run.told, &otherwise).map_err(|f| f.to_string())
    }

    /// Its inputs `came` (by index) are given their first value, and `others` what is made
    /// otherwise with it: what is made there without starts over
    /// ([`CompiledPipeline::first_entered`]).
    pub(crate) fn first_came(&self, came: &[usize], others: &[usize]) -> Result<(), String> {
        self.changed();
        let [came, others] = [came, others].map(|all| all.iter().map(|&k| self.run.inputs[k].name.clone()).collect::<Vec<_>>());
        self.session.first_came(&came, &others)
    }

    /// Before it runs: the state words the open functions entering are made over
    /// ([`Run::gifts`]).
    pub(crate) fn give_open(&mut self, words: Vec<Vec<u32>>) {
        self.entering = words;
    }

    /// After it ran: the state words the open functions leaving are made over there
    /// ([`Run::opened`]).
    pub(crate) fn left_open(&self) -> &[Vec<u32>] {
        &self.left
    }

    /// The run here it was asked in is left: asked again, it goes on with that one
    /// ([`Session::left`]). `once`: whether nothing gives the changes entering at an input (by
    /// index) again.
    pub(crate) fn leave(&self, once: impl Fn(usize) -> bool) {
        self.changed();
        let inputs = self.run.inputs.iter().enumerate().filter(|(k, i)| !is_heard(&i.name) && once(*k));
        self.session.left(&inputs.map(|(_, i)| i.name.as_str()).collect::<Vec<_>>());
    }

    /// The changes entering at its inputs `inputs`, by index, in its next call are none new: they are
    /// for the state there that began over alone.
    pub(crate) fn given_again(&self, inputs: &[usize]) {
        self.session.gives_again(&inputs.iter().map(|&k| self.run.inputs[k].name.as_str()).collect::<Vec<_>>());
    }

    /// Has a node instance there start over ([`Session::start_over`]).
    pub(crate) fn start_over(&self, instance: &str) -> Result<(), String> {
        self.changed();
        self.session.start_over(instance)
    }

    /// `shown` came of a shot, the node instances there going on with what `warned` says: each
    /// value of its outputs is there and of the form held here, and is held to its type's checks
    /// where it is not the one before ([`Arrivals::arrived`]).
    fn arrived(&self, shown: &[crate::compile::Output], warned: Vec<(String, String)>) {
        let mut values = vec![];
        for o in &self.run.outputs {
            let name = o.port.name;
            let Some(value) = shown.iter().find(|v| v.name == name) else {
                panic!("machine `{}` gives no output `{name}`", self.run.machine)
            };
            if o.open.is_some() {
                continue;
            }
            let parts = crate::parts::given(&o.port);
            if value.parts != parts {
                let said = |p: &[String]| if p.is_empty() { "no part".into() } else { p.join(", ") };
                panic!(
                    "the far side's `{name}` holds {} of its type, and the value here holds {}: they differ",
                    said(&value.parts),
                    said(&parts)
                );
            }
            crate::input::whole(&o.port, &value.words).unwrap_or_else(|e| panic!("the far side's `{name}`: {e}"));
            values.push((o.end.to_string(), &o.port, value.words.clone()));
        }
        // Let go of before it is said: the readers' failure is this call's end.
        let found = self.run.arrivals().arrived(&values, warned);
        found.unwrap_or_else(|failure| std::panic::resume_unwind(Box::new(failure)));
    }

    /// Whether its machine is there; why not.
    pub(crate) fn stands(&self) -> Result<(), String> {
        self.session.lost().map_or(Ok(()), |lost| Err(lost.to_string()))
    }

    /// Its inputs (by index) filling state there that started over since this was last asked.
    pub(crate) fn restarted(&self) -> Vec<usize> {
        let names = self.session.restarted();
        names.iter().filter_map(|n| self.run.inputs.iter().position(|i| i.name == *n)).collect()
    }
}

impl DynInstance for Running {
    fn call(&mut self, _: usize, io: &mut Io) {
        let mut entering = self.entering.iter();
        let given = self.run.inputs.iter().enumerate().map(|(k, i)| {
            let words = match i.open {
                Some(_) => entering.next().cloned().unwrap_or_default(),
                None => io.value(k).map(i.port.stored.expect("checked: stored").upload).unwrap_or_default(),
            };
            // What is said is a state: the same said again says nothing new.
            let given = match i.port.changes {
                Some(_) if is_heard(&i.name) => super::Given::News,
                Some(_) => super::Given::Changes,
                None => super::Given::Whole,
            };
            ((i.name.clone(), i.element.clone(), words), given)
        });
        let given = given.collect();
        // What this pipeline requests of the system, any view of it, each view there requests.
        let asks = |view: &String| {
            let asked = crate::of_system::OF_SYSTEM.iter().map(|f| (f.name, f64::from(u8::from(self.requests.ask(f)))));
            asked.map(|(name, on)| (view.clone(), name.to_string(), on)).collect::<Vec<Knob>>()
        };
        let knobs = self.run.views.iter().flat_map(asks).collect();
        if io.anew().is() {
            self.session.tell_next();
        }
        let shown = waiting(|| self.session.run(&self.run.told, given, knobs));
        let (shown, warned, (due, awaits, own_waits)) = shown.unwrap_or_else(|fault| match self.run.named(fault) {
            Fault::Lost(lost) => std::panic::resume_unwind(Box::new(lost)),
            Fault::Refused(why) => panic!("{why}"),
        });
        self.due = due.and_then(|wait| Instant::now().checked_add(wait));
        self.own_waits = own_waits;
        self.awaits = AtomicBool::new(awaits && !own_waits && self.due.is_some());
        self.arrived(&shown, warned);
        self.extents.clear();
        self.left.clear();
        for (k, o) in self.run.outputs.iter().enumerate() {
            let name = o.port.name;
            let Some(value) = shown.iter().find(|v| v.name == name) else {
                unreachable!("looked at as it arrived")
            };
            if o.open.is_some() {
                self.left.push(value.words.to_vec());
                self.extents.push(None);
                continue;
            }
            let stored = o.port.stored.expect("checked: stored");
            io.outputs[k] = Some((stored.download)(&value.words, None, stored.held));
            self.extents.push(value.extent);
        }
    }

    /// The far side starts over too ([`Session::begin_anew`]).
    fn begin_anew(&mut self) -> Result<(), String> {
        (self.extents, self.entering, self.left, self.due, self.own_waits) = (vec![], vec![], vec![], None, false);
        self.changed();
        self.run.arrivals().begin_anew();
        self.session.begin_anew()
    }

    fn extents(&self) -> Vec<Option<[u32; 2]>> {
        self.extents.clone()
    }

    fn read_over(&self, input: usize) -> Option<GridSize> {
        self.run.inputs[input].grid.as_ref()?.here
    }
}

/// The edges of a pipeline, by index, some machine's run of them being refused, and why.
type Again = (HashSet<usize>, Vec<Invalid>);

/// What `pipeline` asks a far machine's run to run more than once in a run of the pipeline:
/// what its node instances give is read elsewhere, and something made of it goes back to them in
/// the same run (`runs`: each far run's id and machine; `at`: the far run of a node instance, by
/// id; `in_run`: whether an edge carries its value within the run it was made in). Refused, naming
/// the machine and an edge on the way back, with the edges closing the way. A cycle of the pipeline
/// itself is left to be refused as one.
pub(crate) fn again<'g>(
    pipeline: &'g BuiltPipeline,
    runs: &[(&'g str, &'g str)],
    at: impl Fn(&str) -> Option<&'g str>,
    in_run: impl Fn(&EdgeSpec) -> bool,
) -> Again {
    /// A far machine as one, or a node instance of this one.
    type At<'g> = (Option<&'g str>, &'g str);
    if runs.is_empty() {
        return Again::default();
    }
    let edges: Vec<(usize, &EdgeSpec, At, At)> = pipeline.edges.iter().enumerate().filter(|(_, e)| in_run(e)).map(|(k, e)| {
        let as_one = |id: &'g str| at(id).map_or((None, id), |m| (Some(m), ""));
        (k, e, as_one(e.from.instance.as_str()), as_one(e.to.instance.as_str()))
    }).collect();
    // What `from` leads to over `links`, itself only where they lead back to it.
    fn reached<'g>(from: At<'g>, links: &[(At<'g>, At<'g>)]) -> HashSet<At<'g>> {
        let (mut seen, mut todo) = (HashSet::new(), vec![from]);
        while let Some(x) = todo.pop() {
            todo.extend(links.iter().filter(|l| l.0 == x).map(|l| l.1).filter(|&y| seen.insert(y)));
        }
        seen
    }
    let (mut dropped, mut refused): Again = Again::default();
    // The machines on cycles of the pipeline itself.
    let mut left: HashSet<&str> = HashSet::new();
    loop {
        let links: Vec<(At, At)> =
            edges.iter().filter(|(k, _, a, b)| a != b && !dropped.contains(k)).map(|&(_, _, a, b)| (a, b)).collect();
        let back: Vec<(At, At)> = links.iter().map(|&(a, b)| (b, a)).collect();
        let machines = runs.iter().map(|r| (Some(r.0), ""));
        let mut machines = machines.filter(|m| !left.contains(m.0.expect("far")));
        let Some(first) = machines.find(|&m| reached(m, &links).contains(&m)) else {
            return (dropped, refused);
        };
        let round: HashSet<At> = reached(first, &links).intersection(&reached(first, &back)).copied().collect();
        // Among the node instances themselves, whether one is made of what itself gives.
        fn instance(e: &EdgeSpec) -> (At<'_>, At<'_>) {
            ((None, &e.from.instance), (None, &e.to.instance))
        }
        let plain = edges.iter().filter(|(_, e, a, b)| e.timing != Timing::Iterated && round.contains(a) && round.contains(b));
        let plain: Vec<(At, At)> = plain.map(|(_, e, ..)| instance(e)).collect();
        if plain.iter().any(|&(x, _)| reached(x, &plain).contains(&x)) {
            left.extend(round.iter().filter_map(|x| x.0));
            continue;
        }
        // The machine given back what is made of its own; where none is, each waits for the others
        // and the first is said.
        let given_back = |m: &&&'g str| {
            let of = |id: &str| at(id) == Some(**m);
            let apart = edges.iter().filter(|(k, e, ..)| !dropped.contains(k) && !of(&e.from.instance));
            let links: Vec<(At, At)> = apart.map(|(_, e, ..)| instance(e)).collect();
            let out = edges.iter().filter(|(k, e, ..)| !dropped.contains(k) && of(&e.from.instance) && !of(&e.to.instance));
            out.flat_map(|(_, e, ..)| reached(instance(e).1, &links)).any(|x| of(x.1))
        };
        let on: Vec<&str> = runs.iter().map(|r| r.0).filter(|m| round.contains(&(Some(*m), ""))).collect();
        let machine = on.iter().find(given_back).copied().unwrap_or(on[0]);
        let said = runs.iter().find(|r| r.0 == machine).map_or(machine, |r| r.1);
        let one = (Some(machine), "");
        let closing = edges.iter().filter(|(k, _, a, b)| a != b && (*a == one || *b == one) && !dropped.contains(k));
        let closing: Vec<_> = closing.filter(|(_, _, a, b)| round.contains(a) && round.contains(b)).collect();
        let (_, e, ..) = closing.iter().find(|(_, _, _, b)| *b == one).expect("a way back");
        refused.push(Invalid::new(Why::NotBuilt, pipeline.edge_said(e), format!(
            "machine `{said}` would have to run twice in one run (what it gives is read elsewhere, and what is \
             made of that goes back to it): not built; mark an edge late or asynchronous"
        )));
        dropped.extend(closing.iter().map(|(k, ..)| *k));
    }
}

#[cfg(test)]
mod tests {
    use crate::{Pipeline, pipeline::BuiltPipeline};

    crate::parts! { Planted { Some = "some" } }

    /// A pipeline of two far machines, each naming a fallback here: two node instances on the one
    /// (one of them by the default unit), one on the other, one here; `lost`, on which unit what
    /// stood on that machine is written instead.
    fn compiled(lost: [bool; 2]) -> BuiltPipeline {
        let s = Pipeline::default();
        let (here, spare) = (s.unit(&["dev"]).named("here"), s.unit(&["dev"]).named("spare"));
        let (a, b) = (s.unit(&["dev"]).named("a").on_machine("one"), s.unit(&["dev"]).named("b").on_machine("other"));
        s.default_unit(a);
        s.fallback("one", here);
        s.fallback("other", spare);
        let stood = |name: &str, on, instead, lost: bool| s.add(Planted::Some).named(name).within(if lost { instead } else { on });
        let first = stood("first", a, here, lost[0]);
        // Placed nowhere, so on the default unit.
        let second = s.add(Planted::Some).named("second");
        let second = if lost[0] { second.within(here) } else { second };
        second.read("in", first.out("out")).late();
        let third = stood("third", b, spare, lost[1]);
        third.read("in", second.out("out")).asynchronous();
        let fourth = s.add(Planted::Some).named("fourth").within(spare);
        fourth.read("in", third.out("out"));
        s.output(fourth.out("out")).named("o");
        s.built().unwrap()
    }

    /// What stood on a machine lost stands on its fallback, as if written there; nothing else is
    /// another.
    #[test]
    fn a_pipeline_diverted_is_the_one_written_on_the_fallback() {
        let stated = compiled([false, false]);
        for lost in [[false, false], [true, false], [false, true], [true, true]] {
            let names = ["one", "other"].into_iter().zip(lost).filter(|l| l.1).map(|l| l.0);
            assert_eq!(super::diverted(&stated, names), compiled(lost), "{lost:?}");
        }
        assert_eq!(super::diverted(&stated, ["a machine naming none"]), stated);
    }
}
