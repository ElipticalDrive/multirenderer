//! What a gesture or a command naming ends and items changes, as edits: edges connected and
//! moved, a node changed, items copied and pasted. Each is one edit, so one step to undo.
use mr_core::{BuiltPipeline, pipeline::{EdgeSpec, End, InstanceSpec}};

use crate::{
    boundary::Change,
    command::{Command, Which},
    describe::Described,
    doc::{EdgeId, Edit, Item, Timing},
};

/// What a new node is to be bound to.
#[derive(Clone, Debug, PartialEq)]
pub enum Loose {
    /// An output, one of its inputs reads.
    From(End),
    /// An input, one of its outputs feeds.
    Into(End),
}

/// `base`, or with the first number from 2 that makes it none of `taken`.
pub(crate) fn unique(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.into();
    }
    let stem = match base.trim_end_matches(|c: char| c.is_ascii_digit()) {
        "" => base,
        stem => stem,
    };
    (2..).map(|n| format!("{stem}{n}")).find(|n| !taken(n)).expect("numbers do not end")
}

fn taken(graph: &BuiltPipeline, name: &str) -> bool {
    let groups = || graph.groups.iter().any(|g| g.name == name);
    graph.instances.iter().any(|n| n.id == name) || graph.inputs.iter().any(|i| i.name == name) || groups()
}

/// The id of a new node of `node`: its name's last word, a long one cut after the
/// consonants that follow its first vowels, made unique with a number.
pub fn new_id(graph: &BuiltPipeline, node: &str) -> String {
    let word = node.rsplit('_').find(|w| !w.is_empty()).unwrap_or(node);
    let vowel = |c: char| "aeiou".contains(c);
    let short = if word.chars().count() > 5 {
        let first = word.find(vowel).unwrap_or(0);
        let after = word[first..].find(|c| !vowel(c)).map_or(word.len(), |k| first + k);
        let end = word[after..].find(vowel).map_or(word.len(), |k| after + k);
        &word[..end]
    } else {
        word
    };
    unique(short, |n| taken(graph, n))
}

/// The name of a new input node of a type: the type's last word in lower case.
pub(crate) fn new_input(graph: &BuiltPipeline, ty: &str) -> String {
    let word = ty.split(|c: char| !c.is_alphanumeric() && c != '_').rfind(|w| !w.is_empty()).unwrap_or("input");
    unique(&word.to_lowercase(), |n| taken(graph, n))
}

/// The name of a new output node showing `from`.
pub(crate) fn new_output(graph: &BuiltPipeline, from: &End) -> String {
    let base = if graph.inputs.iter().any(|i| i.name == from.instance) { &from.instance } else { &from.port };
    unique(base, |n| names_values(graph, n))
}

/// Whether an output node or an observed edge has the name.
pub(crate) fn names_values(graph: &BuiltPipeline, name: &str) -> bool {
    graph.outputs.iter().any(|o| o.0 == name) || graph.edges.iter().any(|e| e.observe.as_deref() == Some(name))
}

/// Whether node instance `to` is fed by node instance `from` within the frame, or is it.
fn feeds(graph: &BuiltPipeline, from: &str, to: &str) -> bool {
    let mut seen = vec![from];
    let mut k = 0;
    while k < seen.len() {
        if seen[k] == to {
            return true;
        }
        let next = graph.edges.iter().filter(|e| e.from.instance == seen[k] && Timing::of(e) == Timing::InFrame);
        for e in next.map(|e| e.to.instance.as_str()).collect::<Vec<_>>() {
            if !seen.contains(&e) {
                seen.push(e);
            }
        }
        k += 1;
    }
    false
}

fn edge<'a>(graph: &'a BuiltPipeline, id: &EdgeId) -> Option<&'a EdgeSpec> {
    graph.edges.iter().find(|e| EdgeId::of(e) == *id)
}

/// `from` bound to `to`. An input already bound takes it instead (the edge's marks kept), except
/// an edge that closes a cycle: what is bound there goes to the input that one states it starts
/// as, where nothing is bound. An iterated edge gives way with its mark to one closing no cycle.
pub fn connect(library: &Described, graph: &BuiltPipeline, id: EdgeId) -> Edit {
    let Some(there) = graph.edges.iter().find(|e| e.to == id.to && EdgeId::of(e) != id) else {
        return Edit::Bind(id);
    };
    let closes = feeds(graph, &id.to.instance, &id.from.instance);
    let input = |n: &InstanceSpec| library.of_instance(graph, n)?.inputs.iter().find(|p| p.takes(&id.to.port)).cloned();
    let start = graph.instances.iter().find(|n| n.id == id.to.instance).and_then(input).and_then(|p| p.starts_as);
    let start = start.map(|port| End { instance: id.to.instance.clone(), port: port.into() });
    match start.filter(|s| closes && Timing::of(there) != Timing::Iterated && !graph.edges.iter().any(|e| e.to == *s)) {
        Some(to) => Edit::Several(vec![Edit::Rebind { edge: EdgeId::of(there), to: EdgeId { from: there.from.clone(), to } }, Edit::Bind(id)]),
        None if Timing::of(there) == Timing::Iterated && !closes => Edit::Several(vec![Edit::Unbind(EdgeId::of(there)), Edit::Bind(id)]),
        None => Edit::Rebind { edge: EdgeId::of(there), to: id },
    }
}

/// `id` moved to other ends, in place of what is bound there.
pub fn rewire(graph: &BuiltPipeline, id: &EdgeId, to: EdgeId) -> Edit {
    let moved = Edit::Rebind { edge: id.clone(), to: to.clone() };
    let there = graph.edges.iter().find(|e| id.to != to.to && e.to == to.to);
    match there {
        Some(e) => Edit::Several(vec![Edit::Unbind(EdgeId::of(e)), moved]),
        None => moved,
    }
}

/// Whether an output node can show `from`, else why not.
pub fn handed_out(library: &Described, graph: &BuiltPipeline, from: &End) -> Result<(), String> {
    match library.stored(graph, from) {
        true => Ok(()),
        false => Err(format!("carries {}, open functions with no stored form to hand out", library.carried(graph, from, true).unwrap_or_default())),
    }
}

/// Node instance `id` of another node, and what it does not keep: the knobs the new one does not
/// declare, and of a node of another node type the edges at ports it has not by that name and
/// edge type. They go first, so that a source takes the node with nothing left that it lacks.
/// Of the same type every edge stays: one into an input it does without stands unread, one from an
/// output it lacks is refused as the pipeline is compiled, naming the output and what reads it,
/// until a node giving it is there again. An output node at such a port stays, and says so.
pub fn change_node(library: &Described, graph: &BuiltPipeline, id: &str, node: &str) -> (Edit, Vec<String>) {
    let mut edits = vec![];
    let mut said = vec![];
    if let (Some(about), Some(instance)) = (library.node(node), graph.instances.iter().find(|n| n.id == id)) {
        let was = library.of_instance(graph, instance);
        let ty = |list: &[crate::describe::PortAbout], port: &str| list.iter().find(|p| p.takes(port)).map(|p| p.ty.clone());
        let same = |of: fn(&crate::describe::About) -> &[crate::describe::PortAbout], e: &End| {
            let is = ty(of(about), &e.port);
            // One the node there leaves unread is known by its node type; of a port not
            // described, the name alone tells.
            let unread = || library.unread(&instance.node, &e.port).map(|p| p.ty.clone());
            let known = was.as_ref().and_then(|w| ty(of(w), &e.port)).or_else(unread).flatten();
            e.instance != id || is.is_some_and(|is| known.is_none() || is.is_none() || is == known)
        };
        // Of another type a node does without nothing of what the one there takes.
        let of_type = was.as_ref().is_some_and(|w| w.node_type.is_some() && w.node_type.map(|t| t.0) == about.node_type.map(|t| t.0));
        let unread = |e: &End| of_type && e.instance == id && library.unread(node, &e.port).is_some();
        let lacked = |e: &End| of_type && e.instance == id && !about.outputs.iter().any(|p| p.takes(&e.port));
        for e in graph.edges.iter().filter(|e| !(same(|a| &a.inputs, &e.to) || unread(&e.to)) || !(same(|a| &a.outputs, &e.from) || lacked(&e.from))) {
            edits.push(Edit::Unbind(EdgeId::of(e)));
            said.push(format!("{id}: the edge `{}` was not kept: `{node}` has no port of that name and edge type", EdgeId::of(e)));
        }
        for (knob, value) in instance.knobs.iter().filter(|k| !about.knobs.iter().any(|d| d.name == k.0)) {
            edits.push(Edit::SetKnob { id: id.into(), knob: knob.clone(), value: None });
            said.push(format!("{id}: its knob `{knob}={value}` was not kept: `{node}` declares none of that name"));
        }
    }
    edits.push(Edit::SetNode { id: id.into(), node: node.into() });
    (Edit::Several(edits), said)
}

/// The nodes among `items`, the units they are in, the groups they alone give, the edges among them and the output nodes
/// among `items` showing one of them.
pub fn fragment(graph: &BuiltPipeline, items: &[Item]) -> BuiltPipeline {
    let has = |i: Item| items.contains(&i);
    let mut out = BuiltPipeline {
        inputs: graph.inputs.iter().filter(|i| has(Item::Input(i.name.clone()))).cloned().collect(),
        instances: graph.instances.iter().filter(|n| has(Item::NodeInstance(n.id.clone()))).cloned().collect(),
        ..BuiltPipeline::default()
    };
    // A group may be given another: until no more are.
    while let Some(g) = graph.groups.iter().find(|g| !taken(&out, &g.name) && g.members.iter().all(|(_, from)| taken(&out, &from.instance))) {
        out.groups.push(g.clone());
    }
    let inside = |e: &End| taken(&out, &e.instance);
    let edges = graph.edges.iter().filter(|e| inside(&e.from) && inside(&e.to)).cloned().collect();
    let outputs: Vec<_> = graph.outputs.iter().filter(|(n, e)| has(Item::Output(n.clone())) && inside(e)).cloned().collect();
    out.topology.units = graph.topology.units.iter().filter(|u| out.instances.iter().any(|n| n.unit.as_ref() == Some(&u.name))).cloned().collect();
    (out.edges, out.outputs) = (edges, outputs);
    out
}

/// `more` put beside what `graph` has, what is named alike renamed with a number; the items it
/// then has there. A unit there already is used as it is.
pub fn paste(graph: &BuiltPipeline, more: &BuiltPipeline) -> (Edit, Vec<Item>) {
    let mut out = more.clone();
    out.topology.units.retain(|u| graph.topology.unit(&u.name).is_none());
    let mut renamed: Vec<(String, String)> = vec![];
    for name in more.inputs.iter().map(|i| &i.name).chain(more.instances.iter().map(|n| &n.id)).chain(more.groups.iter().map(|g| &g.name)) {
        // Not one pasted beside it, renamed already or to come.
        let there = |n: &str| taken(graph, n) || renamed.iter().any(|r| r.1 == n) || n != name && taken(more, n);
        let to = unique(name, there);
        renamed.push((name.clone(), to));
    }
    let new = |name: &mut String| {
        if let Some((_, to)) = renamed.iter().find(|r| r.0 == *name) {
            name.clone_from(to);
        }
    };
    out.inputs.iter_mut().for_each(|i| new(&mut i.name));
    out.instances.iter_mut().for_each(|n| new(&mut n.id));
    for g in &mut out.groups {
        new(&mut g.name);
        g.members.iter_mut().for_each(|(_, from)| new(&mut from.instance));
    }
    let mut values: Vec<String> = vec![];
    let mut value = |name: &mut String| {
        *name = unique(name, |n| names_values(graph, n) || values.iter().any(|v| v == n));
        values.push(name.clone());
    };
    for e in &mut out.edges {
        new(&mut e.from.instance);
        new(&mut e.to.instance);
        e.observe.iter_mut().for_each(&mut value);
    }
    for (name, from) in &mut out.outputs {
        new(&mut from.instance);
        value(name);
    }
    let items = out.inputs.iter().map(|i| Item::Input(i.name.clone()));
    let items = items.chain(out.instances.iter().map(|n| Item::NodeInstance(n.id.clone())));
    let items = items.chain(out.outputs.iter().map(|o| Item::Output(o.0.clone()))).collect();
    (Edit::Insert(Box::new(out)), items)
}

/// An edge seen while it runs: the name it is observed under (one derived from its ends, where
/// it is not yet), and the command that takes (the editor's: observing is beyond the boundary).
pub fn observe(graph: &BuiltPipeline, id: &EdgeId) -> Option<(String, Option<Command>)> {
    let e = edge(graph, id)?;
    if let Some(name) = &e.observe {
        return Some((name.clone(), None));
    }
    let from = match graph.inputs.iter().any(|i| i.name == e.from.instance) {
        true => e.from.instance.clone(),
        false => format!("{}_{}", e.from.instance, e.from.port),
    };
    let name = unique(&format!("{from}_{}", e.to.instance), |n| names_values(graph, n));
    let observe = Change::Observe { edge: id.clone(), name: Some(name.clone()) };
    Some((name, Some(Command::Around(Which::Shown, observe))))
}

/// What output `from` hands on, seen: by an output node it has, an edge of it, or a new output
/// node where it has neither; as [`observe`].
pub fn show(graph: &BuiltPipeline, from: &End) -> (String, Option<Command>) {
    if let Some((name, _)) = graph.outputs.iter().find(|o| o.1 == *from) {
        return (name.clone(), None);
    }
    let mine = || graph.edges.iter().filter(|e| e.from == *from);
    let first = mine().find(|e| e.observe.is_some()).or_else(|| mine().next());
    first.and_then(|e| observe(graph, &EdgeId::of(e))).unwrap_or_else(|| {
        let name = new_output(graph, from);
        (name.clone(), Some(Command::Edit(Which::Shown, Edit::AddOutput { name, from: from.clone() })))
    })
}

/// The other ports of the edge's node (`target`: at its input) that it fits, as it would be there.
pub fn elsewhere(library: &Described, graph: &BuiltPipeline, id: &EdgeId, target: bool) -> Vec<(String, EdgeId)> {
    let end = if target { &id.to } else { &id.from };
    let Some(about) = graph.instances.iter().find(|n| n.id == end.instance).and_then(|n| library.of_instance(graph, n)) else { return vec![] };
    let Some(ty) = library.carried(graph, if target { &id.from } else { &id.to }, target) else { return vec![] };
    let ports = if target { &about.inputs } else { &about.outputs };
    let others = ports.iter().filter(|p| p.name != end.port && p.ty.as_ref() == Some(&ty));
    others
        .map(|p| {
            let to = End { instance: end.instance.clone(), port: p.name.clone() };
            let moved = if target { EdgeId { from: id.from.clone(), to } } else { EdgeId { from: to, to: id.to.clone() } };
            (p.name.clone(), moved)
        })
        .collect()
}
