//! What the two sides of an edge say to each other, where the edge's type is answered back
//! ([`Port::back`]): its receivers what they want, its source what it gives.
//!
//! Each side says it by an output of its own node ([`Port::says`]) and hears the other's by an
//! optional input ([`Port::hears`]); no program wires them. The compiler does ([`carried`]), over
//! every edge whose receivers all say something:
//!
//! - *Back.* What a receiver says reaches the source over a late edge: in the run after. What
//!   several say is made one before, as the type of it states ([`Port::together`]). An input node
//!   has nobody in the structure to hear it: the program around is given it after the run
//!   ([`crate::Program::back`]).
//! - *Forward.* What the source says reaches each receiver hearing it with the value it is said of,
//!   in the same run. An input node's is an input node of its own beside it ([`told`]), given with
//!   the next value set there ([`crate::Program::set_input`]).
//!
//! Over an asynchronous edge both cross as any value does ([`crate::asynchronous`]), nobody waiting
//! for the other: back over an asynchronous edge the other way, forward in the queue of the value
//! it is said of, the two taken together. What is wanted is wanted from the moment the source hears
//! it: the source's section runs for it, whatever its readers have room for, what it gives waiting
//! for them by the rule of its kind. Hearing makes nobody run: the receiver's section runs for its
//! own readers alone, so the two do not drive each other; a function of its that says this apart from
//! its others runs once after each of their runs, whether what it said last is heard or not. The same said again makes the source run
//! no more, and a newer one takes the place of one not heard yet. In a run in which nothing arrived
//! nothing new is said: the input hearing it holds the empty value, and whoever hears keeps what it goes by. So what
//! several say is made one of the newest of each ([`Joining`]), whichever arrived first, on the
//! source's side of the crossing, also where one alone says something: the source's part holds the
//! same nodes whoever listens to it. Which of one maker's states is the newest is said by the order
//! they arrive in, which every carrier keeps, never by a number its maker counts: that begins again
//! with it.
//!
//! To and from a far machine both are values entering and leaving its run ([`crate::far`]), in the
//! messages the edge's own values cross in, and only where another than before; between two nodes
//! there that run as one, the edges are made there, as this side tells it.
//!
//! A receiver with strategies that says nothing wants all, and so all is wanted of its edge,
//! whatever the others want: nothing is said over it, and the source gives all. A passive reader
//! wants nothing of its own and says nothing. So a structure where nobody asks for less than all is
//! compiled as if no type were answered back: nothing is added to it, and nothing runs for it.
//!
//! What is a state and what is wanted are the type's own: nothing here knows either.
//!
//! Not yet: over a gated edge, or an iterated one: refused by name.
use std::borrow::Cow;

use crate::model::is_at;
use crate::structure::{BuiltStructure, EdgeSpec, End, INPUT_PORT, InputSpec, NodeSpec, Timing};
use crate::{Access, ChangesJoin, Component, Domain, DynNode, FnDecl, Invalid, Io, Library, Out, Port, Read, Receiver, Stored, Value, Why, Write};

/// What [`told`] begins with, and the id of a node making one of what several say ([`joining`]): no
/// beginnings of a name of a structure's, which are words.
const TOLD: &str = "told of ";
const BACK: &str = "back to ";

/// The input node given what the source of input node `input` says with its values: a structure as
/// compiled ([`crate::members::as_compiled`]) has it where less than all is wanted of `input`, so
/// it tells whatever feeds that so before the first value. Set where nobody hears it
/// ([`crate::Program::set_input`]), it is refused no more than a word nobody listens to.
pub fn told(input: &str) -> String {
    format!("{TOLD}{input}")
}

/// The input node whose values input node `input` says something of ([`told`]), if it does.
pub fn told_of(input: &str) -> Option<&str> {
    input.strip_prefix(TOLD)
}

/// Whether node `node` is the system's own, making one of what several say: it stands on this
/// machine's host, whatever unit nodes placed nowhere are of.
pub(crate) fn is_joining(node: &str) -> bool {
    node.starts_with(BACK)
}

/// Whether an edge into `end`, of a node of `c`, tells the node what is asked of it: what a receiver
/// says back to its source, whoever wired it.
pub(crate) fn hears(end: &End, c: &Component) -> bool {
    let over = || c.inputs.iter().find(|p| p.name == end.port)?.hears;
    is_joining(&end.node) || over().is_some_and(|named| c.outputs.iter().any(|p| p.name == named))
}

/// The port of a node of `c` over whose edge what is said by its output, or heard by its input,
/// `port` is said, if any.
pub(crate) fn said_over(c: &Component, port: &str) -> Option<&'static str> {
    let output = c.outputs.iter().find(|p| p.name == port).and_then(|p| p.says);
    output.or_else(|| c.inputs.iter().find(|p| p.name == port)?.hears)
}

/// Per input node of `structure` read asynchronously with what is said of its values, the two: of
/// one part, so that whoever reads both takes them together.
pub(crate) fn with_told(structure: &BuiltStructure) -> Vec<crate::asynchronous::Together> {
    let apart = |i: &&InputSpec| structure.edges.iter().any(|e| e.from.node == i.name && e.timing.is_asynchronous());
    let told = structure.inputs.iter().filter(apart).filter_map(|i| Some((i, told_of(&i.name)?)));
    told.map(|(i, of)| (None, vec![of.to_string(), i.name.clone()])).collect()
}

/// The output of `c`, of the type of `of`, said over its port `port`.
fn said<'c>(c: &'c Component, port: &str, of: &Port) -> Option<&'c Port> {
    c.outputs.iter().find(|p| p.ty == of.ty && p.says.is_some_and(|named| is_at(named, port)))
}

/// The input of `c`, of the type of `of`, hearing what is said over its port `port`.
fn heard<'c>(c: &'c Component, port: &str, of: &Port) -> Option<&'c Port> {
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

/// Carries, in `structure` (its members traced), what the receivers of its edges say back to their
/// writers, and what those say forward (see the module's documentation), the parts made for it put
/// in `lib`; per edge added, `of` is given the edge it is said over, as that is of. What is
/// refused: what is said over an edge gated or iterated. Nothing is changed where nobody says
/// anything back, nor in a far machine's part of a program.
pub(crate) fn carried(structure: &mut BuiltStructure, of: &mut Vec<usize>, lib: &mut Cow<Library>) -> Vec<Invalid> {
    let mut refused = vec![];
    let speaks = |n: &NodeSpec| lib.component(&n.component).is_some_and(|c| c.outputs.iter().any(|p| p.says.is_some()));
    if structure.given.is_some() || !structure.nodes.iter().any(speaks) {
        return refused;
    }
    let declared: Vec<Option<Component>> = structure.nodes.iter().map(|n| lib.component(&n.component)).collect();
    // Of the node `end` is of: its declaration, and with the members its ports hold.
    let node = |structure: &BuiltStructure, end: &End| {
        let n = structure.nodes.iter().position(|n| n.id == end.node)?;
        Some((declared[n].clone()?, crate::parts::component(lib, structure, &structure.nodes[n])?))
    };
    let mut sources: Vec<(End, Port, Vec<Asker>)> = vec![];
    let mut whole: Vec<End> = vec![];
    for (k, e) in structure.edges.iter().enumerate().filter(|(_, e)| !structure.refused.contains(&e.to)) {
        let Some((c, held)) = node(structure, &e.to) else { continue };
        let Some(back) = held.inputs.iter().find(|p| p.name == e.to.port).and_then(|p| p.back) else { continue };
        let stated = c.inputs.iter().find(|p| is_at(p.name, &e.to.port)).and_then(|p| p.receiver.clone());
        if !matches!(stated, Some(Receiver::Strategies(_))) {
            continue;
        }
        let back = back(INPUT_PORT);
        let at = |p: &Port| End { node: e.to.node.clone(), port: p.name.into() };
        let Some(says) = said(&c, &e.to.port, &back).map(at) else {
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
    let mut made = vec![];
    for (from, back, askers) in sources {
        let unbuilt: Vec<Invalid> = askers.iter().filter_map(|a| not_built(structure, &structure.edges[a.edge], &back)).collect();
        if !unbuilt.is_empty() {
            refused.extend(unbuilt);
            continue;
        }
        // Over an asynchronous edge, with as many waiting as of the values it is said of.
        let timing = |edge: usize| match &structure.edges[edge].timing {
            Timing::InRun { .. } => Timing::default(),
            marked => marked.clone(),
        };
        let hearing: Vec<(usize, Timing, End)> = askers.iter().filter_map(|a| Some((a.edge, timing(a.edge), a.hears.clone()?))).collect();
        let hearing: Vec<_> = hearing.into_iter().filter(|h| !bound(structure, &h.2)).collect();
        let mut tells = None;
        if structure.inputs.iter().any(|i| i.name == from.node) {
            for a in &askers {
                let name = format!("{BACK}{} by {}", from.node, a.says);
                if structure.back.iter().any(|b| b.1 == name) {
                    continue;
                }
                structure.outputs.push((name.clone(), a.says.clone()));
                structure.back.push((from.node.clone(), name));
            }
            let input = InputSpec { name: told(&from.node), ty: back.category_name(), fields: vec![], knobs: vec![], places: Default::default() };
            tells = Some(End { node: input.name.clone(), port: INPUT_PORT.into() });
            structure.inputs.push(input);
        } else if let Some((c, _)) = node(structure, &from) {
            let at = |p: &Port| End { node: from.node.clone(), port: p.name.into() };
            tells = said(&c, &from.port, &back).map(at);
            let hears = heard(&c, &from.port, &back).map(at).filter(|h| !bound(structure, h));
            if let Some(hears) = hears {
                let edge = askers[0].edge;
                let apart = |a: &Asker| structure.edges[a.edge].timing.is_asynchronous();
                // The run after, but where everything said arrives when it does.
                let (some, all) = (askers.iter().any(apart), askers.iter().all(apart));
                let mut says: Vec<(End, Timing)> = vec![];
                for a in &askers {
                    if !says.iter().any(|s| s.0 == a.says) {
                        says.push((a.says.clone(), if apart(a) { Timing::asynchronous() } else { Timing::default() }));
                    }
                }
                match (&says[..], back.together, back.stored) {
                    ([_], _, None) => add(structure, of, edge, says.remove(0).0, hears, if some { Timing::asynchronous() } else { Timing::Late }),
                    ([_], ..) if !some => add(structure, of, edge, says.remove(0).0, hears, Timing::Late),
                    (_, join, Some(stored)) if join.is_some() || says.len() == 1 => {
                        let id = format!("{BACK}{from}");
                        let name = crate::wire::kept(&format!("{} of {} as one", back.category_name(), says.len()));
                        made.push((name, joining(&back, says.len(), join, stored, lib.native_apis())));
                        structure.nodes.push(NodeSpec { component: name.into(), ..NodeSpec::system(id.clone(), Default::default()) });
                        for (i, (from, timing)) in says.into_iter().enumerate() {
                            add(structure, of, edge, from, End { node: id.clone(), port: member(i).into() }, timing);
                        }
                        let one = End { node: id, port: INPUT_PORT.into() };
                        add(structure, of, edge, one, hears, if all { Timing::default() } else { Timing::Late });
                    }
                    _ => {
                        let why = format!("{} receivers of it say {} back, whose type does not state how those of several are one (`Port::together`)", says.len(), back.category_name());
                        refused.push(Invalid::new(Why::Part, &from, why));
                        continue;
                    }
                }
            }
        }
        if let Some(tells) = tells {
            for (edge, timing, to) in hearing {
                add(structure, of, edge, tells.clone(), to, timing);
            }
        }
    }
    for (name, component) in made {
        if lib.listed(name).is_none() {
            lib.to_mut().components_mut().push((name, crate::component_maker(move || component.clone())));
        }
    }
    refused
}

/// Whether an edge of `structure` enters input `end`: the program's own says what it hears.
fn bound(structure: &BuiltStructure, end: &End) -> bool {
    structure.edges.iter().any(|e| e.to == *end)
}

/// The edge `from` to `to`, arriving as `timing` says, joins those of `structure`, said over edge
/// `over`, of which it is in `of`.
fn add(structure: &mut BuiltStructure, of: &mut Vec<usize>, over: usize, from: End, to: End, timing: Timing) {
    structure.edges.push(EdgeSpec { from, to, timing, gates: vec![], observe: None, places: Default::default() });
    of.push(of[over]);
}

/// Why nothing is said back over `e`, `back` being what would be, if it is so marked.
fn not_built(structure: &BuiltStructure, e: &EdgeSpec, back: &Port) -> Option<Invalid> {
    let how = match &e.timing {
        Timing::Iterated => "an iterated edge",
        _ if !e.gates.is_empty() => "a gated edge",
        _ => return None,
    };
    let why = format!("{} is said back by `{}` over {how}: not built; mark it neither", back.category_name(), e.to.node);
    Some(Invalid::new(Why::NotBuilt, structure.edge_said(e), why))
}

/// What the makers of `values`, one each, say together, joined by `join`; one alone as it is.
/// Nothing while one of them says nothing yet: what that one wants is not known.
pub(crate) fn one(join: Option<ChangesJoin>, values: &[&[u32]]) -> std::sync::Arc<[u32]> {
    match (values, join) {
        ([one], _) => (*one).into(),
        (_, Some(join)) if values.iter().all(|v| !v.is_empty()) => crate::model::joined(join, values),
        _ => std::sync::Arc::from([]),
    }
}

/// The input of a [`Joining`] taking the value of its `i`-th maker.
fn member(i: usize) -> &'static str {
    crate::wire::kept(&format!("by{i}"))
}

/// Makes one value of those of several makers, the newest each said: one saying nothing new this
/// run goes on wanting what it said. That is its state, so it starts over as a maker does, holding
/// nothing of the one before.
struct Joining {
    newest: Vec<Vec<u32>>,
    /// None where one alone says something.
    join: Option<ChangesJoin>,
    stored: Stored,
    version: u64,
}

impl DynNode for Joining {
    fn call(&mut self, _: usize, io: &mut Io) {
        for (i, newest) in self.newest.iter_mut().enumerate() {
            let said = (self.stored.upload)(io.value(i).expect("bound"));
            if !said.is_empty() && said != *newest {
                (*newest, self.version) = (said, self.version + 1);
            }
        }
        let words = one(self.join, &self.newest.iter().map(Vec::as_slice).collect::<Vec<_>>());
        io.put_value(0, (self.stored.download)(&words, None, self.stored.held) as Value);
    }
    fn words(&self) -> Vec<Vec<u32>> {
        self.newest.clone()
    }
    fn words_version(&self) -> u64 {
        self.version
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        (self.newest, self.version) = (words, self.version + 1);
    }
}

/// The part making one value of `back`'s type of those of `makers`.
fn joining(back: &Port, makers: usize, join: Option<ChangesJoin>, stored: Stored, apis: Vec<&'static str>) -> Component {
    let reads = (0..makers).map(|input| Read::Input { input, how: Access::AtAny }).chain([Read::State]).collect();
    let writes = vec![Write::State, Write::Output { port: 0, how: Out::One }];
    Component {
        inputs: (0..makers).map(|i| Port { name: member(i), ..back.clone() }.asynchronous()).collect(),
        outputs: vec![back.clone()],
        functions: vec![FnDecl { reads, writes, apis, pure: false, ..FnDecl::new("join", Domain::Once) }],
        ..Component::new("What several receivers say back over one edge, made one.", crate::node_maker(move |_| Box::new(Joining { newest: vec![vec![]; makers], join, stored, version: 0 })))
    }
}
