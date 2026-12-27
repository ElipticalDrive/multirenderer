//! The mode an edge type states: what an edge saying nothing has, and what is refused, by name.
use super::*;
use crate::{
    Component, Domain, DynNode, EdgeHow, FnDecl, Io, Merge, Out, Port, Read, Value, Why, Write, asking::Modes, model::Access,
    structure::Structure,
};

crate::parts! { Planted { Makes = "makes", Takes = "takes" } }

struct Number(u32);

/// Makes 7; taking a number, hands it on.
struct Hands(bool);

impl DynNode for Hands {
    fn call(&mut self, _: usize, io: &mut Io) {
        let value = if self.0 { io.input::<Number>(0).0 } else { 7 };
        io.put(0, Number(value));
    }
}

/// A port of a planted type of numbers whose edges have `modes`: the type's own constructor.
fn number(name: &'static str, modes: Option<Modes>) -> Port {
    let upload = |v: &Value| vec![v.downcast_ref::<Number>().expect("a number").0];
    let port = Port::of::<Number>(name).stored(crate::Stored::new(1, upload, |w, _, _| Box::new(Number(w.first().copied().unwrap_or(0)))));
    match modes {
        Some(modes) => port.modes(modes),
        None => port,
    }
}

/// A source and a reader of the planted type.
fn library(modes: Option<Modes>) -> Library {
    let node = |inputs: Vec<Port>| {
        let takes = !inputs.is_empty();
        let reads = (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect();
        let writes = vec![Write::Output { port: 0, how: Out::One }];
        let functions = vec![FnDecl { reads, writes, apis: vec!["native"], pure: false, ..FnDecl::new("f", Domain::Once) }];
        Component { inputs, outputs: vec![number("out", modes)], functions, ..Component::new("", crate::node_maker(move |_| Box::new(Hands(takes)))) }
    };
    let all = [("makes", node(vec![])), ("takes", node(vec![number("in", modes)]))];
    let apis = super::tests::apis().into_iter().filter(|a| a.0 == "native").collect();
    Library::new(all.into_iter().map(|(n, c)| (n, crate::component_maker(move || c.clone()))).collect(), vec![], apis)
}

const EDGE: &str = "s.out -> r.in";

/// How the edge from the source to the reader came out, or the refusal of it.
fn compiled(modes: Option<Modes>, mark: &str) -> Result<EdgeHow, Vec<Invalid>> {
    let structure = Structure::default();
    let (s, r) = (structure.add(Planted::Makes).named("s"), structure.add(Planted::Takes).named("r"));
    let edge = r.read("in", s.out("out"));
    match mark {
        "" => {}
        "synchronous" => _ = edge.synchronous(),
        "asynchronous" => _ = edge.asynchronous(),
        "late" => _ = edge.late(),
        "apart" => _ = edge.apart(),
        other => panic!("no mark `{other}`"),
    }
    structure.output(r.out("out")).named("out");
    let options = Options { deterministic: true, merge: Merge::Off, ..Options::default() };
    let p = Program::compile_with(&structure.built().unwrap(), &library(modes), options)?;
    Ok(p.edges().iter().find(|e| e.edge == EDGE).unwrap_or_else(|| panic!("{EDGE} in {:?}", p.edges())).how.clone())
}

/// An edge saying nothing has its type's default mode. One marked has what it says where its type
/// supports that; where it does not, it is refused before any code is made, naming the edge and
/// saying what the type states. A late edge, and one never to be fused, are synchronous ones.
#[test]
fn an_edge_marked_as_its_type_does_not_support_is_refused_by_name() {
    let types = [Modes::SYNCHRONOUS, Modes::ASYNCHRONOUS, Modes::SYNCHRONOUS.or_other(), Modes::ASYNCHRONOUS.or_other()];
    for modes in types {
        for mark in ["", "synchronous", "asynchronous", "late", "apart"] {
            let asynchronous = match mark {
                "" => modes.asynchronous,
                mark => mark == "asynchronous",
            };
            let what = format!("{}, marked `{mark}`", modes.said());
            match compiled(Some(modes), mark) {
                Ok(how) => {
                    assert!(modes.takes(asynchronous), "{what}: not refused: {how:?}");
                    assert_eq!(matches!(how, EdgeHow::Asynchronous { .. }), asynchronous, "{what}: {how:?}");
                    assert_eq!(matches!(how, EdgeHow::Late), mark == "late", "{what}: {how:?}");
                }
                Err(refused) => {
                    assert!(!modes.takes(asynchronous), "{what}: {refused:?}");
                    assert!(refused.iter().any(|r| *r == (Why::TypeMismatch, EDGE)), "{what}: {refused:?}");
                    let said = refused.iter().find(|r| r.at == EDGE).unwrap().reason.clone();
                    assert!(said.contains(modes.said()) && said.contains(&format!("`{}`", if mark.is_empty() { "synchronous" } else { mark })), "{what}: {said}");
                }
            }
        }
    }
}

/// The library refuses an edge type of its own that states no mode, by its name; and one claiming
/// asynchronous edges that has neither an empty value nor a stored form.
#[test]
fn a_type_stating_no_mode_is_refused() {
    let unstated = |port: Port| {
        let all = crate::meta::refused(&library(None).with_edges(vec![("numbers", vec![port])]));
        all.into_iter().filter(|r| r.contains("edge type `numbers`")).collect::<Vec<_>>()
    };
    let none = unstated(number("", None));
    assert!(matches!(&none[..], [one] if one.contains("states no mode")), "{none:?}");
    assert_eq!(unstated(number("", Some(Modes::SYNCHRONOUS))), Vec::<String>::new());
    assert_eq!(unstated(number("", Some(Modes::ASYNCHRONOUS))), Vec::<String>::new());
    let bare = unstated(Port::of::<Number>("").modes(Modes::SYNCHRONOUS.or_other()));
    assert!(matches!(&bare[..], [one] if one.contains("neither an empty value nor a stored form")), "{bare:?}");
    assert_eq!(unstated(Port::of::<Number>("").modes(Modes::SYNCHRONOUS)), Vec::<String>::new());
}
