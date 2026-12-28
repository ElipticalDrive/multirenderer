//! What is said over an edge both ways where its source is a node instance: planted numbers whose
//! receivers say back how many they want, in a type of its own, so nothing of a world is in it.
use std::sync::{Arc, Mutex};

use super::*;
use crate::{
    Node, Domain, DynInstance, FnDecl, Io, KnobDecl, Out, Port, Read, Value, Write,
    members::{Through, through},
    model::Access,
    pipeline::{BuiltPipeline, Pipeline},
};

crate::parts! {
    Kind {
        Source = "source", Joins = "joins", Asks = "asks", Passive = "passive", Halves = "halves",
        EndsSource = "ends_source", EndsReceiver = "ends_receiver", Wishes = "wishes",
        Keeps = "keeps", Other = "other", All = "all", SaysApart = "says_apart",
    }
}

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
    Port::of::<List>(name).stored(crate::Stored::new(1, upload, |w, _, _| Box::new(List(w.to_vec())))).back(|role| wish(crate::Role::name(role)))
}

/// What the source heard, a value a run.
type Heard = Arc<Mutex<Vec<Option<Vec<u32>>>>>;

/// Gives the number of its run and says it, keeping what it hears.
struct Source(Heard);

impl DynInstance for Source {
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

impl DynInstance for Receives {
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

/// Gives the number of its run, and by a function of its own, reading that number of its node
/// instance and no state, says it: a function that runs apart from the other.
struct Halves(u32);

impl DynInstance for Halves {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            self.0 += 1;
            return io.put(0, List(vec![self.0]));
        }
        let seen = io.value(1).map_or(vec![], |v| v.downcast_ref::<List>().expect("a list").0.clone());
        io.put(1, Said(seen));
    }
}

/// Per object made of a node, how often it was called and dropped.
type Uses = Arc<Mutex<Vec<[u32; 2]>>>;

/// A node's object counting its uses, and which of those made it is.
struct Used(Box<dyn DynInstance>, Uses, usize);

impl DynInstance for Used {
    fn call(&mut self, f: usize, io: &mut Io) {
        self.1.lock().unwrap()[self.2][0] += 1;
        self.0.call(f, io);
    }
}

impl Drop for Used {
    fn drop(&mut self) {
        self.1.lock().unwrap()[self.2][1] += 1;
    }
}

/// Gives the number of its run; by a function of its own, reading of its node instance what that
/// gave or was told and no state, says it to its source: a function that runs apart from the other.
struct SaysApart(u32);

impl DynInstance for SaysApart {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            self.0 += 1;
            return io.put(0, List(vec![self.0]));
        }
        Says.call(0, io);
    }
}

/// What the function apart of [`SaysApart`] is called on where its node states an object beside.
struct Says;

impl DynInstance for Says {
    fn call(&mut self, _: usize, io: &mut Io) {
        let of = |v: &Value| v.downcast_ref::<List>().map(|l| &l.0).or(v.downcast_ref::<Said>().map(|s| &s.0)).expect("a list or what is said").clone();
        io.put(1, Said(io.value(1).map_or(vec![], of)));
    }
}

/// The library with `says_apart` ([`SaysApart`]), counting the uses of each object made of it, its
/// function apart called on one `beside` it or on its own, and reading what its node instance was
/// `told`, else what that gave.
fn counting_uses(heard: &Heard, uses: &Uses, beside: bool, told: bool) -> Library {
    let (mut lib, uses) = (library(heard), uses.clone());
    let new = crate::instance_maker(move |_| {
        let mut all = uses.lock().unwrap();
        all.push([0; 2]);
        Box::new(Used(Box::new(SaysApart(0)), uses.clone(), all.len() - 1))
    });
    let f = |reads, writes, pure, name| FnDecl { reads, writes, apis: vec!["native"], pure, ..FnDecl::new(name, Domain::Once) };
    let input = |input| Read::Input { input, how: Access::AtAny };
    let put = |port| Write::Output { port, how: Out::One };
    let seen = if told { wish("seen").reads_own(crate::PortRole::of("told")) } else { list("seen").passive().reads_own(crate::PortRole::of("out")) };
    let node = Node {
        inputs: vec![list("in").strategies([strategy("some")]), seen.optional(), wish("told").hears("in")],
        outputs: vec![list("out"), wish("wish").says("in")],
        functions: vec![
            f(vec![input(0), input(2), Read::State], vec![put(0), Write::State], false, "count"),
            // Reading what was told, its part runs nothing where nothing tells; else it runs without
            // a function nobody hears.
            f(vec![input(1)], vec![put(1)], !told, "say"),
        ],
        beside: beside.then(|| (1, crate::instance_maker(|_| Box::new(Says)))),
        doc: "",
        ..Node::new(new)
    };
    lib.nodes_mut().push(("says_apart", crate::node_maker(move || node.clone())));
    lib
}

/// No object of a node is made that is not called, though a function of it runs apart from the
/// others: one where nobody hears what that says, or where it is called on another beside; else one
/// for each. Each is dropped once. Heard only after a switch, the function has what it runs on.
#[test]
fn a_function_apart_has_an_object_of_its_node_only_where_it_is_called_on_it() {
    for (beside, told) in [(false, false), (false, true), (true, false), (true, true)] {
        let (heard, uses) = (Heard::default(), Uses::default());
        let lib = counting_uses(&heard, &uses, beside, told);
        let read = |hears: bool| {
            let s = Pipeline::default();
            let (says, shows) = (s.add(Kind::SaysApart).named("says"), s.add(Kind::Joins).named("shows"));
            match hears {
                true => says.read("in", s.add(Kind::Source).named("s").out("out")),
                false => {
                    let (given, deaf) = (s.input(&list("").category_name()).named("given"), s.add(Kind::Joins).named("deaf"));
                    ["a", "b"].iter().for_each(|i| _ = deaf.read(*i, given));
                    says.read("in", deaf.out("out"))
                }
            };
            ["a", "b"].iter().for_each(|i| _ = shows.read(*i, says.out("out")).asynchronous());
            s.output(shows.out("out")).named("out");
            s.built().unwrap_or_else(|e| panic!("{e}"))
        };
        let compile = |hears| CompiledPipeline::compile_with(&read(hears), &lib, unmerged(true)).unwrap_or_else(|e| panic!("{e:?}"));
        let take = || std::mem::take(&mut *uses.lock().unwrap());
        // How many are there, each called, and those dropped before.
        let there = |dropped: usize| {
            let uses = uses.lock().unwrap().clone();
            assert!(uses.iter().all(|u| u[0] > 0), "beside {beside}, told {told}: one never called: {uses:?}");
            assert!(uses.iter().enumerate().all(|(k, u)| u[1] == u32::from(k < dropped)), "beside {beside}, told {told}: {uses:?}");
            uses.len() - dropped
        };
        let mut p = compile(false);
        ask(&mut p, 4);
        assert_eq!(there(0), 1, "beside {beside}, told {told}, nobody hears");
        p.restart().unwrap_or_else(|e| panic!("{e}"));
        ask(&mut p, 4);
        assert_eq!(there(1), 1, "beside {beside}, told {told}, started over");
        if told {
            p.take_pipeline(&read(true));
            p.finish_builds();
            p.took_pipeline().expect("compiled").unwrap();
            ask(&mut p, 8);
            assert!(!last(&heard).is_empty(), "beside {beside}: heard after the switch");
        }
        drop(p);
        assert!(take().iter().all(|u| u[1] == 1), "beside {beside}, told {told}: each dropped once");
        let mut p = compile(true);
        ask(&mut p, 8);
        assert_eq!(there(0), if beside { 1 } else { 2 }, "beside {beside}, told {told}, heard");
    }
}

fn halves() -> Node {
    let f = |reads, writes, name| FnDecl { reads, writes, apis: vec!["native"], pure: false, ..FnDecl::new(name, Domain::Once) };
    let put = |port| Write::Output { port, how: Out::One };
    Node {
        inputs: vec![wish("wanted").hears("out"), list("seen").passive().reads_own(crate::PortRole::of("out"))],
        outputs: vec![list("out"), wish("told").says("out")],
        functions: vec![
            f(vec![Read::Input { input: 0, how: Access::AtAny }, Read::State], vec![put(0), Write::State], "count"),
            f(vec![Read::Input { input: 1, how: Access::AtAny }], vec![put(1)], "tell"),
        ],
        doc: "",
        ..Node::new(crate::instance_maker(|_| Box::new(Halves(0))))
    }
}

struct Joins;

impl DynInstance for Joins {
    fn call(&mut self, _: usize, io: &mut Io) {
        let all = [0, 1].map(|i| io.input::<List>(i).0.clone()).concat();
        io.put(0, List(all));
    }
}

fn library(heard: &Heard) -> Library {
    let instance = |inputs: Vec<Port>, outputs: Vec<Port>, new| {
        let reads = (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect();
        let writes = (0..outputs.len()).map(|port| Write::Output { port, how: Out::One }).collect();
        Node {
            inputs,
            outputs,
            functions: vec![FnDecl { reads, writes, apis: vec!["native"], pure: false, ..FnDecl::new("f", Domain::Once) }],
            knobs: vec![KnobDecl { name: "wants", ..KnobDecl::NONE }],
            doc: "",
            ..Node::new(new)
        }
    };
    let receives = |says: bool| crate::instance_maker(move |k| Box::new(Receives(k.get("wants") as u32, says, 0)));
    let heard = heard.clone();
    let source = crate::instance_maker(move |_| Box::new(Source(heard.clone())));
    let takes = |name| list(name);
    let all = [
        ("source", instance(vec![wish("wanted").hears("out")], vec![list("out"), wish("told").says("out")], source)),
        ("asks", instance(vec![takes("in").strategies([strategy("some")]), wish("told").hears("in")], vec![list("out"), wish("wish").says("in")], receives(true))),
        ("all", Node {
            asks: Some(Arc::new(|c| c)),
            ..instance(vec![takes("in").strategies([strategy("all").idle()]), wish("told").hears("in")], vec![list("out")], receives(false))
        }),
        ("passive", instance(vec![takes("in").passive(), wish("told").hears("in")], vec![list("out")], receives(false))),
        ("halves", halves()),
        ("joins", instance(vec![list("a").passive(), list("b").passive()], vec![list("out")], crate::instance_maker(|_| Box::new(Joins)))),
    ];
    let apis = super::tests::apis().into_iter().filter(|a| a.0 == "native").collect();
    Library::new(all.into_iter().map(|(n, c)| (n, crate::node_maker(move || c.clone()))).collect(), vec![], apis)
}

/// A strategy of the name, which its node instance's own function is.
fn strategy(name: &'static str) -> crate::Choice {
    crate::Choice::new::<Receives>(crate::strategy::STRATEGY, name, &[], ())
}

/// The source read by two receivers of the nodes `kinds`, the first wanting 3 and the second 5,
/// the first's edge asynchronous or not; what both give joined.
fn read_by(kinds: [Kind; 2], asynchronous: bool) -> BuiltPipeline {
    let s = Pipeline::default();
    let source = s.add(Kind::Source).named("s");
    let all = s.add(Kind::Joins).named("both");
    for (kind, name, to, wants) in [(kinds[0], "one", "a", 3.0), (kinds[1], "two", "b", 5.0)] {
        let reader = s.add(kind).named(name).knob("wants", wants);
        let edge = reader.read("in", source.out("out"));
        if asynchronous && name == "one" {
            edge.asynchronous();
        }
        all.read(to, reader.out("out"));
    }
    s.output(all.out("out")).named("out");
    s.built().unwrap_or_else(|e| panic!("{e}"))
}

/// What the receivers of a node instance's edge say reaches it in the run after, that of two as
/// one; what the node instance says reaches each with the value it is said of. A passive reader
/// says nothing and hears nothing, and does not stand in the way of the other.
#[test]
fn what_receivers_say_reaches_the_node_writing_their_edge_in_the_run_after() {
    for (kinds, wants) in [([Kind::Asks, Kind::Asks], &[3, 5][..]), ([Kind::Asks, Kind::Passive], &[3])] {
        let heard = Heard::default();
        let mut p = CompiledPipeline::compile(&read_by(kinds, false), &library(&heard)).unwrap_or_else(|e| panic!("{e:?}"));
        for run in 1..=4 {
            let out = p.next_values().unwrap_or_else(|f| panic!("{f}"));
            assert_eq!(out.len(), 1, "what is said is no output: {out:?}");
            let second = if kinds[1] == Kind::Asks { vec![run, run] } else { vec![run] };
            assert_eq!(out[0].words[..], [vec![run, run], second].concat(), "{kinds:?}, run {run}: told with the value it is said of");
        }
        let after = |run: u32| Some(wants.iter().map(|w| run * 10 + w).collect());
        assert_eq!(*heard.lock().unwrap(), [Some(vec![]), after(1), after(2), after(3)], "{kinds:?}");
    }
}

/// Where one receiver with strategies says nothing it wants all, so all is wanted: the pipeline is
/// compiled as the compiled pipeline stated it, and so is one nobody of which says anything.
#[test]
fn where_one_receiver_wants_all_nothing_is_said_over_its_edge() {
    let lib = library(&Heard::default());
    let made = |kinds, stage| through(&read_by(kinds, false), &lib, stage).unwrap_or_else(|e| panic!("{e:?}")).pipeline;
    for kinds in [[Kind::Asks, Kind::All], [Kind::All, Kind::All], [Kind::Passive, Kind::All], [Kind::Passive, Kind::Passive]] {
        assert_eq!(made(kinds, Through::Back), made(kinds, Through::Members), "{kinds:?}");
    }
    assert_ne!(made([Kind::Asks, Kind::Asks], Through::Back), made([Kind::Asks, Kind::Asks], Through::Members));
}

/// A receiver, `one` or by another name, reading in its own run a source that `hears` what it wants
/// or a node that hears nothing.
fn read_from(hears: bool, receiver: &str) -> BuiltPipeline {
    let s = Pipeline::default();
    let from = if hears { s.add(Kind::Source).named("s") } else { s.add(Kind::Joins).named("deaf") };
    if !hears {
        let given = s.input(&list("").category_name()).named("given");
        ["a", "b"].iter().for_each(|i| _ = from.read(*i, given));
    }
    let one = s.add(Kind::Asks).named(receiver).knob("wants", 3.0);
    one.read("in", from.out("out"));
    s.output(one.out("out")).named("out");
    s.built().unwrap_or_else(|e| panic!("{e}"))
}

/// [`library`], its receiver `asks` declaring the state it holds, made of what it hears too, where
/// `declared`: it then starts over with what it is made of.
fn keeping_state(heard: &Heard, declared: bool) -> Library {
    let mut lib = library(heard);
    if !declared {
        return lib;
    }
    let mut asks = lib.node("asks").expect("listed");
    asks.functions[0].reads.push(Read::State);
    asks.functions[0].writes.push(Write::State);
    lib.nodes_mut().retain(|n| n.0 != "asks");
    lib.nodes_mut().push(("asks", crate::node_maker(move || asks.clone())));
    lib
}

/// What `p` runs becomes `g`, which takes over at once.
fn hand(p: &mut CompiledPipeline, g: &BuiltPipeline) {
    p.take_pipeline(g);
    p.finish_builds();
    p.took_pipeline().expect("compiled").unwrap_or_else(|e| panic!("{e:?}"));
}

/// A receiver switched while it runs from what hears nothing to a source that hears, and back, any
/// number of times, reads what it would compiled so: each source begun hears nothing in its first
/// run and what was wanted of it in the one before from then on, and what it tells arrives with the
/// value it is told of. So the receiver that goes on, one whose state starts over, being made of
/// what the source tells, and another one, begun with the source.
#[test]
fn a_source_that_hears_switched_to_runs_as_compiled_with_it() {
    for (declared, other) in [(false, false), (false, true), (true, false), (true, true)] {
        let said = format!("state declared {declared}, another receiver {other}");
        let (heard, fresh) = (Heard::default(), Heard::default());
        let compile = |g: &BuiltPipeline, heard| CompiledPipeline::compile(g, &keeping_state(heard, declared)).unwrap_or_else(|e| panic!("{e:?}"));
        let given = ask(&mut compile(&read_from(true, "one"), &fresh), 4);
        assert_eq!(given, [[1, 1], [2, 2], [3, 3], [4, 4]], "{said}");
        let (unheard, hearing) = (read_from(false, "one"), read_from(true, if other { "two" } else { "one" }));
        let mut p = compile(&unheard, &heard);
        assert_eq!(ask(&mut p, 2).concat(), [0; 0], "{said}");
        for turn in 0..3 {
            hand(&mut p, &hearing);
            heard.lock().unwrap().clear();
            assert_eq!(ask(&mut p, 4), given, "{said}, turn {turn}: as compiled so");
            // The runs the receiver made before, where it goes on.
            let before = if declared || other { 0 } else { 2 + turn * 6 };
            let wanted = |run: u32| Some(vec![(before + run) * 10 + 3]);
            assert_eq!(*heard.lock().unwrap(), [Some(vec![]), wanted(1), wanted(2), wanted(3)], "{said}, turn {turn}");
            hand(&mut p, &unheard);
            assert_eq!(ask(&mut p, 2).concat(), [0; 0], "{said}, turn {turn}: back");
        }
    }
}

/// The source read by the receivers `one` and, where `both`, `two`, over asynchronous edges; each
/// `apart`, a section of its own, or of the one asked for.
fn read_apart(both: bool, apart: bool) -> BuiltPipeline {
    let s = Pipeline::default();
    let source = s.add(Kind::Source).named("s");
    let all = s.add(Kind::Joins).named("both");
    let read = |name: &str, wants: f64, to: &[&'static str]| {
        let reader = s.add(Kind::Asks).named(name).knob("wants", wants);
        reader.read("in", source.out("out")).asynchronous();
        for to in to {
            let edge = all.read(*to, reader.out("out"));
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

fn deterministic(g: &BuiltPipeline, heard: &Heard) -> CompiledPipeline {
    let options = Options { deterministic: true, merge: crate::Merge::Off, ..Options::default() };
    CompiledPipeline::compile_with(g, &library(heard), options).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The section of node instance `instance` starts no run until this is dropped.
fn paused(p: &CompiledPipeline, instance: &str) -> crate::asynchronous::Paused {
    let at = p.producers.iter().position(|s| s.has(instance)).expect("a section of its own");
    crate::asynchronous::Paused::new(&p.producers[at..=at])
}

fn ask(p: &mut CompiledPipeline, times: usize) -> Vec<Vec<u32>> {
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
    p.take_pipeline(&read_apart(false, false));
    p.finish_builds();
    p.took_pipeline().expect("compiled").unwrap();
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
    other.instances.iter_mut().for_each(|n| renamed(&mut n.id));
    other.edges.iter_mut().for_each(|e| [&mut e.from, &mut e.to].into_iter().for_each(|end| renamed(&mut end.instance)));
    p.take_pipeline(&other);
    p.finish_builds();
    p.took_pipeline().expect("compiled").unwrap();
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
    g.instances.iter_mut().find(|n| n.id == "s").unwrap().node = "halves".into();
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
    let mut g = read_by([Kind::Asks, Kind::Asks], false);
    let refused = |g: &BuiltPipeline| -> Vec<(String, String)> {
        let of_kind = |e: Invalid| (e.why == Why::NotBuilt).then_some((e.at, e.reason));
        CompiledPipeline::refused(g, &library(&Heard::default()), Options::default()).into_iter().filter_map(of_kind).collect()
    };
    assert_eq!(refused(&g), []);
    g.edges.iter_mut().find(|e| e.to.instance == "one").unwrap().gates.push(Default::default());
    let over = refused(&g);
    assert!(matches!(&over[..], [(at, why)] if at.starts_with("s.out -> one.in") && why.contains("by `one` over a gated edge: not built")), "{over:?}");
}

/// What is said back to an input node read by a section at its own pace reaches whatever gives that
/// input its values; what that says is taken with the value it is said of, whether the section
/// reads the input at once or asynchronously.
#[test]
fn an_input_read_at_its_own_pace_hears_and_is_heard_with_its_values() {
    for asynchronous in [false, true] {
        let s = Pipeline::default();
        let input = s.input(&list("").category_name()).named("given");
        let (one, joins) = (s.add(Kind::Asks).named("one").knob("wants", 3.0), s.add(Kind::Joins).named("both"));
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
            p.set_input(&crate::asking::told("given"), &element(wish("")), vec![run]).unwrap();
            p.set_input("given", &element(list("")), vec![run]).unwrap();
            given.extend(ask(&mut p, 1).concat());
            said.extend(p.carry(vec![]).into_iter().filter_map(|(input, r)| Some((input, r.wants.filter(|w| !w.is_empty())?))));
        }
        assert!(given.len() >= 20 && given.chunks(2).all(|v| v[0] == v[1] || v[0] == 0), "asynchronous {asynchronous}: {given:?}");
        let said: Vec<u32> = said.iter().map(|(input, w)| (input == "given").then_some(w[0]).expect("said to it")).collect();
        assert!(said.is_sorted() && said.last().is_some_and(|w| *w > 50 && w % 10 == 3), "asynchronous {asynchronous}: {said:?}");
    }
}

/// What the source of an input node tells of its values goes wherever the pipeline wires it: to an
/// input of its type of a node instance that asks for nothing, reading another value, and to an
/// output node; whether or not anybody wants less than all. The pipeline written out builds the
/// same.
#[test]
fn what_an_input_s_source_tells_is_wired_as_any_output() {
    for asks in [false, true] {
        let s = Pipeline::default();
        let input = s.input(&list("").category_name()).named("given");
        let (reads, other) = (s.add(if asks { Kind::Asks } else { Kind::Passive }).named("reads"), s.add(Kind::Passive).named("other"));
        let count = s.add(Kind::Halves).named("count");
        reads.read("in", input);
        other.read("in", count.out("out"));
        other.read("told", input.told());
        s.output(reads.out("out")).named("took");
        s.output(other.out("out")).named("heard");
        s.output(input.told()).named("shown");
        let g = s.built().unwrap_or_else(|e| panic!("{e}"));
        assert!(g.to_string().contains(".told()"), "{g}");
        let mut p = deterministic(&g, &Heard::default());
        let element = |ty: Port| crate::InputElement::of(&ty.category_name(), &[]);
        // Each output is a section's of its own: the last run shows what arrived in it.
        let mut gave: Vec<Vec<u32>> = vec![];
        for _ in 0..4 {
            p.set_input(&crate::asking::told("given"), &element(wish("")), vec![70]).unwrap();
            p.set_input("given", &element(list("")), vec![5]).unwrap();
            gave = p.next_values().unwrap().into_iter().map(|o| o.words.to_vec()).collect();
        }
        assert_eq!(gave[0], if asks { vec![5, 70] } else { vec![5] }, "asks {asks}");
        assert!(matches!(gave[1][..], [run, 70] if run > 0), "asks {asks}: {:?}", gave[1]);
        assert_eq!(gave[2], [70], "asks {asks}");
    }
}

/// What is told of an input node whose type is not answered back is refused by name, once.
#[test]
fn what_is_told_of_a_type_not_answered_back_is_refused() {
    let s = Pipeline::default();
    let input = s.input(&wish("").category_name()).named("given");
    let reads = s.add(Kind::Passive).named("reads");
    reads.read("in", s.input(&list("").category_name()).named("numbers"));
    reads.read("told", input.told());
    s.output(reads.out("out")).named("out");
    let refused = CompiledPipeline::compile(&s.built().unwrap(), &library(&Heard::default())).err().expect("refused");
    assert!(matches!(&refused[..], [one] if one.why == Why::Unknown && one.at == "given.told" && one.reason.contains("not answered back")), "{refused:?}");
}

/// The two ends of an edge joined asynchronously both ways, as a test sees and holds them.
#[derive(Default)]
struct Ends {
    /// Per run of the source, what it heard (empty: nothing arrived).
    heard: Vec<Vec<u32>>,
    /// Per run of the receiver, what it took.
    took: Vec<Vec<u32>>,
    /// What the receiver says from its next run on.
    says: u32,
    /// The receiver's runs wait, after they took what arrived and before they say anything.
    held: bool,
}

type Seen = Arc<(Mutex<Ends>, std::sync::Condvar)>;

/// Waits until `so` holds of the ends, failing where it never does.
fn seen<'a>(ends: &'a Seen, what: &str, so: impl Fn(&Ends) -> bool) -> std::sync::MutexGuard<'a, Ends> {
    let most = std::time::Duration::from_secs(20);
    let (ends, late) = ends.1.wait_timeout_while(ends.0.lock().unwrap(), most, |e| !so(e)).unwrap();
    assert!(!late.timed_out(), "never: {what}");
    ends
}

/// The source of [`Ends`] (`true`), giving the number of its run, or the receiver.
struct Planted(Seen, bool);

impl DynInstance for Planted {
    fn call(&mut self, _: usize, io: &mut Io) {
        let mut ends = self.0.0.lock().unwrap();
        if self.1 {
            ends.heard.push(io.value(0).map_or(vec![], |v| v.downcast_ref::<Said>().expect("what is said").0.clone()));
            io.put(0, List(vec![ends.heard.len() as u32]));
        } else {
            ends.took.push(io.input::<List>(0).0.clone());
            self.0.1.notify_all();
            drop(ends);
            ends = seen(&self.0, "the receiver let go", |e| !e.held);
            io.put(0, List(vec![ends.took.len() as u32]));
            io.put(1, Said(vec![ends.says]));
        }
        drop(ends);
        self.0.1.notify_all();
    }
}

/// Who reads the receiver of [`ends_joined`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum Is {
    /// The output `out`.
    Read,
    /// An output of its own, `one`, that may be left; `out` reads the source.
    ReadApart,
    /// Nobody, and it stands on a device that cannot be opened; `out` reads the source.
    Unread,
}

/// A source and its receiver, a section each, joined asynchronously both ways, read
/// asynchronously by the section asked for as `is` says.
fn ends_joined(is: Is) -> (BuiltPipeline, Library, Seen) {
    let ends = Seen::default();
    let mut lib = library(&Heard::default());
    let mut made = [("ends_source", "source", true), ("ends_receiver", "asks", false)].map(|(name, like, source)| {
        let of = ends.clone();
        let Node { inputs, outputs, functions, .. } = lib.node(like).expect("planted");
        (name, Node { inputs, outputs, functions, doc: "", ..Node::new(crate::instance_maker(move |_| Box::new(Planted(of.clone(), source)))) })
    });
    // The receiver goes by nothing it is told.
    made[1].1.inputs.truncate(1);
    made[1].1.functions[0].reads.truncate(1);
    if is == Is::Unread {
        let open = |_: &str| -> Result<Box<dyn crate::Backend>, String> { Err("planted: no such device".into()) };
        let reaches = || vec![crate::Reach { device: "far", host: false }];
        let api = crate::ApiDecl { reaches, open: crate::opener(open), ..lib.apis()[0].1.clone() };
        lib.apis_mut().push(("far api", api));
        made[1].1.functions[0].apis = vec!["far api"];
    }
    lib.nodes_mut().extend(made.map(|(name, c)| (name, crate::node_maker(move || c.clone()))));
    let s = Pipeline::default();
    let (source, one, joins) = (s.add(Kind::EndsSource).named("s"), s.add(Kind::EndsReceiver), s.add(Kind::Joins).named("both"));
    let one = if is == Is::Unread { one.within(s.unit(&["far"]).named("u")) } else { one }.named("one");
    one.read("in", source.out("out")).asynchronous();
    let read = if is == Is::Read { one.out("out") } else { source.out("out") };
    joins.read("a", read.clone()).asynchronous();
    joins.read("b", read).asynchronous();
    s.output(joins.out("out")).named("out");
    if is == Is::ReadApart {
        let apart = s.add(Kind::Joins).named("apart");
        apart.read("a", one.out("out")).asynchronous();
        apart.read("b", one.out("out")).asynchronous();
        s.output(apart.out("out")).named("one");
    }
    (s.built().unwrap_or_else(|e| panic!("{e}")), lib, ends)
}

/// Every section by itself, its code built before it runs.
fn unmerged(deterministic: bool) -> Options {
    Options { deterministic, narrow_after: 0, merge: crate::Merge::Off, ..Options::default() }
}

/// A pipeline of [`ends_joined`].
fn both_ways(deterministic: bool, is: Is) -> (CompiledPipeline, Seen) {
    let (pipeline, lib, ends) = ends_joined(is);
    let p = CompiledPipeline::compile_with(&pipeline, &lib, unmerged(deterministic)).unwrap_or_else(|e| panic!("{e:?}"));
    (p, ends)
}

/// The planted node type `name` states its function pure.
fn made_pure(lib: &mut Library, name: &str) {
    let mut planted = lib.node(name).expect("planted");
    planted.functions[0].pure = true;
    let made = lib.nodes_mut().iter_mut().find(|c| c.0 == name).expect("planted");
    made.1 = crate::node_maker(move || planted.clone());
}

/// How many runs the source and the receiver made.
fn made(ends: &Seen) -> (usize, usize) {
    let e = ends.0.lock().unwrap();
    (e.heard.len(), e.took.len())
}

/// Waits until no section runs or is about to.
fn stands(p: &CompiledPipeline) {
    let began = std::time::Instant::now();
    while !p.settled() {
        assert!(began.elapsed().as_secs() < 20, "the sections drive each other");
        std::thread::yield_now();
    }
}

/// A source and a receiver joined both ways do not drive each other: once what is wanted is
/// answered and nobody asks for more, neither runs, however often it is given its turn.
#[test]
fn hearing_what_is_wanted_makes_nobody_say_it_again() {
    let (mut p, ends) = both_ways(true, Is::Read);
    ask(&mut p, 3);
    let turns = || (0..20).for_each(|_| crate::asynchronous::round(&p.producers));
    turns();
    let stood = made(&ends);
    turns();
    assert_eq!(made(&ends), stood);
    assert!(ends.0.lock().unwrap().heard.iter().any(|h| !h.is_empty()), "it was heard");
}

/// The receiver held in a run it took a value in, saying `says` as it goes on, the source having
/// made the value it may be ahead by meanwhile; how many runs each made by then.
fn said_after_the_source_ran(p: &mut CompiledPipeline, ends: &Seen, says: u32) -> (usize, usize) {
    stands(p);
    let (source, receiver) = made(ends);
    ends.0.lock().unwrap().held = true;
    ask(p, 1);
    drop(seen(ends, "the receiver in its run, the source ahead", |e| e.took.len() == receiver + 1 && e.heard.len() == source + 1));
    let mut e = ends.0.lock().unwrap();
    (e.says, e.held) = (says, false);
    drop(e);
    ends.1.notify_all();
    (source + 1, receiver + 1)
}

/// What is wanted is sent from the moment the source hears it, though nobody wants a value of the
/// receiver and one of the source's waits there already: the source runs once, what it gives waits
/// for the receiver, by the rule of its kind, and the receiver runs no more for having said it.
/// Said again as it was, it makes the source run no more.
#[test]
fn what_is_wanted_is_sent_once_from_the_moment_it_is_heard() {
    let (mut p, ends) = both_ways(false, Is::Read);
    ends.0.lock().unwrap().says = 7;
    ask(&mut p, 1);
    drop(seen(&ends, "the first heard", |e| e.heard.iter().any(|h| *h == [7])));
    let edge = p.edges().iter().find(|e| e.edge.contains("one")).expect("the edge");
    assert!(edge.replaces, "said of an edge whose source runs for what it hears: {}", edge.edge);
    // The first may have been heard before or after the value to be ahead by was made.
    stands(&p);
    let replaced = |p: &CompiledPipeline| p.replaced().iter().map(|r| r.1).sum::<u64>();
    let before = replaced(&p);
    let (source, receiver) = said_after_the_source_ran(&mut p, &ends, 8);
    drop(seen(&ends, "the source runs for what it hears", |e| e.heard.last().is_some_and(|h| *h == [8])));
    stands(&p);
    assert_eq!(made(&ends), (source + 1, receiver));
    assert_eq!(replaced(&p), before + 1, "a whole state: the newest stands, the other counted");
    let (source, receiver) = said_after_the_source_ran(&mut p, &ends, 8);
    stands(&p);
    assert_eq!(made(&ends), (source, receiver), "the same again");
    let e = ends.0.lock().unwrap();
    assert_eq!(e.took.last(), Some(&vec![source as u32 - 1]), "what waited for the receiver is the newest");
}

/// Of what is wanted twice before the source could hear it, the newer is served alone.
#[test]
fn a_newer_wish_takes_the_place_of_one_not_served_yet() {
    let (mut p, ends) = both_ways(true, Is::Read);
    ask(&mut p, 3);
    let hold = paused(&p, "s");
    for says in [8, 9] {
        ends.0.lock().unwrap().says = says;
        ask(&mut p, 1);
    }
    let before = made(&ends).0;
    drop(hold);
    (0..20).for_each(|_| crate::asynchronous::round(&p.producers));
    let e = ends.0.lock().unwrap();
    let since: Vec<&Vec<u32>> = e.heard[before..].iter().filter(|h| !h.is_empty()).collect();
    assert_eq!(since, [&vec![9]]);
}

/// A source that starts over knows of nothing it heard: it hears the request standing again, and
/// runs for it once, though nobody says anything new and nobody has room for what it gives.
#[test]
fn a_source_starting_over_is_told_again_what_is_wanted() {
    let (mut p, ends) = both_ways(true, Is::Read);
    ends.0.lock().unwrap().says = 7;
    ask(&mut p, 3);
    let turns = |p: &CompiledPipeline| (0..20).for_each(|_| crate::asynchronous::round(&p.producers));
    turns(&p);
    let before = made(&ends).0;
    assert_eq!(ends.0.lock().unwrap().heard.iter().filter(|h| **h == [7]).count(), 1, "heard once, however often it is said");
    p.start_over("s").unwrap();
    turns(&p);
    assert_eq!(ends.0.lock().unwrap().heard[before..], [vec![7]], "one run, for the request standing");
}

/// So by a receiver whose functions are all pure, which stands with nothing new to say: what it said
/// last stands where that source hears it.
#[test]
fn a_source_starting_over_is_told_again_by_a_receiver_that_stands() {
    let (pipeline, mut lib, ends) = ends_joined(Is::Read);
    made_pure(&mut lib, "ends_receiver");
    let mut p = CompiledPipeline::compile_with(&pipeline, &lib, unmerged(false)).unwrap_or_else(|e| panic!("{e:?}"));
    ends.0.lock().unwrap().says = 7;
    ask(&mut p, 1);
    drop(seen(&ends, "the first heard", |e| e.heard.iter().any(|h| *h == [7])));
    stands(&p);
    // The source runs for nobody but what it hears: its value waits untaken.
    let hold = paused(&p, "s");
    let (heard, took) = (made(&ends).0, ends.0.lock().unwrap().took.last().cloned());
    p.start_over("s").unwrap();
    drop(hold);
    let e = seen(&ends, "heard again", |e| e.heard[heard..].iter().any(|h| *h == [7]));
    assert_eq!(e.took.last().cloned(), took, "said again of what it held: what waits for it is still to be taken");
    drop(e);
    stands(&p);
    let _hold = paused(&p, "s");
    let mut last = 0;
    for _ in 0..5 {
        stands(&p);
        last = ask(&mut p, 1)[0][0];
    }
    let e = ends.0.lock().unwrap();
    assert_eq!(e.took[last as usize - 1], [e.heard.len() as u32], "shown is what was made of the source's last");
}

/// A source begun while the pipeline runs, a section of its own from then on, is told as one there
/// from the start: it runs for what it hears.
#[test]
fn a_source_begun_in_a_switch_runs_for_what_it_hears() {
    let (pipeline, lib, ends) = ends_joined(Is::Read);
    ends.0.lock().unwrap().says = 7;
    let s = Pipeline::default();
    let (other, joins) = (s.add(Kind::Source), s.add(Kind::Joins).named("both"));
    joins.read("a", other.out("out")).asynchronous();
    joins.read("b", other.out("out")).asynchronous();
    s.output(joins.out("out")).named("out");
    let before = s.built().unwrap_or_else(|e| panic!("{e}"));
    let mut p = CompiledPipeline::compile_with(&before, &lib, unmerged(false)).unwrap_or_else(|e| panic!("{e:?}"));
    ask(&mut p, 2);
    p.take_pipeline(&pipeline);
    p.finish_builds();
    assert_eq!(p.took_pipeline(), Some(Ok(())));
    ask(&mut p, 1);
    drop(seen(&ends, "the first heard", |e| e.heard.iter().any(|h| *h == [7])));
    let (source, receiver) = said_after_the_source_ran(&mut p, &ends, 8);
    drop(seen(&ends, "the source runs for what it hears", |e| e.heard.len() == source + 1 && e.heard[source] == [8]));
    stands(&p);
    assert_eq!(made(&ends), (source + 1, receiver), "for that alone");
}

/// A receiver nobody reads runs for nobody, though its source would hear what it wants: its device
/// is not opened, and what it does not take is not said to be missed. The source runs for its
/// other reader. So too one read before and left since, and one whose functions are all pure.
#[test]
fn hearing_a_receiver_nobody_reads_does_not_run_it() {
    for (is, pure) in [(Is::Unread, false), (Is::ReadApart, false), (Is::Unread, true), (Is::ReadApart, true)] {
        let (pipeline, mut lib, ends) = ends_joined(is);
        if pure {
            made_pure(&mut lib, "ends_receiver");
        }
        let mut p = CompiledPipeline::compile_with(&pipeline, &lib, unmerged(true)).unwrap_or_else(|e| panic!("{e:?}"));
        if is == Is::ReadApart {
            ask(&mut p, 3);
            assert!(made(&ends).1 > 0, "read, it runs");
            p.want_outputs(Some(&["out"])).unwrap();
            ask(&mut p, 1);
        }
        let (before, missed) = (made(&ends), p.replaced());
        ask(&mut p, 5);
        let after = made(&ends);
        assert!(after.0 >= before.0 + 4 && after.1 == before.1, "{is:?}, pure {pure}: {before:?}, {after:?}");
        assert_eq!(p.replaced(), missed, "{is:?}, pure {pure}");
    }
}

// ---- A source outside the pipeline, a task of the scheduler.

/// A planted source and the receiver of its input node, as a test sees and holds them.
#[derive(Default)]
struct Planting {
    /// The round under way: the run of the pipeline asked for, by number.
    round: u32,
    /// What the receiver says from its next run on.
    says: u32,
    /// The source gives: until then it gives nothing and is not settled.
    open: bool,
    /// What the source gives as its value.
    clock: u32,
    /// Per round, who ran: the source, with the request it was asked; the receiver, with what it
    /// took and was told, in its first run and in each it is told something (what is told is of
    /// its value alone, so of a run taking one).
    trace: Vec<String>,
}

type Planting1 = Arc<Mutex<Planting>>;

/// Gives the clock, saying the number of the request it was asked with.
struct Latched(Planting1);

impl crate::asking::Source for Latched {
    fn asked(&mut self, wanted: &crate::asking::Request, to: &mut crate::asking::Answers) {
        let mut s = self.0.lock().unwrap();
        let (round, anew) = (s.round, if wanted.anew { " anew" } else { "" });
        s.trace.push(format!("{round}: asked {} {:?}{anew}", wanted.number, wanted.wants.as_deref().expect("less than all")));
        if s.open {
            to.give(vec![s.clock], vec![wanted.number]);
        }
    }

    fn settled(&self) -> bool {
        self.0.lock().unwrap().open
    }
}

/// Takes what is given and what it is told with it, and says what the test has it say.
struct Wishes(Planting1);

impl DynInstance for Wishes {
    fn call(&mut self, _: usize, io: &mut Io) {
        let mut s = self.0.lock().unwrap();
        let took = io.value(0).map_or(vec![], |v| v.downcast_ref::<List>().expect("a list").0.clone());
        let told = io.value(1).map_or(vec![], |v| v.downcast_ref::<Said>().expect("what is said").0.clone());
        if !told.is_empty() || !s.trace.iter().any(|l| l.contains(": took ")) {
            let round = s.round;
            s.trace.push(format!("{round}: took {took:?} told {told:?}"));
        }
        io.put(0, List([took, told].concat()));
        io.put(1, Said(vec![s.says]));
    }
}

/// A pipeline of one receiver of the input node `given`, as the test holds the receiver; free,
/// what its source is to give is there from the start.
fn wishing(deterministic: bool) -> (CompiledPipeline, Planting1) {
    let planting = Arc::new(Mutex::new(Planting { says: 7, clock: 1, open: !deterministic, ..Planting::default() }));
    let mut lib = library(&Heard::default());
    let Node { inputs, outputs, mut functions, .. } = lib.node("asks").expect("planted");
    // What it took is its state: started over, its input node is to be given again.
    functions[0].reads.push(Read::State);
    functions[0].writes.push(Write::State);
    let of = planting.clone();
    let wishes = Node { inputs, outputs, functions, doc: "", ..Node::new(crate::instance_maker(move |_| Box::new(Wishes(of.clone())))) };
    lib.nodes_mut().extend([("wishes", crate::node_maker(move || wishes.clone()))]);
    let s = Pipeline::default();
    let one = s.add(Kind::Wishes).named("one");
    one.read("in", s.input(&list("").category_name()).named("given"));
    s.output(one.out("out")).named("out");
    let p = CompiledPipeline::compile_with(&s.built().unwrap_or_else(|e| panic!("{e}")), &lib, unmerged(deterministic)).unwrap_or_else(|e| panic!("{e:?}"));
    (p, planting)
}

/// [`wishing`], the source of its input node [`Latched`]: the two as the test holds them, and what
/// rouses the source.
fn sourced(deterministic: bool) -> (CompiledPipeline, Planting1, Arc<crate::asking::Sourced>) {
    let (mut p, planting) = wishing(deterministic);
    let source = p.source("given", Box::new(Latched(planting.clone()))).unwrap();
    (p, planting, source)
}

/// What [`sourced`] traces over nine rounds, by the rule alone: the receiver says another wish from
/// round `at[0]` on, the source gives from round `at[1]` on, and it is roused, its clock a hundred
/// on, before round `at[2]`. A source runs where a run begins, once, while its request is not
/// answered: it was not asked with that number, it was roused, or it said it was not settled. What
/// it gives is in the run beginning; what that run's receiver says is the request from then on,
/// another number only where it is another wish.
fn traced_by_rule(at: [u32; 3]) -> Vec<String> {
    let (mut number, mut heard, mut roused, mut unsettled) = (0, None, true, false);
    let (mut says, mut open, mut clock, mut wants) = (7, false, 1, vec![]);
    let mut trace = vec![];
    for round in 1..=9 {
        (says, open) = (if round == at[0] { 8 } else { says }, open || round == at[1]);
        if round == at[2] {
            (clock, roused) = (clock + 100, true);
        }
        if heard != Some(number) || roused || unsettled {
            trace.push(format!("{round}: asked {number} {wants:?}"));
            (heard, roused, unsettled) = (Some(number), false, !open);
            if open {
                trace.push(format!("{round}: took [{clock}] told [{number}]"));
            }
        }
        if round == 1 && trace.len() == 1 {
            trace.push("1: took [] told []".into());
        }
        if wants != [says] {
            (wants, number) = (vec![says], number + 1);
        }
    }
    trace
}

/// [`sourced`], deterministic, run nine rounds with the three things let go at the rounds `at`
/// ([`traced_by_rule`]): its trace.
fn traced(at: [u32; 3]) -> Vec<String> {
    let (mut p, planting, source) = sourced(true);
    for round in 1..=9 {
        let mut s = planting.lock().unwrap();
        s.round = round;
        (s.says, s.open) = (if round == at[0] { 8 } else { s.says }, s.open || round == at[1]);
        if round == at[2] {
            s.clock += 100;
            source.rouse();
        }
        drop(s);
        ask(&mut p, 1);
    }
    std::mem::take(&mut planting.lock().unwrap().trace)
}

/// A source runs while its request is not answered, and for nothing else, whatever the order in
/// which its receiver says another wish, it begins to give and its maker rouses it: under every
/// order the whole trace, round by round, is what the rule gives. So each value the receiver took
/// is the source's as of the request it says, the newest wish is asked last, and no request is
/// asked twice but for a source roused or not settled.
#[test]
fn a_source_runs_while_its_request_is_unanswered_under_every_order() {
    let wish_then_open_then_roused = [
        "1: asked 0 []", "1: took [] told []", "2: asked 1 [7]", "3: asked 1 [7]", "4: asked 2 [8]", "5: asked 2 [8]",
        "5: took [1] told [2]", "7: asked 2 [8]", "7: took [101] told [2]",
    ];
    assert_eq!(traced([3, 5, 7]), wish_then_open_then_roused);
    for at in [[3, 5, 7], [3, 7, 5], [5, 3, 7], [5, 7, 3], [7, 3, 5], [7, 5, 3]] {
        let trace = traced(at);
        assert_eq!(trace, traced_by_rule(at), "let go at {at:?}");
        let asked: Vec<&str> = trace.iter().filter_map(|l| l.split_once(": asked ")).map(|l| l.1).collect();
        assert!(asked.last().is_some_and(|a| a.ends_with("[8]")), "{at:?}: the newest wish stands: {trace:?}");
        for told in trace.iter().filter_map(|l| l.split_once(" told [")).map(|l| l.1.trim_end_matches(']')).filter(|t| !t.is_empty()) {
            assert!(asked.iter().any(|a| a.split(' ').next() == Some(told)), "{at:?}: an answer of no request asked: {trace:?}");
        }
    }
}

/// A source answers between two runs of its pipeline and while none is asked for: what its
/// receiver said in a run it hears with no run asked, and what it gives for it waits, the pipeline
/// not settled, until the next run takes it.
#[test]
fn a_source_answers_between_two_pictures_and_while_none_is_asked() {
    let (mut p, planting, _source) = sourced(false);
    p.settle();
    assert_eq!(ask(&mut p, 1), [[1, 0]], "what it gave before any run was asked");
    p.settle();
    let s = planting.lock().unwrap();
    assert_eq!(s.trace, ["0: asked 0 []", "0: took [1] told [0]", "0: asked 1 [7]"], "asked for the wish, no run asked");
    drop(s);
    assert!(!p.settled(), "its answer waits for a run");
    assert_eq!(ask(&mut p, 1), [[1, 1]]);
    p.settle();
    assert!(p.settled(), "the same wish again: nothing asked, nothing waits");
    assert_eq!(planting.lock().unwrap().trace.len(), 4, "the answer taken, and nobody asked again");
}

/// A source whose readers' state started over is told so, once, and the pipeline names its input
/// node to nobody else: what the source gives then is all they hold.
#[test]
fn a_source_is_told_that_its_readers_begin_over() {
    let (mut p, planting, _source) = sourced(true);
    planting.lock().unwrap().open = true;
    ask(&mut p, 3);
    p.start_over("one").unwrap();
    planting.lock().unwrap().round = 4;
    ask(&mut p, 2);
    assert_eq!(p.restarted(), Vec::<String>::new());
    let s = planting.lock().unwrap();
    assert_eq!(s.trace[4..], ["4: asked 2 [7] anew", "4: took [1] told [2]"], "{:?}", s.trace);
}

/// A restart asks a source anew, by what its receivers said before their first run, and what it had
/// given before is taken by no run after: nothing given since, the input node is as at the first. A
/// value set there by hand after it stays.
#[test]
fn a_restart_asks_a_source_anew_and_takes_nothing_it_gave_before() {
    let (mut p, planting, source) = sourced(true);
    planting.lock().unwrap().open = true;
    ask(&mut p, 3);
    source.rouse();
    p.settle();
    let before = {
        let mut s = planting.lock().unwrap();
        (s.round, s.open) = (4, false);
        s.trace.len()
    };
    p.restart().unwrap();
    assert_eq!(ask(&mut p, 1), [[0u32; 0]], "what it gave before the restart is taken");
    let asked = planting.lock().unwrap().trace[before..].to_vec();
    assert!(matches!(&*asked, [a] if a.starts_with("4: asked ") && a.ends_with(" [] anew")), "{asked:?}");
    let element = p.input_element("given").unwrap().clone();
    p.set_input("given", &element, vec![9]).unwrap();
    p.restart().unwrap();
    assert_eq!(ask(&mut p, 1), [[9]], "set by hand");
}

/// What is asked of an input node whose source is in another process stands at the pipeline and
/// crosses when whoever holds the connection asks, once per request, no run asked for; what the
/// source gave arrives the same way and waits for the next run.
#[test]
fn a_request_crosses_to_a_source_in_another_process_with_no_run_asked() {
    use crate::asking::{Answer, Request};
    let (mut p, planting) = wishing(true);
    let wants = |number: u32, wants: &[u32]| vec![("given".to_string(), Request { number, wants: Some(wants.into()), anew: false })];
    assert_eq!(p.carry(vec![]), wants(0, &[]), "less than all, and nothing said yet");
    assert_eq!(p.carry(vec![]), [], "heard once");
    assert_eq!(ask(&mut p, 1), [[0u32; 0]], "nothing given yet");
    assert_eq!(p.carry(vec![]), wants(1, &[7]), "the wish said in the run, no run asked since");
    planting.lock().unwrap().says = 8;
    ask(&mut p, 1);
    let given = |of: u32, value: u32| ("given".to_string(), Answer { of, value: vec![value], says: vec![of] });
    assert_eq!(p.carry(vec![given(1, 5), ("none".to_string(), Answer::default())]), wants(2, &[8]), "both ways at once");
    assert!(!p.settled(), "what arrived waits for a run");
    assert_eq!(ask(&mut p, 1), [[5, 1]]);
    assert_eq!(p.carry(vec![given(2, 6)]), [], "the same wish again crosses no more");
    assert_eq!(ask(&mut p, 2), [vec![6, 2], vec![6]], "given once: what is said of it is of that run");
    assert!(p.settled());
}

/// A source of one value, given whenever it is asked.
struct Gives(u32);

impl crate::asking::Source for Gives {
    fn asked(&mut self, _: &crate::asking::Request, to: &mut crate::asking::Answers) {
        to.give(vec![self.0], vec![]);
    }
}

/// A pipeline of one reader of the input node `given`, in a section of its own where `apart`, its
/// output given twice; and the source of the input node, [`Gives`] 5.
fn given_by_a_source(deterministic: bool, apart: bool) -> (CompiledPipeline, Arc<crate::asking::Sourced>) {
    let s = Pipeline::default();
    let one = s.add(Kind::Passive).named("one");
    one.read("in", s.input(&list("").category_name()).named("given"));
    let both = s.add(Kind::Joins).named("both");
    for to in ["a", "b"] {
        let edge = both.read(to, one.out("out"));
        if apart {
            edge.asynchronous();
        }
    }
    s.output(both.out("out")).named("out");
    let built = s.built().unwrap_or_else(|e| panic!("{e}"));
    let mut p = CompiledPipeline::compile_with(&built, &library(&Heard::default()), unmerged(deterministic)).unwrap_or_else(|e| panic!("{e:?}"));
    let source = p.source("given", Box::new(Gives(5))).unwrap();
    (p, source)
}

/// A pipeline that settled shows in its first run what its sources gave, made by a section between:
/// that run is still to come, so it says it is not settled until then.
#[test]
fn the_first_run_of_a_settled_pipeline_holds_what_its_sources_gave() {
    for apart in [false, true] {
        let (mut p, _source) = given_by_a_source(false, apart);
        p.settle();
        assert!(!p.settled(), "apart {apart}: what was given waits for a run");
        assert_eq!(ask(&mut p, 1), [[5, 5]], "apart {apart}");
        p.settle();
        assert!(p.settled(), "apart {apart}: nothing given since");
    }
}

/// A source giving 4, and as it is asked again 5, once the 4 was taken; how often it was told that
/// its readers begin over.
struct GivesLate(Arc<std::sync::OnceLock<Arc<crate::asking::Sourced>>>, u32, Arc<std::sync::atomic::AtomicUsize>);

impl crate::asking::Source for GivesLate {
    fn asked(&mut self, wanted: &crate::asking::Request, to: &mut crate::asking::Answers) {
        self.2.fetch_add(usize::from(wanted.anew), std::sync::atomic::Ordering::SeqCst);
        while self.1 == 1 && self.0.get().is_some_and(|s| s.untaken()) {
            std::thread::yield_now();
        }
        self.1 += 1;
        to.give(vec![3 + self.1.min(2)], vec![]);
    }
}

/// What a source gives while it is waited for, after what it gave before was taken, is taken before
/// anything goes on.
#[test]
fn what_a_source_gives_while_it_is_waited_for_is_taken_with_the_rest() {
    for apart in [false, true] {
        let (mut p, _) = given_by_a_source(false, apart);
        let own = Arc::new(std::sync::OnceLock::new());
        let source = p.source("given", Box::new(GivesLate(own.clone(), 0, Arc::default()))).unwrap();
        source.wait();
        assert!(own.set(source.clone()).is_ok() && source.untaken());
        source.rouse();
        p.take_waited();
        assert!(!source.untaken(), "apart {apart}: given in the wait and left");
        p.settle();
        assert_eq!(ask(&mut p, 1), [[5, 5]], "apart {apart}");
    }
}

/// A pipeline whose section started over what a source fills, as a value made otherwise arrived
/// there, is not settled until the source was told and gave again: also where every section is
/// done by then.
#[test]
fn a_pipeline_is_not_settled_while_a_source_is_to_be_told_that_a_section_began_over() {
    let mut lib = library(&Heard::default());
    let mut keeps = lib.node("joins").expect("planted");
    keeps.functions[0].reads.push(Read::State);
    keeps.functions[0].writes.push(Write::State);
    let other = lib.node("passive").expect("planted");
    let made = [("keeps", keeps), ("other", other)].map(|(n, c)| (n, crate::node_maker(move || c.clone())));
    lib.nodes_mut().extend(made);
    let with = |node: Kind| {
        let s = Pipeline::default();
        let of = s.add(node).named("of");
        of.read("in", s.input(&list("").category_name()).named("beside"));
        let keeps = s.add(Kind::Keeps).named("keeps");
        keeps.read("a", s.input(&list("").category_name()).named("given"));
        keeps.read("b", of.out("out")).asynchronous();
        let shows = s.add(Kind::Passive).named("shows");
        shows.read("in", keeps.out("out")).asynchronous();
        s.output(shows.out("out")).named("out");
        s.built().unwrap_or_else(|e| panic!("{e}"))
    };
    let mut p = CompiledPipeline::compile_with(&with(Kind::Passive), &lib, unmerged(false)).unwrap_or_else(|e| panic!("{e:?}"));
    let told = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let _source = p.source("given", Box::new(GivesLate(Arc::default(), 0, told.clone()))).unwrap();
    let told = || told.load(std::sync::atomic::Ordering::SeqCst);
    let quiet = |p: &CompiledPipeline| {
        while !crate::asynchronous::settled(&p.producers) {
            std::thread::yield_now();
        }
    };
    for _ in 0..4 {
        ask(&mut p, 1);
        quiet(&p);
    }
    p.take_pipeline(&with(Kind::Other));
    let began = std::time::Instant::now();
    let before = loop {
        let before = told();
        ask(&mut p, 1);
        quiet(&p);
        if p.producers.iter().any(|p| p.has_restarted(|input| input == "given")) {
            break before;
        }
        assert!(began.elapsed().as_secs() < 20, "nothing began over");
    };
    assert!(!p.settled(), "its source is told nothing yet");
    p.settle();
    assert!(told() > before, "told");
}

/// Values enter an input node in the order they are given in, whoever gives them: one set by hand
/// after its source gave one stands, until the source gives the next.
#[test]
fn a_value_set_by_hand_stands_after_what_the_source_gave_before() {
    for deterministic in [false, true] {
        let (mut p, source) = given_by_a_source(deterministic, false);
        let element = p.input_element("given").unwrap().clone();
        source.wait();
        p.set_input("given", &element, vec![9]).unwrap();
        assert_eq!(ask(&mut p, 2), [[9, 9], [9, 9]], "deterministic {deterministic}");
        source.rouse();
        source.wait();
        assert_eq!(ask(&mut p, 1), [[5, 5]], "deterministic {deterministic}: the source's next");
    }
}

/// A dropped pipeline's scheduler, and with it every thread of it, is gone, whatever hears what is
/// asked in it: a section, or a source whose maker still holds it and rouses it on.
#[test]
fn nothing_that_hears_what_is_asked_keeps_a_dropped_pipeline_s_threads() {
    let gone = |p: CompiledPipeline, what: &str| {
        let scheduler = Arc::downgrade(&p.scheduler);
        drop(p);
        // A step under way ends first.
        let began = std::time::Instant::now();
        while scheduler.upgrade().is_some() {
            assert!(began.elapsed().as_secs() < 20, "{what} keeps the scheduler");
            std::thread::yield_now();
        }
    };
    let (mut p, _ends) = both_ways(false, Is::Read);
    ask(&mut p, 3);
    gone(p, "a section");
    let (mut p, _planting, source) = sourced(false);
    ask(&mut p, 2);
    gone(p, "a source");
    source.rouse();
    source.wait();
}

/// Gives a hundred and what is wanted, whenever that is another: a hundred while nothing is.
struct GivesWanted;

impl crate::asking::Source for GivesWanted {
    fn asked(&mut self, wanted: &crate::asking::Request, to: &mut crate::asking::Answers) {
        to.give(vec![100 + wanted.wants.as_deref().and_then(|w| w.first()).copied().unwrap_or(0)], vec![]);
    }
}

/// A pipeline of a section saying it wants 7 of a source, [`GivesWanted`], and `between` more, each
/// reading the one before over an asynchronous edge, the last read by the picture.
fn wanting_through(between: usize, deterministic: bool) -> (CompiledPipeline, Planting1, Arc<crate::asking::Sourced>) {
    let planting = Arc::new(Mutex::new(Planting { says: 7, ..Planting::default() }));
    let mut lib = library(&Heard::default());
    let Node { inputs, outputs, functions, .. } = lib.node("asks").expect("planted");
    let of = planting.clone();
    let wishes = Node { inputs, outputs, functions, doc: "", ..Node::new(crate::instance_maker(move |_| Box::new(Wishes(of.clone())))) };
    lib.nodes_mut().extend([("wishes", crate::node_maker(move || wishes.clone()))]);
    let s = Pipeline::default();
    let mut last = s.add(Kind::Wishes).named("one");
    last.read("in", s.input(&list("").category_name()).named("given"));
    for k in 0..between {
        let next = s.add(Kind::Passive).named(&format!("between{k}"));
        next.read("in", last.out("out")).asynchronous();
        last = next;
    }
    let shows = s.add(Kind::Passive).named("shows");
    shows.read("in", last.out("out")).asynchronous();
    s.output(shows.out("out")).named("out");
    let mut p = CompiledPipeline::compile_with(&s.built().unwrap_or_else(|e| panic!("{e}")), &lib, unmerged(deterministic)).unwrap_or_else(|e| panic!("{e:?}"));
    let source = p.source("given", Box::new(GivesWanted)).unwrap();
    (p, planting, source)
}

/// Of a chain of sections the first of which says what it wants, what that made before it was
/// answered waits in the queues, and each run moves it on by one: runs settled before and after
/// give nothing, then what was given while nothing was wanted. The pipeline says of each that it is
/// not made of everything given, of the first made of the answer that it is, and of every one
/// after, though each section always makes a next value.
#[test]
fn a_run_is_made_of_everything_given_once_the_answer_went_through_every_section() {
    for between in 0..4 {
        let (mut p, _, _source) = wanting_through(between, true);
        let mut runs = vec![];
        for _ in 0..between + 6 {
            let before = p.settled();
            let shown = ask(&mut p, 1).remove(0);
            runs.push((before && p.settled(), shown, p.holds_all()));
        }
        let first = between + 2;
        assert!(runs[..first].iter().all(|(settled, shown, all)| *settled && *shown != [107] && !all), "{between} between: {runs:?}");
        assert!(runs[first..].iter().all(|(_, shown, all)| *shown == [107] && *all), "{between} between: {runs:?}");
    }
}

/// So at the sections' own pace: the first run of a settled pipeline shows what was made before the
/// answer, and what asks for one made of everything given has the answer.
#[test]
fn a_picture_to_be_trusted_is_made_of_the_answer_to_what_was_wanted() {
    for between in 0..4 {
        let (mut p, _, _source) = wanting_through(between, false);
        p.settle();
        assert_eq!(ask(&mut p, 1), [[100]], "{between} between");
        p.settle();
        assert!(!p.holds_all(), "{between} between: made before the answer");
        let (mut p, planting, _source) = wanting_through(between, false);
        assert_eq!(p.settled_values().unwrap()[0].words[..], [107], "{between} between");
        planting.lock().unwrap().says = 8;
        ask(&mut p, between + 2);
        assert_eq!(p.settled_values().unwrap()[0].words[..], [108], "{between} between: another wish");
    }
}

/// A pipeline each run of which wants something else is never made of everything given: whoever
/// waits is told so, in the time it gave.
#[test]
fn a_pipeline_that_never_comes_to_rest_is_not_passed_for_settled() {
    for deterministic in [true, false] {
        let (mut p, planting, _source) = wanting_through(1, deterministic);
        let run = |p: &mut CompiledPipeline| {
            planting.lock().unwrap().says += 1;
            p.next_values()
        };
        let failed = p.settled_as(std::time::Duration::from_millis(50), run, |o| (&o.name, &mut o.words)).expect_err("something else is wanted in every run");
        assert!(failed.reason.contains("no run was made of everything given"), "{failed}");
        assert!(p.settled_values().unwrap()[0].words[..] == [100 + planting.lock().unwrap().says], "once it wants the same");
    }
}
