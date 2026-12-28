//! What the two sides of an edge say to each other, where the edge's type is answered back
//! ([`Port::back`]): its receivers what they want, its source what it gives.
//!
//! Each side says it by an output of its own node ([`Port::says`]) and hears the other's by an
//! optional input ([`Port::hears`]); no compiled pipeline needs to wire them, and no edge of the
//! pipeline carries what is asked. Over every edge whose receivers all say something ([`carried`]):
//!
//! - *Back.* What a receiver says is a request standing at the source's end
//!   ([`super::standing`]): the outputs saying it are read after each run of their section, and
//!   the source hears the request, what several say made one, by an input node the system gives
//!   its hearing input ([`asked_of`]), as the next run of its section begins. So within one section
//!   it is heard in the run after, and across sections, far machines and processes whenever the
//!   source's side runs, which it does for a request another section made. An input node of the
//!   compiled pipeline has nobody in the pipeline to hear it: its source does
//!   ([`crate::CompiledPipeline::source`]).
//! - *Forward.* What the source says reaches each receiver hearing it with the value it is said of,
//!   in the same run and, over an asynchronous edge, in the same place of the queue. An input
//!   node's is an input node of its own beside it ([`told`]), given with the next value set there
//!   ([`crate::CompiledPipeline::set_input`]). A pipeline may hand it to any other input of its
//!   type too, as it does what a node says: by the output [`TOLD_PORT`] of the input node,
//!   or that of the member it is said of ([`wired`]).
//!
//! A receiver with strategies that says nothing wants all, and so all is wanted of its edge,
//! whatever the others want: nothing is said over it, and the source gives all. A passive reader
//! wants nothing of its own and says nothing. So a pipeline where nobody asks for less than all is
//! compiled as if no type were answered back: nothing is added to it, and nothing runs for it.
//!
//! What is a state and what is wanted are the type's own: nothing here knows either.
//!
//! Not yet: over a gated edge, or an iterated one: refused by name.
use crate::model::is_at;
use crate::pipeline::{BuiltPipeline, EdgeSpec, End, INPUT_PORT, InputSpec, InstanceSpec, TOLD_PORT, Timing};
use crate::{Node, Invalid, Library, Port, Receiver, Why};

/// What [`told`], [`asked_of`] and the name of an output a request is said by begin with: no
/// beginnings of a name of a pipeline's, which are words.
const TOLD: &str = "told of ";
const ASKED: &str = "asked of ";
const SAID: &str = "said to ";

/// The input node given what the source of input node `input` says with its values: a pipeline as
/// compiled ([`crate::members::as_compiled`]) has it where less than all is wanted of `input`, so
/// it tells whatever feeds that so before the first value. Set where nobody hears it
/// ([`crate::CompiledPipeline::set_input`]), it is refused no more than a word nobody listens to.
pub fn told(input: &str) -> String {
    format!("{TOLD}{input}")
}

/// The input node whose values input node `input` says something of ([`told`]), if it does.
pub fn told_of(input: &str) -> Option<&str> {
    input.strip_prefix(TOLD)
}

/// The input node by which the input `hears` of a node hears what is asked of the node: the
/// system's own, set by nobody else.
fn asked_of(hears: &End) -> String {
    format!("{ASKED}{hears}")
}

/// Whether input node `input` is one by which a node hears what is asked of it ([`asked_of`]).
pub(crate) fn is_asked(input: &str) -> bool {
    input.starts_with(ASKED)
}

/// The node saying what it wants by the output named `name` ([`BuiltPipeline::back`]).
pub(crate) fn said_by(name: &str) -> Option<&str> {
    Some(name.strip_prefix(SAID)?.rsplit_once(" by ")?.1.rsplit_once('.')?.0)
}

/// Whether an edge into `end`, of a node of `c`, tells the node what is asked of it: what a receiver
/// says back to its source, whoever wired it.
pub(crate) fn hears(end: &End, c: &Node) -> bool {
    let over = || c.inputs.iter().find(|p| p.name == end.port)?.hears;
    over().is_some_and(|named| c.outputs.iter().any(|p| p.name == named))
}

/// Per input node of `pipeline` read asynchronously with what is said of its values, the two: of
/// one part, so that whoever reads both takes them together.
pub(crate) fn with_told(pipeline: &BuiltPipeline) -> Vec<crate::asynchronous::Together> {
    let apart = |i: &&InputSpec| pipeline.edges.iter().any(|e| e.from.instance == i.name && e.timing.is_asynchronous());
    let told = pipeline.inputs.iter().filter(apart).filter_map(|i| Some((i, told_of(&i.name)?)));
    told.map(|(i, of)| (None, vec![of.to_string(), i.name.clone()])).collect()
}

/// The output of `c`, of the type of `of`, said over its port `port`.
fn said<'c>(c: &'c Node, port: &str, of: &Port) -> Option<&'c Port> {
    c.outputs.iter().find(|p| p.ty == of.ty && p.says.is_some_and(|named| is_at(named, port)))
}

/// The input of `c`, of the type of `of`, hearing what is said over its port `port`.
fn heard<'c>(c: &'c Node, port: &str, of: &Port) -> Option<&'c Port> {
    c.inputs.iter().find(|p| p.ty == of.ty && p.hears.is_some_and(|named| is_at(named, port)))
}

/// A receiver of an edge that says something back.
struct Asker {
    /// Its edge, by its index.
    edge: usize,
    /// The output it says it by, and the input it hears the source by, if any.
    says: End,
    hears: Option<End>,
}

/// Carries, in `pipeline` (its members traced), what the sources of its edges say forward to their
/// receivers, and gives what the receivers say back its ends (see the module's documentation):
/// per source that hears, an input node the request standing is heard by, and per receiver the
/// output it says it by, named in [`BuiltPipeline::back`]; per edge added, `of` is given the edge
/// it is said over, as that is of. What is refused: what is said over an edge gated or iterated,
/// and what several say of a type not stating how they are one. Nothing is changed where nobody
/// says anything back, nor in a far machine's part of a pipeline.
pub(crate) fn carried(pipeline: &mut BuiltPipeline, of: &mut Vec<usize>, lib: &Library) -> Vec<Invalid> {
    let mut refused = vec![];
    let speaks = |n: &InstanceSpec| lib.node(&n.node).is_some_and(|c| c.outputs.iter().any(|p| p.says.is_some()));
    if pipeline.given.is_some() || !pipeline.instances.iter().any(speaks) {
        return refused;
    }
    let declared: Vec<Option<Node>> = pipeline.instances.iter().map(|n| lib.node(&n.node)).collect();
    // Of the node instance `end` is of: its declaration, and with the members its ports hold.
    let instance = |pipeline: &BuiltPipeline, end: &End| {
        let n = pipeline.instances.iter().position(|n| n.id == end.instance)?;
        Some((declared[n].clone()?, crate::parts::node(lib, pipeline, &pipeline.instances[n])?))
    };
    let mut sources: Vec<(End, Port, Vec<Asker>)> = vec![];
    let mut whole: Vec<End> = vec![];
    for (k, e) in pipeline.edges.iter().enumerate().filter(|(_, e)| !pipeline.refused.contains(&e.to)) {
        let Some((c, held)) = instance(pipeline, &e.to) else { continue };
        let Some(back) = held.inputs.iter().find(|p| p.name == e.to.port).and_then(|p| p.back.port()) else { continue };
        let stated = c.inputs.iter().find(|p| is_at(p.name, &e.to.port)).and_then(|p| p.receiver.clone());
        if !matches!(stated, Some(Receiver::Strategies(_))) {
            continue;
        }
        let back = back(crate::PortRole::of(INPUT_PORT));
        let at = |p: &Port| End { instance: e.to.instance.clone(), port: p.name.into() };
        let asks = pipeline.instances.iter().any(|n| n.id == e.to.instance && crate::strategy::asks(n, &c));
        let Some(says) = said(&c, &e.to.port, &back).map(at).filter(|_| asks) else {
            whole.push(e.from.clone());
            continue;
        };
        let asker = Asker { edge: k, says, hears: heard(&c, &e.to.port, &back).map(at) };
        match sources.iter_mut().find(|s| s.0 == e.from) {
            Some(s) => s.2.push(asker),
            None => sources.push((e.from.clone(), back, vec![asker])),
        }
    }
    sources.retain(|s| !whole.contains(&s.0));
    for (from, back, askers) in sources {
        let unbuilt: Vec<Invalid> = askers.iter().filter_map(|a| not_built(pipeline, &pipeline.edges[a.edge], &back)).collect();
        if !unbuilt.is_empty() {
            refused.extend(unbuilt);
            continue;
        }
        // With the value it is said of: as that arrives.
        let timing = |edge: usize| match &pipeline.edges[edge].timing {
            Timing::InRun { .. } => Timing::default(),
            marked => marked.clone(),
        };
        let hearing: Vec<(usize, Timing, End)> = askers.iter().filter_map(|a| Some((a.edge, timing(a.edge), a.hears.clone()?))).collect();
        let hearing: Vec<_> = hearing.into_iter().filter(|h| !bound(pipeline, &h.2)).collect();
        let mut says: Vec<End> = vec![];
        for a in &askers {
            if !says.contains(&a.says) {
                says.push(a.says.clone());
            }
        }
        let (mut tells, mut end) = (None, None);
        if pipeline.inputs.iter().any(|i| i.name == from.instance) {
            end = Some(from.instance.clone());
            tells = Some(telling(pipeline, &from.instance, &back));
        } else if let Some((c, _)) = instance(pipeline, &from) {
            let at = |p: &Port| End { instance: from.instance.clone(), port: p.name.into() };
            tells = said(&c, &from.port, &back).map(at);
            let hears = heard(&c, &from.port, &back).map(at).filter(|h| !bound(pipeline, h));
            if let Some(hears) = hears {
                let unjoined = match (says.len(), back.together, back.stored) {
                    (_, _, None) => Some(format!("a receiver of it says {} back, whose type has no stored form to stand in", back.category_name())),
                    (2.., None, _) => Some(format!("{} receivers of it say {} back, whose type does not state how those of several are one (`Port::together`)", says.len(), back.category_name())),
                    _ => None,
                };
                if let Some(why) = unjoined {
                    refused.push(Invalid::new(Why::Part, &from, why));
                    continue;
                }
                let name = asked_of(&hears);
                pipeline.inputs.push(InputSpec { name: name.clone(), ty: back.category_name(), fields: vec![], knobs: vec![], places: Default::default() });
                add(pipeline, of, askers[0].edge, End { instance: name.clone(), port: INPUT_PORT.into() }, hears, Timing::default());
                end = Some(name);
            }
        }
        if let Some(end) = end {
            for says in says {
                let name = format!("{SAID}{end} by {says}");
                if !pipeline.back.iter().any(|b| b.1 == name) {
                    pipeline.outputs.push((name.clone(), says));
                    pipeline.back.push((end.clone(), name));
                }
            }
        }
        if let Some(tells) = tells {
            for (edge, timing, to) in hearing {
                add(pipeline, of, edge, tells.clone(), to, timing);
            }
        }
    }
    refused
}

/// The end giving what is told of the value of input node `input`, `back` being its type: of the
/// input node [`told`] of `pipeline`, added where it is not there yet.
fn telling(pipeline: &mut BuiltPipeline, input: &str, back: &Port) -> End {
    let name = told(input);
    if !pipeline.inputs.iter().any(|i| i.name == name) {
        pipeline.inputs.push(InputSpec { name: name.clone(), ty: back.category_name(), fields: vec![], knobs: vec![], places: Default::default() });
    }
    End { instance: name, port: INPUT_PORT.into() }
}

/// The members of `port` whose type is answered back, or itself, each with what is said back.
fn answered(port: &Port) -> Vec<(&'static str, Port)> {
    if let Some(back) = port.back.port() {
        return vec![(port.name, back(crate::PortRole::of(INPUT_PORT)))];
    }
    let members = port.parts.as_ref().filter(|p| p.members).map_or(0, |p| p.parts.len());
    (0..members).flat_map(|k| answered(&port.member(k))).collect()
}

/// `pipeline` with each end naming what an input node's source tells ([`TOLD_PORT`], of a member of
/// its value that member's: `told.MEMBER`) that of the input node given it ([`told`]), which every
/// stage after this takes as any input node; none where no end names it. Refused: of an input node
/// whose type is not answered back, of a member that is not there or not answered back, and of none
/// where several are.
pub(crate) fn wired(pipeline: &BuiltPipeline, lib: &Library) -> (Option<BuiltPipeline>, Vec<Invalid>) {
    let ends = pipeline.edges.iter().map(|e| &e.from).chain(pipeline.outputs.iter().map(|o| &o.1));
    let ends: Vec<&End> = ends.chain(pipeline.groups.iter().flat_map(|g| &g.members).map(|m| &m.1)).filter(|e| is_at(TOLD_PORT, &e.port)).collect();
    let (mut out, mut refused) = (None, vec![]);
    for i in pipeline.inputs.iter().filter(|i| ends.iter().any(|e| e.instance == i.name)) {
        // A type the library has not is refused where the input nodes are made.
        let Ok(port) = crate::input::stored_type(lib, &i.ty) else { continue };
        let out = out.get_or_insert_with(|| pipeline.clone());
        let all = answered(&port);
        let mut named: Vec<&End> = ends.iter().copied().filter(|e| e.instance == i.name).collect();
        named.sort_by_key(|e| &e.port);
        named.dedup();
        for named in named {
            let from = match said_of(&all, named, &i.ty) {
                Ok((member, back)) => telling(out, &member.replacen(INPUT_PORT, &i.name, 1), back),
                Err((why, said)) => {
                    refused.push(Invalid::new(why, named, said));
                    out.refused.extend(out.edges.iter().filter(|e| e.from == *named).map(|e| e.to.clone()));
                    continue;
                }
            };
            let ends = out.edges.iter_mut().map(|e| &mut e.from).chain(out.outputs.iter_mut().map(|o| &mut o.1));
            ends.chain(out.groups.iter_mut().flat_map(|g| &mut g.members).map(|m| &mut m.1)).filter(|e| **e == *named).for_each(|e| *e = from.clone());
        }
    }
    (out, refused)
}

/// Which of the members `all` answered back ([`answered`]) of a value of type `ty` the end `named`
/// says it is told of: the one it names, or the only one; else why none.
fn said_of<'m>(all: &'m [(&'static str, Port)], named: &End, ty: &str) -> Result<&'m (&'static str, Port), (Why, String)> {
    // The members by their paths in the value, as the end says one.
    let path = |of: &str| of.split_once('.').map(|(_, path)| path.to_string());
    let list = || all.iter().filter_map(|m| path(m.0)).map(|m| format!("`{m}`")).collect::<Vec<_>>().join(", ");
    match (path(&named.port), all) {
        (_, []) => Err((Why::Unknown, format!("`{ty}` is not answered back: nothing is told of its values"))),
        (None, [one]) => Ok(one),
        (None, _) => Err((Why::Conflict, format!("several members of `{ty}` are answered back ({}): it says of which it is told", list()))),
        (Some(member), _) => all.iter().find(|m| path(m.0).as_ref() == Some(&member)).ok_or_else(|| {
            let there = if list().is_empty() { "it has no members".to_string() } else { format!("those that are: {}", list()) };
            (Why::Unknown, format!("`{ty}` has no member `{member}` that is answered back ({there})"))
        }),
    }
}

/// Whether an edge of `pipeline` enters input `end`: the pipeline's own says what it hears.
fn bound(pipeline: &BuiltPipeline, end: &End) -> bool {
    pipeline.edges.iter().any(|e| e.to == *end)
}

/// The edge `from` to `to`, arriving as `timing` says, joins those of `pipeline`, said over edge
/// `over`, of which it is in `of`.
fn add(pipeline: &mut BuiltPipeline, of: &mut Vec<usize>, over: usize, from: End, to: End, timing: Timing) {
    pipeline.edges.push(EdgeSpec { from, to, timing, gates: vec![], observe: None, places: Default::default() });
    of.push(of[over]);
}

/// Why nothing is said back over `e`, `back` being what would be, if it is so marked.
fn not_built(pipeline: &BuiltPipeline, e: &EdgeSpec, back: &Port) -> Option<Invalid> {
    let how = match &e.timing {
        Timing::Iterated => "an iterated edge",
        _ if !e.gates.is_empty() => "a gated edge",
        _ => return None,
    };
    let why = format!("{} is said back by `{}` over {how}: not built; mark it neither", back.category_name(), e.to.instance);
    Some(Invalid::new(Why::NotBuilt, pipeline.edge_said(e), why))
}
