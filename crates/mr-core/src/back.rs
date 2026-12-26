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
//!   in the same run. An input node's is an input node of its own beside it ([`told`]), set for the
//!   same run by whatever gives that one its values.
//!
//! A receiver with strategies that says nothing wants all, and so all is wanted of its edge,
//! whatever the others want: nothing is said over it, and the source gives all. A passive reader
//! wants nothing of its own and says nothing. So a structure where nobody asks for less than all is
//! compiled as if no type were answered back: nothing is added to it, and nothing runs for it.
//!
//! What is a state and what is wanted are the type's own: nothing here knows either.
//!
//! Not yet: receivers and source in different parts of a structure (over an asynchronous edge, a
//! gate, a far machine), refused by name.
use std::borrow::Cow;

use crate::model::is_at;
use crate::structure::{BuiltStructure, EdgeSpec, End, INPUT_PORT, InputSpec, NodeSpec, Timing};
use crate::topology::Machine;
use crate::{Access, ChangesJoin, Component, Domain, DynNode, FnDecl, Invalid, Io, Library, Out, Port, Read, Receiver, Stored, Value, Why, Write};

/// What [`told`] begins with: no beginning of a name of a structure's, which are words.
const TOLD: &str = "told of ";

/// The input node given what the source of input node `input` says with its values: there only
/// where a receiver hears it. Set where nobody does ([`crate::Program::set_input`]), it is heard by
/// nobody, and refused no more than a word nobody listens to.
pub fn told(input: &str) -> String {
    format!("{TOLD}{input}")
}

/// Whether `input` is the name [`told`] gives of some input node.
pub(crate) fn is_told(input: &str) -> bool {
    input.starts_with(TOLD)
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
/// refused: what is said between parts. Nothing is changed where nobody says anything back, nor in
/// a far machine's part of a program.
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
        let stated = c.inputs.iter().find(|p| is_at(p.name, &e.to.port)).and_then(|p| p.receiver);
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
        let apart: Vec<Invalid> = askers.iter().filter_map(|a| in_parts(structure, &structure.edges[a.edge], &back)).collect();
        if !apart.is_empty() {
            refused.extend(apart);
            continue;
        }
        let late = |edge: usize| structure.edges[edge].timing == Timing::Late;
        let hearing: Vec<(usize, bool, End)> = askers.iter().filter_map(|a| Some((a.edge, late(a.edge), a.hears.clone()?))).collect();
        let hearing: Vec<_> = hearing.into_iter().filter(|h| !bound(structure, &h.2)).collect();
        let mut tells = None;
        if structure.inputs.iter().any(|i| i.name == from.node) {
            for a in &askers {
                let name = format!("back to {} by {}", from.node, a.says);
                if structure.back.iter().any(|b| b.1 == name) {
                    continue;
                }
                structure.outputs.push((name.clone(), a.says.clone()));
                structure.back.push((from.node.clone(), name));
            }
            if !hearing.is_empty() {
                let input = InputSpec { name: told(&from.node), ty: back.category_name(), fields: vec![], knobs: vec![], places: Default::default() };
                tells = Some(End { node: input.name.clone(), port: INPUT_PORT.into() });
                structure.inputs.push(input);
            }
        } else if let Some((c, _)) = node(structure, &from) {
            let at = |p: &Port| End { node: from.node.clone(), port: p.name.into() };
            tells = said(&c, &from.port, &back).map(at);
            let hears = heard(&c, &from.port, &back).map(at).filter(|h| !bound(structure, h));
            if let Some(hears) = hears {
                let edge = askers[0].edge;
                let mut says: Vec<End> = vec![];
                for a in askers {
                    if !says.contains(&a.says) {
                        says.push(a.says);
                    }
                }
                let one = match (&says[..], back.together, back.stored) {
                    ([one], ..) => one.clone(),
                    (_, Some(join), Some(stored)) => {
                        let id = format!("back to {from}");
                        let name = crate::wire::kept(&format!("{} of {} as one", back.category_name(), says.len()));
                        made.push((name, joining(&back, says.len(), join, stored, lib.native_apis())));
                        structure.nodes.push(NodeSpec { component: name.into(), ..NodeSpec::system(id.clone(), Default::default()) });
                        for (i, from) in says.iter().enumerate() {
                            add(structure, of, edge, from.clone(), End { node: id.clone(), port: member(i).into() }, false);
                        }
                        End { node: id, port: INPUT_PORT.into() }
                    }
                    _ => {
                        let why = format!("{} receivers of it say {} back, whose type does not state how those of several are one (`Port::together`)", says.len(), back.category_name());
                        refused.push(Invalid::new(Why::Part, &from, why));
                        continue;
                    }
                };
                add(structure, of, edge, one, hears, true);
            }
        }
        if let Some(tells) = tells {
            for (edge, late, to) in hearing {
                add(structure, of, edge, tells.clone(), to, late);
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

/// The edge `from` to `to` joins those of `structure`, `late` or in the run, said over edge `over`,
/// of which it is in `of`.
fn add(structure: &mut BuiltStructure, of: &mut Vec<usize>, over: usize, from: End, to: End, late: bool) {
    let timing = if late { Timing::Late } else { Timing::default() };
    structure.edges.push(EdgeSpec { from, to, timing, gates: vec![], observe: None, places: Default::default() });
    of.push(of[over]);
}

/// Why nothing is said back over `e`, `back` being what would be, if its ends are not of one part.
fn in_parts(structure: &BuiltStructure, e: &EdgeSpec, back: &Port) -> Option<Invalid> {
    let far = |end: &End| {
        let node = structure.nodes.iter().find(|n| n.id == end.node)?;
        match structure.topology.machine_of(node) {
            Machine::Far(name) => Some(format!("`{}` standing on the far machine {name}", end.node)),
            Machine::This => None,
        }
    };
    let how = match &e.timing {
        Timing::Asynchronous { .. } => Some("an asynchronous edge".into()),
        Timing::Iterated => Some("an iterated edge".into()),
        _ if !e.gates.is_empty() => Some("a gated edge".into()),
        _ => far(&e.to).or_else(|| far(&e.from)),
    }?;
    let why = format!("{} is said back by `{}` over {how}: not built; it is said within one part of a structure", back.category_name(), e.to.node);
    Some(Invalid::new(Why::NotBuilt, structure.edge_said(e), why))
}

/// The refusal of what node `by`, of a part running at a pace of its own, says back to input node
/// `input`.
pub(crate) fn elsewhere(input: &str, by: &str) -> Invalid {
    let why = format!("something is said back to it by `{by}`, which runs in a part of its own: not built; it is said within the part whose outputs are asked for");
    Invalid::new(Why::NotBuilt, input, why)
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

/// Makes one value of those of several makers.
struct Joining(usize, ChangesJoin, Stored);

impl DynNode for Joining {
    fn call(&mut self, _: usize, io: &mut Io) {
        let words: Vec<Vec<u32>> = (0..self.0).map(|i| (self.2.upload)(io.value(i).expect("bound"))).collect();
        let words = one(Some(self.1), &words.iter().map(Vec::as_slice).collect::<Vec<_>>());
        io.put_value(0, (self.2.download)(&words, None, self.2.held) as Value);
    }
}

/// The part making one value of `back`'s type of those of `makers`.
fn joining(back: &Port, makers: usize, join: ChangesJoin, stored: Stored, apis: Vec<&'static str>) -> Component {
    let reads = (0..makers).map(|input| Read::Input { input, how: Access::AtAny }).collect();
    let writes = vec![Write::Output { port: 0, how: Out::One }];
    Component {
        inputs: (0..makers).map(|i| Port { name: member(i), ..back.clone() }).collect(),
        outputs: vec![back.clone()],
        functions: vec![FnDecl { reads, writes, apis, ..FnDecl::new("join", Domain::Once) }],
        ..Component::new("What several receivers say back over one edge, made one.", crate::node_maker(move |_| Box::new(Joining(makers, join, stored))))
    }
}
