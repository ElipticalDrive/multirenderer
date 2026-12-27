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
/// What is said over it, a state: a number of each who says it, or nothing.
struct Said(Vec<u32>);

fn wish(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Said>().expect("something said").0.clone();
    let newest = |values: &[&[u32]], into: &mut Vec<u32>| into.extend(values.iter().rfind(|v| !v.is_empty()).copied().unwrap_or_default());
    let stored = crate::Stored::new(1, upload, |w, _, _| Box::new(Said(w.to_vec())));
    Port::of::<Said>(name).stored(stored).changes(newest).together(crate::end_to_end)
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

/// Gives what it took and, after it, what it heard with it; says ten times its runs so far and its
/// knob, where it says anything.
struct Receives(u32, bool, u32);

impl DynNode for Receives {
    fn call(&mut self, _: usize, io: &mut Io) {
        let took = io.input::<List>(0).0.clone();
        self.2 += 1;
        let told = io.value(1).map_or(vec![], |v| v.downcast_ref::<Said>().expect("what is said").0.clone());
        io.put(0, List([took, told].concat()));
        if self.1 {
            io.put(1, Said(vec![self.2 * 10 + self.0]));
        }
    }
}

/// Gives the number of its run, and by a function of its own, reading that number of its node and no
/// state, says it: a function that runs apart from the other.
struct Halves(u32);

impl DynNode for Halves {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            self.0 += 1;
            return io.put(0, List(vec![self.0]));
        }
        let seen = io.value(1).map_or(vec![], |v| v.downcast_ref::<List>().expect("a list").0.clone());
        io.put(1, Said(seen));
    }
}

fn halves() -> Component {
    let f = |reads, writes, name| FnDecl { reads, writes, apis: vec!["native"], pure: false, ..FnDecl::new(name, Domain::Once) };
    let put = |port| Write::Output { port, how: Out::One };
    Component {
        inputs: vec![wish("wanted").hears("out"), list("seen").passive().reads_own("out")],
        outputs: vec![list("out"), wish("told").says("out")],
        functions: vec![
            f(vec![Read::Input { input: 0, how: Access::AtAny }, Read::State], vec![put(0), Write::State], "count"),
            f(vec![Read::Input { input: 1, how: Access::AtAny }], vec![put(1)], "tell"),
        ],
        ..Component::new("", crate::node_maker(|_| Box::new(Halves(0))))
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
    let receives = |says: bool| crate::node_maker(move |k| Box::new(Receives(k.get("wants") as u32, says, 0)));
    let heard = heard.clone();
    let source = crate::node_maker(move |_| Box::new(Source(heard.clone())));
    let takes = |name| list(name).asynchronous();
    let all = [
        ("source", node(vec![wish("wanted").hears("out")], vec![list("out"), wish("told").says("out")], source)),
        ("asks", node(vec![takes("in").strategies(&["some"]), wish("told").hears("in")], vec![list("out"), wish("wish").says("in")], receives(true))),
        ("all", node(vec![takes("in").strategies(&["all"]), wish("told").hears("in")], vec![list("out")], receives(false))),
        ("passive", node(vec![takes("in").passive(), wish("told").hears("in")], vec![list("out")], receives(false))),
        ("halves", halves()),
        ("joins", node(vec![list("a").passive().asynchronous(), list("b").passive().asynchronous()], vec![list("out")], crate::node_maker(|_| Box::new(Joins)))),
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
    for (kinds, wants) in [(["asks", "asks"], &[3, 5][..]), (["asks", "passive"], &[3])] {
        let heard = Heard::default();
        let mut p = Program::compile(&read_by(kinds, false), &library(&heard)).unwrap_or_else(|e| panic!("{e:?}"));
        for run in 1..=4 {
            let out = p.next_values().unwrap_or_else(|f| panic!("{f}"));
            assert_eq!(out.len(), 1, "what is said is no output: {out:?}");
            let second = if kinds[1] == "asks" { vec![run, run] } else { vec![run] };
            assert_eq!(out[0].words[..], [vec![run, run], second].concat(), "{kinds:?}, run {run}: told with the value it is said of");
        }
        let after = |run: u32| Some(wants.iter().map(|w| run * 10 + w).collect());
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

/// The source read by the receivers `one` and, where `both`, `two`, over asynchronous edges; each
/// `apart`, a section of its own, or of the one asked for.
fn read_apart(both: bool, apart: bool) -> BuiltStructure {
    let s = Structure::default();
    let source = s.node("source").named("s");
    let all = s.node("joins").named("both");
    let read = |name: &str, wants: f64, to: &[&str]| {
        let reader = s.node("asks").named(name).knob("wants", wants);
        reader.read("in", source.out("out")).asynchronous();
        for to in to {
            let edge = all.read(to, reader.out("out"));
            if apart {
                edge.asynchronous();
            }
        }
    };
    if both {
        read("one", 3.0, &["a"]);
        read("two", 5.0, &["b"]);
    } else {
        read("one", 3.0, &["a", "b"]);
    }
    s.output(all.out("out")).named("out");
    s.built().unwrap_or_else(|e| panic!("{e}"))
}

fn deterministic(g: &BuiltStructure, heard: &Heard) -> Program {
    let options = Options { deterministic: true, merge: crate::Merge::Off, builds: crate::Builds::Wait, ..Options::default() };
    Program::compile_with(g, &library(heard), options).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The section of node `node` starts no run until this is dropped.
fn paused(p: &Program, node: &str) -> crate::asynchronous::Paused {
    let at = p.producers.iter().position(|s| s.has(node)).expect("a section of its own");
    crate::asynchronous::Paused::new(&p.producers[at..=at])
}

fn ask(p: &mut Program, times: usize) -> Vec<Vec<u32>> {
    (0..times).map(|_| p.next_values().unwrap_or_else(|f| panic!("{f}"))[0].words.to_vec()).collect()
}

/// The last thing the source heard.
fn last(heard: &Heard) -> Vec<u32> {
    heard.lock().unwrap().iter().rev().flatten().find(|w| !w.is_empty()).cloned().unwrap_or_default()
}

/// What receivers want reaches a source at its own pace over an asynchronous edge the other way,
/// and what the source says arrives with the value it is said of, never beside another; the
/// receivers of one section or each of its own. A receiver held keeps nobody waiting: the source
/// goes on hearing what it said last.
#[test]
fn what_receivers_say_crosses_asynchronous_edges() {
    for apart in [false, true] {
        let heard = Heard::default();
        let mut p = deterministic(&read_apart(true, apart), &heard);
        let given = ask(&mut p, 12).concat();
        assert!(given.len() > 20 && given.chunks(2).all(|v| v[0] == v[1]), "apart {apart}: told with the value it is said of: {given:?}");
        let (one, two) = (last(&heard)[0], last(&heard)[1]);
        assert!(one % 10 == 3 && two % 10 == 5 && one > 50 && two > 50, "apart {apart}: {one}, {two}");
        let all: Vec<Vec<u32>> = heard.lock().unwrap().iter().flatten().filter(|w| !w.is_empty()).cloned().collect();
        assert!(all.windows(2).all(|w| w[0][0] <= w[1][0] && w[0][1] <= w[1][1]), "apart {apart}: an older one after a newer: {all:?}");
    }
}

/// Of two receivers each held in turn, whichever says something first, the source goes by the
/// newest of each: the one held as it was, the other as it says now.
#[test]
fn states_arriving_in_either_order_leave_the_newest() {
    for (held, other) in [("one", "two"), ("two", "one")] {
        let heard = Heard::default();
        let mut p = deterministic(&read_apart(true, true), &heard);
        ask(&mut p, 6);
        let of = |name: &str| last(&heard)[usize::from(name == "two")];
        let hold = paused(&p, held);
        ask(&mut p, 2);
        let before = (of(held), of(other));
        ask(&mut p, 8);
        assert_eq!(of(held), before.0, "{held} said nothing since");
        assert!(of(other) > before.1, "{other} goes on: {} after {}", of(other), before.1);
        drop(hold);
        let hold = paused(&p, other);
        ask(&mut p, 8);
        assert!(of(held) > before.0, "{held} goes on once it may");
        drop(hold);
    }
}

/// What one receiver said before it began again, waiting for the source as what it says since does,
/// leaves nothing in force, though it counts from less since; nor does anything of one switched off
/// meanwhile.
#[test]
fn a_receiver_begun_again_or_switched_off_leaves_nothing_it_said_in_force() {
    let heard = Heard::default();
    let mut p = deterministic(&read_apart(true, false), &heard);
    ask(&mut p, 12);
    let before = last(&heard);
    let hold = paused(&p, "s");
    ask(&mut p, 1);
    p.set_knob("one", "wants", 4.0).unwrap();
    ask(&mut p, 2);
    drop(hold);
    ask(&mut p, 4);
    let after = last(&heard);
    assert!(after[0] % 10 == 4 && after[0] < before[0], "what it says since, from less: {after:?} after {before:?}");
    let hold = paused(&p, "s");
    ask(&mut p, 2);
    let runs = heard.lock().unwrap().len();
    p.take_structure(&read_apart(false, false));
    p.took_structure().expect("builds are waited for").unwrap();
    drop(hold);
    ask(&mut p, 6);
    let since = heard.lock().unwrap()[runs..].to_vec();
    let said: Vec<&Vec<u32>> = since.iter().flatten().filter(|w| !w.is_empty()).collect();
    assert!(!said.is_empty() && said.iter().all(|w| w.len() == 1), "of the one left alone: {since:?}");
}

/// A receiver put in the place of another by a switch, which makes the source otherwise too, each
/// reading the other at its own pace: neither waits for what the other gives since, and what each
/// gives reaches the other.
#[test]
fn a_receiver_in_another_s_place_and_its_source_do_not_wait_for_each_other() {
    let heard = Heard::default();
    let g = read_apart(false, false);
    let mut p = deterministic(&g, &heard);
    ask(&mut p, 6);
    let mut other = g.clone();
    let renamed = |id: &mut String| if id == "one" { *id = "another".into() };
    other.nodes.iter_mut().for_each(|n| renamed(&mut n.id));
    other.edges.iter_mut().for_each(|e| [&mut e.from, &mut e.to].into_iter().for_each(|end| renamed(&mut end.node)));
    p.take_structure(&other);
    p.took_structure().expect("builds are waited for").unwrap();
    let runs = heard.lock().unwrap().len();
    let given = ask(&mut p, 8);
    assert!(given.last().is_some_and(|g| g.len() == 4), "the receiver takes what the source gives: {given:?}");
    let since = heard.lock().unwrap()[runs..].to_vec();
    let last = since.iter().rev().flatten().find(|w| !w.is_empty()).unwrap_or_else(|| panic!("nothing heard since: {since:?}"));
    assert!((23..=83).contains(&last[0]), "of the one there now: {since:?}");
}

/// A source whose value one function writes, and what it says of it another that would run apart, is
/// one part: the two cross together, whoever reads them.
#[test]
fn what_a_function_apart_says_of_its_node_s_value_crosses_with_it() {
    let mut g = read_apart(true, true);
    g.nodes.iter_mut().find(|n| n.id == "s").unwrap().component = "halves".into();
    let mut p = deterministic(&g, &Heard::default());
    assert_eq!(p.producers.iter().filter(|p| p.has("s") || p.holds_functions("s")).count(), 1, "one part writes both");
    let given = ask(&mut p, 12).concat();
    // It reads the number of the run before, so each value is told with the one before it.
    let after = given.iter().skip_while(|n| **n < 3).copied().collect::<Vec<u32>>();
    assert!(after.len() > 10 && after.as_chunks::<2>().0.iter().all(|v| v[1] + 1 == v[0]), "{given:?}");
}

/// What is said over an iterated or a gated edge is refused, naming the edge and who says it.
#[test]
fn what_is_said_over_a_gated_edge_is_refused_by_name() {
    let mut g = read_by(["asks", "asks"], false);
    let refused = |g: &BuiltStructure| -> Vec<(String, String)> {
        let of_kind = |e: Invalid| (e.why == Why::NotBuilt).then_some((e.at, e.reason));
        Program::refused(g, &library(&Heard::default()), Options::default()).into_iter().filter_map(of_kind).collect()
    };
    assert_eq!(refused(&g), []);
    g.edges.iter_mut().find(|e| e.to.node == "one").unwrap().gates.push(Default::default());
    let over = refused(&g);
    assert!(matches!(&over[..], [(at, why)] if at.starts_with("s.out -> one.in") && why.contains("by `one` over a gated edge: not built")), "{over:?}");
}

/// What is said back to an input node read by a section at its own pace reaches whatever gives that
/// input its values; what that says is taken with the value it is said of, whether the section
/// reads the input at once or asynchronously.
#[test]
fn an_input_read_at_its_own_pace_hears_and_is_heard_with_its_values() {
    for asynchronous in [false, true] {
        let s = Structure::default();
        let input = s.input(&list("").category_name()).named("given");
        let (one, joins) = (s.node("asks").named("one").knob("wants", 3.0), s.node("joins").named("both"));
        let edge = one.read("in", input);
        if asynchronous {
            edge.asynchronous();
        }
        joins.read("a", one.out("out")).asynchronous();
        joins.read("b", one.out("out")).asynchronous();
        s.output(joins.out("out")).named("out");
        let mut p = deterministic(&s.built().unwrap_or_else(|e| panic!("{e}")), &Heard::default());
        assert!(p.producers.iter().any(|p| p.has("one")), "a section of its own");
        let element = |ty: Port| crate::InputElement::of(&ty.category_name(), &[]);
        let (mut said, mut given) = (vec![], vec![]);
        for run in 1..=10 {
            p.set_input(&crate::back::told("given"), &element(wish("")), vec![run]).unwrap();
            p.set_input("given", &element(list("")), vec![run]).unwrap();
            given.extend(ask(&mut p, 1).concat());
            said.extend(p.back().into_iter().filter(|b| !b.1.is_empty()));
        }
        assert!(given.len() >= 20 && given.chunks(2).all(|v| v[0] == v[1] || v[0] == 0), "asynchronous {asynchronous}: {given:?}");
        let said: Vec<u32> = said.iter().map(|(input, w)| (input == "given").then_some(w[0]).expect("said to it")).collect();
        assert!(said.is_sorted() && said.last().is_some_and(|w| *w > 50 && w % 10 == 3), "asynchronous {asynchronous}: {said:?}");
    }
}
