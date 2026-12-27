//! A node type's contract: the inputs every component requires, the outputs every one gives, and
//! the roles their other inputs and outputs may have. With one planted type having a role of each
//! sort, one of an output a technique hands on to itself: what a component states is held to the
//! contract, and what is no part of it is the component's own; a structure is held to what the
//! component standing there needs; a
//! component lacking an input stands in its edge's place and back; and the check feeds an input
//! its reference lacks to the component alone, and compares an output its reference does not give
//! with nothing, marking the component as not fully tested there.
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use mr_core::check::{Sampling, Score, check};
use mr_core::known::{Expect, Frame, Known, given};
use mr_core::structure::{Part as _, Settings, Structure};
use mr_core::{
    Role as _, Access, BuiltStructure, Component, Domain, DynNode, FnDecl, Io, KnobDecl, Library, MetaField,
    OutputRole, Port, PortRole, Program, Read, Write, component_of,
};
use mr_testing::{built, ports::{retain_inputs, retain_outputs}, stored_words};

mod adds {
    type Words = Vec<u32>;
    mr_core::node_type! {
        Adds: "The sum of the first words given.";
        takes { first: Words }
        roles { second: Words, third: Words, last: Words, fourth: Words }
        gives { sum: Words }
        roles { next: Words }
        form: &[mr_core::MetaField::IS_COMPARED],
    }
}

mod words {
    mr_core::node_type! {
        Listed: "Gives a list of words.";
        takes {}
        gives { words: Vec<u32> }
        form: super::FORM,
    }
}

mod counts {
    mr_core::node_type! {
        Counted: "Gives a count.";
        takes {}
        gives { count: u32 }
        form: super::FORM,
    }
}

const FORM: &[MetaField] = &[MetaField::IS_SOURCE];
const REFERENCE: &[(&str, &str)] = &[("is", "reference")];
/// Of what is no reference.
const NONE: &[(&str, &str)] = &[];

fn list(name: &'static str) -> Port {
    mr_parts::planted::list(name, mr_parts::planted::apis(&mr_parts::library())).generators(&["listed"])
}

/// A port of a count, an edge type of its own.
fn count(name: &'static str) -> Port {
    let stored = mr_core::Stored::new(1, |v: &mr_core::Value| vec![*v.downcast_ref::<u32>().expect("a count")], |w: &[u32], _, _| Box::new(w[0]));
    Port::of::<u32>(name).modes(mr_core::asking::Modes::SYNCHRONOUS.or_other()).nothing_back().stored(stored).generators(&["counted"])
}

fn native() -> Vec<&'static str> {
    vec![mr_parts::planted::apis(&mr_parts::library()).0]
}

/// Two words, the first its knob `seed`, another each run where `moves`.
struct Listed {
    first: u32,
    moves: u32,
}

impl DynNode for Listed {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::words, vec![self.first, 7]);
        self.first += self.moves;
    }
}

fn listed() -> Component {
    Component {
        outputs: vec![list("words")],
        knobs: vec![
            KnobDecl { name: "seed", default: Some(1.0), doc: "the first word", range: Some((0.0, 255.0)), ..Default::default() },
            KnobDecl { name: "moves", default: Some(0.0), doc: "how much more it is each run", range: Some((0.0, 1.0)), ..Default::default() },
        ],
        functions: vec![FnDecl { writes: vec![Out::words.write(mr_core::Out::One)], apis: native(), pure: false, ..FnDecl::new("list", Domain::Once) }],
        meta: &[("is", "generator")],
        ..Component::new("Planted: two words.", mr_core::node_maker(|k| Box::new(Listed { first: k.get("seed") as u32, moves: k.get("moves") as u32 })))
    }
}

/// A count of two.
struct Counted;

impl DynNode for Counted {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::count, 2u32);
    }
}

fn counted() -> Component {
    Component {
        outputs: vec![count("count")],
        functions: vec![FnDecl { writes: vec![Out::count.write(mr_core::Out::One)], apis: native(), ..FnDecl::new("count", Domain::Once) }],
        meta: &[("is", "generator")],
        ..Component::new("Planted: a count.", mr_core::node_maker(|_| Box::new(Counted)))
    }
}

/// The sum of the first words of the inputs it adds, those given.
struct Adding(Vec<PortRole>);

impl DynNode for Adding {
    fn call(&mut self, _: usize, io: &mut Io) {
        let first = |input: &PortRole| io.read_if::<Vec<u32>>(*input).map_or(0, |v| v[0]);
        let sum = self.0.iter().map(first).sum::<u32>();
        io.write(Out::sum, vec![sum]);
    }
}

/// What a component does with an input it has: adds it where given, or reads it and adds nothing.
#[derive(Clone, Copy, PartialEq)]
enum Does {
    Adds,
    Reads,
}
use Does::{Adds, Reads};

mr_core::roles! { in { first, second, last, fourth, third } out { words, count, sum, next } }

mr_core::parts! { Planted { Words = "words", Reusing = "reusing", Whole = "whole", Bare = "bare" } }

/// A component stating `meta`, having `inputs`.
fn adding(meta: &'static [(&'static str, &'static str)], inputs: Vec<(Port, Does)>) -> Component {
    let added: Vec<bool> = inputs.iter().map(|(_, does)| *does == Adds).collect();
    let adds: Vec<PortRole> = inputs.iter().filter(|(_, does)| *does == Adds).map(|(p, _)| p.role()).collect();
    let reads = (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect();
    let known = move || {
        let answer = |name, by: u32| {
            let words: Vec<u32> = (0..added.len() as u32).map(|i| by * 10u32.pow(i)).collect();
            let sum = words.iter().zip(&added).filter(|(_, adds)| **adds).map(|(w, _)| *w).sum::<u32>();
            Known { name, at: vec![], frames: vec![Frame { inputs: words.iter().map(|w| given(vec![*w])).collect(), expect: vec![Some(Expect::stored(vec![sum]))] }] }
        };
        vec![answer("ones", 1), answer("threes", 3)]
    };
    Component {
        inputs: inputs.into_iter().map(|(p, _)| p).collect(),
        outputs: vec![list("sum")],
        functions: vec![FnDecl { reads, writes: vec![Out::sum.write(mr_core::Out::One)], apis: native(), ..FnDecl::new("add", Domain::Once) }],
        meta,
        known: if meta == REFERENCE { mr_core::known_maker(known) } else { mr_core::known_maker(mr_core::known::none) },
        ..Component::new("Planted: a sum.", mr_core::node_maker(move |_| Box::new(Adding(adds.clone()))))
    }
}

/// Having the required input and three of its own, needing all but the fourth.
fn whole() -> Component {
    adding(NONE, vec![(list("first"), Adds), (list("second"), Adds), (list("third"), Adds), (list("fourth").optional(), Adds)])
}

/// Having the required input and one of its own, needing the first alone.
fn bare() -> Component {
    adding(NONE, vec![(list("first"), Adds), (list("second").optional(), Adds)])
}

/// The sum of the first two, reusing the one of the run before where they are the same: what it
/// gave then, handed on to itself, is the two and their sum. `reused` counts those runs.
struct Reusing(Arc<AtomicU32>);

impl DynNode for Reusing {
    fn call(&mut self, _: usize, io: &mut Io) {
        let of = |input| io.read_if::<Vec<u32>>(input).map_or(0, |v| v[0]);
        let now = [of(In::first), of(In::second)];
        let last = io.read::<Vec<u32>>(In::last);
        let sum = match last[..] {
            [a, b, sum] if [a, b] == now => {
                self.0.fetch_add(1, Ordering::Relaxed);
                sum
            }
            _ => now[0] + now[1],
        };
        io.write(Out::sum, vec![sum]);
        io.write(Out::next, vec![now[0], now[1], sum]);
    }
}

fn reusing(reused: Arc<AtomicU32>) -> Component {
    let mut c = adding(NONE, vec![(list("first"), Adds), (list("second").optional(), Adds), (list("last"), Reads)]);
    c.outputs.push(list("next"));
    c.functions[0].writes.push(Write::Output { port: 1, how: mr_core::Out::One });
    c.new = mr_core::node_maker(move |_| Box::new(Reusing(reused.clone())));
    c
}

fn library(components: Vec<(&'static str, mr_core::MakeComponent)>) -> Library {
    let mut lib = mr_parts::library();
    lib.types_mut().extend([("planted_adds", adds::node_type as mr_core::MakeNodeType), ("planted_listed", words::node_type), ("planted_counted", counts::node_type)]);
    lib.components_mut().extend([
        ("listed", component_of::<words::Listed<'static>>(listed)),
        ("counted", component_of::<counts::Counted<'static>>(counted)),
        // The same as a source a structure may hold, which a generator is not.
        (Planted::Words.name(), component_of::<words::Listed<'static>>(|| Component { meta: NONE, ..listed() })),
    ]);
    lib.components_mut().extend(components);
    lib
}

fn of_type(make: impl Fn() -> Component + Send + Sync + 'static) -> mr_core::MakeComponent {
    component_of::<adds::Adds<'static>>(make)
}

/// What a component states of each input and output is held to its type's contract, the port named
/// where it does not fit; what the contract does not require is as the component says.
#[test]
fn a_component_states_what_its_type_allows() {
    let lib = library(vec![("whole", of_type(whole)), ("bare", of_type(bare)), ("reusing", of_type(|| reusing(Arc::default())))]);
    assert_eq!(mr_core::meta::refused(&lib), Vec::<String>::new());
    let said = |from: fn() -> Component, change: &dyn Fn(&mut Component)| {
        let mut c = mr_core::component_maker(from)();
        c.is = adds::node_type().is;
        change(&mut c);
        mr_core::meta::refusal(&lib, "odd", &c)
    };
    let without = |name: &'static str| move |c: &mut Component| retain_inputs(c, |p| p.name != name);
    let spared = |name: &'static str| move |c: &mut Component| c.inputs.iter_mut().filter(|p| p.name == name).for_each(|p| *p = p.clone().optional());
    let of_group = |name: &'static str| move |c: &mut Component| c.inputs.iter_mut().filter(|p| p.name == name).for_each(|p| *p = p.clone().one_of("either"));
    let needed = |name: &'static str| move |c: &mut Component| c.inputs.iter_mut().filter(|p| p.name == name).for_each(|p| *p = list(p.name));
    let ty = adds::node_type();
    let words = lib.component("listed").unwrap().outputs[0].category_name();
    let names = ["first", "second", "third", "last", "fourth"].map(|r| format!("`{r}` ({words})")).join("; ");
    assert_eq!((ty.inputs.len(), ty.input_names().join(" ").as_str()), (1, "first second third last fourth"));
    let odd = |why: String| Some(format!("component `odd` of node type `planted_adds`: {why}"));
    let lacks = |name: &str| odd(format!("it has the input `{name}` ({words}) of its type 0 times, not once"));
    let needs = |name: &str| odd(format!("it can do without its input `{name}`, which its type requires of every component"));
    // Required of every component.
    assert_eq!(said(whole, &without("first")), lacks("first"));
    assert_eq!(said(whole, &spared("first")), needs("first"));
    assert_eq!(said(whole, &of_group("first")), needs("first"));
    // Of a role alone: had or not, needed or not.
    for own in ["second", "third", "fourth"] {
        assert_eq!([said(whole, &without(own)), said(whole, &spared(own)), said(whole, &needed(own))], [None, None, None], "{own}");
    }
    // One the type does not name, though the component can do without it; one given twice.
    assert_eq!(said(bare, &|c| c.inputs.push(list("fifth").optional())), odd(format!("its input `fifth` ({words}) is none its type names: {names}")));
    assert_eq!(said(whole, &|c| c.inputs.push(list("fourth"))), odd(format!("it has the input `fourth` ({words}) of its type 2 times, not once")));
    // Outputs: one every component gives, one some give, one the type does not name.
    assert_eq!(said(whole, &|c| retain_outputs(c, |_| false)), odd(format!("it has the output `sum` ({words}) of its type 0 times, not once")));
    let given_too = |c: &mut Component| {
        c.outputs.push(list("next"));
        c.functions[0].writes.push(Write::Output { port: 1, how: mr_core::Out::One });
    };
    assert_eq!(said(whole, &given_too), None);
    let gives = format!("`sum` ({words}); `next` ({words})");
    assert_eq!(said(whole, &|c| c.outputs.push(list("more"))), odd(format!("its output `more` ({words}) is none its type names: {gives}")));
}

/// The type fixes the edge type of every role, required of every component or not: one giving a role
/// another is refused, naming both types, at an input as at an output, and at an input only a strategy
/// reads.
#[test]
fn a_role_has_the_edge_type_its_type_gives_it() {
    let lib = library(vec![("whole", of_type(whole))]);
    let (words, number) = (list("first").category_name(), count("first").category_name());
    let said = |change: &dyn Fn(&mut Component)| {
        let mut odd = mr_core::component_maker(|| reusing(Arc::default()))();
        odd.is = adds::node_type().is;
        assert_eq!(mr_core::meta::refusal(&lib, "odd", &odd), None);
        change(&mut odd);
        mr_core::meta::refusal(&lib, "odd", &odd)
    };
    let fixed = |what: &str| Some(format!("component `odd` of node type `planted_adds`: its {what} is of edge type {number}, which its type fixes as {words}"));
    assert_eq!(said(&|c| c.inputs[0] = count("first")), fixed("input `first`"));
    assert_eq!(said(&|c| c.inputs[1] = count("second").optional()), fixed("input `second`"));
    assert_eq!(said(&|c| c.outputs[1] = count("next")), fixed("output `next`"));
    let mut lib = mr_parts::library();
    mr_testing::retyped(&mut lib, "changes_volume", || {
        let mut ty = mr_parts::library().types().iter().find(|t| t.0 == "changes_volume").expect("listed").1();
        let read = ty.input_roles.iter_mut().find(|r| r.name == "heuristic").expect("a strategy's");
        read.edge = mr_core::EdgeOf::of::<Vec<u32>>();
        ty
    });
    let refused = mr_core::meta::refused(&lib);
    assert!(!refused.is_empty() && refused.iter().all(|r| r.contains("its input `heuristic` is of edge type")), "{refused:?}");
}

/// The type's inputs, in its order.
const ALL: [In; 4] = [In::first, In::second, In::third, In::fourth];

/// `component` as `n`, its input of index `k` in the type's order fed `10^k` where `fed` says.
fn summed(component: Planted, fed: &[In]) -> BuiltStructure {
    built(|s| {
        let n = s.add(component).named("n");
        for (k, input) in ALL.iter().enumerate().filter(|(_, i)| fed.contains(i)) {
            let from = s.add(Planted::Words).named(&format!("of_{}", input.name()));
            from.knob("seed", 10f64.powi(k as i32));
            n.read(*input, from.out(Out::words));
        }
        s.output(n.out(Out::sum)).named("sum");
    })
}

fn refusals(g: &BuiltStructure, lib: &Library) -> Vec<String> {
    Program::compile(g, lib).err().into_iter().flatten().map(|e| e.to_string()).collect()
}

/// A structure leaving unconnected an input the component there needs is refused by the input's
/// name, whether its type requires it or the component alone; one it does not need may be left.
#[test]
fn an_input_its_component_needs_is_connected_or_refused_by_name() {
    let lib = library(vec![("whole", of_type(whole)), ("bare", of_type(bare))]);
    for (component, needs) in [(Planted::Whole, &ALL[..3]), (Planted::Bare, &ALL[..1])] {
        for (k, left) in ALL.iter().enumerate() {
            let fed: Vec<In> = ALL.into_iter().filter(|i| i != left).collect();
            let g = summed(component, &fed);
            if needs.contains(left) {
                let said = refusals(&g, &lib);
                assert!(said.len() == 1 && said[0].contains(&format!("needs input `{}`, which is not connected", left.name())), "{component:?} without {left:?}: {said:?}");
                continue;
            }
            let has = if component == Planted::Whole { 1111 } else { 11 };
            let less = if component == Planted::Whole || k < 2 { 10u32.pow(k as u32) } else { 0 };
            assert_eq!(stored_words(&mut Program::compile(&g, &lib).unwrap_or_else(|e| panic!("{component:?} without {left:?}: {e:?}")))["sum"], [has - less]);
        }
    }
}

/// An input only some components have, needed by them or not, connected, waits where a component lacking
/// it is put, one the component before needed too: its edge is held, unread, and read again by
/// the component put back. One the type does not name is refused.
#[test]
fn an_edge_waits_for_a_component_having_an_input_of_its_role() {
    let lib = library(vec![("whole", of_type(whole)), ("bare", of_type(bare))]);
    let first = summed(Planted::Whole, &ALL);
    let mut g = first.clone();
    for (component, sum) in [("whole", 1111), ("bare", 11), ("whole", 1111)] {
        Settings::parse([format!("n={component}").as_str()]).unwrap().apply(&mut g, &lib, &[]).unwrap();
        assert_eq!(g.edges, first.edges, "{component}");
        let mut p = Program::compile(&g, &lib).unwrap_or_else(|e| panic!("{component}: {e:?}"));
        assert_eq!(stored_words(&mut p)["sum"], [sum], "{component}");
        let read: Vec<bool> = ["n.third", "n.fourth"].iter().map(|to| p.edges().iter().any(|e| e.edge.contains(to))).collect();
        assert_eq!(read, [component == "whole"; 2], "{component}");
        // The program says which stand unread, by both their ends.
        let unread: Vec<String> = first.edges.iter().filter(|e| ["third", "fourth"].contains(&&*e.to.port)).map(|e| format!("{} -> {}", e.from, e.to)).collect();
        assert_eq!(p.unread(), if component == "bare" { &unread[..] } else { &[] }, "{component}");
    }
    assert_eq!(g, first);
    g.edges[3].to.port = "fifth".into();
    let said = refusals(&g, &lib);
    assert!(said.iter().any(|e| e.contains("no input `fifth`")), "{said:?}");
}

/// A technique handing its results on to itself.
fn itself(s: &Structure, moves: f64) {
    let from = s.add(Planted::Words).named("from");
    from.knob("seed", 5.0).knob("moves", moves);
    let n = s.add(Planted::Reusing).named("n");
    n.read(In::first, from.out(Out::words));
    n.read(In::last, n.out(Out::next)).late();
    s.output(n.out(Out::sum)).named("sum");
}

/// An output only a technique gives, fed late into its own node: it reuses its result of the run
/// before while what it is given stays. A component having neither stands there, both ends of the
/// edge lacking, and the technique put back reads it again; another node reading that output of
/// it is refused by the output's name.
#[test]
fn a_technique_hands_its_results_on_to_itself() {
    let reused = Arc::new(AtomicU32::new(0));
    let counted = reused.clone();
    let lib = library(vec![("bare", of_type(bare)), ("reusing", of_type(move || reusing(counted.clone())))]);
    let g = built(|s| itself(s, 0.0));
    let run = |g: &BuiltStructure| {
        let before = reused.load(Ordering::Relaxed);
        let mut p = Program::compile(g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
        let sums: Vec<u32> = (0..4).map(|_| stored_words(&mut p)["sum"][0]).collect();
        (sums, reused.load(Ordering::Relaxed) - before)
    };
    assert_eq!(run(&g), (vec![5; 4], 3));
    assert_eq!(run(&built(|s| itself(s, 1.0))), (vec![5, 6, 7, 8], 0));
    let mut swapped = g.clone();
    for (component, reuses) in [("bare", 0), ("reusing", 3)] {
        Settings::parse([format!("n={component}").as_str()]).unwrap().apply(&mut swapped, &lib, &[]).unwrap();
        assert_eq!(run(&swapped), (vec![5; 4], reuses), "{component}");
    }
    assert_eq!(swapped, g);
    let read = |component: Planted| {
        built(|s| {
            let from = s.add(Planted::Words).named("from");
            let n = s.add(component).named("n");
            n.read(In::first, from.out(Out::words));
            s.output(n.out(Out::next)).named("next");
        })
    };
    let said = refusals(&read(Planted::Bare), &lib);
    assert!(said.iter().any(|e| e.contains("no output `next`")), "{said:?}");
}

/// A component put in another's place gives every output that is read there, else it is refused, the
/// output and each of its readers named: a node, an output node, an edge late. The edges stay as they
/// were, and the component put back is read again. Where nobody reads what it lacks, it stands there.
#[test]
fn a_component_lacking_an_output_that_is_read_is_refused_by_it_and_its_readers() {
    let lib = library(vec![("bare", of_type(bare)), ("reusing", of_type(|| reusing(Arc::default())))]);
    let of = |read: bool| {
        built(|s| {
            let from = s.add(Planted::Words).named("from");
            let n = s.add(Planted::Reusing).named("n");
            n.read(In::first, from.out(Out::words));
            n.read(In::last, from.out(Out::words));
            let (after, later) = (s.add(Planted::Bare).named("after"), s.add(Planted::Bare).named("later"));
            let given = || n.out(if read { Out::next } else { Out::sum });
            after.read(In::first, given());
            later.read(In::first, given()).late();
            s.output(after.out(Out::sum)).named("sum");
            s.output(later.out(Out::sum)).named("past");
            s.output(given()).named("shown");
        })
    };
    let put = |g: &mut BuiltStructure, component: &str| Settings::parse([format!("n={component}").as_str()]).unwrap().apply(g, &lib, &[]).unwrap();
    let first = of(true);
    let mut g = first.clone();
    Program::compile(&g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    put(&mut g, "bare");
    assert_eq!(g.edges, first.edges);
    let said = refusals(&g, &lib);
    for reader in ["`after.first`", "`later.first`", "the output `shown`"] {
        assert!(said.iter().any(|e| e.contains("n.next") && e.contains("no output `next`") && e.contains(&format!("read by {reader}"))), "{reader}: {said:?}");
    }
    assert_eq!(said.len(), 3, "{said:?}");
    put(&mut g, "reusing");
    assert_eq!(g, first);
    Program::compile(&g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let mut unread = of(false);
    put(&mut unread, "bare");
    Program::compile(&unread, &lib).unwrap_or_else(|e| panic!("{e:?}"));
}

fn checked(reference: fn() -> Component, technique: mr_core::MakeComponent) -> Score {
    let compared = mr_core::component_maker(move || Component { tested: Some("adds_reference"), ..technique() });
    let lib = library(vec![("adds_reference", of_type(reference)), ("technique", compared)]);
    let scores = check(&lib, "technique", &Sampling { seeds: vec![1, 2], frames: 2, ways: Sampling::WAYS });
    let [score] = &scores[..] else { panic!("{} scores", scores.len()) };
    score.clone()
}

fn fraction(s: &Score) -> f64 {
    let i = s.outcome.as_ref().unwrap_or_else(|e| panic!("{s}: {e}"));
    assert!(i.total > 0, "{s}");
    i.fraction()
}

/// Holds that score `s` and its verdict mark its component as not fully tested by
/// `by` alone, or not at all.
fn marked(s: &Score, by: Option<&str>) {
    let verdict = mr_core::guard::Records::default().judge(&library(vec![]), std::slice::from_ref(s));
    for said in [s.to_string(), verdict[0].to_string()] {
        let mark = by.map(|by| format!("not fully tested: {by}"));
        assert!(mark.as_ref().map_or(!said.contains("not fully tested"), |m| said.contains(m)), "{by:?}: {said}");
    }
}

/// An input that is its component's own is fed to it though its reference lacks it, or takes one value
/// where it takes a list: it is right whatever it reads there, and wrong where it adds it, and marked as
/// not fully tested at that input. One the reference requires and the component
/// lacks, or takes as a list, is refused, naming both, and nothing is scored; one the
/// reference does without is left unconnected there.
#[test]
fn an_input_its_reference_lacks_is_fed_and_one_its_reference_requires_is_had() {
    fn plain() -> Component {
        Component { meta: REFERENCE, ..adding(REFERENCE, vec![(list("first"), Adds), (list("second"), Adds)]) }
    }
    fn more(meta: &'static [(&'static str, &'static str)], does: Does) -> Component {
        adding(meta, vec![(list("first"), Adds), (list("second"), Adds), (list("third"), does)])
    }
    let plainly = || of_type(|| Component { known: mr_core::known_maker(mr_core::known::none), meta: NONE, ..plain() });
    for (does, share) in [(Reads, 1.0), (Adds, 0.0)] {
        let s = checked(plain, of_type(move || more(NONE, does)));
        assert_eq!(fraction(&s), share, "{s}");
        marked(&s, Some("input `third` (its reference has none of that role)"));
    }
    marked(&checked(plain, plainly()), None);
    let words = list("third").category_name();
    let other_type = format!("a list of {words}");
    let other = || adding(NONE, vec![(list("first"), Adds), (list("second"), Adds), (list("third").list(), Reads)]);
    for (technique, has) in [(plainly(), "none of that role".to_string()), (of_type(other), format!("one of `{other_type}` there"))] {
        let s = checked(|| more(REFERENCE, Reads), technique);
        let why = &s.outcome.as_ref().expect_err("refused").why;
        assert_eq!(why, &format!("component `technique` of node type `planted_adds` names as its reference `adds_reference`, which requires the input `third` (`{words}`), where the component has {has}"));
    }
    let spared = || adding(REFERENCE, vec![(list("first"), Adds), (list("second"), Adds), (list("third").optional(), Adds)]);
    let s = checked(spared, plainly());
    assert_eq!(fraction(&s), 1.0);
    marked(&s, None);
    marked(&checked(spared, of_type(|| more(NONE, Adds))), None);
    let s = checked(spared, of_type(other));
    assert_eq!(fraction(&s), 1.0, "each is fed its own: {s}");
    marked(&s, Some(&format!("input `third` (`{other_type}` here, `{words}` in its reference)")));
}

/// An output only some components give is compared with nothing where the reference does not
/// give it, right or wrong, and the score and its verdict say so; where the reference gives it,
/// it is compared as any other.
#[test]
fn an_output_no_reference_gives_is_compared_with_nothing_and_said() {
    fn reference() -> Component {
        adding(REFERENCE, vec![(list("first"), Adds), (list("second").optional(), Adds)])
    }
    fn giving() -> Component {
        struct Both;
        impl DynNode for Both {
            fn call(&mut self, _: usize, io: &mut Io) {
                let of = |input| io.read_if::<Vec<u32>>(input).map_or(0, |v| v[0]);
                let (a, b) = (of(In::first), of(In::second));
                io.write(Out::sum, vec![a + b]);
                io.write(Out::next, vec![a, b, 0]);
            }
        }
        let mut c = reference();
        c.outputs.push(list("next"));
        c.functions[0].writes.push(Write::Output { port: 1, how: mr_core::Out::One });
        c.new = mr_core::node_maker(|_| Box::new(Both));
        c.known = mr_core::known_maker(|| {
            let answer = |name, a: u32, b: u32| {
                let expect = vec![Some(Expect::stored(vec![a + b])), Some(Expect::stored(vec![a, b, 0]))];
                Known { name, at: vec![], frames: vec![Frame { inputs: vec![given(vec![a]), given(vec![b])], expect }] }
            };
            vec![answer("one and two", 1, 2), answer("five and three", 5, 3)]
        });
        c
    }
    let technique = || of_type(|| reusing(Arc::default()));
    let outputs = |s: &Score| s.outcome.as_ref().unwrap().outputs.iter().map(|o| o.output.clone()).collect::<Vec<_>>();
    let s = checked(reference, technique());
    assert_eq!((fraction(&s), outputs(&s)), (1.0, vec!["sum".to_string()]), "{s}");
    let last = "input `last` (its reference has none of that role)";
    marked(&s, Some(&format!("{last}, output `next` (compared with nothing: its reference has none of that role)")));
    let s = checked(giving, technique());
    assert_eq!(outputs(&s), vec!["sum".to_string(), "next".to_string()], "{s}");
    assert!(fraction(&s) < 1.0 && !s.to_string().contains("compared with nothing"), "the third word differs: {s}");
}
