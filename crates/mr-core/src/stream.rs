//! Serialization: how a value of a type becomes a raw stream of bytes and is read back, stated by
//! the type ([`Way`]), and the two generic node instances calling it.
//!
//! **What a type states.** Any number of ways, each of a name of its own, on its port
//! ([`Port::streams`]): what it writes, how it reads that back or why it cannot, its knobs, what
//! it loses, and what it makes of a stream some of whose pieces are missing. A type with a stored
//! form has one way without stating it, first of all ([`STORED`]): the words by which its values
//! cross devices.
//!
//! **The stream.** It begins with its type, its way and the values of the way's knobs ([`header`]),
//! then says how many bytes follow; a stream is whole words of four bytes, zeros filling the last,
//! so its words are its stored form as they stand. Bytes do not say what they are, so whoever reads one back
//! names all three, and one beginning with others is refused saying which ([`Streaming::read`]).
//!
//! **What a pipeline states.** A node instance `write` ([`GENERIC`]) takes a value on `value` and
//! gives its stream on `stream`; a node instance `read` takes a stream and gives the value, of the
//! type the pipeline names ([`crate::pipeline::NodeInstance::of`]). Both are made for that type
//! ([`crate::split::typed`]), by what it states alone. Which way is their knob [`WAY`], whose modes
//! are the ways of the type, and the knobs of the ways are the node instance's own; those of a way
//! not chosen do nothing. A type of no way is refused by name: an open function holds no data, and
//! a type of members is written a member at a time. A value is written without the parts its type
//! gives on demand.
//!
//! **A pipeline's own way.** A way is a choice of the knob ([`crate::choice`]), so a pipeline gives
//! one node instance one its type does not state: `.choice(way::<Mine>())`. It is one more mode of
//! that node instance's knob, after the type's. Refused by name: one the type states, one naming a
//! knob the node instance has, one turning values of another type, one given a node instance that
//! is no `write` and no `read`.
use crate::model::stream::Turning;
pub use crate::model::stream::{STORED, Stream, Streaming, WAY, Way, port, way};
use crate::split::bare;
use crate::pipeline::{BuiltPipeline, Defined};
use crate::wire::kept;
use crate::{Access, Choice, Node, Domain, DynInstance, FnDecl, Io, KnobDecl, Knobs, Library, Out, Port, Read, Why, Write};

/// A way with the port of the type whose values it turns, or why it turns none.
pub(crate) type Turned = Result<(Port, Streaming), String>;

/// The ways the pipeline of `pipeline` gives node instances of its own ([`way`]), each by its name
/// in `lib`, once per type whose values it turns, with that type as an input node's port of it; or,
/// by the node instance, why it turns none there, as the pipeline is refused for.
pub(crate) fn given(pipeline: &BuiltPipeline, lib: &Library) -> Vec<(String, Turned)> {
    let types = crate::input::stored_types(lib);
    let mut out: Vec<(String, Turned)> = vec![];
    for n in pipeline.instances.iter().filter(|n| !n.choices.is_empty()) {
        let generic = GENERIC.contains(&n.node.as_str()) && crate::split::untyped(n, lib);
        let made = generic.then(|| crate::split::node_of(pipeline, lib, &n.id)).flatten();
        let value = made.and_then(|c| c.inputs.into_iter().chain(c.outputs).find(|p| p.name == VALUE));
        let ty = value.and_then(|v| types.iter().map(|t| &t.1).find(|p| p.typed() == v.typed()));
        for name in &n.choices {
            let choice = lib.choices().iter().find(|c| c.0 == name.as_str()).map(|c| &c.1);
            if choice.is_some_and(|c| c.knob() != WAY) {
                continue;
            }
            let turns = |p: &&Port| choice.and_then(|c| c.does::<Turning>()?.of).is_some_and(|of| of.0 == p.ty);
            match (ty.filter(turns), choice) {
                (Some(p), Some(c)) => {
                    let known = |(m, g): &(String, Turned)| m == name && g.as_ref().is_ok_and(|g| g.0.typed() == p.typed());
                    if !out.iter().any(known) {
                        out.push((name.clone(), Ok((p.clone(), Streaming(c.clone())))));
                    }
                }
                _ => out.push((name.clone(), Err(format!("the node instance `{}` it is given has no value it turns", n.id)))),
            }
        }
    }
    out
}

/// The generic node instances, by the name a node instance is given as its node; a library's own
/// node of the name goes before.
pub(crate) const GENERIC: [&str; 2] = [WRITE, READ];
pub(crate) const WRITE: &str = "write";
pub(crate) const READ: &str = "read";

/// Their ports.
pub(crate) const VALUE: &str = "value";
const STREAM: &str = "stream";

/// The knobs a generic node instance of the type of `port` has: which way, and those of every way.
pub fn knobs(port: &Port) -> Vec<KnobDecl> {
    let ways: Vec<Choice> = port.ways().into_iter().map(|w| w.0).collect();
    crate::choice::knobs(WAY, "which of the ways its type states turns a value into a stream and back", &ways)
}

/// `of` with the ways `own` its node instance is given following those its type states; and why
/// each that cannot be is refused. One of a name there already is left out.
fn with_own(of: &Port, own: &[Choice]) -> (Port, Vec<(Why, String)>) {
    let (mut all, mut wrong) = (of.clone(), vec![]);
    for c in own {
        if all.ways().iter().any(|w| w.name() == c.name()) {
            wrong.push((Why::Twice, format!("is given {c}, and one of that name is stated already for `{}`", of.category_name())));
            continue;
        }
        let turns = c.does::<Turning>().and_then(|t| t.of).filter(|t| t.0 != of.ty);
        if let Some((_, name)) = turns {
            wrong.push((Why::TypeMismatch, format!("is given {c}, which turns values of `{name}`, and its value is `{}`, of `{}`", of.category_name(), of.ty_name)));
        }
        let said = format!("with {c} given it");
        all.streamings.push(Streaming(c.clone()));
        wrong.extend(crate::model::declared_twice(&said, &knobs(&all)).map(|why| (Why::Twice, why)));
    }
    (all, wrong)
}

/// Why a value of the type of `port` is neither written nor read.
fn no_way(port: &Port) -> String {
    let why = port.unsent().unwrap_or("it has no stored form");
    format!("`{}` states no way into a raw stream and back: {why}", port.category_name())
}

/// A generic node instance's node, by its name.
type Made = (&'static str, Node);

/// The node of the generic node instance `word` for values of the type of `of`, run by any native
/// API of `lib`, its node instance given the choices `own`, each by its name in the library; or
/// none, and what is refused. What it takes and gives states the ways of the type alone: its own
/// are no other's.
pub(crate) fn node(word: &str, of: &Port, own: &[(&'static str, Choice)], lib: &Library) -> (Option<Made>, Vec<(Why, String)>) {
    if of.ways().is_empty() {
        return (None, vec![(Why::Part, no_way(of))]);
    }
    let (strategies, ways): (Vec<_>, Vec<_>) = own.iter().partition(|c| c.1.knob() == crate::strategy::STRATEGY);
    let given: Vec<Choice> = ways.iter().map(|c| c.1.clone()).collect();
    let (held, mut wrong) = with_own(of, &given);
    let (value, stream) = (bare(of, VALUE), port(STREAM));
    let writes = word == WRITE;
    let (doc, input, output, function) = match writes {
        true => ("Writes a value as a raw stream, by a way its type states.", value, stream, WRITE),
        false => ("Reads a value back from the raw stream it was written as.", stream, value.handed_on(), READ),
    };
    let c = Node {
        inputs: vec![input],
        outputs: vec![output],
        knobs: knobs(&held),
        functions: vec![FnDecl {
            reads: vec![Read::Input { input: 0, how: Access::AtAny }],
            writes: vec![Write::Output { port: 0, how: Out::One }],
            apis: lib.native_apis(),
            ..FnDecl::new(function, Domain::Once)
        }],
        doc,
        ..Node::new(crate::instance_maker(move |k| Box::new(Generic { port: held.clone(), knobs: k.clone(), writes })))
    }
    .asking();
    let strategies: Vec<(&'static str, Choice)> = strategies.into_iter().cloned().collect();
    let c = match crate::strategy::given(&c, &strategies) {
        Ok(c) => Node { defined: (!own.is_empty()).then(|| Defined::by(own.iter().map(|c| c.1.clone()).collect::<Vec<_>>())), ..c },
        Err(why) => {
            wrong.push(why);
            c
        }
    };
    let with: String = own.iter().map(|(name, _)| format!(", {name}")).collect();
    (Some((kept(&format!("{word} of {}{with}", of.ty_name)), c)), wrong)
}

/// A generic node instance: writes values of the type of `port`, or reads them back.
struct Generic {
    /// With the ways its node instance is given.
    port: Port,
    knobs: Knobs,
    writes: bool,
}

impl DynInstance for Generic {
    fn call(&mut self, _: usize, io: &mut Io) {
        let ways = self.port.ways();
        let by = match crate::choice::chosen(WAY, ways.len(), &self.knobs) {
            Ok(k) => &ways[k],
            Err(why) => crate::refuse(format!("`{}` {why}", self.port.category_name())),
        };
        if self.writes {
            let v = io.value(0).expect("a value bound");
            // Its writer's holds every part some reader reads; what is written, none.
            let narrowed = match (io.stored_in[0], self.port.stored) {
                (Some(gives), Some(takes)) => gives.handed_as(&takes, v),
                _ => None,
            };
            let stream = by.write(&self.port, narrowed.as_ref().unwrap_or(v), &self.knobs);
            io.put(0, stream);
        } else {
            match by.read(&self.port, io.input::<Stream>(0).bytes(), &[], &self.knobs) {
                Ok(v) => io.put_value(0, v),
                Err(why) => crate::refuse(why),
            }
        }
    }
}
