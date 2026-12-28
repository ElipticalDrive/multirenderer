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
use std::any::{Any, TypeId};
use std::marker::PhantomData;
use std::ops::Range;
use std::sync::Arc;

use crate::split::bare;
use crate::pipeline::{BuiltPipeline, Defined};
use crate::wire::kept;
use crate::{Access, Category, Choice, Node, Domain, DynInstance, Field, FnDecl, Io, KnobDecl, Knobs, Library, Number, Out, Port, Read, Stored, Value, Why, Write};

/// A way of turning values of a type into a raw stream and back, stated once by the type, or by a
/// pipeline for a node instance of its own ([`way`]).
pub trait Way: 'static {
    /// Its name, one of its own among the ways of its type: a mode of the knob [`WAY`].
    const NAME: &'static str;
    /// Its parameters, knobs of the node instance calling it; no two ways of a type name one alike.
    const KNOBS: &'static [KnobDecl] = &[];
    /// The most rounding steps, in the type's own measure ([`crate::Element::MEASURE`]), a number of a
    /// value read back may lie from the one written; `None`: it is the value written.
    const LOSES: Option<u64> = None;
    /// The value an edge of the type carries.
    type Value: Any + Send + Sync;
    /// `v` as bytes, at the values `knobs` of its knobs.
    fn write(v: &Self::Value, knobs: &Knobs) -> Vec<u8>;
    /// The value whose bytes, written at the same values of its knobs, are `bytes`, or why they are
    /// those of none.
    fn read(bytes: &[u8], knobs: &Knobs) -> Result<Self::Value, String>;
    /// What it makes of a stream missing the pieces `missing` (never empty, ascending, their
    /// places among the bytes it wrote): `bytes` are those there, what stands at a missing place
    /// among them meaning nothing. A way not stating otherwise refuses it.
    fn read_lacking(_bytes: &[u8], missing: &[Range<usize>], _knobs: &Knobs) -> Result<Self::Value, String> {
        let all: Vec<String> = missing.iter().map(|m| format!("{} to {}", m.start, m.end)).collect();
        Err(format!("the stream is cut short: its bytes {} are missing", all.join(", ")))
    }
}

/// The name of the way every stored form gives.
pub const STORED: &str = "stored";

/// The knob of the generic node instances saying which way.
pub const WAY: &str = "way";

/// The way `W` as a choice a pipeline gives a `write` or a `read`
/// ([`crate::pipeline::NodeInstance::choice`]).
pub fn way<W: Way>() -> Choice {
    Streaming::of::<W>().0
}

/// A way of a type as its ports carry it, the choice ([`Choice`]) of the knob [`WAY`]: its own
/// [`Way`], or its stored form.
#[derive(Clone, Debug, PartialEq)]
pub struct Streaming(Choice);

/// What a [`Streaming`] does.
struct Turning {
    loses: Option<u64>,
    /// The type of the values it turns, and its name; none: its port's.
    of: Option<(TypeId, &'static str)>,
    by: Box<dyn Turns>,
}

impl Streaming {
    /// The way `W`.
    pub fn of<W: Way>() -> Streaming {
        let of = Some((TypeId::of::<W::Value>(), std::any::type_name::<W::Value>()));
        Streaming(Choice::new::<W>(WAY, W::NAME, W::KNOBS, Turning { loses: W::LOSES, of, by: Box::new(Own::<W>(PhantomData)) }))
    }
    /// The way every stored form gives: its words, the low byte of each first.
    pub(crate) fn as_stored(stored: Stored) -> Streaming {
        Streaming(Choice::new::<AsStored>(WAY, STORED, &[], Turning { loses: None, of: None, by: Box::new(stored) }))
    }
    /// Its name among those of its type ([`Way::NAME`]).
    pub fn name(&self) -> &'static str {
        self.0.name()
    }
    /// Its parameters ([`Way::KNOBS`]).
    pub fn knobs(&self) -> &'static [KnobDecl] {
        self.0.knobs()
    }
    /// What it loses ([`Way::LOSES`]).
    pub fn loses(&self) -> Option<u64> {
        self.turning().loses
    }
    fn turning(&self) -> &Turning {
        self.0.does().unwrap_or_else(|| crate::refuse(format!("{} runs in its pipeline's worker only", self.0)))
    }
    /// The value `v` of the type of `port` as a stream, at the values `knobs` give its knobs.
    pub fn write(&self, port: &Port, v: &Value, knobs: &Knobs) -> Stream {
        let body = self.turning().by.write(v, knobs);
        let mut out = self.header(port, knobs);
        out.extend((body.len() as u64).to_le_bytes());
        out.extend(body);
        Stream::new(out)
    }
    /// The value of the type of `port` that `stream` is of, written by this way at the values
    /// `knobs` give its knobs, or why it is none; `missing`: the places of the stream, ascending, not
    /// there, beside what lies past its end where it is shorter than it says.
    pub fn read(&self, port: &Port, stream: &[u8], missing: &[Range<usize>], knobs: &Knobs) -> Result<Value, String> {
        let head = self.header(port, knobs);
        let begins = head.len() + 8;
        let there = missing.first().map_or(stream.len(), |m| m.start.min(stream.len()));
        if there < begins && head.starts_with(&stream[..there.min(head.len())]) {
            return Err(format!("the stream is cut short: only {there} bytes of its header are there"));
        }
        if !stream.starts_with(&head) {
            return Err(self.other_header(port, stream, knobs));
        }
        let after = &stream[begins..];
        let stated = u64::from_le_bytes(stream[head.len()..begins].try_into().expect("eight bytes"));
        let whole = usize::try_from(stated).map_err(|_| format!("the stream says {stated} bytes follow its header"))?;
        if after.len().saturating_sub(whole) >= FOUR {
            return Err(format!("the stream goes on: {} bytes follow its header, which says {whole}", after.len()));
        }
        let body = &after[..whole.min(after.len())];
        let mut lacking: Vec<Range<usize>> = missing.iter().map(|m| m.start - begins..(m.end - begins).min(body.len())).collect();
        lacking.push(body.len()..whole);
        lacking.retain(|m| !m.is_empty());
        if lacking.is_empty() { self.turning().by.read(body, knobs) } else { self.turning().by.read_lacking(body, &lacking, knobs) }
    }
    /// What a stream of it begins with: the type of `port`, its name, and each of its knobs with
    /// the value `knobs` gives it.
    fn header(&self, port: &Port, knobs: &Knobs) -> Vec<u8> {
        let mut out = vec![];
        let text = |out: &mut Vec<u8>, t: &str| {
            out.extend((t.len() as u32).to_le_bytes());
            out.extend(t.as_bytes());
            fill(out);
        };
        text(&mut out, &type_said(port));
        text(&mut out, self.name());
        out.extend((self.knobs().len() as u32).to_le_bytes());
        for k in self.knobs() {
            text(&mut out, k.name);
            out.extend(knobs.get(k.name).to_le_bytes());
        }
        out
    }
    /// Why `stream`, which does not begin with this way's header, is not read: what it begins with
    /// in place of what is asked.
    fn other_header(&self, port: &Port, stream: &[u8], knobs: &Knobs) -> String {
        let Some((ty, way, values)) = Said(stream).header() else {
            return "the stream begins with no header: its type, its way and the way's knobs".into();
        };
        let asked = type_said(port);
        if ty != asked {
            return format!("the stream is of `{ty}`, and `{asked}` is to be read");
        }
        if way != self.name() {
            return format!("the stream is written by the way `{way}`, and is to be read by `{}`", self.name());
        }
        let differs = values.iter().zip(self.knobs()).find(|((n, v), k)| n != k.name || v.to_bits() != knobs.get(k.name).to_bits());
        match differs {
            Some(((n, v), k)) => format!("the stream is written at `{n}` {v}, and is to be read at `{}` {}", k.name, knobs.get(k.name)),
            None => format!("the stream states {} knobs of the way `{way}`, which has {}", values.len(), self.knobs().len()),
        }
    }
}

/// The type of `port` as a stream names it: its category, and the parts its values hold.
fn type_said(port: &Port) -> String {
    let parts = port.parts.as_ref().map_or(&[][..], |p| p.parts);
    let held: Vec<&str> = parts.iter().enumerate().filter(|(k, _)| port.held >> k & 1 == 1).map(|(_, p)| p.name).collect();
    if held.is_empty() { port.category_name() } else { format!("{} holding {}", port.category_name(), held.join(", ")) }
}

/// What is left to read of a stream's header.
struct Said<'a>(&'a [u8]);

/// What a stream begins with: its type, its way and the way's knobs with their values.
type Header = (String, String, Vec<(String, f64)>);

impl Said<'_> {
    fn header(mut self) -> Option<Header> {
        let (ty, way, count) = (self.text()?, self.text()?, self.number()?);
        // Grown as it is read: the count may be any number.
        let mut values = vec![];
        for _ in 0..count {
            let name = self.text()?;
            values.push((name, f64::from_le_bytes(self.take(8)?.try_into().ok()?)));
        }
        Some((ty, way, values))
    }
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let (now, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(now)
    }
    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn text(&mut self) -> Option<String> {
        let n = self.number()?;
        let text = self.take((n as usize).checked_next_multiple_of(FOUR)?)?;
        String::from_utf8(text[..n as usize].to_vec()).ok()
    }
}

/// What a [`Streaming`] does, over values whose type is not known.
trait Turns: Send + Sync {
    fn write(&self, v: &Value, knobs: &Knobs) -> Vec<u8>;
    fn read(&self, bytes: &[u8], knobs: &Knobs) -> Result<Value, String>;
    fn read_lacking(&self, bytes: &[u8], missing: &[Range<usize>], knobs: &Knobs) -> Result<Value, String>;
}

/// As the type's own [`Way`] says.
struct Own<W>(PhantomData<fn() -> W>);

impl<W: Way> Turns for Own<W> {
    fn write(&self, v: &Value, knobs: &Knobs) -> Vec<u8> {
        W::write(v.downcast_ref().expect("a value of the type written"), knobs)
    }
    fn read(&self, bytes: &[u8], knobs: &Knobs) -> Result<Value, String> {
        Ok(Box::new(W::read(bytes, knobs)?))
    }
    fn read_lacking(&self, bytes: &[u8], missing: &[Range<usize>], knobs: &Knobs) -> Result<Value, String> {
        Ok(Box::new(W::read_lacking(bytes, missing, knobs)?))
    }
}

/// The stored form as a [`Way`]: the one its values cross devices in.
struct AsStored;

impl Way for AsStored {
    const NAME: &'static str = STORED;
    type Value = Vec<u32>;
    fn write(words: &Vec<u32>, _: &Knobs) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }
    fn read(bytes: &[u8], _: &Knobs) -> Result<Vec<u32>, String> {
        let (words, rest) = bytes.as_chunks::<4>();
        match rest.is_empty() {
            true => Ok(words.iter().map(|w| u32::from_le_bytes(*w)).collect()),
            false => Err(format!("{} bytes are no whole words", bytes.len())),
        }
    }
}

impl Turns for Stored {
    fn write(&self, v: &Value, knobs: &Knobs) -> Vec<u8> {
        AsStored::write(&(self.upload)(v), knobs)
    }
    fn read(&self, bytes: &[u8], knobs: &Knobs) -> Result<Value, String> {
        let words = AsStored::read(bytes, knobs)?;
        if !words.len().is_multiple_of(self.words) {
            return Err(format!("{} words are no whole elements of {}", words.len(), self.words));
        }
        Ok((self.download)(&words, None, self.held))
    }
    fn read_lacking(&self, bytes: &[u8], missing: &[Range<usize>], knobs: &Knobs) -> Result<Value, String> {
        Err(AsStored::read_lacking(bytes, missing, knobs).expect_err("words are read whole"))
    }
}

/// The bytes of a word: a stream has a whole number of them.
const FOUR: usize = 4;

/// Fills the last word of `bytes` with zeros.
fn fill(bytes: &mut Vec<u8>) {
    bytes.resize(bytes.len().next_multiple_of(FOUR), 0);
}

/// A raw stream, what a `write` gives and a `read` takes: bytes, whatever they are of, a whole
/// number of words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stream(Arc<Vec<u8>>);

impl Stream {
    /// The stream of `bytes`, zeros filling its last word.
    pub fn new(mut bytes: Vec<u8>) -> Stream {
        fill(&mut bytes);
        Stream(Arc::new(bytes))
    }
    /// Its bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
    /// It in its stored form: its words, the low byte of each first.
    pub fn words(&self) -> Vec<u32> {
        self.0.as_chunks::<FOUR>().0.iter().map(|w| u32::from_le_bytes(*w)).collect()
    }
    /// The stream of the stored form `words` ([`Stream::words`]).
    pub fn of_words(words: &[u32]) -> Stream {
        Stream::new(words.iter().flat_map(|w| w.to_le_bytes()).collect())
    }
}

/// The category of a [`Stream`].
const CATEGORY: Category = Category::new("raw stream", "Bytes a value of some type was written as, to be read back as that type.");

/// A port carrying a [`Stream`].
pub fn port(name: &'static str) -> Port {
    let up = |v: &Value| v.downcast_ref::<Stream>().expect("a raw stream").words();
    let down = |words: &[u32], _: Option<Value>, _: crate::PartBits| Box::new(Stream::of_words(words)) as Value;
    const FIELDS: &[Field] = &[Field { name: "word", word: 0, number: Number::U32 }];
    Port::of::<Stream>(name).modes(crate::asking::Modes::SYNCHRONOUS.or_other()).nothing_back().category(CATEGORY).stored(Stored { fields: FIELDS, checks: Some(&[]), ..Stored::new(1, up, down) })
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes as they are, however many.
    struct Plain;

    impl Way for Plain {
        const NAME: &'static str = "plain";
        type Value = Vec<u8>;
        fn write(v: &Vec<u8>, _: &Knobs) -> Vec<u8> {
            v.clone()
        }
        fn read(bytes: &[u8], _: &Knobs) -> Result<Vec<u8>, String> {
            Ok(bytes.to_vec())
        }
    }

    /// A stream is whole words, the same as its stored form, and a way is given back the bytes it
    /// wrote, not those filling the last word.
    #[test]
    fn a_way_is_given_back_the_bytes_it_wrote_whatever_their_number() {
        let (way, port, knobs) = (Streaming::of::<Plain>(), Port::of::<Vec<u8>>("value"), Knobs::default());
        for len in 0..9u8 {
            let value: Value = Box::new((1..=len).collect::<Vec<u8>>());
            let stream = way.write(&port, &value, &knobs);
            assert_eq!(Stream::of_words(&stream.words()), stream);
            let read = way.read(&port, stream.bytes(), &[], &knobs).unwrap();
            assert_eq!(read.downcast_ref::<Vec<u8>>(), value.downcast_ref::<Vec<u8>>());
        }
    }
}
