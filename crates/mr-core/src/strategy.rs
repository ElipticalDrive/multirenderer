//! What a receiver wants of an edge that is answered back, decided by a strategy picked for its node.
//!
//! An input of such a type states strategies ([`Port::strategies`](fn@Port::strategies)), each a
//! [`Choice`] of the knob [`STRATEGY`] of its node; a program gives a node one more of its own
//! ([`crate::structure::Node::choice`]). The knob, and the knobs of every strategy, are the node's own
//! ([`with_knobs`]). What a strategy is given and gives is the type's to say: nothing here knows it.
//!
//! A strategy that is idle ([`Choice::idle`]) wants all the edge holds: its node is the component as
//! it is listed, and nothing says so. For any other the compiler makes the node of a component of its
//! own before all else ([`picked`]): the listed one with what runs the strategy and says what it wants
//! ([`Component::asks`](field@Component::asks)), and with the optional inputs the strategies read. So a
//! structure whose receivers all want everything is compiled as if there were no strategies.
//!
//! What a strategy reads reaches it at its own pace: an edge of the program into an input of one that
//! is marked with no timing is an asynchronous one, so what makes it and the strategy are not one
//! section, and nobody waits for either.
use std::collections::BTreeSet;

use crate::structure::{BuiltStructure, Defined, Timing};
use crate::{Choice, Component, Invalid, Knob, Knobs, Library, Receiver, Why};

/// The knob of a node saying which of its strategies.
pub const STRATEGY: &str = "strategy";

/// The input of `c` that states strategies, by its index, and those.
fn stated(c: &Component) -> Option<(usize, &[Choice])> {
    c.inputs.iter().enumerate().find_map(|(i, p)| match &p.receiver {
        Some(Receiver::Strategies(all)) => Some((i, &all[..])),
        _ => None,
    })
}

/// Whether knob `knob` of `c` says which strategy, or is one's own: what it changes is what is said
/// back over an edge, never what the node gives.
pub fn is_of(c: &Component, knob: &str) -> bool {
    stated(c).is_some_and(|(_, all)| knob == STRATEGY || all.iter().any(|s| s.knobs().iter().any(|k| k.name == knob)))
}

/// The knobs of the strategies `all`.
fn knobs(all: &[Choice]) -> Vec<crate::KnobDecl> {
    crate::choice::knobs(STRATEGY, "which strategy says what of its edge the node wants", all)
}

/// `c` with the knobs of the strategies it states, where it has not got them.
pub(crate) fn with_knobs(mut c: Component) -> Component {
    if let Some((_, all)) = stated(&c).filter(|_| !c.knobs.iter().any(|k| k.name == STRATEGY)) {
        let own = knobs(all);
        c.knobs.extend(own);
    }
    c
}

/// Whether knob `knob` of node `node` of `structure` picks its strategy: what the node is made of
/// follows it, so the structure is compiled anew for another value.
pub(crate) fn picks(structure: &BuiltStructure, lib: &Library, node: &str, knob: &str) -> bool {
    let spec = structure.nodes.iter().find(|n| n.id == node && knob == STRATEGY);
    spec.and_then(|n| lib.component(&n.component)).is_some_and(|c| stated(&c).is_some())
}

/// `structure` and `lib` with a component of its own for each node whose strategy picked asks for
/// something, or that is given one by its program, the knobs `knobs` set since it was stated; none
/// where no node has such. And what is refused. Every edge stands at its index.
pub(crate) fn picked(structure: &BuiltStructure, lib: &Library, knobs: &[Knob]) -> (Option<(BuiltStructure, Library)>, Vec<Invalid>) {
    let (mut out, mut refused) = (None, vec![]);
    for (at, n) in structure.nodes.iter().enumerate() {
        let Some(c) = lib.component(&n.component) else { continue };
        let Some((_, all)) = stated(&c) else { continue };
        let named = |name: &String| lib.choices().iter().find(|c| c.0 == name.as_str()).filter(|c| c.1.knob() == STRATEGY).cloned();
        let given: Vec<(&'static str, Choice)> = n.choices.iter().filter_map(named).collect();
        let set = knobs.iter().rev().find(|(id, k, _)| *id == n.id && k == STRATEGY).map(|k| k.2);
        let set = set.or_else(|| n.knobs.iter().rev().find(|(k, _)| k == STRATEGY).map(|k| k.1)).unwrap_or(0.0);
        // Refused itself where it is compiled: nothing is made of it.
        if crate::model::receiver_misfit(&c).is_some() || (given.is_empty() && all.get(set as usize).is_some_and(Choice::is_idle)) {
            continue;
        }
        let mut wrong = |why: Why, said: String| refused.push(Invalid::new(why, &n.id, said));
        let made = match made(&c, &given, set) {
            Ok(made) => made,
            Err((why, said)) => {
                wrong(why, said);
                continue;
            }
        };
        let (s, l) = out.get_or_insert_with(|| (structure.clone(), lib.clone()));
        let own: String = given.iter().map(|(name, _)| format!(", given the {name}")).collect();
        let name = crate::wire::kept(&format!("{}{own}, by {STRATEGY} {}", n.component, made.1));
        let reads: BTreeSet<&str> = made.2.iter().copied().collect();
        if l.listed(name).is_none() {
            let made = made.0;
            l.components_mut().push((name, crate::component_maker(move || made.clone())));
        }
        s.nodes[at].component = name.into();
        s.nodes[at].choices.retain(|c| !given.iter().any(|(name, _)| name == c));
        for e in s.edges.iter_mut().filter(|e| e.to.node == n.id && reads.contains(e.to.port.as_str()) && e.timing == Timing::default()) {
            e.timing = Timing::asynchronous();
        }
    }
    (out, refused)
}

/// What a node of `c` given the strategies `given` is made of with the one picked by the knob's value
/// `set`, that one's name, and the inputs strategies read; or why it is refused.
fn made(c: &Component, given: &[(&'static str, Choice)], set: f64) -> Result<(Component, &'static str, Vec<&'static str>), (Why, String)> {
    let (input, stated) = stated(c).expect("strategies stated");
    let mut all = stated.to_vec();
    for (_, s) in given {
        if all.iter().any(|t| t.name() == s.name()) {
            return Err((Why::Twice, format!("is given {s}, and it has one of that name")));
        }
        all.push(s.clone());
    }
    let listed = c;
    let mut c = listed.clone();
    c.knobs.retain(|k| !is_of(listed, k.name));
    c.knobs.extend(knobs(&all));
    if let Some(why) = crate::model::declared_twice("with the strategies given it", &c.knobs) {
        return Err((Why::Twice, why));
    }
    let own = c.inputs.len();
    for (s, port) in all.iter().flat_map(|s| s.inputs().map(move |p| (s, p))) {
        match c.inputs.iter().position(|p| p.name == port.name) {
            None => c.inputs.push(port.asynchronous()),
            // Two strategies reading one thing read it at one input.
            Some(k) if k >= own && c.inputs[k].ty == port.ty => {}
            Some(_) => return Err((Why::Twice, format!("has an input `{}`, and {s} reads another of that name", port.name))),
        }
    }
    let reads = c.inputs[own..].iter().map(|p| p.name).collect();
    c.inputs[input] = c.inputs[input].clone().strategies(all.clone());
    let value = Knobs { values: vec![(STRATEGY, set)], ..Knobs::default() };
    let chosen = crate::choice::chosen(STRATEGY, all.len(), &value).map_err(|why| (Why::Value, why))?;
    let chosen = &all[chosen];
    if !given.is_empty() {
        c.defined = Some(Defined::by((chosen.name(), given.iter().map(|g| g.1.clone()).collect::<Vec<_>>())));
    }
    let c = match c.asks.clone().filter(|_| !chosen.is_idle()) {
        Some(asks) => asks(c, chosen),
        None => c,
    };
    Ok((c, chosen.name(), reads))
}
