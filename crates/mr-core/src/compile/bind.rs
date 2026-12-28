//! The edges of the pipeline bound: ports by name, inputs to slots, who writes a slot.

use std::collections::{HashMap, HashSet};

use crate::{Port, asynchronous::Arrival, pipeline::{EdgeSpec, End, BuiltPipeline, Timing}, model::{Access, Need, Out, Read, Write}};
use super::{
    NodeInstance,
    arrived::Arriving,
    failure::{Invalid, Why},
    late::{LATE, Late, LateOf, carried_late},
    node_instances::Making,
    rounds::Iterated,
};

/// The edges of a pipeline, bound.
#[derive(Default)]
pub(super) struct Edges {
    /// Those marked `iterated`, bound apart from the rest.
    pub(super) iterated: Vec<Iterated>,
    /// Those marked `late`, their inputs bound to [`LATE`] until their own slots and node instances
    /// are made.
    pub(super) late: Late,
    /// Per edge of the pipeline, the input it binds (node instance, input), once bound.
    pub(super) ends: Vec<Option<(usize, usize)>>,
    /// The inputs (node instance, input) of edges refused, or from what is: what they are bound to
    /// is refused already, so nothing more is said of it, unbound or not.
    refused: HashSet<(usize, usize)>,
    /// The node instances an input of which is not bound as the pipeline says or as they need: what
    /// they do is not known.
    pub(super) unsure: HashSet<usize>,
}

/// Binds the edges of `pipeline`, and checks that every node instance has the inputs it needs.
pub(super) fn bind_edges(m: &mut Making, pipeline: &BuiltPipeline, arrivals: &[Arrival], errors: &mut Vec<Invalid>) -> Edges {
    let refused = pipeline.refused.iter().filter_map(|e| find(&m.instances, e, false).ok()).collect();
    let mut edges = Edges { refused, ..Edges::default() };
    for edge in &pipeline.edges {
        let end = bind_edge(m, pipeline, edge, arrivals, &mut edges, errors);
        edges.ends.push(end);
    }
    edges.late.done = vec![false; edges.late.open.len()];
    // What an iterated edge feeds holds what the input it starts as holds until the first round
    // ends: bound to that one's slot, it is read, written before and kept as that one is.
    for it in &edges.iterated {
        let (n, i) = it.input;
        let start = edges.ends.iter().position(|e| *e == Some((n, it.start)));
        let first = start.and_then(|k| find(&m.instances, &pipeline.edges[k].from, true).ok());
        let open = first.map(|(from, port)| open_function(&m.instances[from], port).is_some());
        let instance = &mut m.instances[n];
        if let Some(refused) = open.and_then(|open| other_kind(instance, i, open)) {
            errors.push(refused);
            edges.refused.insert(it.input);
            continue;
        }
        instance.bound[i] = instance.bound[it.start];
        if instance.bound[i].is_some() || edges.refused.contains(&it.input) {
            continue;
        }
        if !edges.refused.contains(&(n, it.start)) {
            let [fed, start] = [i, it.start].map(|i| format!("`{}.{}`", instance.id, instance.decl.inputs[i].name));
            errors.push(Invalid::new(
                Why::MissingInput,
                &it.at,
                format!("{fed} is fed back, and {start}, which it starts as, is not connected: the rounds have nothing to begin with"),
            ));
        }
        edges.refused.insert(it.input);
    }
    for (n, instance) in m.instances.iter().enumerate() {
        let missing = missing_inputs(instance, |i| edges.refused.contains(&(n, i)));
        if !missing.is_empty() {
            edges.unsure.insert(n);
        }
        errors.extend(missing);
    }
    edges.unsure.extend(edges.refused.iter().map(|r| r.0));
    // What an input refused is fed from round to round is not known either.
    let Edges { iterated, refused, .. } = &mut edges;
    iterated.retain(|it| !refused.contains(&it.input));
    edges
}

/// Why input `input` of `instance` cannot be bound to open functions (`open`) or to a stored value:
/// a function of it reads the other kind. Asked of every edge before any is followed, so that what
/// is made of the calls behind an input (node instances made again as a run ended, past a gate, as
/// they arrived) finds open functions at each.
fn other_kind(instance: &NodeInstance, input: usize, open: bool) -> Option<Invalid> {
    let other = |r: &Read| matches!(*r, Read::Input { input: i, how } if i == input && (how == Access::Calls) != open);
    instance.decl.functions.iter().any(|f| f.reads.iter().any(other)).then(|| {
        let at = format!("{}.{}", instance.id, instance.decl.inputs[input].name);
        Invalid::new(Why::TypeMismatch, &at, match open {
            true => "is read as stored, and what is bound to it is open: bind it to an output that is a stored value",
            false => "is called, and what is bound to it is stored, not open: bind it to an output that gives open functions",
        })
    })
}

/// Binds `edge`; returns the input it binds (node instance, input), if it does.
fn bind_edge(
    m: &mut Making,
    pipeline: &BuiltPipeline,
    edge: &EdgeSpec,
    arrivals: &[Arrival],
    edges: &mut Edges,
    errors: &mut Vec<Invalid>,
) -> Option<(usize, usize)> {
    let at = pipeline.edge_said(edge);
    for (name, _) in edge.timing.knobs() {
        if !edge.timing.declared_knobs().iter().any(|k| k.name == name) {
            errors.push(Invalid::new(Why::Unknown, &at, edge.timing.no_knob(name)));
        }
    }
    let from = find(&m.instances, &edge.from, true).map_err(|why| why.read_by(format!("`{}`", pipeline.end_said(&edge.to))));
    let (from, to) = (from, find(&m.instances, &edge.to, false));
    if pipeline.refused.contains(&edge.to) || [&edge.from, &edge.to].iter().any(|e| m.unmade.contains(&e.instance)) {
        edges.refused.extend(to);
        return None;
    }
    let (from, to) = match (from, to) {
        (Ok(f), Ok(t)) => (f, t),
        (f, t) => {
            edges.refused.extend(&t);
            errors.extend([f.err(), t.err()].into_iter().flatten());
            return None;
        }
    };
    let (out, inp) = (&m.instances[from.0].decl.outputs[from.1], &m.instances[to.0].decl.inputs[to.1]);
    let slot = m.instances[from.0].slots[from.1];
    if let Some(output) = inp.kept_as {
        errors.push(Invalid::new(Why::Twice, &at, format!(
            "`{}` is given back what `{}.{output}` was kept as on disk, by the system alone: leave it unconnected",
            edge.to, edge.to.instance
        )));
        edges.refused.insert(to);
        return None;
    }
    if out.ty != inp.ty {
        let (carries, takes) = (out.category_name(), inp.category_name());
        let why = crate::split::whole_or_piece(out, inp).unwrap_or_default();
        errors.push(Invalid::new(Why::TypeMismatch, &at, format!("mismatched types: {} carries {carries}, {} takes {takes}{why}", pipeline.end_said(&edge.from), edge.to)));
        edges.refused.insert(to);
        return None;
    }
    let open = open_function(&m.instances[from.0], from.1).is_some();
    if edge.timing != Timing::Iterated
        && let Some(refused) = other_kind(&m.instances[to.0], to.1, open)
    {
        errors.push(refused);
        edges.refused.insert(to);
        return None;
    }
    if let Some(k) = edges.ends.iter().position(|e| *e == Some(to)) {
        let port = &edge.to.port;
        errors.push(Invalid::new(Why::Twice, &at, format!(
            "`{}` takes one edge and `{}` binds it already; several edges enter a node instance only as members of a list input (`{port}.0`, `{port}.1`) where its type declares one",
            edge.to,
            pipeline.edge_said(&pipeline.edges[k])
        )));
        edges.refused.insert(to);
        return None;
    }
    if edge.timing == Timing::Iterated {
        let inputs = &m.instances[to.0].decl.inputs;
        let Some(start) = inp.starts_as.and_then(|s| inputs.iter().position(|p| p.name == s && p.ty == inp.ty)) else {
            errors.push(Invalid::new(Why::TypeMismatch, &at, format!("`{}` is fed back by an iterated edge and its type states no input it starts as", edge.to)));
            edges.refused.insert(to);
            return None;
        };
        edges.iterated.push(Iterated { at, from: pipeline.end_said(&edge.from), input: to, start, slot });
        return Some(to);
    }
    let bound = if edge.timing == Timing::Late || (edge.timing.is_asynchronous() && !arrivals.iter().any(|a| a.instance == edge.from.instance)) {
        // Bound once every edge is: an open value to the node instance of the source's state as it
        // ended the run before, a stored one to a slot of its own.
        if let Some(reason) = carried_late(out, open) {
            errors.push(Invalid::new(Why::TypeMismatch, &at, format!("mismatched types: {} carries {reason}", pipeline.end_said(&edge.from))));
            edges.refused.insert(to);
            return None;
        }
        if open {
            edges.late.open.push((to, from));
        } else {
            edges.late.stored.push((to, LateOf::Slot(slot)));
        }
        LATE
    } else {
        slot
    };
    m.instances[to.0].bound[to.1] = Some(bound);
    Some(to)
}

/// The slots of a pipeline, its node instances' outputs' first.
pub(super) struct Slots {
    /// Slots of edges marked `late`, after every output's, each with its source's slot (an
    /// output's, or another late input's once that has its own).
    pub(super) late: HashMap<usize, usize>,
    /// The slots fed inputs have of their own, each with that of its first value.
    pub(super) copies: HashMap<usize, usize>,
    /// Per slot, its port.
    pub(super) ports: Vec<Port>,
    /// Per slot, the (node instance, function) writing it.
    pub(super) writer: HashMap<usize, (usize, usize)>,
}

/// Gives the late inputs `stored` and the fed inputs that need one slots of their own.
pub(super) fn slots(m: &mut Making, stored: &[((usize, usize), LateOf)], iterated: &[Iterated]) -> Slots {
    let late = late_slots(m, stored, iterated);
    let mut ports: Vec<Port> = m.instances.iter().flat_map(|n| n.decl.outputs.iter().cloned()).collect();
    let mut writer = writers(&m.instances);
    let mut lates: Vec<(usize, usize)> = late.iter().map(|(&l, &s)| (l, s)).collect();
    lates.sort();
    for &(l, source) in &lates {
        ports.push(ports[source].clone());
        writer.insert(l, writer[&source]);
    }
    // A fed input whose node instance reads its first value's slot on another input too (the one it
    // starts as, where a function reads that): a slot of its own, given that value before the first
    // round.
    let mut copies: HashMap<usize, usize> = HashMap::new();
    for it in iterated {
        let (n, i) = it.input;
        let NodeInstance { bound, decl, .. } = &mut m.instances[n];
        let Some(first) = bound[i].filter(|&s| s < m.slot_count) else { continue };
        let read = |j: usize| decl.functions.iter().any(|f| f.reads_input(&decl.outputs, j));
        if bound.iter().enumerate().any(|(j, b)| j != i && *b == Some(first) && read(j)) {
            copies.insert(m.slot_count, first);
            ports.push(ports[first].clone());
            writer.insert(m.slot_count, writer[&first]);
            bound[i] = Some(m.slot_count);
            m.slot_count += 1;
        }
    }
    Slots { late, copies, ports, writer }
}

/// Binds the late inputs `stored` to slots of their own ([`Slots::late`]), and with each the input
/// fed from round to round that starts as it.
fn late_slots(m: &mut Making, stored: &[((usize, usize), LateOf)], iterated: &[Iterated]) -> HashMap<usize, usize> {
    let mut late: HashMap<usize, usize> = HashMap::new();
    let mut todo = stored.to_vec();
    while !todo.is_empty() {
        let before = todo.len();
        todo.retain(|&((n, i), of)| {
            let source = match of {
                LateOf::Slot(s) => s,
                LateOf::Input(o, j) => match m.instances[o].bound[j].filter(|s| late.contains_key(s)) {
                    Some(s) => s,
                    None => return true,
                },
            };
            late.insert(m.slot_count, source);
            let fed = iterated.iter().filter(|it| (it.input.0, it.start) == (n, i)).map(|it| it.input.1);
            for i in fed.chain([i]) {
                m.instances[n].bound[i] = Some(m.slot_count);
            }
            m.slot_count += 1;
            false
        });
        // One carrying an input an error left unbound binds nothing.
        if todo.len() == before {
            break;
        }
    }
    late
}

/// Gives each node instance what its inputs' providers offer of their types' optional functions;
/// its object, made from its knobs once the pipeline is checked, chooses its code by them. Whether
/// a function required and not offered has a default of its type is asked where the code runs
/// ([`super::place::place`]). An input among `unoffered` is given none, as if its provider
/// offered none.
pub(super) fn offers(m: &mut Making, ports: &[Port], unoffered: &[crate::pipeline::End]) {
    for n in 0..m.instances.len() {
        let mut offered = vec![];
        for (i, inp) in m.instances[n].decl.inputs.iter().enumerate() {
            // A late edge left unbound by an error found already binds nothing.
            let Some(slot) = m.instances[n].bound[i].filter(|&s| s < ports.len()) else { continue };
            let hidden = unoffered.iter().any(|e| e.instance == m.instances[n].id && e.port == inp.name);
            let given: &[&str] = if hidden { &[] } else { &ports[slot].offers };
            // Only what the input uses (chooses or requires): code not choosing a function
            // never has its `$if INPUT.NAME` lines chosen, so it needs no stripping by hand.
            let used = |name: &&&str| inp.uses.iter().any(|(u, _)| u == *name);
            offered.extend(given.iter().filter(used).map(|&name| (i, name)));
        }
        if !offered.is_empty() {
            m.instances[n].knobs.offered = offered;
        }
    }
}

/// The output nodes of `pipeline`: name, and the slot each gives. The node instance of one refused
/// for having no stored form is `unsure`: placing it would say so again.
pub(super) fn outputs(m: &Making, pipeline: &BuiltPipeline, unsure: &mut HashSet<usize>, errors: &mut Vec<Invalid>) -> Vec<(String, usize)> {
    let mut outputs = vec![];
    // Open functions leaving a far machine's part of a pipeline are no values of its outputs:
    // the state they are made over is handed on (`CompiledPipeline::hands`).
    let handed = |name: &String| pipeline.opened.iter().any(|o| o.name == *name && o.over.is_some());
    for (name, e) in pipeline.outputs.iter().filter(|(n, e)| !m.unmade.contains(&e.instance) && !handed(n)) {
        let (n, p) = match find(&m.instances, e, true) {
            Ok(at) => at,
            Err(err) => {
                errors.push(err.read_by(format!("the output `{name}`")));
                continue;
            }
        };
        let port = &m.instances[n].decl.outputs[p];
        if port.stored.is_some() {
            outputs.push((name.clone(), m.instances[n].slots[p]));
            continue;
        }
        let ty = port.category_name();
        unsure.insert(n);
        errors.push(Invalid::new(Why::TypeMismatch, e, format!("mismatched types: output `{name}` carries {ty}, which has no stored form: {}", port.unsent().unwrap_or_default())));
    }
    outputs
}

/// The observed edges of `pipeline`: the value their input takes, handed out as an output node's
/// is (an iterated edge's: its source's, joined after the rounds), added to `outputs`; those
/// carrying open functions (and those observed where a producer reads them, `arriving`) are
/// returned: name, the node instance and output of the functions, and the slot. `unsure` as for
/// [`outputs`].
#[allow(clippy::too_many_arguments)]
pub(super) fn observed(
    m: &Making,
    pipeline: &BuiltPipeline,
    edges: &Edges,
    crossed_root: &HashMap<usize, (usize, usize)>,
    arriving: &[Arriving],
    outputs: &mut Vec<(String, usize)>,
    unsure: &mut HashSet<usize>,
    errors: &mut Vec<Invalid>,
) -> Vec<(String, (usize, usize), usize)> {
    let mut open_observed = vec![];
    for (k, edge) in pipeline.edges.iter().enumerate() {
        let (Some(name), Some(to)) = (&edge.observe, edges.ends[k]) else {
            continue;
        };
        let at = pipeline.edge_said(edge);
        if pipeline.outputs.iter().any(|(n, _)| n == name)
            || pipeline.edges[..k].iter().any(|e| e.observe.as_ref() == Some(name))
        {
            errors.push(Invalid::new(Why::Twice, &at, format!("observed as `{name}`, a name another output has")));
            continue;
        }
        let Ok((n, p)) = find(&m.instances, &edge.from, true) else {
            continue;
        };
        // Open functions that crossed a gate: those of the node instances made again past it.
        let (n, p) = crossed_root.get(&n).copied().unwrap_or((n, p));
        let fed = edges.iterated.iter().find(|it| it.input == to).map(|it| it.slot);
        let bound = fed.or(m.instances[to.0].bound[to.1]);
        // Bound to what is refused, it has no value to hand out.
        let Some(slot) = bound else { continue };
        // Those that arrived from another pipeline: of the node instances made again for them.
        let (n, p) = arriving.iter().find(|a| a.root == slot).map_or((n, p), |a| first_output(m, a));
        let port = &m.instances[n].decl.outputs[p];
        if open_function(&m.instances[n], p).is_some() {
            open_observed.push((name.clone(), (n, p), slot));
        } else if port.stored.is_none() {
            let ty = port.category_name();
            unsure.insert(n);
            errors.push(Invalid::new(Why::TypeMismatch, &at, format!("observed, and it carries {ty}, which has no stored form to hand out: {}", port.unsent().unwrap_or_default())));
        } else {
            outputs.push((name.clone(), slot));
        }
    }
    // Where a producer reads them: those of the node instances made again for what arrived, read
    // from their first node instance's output.
    for a in arriving {
        let Some(name) = &a.observed else { continue };
        open_observed.push((name.clone(), first_output(m, a), a.root));
    }
    open_observed
}

/// The first of the node instances made again for what arrives, and the output of it that is read.
fn first_output(m: &Making, a: &Arriving) -> (usize, usize) {
    let first = a.shadows[0];
    (first, m.instances[first].slots.iter().position(|&s| s == a.root).expect("the first node instance's output"))
}

/// The node instance and port index of `e`, among outputs or inputs.
fn find(instances: &[NodeInstance], e: &End, outputs: bool) -> Result<(usize, usize), Invalid> {
    let n = instances
        .iter()
        .position(|n| n.id == e.instance)
        .ok_or(Invalid::new(Why::Unknown, e, format!("no node instance `{}`", e.instance)))?;
    let ports = if outputs {
        &instances[n].decl.outputs
    } else {
        &instances[n].decl.inputs
    };
    let p = ports.iter().position(|p| p.name == e.port).ok_or_else(|| {
        let names: Vec<_> = ports.iter().map(|p| p.name).collect();
        Invalid::new(
            Why::Unknown,
            e,
            format!(
                "no {} `{}` (it has: {})",
                if outputs { "output" } else { "input" },
                e.port,
                names.join(", ")
            ),
        )
    })?;
    Ok((n, p))
}

/// Why `n` lacks inputs it needs: each one it always needs, and each group of alternatives
/// with none connected; but those an edge into which is `refused`.
fn missing_inputs(n: &NodeInstance, refused: impl Fn(usize) -> bool) -> Vec<Invalid> {
    let mut errors = vec![];
    let mut groups: Vec<&str> = vec![];
    for (i, port) in n.decl.inputs.iter().enumerate() {
        match port.need {
            Need::Always if n.bound[i].is_none() && !refused(i) => errors.push(Invalid::new(
                Why::MissingInput,
                &n.id,
                format!("needs input `{}`, which is not connected", port.name),
            )),
            Need::OneOf(g) if !groups.contains(&g) => groups.push(g),
            _ => {}
        }
    }
    for g in groups {
        let group = (0..n.bound.len()).filter(|&i| n.decl.inputs[i].need == Need::OneOf(g));
        if group.clone().all(|i| n.bound[i].is_none() && !refused(i)) {
            let names: Vec<_> = group
                .map(|i| format!("`{}`", n.decl.inputs[i].name))
                .collect();
            errors.push(Invalid::new(
                Why::MissingInput,
                &n.id,
                format!(
                    "needs one of its inputs {} connected ({g})",
                    names.join(", ")
                ),
            ));
        }
    }
    errors
}

/// Per slot, the (node instance, function) writing it.
fn writers(instances: &[NodeInstance]) -> HashMap<usize, (usize, usize)> {
    // A shadow's outputs other than its open functions' are written by none.
    instances
        .iter()
        .enumerate()
        .flat_map(|(n, instance)| {
            instance.slots.iter().enumerate().filter_map(move |(p, &s)| {
                let f = instance.decl.functions.iter().position(|f| f.writes_output(p))?;
                Some((s, (n, f)))
            })
        })
        .collect()
}

/// The node instance and output whose slot `slot` is, among `instances`.
pub(super) fn output_of(instances: &[NodeInstance], slot: usize) -> Option<(usize, usize)> {
    instances
        .iter()
        .enumerate()
        .find_map(|(n, instance)| Some((n, instance.slots.iter().position(|&s| s == slot)?)))
}

/// The slots function `f` of `instance` writes.
pub(super) fn written(instance: &NodeInstance, f: usize) -> Vec<usize> {
    (0..instance.slots.len()).filter(|&p| instance.decl.functions[f].writes_output(p)).map(|p| instance.slots[p]).collect()
}

/// The open function of `instance` output `port` gives the callable value of, if it gives one.
pub(super) fn open_function(instance: &NodeInstance, port: usize) -> Option<usize> {
    let callable = Write::Output { port, how: Out::Callable };
    instance.decl.functions.iter().position(|f| f.writes.contains(&callable))
}
