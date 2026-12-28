//! Open functions over an asynchronous edge: the node instances they are made over, as the reading
//! pipeline makes them again.
use std::collections::HashMap;

use crate::{Domain, Out, Port, Write, pipeline::{BuiltPipeline, EdgeSpec, End, Timing, closure::{Called, Gift, HandedClosure, values}}};
use super::whole::Whole;

/// Why open functions (`how`: carried or handed so, `to`: crossing or handed so) cannot read
/// input `port` of node instance `id`, whose words cross beside their state: it has no stored form.
pub(crate) fn stored_beside(port: &Port, id: &str, (how, to): (&str, &str)) -> Result<(), String> {
    port.stored.map(|_| ()).ok_or_else(|| format!(
        "mismatched types: open functions {how} read {}, which has no stored form to {to} beside their state ({id}.{})",
        port.category_name(), port.name
    ))
}

/// What the open functions output `end` of `pipeline` gives are made over ([`closure`]), no gate
/// of it stood on its edges yet and nothing arriving: of open functions between machines
/// ([`crate::far`]), which call through plain edges alone.
pub(crate) fn handed(pipeline: &BuiltPipeline, lib: &crate::Library, inputs: &[crate::input::Input], end: &End) -> Result<HandedClosure, String> {
    closure_of(&Whole::new(pipeline, lib, &[], inputs), &|_| false, end)
}

/// The node instance of the pipeline whose output `end` hands on, across any gates, and that
/// output's index.
fn source_of<'a>(whole: &Whole<'a>, mut end: &'a End) -> Result<(usize, usize), String> {
    let pipeline = whole.pipeline;
    while let Some(g) = whole.gates.iter().find(|g| g.instance == end.instance) {
        end = &pipeline.edges.iter().find(|e| e.to.instance == g.instance).ok_or(format!("nothing reaches {}", g.instance))?.from;
    }
    let n = whole.at(end).ok_or(format!("no node instance `{}`", end.instance))?;
    let decl = whole.node(&pipeline.instances[n]).ok_or(format!("no node `{}` in the library", pipeline.instances[n].node))?;
    let output = decl.outputs.iter().position(|o| o.name == end.port).ok_or(format!("no output `{}`", end.port))?;
    Ok((n, output))
}

/// What the open functions output `end` gives are made over ([`closure`]).
pub(super) fn closure_of(whole: &Whole, arrives: &dyn Fn(usize) -> bool, end: &End) -> Result<HandedClosure, String> {
    let (_, output) = source_of(whole, end)?;
    let f = whole.at(end).ok_or(format!("no node instance `{}`", end.instance))?;
    Ok(HandedClosure { instances: closure(whole, arrives, f)?, output })
}

/// The node instances the open functions of node instance `f` are made over: `f` first, then every
/// node instance they call, at any depth, each once; or why they cannot be handed between
/// pipelines. Open functions that crossed a gate are made over the node instances made again on its
/// far side ([`gate::across`]): those of the open functions it carries. Open functions called
/// through a late edge are made over the node instances made again as their source's ended the run
/// before ([`crate::compile::late_id`]); through an asynchronous edge (`arrives`: by its index, one
/// its reader's pipeline takes from another), over the node instances made again as they arrived
/// ([`crate::compile::arrived_id`]); either may hold its type's empty value ([`Called::empties`]).
fn closure(whole: &Whole, arrives: &dyn Fn(usize) -> bool, f: usize) -> Result<Vec<Called>, String> {
    let mut called = vec![];
    visit(whole, arrives, (f, Made::Itself), &mut called, &mut HashMap::new(), &mut vec![])?;
    Ok(called)
}

/// Which node instances made over a node instance's open functions: its own, or those made again as
/// it ended the run before or as it arrived.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Made {
    Itself,
    Late,
    Arrived,
}

/// How the node instances made over open functions coming through edge `e` (index `j`) are made:
/// through a late edge (an asynchronous one within a pipeline is late there), as the pipeline
/// holds them for its source; through one arriving (`arrives`), as they arrived.
fn made_through(e: &EdgeSpec, j: usize, arrives: &dyn Fn(usize) -> bool) -> Made {
    match (e.timing.is_asynchronous() && arrives(j), e.timing == Timing::Late || e.timing.is_asynchronous()) {
        (true, _) => Made::Arrived,
        (false, true) => Made::Late,
        _ => Made::Itself,
    }
}

/// Appends `made` (a closure of its own) to `called`, each id renamed by `id`, the values it
/// reads each its own (`read`); returns the place of its first node instance.
fn append(called: &mut Vec<Called>, read: &mut Vec<Option<End>>, made: Vec<Called>, id: impl Fn(&str) -> String) -> usize {
    let (first, before) = (called.len(), read.len());
    read.extend(std::iter::repeat_n(None, values(&made).len()));
    called.extend(made.into_iter().map(|c| Called {
        id: id(&c.id),
        calls: c.calls.iter().map(|&(i, k, o)| (i, first + k, o)).collect(),
        reads: c.reads.iter().map(|&(i, v)| (i, before + v)).collect(),
        ..c
    }));
    first
}

/// Adds node instance `n.0` (made as `n.1` says) and every node instance its open functions call to
/// `called` (once each, `index`: per node instance and how it is made, its place there; `read`: per
/// stored value read so far, the output it comes from, or `None` for one read past a gate or late
/// or as it arrived); returns its place.
fn visit(
    whole: &Whole,
    arrives: &dyn Fn(usize) -> bool,
    (n, how): (usize, Made),
    called: &mut Vec<Called>,
    index: &mut HashMap<(usize, Made), usize>,
    read: &mut Vec<Option<End>>,
) -> Result<usize, String> {
    if let Some(&k) = index.get(&(n, how)) {
        return Ok(k);
    }
    let pipeline = whole.pipeline;
    let spec = &pipeline.instances[n];
    if how != Made::Itself {
        // The node instances made again over what its pipeline holds for it: the state it ended the
        // run before with, or the state that arrived.
        let made = closure(whole, arrives, n)?;
        let first = match how {
            Made::Late => append(called, read, made, crate::compile::late_id),
            _ => append(called, read, made, crate::compile::arrived_id),
        };
        index.insert((n, how), first);
        return Ok(first);
    }
    if whole.gates.iter().any(|g| g.instance == spec.id) {
        // The node instances made again across the gate, over what crossed it: what reached it,
        // made as the edge into it says (an asynchronous one from another pipeline: as they
        // arrived).
        let (j, into) = pipeline.edges.iter().enumerate().find(|(_, e)| e.to.instance == spec.id).ok_or(format!("nothing reaches {}", spec.id))?;
        let source = whole.at(&into.from).ok_or(format!("no node instance `{}`", into.from.instance))?;
        let through = made_through(into, j, arrives);
        let mut made = vec![];
        visit(whole, arrives, (source, through), &mut made, &mut HashMap::new(), &mut vec![])?;
        if through != Made::Itself {
            let (_, port) = source_of(whole, &into.from)?;
            made[0].empties.push(port);
        }
        let first = append(called, read, made, |id| crate::gate::across(id, &spec.id));
        index.insert((n, how), first);
        return Ok(first);
    }
    let decl = whole.node(spec).ok_or(format!("no node `{}` in the library", spec.node))?;
    let (decl, ..) = crate::features::strip(decl, &pipeline.without(&spec.id));
    let k = called.len();
    index.insert((n, how), k);
    called.push(Called {
        id: spec.id.clone(),
        origin: spec.id.clone(),
        node: spec.node.clone(),
        knobs: spec.knobs.clone(),
        without: pipeline.without(&spec.id),
        calls: vec![],
        reads: vec![],
        empties: vec![],
        held: pipeline.held(&spec.id),
    });
    let mut calls: Vec<(usize, usize, usize)> = vec![];
    let mut reads: Vec<(usize, usize)> = vec![];
    for g in decl.functions.iter().filter(|g| g.domain == Domain::Open) {
        for r in &g.reads {
            let crate::Read::Input { input, how } = *r else { continue };
            let name = decl.inputs[input].name;
            let into = |e: &EdgeSpec| e.to.instance == spec.id && e.to.port == name && !pipeline.refused.contains(&e.to);
            let Some((j, e)) = pipeline.edges.iter().enumerate().find(|(_, e)| into(e)) else { continue };
            if how != crate::Access::Calls {
                // A stored value: its words cross beside the node instances', once however many
                // read it.
                stored_beside(&decl.inputs[input], &spec.id, ("handed between pipelines", "hand"))?;
                if !reads.iter().any(|r| r.0 == input) {
                    let v = read.iter().position(|r| r.as_ref() == Some(&e.from)).unwrap_or_else(|| {
                        read.push(Some(e.from.clone()));
                        read.len() - 1
                    });
                    reads.push((input, v));
                }
                continue;
            }
            let Some(p) = whole.at(&e.from) else { continue };
            // Across gates, the output called is their source's.
            let (source, port) = source_of(whole, &e.from)?;
            // One stored is refused in the pipeline the edge is in, as its input is bound.
            let callable = Write::Output { port, how: Out::Callable };
            if !whole.node(&pipeline.instances[source]).is_some_and(|c| c.functions.iter().any(|f| f.writes.contains(&callable))) {
                continue;
            }
            let made = made_through(e, j, arrives);
            let to = visit(whole, arrives, (p, made), called, index, read)?;
            if made != Made::Itself && !called[to].empties.contains(&port) {
                called[to].empties.push(port);
            }
            if !calls.iter().any(|c| c.0 == input) {
                calls.push((input, to, port));
            }
        }
    }
    called[k].calls = calls;
    called[k].reads = reads;
    Ok(k)
}

/// What a source hands on per output: open functions as the state words of `closures`' node
/// instances, any other output as the pipeline's output `name` gives it its port's name.
pub(super) fn gifts(ports: &[Port], closures: &[Option<HandedClosure>], name: impl Fn(&str) -> String) -> Vec<Gift> {
    ports
        .iter()
        .zip(closures)
        .map(|(p, c)| match c {
            Some(c) => c.gift(),
            None => Gift::Stored(name(p.name)),
        })
        .collect()
}
