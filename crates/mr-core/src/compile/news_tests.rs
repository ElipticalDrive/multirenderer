//! What is new to a section whose functions are all pure, one planted case for each thing that
//! makes it run once more; and that nothing else does: it stands, its readers holding its last.
use std::sync::{Arc, Mutex};

use super::*;
use crate::{
    Node, Domain, DynInstance, FnDecl, InputElement, Io, KnobDecl, Merge, Out, Port, Read, Value, Write, asynchronous::Paused,
    model::Access, pipeline::{Gate, Part, Pipeline},
};

crate::parts! {
    Planted {
        Shows = "shows", Adds = "adds", Counts = "counts", Passes = "passes", Keeps = "keeps",
        Gives = "gives", ShowsBoth = "shows_both", AddsBoth = "adds_both", Changes = "changes",
        BothKept = "both_kept", CountsTwice = "counts_twice", Trails = "trails",
    }
}

struct Numbers(Vec<u32>);

fn numbers(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Numbers>().expect("numbers").0.clone();
    const FIRST: &[crate::Field] = &[crate::Field { name: "first", word: 0, number: crate::Number::U32 }];
    let stored = crate::Stored::new(1, upload, |w, _, _| Box::new(Numbers(w.to_vec())));
    Port::of::<Numbers>(name).stored(crate::Stored { fields: FIRST, ..stored })
}

struct Added(Vec<u32>);

/// Numbers to be added, which are changes.
fn added(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Added>().expect("changes").0.clone();
    Port::of::<Added>(name).stored(crate::Stored::new(1, upload, |w, _, _| Box::new(Added(w.to_vec())))).changes(crate::end_to_end)
}

/// Per run of a planted node instance its knob `id`, the number of the value on its first input,
/// and what it gave.
type Runs = Arc<Mutex<Vec<(u32, u64, u32)>>>;

/// Gives the sum of what it reads and its knob `by`, and where it counts, its runs instead of that;
/// by [`FAILS`] it panics.
struct Sum {
    runs: Runs,
    id: u32,
    by: u32,
    counts: Option<u32>,
    inputs: usize,
}

impl DynInstance for Sum {
    fn call(&mut self, _: usize, io: &mut Io) {
        let read: u32 = (0..self.inputs).map(|i| io.input::<Numbers>(i).0.iter().sum::<u32>()).sum();
        let number = if self.inputs > 0 { io.number(0).map_or(0, |n| n.1) } else { 0 };
        assert!(self.by != FAILS, "planted");
        let sum = match &mut self.counts {
            Some(runs) => {
                *runs += 1;
                *runs
            }
            None => read + self.by,
        };
        self.runs.lock().unwrap().push((self.id, number, sum));
        io.put(0, Numbers(vec![sum]));
    }
}

/// Gives its runs on both its outputs.
struct Twice(u32);

impl DynInstance for Twice {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += 1;
        (0..2).for_each(|output| io.put(output, Numbers(vec![self.0])));
    }
}

/// Gives a change by its knob `by`, or keeps the sum of those it took.
struct Changing(u32, bool);

impl DynInstance for Changing {
    fn call(&mut self, _: usize, io: &mut Io) {
        if !self.1 {
            return io.put(0, Added(vec![self.0]));
        }
        self.0 += io.input::<Added>(0).0.iter().sum::<u32>();
        io.put(0, Numbers(vec![self.0]));
    }

    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0]]
    }
}

/// Keeps the sum of the changes it took on both its inputs.
struct BothKept(u32);

impl DynInstance for BothKept {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += (0..2).flat_map(|i| io.input::<Added>(i).0.clone()).sum::<u32>();
        io.put(0, Numbers(vec![self.0]));
    }

    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0]]
    }
}

/// A history: each number it read other than the one before, as a digit, none and 0 a 9.
struct Trails(u32);

impl DynInstance for Trails {
    fn call(&mut self, _: usize, io: &mut Io) {
        let read = io.input::<Numbers>(0).0.first().copied().filter(|n| *n > 0).unwrap_or(9);
        if self.0 == 0 || self.0 % 10 != read {
            self.0 = self.0 * 10 + read;
        }
        io.put(0, Numbers(vec![self.0]));
    }

    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0]]
    }
}

/// Hands changes on as they are.
struct Passes;

impl DynInstance for Passes {
    fn call(&mut self, _: usize, io: &mut Io) {
        let taken = io.input::<Added>(0).0.clone();
        io.put(0, Added(taken));
    }
}

fn library(runs: &Runs) -> Library {
    let instance = |inputs: Vec<Port>, outputs: Vec<Port>, pure: bool, new| Node {
        functions: vec![FnDecl {
            reads: (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect(),
            writes: vec![Write::Output { port: 0, how: Out::One }],
            apis: vec!["native"],
            pure,
            ..FnDecl::new("f", Domain::Once)
        }],
        inputs,
        outputs,
        knobs: ["id", "by"].map(|name| KnobDecl { name, ..KnobDecl::NONE }).to_vec(),
        doc: "",
        ..Node::new(new)
    };
    let sum = |inputs: usize, counts: Option<u32>| {
        let runs = runs.clone();
        crate::instance_maker(move |k| Box::new(Sum { runs: runs.clone(), id: k.get("id") as u32, by: k.get("by") as u32, counts, inputs }))
    };
    let out = || vec![numbers("out")];
    let one = || vec![numbers("a").reads_number()];
    let two = || vec![numbers("a").reads_number(), numbers("b")];
    let mut keeps = instance(vec![added("a")], out(), false, crate::instance_maker(|_| Box::new(Changing(0, true))));
    keeps.functions[0].reads.push(Read::State);
    keeps.functions[0].writes.push(Write::State);
    let mut both_kept = instance(vec![added("a"), added("b")], out(), false, crate::instance_maker(|_| Box::new(BothKept(0))));
    both_kept.functions[0].reads.push(Read::State);
    both_kept.functions[0].writes.push(Write::State);
    let mut trails = instance(vec![numbers("a")], out(), false, crate::instance_maker(|_| Box::new(Trails(0))));
    trails.functions[0].reads.push(Read::State);
    trails.functions[0].writes.push(Write::State);
    let mut twice = instance(vec![], vec![numbers("out"), numbers("more")], false, crate::instance_maker(|_| Box::new(Twice(0))));
    twice.functions[0].writes.push(Write::Output { port: 1, how: Out::One });
    let all = [
        ("both_kept", both_kept),
        ("counts_twice", twice),
        ("counts", instance(vec![], out(), false, sum(0, Some(0)))),
        ("gives", instance(vec![], out(), true, sum(0, None))),
        ("adds", instance(one(), out(), true, sum(1, None))),
        ("adds_both", instance(two(), out(), true, sum(2, None))),
        ("shows", instance(one(), out(), false, sum(1, None))),
        ("shows_both", instance(two(), out(), false, sum(2, None))),
        ("changes", instance(vec![], vec![added("out")], true, crate::instance_maker(|k| Box::new(Changing(k.get("by") as u32, false))))),
        ("passes", instance(vec![added("a")], vec![added("out")], true, crate::instance_maker(|_| Box::new(Passes)))),
        ("keeps", keeps),
        ("trails", trails),
    ];
    let apis = super::tests::apis().into_iter().filter(|a| a.0 == "native").collect();
    Library::new(all.into_iter().map(|(n, c)| (n, crate::node_maker(move || c.clone()))).collect(), vec![], apis)
}

/// A pipeline of `write`, each section by itself, run in turns on the thread asking.
fn planted(write: impl Fn(&Pipeline)) -> (CompiledPipeline, Runs) {
    let runs = Runs::default();
    let options = Options { deterministic: true, narrow_after: 0, merge: Merge::Off, ..Options::default() };
    (CompiledPipeline::compile_with(&built(write), &library(&runs), options).unwrap_or_else(|e| panic!("{e:?}")), runs)
}

fn built(write: impl Fn(&Pipeline)) -> BuiltPipeline {
    let s = Pipeline::default();
    write(&s);
    s.built().unwrap_or_else(|e| panic!("{e}"))
}

/// Node instance `name`, of number `id`, adding `by`.
fn instance<'s>(s: &'s Pipeline, node: Planted, name: &str, (id, by): (i32, i32)) -> crate::pipeline::NodeInstance<'s> {
    s.add(node).named(name).knob("id", id).knob("by", by)
}

/// What output `name` shows in the last of ten runs, in which whatever can run did.
fn shown(p: &mut CompiledPipeline, name: &str) -> u32 {
    let run = |p: &mut CompiledPipeline| {
        let all = p.next_values().unwrap_or_else(|f| panic!("{f}"));
        all.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no output {name}")).words.first().copied().unwrap_or(0)
    };
    (0..10).map(|_| run(p)).last().unwrap()
}

/// What node instance `id` gave in each of its runs.
fn gave(runs: &Runs, id: u32) -> Vec<u32> {
    runs.lock().unwrap().iter().filter(|r| r.0 == id).map(|r| r.2).collect()
}

/// The number of the value node instance `id` read last.
fn number(runs: &Runs, id: u32) -> u64 {
    runs.lock().unwrap().iter().rev().find(|r| r.0 == id).expect("it ran").1
}

/// The section holding `instance` starts no run until this is dropped.
fn paused(p: &CompiledPipeline, instance: &str) -> Paused {
    let at = p.producers.iter().position(|s| s.has(instance)).expect("a section of its own");
    Paused::new(&p.producers[at..=at])
}

/// The numbers of the planted node instances: the pure one asked of, and its reader of the main
/// section.
const PURE: u32 = 1;
const SHOWS: u32 = 2;

/// The knob `by` a planted node instance fails with.
const FAILS: u32 = 999;

/// `pure`, of a section of its own, shown as output `out`.
fn show(s: &Pipeline, pure: crate::pipeline::NodeInstance) {
    let shows = instance(s, Planted::Shows, "shows", (SHOWS as i32, 0));
    shows.read("a", pure.out("out")).asynchronous();
    s.output(shows.out("out")).named("out");
}

/// A value held is nothing new: read once, it is given once, under one number. A knob of a node
/// instance of the section is: one value more.
#[test]
fn a_value_held_is_read_once_and_a_knob_set_makes_one_more() {
    let (mut p, runs) = planted(|s| {
        let pure = instance(s, Planted::Adds, "pure", (1, 100));
        pure.read("a", instance(s, Planted::Counts, "counts", (0, 0)).out("out")).asynchronous();
        show(s, pure);
    });
    shown(&mut p, "out");
    let writer = paused(&p, "counts");
    let last = shown(&mut p, "out");
    let (made, at) = (gave(&runs, PURE), number(&runs, SHOWS));
    assert_eq!(made, (0..made.len() as u32).map(|k| 100 + k).collect::<Vec<_>>(), "of nothing first, then of each value once");
    assert_eq!(at, made.len() as u64);
    assert_eq!(shown(&mut p, "out"), last);
    assert_eq!((gave(&runs, PURE).len(), number(&runs, SHOWS)), (made.len(), at), "it stands");
    p.set_knob("pure", "by", 200.0).unwrap();
    assert_eq!(shown(&mut p, "out"), last + 100);
    assert_eq!((gave(&runs, PURE).len(), number(&runs, SHOWS)), (made.len() + 1, at + 1), "once for the knob");
    drop(writer);
    assert!(shown(&mut p, "out") > last + 100, "it goes on");
}

/// An input node in a section of input nodes alone takes a field of its value set as a knob, and is
/// refused any other and to start over, as one of the caller's section is, whether anything ran yet
/// or not.
#[test]
fn a_field_is_set_as_a_knob_alike_in_every_section() {
    for apart in [false, true] {
        let (mut p, _) = planted(|s| {
            let pure = instance(s, Planted::Adds, "pure", (1, 100));
            let edge = pure.read("a", s.input("Numbers").named("x"));
            if apart {
                edge.asynchronous();
            }
            show(s, pure);
        });
        for k in 1..3 {
            assert_eq!(p.set_knob("x", "none", 1.0), Err("`Numbers` has no field `none` (it has: first)".into()), "apart {apart}");
            assert_eq!(p.start_over("x"), Err("`x` is the system's own: it holds no state to start over".into()), "apart {apart}");
            p.set_knob("x", "first", f64::from(k)).unwrap();
            p.settle();
            assert_eq!(shown(&mut p, "out"), 100 + k, "apart {apart}");
        }
    }
}

/// A value set at an input node of the section is new, as one arriving is.
#[test]
fn a_value_set_at_an_input_node_makes_one_more() {
    let (mut p, runs) = planted(|s| {
        let pure = instance(s, Planted::Adds, "pure", (1, 100));
        pure.read("a", s.input("Numbers").named("x"));
        show(s, pure);
    });
    assert_eq!((shown(&mut p, "out"), gave(&runs, PURE)), (100, vec![100]));
    for k in 1..4 {
        p.set_input("x", &InputElement::of("Numbers", &[]), vec![k]).unwrap();
        assert_eq!(shown(&mut p, "out"), 100 + k);
        assert_eq!((gave(&runs, PURE).len() as u32, number(&runs, SHOWS)), (1 + k, 1 + u64::from(k)), "once a value set");
    }
}

/// A value set again that the input node holds is nothing new, whether it is of a section or by
/// itself: no section runs for it and it takes no number. One set since that differs is. A reader begun
/// since is given what is held, set once more.
#[test]
fn a_value_set_that_is_held_makes_none() {
    for apart in [false, true] {
        let write = |readers: usize| {
            move |s: &Pipeline| {
                let x = s.input("Numbers").named("x");
                for (name, id) in [("pure", PURE), ("more", 3)].into_iter().take(readers) {
                    let pure = instance(s, Planted::Adds, name, (id as i32, 100));
                    match apart {
                        true => _ = pure.read("a", x).asynchronous(),
                        false => _ = pure.read("a", x),
                    }
                    let shows = instance(s, Planted::Shows, &format!("shows_{name}"), (10 + id as i32, 0));
                    shows.read("a", pure.out("out")).asynchronous();
                    s.output(shows.out("out")).named(name);
                }
            }
        };
        let (mut p, runs) = planted(write(1));
        let set = |p: &mut CompiledPipeline, k: u32| p.set_input("x", &InputElement::of("Numbers", &[]), vec![k]).unwrap();
        // The first arrives, whatever it is.
        set(&mut p, 0);
        assert_eq!(shown(&mut p, "pure"), 100, "apart {apart}");
        let mut before = 0;
        for k in [0, 5, 5, 5, 6, 6, 5] {
            set(&mut p, k);
            let made = (gave(&runs, PURE).len(), number(&runs, 10 + PURE));
            assert_eq!(shown(&mut p, "pure"), 100 + k, "apart {apart}");
            let now = (gave(&runs, PURE).len(), number(&runs, 10 + PURE));
            assert_eq!(now == made, k == before, "apart {apart}: {k} set after {before}: {made:?}, then {now:?}");
            before = k;
        }
        let made = gave(&runs, PURE).len();
        p.take_pipeline(&built(write(2)));
        p.finish_builds();
        assert_eq!(p.took_pipeline(), Some(Ok(())));
        for _ in 0..3 {
            set(&mut p, 5);
            assert_eq!((shown(&mut p, "pure"), shown(&mut p, "more")), (105, 105), "apart {apart}");
        }
        assert!(gave(&runs, PURE).len() <= made + 1, "apart {apart}: the one that held it: {:?}", gave(&runs, PURE));
        assert!(gave(&runs, 3).len() <= 2, "apart {apart}: the one begun since: {:?}", gave(&runs, 3));
    }
}

/// Changes that hold none are nothing new; changes alike to those before are, and none is lost.
#[test]
fn changes_set_that_hold_none_make_none() {
    for apart in [false, true] {
        let (mut p, _) = planted(|s| {
            let (passes, keeps) = (instance(s, Planted::Passes, "passes", (0, 0)), instance(s, Planted::Keeps, "keeps", (0, 0)));
            let edge = passes.read("a", s.input("Added").named("x"));
            if apart {
                edge.asynchronous();
            }
            keeps.read("a", passes.out("out")).asynchronous();
            s.output(keeps.out("out")).named("out");
        });
        let arrived = |p: &CompiledPipeline| p.arrived().iter().find(|(n, _)| n == "passes").expect("it arrives").1;
        // The first arrive, whatever they are.
        p.set_input("x", &InputElement::of("Added", &[]), vec![]).unwrap();
        let mut sum = 0;
        assert_eq!(shown(&mut p, "out"), sum);
        for change in [None, Some(7), None, None, Some(7), Some(7), None] {
            let before = arrived(&p);
            p.set_input("x", &InputElement::of("Added", &[]), Vec::from_iter(change)).unwrap();
            sum += change.unwrap_or(0);
            assert_eq!(shown(&mut p, "out"), sum, "apart {apart}");
            assert_eq!(arrived(&p) - before, u64::from(change.is_some()), "apart {apart}: {change:?}");
        }
    }
}

/// It is so from when it is set: the section runs on it though nobody asks for a run.
#[test]
fn a_value_set_wakes_a_section_that_stands() {
    let runs = Runs::default();
    let chain = built(|s| {
        let (first, pure) = (instance(s, Planted::Adds, "first", (3, 10)), instance(s, Planted::Adds, "pure", (1, 100)));
        first.read("a", s.input("Numbers").named("x"));
        pure.read("a", first.out("out")).asynchronous();
        show(s, pure);
    });
    let options = Options { merge: Merge::Off, ..Options::default() };
    let mut p = CompiledPipeline::compile_with(&chain, &library(&runs), options).unwrap_or_else(|e| panic!("{e:?}"));
    for _ in 0..5 {
        p.next_values().unwrap();
        p.settle();
    }
    p.set_input("x", &InputElement::of("Numbers", &[]), vec![5]).unwrap();
    let began = std::time::Instant::now();
    while gave(&runs, 3).last() != Some(&15) {
        assert!(began.elapsed().as_secs() < 10, "never: {runs:?}");
        std::thread::yield_now();
    }
}

/// What it reads failing is new to it: it fails by that, and does not stand on what it holds.
#[test]
fn a_section_that_stands_fails_with_what_it_reads() {
    let (mut p, _) = planted(|s| {
        let pure = instance(s, Planted::Adds, "pure", (1, 100));
        pure.read("a", instance(s, Planted::Gives, "seven", (0, 7)).out("out")).asynchronous();
        show(s, pure);
    });
    assert_eq!(shown(&mut p, "out"), 107);
    p.set_knob("seven", "by", f64::from(FAILS)).unwrap();
    assert!((0..10).any(|_| p.next_values().is_err()), "it stands on 107");
}

/// A section reading nothing that arrives gives its one value once. An edge of it observed since,
/// a reader begun since and an output asked for again are each given it again, and nobody else is:
/// who read it before counts it once.
#[test]
fn a_constant_is_given_once_and_again_to_who_is_new_alone() {
    let write = |more: bool| {
        move |s: &Pipeline| {
            let pure = instance(s, Planted::Adds, "pure", (1, 100));
            pure.read("a", instance(s, Planted::Gives, "seven", (0, 7)).out("out"));
            show(s, pure);
            if more {
                let reads = instance(s, Planted::Adds, "reads", (3, 1000));
                reads.read("a", pure.out("out")).asynchronous();
                s.output(reads.out("out")).named("more");
            }
        }
    };
    let (mut p, runs) = planted(write(false));
    assert_eq!((shown(&mut p, "out"), gave(&runs, PURE), number(&runs, SHOWS)), (107, vec![107], 1));
    let edge = built(write(false)).edges.iter().position(|e| e.to.instance == "pure").unwrap();
    p.observe(edge, Some("seen")).unwrap();
    // An observation holds the last value that arrived, as an output does.
    let seen: Vec<u32> = (0..10).flat_map(|_| p.next_values().unwrap().into_iter().find(|o| o.name == "seen").unwrap().words.to_vec()).collect();
    assert_eq!((seen.is_empty(), seen.iter().all(|&s| s == 7), number(&runs, SHOWS)), (false, true, 1), "observed");
    p.observe(edge, None).unwrap();
    p.take_pipeline(&built(write(true)));
    p.finish_builds();
    assert_eq!(p.took_pipeline(), Some(Ok(())));
    assert_eq!((shown(&mut p, "more"), shown(&mut p, "out")), (1107, 107), "a reader begun since");
    assert!(runs.lock().unwrap().iter().filter(|r| r.0 == SHOWS).all(|r| r.1 <= 1), "one number for one value: {runs:?}");
    p.want_outputs(Some(&["out"])).unwrap();
    shown(&mut p, "out");
    p.want_outputs(None).unwrap();
    assert_eq!((shown(&mut p, "more"), shown(&mut p, "out")), (1107, 107), "asked for again");
    assert!(gave(&runs, PURE).len() < 10, "it stands between: {runs:?}");
}

/// What reads a constant in the main section, left out while its output is not asked for, is given
/// it again once it is, past a gate too, which holds nothing to give itself.
#[test]
fn an_output_asked_for_again_is_given_a_constant_past_a_gate_too() {
    for gated in [false, true] {
        let (mut p, _) = planted(|s| {
            // Read by both, it makes one section of them, the main one.
            let beside = instance(s, Planted::Gives, "beside", (0, 1));
            for (name, by) in [("one", 10), ("two", 20)] {
                let shows = instance(s, Planted::ShowsBoth, name, (5, 0));
                let edge = shows.read("a", instance(s, Planted::Gives, &format!("gives_{name}"), (6, by)).out("out")).asynchronous();
                if gated {
                    edge.gate(Gate::default().knob("latency", 0));
                }
                shows.read("b", beside.out("out"));
                s.output(shows.out("out")).named(name);
            }
        });
        // What crosses a gate takes its time.
        let arrives = |p: &mut CompiledPipeline| {
            let began = std::time::Instant::now();
            while shown(p, "two") != 21 {
                assert!(began.elapsed().as_secs() < 10, "gated {gated}: never given");
            }
        };
        arrives(&mut p);
        p.want_outputs(Some(&["one"])).unwrap();
        shown(&mut p, "one");
        p.want_outputs(None).unwrap();
        arrives(&mut p);
    }
}

/// Of two values arriving one never comes: the section runs for each of the other, reading the
/// empty one, and is settled as it stands.
#[test]
fn a_value_that_never_comes_holds_up_nothing() {
    let (mut p, runs) = planted(|s| {
        let pure = instance(s, Planted::AddsBoth, "pure", (1, 100));
        pure.read("a", instance(s, Planted::Counts, "counts", (0, 0)).out("out")).asynchronous();
        pure.read("b", instance(s, Planted::Counts, "never", (4, 0)).out("out")).asynchronous();
        show(s, pure);
    });
    let _never = paused(&p, "never");
    shown(&mut p, "out");
    let _writer = paused(&p, "counts");
    let last = shown(&mut p, "out");
    assert_eq!((last, gave(&runs, 0).len() as u32), (100 + gave(&runs, 0).len() as u32, last - 100));
    assert_eq!(gave(&runs, PURE), (100..=last).collect::<Vec<_>>());
}

/// Settling ends where every section stands, on a constant, and one asking then is given all of it.
#[test]
fn a_pipeline_of_constants_settles() {
    let write = |s: &Pipeline| {
        let (pure, seven) = (instance(s, Planted::Adds, "pure", (1, 100)), instance(s, Planted::Gives, "seven", (0, 7)));
        pure.read("a", seven.out("out")).asynchronous();
        show(s, pure);
    };
    for _ in 0..50 {
        let runs = Runs::default();
        let options = Options { merge: Merge::Off, ..Options::default() };
        let mut p = CompiledPipeline::compile_with(&built(write), &library(&runs), options).unwrap_or_else(|e| panic!("{e:?}"));
        for _ in 0..3 {
            p.settle();
            p.next_values().unwrap();
        }
        p.settle();
        assert_eq!(gave(&runs, SHOWS).last(), Some(&107), "{runs:?}");
        assert!(p.settled() && gave(&runs, 0) == [7] && gave(&runs, PURE).len() <= 2, "{runs:?}");
    }
}

/// Run settled, a pipeline shows in run K the value K of what counts, through however many sections
/// it comes: none runs before the one it reads gave, or run K would show the value before. Sections
/// on a cycle, each waiting so for the other, settle too.
#[test]
fn a_run_settled_shows_the_value_of_its_number_through_every_section() {
    let compiled = |write: &dyn Fn(&Pipeline)| {
        let options = Options { merge: Merge::Off, ..Options::default() };
        CompiledPipeline::compile_with(&built(write), &library(&Runs::default()), options).unwrap_or_else(|e| panic!("{e:?}"))
    };
    let next = |p: &mut CompiledPipeline| {
        p.settle();
        p.next_values().unwrap()[0].words.first().copied()
    };
    for between in 0..4 {
        for _ in 0..20 {
            let mut p = compiled(&|s| {
                let mut last = instance(s, Planted::Counts, "counts", (0, 0));
                for k in 0..between {
                    let stands = instance(s, Planted::Shows, &format!("between{k}"), (10 + k, 0));
                    stands.read("a", last.out("out")).asynchronous();
                    last = stands;
                }
                show(s, last);
            });
            let shown: Vec<_> = (0..4).map(|_| next(&mut p)).collect();
            assert_eq!(shown, [1, 2, 3, 4].map(Some), "{between} sections between");
        }
    }
    let mut p = compiled(&|s| {
        let (one, other) = (instance(s, Planted::Shows, "one", (10, 1)), instance(s, Planted::Shows, "other", (11, 1)));
        one.read("a", other.out("out")).asynchronous();
        other.read("a", one.out("out")).asynchronous();
        show(s, one);
    });
    assert!((0..4).all(|_| next(&mut p).is_some_and(|v| v > 0)));
    // What reads one of such a cycle waits for it: `one` gives 1 of nothing first.
    for _ in 0..20 {
        let mut p = compiled(&|s| {
            let (one, other) = (instance(s, Planted::Shows, "one", (10, 1)), instance(s, Planted::Shows, "other", (11, 1)));
            one.read("a", other.out("out")).asynchronous();
            other.read("a", one.out("out")).asynchronous();
            let behind = instance(s, Planted::Shows, "behind", (12, 100));
            behind.read("a", one.out("out")).asynchronous();
            show(s, behind);
        });
        assert!(next(&mut p).is_some_and(|v| v > 100), "it ran before what it reads gave");
    }
}

/// A check shows what feeds what it checks as that took it: run settled, both show in run K the
/// value K, the one straight and the other over an asynchronous edge.
#[test]
fn a_check_shows_what_it_feeds_in_the_run_taking_it() {
    let mut checked = built(|s| {
        let counts = instance(s, Planted::Counts, "counts", (0, 0));
        s.output(counts.out("out")).named("fed");
        show(s, counts);
    });
    checked.checked = true;
    let options = Options { merge: Merge::Off, ..Options::default() };
    let mut p = CompiledPipeline::compile_with(&checked, &library(&Runs::default()), options).unwrap_or_else(|e| panic!("{e:?}"));
    for k in 1..=4 {
        p.settle();
        let shown = p.next_values().unwrap();
        assert!(shown.len() == 2 && shown.iter().all(|o| o.words[..] == [k]), "run {k}: {shown:?}");
    }
}

/// Pure sections on a cycle start it, and it goes on as its reader takes; so does one reading
/// itself, late or asynchronously: what it gave last is new to it.
#[test]
fn a_cycle_and_a_section_reading_itself_go_on() {
    for (name, late) in [("a cycle", None), ("itself", Some(false)), ("itself late", Some(true))] {
        let (mut p, runs) = planted(|s| {
            let pure = instance(s, Planted::Adds, "pure", (1, 1));
            let edge = match late {
                None => {
                    let other = instance(s, Planted::Adds, "other", (3, 1));
                    other.read("a", pure.out("out")).asynchronous();
                    pure.read("a", other.out("out"))
                }
                Some(_) => pure.read("a", pure.out("out")),
            };
            if late == Some(true) { edge.late() } else { edge.asynchronous() };
            show(s, pure);
        });
        let first = shown(&mut p, "out");
        assert!(first >= 3 && shown(&mut p, "out") >= first + 5, "{name}: it goes on: {runs:?}");
    }
}

/// A switch making the section otherwise makes one more value; one that leaves it as it was, none;
/// sections joined and parted go on giving what they gave.
#[test]
fn a_pipeline_taken_over_makes_one_more_where_it_makes_it_otherwise() {
    let write = |by: i32, beside: i32, joined: bool| {
        move |s: &Pipeline| {
            let pure = instance(s, Planted::Adds, "pure", (1, by));
            let edge = pure.read("a", instance(s, Planted::Gives, "seven", (0, 7)).out("out"));
            if !joined {
                edge.asynchronous();
            }
            show(s, pure);
            s.output(instance(s, Planted::Gives, "beside", (4, beside)).out("out")).named("beside");
        }
    };
    let (mut p, runs) = planted(write(100, 1, false));
    let mut take = |to: BuiltPipeline| {
        p.take_pipeline(&to);
        p.finish_builds();
        assert_eq!(p.took_pipeline(), Some(Ok(())));
        (shown(&mut p, "out"), number(&runs, SHOWS))
    };
    let (_, before) = take(built(write(100, 1, false)));
    assert_eq!(take(built(write(100, 2, false))), (107, before), "another section made otherwise");
    let (value, after) = take(built(write(200, 2, false)));
    assert!(value == 207 && after > before, "{value}, number {after} after {before}");
    assert_eq!(take(built(write(200, 2, true))).0, 207, "joined");
    assert_eq!(take(built(write(300, 2, false))).0, 307, "parted");
}

/// What a section gives grows and shrinks by a switch, a reader of it going on as it was: that
/// reader has said where it reads the outputs there were, and nothing of those come since. The
/// section goes on giving both readers all they read.
#[test]
fn an_output_more_is_given_beside_a_reader_that_goes_on() {
    let write = |more: bool| {
        move |s: &Pipeline| {
            let source = s.add(Planted::CountsTwice).named("source");
            let same = instance(s, Planted::Adds, "same", (1, 0));
            same.read("a", source.out("out")).asynchronous();
            show(s, same);
            if more {
                let other = instance(s, Planted::Adds, "other", (3, 0));
                other.read("a", source.out("more")).asynchronous();
                let shows = instance(s, Planted::Shows, "shown_other", (4, 0));
                shows.read("a", other.out("out")).asynchronous();
                s.output(shows.out("out")).named("more");
            }
        }
    };
    let (mut p, _) = planted(write(false));
    shown(&mut p, "out");
    for more in [true, false, true] {
        p.take_pipeline(&built(write(more)));
        p.finish_builds();
        assert_eq!(p.took_pipeline(), Some(Ok(())), "more {more}");
        for name in ["out", "more"].into_iter().take(1 + usize::from(more)) {
            let (before, now) = (shown(&mut p, name), shown(&mut p, name));
            assert!(before > 0 && now > before, "more {more}: `{name}` goes on: {now} after {before}");
        }
    }
}

/// So does one that leaves its node instances as they were and joins them otherwise.
#[test]
fn a_section_joined_otherwise_within_makes_one_more() {
    let write = |of_mid: bool| {
        move |s: &Pipeline| {
            let (seven, mid) = (instance(s, Planted::Gives, "seven", (0, 7)), instance(s, Planted::Adds, "mid", (3, 1)));
            mid.read("a", seven.out("out"));
            let pure = instance(s, Planted::AddsBoth, "pure", (1, 100));
            pure.read("a", if of_mid { mid.out("out") } else { seven.out("out") });
            pure.read("b", mid.out("out"));
            show(s, pure);
        }
    };
    let (mut p, _) = planted(write(false));
    assert_eq!(shown(&mut p, "out"), 115);
    p.take_pipeline(&built(write(true)));
    p.finish_builds();
    assert_eq!(p.took_pipeline(), Some(Ok(())));
    assert_eq!(shown(&mut p, "out"), 116);
}

/// Changes made of nothing are given once, and once more to state that began again, it alone: the
/// other of its section, holding what it took, takes them no second time. Past a gate too.
#[test]
fn state_begun_again_alone_is_given_the_changes_of_a_constant_again() {
    for gated in [false, true] {
        let (mut p, _) = planted(|s| {
            let (passes, both) = (instance(s, Planted::Passes, "passes", (0, 0)), instance(s, Planted::ShowsBoth, "both", (SHOWS as i32, 0)));
            let edge = passes.read("a", instance(s, Planted::Changes, "changes", (0, 7)).out("out")).asynchronous();
            if gated {
                edge.gate(Gate::default().knob("latency", 0));
            }
            for (name, input) in [("one", "a"), ("two", "b")] {
                let keeps = instance(s, Planted::Keeps, name, (0, 0));
                keeps.read("a", passes.out("out"));
                both.read(input, keeps.out("out"));
            }
            s.output(both.out("out")).named("both");
        });
        // What crosses a gate takes its time, and more than is to come would by then have.
        let arrives = |p: &mut CompiledPipeline| {
            let began = std::time::Instant::now();
            while shown(p, "both") != 14 {
                assert!(began.elapsed().as_secs() < 10, "gated {gated}: {}", shown(p, "both"));
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
            assert_eq!(shown(p, "both"), 14, "gated {gated}: no change twice");
        };
        arrives(&mut p);
        p.start_over("one").unwrap();
        arrives(&mut p);
    }
}

/// A knob set on what gives changes made of nothing leaves nothing of those before: the state made
/// of them, here behind a node instance holding none, begins over and holds the new ones alone.
#[test]
fn state_made_of_changes_begins_over_as_a_knob_makes_them_otherwise() {
    let (mut p, _) = planted(|s| {
        let passes = instance(s, Planted::Passes, "passes", (0, 0));
        passes.read("a", instance(s, Planted::Changes, "changes", (0, 7)).out("out")).asynchronous();
        let keeps = instance(s, Planted::Keeps, "keeps", (0, 0));
        keeps.read("a", passes.out("out"));
        s.output(keeps.out("out")).named("out");
    });
    assert_eq!(shown(&mut p, "out"), 7);
    for by in [9, 4, 7] {
        p.set_knob("changes", "by", f64::from(by)).unwrap();
        let settled = p.settled_values().unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(settled[0].words[..], [by], "the first picture settled");
    }
}

/// Changes a constant gave reach a reader begun since, it alone; and two readers becoming one
/// section, or two again, hold what each took.
#[test]
fn changes_of_a_constant_reach_nobody_twice() {
    let write = |readers: usize, joined: bool| {
        move |s: &Pipeline| {
            let changes = instance(s, Planted::Changes, "changes", (0, 7));
            let keeps: Vec<_> = ["one", "two"][..readers].iter().map(|name| instance(s, Planted::Keeps, name, (0, 0))).collect();
            for (k, name) in keeps.iter().zip(["out", "more"]) {
                k.read("a", changes.out("out")).asynchronous();
                s.output(k.out("out")).named(name);
            }
            if joined {
                let both = instance(s, Planted::ShowsBoth, "both", (SHOWS as i32, 0));
                both.read("a", keeps[0].out("out"));
                both.read("b", keeps[1].out("out"));
                s.output(both.out("out")).named("both");
            }
        }
    };
    let (mut p, _) = planted(write(1, false));
    assert_eq!(shown(&mut p, "out"), 7);
    for (joined, name) in [(false, "a reader begun since"), (true, "one section"), (false, "two again")] {
        p.take_pipeline(&built(write(2, joined)));
        p.finish_builds();
        assert_eq!(p.took_pipeline(), Some(Ok(())));
        assert_eq!((shown(&mut p, "out"), shown(&mut p, "more")), (7, 7), "{name}");
    }
}

/// Changes a constant gave, given again to state that began again, reach no state two sections on
/// that took them, though a node instance without state beside it hands them on; nor does that
/// state, begun again itself, lack them. Past gates too.
#[test]
fn changes_given_again_go_no_further_than_the_section_that_lacks_them() {
    for gated in [false, true] {
        let (mut p, _) = planted(|s| {
            let (passes, near, far) = (instance(s, Planted::Passes, "passes", (0, 0)), instance(s, Planted::Keeps, "near", (0, 0)), instance(s, Planted::Keeps, "far", (0, 0)));
            near.read("a", passes.out("out"));
            let given = passes.read("a", instance(s, Planted::Changes, "changes", (0, 7)).out("out")).asynchronous();
            let on = far.read("a", passes.out("out")).asynchronous();
            if gated {
                given.gate(Gate::default().knob("latency", 0));
                on.gate(Gate::default().knob("latency", 0));
            }
            s.output(near.out("out")).named("near");
            s.output(far.out("out")).named("far");
        });
        let arrives = |p: &mut CompiledPipeline, what: &str| {
            let began = std::time::Instant::now();
            let both = |p: &mut CompiledPipeline| (shown(p, "near"), shown(p, "far"));
            while both(p) != (7, 7) {
                assert!(began.elapsed().as_secs() < 10, "gated {gated}, {what}: {:?}", both(p));
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
            assert_eq!(both(p), (7, 7), "gated {gated}, {what}: no change twice");
        };
        arrives(&mut p, "first");
        p.start_over("near").unwrap();
        arrives(&mut p, "near begun again");
        p.start_over("far").unwrap();
        arrives(&mut p, "far begun again");
        // Both at once, in either order.
        for both in [["near", "far"], ["far", "near"]] {
            both.iter().for_each(|n| p.start_over(n).unwrap());
            arrives(&mut p, "both begun again");
        }
    }
}

/// A constant's changes reaching one state by two ways, one of which leaves its section and enters it
/// again, are given it again by both as it begins again.
#[test]
fn state_reached_by_two_ways_is_given_the_changes_of_a_constant_again_by_both() {
    let (mut p, _) = planted(|s| {
        let changes = instance(s, Planted::Changes, "changes", (0, 7));
        let (passes, near) = (instance(s, Planted::Passes, "passes", (0, 0)), instance(s, Planted::Keeps, "near", (0, 0)));
        let (one, two) = (instance(s, Planted::Keeps, "one", (0, 0)), instance(s, Planted::BothKept, "two", (0, 0)));
        passes.read("a", changes.out("out")).asynchronous();
        near.read("a", passes.out("out"));
        one.read("a", changes.out("out")).asynchronous();
        two.read("a", changes.out("out")).asynchronous();
        two.read("b", passes.out("out")).asynchronous();
        for (n, name) in [(near, "near"), (one, "one"), (two, "two")] {
            s.output(n.out("out")).named(name);
        }
    });
    let all = |p: &mut CompiledPipeline| ["near", "one", "two"].map(|n| shown(p, n));
    assert_eq!(all(&mut p), [7, 7, 14]);
    for over in ["two", "near", "one", "two"] {
        p.start_over(over).unwrap();
        assert_eq!(all(&mut p), [7, 7, 14], "{over} begun again");
    }
}

/// A value a function of the main section kept, not run again, is no news to who reads it over an
/// asynchronous edge: a pure reader runs once for it, and once more when it is made otherwise; a
/// reader begun since, or anew, is given it all the same. What a function that runs makes is news at
/// every run.
#[test]
fn a_value_the_main_section_kept_is_no_news() {
    let write = |more: bool| {
        move |s: &Pipeline| {
            let (gives, counts) = (instance(s, Planted::Gives, "gives", (0, 5)), instance(s, Planted::Counts, "counts", (0, 0)));
            // Of the main section, both, by the one output: what the others make is shown by it too.
            let mut last = instance(s, Planted::ShowsBoth, "shows", (SHOWS as i32, 0));
            last.read("a", gives.out("out"));
            last.read("b", counts.out("out"));
            let others = [(gives, "pure", PURE as i32, 1), (counts, "runs", 3, 0), (gives, "later", 4, 2)];
            for (of, name, id, by) in others.into_iter().take(if more { 3 } else { 2 }) {
                let reads = instance(s, Planted::Adds, name, (id, by));
                reads.read("a", of.out("out")).asynchronous();
                let shows = instance(s, Planted::ShowsBoth, &format!("with_{name}"), (SHOWS as i32, 0));
                shows.read("a", last.out("out"));
                shows.read("b", reads.out("out")).asynchronous();
                last = shows;
            }
            s.output(last.out("out")).named("out");
        }
    };
    let (mut p, runs) = planted(write(false));
    // What node instance `id` gave in all its runs, ten more runs taken.
    let gave_of = |p: &mut CompiledPipeline, id: u32| {
        shown(p, "out");
        gave(&runs, id)
    };
    assert_eq!(gave_of(&mut p, PURE), [6], "once for a value kept");
    assert!(gave(&runs, 3).len() > 5, "at every run for one made at every run: {:?}", gave(&runs, 3));
    p.set_knob("gives", "by", 8.0).unwrap();
    assert_eq!(gave_of(&mut p, PURE), [6, 9], "once more for another");
    assert_eq!(number(&runs, PURE), 2, "the second value given");
    p.take_pipeline(&built(write(true)));
    p.finish_builds();
    assert_eq!(p.took_pipeline(), Some(Ok(())));
    assert_eq!(gave_of(&mut p, 4).last(), Some(&10), "to a reader begun since");
    assert_eq!(gave(&runs, PURE).last(), Some(&9));
    let before = gave(&runs, 4).len();
    p.start_over("later").unwrap();
    assert_eq!(gave_of(&mut p, 4).last(), Some(&10), "begun anew");
    assert!(gave(&runs, 4).len() <= before + 1, "{:?}", gave(&runs, 4));
}

/// With a pipeline goes all that waited between its sections, a device's buffers and with the last
/// of them the device: also where a thread that has just run a section lets go of it only later,
/// which would close the device as the process may be ending.
#[test]
fn what_waits_between_sections_goes_with_the_pipeline() {
    struct Device;
    impl crate::Backend for Device {}
    let (p, _) = planted(|s| {
        let adds = instance(s, Planted::Adds, "adds", (3, 1));
        adds.read("a", instance(s, Planted::Gives, "gives", (0, 5)).out("out")).asynchronous();
        s.output(adds.out("out")).named("out");
    });
    let (backend, buffer): (Arc<dyn crate::Backend>, crate::Buf) = (Arc::new(Device), Arc::new(()));
    let gone = (Arc::downgrade(&backend), Arc::downgrade(&buffer));
    let there = asynchronous::There { backend, buffer, count: 1 };
    // Nothing runs it meanwhile.
    let paused = Paused::new(&p.producers);
    let threads: Vec<_> = p.producers.iter().map(|q| q.held_by_a_thread(&there)).collect();
    assert!(!threads.is_empty(), "a section beside the caller's");
    drop(there);
    assert!(gone.0.strong_count() > 0 && gone.1.strong_count() > 0, "waiting there");
    drop(p);
    assert_eq!((gone.0.strong_count(), gone.1.strong_count()), (0, 0), "the device and its buffer, held after the pipeline");
    drop((threads, paused));
}

/// A run is made of everything given once a value set, or a knob, went through every section on
/// the way: also where the main section gives another what it makes and reads what comes of that,
/// and on a ring of sections, whose every value is made of the ones before; and no more is asked
/// though each section always makes a next value.
#[test]
fn a_run_tells_whether_it_is_made_of_everything_given() {
    let comes = |p: &mut CompiledPipeline, what: &str| {
        let all: Vec<bool> = (0..12).map(|_| p.next_values().map(|_| p.holds_all()).unwrap_or_else(|f| panic!("{f}"))).collect();
        let first = all.iter().position(|a| *a).unwrap_or_else(|| panic!("{what}: never: {all:?}"));
        assert!(all[first..].iter().all(|a| *a), "{what}: {all:?}");
        first
    };
    for kind in [Planted::Adds, Planted::Shows] {
        // Through two sections.
        let (mut p, _) = planted(|s| {
            let gives = instance(s, Planted::Gives, "gives", (0, 5));
            let one = instance(s, kind, "one", (10, 0));
            one.read("a", gives.out("out")).asynchronous();
            let two = instance(s, kind, "two", (11, 0));
            two.read("a", one.out("out")).asynchronous();
            show(s, two);
        });
        comes(&mut p, kind.name());
        for (named, by) in [("gives", 6.0), ("two", 1.0), ("shows", 1.0)] {
            p.set_knob(named, "by", by).unwrap();
            assert!(!p.holds_all(), "{kind:?}: `{named}` set, and no run made since");
            let first = comes(&mut p, kind.name());
            assert_eq!(first == 0, named == "shows", "{kind:?}: `{named}` shown after {first} runs more");
        }
        // What the main section makes, through another section and back into it.
        let (mut p, _) = planted(|s| {
            let here = instance(s, kind, "here", (12, 0));
            here.read("a", instance(s, Planted::Gives, "gives", (0, 5)).out("out")).asynchronous();
            let there = instance(s, kind, "there", (10, 0));
            there.read("a", here.out("out")).asynchronous();
            let both = instance(s, Planted::ShowsBoth, "both", (11, 0));
            both.read("a", here.out("out"));
            both.read("b", there.out("out")).asynchronous();
            s.output(both.out("out")).named("out");
        });
        comes(&mut p, kind.name());
        p.set_knob("here", "by", 7.0).unwrap();
        assert!(comes(&mut p, kind.name()) > 0, "{kind:?}: what comes back was made before the knob was set");
    }
    // A ring, the knob set at the section the picture does not read.
    let (mut p, _) = planted(|s| {
        let (one, other) = (instance(s, Planted::Shows, "one", (10, 1)), instance(s, Planted::Shows, "other", (11, 1)));
        one.read("a", other.out("out")).asynchronous();
        other.read("a", one.out("out")).asynchronous();
        show(s, one);
    });
    comes(&mut p, "a ring");
    p.set_knob("other", "by", 1000.0).unwrap();
    let mut last = shown_once(&mut p);
    assert!(!p.holds_all() && last < 1000, "{last}: made before the knob was set");
    while !p.holds_all() {
        last = shown_once(&mut p);
    }
    assert!(last >= 1000, "{last}: said to be made of everything, and made before the knob was set");
}

/// Of the runs made until one is made of everything given, the changes of each are in what is given
/// then: they came in an earlier one, and are none in the last.
#[test]
fn changes_given_before_a_run_is_made_of_everything_are_not_lost() {
    let compiled_pipeline = || planted(|s| {
        let passes = instance(s, Planted::Passes, "passes", (12, 0));
        passes.read("a", instance(s, Planted::Changes, "changes", (0, 5)).out("out")).asynchronous();
        s.output(passes.out("out")).named("added");
        let mut last = instance(s, Planted::Gives, "gives", (1, 7));
        for k in 0..3 {
            let next = instance(s, Planted::Adds, &format!("adds{k}"), (10 + k, 0));
            next.read("a", last.out("out")).asynchronous();
            last = next;
        }
        show(s, last);
    }).0;
    let words = |all: Vec<super::Output>, name: &str| all.into_iter().find(|o| o.name == name).expect("an output").words.to_vec();
    let mut p = compiled_pipeline();
    let each: Vec<Vec<u32>> = (0..8).map(|_| words(p.next_values().unwrap(), "added")).collect();
    assert!(each.concat() == [5] && each.last().unwrap().is_empty(), "given in one run: {each:?}");
    let all = compiled_pipeline().settled_values().unwrap();
    assert_eq!((words(all.clone(), "added"), words(all, "out")), (vec![5], vec![7]));
}

/// What output `out` shows in one run.
fn shown_once(p: &mut CompiledPipeline) -> u32 {
    p.next_values().unwrap_or_else(|f| panic!("{f}"))[0].words[0]
}

/// What was made of a source that had given nothing yet starts over at its first value, however
/// many sections on: a history then holds what it does where the source answered at once. A value
/// after the first starts nothing over, nor does the first what is made of another source.
#[test]
fn a_history_made_before_its_source_first_gave_starts_over_then_alone() {
    for between in 0..3 {
        for late in [0, 1, 4] {
            let what = format!("{between} between, {late} runs before");
            let (mut p, _) = planted(|s| {
                let mut last = instance(s, Planted::Gives, "source", (3, 5));
                for k in 0..between {
                    let next = instance(s, Planted::Adds, &format!("between{k}"), (4, 0));
                    next.read("a", last.out("out")).asynchronous();
                    last = next;
                }
                let other = instance(s, Planted::Gives, "other", (5, 1));
                for (name, of) in [("history", last), ("beside", other)] {
                    let trails = s.add(Planted::Trails).named(name);
                    trails.read("a", of.out("out")).asynchronous();
                    s.output(trails.out("out")).named(name);
                }
            });
            let held = paused(&p, "source");
            (0..late).for_each(|_| _ = p.next_values().unwrap());
            let beside = shown(&mut p, "beside");
            p.set_knob("other", "by", 2.0).unwrap();
            assert_eq!(shown(&mut p, "beside"), beside * 10 + 2, "{what}");
            drop(held);
            assert_eq!(shown(&mut p, "history"), 5, "{what}: holds what was made before");
            assert_eq!(shown(&mut p, "beside"), beside * 10 + 2, "{what}: made of another source");
            p.set_knob("source", "by", 6.0).unwrap();
            assert_eq!(shown(&mut p, "history"), 56, "{what}: a second value started it over");
        }
    }
}

/// So with a source of changes: what holds them goes on, given each once, and a history of it
/// starts over at the first, not at the next.
#[test]
fn what_holds_a_source_s_changes_stays_as_the_first_of_them_comes() {
    let (mut p, _) = planted(|s| {
        let passes = s.add(Planted::Passes).named("source");
        passes.read("a", s.input(&added("").category_name()).named("given"));
        let (keeps, trails) = (s.add(Planted::Keeps).named("store"), s.add(Planted::Trails).named("history"));
        keeps.read("a", passes.out("out")).asynchronous();
        trails.read("a", keeps.out("out"));
        s.output(trails.out("out")).named("out");
    });
    let element = InputElement::of("Added", &[]);
    let held = paused(&p, "source");
    p.set_input("given", &element, vec![2]).unwrap();
    assert_eq!(shown(&mut p, "out"), 9, "the store is empty");
    drop(held);
    p.settle();
    assert_eq!(shown(&mut p, "out"), 2);
    assert!(p.restarted().is_empty(), "the store lacks nothing, and is given nothing again");
    p.set_input("given", &element, vec![3]).unwrap();
    assert_eq!(shown(&mut p, "out"), 25, "the second piece");
}
