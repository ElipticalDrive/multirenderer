//! A structure split into its parts at its asynchronous edges, and the parts of one started, or
//! taken over from a running program's.
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use crate::{
    Library, Port,
    compile::{Brought, Checked, Demand, Engine, Invalid, Mapping, Merge, Options, Program, Why, plan_nodes},
    gate::Gate,
    label::Asking,
    structure::{EdgeSpec, End, BuiltStructure, Half, NodeSpec, Timing},
    lockstep,
    model::{Out, Read, Write},
    scheduler::Scheduler,
    source::Places,
};
use super::{
    demand::demanded,
    open::{Gift, HandedClosure, closure_of, gifts},
    producer::{Lines, Paused, Producer, only_inputs, start},
    queue::{PartId, Queue, ReadBy, Reads, Reader, waiting},
    run::{Arrival, ComesFrom, Feed, Given, Gives, Runs, Shared},
    sections::{After, Sections},
    whole::Whole,
};

/// A producer's part of the structure, before it is started.
pub(super) struct Part {
    /// Its structure: the sources of the producers it reads replaced by arriving nodes.
    pub(super) structure: BuiltStructure,
    /// Per edge of it, its index in the structure split.
    pub(super) edges: Vec<usize>,
    pub(super) arrivals: Vec<Arrival>,
    pub(super) sources: Vec<Given>,
    /// Its nodes read asynchronously within it ([`Producer::inside`]).
    pub(super) inside: Vec<String>,
    pub(super) shared: Arc<Shared>,
    /// Its nodes, its input nodes too, those other parts hold as well among them; not the
    /// arriving ones standing for the producers it reads; and the nodes its runs of far machines
    /// have there. What it is known by, in this program
    /// and those compiled anew: its line is of them, the queues it reads are kept under them
    /// ([`Reader`]).
    pub(super) nodes: Arc<BTreeSet<String>>,
    /// The nodes of the running program's producer it goes on from, whose line is its
    /// ([`Lines::goes_on`]).
    pub(super) of: Option<Arc<BTreeSet<String>>>,
    /// What is labelled of the whole structure ([`crate::label`]).
    pub(super) asking: Arc<Asking>,
    /// It checked in the gathering of the structure's refusals ([`Split::checked`]).
    pub(super) checked: Option<Checked>,
    /// Nobody reads what it gives or says, so it runs nothing ([`Demand::idle`]).
    pub(super) idle: bool,
}

impl Part {
    /// When it has a next value, by what its functions state of themselves, those of a far
    /// machine's run too. Open functions arriving are new only as they arrive.
    pub(super) fn runs(&self, lib: &Library, gates: &[Gate], inputs: &[crate::input::Input]) -> Runs {
        let arrives = |id: &String| self.arrivals.iter().any(|a| a.node == *id);
        let whole = Whole::new(&self.structure, lib, gates, inputs);
        let own = || (0..self.structure.nodes.len()).filter(|&n| !arrives(&self.structure.nodes[n].id));
        if !self.arrivals.is_empty() && own().all(|n| whole.is_on_edge(n)) {
            return Runs::OnArrival;
        }
        let late = |e: &EdgeSpec| e.timing == Timing::Late || e.timing.is_asynchronous() && !arrives(&e.from.node);
        if !self.structure.edges.iter().any(late) && own().all(|n| whole.keeps_nothing(n)) { Runs::OnNews } else { Runs::Always }
    }
}

/// An asynchronous edge not refused.
pub(crate) struct AsyncEdge {
    /// Its index in the structure.
    pub(crate) edge: usize,
    /// Its source node, by index.
    pub(crate) from: usize,
    /// The node reading it, by index.
    pub(crate) to: usize,
    /// The output it carries, and how that is written.
    port: Port,
    how: Option<Out>,
    /// How its reader reads it.
    reads: Reads,
    /// How many finished values may wait on it (`None`: any number).
    pub(crate) waiting: Option<u64>,
    /// What open functions it carries are made over, once that is known.
    closure: Option<HandedClosure>,
}

/// A source node read asynchronously.
struct Source {
    /// The node it is of; `node` is the name it arrives under ([`arrives_as`]).
    of: String,
    node: String,
    /// The outputs read so, how each is written and, of open functions, what they are made over.
    ports: Vec<Port>,
    outs: Vec<Out>,
    closures: Vec<Option<HandedClosure>>,
    readers: Vec<SourceReader>,
}

/// A part reading a [`Source`].
struct SourceReader {
    part: PartId,
    /// How many values may wait for it (`None`: any number).
    most: Option<u64>,
    /// How it reads those of its outputs it does.
    reads: Vec<(&'static str, Reads)>,
}

impl Source {
    /// It as the part `part` running it gives it, the producers' nodes `held`.
    fn given(&self, part: PartId, held: &[Arc<BTreeSet<String>>]) -> Given {
        Given {
            made: vec![true; self.ports.len()],
            node: self.node.clone(),
            of: self.of.clone(),
            gifts: gifts(&self.ports, &self.closures, |port| output_name(part, &self.node, port)),
            readers: self.readers.iter().map(|r| r.part.map(|k| held[k].clone())).collect(),
            made_of: vec![],
            round: 0,
        }
    }
}

/// The name under which the program of `part` keeps output `port` of its node `node`, read
/// asynchronously; in the caller's no name of the structure's outputs, which are words.
fn output_name(part: PartId, node: &str, port: &str) -> String {
    match part {
        Some(_) => format!("{node}.{port}"),
        None => format!("given {node}.{port}"),
    }
}

/// The producers of a running program, as they took over ([`Split::remake`]): waiting until it is
/// ended.
pub(crate) struct TakenOver {
    _paused: Paused,
    /// The input nodes whose readers' state started over ([`crate::Program::restarted`]).
    pub(crate) restarted: Vec<String>,
    /// The nodes of theirs whose values are made otherwise, by id.
    made: HashSet<String>,
    /// The lines of those compiled anew or started, those started, and per other one the input
    /// nodes it has only now.
    parts: Vec<Arc<Shared>>,
    started: Vec<Arc<Shared>>,
    given: Vec<(Arc<Shared>, HashSet<String>)>,
    /// How the caller's part takes over what the one before ran, what it brought from others, and
    /// what is to follow.
    callers: Option<(Mapping, Brought)>,
    after: After,
}

impl TakenOver {
    /// Producer `p`, compiled anew or started, took over; `last`, what is left to do for it. What
    /// it makes otherwise is so by `switch`.
    fn settled(&mut self, p: &Producer, last: impl FnOnce(&mut Program), switch: u64) {
        self.parts.push(p.shared.clone());
        let _ = p.shared.change(|r| {
            last(&mut r.program);
            self.restarted.extend(r.program.restarted());
            self.made.extend(r.program.known().made_by(switch).cloned());
        });
    }

    /// How the caller's part takes over ([`Program::take_over`]), once.
    pub(crate) fn callers(&mut self) -> (Mapping, Brought) {
        self.callers.take().expect("asked once")
    }

    /// The caller's part, `callers`, took over.
    pub(crate) fn settle(&mut self, callers: &mut Program) {
        std::mem::take(&mut self.after).settle(callers);
    }

    /// Whether producer `p` has input node `input` only now.
    pub(crate) fn is_new(&self, p: &Producer, input: &str) -> bool {
        let of = |s: &Arc<Shared>| Arc::ptr_eq(s, &p.shared);
        self.started.iter().any(of) || self.given.iter().any(|(s, new)| of(s) && new.contains(input))
    }

    /// The caller's part, `callers`, took over too, at `switch`: what each part made anew reads
    /// that is still to come made otherwise is awaited ([`Program::awaits`]), and the producers run on.
    pub(crate) fn end(mut self, callers: &mut Program, switch: u64) {
        self.made.extend(callers.known().made_by(switch).cloned());
        callers.forget_said(&self.made);
        if self.made.is_empty() {
            return;
        }
        callers.awaits(&self.made, switch);
        for p in &self.parts {
            let _ = p.change(|r| r.program.awaits(&self.made, switch));
        }
    }
}

/// Nodes that are one part's; by the name of the joining part joining what they make, if one does.
pub(crate) type Together = (Option<String>, Vec<String>);

/// A structure split at its asynchronous edges.
pub(crate) struct Split {
    /// The structure of the caller's part: the sources of the producers it reads replaced by
    /// arriving nodes.
    pub(crate) callers: BuiltStructure,
    /// Per edge of it, its index in the structure split.
    pub(crate) edges: Vec<usize>,
    pub(crate) arrivals: Vec<Arrival>,
    /// What the caller's part gives the producers reading it, if any does.
    pub(crate) gives: Option<Gives>,
    /// Per edge of the structure split, where it is asynchronous between two parts: collapsed, its
    /// two parts run as one, or why not ([`lockstep::apart`]).
    pub(crate) lockstep: Vec<Option<Result<(), String>>>,
    /// What is labelled ([`crate::label`]).
    pub(crate) asking: Arc<Asking>,
    parts: Vec<Part>,
    /// What arrives under a name that is not its node's ([`arrives_as`]): the name, and the node.
    named: Vec<(String, String)>,
    /// The line of the caller's part, if it gives producers anything.
    callers_line: Option<Arc<Shared>>,
    /// The nodes of each producer of the running program whose lines it was split on.
    ran: Vec<Arc<BTreeSet<String>>>,
    /// Every queue of the lines, on its line: made where it is not yet there.
    queues: Vec<(Arc<Shared>, (String, Reader), Queue)>,
}

/// Splits `structure` at its asynchronous edges (see the module's documentation); a structure with
/// none is the caller's part whole. The nodes of each set of `together`
/// ([`crate::gate::Expanded::together`]) are one part's. And what is refused, the checks after it
/// going on: an asynchronous edge refused crosses to no part, its input marked in every one
/// ([`BuiltStructure::refused`](field@BuiltStructure::refused)).
pub(crate) fn split(
    structure: &BuiltStructure,
    lib: &Library,
    gates: &[Gate],
    inputs: &[crate::input::Input],
    lines: &Lines,
    together: &[Together],
    merge: Merge,
) -> (Split, Vec<Invalid>) {
    let Some(halved) = halved(structure, lib, gates, inputs) else {
        return split_whole(structure, lib, gates, inputs, lines, together, merge);
    };
    let together = [together, &halved.together].concat();
    let (mut split, mut refused) = split_whole(&halved.structure, lib, gates, inputs, lines, &together, merge);
    split.rejoin(&halved);
    // What is refused is said of the structure's own nodes.
    for (id, half) in halved.structure.halves.iter().filter(|(id, half)| *id != half.of) {
        for r in &mut refused {
            (r.at, r.reason) = (r.at.replace(id.as_str(), &half.of), r.reason.replace(id.as_str(), &half.of));
        }
    }
    (split, refused)
}

/// The id, while a structure is split, of the functions of node `node` that run apart from its
/// others as `function` does ([`halved`]): a node's of its own there, no node's anywhere else.
fn half_id(node: &str, function: &str) -> String {
    format!("{node} {function}")
}

/// A structure whose nodes with functions running apart ([`crate::Component::apart`]) each stand
/// as several: the node holding its other functions, and one per such function ([`half_id`]),
/// each stating what it holds ([`BuiltStructure::halves`](field@BuiltStructure::halves)). An edge
/// stands at the one writing its output and the one reading its input.
struct Halved {
    structure: BuiltStructure,
    /// How many edges the structure itself has: they stand first, at their indices.
    edges: usize,
    /// Per edge after those, the edge it is another reader's copy of: an input read by functions
    /// that are not all one of these nodes.
    copies: Vec<usize>,
    /// The nodes writing a value and what is said of it ([`crate::Port::says`]), read by an edge:
    /// one part's, so that the two cross together.
    together: Vec<Together>,
}

/// `structure` with the functions that run apart standing as nodes of their own ([`Halved`]);
/// none where no node has such a function, which is then split as it is.
fn halved(structure: &BuiltStructure, lib: &Library, gates: &[Gate], inputs: &[crate::input::Input]) -> Option<Halved> {
    let whole = Whole::new(structure, lib, gates, inputs);
    let declared = structure.nodes.iter().enumerate().filter_map(|(n, node)| Some((n, whole.component(node)?)));
    let apart: Vec<(&String, crate::Component, Vec<usize>)> =
        declared.map(|(n, c)| (&structure.nodes[n].id, c.apart(), c)).filter(|a| !a.1.is_empty()).map(|(id, apart, c)| (id, c, apart)).collect();
    if apart.is_empty() {
        return None;
    }
    let mut one = structure.clone();
    for (id, c, fs) in &apart {
        let Some(node) = structure.nodes.iter().find(|n| n.id == **id) else { continue };
        let rest = (0..c.functions.len()).filter(|f| !fs.contains(f)).map(|f| c.functions[f].name).collect();
        one.halves.push(((*id).clone(), Half { of: (*id).clone(), functions: rest }));
        for &f in fs {
            let name = c.functions[f].name;
            one.nodes.push(NodeSpec { id: half_id(id, name), ..node.clone() });
            one.halves.push((half_id(id, name), Half { of: (*id).clone(), functions: vec![name] }));
        }
    }
    let found = |id: &str| apart.iter().find(|(node, ..)| *node == id);
    // The one writing the output `end`.
    let writer = |end: &End| -> String {
        let Some((_, c, fs)) = found(&end.node) else { return end.node.clone() };
        let port = c.outputs.iter().position(|p| p.name == end.port);
        let by = fs.iter().find(|&&f| port.is_some_and(|p| c.functions[f].how_written(p).is_some()));
        by.map_or_else(|| end.node.clone(), |&f| half_id(&end.node, c.functions[f].name))
    };
    // Those reading the input `end`: the node's others first, also where nothing reads it.
    let readers = |end: &End| -> Vec<String> {
        let Some((_, c, fs)) = found(&end.node) else { return vec![end.node.clone()] };
        let Some(i) = c.inputs.iter().position(|p| p.name == end.port) else { return vec![end.node.clone()] };
        let reads = |f: &usize| c.functions[*f].reads_input(i);
        let mut by: Vec<String> = fs.iter().filter(|f| reads(f)).map(|&f| half_id(&end.node, c.functions[f].name)).collect();
        if by.is_empty() || (0..c.functions.len()).filter(|f| !fs.contains(f)).any(|f| reads(&f)) {
            by.insert(0, end.node.clone());
        }
        by
    };
    let mut copies = vec![];
    for (i, e) in structure.edges.iter().enumerate() {
        one.edges[i].from.node = writer(&e.from);
        let mut to = readers(&e.to).into_iter();
        one.edges[i].to.node = to.next().expect("one at least");
        for node in to {
            let to = End { node, port: e.to.port.clone() };
            one.edges.push(EdgeSpec { to, observe: None, ..one.edges[i].clone() });
            copies.push(i);
        }
    }
    for (_, end) in &mut one.outputs {
        end.node = writer(end);
    }
    let mut together: Vec<Together> = vec![];
    for (id, c, _) in &apart {
        let of = |port: &str| End { node: (*id).clone(), port: port.to_string() };
        for said in c.outputs.iter().filter(|p| structure.edges.iter().any(|e| e.from == of(p.name))) {
            let Some(over) = said.says.filter(|over| c.outputs.iter().any(|p| p.name == *over)) else { continue };
            let set = [writer(&of(said.name)), writer(&of(over))];
            if set[0] != set[1] {
                together.push((None, set.into()));
            }
        }
    }
    let refused = structure.refused.iter().flat_map(|e| readers(e).into_iter().map(|node| End { node, port: e.port.clone() }));
    one.refused.extend(refused.collect::<Vec<_>>());
    Some(Halved { structure: one, edges: structure.edges.len(), copies, together })
}

/// The name under which what node `from` gives arrives in the part `to` reading it
/// asynchronously: its id; but, of a node the part itself holds functions of
/// ([`BuiltStructure::halves`](field@BuiltStructure::halves)), a name of the system's own, the id
/// being the node's there. What a function apart gives arrives everywhere under the id it has
/// while the structure is split ([`half_id`]), no node's.
fn arrives_as(structure: &BuiltStructure, part_of: &[PartId], from: usize, to: PartId) -> String {
    let id = &structure.nodes[from].id;
    let Some(half) = structure.half(id) else { return id.clone() };
    let holds = |n: usize| part_of[n] == to && structure.half(&structure.nodes[n].id).is_some_and(|h| h.of == half.of);
    if half.of == *id && (0..part_of.len()).any(holds) { format!("{id} of its own") } else { id.clone() }
}

/// `structure`, a part's of a structure halved (`one`), with each node it holds functions of
/// standing as that node again, once, stating the functions held where they are not all its
/// node's; `edges` its edges' indices, each made that of the edge it is a copy of (`original`),
/// a copy beside what it copies left out. What arrives from another part is the system's node
/// there, under the name it arrives by, and stays so: the part holds none of its functions.
fn rejoined(structure: &mut BuiltStructure, edges: &mut Vec<usize>, one: &BuiltStructure, original: &dyn Fn(usize) -> usize) {
    structure.halves.clear();
    let own = structure.nodes.iter().filter(|n| !n.component.is_empty());
    let held: Vec<(String, &Half)> = own.filter_map(|n| Some((n.id.clone(), one.half(&n.id)?))).collect();
    let here = |id: &str| held.iter().find(|(h, _)| h == id).map(|(_, half)| half.of.clone());
    let mut nodes: Vec<NodeSpec> = vec![];
    for mut node in std::mem::take(&mut structure.nodes) {
        let Some(of) = here(&node.id) else {
            nodes.push(node);
            continue;
        };
        if !nodes.iter().any(|n| n.id == of) {
            node.id = of;
            nodes.push(node);
        }
    }
    structure.nodes = nodes;
    for (k, (_, half)) in held.iter().enumerate() {
        if held[..k].iter().any(|(_, h)| h.of == half.of) {
            continue;
        }
        let functions: Vec<&'static str> = held.iter().filter(|(_, h)| h.of == half.of).flat_map(|(_, h)| h.functions.iter().copied()).collect();
        let all: usize = one.halves.iter().filter(|(_, h)| h.of == half.of).map(|(_, h)| h.functions.len()).sum();
        if functions.len() < all {
            structure.halves.push((half.of.clone(), Half { of: half.of.clone(), functions }));
        }
    }
    let rename = |end: &mut End| {
        if let Some(of) = here(&end.node) {
            end.node = of;
        }
    };
    let (mut kept, mut indices): (Vec<EdgeSpec>, Vec<usize>) = (vec![], vec![]);
    for (mut e, i) in std::mem::take(&mut structure.edges).into_iter().zip(std::mem::take(edges)) {
        rename(&mut e.from);
        rename(&mut e.to);
        let i = original(i);
        let twice = kept.iter().zip(&indices).any(|(k, &j)| j == i && k.from == e.from && k.to == e.to);
        if !twice {
            kept.push(e);
            indices.push(i);
        }
    }
    (structure.edges, *edges) = (kept, indices);
    structure.outputs.iter_mut().for_each(|(_, end)| rename(end));
    structure.refused.iter_mut().for_each(rename);
}

/// [`split`] of a structure as it stands, each node in one part.
fn split_whole(
    structure: &BuiltStructure,
    lib: &Library,
    gates: &[Gate],
    inputs: &[crate::input::Input],
    lines: &Lines,
    together: &[Together],
    merge: Merge,
) -> (Split, Vec<Invalid>) {
    let whole = Whole::new(structure, lib, gates, inputs);
    let asking = Arc::new(Asking::of(structure, inputs, |n| whole.component(n)));
    let roots = joined_nodes(&whole, together);
    let apart = outputs_apart(&whole, &roots);
    let whole_nodes = !(0..roots.len()).any(|n| is_apart(&whole, n));
    if !structure.edges.iter().any(|e| e.timing.is_asynchronous()) && apart.is_empty() && whole_nodes {
        let unsplit = Split {
            callers: structure.clone(),
            edges: (0..structure.edges.len()).collect(),
            arrivals: vec![],
            gives: None,
            lockstep: vec![None; structure.edges.len()],
            asking,
            parts: vec![],
            named: vec![],
            callers_line: None,
            ran: lines.parts.iter().map(|p| p.0.clone()).collect(),
            queues: vec![],
        };
        return (unsplit, vec![]);
    }
    let mut errors = vec![];
    let unobserved = observed_twice(structure, &mut errors);
    let mut refused_inputs = structure.refused.clone();
    let mut edges = asynchronous_edges(&whole, &mut refused_inputs, &mut errors);
    let producers = producers(&whole, &roots, apart, &edges);
    let part_of: Vec<PartId> = roots.iter().map(|root| producers.iter().position(|p| p == root)).collect();
    // The caller sets one input node at a time, so values it alone makes cannot be one group's.
    for (join, set) in together.iter().filter_map(|(j, set)| Some((j.as_ref()?, set))) {
        let Some(first) = set.first().and_then(|n| whole.node(n)) else { continue };
        if part_of[first].is_some() && (0..roots.len()).all(|n| roots[n] != roots[first] || whole.is_input(n)) {
            errors.push(Invalid::new(Why::NotBuilt, join, "read asynchronously, and it joins input nodes alone, which the caller sets one at a time: its members cannot be known to arrive together"));
        }
    }
    // An edge whose source's program reads it is a late edge of that program, its value kept
    // across a change of size; it stays in the program's structure.
    edges.retain(|e| part_of[e.from] != part_of[e.to]);
    let held_by = holders(&whole, &roots, &part_of);
    // An input node a part reads asynchronously and holds, reading it by an ordinary edge too:
    // there its program runs its source itself, so the edge is late in it.
    edges.retain(|e| !(whole.is_input(e.from) && held_by[e.from].contains(&part_of[e.to])));
    // The cores a part runs on: those of its first node that is the program's.
    let home = |k: usize| {
        let mut own = (0..structure.nodes.len()).filter(|&n| part_of[n] == Some(k) && !whole.is_gate(n) && !whole.is_input(n));
        lines.scheduler.group(own.next().and_then(|n| structure.nodes[n].unit.as_deref()))
    };
    let judged = lockstep::Parts {
        structure,
        of: &part_of,
        edges: &edges,
        component: &|n| whole.component(&structure.nodes[n]),
        is_gate: &|n| whole.is_gate(n),
        is_input: &|n| whole.is_input(n),
        home: &home,
        joined: &|node| together.iter().find_map(|(j, set)| j.clone().filter(|_| set.iter().any(|n| n == node))),
        held_on: &|n| crate::compile::held_runs_on(structure, lib, &structure.nodes[n]),
        merge,
    };
    let mut lockstep = vec![None; structure.edges.len()];
    for e in &edges {
        lockstep[e.edge] = Some(lockstep::apart(&judged, e).map_or(Ok(()), Err));
    }
    lockstep::on_one_engine(&judged, &mut lockstep);
    // Whether parts are in lockstep needs every asynchronous edge known: with one refused, the
    // parts are checked apart. Any other refusal is found again in the structure collapsed.
    let known = !structure.edges.iter().any(|e| e.timing.is_asynchronous() && refused_inputs.contains(&e.to));
    if known && lockstep.contains(&Some(Ok(()))) {
        return collapsed(structure, lib, gates, inputs, (lines, together), merge, &lockstep);
    }
    // Open functions cross as the nodes they are made over: known once it is known which
    // asynchronous edges arrive from another program (the rest are late in theirs).
    let arriving: HashSet<usize> = edges.iter().map(|e| e.edge).collect();
    let arrives = |j: usize| arriving.contains(&j);
    edges.retain_mut(|a| {
        if a.how == Some(Out::Callable) {
            let e = &structure.edges[a.edge];
            match closure_of(&whole, &arrives, &e.from) {
                Ok(c) => a.closure = Some(c),
                Err(reason) => {
                    errors.push(Invalid::new(Why::TypeMismatch, structure.edge_said(e), reason));
                    refused_inputs.push(e.to.clone());
                    return false;
                }
            }
        }
        true
    });
    let sources = sources(structure, &part_of, producers.len(), edges);
    // A part's structure before anything is in it. Every field named: one added is either carried
    // here or said to be none's.
    let empty = || BuiltStructure {
        topology: structure.topology.clone(),
        without: structure.without.clone(),
        held: structure.held.clone(),
        gated: structure.gated.clone(),
        refused: refused_inputs.clone(),
        unoffered: structure.unoffered.clone(),
        // Each part's own, put in it below, or by [`Split::rejoin`].
        nodes: vec![],
        edges: vec![],
        outputs: vec![],
        back: vec![],
        halves: vec![],
        // The caller's part's: it alone hands them on.
        opened: vec![],
        // Read of the whole structure, before it is divided.
        inputs: vec![],
        groups: vec![],
        asked: vec![],
        given: None,
        stated: vec![],
        checked: false,
        knobs: Default::default(),
        places: Default::default(),
    };
    let held: Vec<Arc<BTreeSet<String>>> = (0..producers.len())
        .map(|k| {
            let held = (0..structure.nodes.len()).filter(|&n| held_by[n].contains(&Some(k)));
            let here: BTreeSet<&String> = held.map(|n| &structure.nodes[n].id).collect();
            let far = gates.iter().filter(|g| here.contains(&g.node)).filter_map(Gate::far).flat_map(|run| run.nodes());
            Arc::new(here.iter().copied().chain(far).cloned().collect())
        })
        .collect();
    let goes_on = lines.goes_on(&held, |id| whole.node(id).is_none_or(|n| !whole.is_input(n)));
    let parts = (0..producers.len()).map(|k| Part {
        structure: empty(),
        edges: vec![],
        arrivals: vec![],
        sources: sources.producers[k].iter().map(|s| s.given(Some(k), &held)).collect(),
        inside: vec![],
        // The line of the running program's producer it goes on from is its.
        shared: goes_on[k].map_or_else(|| Shared::new(&lines.scheduler, home(k)), |i| lines.parts[i].1.clone()),
        nodes: held[k].clone(),
        of: goes_on[k].map(|i| lines.parts[i].0.clone()),
        asking: asking.clone(),
        checked: None,
        idle: false,
    });
    let mut split = Split {
        callers: BuiltStructure { outputs: structure.outputs.clone(), back: structure.back.clone(), opened: structure.opened.clone(), ..empty() },
        edges: vec![],
        arrivals: vec![],
        gives: None,
        lockstep,
        parts: parts.collect(),
        asking: asking.clone(),
        named: vec![],
        callers_line: None,
        ran: lines.parts.iter().map(|p| p.0.clone()).collect(),
        queues: vec![],
    };
    for (spec, by) in structure.nodes.iter().zip(&held_by) {
        by.iter().for_each(|&part| split.part(part).0.nodes.push(spec.clone()));
    }
    for (k, own) in sources.producers.into_iter().enumerate() {
        let shared = split.parts[k].shared.clone();
        split.add_sources(&whole, &part_of, Some(k), &shared, own);
    }
    if !sources.callers.is_empty() {
        let shared = lines.callers.clone().unwrap_or_else(|| Shared::new(&lines.scheduler, lines.scheduler.group(None)));
        split.callers_line = Some(shared.clone());
        split.gives = Some(Gives { shared: shared.clone(), sources: sources.callers.iter().map(|s| s.given(None, &held)).collect() });
        split.add_sources(&whole, &part_of, None, &shared, sources.callers);
    }
    split.add_edges(&whole, &part_of, &unobserved, &arrives, &mut errors);
    split.add_outputs(&whole, &part_of);
    split.follow(&whole, lib, inputs);
    (split, errors)
}

/// Per node, the node standing for those joined with it: by edges that are not asynchronous, or
/// as one set of `together`.
fn joined_nodes(whole: &Whole, together: &[Together]) -> Vec<usize> {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut parent: Vec<usize> = (0..whole.structure.nodes.len()).collect();
    let mut join = |a: usize, b: usize| {
        let (a, b) = (root(&mut parent, a), root(&mut parent, b));
        parent[a] = b;
    };
    for e in whole.structure.edges.iter().filter(|e| !e.timing.is_asynchronous()) {
        if let (Some(a), Some(b)) = (whole.at(&e.from), whole.at(&e.to))
            && whole.joins(a, b)
        {
            join(a, b);
        }
    }
    for (_, set) in together {
        let nodes: Vec<usize> = set.iter().filter_map(|n| whole.node(n)).collect();
        nodes.windows(2).for_each(|pair| join(pair[0], pair[1]));
    }
    (0..parent.len()).map(|n| root(&mut parent, n)).collect()
}

/// The parts (their `roots`) making outputs apart. Outputs made by different parts are
/// asynchronous to each other: where two or more parts that run something make outputs, each is a
/// producer of its own and the caller's part takes what each finished. Outputs that must arrive
/// together are one group's, whose makers are one part. A part made only of input nodes runs
/// nothing: the caller sets its values. A far machine's part of a program is asked for all it
/// gives by one run of the rest ([`crate::far`]): its outputs are the caller's part's. So are a
/// check's, which compares those of one run, whatever its nodes share, but for what feeds them
/// ([`feeding_apart`]).
fn outputs_apart(whole: &Whole, roots: &[usize]) -> Vec<usize> {
    if whole.structure.given.is_some() {
        return vec![];
    }
    let runs: HashSet<usize> = (0..roots.len()).filter(|&n| !whole.is_input(n)).map(|n| roots[n]).collect();
    let mut apart: Vec<usize> = vec![];
    for n in whole.structure.outputs.iter().filter(|(name, _)| !says_back(whole, name)).filter_map(|(_, e)| whole.at(e)) {
        if runs.contains(&roots[n]) && !apart.contains(&roots[n]) {
            apart.push(roots[n]);
        }
    }
    if whole.structure.checked {
        return feeding_apart(whole, roots, &apart);
    }
    if apart.len() < 2 { vec![] } else { apart }
}

/// Of a check, the parts among those `making` its outputs that feed only others of these, by
/// asynchronous edges, and take nothing by one: what feeds what is checked, shown beside it. The
/// caller's part takes what such a one gives and shows it in one run, of the one value; were both
/// one part, the edge would be a late one and the output of the value after.
fn feeding_apart(whole: &Whole, roots: &[usize], making: &[usize]) -> Vec<usize> {
    let ends = |e: &EdgeSpec| Some((roots[whole.at(&e.from)?], roots[whole.at(&e.to)?]));
    let edges: Vec<(usize, usize)> = whole.structure.edges.iter().filter(|e| e.timing.is_asynchronous()).filter_map(ends).collect();
    let feeds = |part: usize| {
        let mut to = edges.iter().filter(|e| e.0 == part).map(|e| e.1).peekable();
        to.peek().is_some() && to.all(|t| t != part && making.contains(&t))
    };
    making.iter().copied().filter(|&part| feeds(part) && edges.iter().all(|e| e.1 != part)).collect()
}

/// Whether output `name` is what a receiver says back over its edge ([`crate::asking`]): it makes
/// no part one whose outputs are asked for, and is read by the part making it alone.
fn says_back(whole: &Whole, name: &str) -> bool {
    whole.structure.back.iter().any(|(_, back)| back == name)
}

/// Whether node `n` is functions of a node running apart from its others.
fn is_apart(whole: &Whole, n: usize) -> bool {
    let id = &whole.structure.nodes[n].id;
    whole.structure.half(id).is_some_and(|h| h.of != *id)
}

/// Whether node `n` is functions of a node running apart from its others that write nothing but
/// what the node wants of its sources.
fn only_says_back(whole: &Whole, n: usize) -> bool {
    let structure = whole.structure;
    let hears = |e: &End| whole.at(e).and_then(|to| whole.component(&structure.nodes[to])).is_some_and(|c| crate::asking::hears(e, &c));
    let mut read = structure.edges.iter().filter(|e| whole.at(&e.from) == Some(n));
    is_apart(whole, n) && read.all(|e| hears(&e.to)) && structure.outputs.iter().filter(|(_, e)| whole.at(e) == Some(n)).all(|(name, _)| says_back(whole, name))
}

/// The edges observed by a name another output has, each refused. Observations are outputs of the
/// caller's part, whatever part reads their edges: one name each. One refused here is made by no
/// part, which would say so again.
fn observed_twice(structure: &BuiltStructure, errors: &mut Vec<Invalid>) -> HashSet<usize> {
    let mut unobserved = HashSet::new();
    for (k, e) in structure.edges.iter().enumerate() {
        if let Some(name) = &e.observe
            && (structure.outputs.iter().any(|(n, _)| n == name) || structure.edges[..k].iter().any(|d| d.observe.as_ref() == Some(name)))
        {
            unobserved.insert(k);
            errors.push(Invalid::new(Why::Twice, structure.edge_said(e), format!("observed as `{name}`, a name another output has")));
        }
    }
    unobserved
}

/// The asynchronous edges, but those refused: already, or here, their inputs then joining
/// `refused_inputs`.
fn asynchronous_edges(whole: &Whole, refused_inputs: &mut Vec<End>, errors: &mut Vec<Invalid>) -> Vec<AsyncEdge> {
    let structure = whole.structure;
    let mut edges = vec![];
    for (i, e) in structure.edges.iter().enumerate().filter(|(_, e)| e.timing.is_asynchronous() && !structure.refused.contains(&e.to)) {
        let (Some(from), Some(to)) = (whole.at(&e.from), whole.at(&e.to)) else {
            for end in [&e.from, &e.to] {
                if whole.at(end).is_none() {
                    errors.push(Invalid::new(Why::Unknown, end, format!("no node `{}`", end.node)));
                }
            }
            refused_inputs.push(e.to.clone());
            continue;
        };
        let (Some(fc), Some(tc)) = (whole.component(&structure.nodes[from]), whole.component(&structure.nodes[to])) else {
            continue;
        };
        let (Some(out_i), Some(inp)) = (
            fc.outputs.iter().position(|p| p.name == e.from.port),
            tc.inputs.iter().find(|p| p.name == e.to.port),
        ) else {
            for (end, ports, kind) in [
                (&e.from, &fc.outputs, "output"),
                (&e.to, &tc.inputs, "input"),
            ] {
                if !ports.iter().any(|p| p.name == end.port) {
                    let names: Vec<_> = ports.iter().map(|p| p.name).collect();
                    let why = Invalid::new(Why::Unknown, end, format!("no {kind} `{}` (it has: {})", end.port, names.join(", ")));
                    errors.push(if kind == "output" { why.read_by(format!("`{}`", structure.end_said(&e.to))) } else { why });
                }
            }
            refused_inputs.push(e.to.clone());
            continue;
        };
        let out = &fc.outputs[out_i];
        let how = fc.functions.iter().find_map(|g| {
            g.writes.iter().find_map(|w| match w {
                Write::Output { port, how } if *port == out_i => Some(*how),
                _ => None,
            })
        });
        let refused = if out.ty != inp.ty {
            Some(format!(
                "mismatched types: {} carries {}, {} takes {}",
                structure.end_said(&e.from), out.category_name(), e.to, inp.category_name()
            ))
        } else {
            crate::compile::carried_late(out, how == Some(Out::Callable)).map(|reason| format!("mismatched types: {} carries {reason}", structure.end_said(&e.from)))
        };
        match (refused.map(|r| (Why::TypeMismatch, r)), waiting(e).map_err(|r| (Why::Value, r))) {
            (Some((why, reason)), _) | (None, Err((why, reason))) => {
                errors.push(Invalid::new(why, structure.edge_said(e), reason));
                refused_inputs.push(e.to.clone());
            }
            (None, Ok(waiting)) => {
                let reads = if (inp.reads_own.is_some() || inp.hears.is_some()) && only_says_back(whole, to) { Reads::Own } else { Reads::Values };
                edges.push(AsyncEdge { edge: i, from, to, port: out.clone(), how, reads, waiting, closure: None });
            }
        }
    }
    edges
}

/// The producer parts (their `roots`): those making outputs `apart`, then in the order first
/// read each part not joined to the outputs whose asynchronous edges reach another part, then
/// each saying what it wants to a node of another part ([`crate::asking`]), as a part giving that
/// one values would be, then those of functions running apart from their node's others. The rest is the caller's part, the producer
/// of what it finishes.
fn producers(whole: &Whole, roots: &[usize], apart: Vec<usize>, edges: &[AsyncEdge]) -> Vec<usize> {
    let stated = whole.structure.outputs.iter().filter(|(name, _)| !says_back(whole, name));
    let asked_for: HashSet<usize> = stated.filter_map(|(_, e)| whole.at(e)).map(|n| roots[n]).collect();
    let mut producers = apart;
    for e in edges {
        let from = roots[e.from];
        if from != roots[e.to] && !asked_for.contains(&from) && !producers.contains(&from) {
            producers.push(from);
        }
    }
    let hearing = |end: &String| whole.structure.edges.iter().find(|e| e.from.node == *end).and_then(|e| whole.at(&e.to));
    for (end, name) in &whole.structure.back {
        let says = whole.structure.outputs.iter().find(|o| o.0 == *name).and_then(|o| whole.at(&o.1));
        let (Some(from), Some(to)) = (says.map(|n| roots[n]), hearing(end).map(|n| roots[n])) else { continue };
        if from != to && !asked_for.contains(&from) && !producers.contains(&from) {
            producers.push(from);
        }
    }
    // A function running apart from its node's others is a part however little it is read: what it
    // says back to an input node no edge reads, and what it says to a source that hears nothing
    // nobody does, for which it runs nothing. Among the caller's nodes it would stand where its
    // node does, which may have no code for it.
    for from in (0..roots.len()).filter(|&n| is_apart(whole, n)).map(|n| roots[n]) {
        if !asked_for.contains(&from) && !producers.contains(&from) {
            producers.push(from);
        }
    }
    producers
}

/// Per node, the parts holding it: its own; an input node read by ordinary edges also every
/// part reading it so, and its own only where it is not alone there (joined, a producer of
/// input nodes) or an output reads it.
fn holders(whole: &Whole, roots: &[usize], part_of: &[PartId]) -> Vec<Vec<PartId>> {
    let structure = whole.structure;
    let mut sizes: HashMap<usize, usize> = HashMap::new();
    roots.iter().for_each(|&r| *sizes.entry(r).or_default() += 1);
    let mut held_by: Vec<Vec<PartId>> = part_of.iter().map(|&k| vec![k]).collect();
    for e in structure.edges.iter().filter(|e| !e.timing.is_asynchronous()) {
        if let (Some(a), Some(b)) = (whole.at(&e.from), whole.at(&e.to))
            && !whole.joins(a, b)
        {
            held_by[a].push(part_of[b]);
        }
    }
    for (n, by) in held_by.iter_mut().enumerate().filter(|(n, by)| whole.is_input(*n) && by.len() > 1) {
        let alone = sizes[&roots[n]] == 1;
        let output = structure.outputs.iter().any(|(_, e)| whole.at(e) == Some(n));
        if alone && !output && part_of[n].is_none() {
            by.remove(0);
        }
        let mut seen = HashSet::new();
        by.retain(|k| seen.insert(*k));
    }
    held_by
}

/// Each thing `sources` hand on, one after the other.
fn each_gift(sources: &[Given]) -> Vec<&[Gift]> {
    sources.iter().flat_map(|s| s.gifts.iter().map(std::slice::from_ref)).collect()
}

/// The sources of the asynchronous edges, by the part running them.
struct Sources {
    /// Per producer.
    producers: Vec<Vec<Source>>,
    callers: Vec<Source>,
}

/// The sources of `edges`, `producers` the number of producers.
fn sources(structure: &BuiltStructure, part_of: &[PartId], producers: usize, edges: Vec<AsyncEdge>) -> Sources {
    let mut all = Sources { producers: (0..producers).map(|_| vec![]).collect(), callers: vec![] };
    for AsyncEdge { edge, from, to, port, how, reads, waiting, closure } in edges {
        let read = (port.name, reads);
        let node = arrives_as(structure, part_of, from, part_of[to]);
        let (from, to) = (part_of[from], part_of[to]);
        let of = &structure.edges[edge].from.node;
        let of_part = match from {
            Some(k) => &mut all.producers[k],
            None => &mut all.callers,
        };
        let s = of_part.iter().position(|s| s.node == node).unwrap_or_else(|| {
            of_part.push(Source { of: of.clone(), node: node.clone(), ports: vec![], outs: vec![], closures: vec![], readers: vec![] });
            of_part.len() - 1
        });
        let source = &mut of_part[s];
        if !source.ports.iter().any(|p| p.name == port.name) {
            // A value handed on whole: emitted items stay emitted, open functions open,
            // anything else is one value.
            source.outs.push(match how {
                Some(o) if o.emits() || o == Out::Callable => o,
                _ => Out::One,
            });
            source.ports.push(port);
            source.closures.push(closure);
        }
        match source.readers.iter_mut().find(|r| r.part == to) {
            // The edges share the values waiting: the smallest bound holds (`None`: none).
            Some(r) => {
                r.most = [r.most, waiting].into_iter().flatten().min();
                r.reads.push(read);
            }
            None => source.readers.push(SourceReader { part: to, most: waiting, reads: vec![read] }),
        }
    }
    all
}

/// `structure` split with the edges `lockstep` lets go made ordinary ones, their parts one.
fn collapsed(
    structure: &BuiltStructure,
    lib: &Library,
    gates: &[Gate],
    inputs: &[crate::input::Input],
    (lines, together): (&Lines, &[Together]),
    merge: Merge,
    lockstep: &[Option<Result<(), String>>],
) -> (Split, Vec<Invalid>) {
    let gone: Vec<usize> = (0..lockstep.len()).filter(|&k| lockstep[k] == Some(Ok(()))).collect();
    let mut one = structure.clone();
    for &k in &gone {
        one.edges[k].timing = Timing::default();
    }
    let (mut split, refused) = split_whole(&one, lib, gates, inputs, lines, together, merge);
    for k in gone {
        split.lockstep[k] = Some(Ok(()));
        let node = &structure.edges[k].from.node;
        let part = split.parts.iter_mut().find(|p| p.nodes.contains(node)).expect("a producer's still");
        if !part.inside.contains(node) {
            part.inside.push(node.clone());
        }
    }
    (split, refused)
}

impl Split {
    /// It, the split of a structure halved, as the split of the structure itself: every node
    /// one node again in each part holding functions of it ([`rejoined`]), and what is said of
    /// nodes and edges said of the structure's own. A part goes on being known by what it holds
    /// ([`Part::nodes`]), two parts holding functions of one node so told apart.
    fn rejoin(&mut self, halved: &Halved) {
        let one = &halved.structure;
        let original = |i: usize| if i < halved.edges { i } else { halved.copies[i - halved.edges] };
        for (k, &i) in halved.copies.iter().enumerate() {
            let copys = self.lockstep[halved.edges + k].take();
            if self.lockstep[i].is_none() {
                self.lockstep[i] = copys;
            }
        }
        self.lockstep.truncate(halved.edges);
        let fold = |ids: &mut Vec<String>| {
            let mut folded: Vec<String> = vec![];
            for id in ids.drain(..) {
                let id = one.half(&id).map_or(id, |h| h.of.clone());
                if !folded.contains(&id) {
                    folded.push(id);
                }
            }
            *ids = folded;
        };
        let comes = |arrivals: &mut Vec<Arrival>| {
            for a in arrivals {
                fold(&mut a.of.back);
                fold(&mut a.of.behind);
                fold(&mut a.of.fills);
            }
        };
        let gives = |sources: &mut Vec<Given>| {
            for s in sources {
                if let Some(half) = one.half(&s.of) {
                    s.of = half.of.clone();
                }
            }
        };
        rejoined(&mut self.callers, &mut self.edges, one, &original);
        comes(&mut self.arrivals);
        if let Some(g) = &mut self.gives {
            gives(&mut g.sources);
        }
        for part in &mut self.parts {
            rejoined(&mut part.structure, &mut part.edges, one, &original);
            comes(&mut part.arrivals);
            gives(&mut part.sources);
            fold(&mut part.inside);
        }
    }

    /// The structure of `part` and what arrives there.
    fn part(&mut self, part: PartId) -> (&mut BuiltStructure, &mut Vec<Arrival>) {
        match part {
            Some(k) => {
                let part = &mut self.parts[k];
                (&mut part.structure, &mut part.arrivals)
            }
            None => (&mut self.callers, &mut self.arrivals),
        }
    }

    /// `arrival` made in the part `to` reading it: its node, and its queue, where `most` values may
    /// wait, reported under `shown`.
    fn arrive(&mut self, to: PartId, mut arrival: Arrival, most: Option<u64>, (shown, of): (String, String), by: (ReadBy, Vec<Reads>)) {
        // Gates are their edge, no reader of it: they hand each value on once.
        let drawn = matches!(by.0, ReadBy::Edge { to_gates: false });
        let queue = Queue::new(&arrival.ports, &arrival.opened, most, (shown, of), by);
        arrival.reads = queue.reads();
        // A whole state read as a value is held between arrivals; what is only heard is not.
        arrival.holds |= drawn && arrival.reads == Reads::Values;
        self.queues.push((arrival.shared.clone(), (arrival.node.clone(), arrival.reader.clone()), queue));
        let (structure, arrivals) = self.part(to);
        structure.nodes.push(NodeSpec::system(arrival.node.clone(), Places::default()));
        arrivals.push(arrival);
    }

    /// The `sources` of `part`, whose line is `shared`: outputs of its program, arriving in every
    /// part reading them.
    fn add_sources(&mut self, whole: &Whole, part_of: &[PartId], part: PartId, shared: &Arc<Shared>, sources: Vec<Source>) {
        // A producer part made only of gates (the part of an asynchronous gated edge's gates).
        let gates_only = |k: usize| (0..part_of.len()).filter(|&n| part_of[n] == Some(k)).all(|n| whole.is_on_edge(n));
        for Source { of, node, ports, outs, closures, readers } in sources {
            for (p, _) in ports.iter().zip(&closures).filter(|(_, c)| c.is_none()) {
                let end = End { node: of.clone(), port: p.name.into() };
                self.part(part).0.outputs.push((output_name(part, &node, p.name), end));
            }
            if node != of {
                self.named.push((node.clone(), of.clone()));
            }
            let gated = whole.structure.gated.iter().find(|(gate, _)| *gate == of);
            // What a far machine's run gives is said as its nodes there give it.
            let far = whole.gates.iter().find(|g| g.node == of).and_then(|g| g.far());
            let shown = far.map(|run| run.makers(&ports));
            let shown = shown.as_ref().unwrap_or_else(|| gated.map_or(&of, |(_, through)| &through.source.node));
            for SourceReader { part: reader, most, reads } in readers {
                // Read by any edge as a value, it is.
                let how = |p: &Port| [Reads::Values, Reads::Own].into_iter().find(|&how| reads.contains(&(p.name, how))).unwrap_or(Reads::Not);
                let reads = ports.iter().map(how).collect();
                let arrival = Arrival {
                    node: node.clone(),
                    ports: ports.clone(),
                    outs: outs.clone(),
                    opened: closures.clone(),
                    shared: shared.clone(),
                    reader: reader.map(|k| self.parts[k].nodes.clone()),
                    observed: None,
                    holds: false,
                    reads: Reads::Values,
                    of: ComesFrom::default(),
                };
                let by = ReadBy::Edge { to_gates: reader.is_some_and(gates_only) };
                self.arrive(reader, arrival, most, (shown.clone(), of.clone()), (by, reads));
            }
        }
    }

    /// The edges of the structure split, each in the part of its source, an asynchronous one in the
    /// part reading it, as an ordinary one from an input node; but for the observations of those
    /// `unobserved`.
    fn add_edges(&mut self, whole: &Whole, part_of: &[PartId], unobserved: &HashSet<usize>, arrives: &dyn Fn(usize) -> bool, errors: &mut Vec<Invalid>) {
        for (i, e) in whole.structure.edges.iter().enumerate() {
            let e = EdgeSpec { observe: e.observe.clone().filter(|_| !unobserved.contains(&i)), ..e.clone() };
            let from_input = whole.at(&e.from).is_some_and(|a| whole.at(&e.to).is_some_and(|b| !whole.joins(a, b)));
            let end = if e.timing.is_asynchronous() || from_input { &e.to } else { &e.from };
            // What arrives from another part is read of the node standing for it there.
            let mut placed = e.clone();
            if let (true, Some(a), Some(b)) = (arrives(i), whole.at(&e.from), whole.at(&e.to)) {
                placed.from.node = arrives_as(whole.structure, part_of, a, part_of[b]);
            }
            let Some(k) = whole.at(end).and_then(|n| part_of[n]) else {
                self.callers.edges.push(placed);
                self.edges.push(i);
                continue;
            };
            if let Some(name) = &e.observe
                && let Err(reason) = self.observe(whole, arrives, k, &e.from, name)
            {
                errors.push(Invalid::new(Why::TypeMismatch, whole.structure.edge_said(&e), reason));
            }
            self.parts[k].structure.edges.push(placed);
            self.parts[k].edges.push(i);
        }
    }

    /// An edge from `from` that producer `k` reads, observed as `name`: the producer's program
    /// observes it, and each value it finished reaches the caller's part as an asynchronous
    /// edge's does, through a node standing for the observation (`observed NAME`), read by an
    /// output of that name; open functions as the state words of the nodes they are made over,
    /// made again in the caller's part, whose handle the observation hands out. Or why they
    /// cannot cross; what else is wrong is refused by the producer's program.
    fn observe(&mut self, whole: &Whole, arrives: &dyn Fn(usize) -> bool, k: usize, from: &End, name: &str) -> Result<(), String> {
        let Some(c) = whole.at(from).and_then(|n| whole.component(&whole.structure.nodes[n])) else { return Ok(()) };
        let Some(o) = c.outputs.iter().position(|p| p.name == from.port) else { return Ok(()) };
        let port = c.outputs[o].clone();
        let (gift, out, opened) = if c.functions.iter().any(|f| f.writes.contains(&Write::Output { port: o, how: Out::Callable })) {
            let over = closure_of(whole, arrives, from)?;
            (over.gift(), Out::Callable, Some(over))
        } else if port.stored.is_some() {
            (Gift::Stored(name.into()), Out::One, None)
        } else {
            return Ok(());
        };
        let node = format!("observed {name}");
        if out == Out::One {
            self.callers.outputs.push((name.into(), End { node: node.clone(), port: port.name.into() }));
        }
        self.give_caller(k, (gift, from), Arrival {
            node,
            ports: vec![port],
            outs: vec![out],
            opened: vec![opened],
            shared: self.parts[k].shared.clone(),
            reader: None,
            observed: Some(name.into()),
            holds: out == Out::One,
            reads: Reads::Values,
            of: ComesFrom::default(),
        }, (ReadBy::Observation, Reads::Values));
        Ok(())
    }

    /// The outputs producers make: each one's program makes it, and each value it finished
    /// reaches the caller's part as an asynchronous edge's does, through a node standing for the
    /// output (`output NAME`) that the caller's output of that name reads, holding the last value
    /// that arrived in a run in which none did.
    fn add_outputs(&mut self, whole: &Whole, part_of: &[PartId]) {
        for (name, end) in std::mem::take(&mut self.callers.outputs) {
            let Some((n, k)) = whole.at(&end).and_then(|n| Some((n, part_of[n]?))) else {
                self.callers.outputs.push((name, end));
                continue;
            };
            self.parts[k].structure.outputs.push((name.clone(), end.clone()));
            // What is said back stands where it is asked: the part saying it reads it.
            if says_back(whole, &name) {
                let said = whole.structure.back.iter().filter(|b| b.1 == name).cloned();
                self.parts[k].structure.back.extend(said);
                continue;
            }
            let made = whole.component(&whole.structure.nodes[n]).and_then(|c| c.outputs.into_iter().find(|p| p.name == end.port));
            // Refused by the producer's program, which makes it.
            let Some(port) = made.filter(|p| p.stored.is_some()) else { continue };
            let node = format!("output {name}");
            self.callers.outputs.push((name.clone(), End { node: node.clone(), port: port.name.into() }));
            self.give_caller(k, (Gift::Stored(name), &end), Arrival {
                node,
                ports: vec![port],
                outs: vec![Out::One],
                opened: vec![None],
                shared: self.parts[k].shared.clone(),
                reader: None,
                observed: None,
                holds: true,
                reads: Reads::Values,
                of: ComesFrom::default(),
            }, (ReadBy::Output, Reads::Values));
        }
        let made = |name: &String| self.callers.outputs.iter().any(|o| o.0 == *name);
        self.callers.back.retain(|b| made(&b.1));
    }

    /// `gift` of producer `k`, of its output `from`, reaches the caller's part as `arrival`, one
    /// value waiting at most, reported under the node making it.
    fn give_caller(&mut self, k: usize, (gift, from): (Gift, &End), arrival: Arrival, (by, reads): (ReadBy, Reads)) {
        self.parts[k].sources.push(Given { node: arrival.node.clone(), of: from.node.clone(), gifts: vec![gift], readers: vec![None], made: vec![true], made_of: vec![], round: 0 });
        let shown = from.node.clone();
        self.arrive(None, arrival, Some(1), (shown.clone(), shown), (by, vec![reads]));
    }

    /// Says of everything arriving what it is made of through the whole structure
    /// ([`ComesFrom`]), and of every source which of what arrives in its part.
    fn follow(&mut self, whole: &Whole, lib: &Library, inputs: &[crate::input::Input]) {
        let nodes = &whole.structure.nodes;
        // Per node, those it reads; and those its functions read where it holds no state.
        let (mut before, mut handed) = (vec![vec![]; nodes.len()], vec![vec![]; nodes.len()]);
        let components: Vec<_> = nodes.iter().map(|n| whole.component(n)).collect();
        for e in &whole.structure.edges {
            let (Some(a), Some(b)) = (whole.at(&e.from), whole.at(&e.to)) else { continue };
            // What is asked of a node is nothing its values are made of ([`crate::asking`]).
            if components[b].as_ref().is_some_and(|c| crate::asking::hears(&e.to, c)) {
                continue;
            }
            before[b].push(a);
            let Some(c) = &components[b] else { continue };
            let states = |f: &crate::FnDecl| f.writes.contains(&Write::State) || f.reads.contains(&Read::State);
            let reads = |f: &crate::FnDecl| f.reads.iter().any(|r| matches!(r, Read::Input { input, .. } if c.inputs[*input].name == e.to.port));
            if !c.functions.iter().any(states) && c.functions.iter().any(reads) {
                handed[b].push(a);
            }
        }
        // What node `n` is made of, by what each node reads.
        let behind = |n: usize, reads: &[Vec<usize>]| -> Vec<usize> {
            let (mut seen, mut i) = (vec![n], 0);
            while i < seen.len() {
                for &a in &reads[seen[i]] {
                    if !seen.contains(&a) {
                        seen.push(a);
                    }
                }
                i += 1;
            }
            seen
        };
        // The changes made of none, and of no input node, by a node holding no state: a part that stands
        // gives them again, and what they are made of is not asked. By node, the parts making them.
        let changing = |m: usize| components[m].as_ref().is_some_and(|c| whole.keeps_nothing(m) && c.outputs.iter().any(|p| p.changes.is_some()));
        let mut of_changes = vec![false; nodes.len()];
        for e in &whole.structure.edges {
            if let (Some(a), Some(b)) = (whole.at(&e.from), whole.at(&e.to)) {
                of_changes[b] |= components[a].as_ref().is_some_and(|c| c.outputs.iter().any(|p| p.name == e.from.port && p.changes.is_some()));
            }
        }
        let stand: Vec<bool> = self.parts.iter().map(|p| p.runs(lib, whole.gates, inputs) == Runs::OnNews).collect();
        let constant: Vec<Vec<Arc<Shared>>> = (0..nodes.len()).map(|m| {
            if whole.is_input(m) || whole.is_on_edge(m) || of_changes[m] || !changing(m) || behind(m, &handed).iter().any(|&b| whole.is_input(b)) {
                return vec![];
            }
            let held = self.parts.iter().zip(&stand).filter(|(p, stands)| **stands && p.nodes.contains(&nodes[m].id));
            held.map(|(p, _)| p.shared.clone()).collect()
        }).collect();
        constant.iter().zip(&mut handed).filter(|(by, _)| !by.is_empty()).for_each(|(_, h)| h.clear());
        // Per queue values wait in, the node they are of, the nodes that node hands on, and those of
        // the part reading it (none: the caller's).
        let named = std::mem::take(&mut self.named);
        let node_of = |name: &str| whole.node(name).or_else(|| named.iter().find(|(n, _)| n == name).and_then(|(_, of)| whole.node(of)));
        let all = self.parts.iter().flat_map(|p| &p.arrivals).chain(&self.arrivals);
        let mut waits: Vec<(usize, Vec<usize>, Reader, Feed)> = all.filter_map(|a| {
            let n = node_of(&a.node)?;
            Some((n, behind(n, &handed), a.reader.clone(), Feed(a.shared.clone(), vec![(a.node.clone(), a.reader.clone())])))
        }).collect();
        // What another's values are made of is made of less.
        waits.sort_by_key(|w| w.1.len());
        let given: Vec<Vec<String>> = self.parts.iter().map(|p| p.sources.iter().map(|s| s.of.clone()).collect()).collect();
        let of_callers = self.gives.iter().flat_map(|g| &g.sources).map(|s| s.of.clone()).collect();
        let arrivals = self.parts.iter_mut().zip(given).map(|(p, given)| (&mut p.arrivals, given));
        for (arrivals, given) in arrivals.chain([(&mut self.arrivals, of_callers)]) {
            for a in arrivals {
                let Some(n) = node_of(&a.node) else { continue };
                let all: Vec<String> = behind(n, &before).into_iter().map(|m| nodes[m].id.clone()).collect();
                let back = given.iter().filter(|s| all.contains(s)).cloned().collect();
                let handed_by = behind(n, &handed);
                let same = |m: usize| components[m].as_ref().is_some_and(crate::Component::always_the_same);
                let again = handed_by.iter().all(|&m| whole.is_input(m) || !handed[m].is_empty() || same(m) || !constant[m].is_empty());
                let (mut way, mut constants) = (vec![], vec![]);
                {
                    let on_the_way = |reader: &Reader| reader.as_ref().is_none_or(|r| handed_by.iter().any(|&m| r.contains(&nodes[m].id)));
                    let of = waits.iter().filter(|(m, _, reader, _)| if *m == n { *reader == a.reader } else { handed_by.contains(m) && on_the_way(reader) });
                    for (_, made_of, _, feed) in of {
                        if made_of.iter().any(|&m| constant[m].iter().any(|by| Arc::ptr_eq(by, &feed.0))) {
                            constants.push(feed.clone());
                        }
                        way.extend(again.then(|| feed.clone()));
                    }
                }
                let fills = handed_by.into_iter().filter(|&m| whole.is_input(m)).map(|m| nodes[m].id.clone()).collect();
                a.of = ComesFrom { back, behind: all, fills, again, way, constants };
            }
        }
        // Per node giving a section something, what it is made of.
        let sources = self.parts.iter().flat_map(|p| &p.sources).chain(self.gives.iter().flat_map(|g| &g.sources));
        let made_of: HashMap<usize, Vec<usize>> = sources.filter_map(|s| whole.node(&s.of)).map(|n| (n, behind(n, &before))).collect();
        let callers = (&self.callers.nodes, &self.arrivals, self.gives.iter_mut().flat_map(|g| &mut g.sources).collect::<Vec<_>>());
        let parts = self.parts.iter_mut().map(|p| (&p.structure.nodes, &p.arrivals, p.sources.iter_mut().collect::<Vec<_>>()));
        for (held, arrivals, sources) in parts.chain([callers]) {
            let here = |m: usize| held.iter().any(|h| h.id == nodes[m].id) && !arrivals.iter().any(|a| a.node == nodes[m].id);
            // Followed no further than what arrives in the part.
            let within: Vec<Vec<usize>> = (0..nodes.len()).map(|m| if here(m) { before[m].clone() } else { vec![] }).collect();
            for s in sources {
                let Some(n) = whole.node(&s.of) else { continue };
                let read: HashSet<usize> = before[n].iter().flat_map(|&m| behind(m, &within)).collect();
                let comes_back = |m: usize| made_of.get(&m).is_some_and(|of| of.contains(&n));
                let arriving = arrivals.iter().filter_map(|a| Some((a, node_of(&a.node)?))).filter(|(_, m)| read.contains(m));
                s.made_of = arriving.map(|(a, m)| (a.node.clone(), comes_back(m))).collect();
                s.round = made_of[&n].iter().filter(|&&m| m != n && comes_back(m)).count() as u32;
            }
        }
    }

    /// Makes every queue of the lines not there yet (on a running program's lines, those
    /// there go on as they are, read as they are here).
    pub(crate) fn install(&self) {
        self.install_on(|_| true);
    }

    /// [`Split::install`] on the lines `of` alone.
    fn install_on(&self, of: impl Fn(&Arc<Shared>) -> bool) {
        for (shared, key, queue) in self.queues.iter().filter(|(shared, ..)| of(shared)) {
            shared.lock().queues.entry(key.clone()).and_modify(|q| q.read_as(queue)).or_insert_with(|| queue.clone());
        }
    }

    /// Removes from the lines every queue this split has not (an observation no longer made).
    pub(crate) fn prune(&self) {
        let mut done: Vec<&Arc<Shared>> = vec![];
        for (shared, ..) in &self.queues {
            if done.iter().any(|d| Arc::ptr_eq(d, shared)) {
                continue;
            }
            done.push(shared);
            let keys: HashSet<&(String, Reader)> = self.queues.iter().filter(|(s, ..)| Arc::ptr_eq(s, shared)).map(|(_, k, _)| k).collect();
            shared.lock().queues.retain(|k, _| keys.contains(k));
        }
    }

    /// Each of `producers` (a running program's) compiled anew from the part here that goes on from
    /// it ([`Lines::goes_on`]), where its program is not what that makes ([`Producer::remake`]),
    /// taking over what it runs; every one gives what it finishes to the parts reading it here;
    /// values waiting that are made of something else than the edges now carry are dropped.
    /// The producers wait until what is returned is ended ([`TakenOver::end`]). Each is compiled
    /// anew and made ready first: nothing changed where one of them cannot be, or failed until
    /// then; then all take over, the queues not there yet made (those of a part to be started before
    /// it is: its start may give them their first value). Where the structure falls into other
    /// parts than before (a feature's node joining two; an observed edge of a type of members
    /// holding every member, each its own edge joining its source to the reader), a part going on
    /// from no producer is started, and a producer whose part is gone stops. Every node goes on
    /// from the section it was of, whichever part has it now, the caller's too
    /// ([`Program::brings`]), and what waited goes to the parts its readers are of
    /// ([`super::sections`]). With it, the input nodes whose readers' state started over
    /// ([`crate::Program::restarted`]). `old`: the program of the caller's part that ran, `new` the
    /// one taking over from it, once the producers did, and the number of the switch: what is made
    /// otherwise is made since it ([`crate::compile::Since`]).
    pub(crate) fn remake(
        &mut self,
        producers: &mut Vec<Producer>,
        lib: &Library,
        gates: &[Gate],
        inputs: &[crate::input::Input],
        (old, new, switch): (&mut Program, &mut Program, u64),
    ) -> Result<TakenOver, Vec<Invalid>> {
        let paused = Paused::new(producers);
        let other = |(shared, key, queue): &&(Arc<Shared>, (String, Reader), Queue)| shared.lock().queues.get(key).is_some_and(|q| q.carries != queue.carries);
        let changed: Vec<_> = self.queues.iter().filter(other).cloned().collect();
        // By the source alone: a part reading it now may be another than any before.
        let source_changed = |(shared, (node, _), queue): &&(Arc<Shared>, (String, Reader), Queue)| {
            shared.lock().queues.iter().any(|((n, _), q)| n == node && q.carries != queue.carries)
        };
        let sources_changed: Vec<_> = self.queues.iter().filter(source_changed).map(|(s, (node, _), _)| (s.clone(), node.clone())).collect();
        let (mut remade, mut gone) = (vec![], vec![]);
        for (k, p) in producers.iter_mut().enumerate() {
            let Some(at) = self.parts.iter().position(|part| Arc::ptr_eq(&part.shared, &p.shared)) else {
                gone.push(k);
                continue;
            };
            let sources = sources_changed.iter().filter(|(s, _)| Arc::ptr_eq(s, &p.shared)).map(|(_, node)| node.clone()).collect();
            let engines = self.parts[at].checked.as_ref().map(|c| c.engines.clone());
            let made = p.remake(self.parts.swap_remove(at), lib, gates, inputs, sources)?;
            if made.anew.is_some() {
                p.engines = engines.expect("checked in the gathering");
            }
            remade.push((k, made));
        }
        // The parts going on from no producer, started (they wait for a part reading them to run).
        let mut started = vec![];
        for part in std::mem::take(&mut self.parts) {
            // On its own line, which nothing running has: refused, it goes with the part.
            self.install_on(|line| Arc::ptr_eq(line, &part.shared));
            started.push(start(part, lib, gates, inputs)?);
        }
        let is_input = |node: &str| inputs.iter().any(|i| i.node == node);
        let mut sections = Sections::new(producers, (old, new), (remade, started), is_input);
        let ready = sections.ready()?;
        let mut after = sections.hand_on(&self.queues, self.callers_line.as_ref());
        self.install();
        let (mut brought, callers) = sections.bring(ready, &mut after, switch);
        let (remade, started) = (sections.remade, sections.started);
        let mut taken = TakenOver {
            _paused: paused,
            restarted: vec![],
            made: HashSet::new(),
            parts: vec![],
            started: started.iter().map(|p| p.shared.clone()).collect(),
            given: vec![],
            callers: Some((callers, brought.pop().expect("the caller's, last"))),
            after: after.pop().expect("the caller's, last"),
        };
        let mut each = brought.into_iter().zip(after);
        for ((k, mut made), (brought, after)) in remade.into_iter().zip(each.by_ref()) {
            let p = &mut producers[k];
            let anew = made.anew.as_mut().map(|a| a.brought = brought).is_some();
            taken.given.push((p.shared.clone(), made.nodes.difference(&p.nodes).cloned().collect()));
            taken.restarted.extend(p.take_over(made, switch));
            if anew {
                taken.settled(p, |program| after.settle(program), switch);
            }
        }
        for (p, (brought, after)) in started.iter().zip(each) {
            taken.settled(p, |program| {
                program.begins(&brought, switch);
                after.settle(program);
            }, switch);
        }
        for k in gone.into_iter().rev() {
            taken.restarted.extend(producers.remove(k).take_restarted());
        }
        producers.extend(started);
        for (shared, key, queue) in changed {
            let mut line = shared.lock();
            let now = line.queues.get_mut(&key).expect("there");
            (now.carries, now.held) = (queue.carries, None);
            now.clear();
        }
        for p in producers {
            p.hold(inputs, &self.asking);
        }
        Ok(taken)
    }

    /// Every part checked, no code made: each laid out ([`Program::laid`]), then, what is read of
    /// each known ([`demanded`]), its devices opened and it checked. What makes a producer's part is
    /// kept in it; with every refusal of theirs, and of the caller's nodes, what makes the caller's
    /// part or its refusals. A part a running producer of `producers` runs is checked on its engines,
    /// which its program compiled anew runs on; the caller's on `engines`, run by `scheduler`,
    /// computing `asked`. An API on a device is one engine for them all.
    pub(crate) fn checked(
        &mut self,
        lib: &Library,
        options: Options,
        requests: &Arc<crate::of_system::Requests>,
        (gates, inputs): (&[Gate], &[crate::input::Input]),
        producers: &[(Arc<BTreeSet<String>>, Vec<Engine>)],
        (scheduler, engines, asked): (&Arc<Scheduler>, &[Engine], Option<&[String]>),
    ) -> (Vec<Invalid>, Result<Checked, Vec<Invalid>>) {
        let mut refused = vec![];
        // Those that run first: what is new here shares them.
        let all = RefCell::new(engines.iter().chain(producers.iter().flat_map(|p| &p.1)).cloned().collect::<Vec<_>>());
        let mut laid = vec![];
        for part in &self.parts {
            let reuse = producers.iter().find(|p| Some(&p.0) == part.of.as_ref()).map_or(&[][..], |p| &p.1[..]);
            let given = (&part.arrivals[..], gates, inputs);
            let (planned, wrong) = plan_nodes(&part.structure, lib, given);
            let gifts = each_gift(&part.sources);
            laid.push((Program::laid(&part.structure, lib, options, given, (reuse, &all), &planned, (&part.shared.scheduler, requests, gifts, None)), wrong));
        }
        let given = (&self.arrivals[..], gates, inputs);
        let (planned, wrong) = plan_nodes(&self.callers, lib, given);
        let sources = self.gives.as_ref().map_or(&[][..], |g| &g.sources[..]);
        let gifts = each_gift(sources);
        laid.push((Program::laid(&self.callers, lib, options, given, (engines, &all), &planned, (scheduler, requests, gifts, Some(asked))), wrong));
        let parts = self.parts.iter().map(|p| (&p.arrivals[..], Some(&p.shared), &p.sources[..], only_inputs(&p.structure, inputs)));
        let parts = parts.chain([(&self.arrivals[..], self.gives.as_ref().map(|g| &g.shared), sources, false)]);
        let demands = demanded(&parts.zip(&laid).map(|(p, l)| (p, &l.0)).collect::<Vec<_>>());
        let mut checked = vec![];
        for ((laid, wrong), demand) in laid.into_iter().zip(&demands) {
            refused.extend(wrong);
            checked.push((laid.check)(demand));
        }
        let callers = checked.pop().expect("the caller's part, last");
        let makes = |sources: &mut [Given], demand: &Demand| {
            let mut made = demand.made.iter();
            sources.iter_mut().for_each(|s| s.made = made.by_ref().take(s.gifts.len()).copied().collect());
        };
        self.gives.iter_mut().for_each(|g| makes(&mut g.sources, demands.last().expect("the caller's")));
        for ((part, checked), demand) in self.parts.iter_mut().zip(checked).zip(&demands) {
            makes(&mut part.sources, demand);
            part.idle = demand.idle;
            match checked {
                Ok(checked) => part.checked = Some(checked),
                Err(e) => refused.extend(e),
            }
        }
        (refused, callers)
    }

    /// The part of the running program node `node`, a run of a far machine, was of, asking that
    /// machine: a producer's, or the caller's. The run goes on from there, whatever part it is of.
    pub(crate) fn asker(&self, node: &str) -> crate::far::Asker {
        self.ran.iter().find(|nodes| nodes.contains(node)).cloned()
    }

    /// Compiles every producer's program and hands it to the scheduler; every problem any of
    /// them found if one did not compile.
    pub(crate) fn start(
        self,
        lib: &Library,
        gates: &[Gate],
        inputs: &[crate::input::Input],
    ) -> Result<Vec<Producer>, Vec<Invalid>> {
        self.install();
        let mut producers = vec![];
        let mut errors = vec![];
        for part in self.parts {
            match start(part, lib, gates, inputs) {
                Ok(p) => producers.push(p),
                Err(e) => errors.extend(e),
            }
        }
        if errors.is_empty() {
            Ok(producers)
        } else {
            Err(errors)
        }
    }
}
