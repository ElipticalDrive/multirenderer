//! The node instances made again for open functions arriving from another pipeline.

use std::collections::{HashMap, HashSet};

use crate::{Node, Domain, Knobs, asynchronous::{self, Called, Gift, HandedClosure, Tap}, backend::Plan};
use super::{
    Call,
    failure::{Invalid, Why},
    node_instances::{Given, Making, Object, default_knobs, open_functions},
    system::{carried_instance, empty_for},
};

/// The id of the node instance made again for node instance `id` of another pipeline, as it arrived
/// ([`arrived_shadows`]).
pub(crate) fn arrived_id(id: &str) -> String {
    format!("{id} as it arrived")
}

/// Open functions arriving from another pipeline, as a reading pipeline holds them.
pub(super) struct Arriving {
    /// For an observed edge a producer reads: the observation's name, whose handle these
    /// open functions are.
    pub(super) observed: Option<String>,
    pub(super) tap: asynchronous::Tap,
    /// The state words that arrived last, where they are held between arrivals
    /// ([`asynchronous::Tap::take`]).
    pub(super) held: Option<std::sync::Arc<[u32]>>,
    /// The slot they are read from: the first node instance's output.
    pub(super) root: usize,
    /// The node instances made again, in the order their words arrive.
    pub(super) shadows: Vec<usize>,
    /// Per one of them, the pipeline's node instance it is made again for.
    pub(super) origins: Vec<String>,
    /// The node instances giving the stored values their open functions read (`Carried`), in the
    /// order their words arrive after the node instances'.
    pub(super) carried: Vec<usize>,
    /// The slots of the node instances made again that may hold their type's empty value, in the
    /// order whether each does arrives after the values ([`asynchronous::empties`]).
    pub(super) empties: Vec<usize>,
    /// Each of their functions with its index among its node's own, by which the node instance
    /// object is called.
    pub(super) own: Vec<(Call, usize)>,
}

/// The open functions a far machine's run takes and gives ([`crate::far`]), as the pipeline
/// holds them: before it runs it is given the state those entering are made over, and as it ends
/// the node instances made again for those leaving take the state it was given.
#[derive(Clone)]
pub(super) struct FarOpen {
    /// The run's node instance.
    pub(super) instance: usize,
    /// Per open function entering it, its input and what is handed on for it.
    pub(super) gifts: Vec<(usize, Gift)>,
    /// Those leaving it, in the order it holds their words: each one's place among
    /// `CompiledPipeline::arriving`.
    pub(super) arriving: Vec<usize>,
}

/// The open functions the far runs among `m`'s node instances take and give, `arriving` those made
/// again.
pub(super) fn far_open(m: &Making, given: Given, arriving: &[Arriving]) -> Vec<FarOpen> {
    let mut out = vec![];
    for run in given.far_runs() {
        let id = run.instance();
        let Some(instance) = m.instances.iter().position(|x| x.id == id) else { continue };
        let left = arriving.iter().enumerate().filter_map(|(k, a)| match &a.tap {
            Tap::Run(n, at) if *n == id => Some((*at, k)),
            _ => None,
        });
        let mut left: Vec<(usize, usize)> = left.collect();
        left.sort_unstable();
        let gifts = run.gifts();
        if !gifts.is_empty() || !left.is_empty() {
            out.push(FarOpen { instance, gifts, arriving: left.into_iter().map(|l| l.1).collect() });
        }
    }
    out
}

/// What must run before what for the open functions of far runs: a run after the state those
/// entering it are made over is written, and the values they read; the node instances made again
/// for those leaving it after it. Each pair: the later call, the earlier.
pub(super) fn far_after(plan: &Plan, far: &[FarOpen], arriving: &[Arriving]) -> Vec<(Call, Call)> {
    let mut after: Vec<(Call, Call)> = vec![];
    let at = |id: &str| plan.instances.iter().position(|n| n.id == id);
    for o in far {
        let run = (o.instance, 0);
        for (input, gift) in &o.gifts {
            let Gift::Open(ids, values, _) = gift else { continue };
            after.extend(plan.instances[o.instance].bound[*input].and_then(|s| plan.writer.get(&s)).map(|&w| (run, w)));
            for m in ids.iter().filter_map(|id| at(id)) {
                let fns = &plan.instances[m].decl.functions;
                let writes = (0..fns.len()).filter(|&f| fns[f].domain != Domain::Open && fns[f].writes_state());
                after.extend(writes.map(|f| (run, (m, f))));
            }
            for (id, i) in values {
                let slot = at(id).and_then(|m| plan.instances[m].bound[*i]).filter(|s| !plan.late.contains_key(s));
                after.extend(slot.and_then(|s| plan.writer.get(&s)).map(|&w| (run, w)));
            }
        }
        for a in o.arriving.iter().map(|&k| &arriving[k]) {
            for &s in a.shadows.iter().chain(&a.carried) {
                after.extend((0..plan.instances[s].decl.functions.len()).map(|f| ((s, f), run)));
            }
        }
    }
    after
}

/// What reads a grid late runs after what makes its size, so fitted to the size the grid has now
/// ([`super::CompiledPipeline::fit_late`]), whatever order they are declared in. Each the later
/// call, the earlier, and why it is refused where the earlier waits for the later: of a grid whose
/// size only the far run writing it knows, as it ran ([`crate::far::Run::sized_there`]). Of any
/// other, its size made of the reader, that of the run before is the one it is fitted to: no
/// refusal. Those come in the order of the readers' names, so that where two exclude each other the
/// first by name stands.
pub(super) fn sized_after(plan: &Plan, given: Given, hands_on: &HashSet<usize>) -> Vec<(Call, Call, Option<Invalid>)> {
    let mut after = vec![];
    for run in given.far_runs() {
        let Some(n) = plan.instances.iter().position(|x| x.id == run.instance()) else { continue };
        for (port, size) in run.sized_there() {
            let slot = plan.instances[n].slots[port];
            for (m, instance) in plan.instances.iter().enumerate() {
                for (i, l) in instance.bound.iter().enumerate() {
                    if !l.is_some_and(|l| plan.late.contains_key(&l) && plan.handed_from(l, hands_on) == slot) {
                        continue;
                    }
                    let name = instance.decl.inputs[i].name;
                    let why = Invalid::new(Why::NotBuilt, format!("{}.{name}", instance.id), format!(
                        "over a late edge it reads `{}`, a grid of the size stated by {size} on machine `{}`, which in \
                         the same run waits for what is made of it: not built; make the size on another machine",
                        plan.instances[n].decl.outputs[port].name,
                        run.machine()
                    ));
                    let reads = (0..instance.decl.functions.len()).filter(|&f| instance.decl.functions[f].reads_input(&instance.decl.outputs, i));
                    after.extend(reads.map(|f| ((m, f), (n, 0), Some(why.clone()))));
                }
            }
        }
    }
    let mut readers: Vec<usize> = (0..plan.instances.len()).collect();
    readers.sort_by_key(|&m| &plan.instances[m].id);
    for m in readers {
        let instance = &plan.instances[m];
        for (i, l) in instance.bound.iter().enumerate() {
            let late = l.filter(|l| plan.late.contains_key(l));
            let Some(size) = late.and_then(|l| size_of(plan, plan.handed_from(l, hands_on))) else { continue };
            let reads = (0..instance.decl.functions.len()).filter(|&f| instance.decl.functions[f].reads_input(&instance.decl.outputs, i));
            after.extend(reads.filter(|&f| (m, f) != size).map(|f| ((m, f), size, None)));
        }
    }
    after
}

/// The function writing, in the same run, the value the grid in `slot` has its size of, where its
/// writer states it from one.
fn size_of(plan: &Plan, slot: usize) -> Option<Call> {
    let &(p, g) = plan.writer.get(&slot)?;
    let port = plan.instances[p].slots.iter().position(|&s| s == slot)?;
    let size = plan.instances[p].decl.functions[g].grid_written(&plan.instances[p].decl.outputs, port)?;
    let from = plan.instances[p].bound[size.input()?]?;
    // One read late is there as the run begins.
    let late = plan.late.contains_key(plan.copies.get(&from).unwrap_or(&from));
    plan.writer.get(&from).filter(|_| !late).copied()
}

/// For each output of an arriving node instance carrying open functions: the node instances they
/// are made over in the pipeline they come from, made again here as shadows of themselves
/// (`shadow`, as in
/// `Plan::shadow`: the same node and knobs, open functions only, each calling the next as
/// there), their state given at each run's start from the words that arrived
/// (`CompiledPipeline::carry_arrived`); every input bound to the output bound to the first one's
/// instead, with the empty value of the type for a run in which none arrived (`Plan::empty`).
/// A stored value they read arrives beside their words and is given by a node instance of its own
/// (`Carried`). Alike those entering a far machine's part of a pipeline by an input node, their
/// words that node instance's value, and those a far machine's run gives, their words taken as it
/// ends.
pub(super) fn arrived_shadows(
    m: &mut Making,
    given: Given,
    shadow: &mut HashMap<usize, usize>,
) -> Result<Vec<Arriving>, Vec<Invalid>> {
    let mut errors = vec![];
    let mut arriving = vec![];
    // Per node instance open functions arrive at: its id, the observation it is, whether its type
    // was checked to have an empty value, and the open functions.
    type Source = (String, Option<String>, bool, Vec<(usize, HandedClosure, Tap)>);
    let mut sources: Vec<Source> =
        given.arrivals.iter().map(|a| (a.instance.clone(), a.observed.clone(), true, a.opened())).collect();
    let entering = given.inputs.iter().filter(|i| !given.arrivals.iter().any(|a| a.instance == i.instance));
    sources.extend(entering.filter_map(|i| {
        Some((i.instance.clone(), None, false, vec![(0, i.opened()?.clone(), Tap::Input(i.instance.clone()))]))
    }));
    sources.extend(given.far_runs().map(|run| (run.instance(), None, false, run.opened())));
    for (instance, observed, checked, opened) in sources {
        let Some(n) = m.instances.iter().position(|x| x.id == instance) else { continue };
        for (port, HandedClosure { instances: called, output }, tap) in opened {
            let again = called_again(m, &called, &mut errors);
            if !errors.is_empty() {
                continue;
            }
            let at = |id: &str| called.iter().position(|c| c.id == id).expect("a node instance made again");
            let values: Vec<_> = asynchronous::values(&called).into_iter().map(|(id, i)| (at(&id), i)).collect();
            let (first, own, carried) = remake(m, again, &values, n, &arrived_id);
            shadow.extend((first..first + called.len()).map(|s| (s, s)));
            let root = m.instances[first].slots[output];
            m.rebind(m.instances[n].slots[port], Some(root));
            let out = m.instances[n].decl.outputs[port].clone();
            // Checked when the pipeline was split for an asynchronous edge; an observation of a
            // type with no empty value holds none in a run in which nothing arrived.
            assert!(out.empty.is_some() || observed.is_some() || !checked, "checked when the pipeline was split");
            empty_for(m, root, &out, n);
            // Open functions they call that may hold the empty value of their type there.
            let empties = asynchronous::empties(&called).into_iter().map(|(id, o)| (first + at(&id), o));
            let empties = empties_again(m, empties.collect(), n);
            let shadows = (first..first + called.len()).collect();
            let origins = called.iter().map(|c| c.origin.clone()).collect();
            arriving.push(Arriving { observed: observed.clone(), tap, held: None, root, shadows, origins, carried, empties, own });
        }
    }
    if errors.is_empty() { Ok(arriving) } else { Err(errors) }
}

/// The node instances `called` as [`remake`] makes them, their declarations from the library.
fn called_again(m: &Making, called: &[Called], errors: &mut Vec<Invalid>) -> Vec<Again> {
    let mut again = vec![];
    for c in called {
        let Some(decl) = m.lib.node(&c.node).map(|d| crate::parts::declared(m.lib.beside_siblings(d), &c.held)) else {
            errors.push(Invalid::new(Why::Unknown, &c.id, format!("no node `{}` in the library", c.node)));
            continue;
        };
        let (decl, all, left_out) = crate::features::strip(decl, &c.without);
        let mut knobs = crate::parts::knobs(Knobs { without: c.without.clone(), left_out, ..default_knobs(&decl) }, &decl, &c.held);
        for (name, value) in &c.knobs {
            if let Some(k) = knobs.values.iter_mut().find(|(k, _)| k == name) {
                k.1 = *value;
            }
        }
        let own = open_functions(&decl).into_iter().map(|f| all[f]).collect();
        again.push(Again { id: c.id.clone(), node: c.node.clone(), decl, knobs, own, calls: c.calls.clone(), reads: c.reads.clone() });
    }
    again
}

/// A node instance to make again with its open functions only ([`remake`]).
pub(super) struct Again {
    /// The id of the node instance it is made again for.
    pub(super) id: String,
    /// Its node's name.
    pub(super) node: String,
    /// Its declaration, all its functions.
    pub(super) decl: Node,
    pub(super) knobs: Knobs,
    /// Per open function, its index among its node's own, by which the node instance object is
    /// called.
    pub(super) own: Vec<usize>,
    /// The inputs calling another of those made again: (input, its place among them, output).
    pub(super) calls: Vec<(usize, usize, usize)>,
    /// The inputs reading a stored value: (input, the value's place among them all).
    pub(super) reads: Vec<(usize, usize)>,
}

/// Makes `again` where node instance `beside` runs, each id renamed by `id`: the same node and
/// knobs, open functions only, each calling the next as there; then the node instance giving each
/// stored value they read (`Carried`; `values`: per value, the place among them of the node
/// instance reading it first and its input), bound to every input reading it. Returns the first
/// node instance made, each of their functions with its index among its node's own, and the node
/// instances of the values.
pub(super) fn remake(
    m: &mut Making,
    again: Vec<Again>,
    values: &[(usize, usize)],
    beside: usize,
    id: &dyn Fn(&str) -> String,
) -> (usize, Vec<(Call, usize)>, Vec<usize>) {
    let (first, mut own) = (m.instances.len(), vec![]);
    for a in &again {
        let mut decl = a.decl.clone();
        decl.functions = open_functions(&decl).into_iter().map(|f| decl.functions[f].clone()).collect();
        let s = m.add((id(&a.id), &a.node), decl, a.knobs.clone(), Object::Node, m.exec[beside].clone());
        own.extend(a.own.iter().enumerate().map(|(g, &t)| ((s, g), t)));
    }
    for (i, a) in again.iter().enumerate() {
        for &(input, k, out) in &a.calls {
            m.instances[first + i].bound[input] = Some(m.instances[first + k].slots[out]);
        }
    }
    let mut carried = vec![];
    for &(k, input) in values {
        let port = m.instances[first + k].decl.inputs[input].clone();
        carried.push(carried_instance(m, id(&format!("{}.{}", again[k].id, port.name)), port, beside));
    }
    for (i, a) in again.iter().enumerate() {
        for &(input, v) in &a.reads {
            m.instances[first + i].bound[input] = Some(m.instances[carried[v]].slots[0]);
        }
    }
    (first, own, carried)
}

/// Makes each output `outputs` (node instance, output) hold its type's empty value where it may
/// ([`empty_for`]), run where node instance `beside` runs; returns their slots.
pub(super) fn empties_again(m: &mut Making, outputs: Vec<(usize, usize)>, beside: usize) -> Vec<usize> {
    let mut slots = vec![];
    for (n, o) in outputs {
        let (slot, out) = (m.instances[n].slots[o], m.instances[n].decl.outputs[o].clone());
        empty_for(m, slot, &out, beside);
        slots.push(slot);
    }
    slots
}
