//! What a receiver wants of an edge that is answered back, decided by a strategy picked for its node.
//!
//! An input of such a type states strategies ([`Port::strategies`](fn@Port::strategies)), each a
//! [`Choice`] of the knob [`STRATEGY`] of its node; a pipeline gives a node one more of its own
//! ([`crate::pipeline::NodeInstance::choice`]). The knob, and the knobs of every strategy, are the
//! node's own ([`with_knobs`]). What a strategy is given and gives is the type's to say: nothing
//! here knows it. Of a generic node, one writing any type say, the type its input takes states them
//! for it ([`Port::asked_by`](fn@Port::asked_by)).
//!
//! Before all else the compiler makes every such node instance of the node listed with what runs
//! its strategies and says what the one picked wants ([`Node::asks`](field@Node::asks)), and
//! with the optional inputs they read ([`with_strategies`]): one node whichever is picked. So
//! another picked while the pipeline runs is a knob of an object beside the node instance's
//! ([`Node::beside`](field@Node::beside), [`crate::DynInstance::set_knobs`]), here and on a far
//! machine, and the node instance goes on with its state.
//!
//! A strategy that is idle ([`Choice::idle`]) wants all the edge holds: nothing says so, and nothing
//! runs for it ([`asks`]); an edge into an input the one picked does not read is not read
//! ([`leaves_unread`]). So a pipeline whose receivers all want everything is wired as if there were
//! no strategies, and is wired anew where one that asks takes the place of an idle one
//! ([`wired_alike`]).
//!
//! What a strategy reads reaches it at its own pace: an edge of the pipeline into an input of one
//! that is marked with no timing is an asynchronous one, so what makes it and the strategy are not
//! one section, and nobody waits for either.
use crate::pipeline::{BuiltPipeline, Defined, InstanceSpec, Timing};
use crate::{Choice, Node, Invalid, Knob, Library, Receiver, Why};

/// The knob of a node saying which of its strategies.
pub const STRATEGY: &str = "strategy";

/// The input of `c` that states strategies, by its index, and those.
fn stated(c: &Node) -> Option<(usize, &[Choice])> {
    c.inputs.iter().enumerate().find_map(|(i, p)| match &p.receiver {
        Some(Receiver::Strategies(all)) => Some((i, &all[..])),
        _ => None,
    })
}

/// Whether knob `knob` of `c` says which strategy, or is one's own: what it changes is what is said
/// back over an edge, never what the node gives.
pub fn is_of(c: &Node, knob: &str) -> bool {
    stated(c).is_some_and(|(_, all)| knob == STRATEGY || all.iter().any(|s| s.knobs().iter().any(|k| k.name == knob)))
}

/// The knobs of the strategies `all`.
fn knobs(all: &[Choice]) -> Vec<crate::KnobDecl> {
    crate::choice::knobs(STRATEGY, "which strategy says what of its edge the node instance wants", all)
}

/// `c` with the knobs of the strategies it states, where it has not got them.
pub(crate) fn with_knobs(mut c: Node) -> Node {
    if let Some((_, all)) = stated(&c).filter(|_| !c.knobs.iter().any(|k| k.name == STRATEGY)) {
        let own = knobs(all);
        c.knobs.extend(own);
    }
    c
}

/// The strategy of `c` numbered `value`.
fn numbered(c: &Node, value: f64) -> Option<&Choice> {
    stated(c)?.1.iter().enumerate().find(|(k, _)| *k as f64 == value).map(|s| s.1)
}

/// The number of the strategy picked for `n` as it is stated.
fn picked(n: &InstanceSpec) -> f64 {
    n.knobs.iter().rev().find(|(k, _)| k == STRATEGY).map_or(0.0, |k| k.1)
}

/// Whether node instance `n`, of `c`, says what it wants: the strategy picked for it, if it has
/// any, is not idle.
pub(crate) fn asks(n: &InstanceSpec, c: &Node) -> bool {
    numbered(c, picked(n)).is_none_or(|s| !s.is_idle())
}

/// The inputs the strategy `s` reads as it is picked: none of an idle one.
fn read_by(s: Option<&Choice>) -> Vec<&'static str> {
    s.filter(|s| !s.is_idle()).map_or(vec![], |s| s.inputs().map(|p| p.name).collect())
}

/// Whether `port` of node instance `n`, of `c`, is read by a strategy of it, and not by the one
/// picked.
pub(crate) fn leaves_unread(n: &InstanceSpec, c: &Node, port: &str) -> bool {
    let of_one = stated(c).is_some_and(|(_, all)| all.iter().any(|s| s.inputs().any(|p| p.name == port)));
    of_one && !read_by(numbered(c, picked(n))).contains(&port)
}

/// Whether a node of `c` says and reads the same edges by its strategies numbered `a` and `b`: a
/// running pipeline goes from one to the other by the knob alone.
pub(crate) fn wired_alike(c: &Node, a: f64, b: f64) -> bool {
    let wired = |v: f64| numbered(c, v).map(|s| (s.is_idle(), read_by(Some(s))));
    wired(a) == wired(b)
}

/// `pipeline` and `lib` with a node of its own for each node instance that has strategies, those
/// its pipeline gives it among them, picked as the knobs `knobs` set since it was stated say; none
/// where no node instance has any. And what is refused. Every edge stands at its index.
pub(crate) fn with_strategies(pipeline: &BuiltPipeline, lib: &Library, knobs: &[Knob]) -> (Option<(BuiltPipeline, Library)>, Vec<Invalid>) {
    let (mut out, mut refused) = (None, vec![]);
    for (at, n) in pipeline.instances.iter().enumerate() {
        let Some(c) = lib.node(&n.node) else { continue };
        // Refused itself where it is compiled: nothing is made of it.
        if stated(&c).is_none() || crate::model::receiver_misfit(&c).is_some() {
            continue;
        }
        let named = |name: &String| lib.choices().iter().find(|c| c.0 == name.as_str()).filter(|c| c.1.knob() == STRATEGY).cloned();
        let given: Vec<(&'static str, Choice)> = n.choices.iter().filter_map(named).collect();
        let set = knobs.iter().rev().find(|(id, k, _)| *id == n.id && k == STRATEGY).map(|k| k.2);
        let set = set.unwrap_or_else(|| picked(n));
        let made = match with_given(&c, &given) {
            Ok(made) => made,
            Err((why, said)) => {
                refused.push(Invalid::new(why, &n.id, said));
                continue;
            }
        };
        let (s, l) = out.get_or_insert_with(|| (pipeline.clone(), lib.clone()));
        let was = picked(&s.instances[at]);
        s.instances[at].knobs.retain(|(k, _)| k != STRATEGY || set == was);
        if set != was {
            s.instances[at].knobs.push((STRATEGY.into(), set));
        }
        refused.extend(at_their_pace(s, at, &made));
        let own: String = given.iter().map(|(name, _)| format!(", given the {name}")).collect();
        let name = crate::wire::kept(&format!("{}{own}, with its strategies", n.node));
        if l.listed(name).is_none() {
            l.nodes_mut().push((name, crate::node_maker(move || made.clone())));
        }
        let spec = &mut s.instances[at];
        spec.node = name.into();
        spec.choices.retain(|c| !given.iter().any(|(name, _)| name == c));
    }
    (out, refused)
}

/// `c`, made for the type its node is handed, with the strategies it states and those its pipeline
/// gives it (`own`); as it is where it states none and is given none.
pub(crate) fn given(c: &Node, own: &[(&'static str, Choice)]) -> Result<Node, (Why, String)> {
    match (stated(c), own) {
        (Some(_), _) => with_given(&with_knobs(c.clone()), own),
        (None, []) => Ok(c.clone()),
        (None, [(_, s), ..]) => Err((Why::Conflict, format!("is given {s}, and nothing is said back over its edge"))),
    }
}

/// The edges of `pipeline` into what the strategies of node instance `instance`, of `c`, read,
/// marked with no timing, are asynchronous ones; and why the strategy picked for the node is none
/// of them, if so.
pub(crate) fn at_their_pace(pipeline: &mut BuiltPipeline, instance: usize, c: &Node) -> Option<Invalid> {
    let all = stated(c)?.1;
    let n = &pipeline.instances[instance];
    let reads: Vec<&str> = all.iter().flat_map(|s| s.inputs().map(|p| p.name)).collect();
    for e in pipeline.edges.iter_mut().filter(|e| e.to.instance == n.id && reads.contains(&e.to.port.as_str()) && e.timing == Timing::default()) {
        e.timing = Timing::asynchronous();
    }
    let value = crate::Knobs { values: vec![(STRATEGY, picked(n))], ..crate::Knobs::default() };
    crate::choice::chosen(STRATEGY, all.len(), &value).err().map(|why| Invalid::new(Why::Value, &n.id, why))
}

/// What a node of `listed` given the strategies `given` is made of; or why it is refused.
fn with_given(listed: &Node, given: &[(&'static str, Choice)]) -> Result<Node, (Why, String)> {
    let (input, stated) = stated(listed).expect("strategies stated");
    let mut all = stated.to_vec();
    for (_, s) in given {
        if all.iter().any(|t| t.name() == s.name()) {
            return Err((Why::Twice, format!("is given {s}, and it has one of that name")));
        }
        all.push(s.clone());
    }
    let mut c = listed.clone();
    c.knobs.retain(|k| !is_of(listed, k.name));
    c.knobs.extend(knobs(&all));
    if let Some(why) = crate::model::declared_twice("with the strategies given it", &c.knobs) {
        return Err((Why::Twice, why));
    }
    let own = c.inputs.len();
    for (s, port) in all.iter().flat_map(|s| s.inputs().map(move |p| (s, p))) {
        match c.inputs.iter().position(|p| p.name == port.name) {
            None => c.inputs.push(port),
            // Two strategies reading one thing read it at one input.
            Some(k) if k >= own && c.inputs[k].ty == port.ty => {}
            Some(_) => return Err((Why::Twice, format!("has an input `{}`, and {s} reads another of that name", port.name))),
        }
    }
    c.inputs[input] = c.inputs[input].clone().strategies(all);
    if !given.is_empty() {
        c.defined = Some(Defined::by(given.iter().map(|g| g.1.clone()).collect::<Vec<_>>()));
    }
    Ok(match c.asks.clone() {
        Some(asks) => asks(c),
        None => c,
    })
}
