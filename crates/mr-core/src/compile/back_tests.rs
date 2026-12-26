//! What is said over an edge both ways where its source is a node: planted numbers whose receivers
//! say back how many they want, in a type of its own, so nothing of a world is in it.
use std::sync::{Arc, Mutex};

use super::*;
use crate::{
    Component, Domain, DynNode, FnDecl, Io, KnobDecl, Out, Port, Read, Value, Write,
    members::{Through, through},
    model::Access,
    structure::{BuiltStructure, Structure},
};

/// The numbers of the edge.
struct List(Vec<u32>);
/// What is said over it: one number, or nothing.
struct Said(Vec<u32>);

fn wish(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Said>().expect("something said").0.clone();
    let most = |values: &[&[u32]], into: &mut Vec<u32>| into.extend(values.iter().map(|v| v[0]).max());
    Port::of::<Said>(name).stored(crate::Stored::new(1, upload, |w, _, _| Box::new(Said(w.to_vec())))).together(most)
}

fn list(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<List>().expect("a list").0.clone();
    Port::of::<List>(name).stored(crate::Stored::new(1, upload, |w, _, _| Box::new(List(w.to_vec())))).back(wish)
}

/// What the source heard, a value a run.
type Heard = Arc<Mutex<Vec<Option<Vec<u32>>>>>;

/// Gives the number of its run and says it, keeping what it hears.
struct Source(Heard);

impl DynNode for Source {
    fn call(&mut self, _: usize, io: &mut Io) {
        let mut heard = self.0.lock().unwrap();
        heard.push(io.value(0).map(|v| v.downcast_ref::<Said>().expect("what is said").0.clone()));
        let run = heard.len() as u32;
        io.put(0, List(vec![run]));
        if io.wants(1) {
            io.put(1, Said(vec![run]));
        }
    }
}

/// Gives what it took and, after it, what it heard with it; says ten times what it took and its
/// knob, where it says anything.
struct Receives(u32, bool);

impl DynNode for Receives {
    fn call(&mut self, _: usize, io: &mut Io) {
        let run = io.input::<List>(0).0.first().copied().unwrap_or(0);
        let told = io.value(1).map_or(vec![], |v| v.downcast_ref::<Said>().expect("what is said").0.clone());
        io.put(0, List([vec![run], told].concat()));
        if self.1 {
            io.put(1, Said(vec![run * 10 + self.0]));
        }
    }
}

struct Joins;

impl DynNode for Joins {
    fn call(&mut self, _: usize, io: &mut Io) {
        let all = [0, 1].map(|i| io.input::<List>(i).0.clone()).concat();
        io.put(0, List(all));
    }
}

fn library(heard: &Heard) -> Library {
    let node = |inputs: Vec<Port>, outputs: Vec<Port>, new| {
        let reads = (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect();
        let writes = (0..outputs.len()).map(|port| Write::Output { port, how: Out::One }).collect();
        Component {
            inputs,
            outputs,
            functions: vec![FnDecl { reads, writes, apis: vec!["native"], pure: false, ..FnDecl::new("f", Domain::Once) }],
            knobs: vec![KnobDecl { name: "wants", ..KnobDecl::NONE }],
            ..Component::new("", new)
        }
    };
    let receives = |says: bool| crate::node_maker(move |k| Box::new(Receives(k.get("wants") as u32, says)));
    let heard = heard.clone();
    let source = crate::node_maker(move |_| Box::new(Source(heard.clone())));
    let takes = |name| list(name).asynchronous();
    let all = [
        ("source", node(vec![wish("wanted").hears("out")], vec![list("out"), wish("told").says("out")], source)),
        ("asks", node(vec![takes("in").strategies(&["some"]), wish("told").hears("in")], vec![list("out"), wish("wish").says("in")], receives(true))),
        ("all", node(vec![takes("in").strategies(&["all"]), wish("told").hears("in")], vec![list("out")], receives(false))),
        ("passive", node(vec![takes("in").passive(), wish("told").hears("in")], vec![list("out")], receives(false))),
        ("joins", node(vec![list("a").passive(), list("b").passive()], vec![list("out")], crate::node_maker(|_| Box::new(Joins)))),
    ];
    let apis = super::tests::apis().into_iter().filter(|a| a.0 == "native").collect();
    Library::new(all.into_iter().map(|(n, c)| (n, crate::component_maker(move || c.clone()))).collect(), vec![], apis)
}

/// The source read by two receivers of the components `kinds`, the first wanting 3 and the second 5,
/// the first's edge asynchronous or not; what both give joined.
fn read_by(kinds: [&str; 2], asynchronous: bool) -> BuiltStructure {
    let s = Structure::default();
    let source = s.node("source").named("s");
    let all = s.node("joins").named("both");
    for (kind, name, to, wants) in [(kinds[0], "one", "a", 3.0), (kinds[1], "two", "b", 5.0)] {
        let reader = s.node(kind).named(name).knob("wants", wants);
        let edge = reader.read("in", source.out("out"));
        if asynchronous && name == "one" {
            edge.asynchronous();
        }
        all.read(to, reader.out("out"));
    }
    s.output(all.out("out")).named("out");
    s.built().unwrap_or_else(|e| panic!("{e}"))
}

/// What the receivers of a node's edge say reaches it in the run after, that of two as one; what the
/// node says reaches each with the value it is said of. A passive reader says nothing and hears
/// nothing, and does not stand in the way of the other.
#[test]
fn what_receivers_say_reaches_the_node_writing_their_edge_in_the_run_after() {
    for (kinds, wants) in [(["asks", "asks"], 5), (["asks", "passive"], 3)] {
        let heard = Heard::default();
        let mut p = Program::compile(&read_by(kinds, false), &library(&heard)).unwrap_or_else(|e| panic!("{e:?}"));
        for run in 1..=4 {
            let out = p.next_values().unwrap_or_else(|f| panic!("{f}"));
            assert_eq!(out.len(), 1, "what is said is no output: {out:?}");
            let second = if kinds[1] == "asks" { vec![run, run] } else { vec![run] };
            assert_eq!(out[0].words[..], [vec![run, run], second].concat(), "{kinds:?}, run {run}: told with the value it is said of");
        }
        let after = |run: u32| Some(vec![run * 10 + wants]);
        assert_eq!(*heard.lock().unwrap(), [Some(vec![]), after(1), after(2), after(3)], "{kinds:?}");
    }
}

/// Where one receiver with strategies says nothing it wants all, so all is wanted: the structure is
/// compiled as the program stated it, and so is one nobody of which says anything.
#[test]
fn where_one_receiver_wants_all_nothing_is_said_over_its_edge() {
    let lib = library(&Heard::default());
    let made = |kinds, stage| through(&read_by(kinds, false), &lib, stage).unwrap_or_else(|e| panic!("{e:?}")).structure;
    for kinds in [["asks", "all"], ["all", "all"], ["passive", "all"], ["passive", "passive"]] {
        assert_eq!(made(kinds, Through::Back), made(kinds, Through::Members), "{kinds:?}");
    }
    assert_ne!(made(["asks", "asks"], Through::Back), made(["asks", "asks"], Through::Members));
}

/// What would be said between two parts of a structure is refused, naming the edge and who says it:
/// over an asynchronous edge, and to an input node read in a part running at a pace of its own.
#[test]
fn what_is_said_between_parts_is_refused_by_name() {
    let refused = |g: &BuiltStructure| -> Vec<(String, String)> {
        let of_kind = |e: Invalid| (e.why == Why::NotBuilt).then_some((e.at, e.reason));
        Program::refused(g, &library(&Heard::default()), Options::default()).into_iter().filter_map(of_kind).collect()
    };
    assert_eq!(refused(&read_by(["asks", "asks"], false)), []);
    let over = refused(&read_by(["asks", "asks"], true));
    assert!(matches!(&over[..], [(at, why)] if at == "s.out -> one.in" && why.contains("by `one` over an asynchronous edge: not built")), "{over:?}");
    let s = Structure::default();
    let input = s.input(&list("").category_name()).named("given");
    let (one, two) = (s.node("asks").named("one"), s.node("passive").named("two"));
    one.read("in", input);
    two.read("in", one.out("out")).asynchronous();
    s.output(two.out("out")).named("out");
    let apart = refused(&s.built().unwrap_or_else(|e| panic!("{e}")));
    assert!(matches!(&apart[..], [(at, why)] if at == "given" && why.contains("said back to it by `one`")), "{apart:?}");
}
