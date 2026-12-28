//! When a section runs and what a slow reader misses: planted sections run in turns on the thread
//! asking, a reader made slow by pausing it, so what each made, took and missed is exact.
use std::sync::{Arc, Mutex};

use super::*;
use crate::{
    Node, Domain, DynInstance, FnDecl, Io, KnobDecl, Merge, Out, Port, Read, Value, Write, asynchronous::Paused,
    model::Access, pipeline::Pipeline,
};

crate::parts! { Planted { Joins = "joins", Makes = "makes", Takes = "takes", Counts = "counts" } }

struct List(Vec<u32>);

/// What each planted node instance (its knob `log`) made or took, a list a run.
type Logs = Arc<Mutex<[Vec<Vec<u32>>; 6]>>;

/// The logs: the source's, the fast reader's, the slow one's and that of what reads it back.
const S: usize = 0;
const FAST: usize = 1;
const SLOW: usize = 2;
const BACK: usize = 3;
/// Those of what fills the main section where the source or its fast reader is not there.
const ANOTHER: usize = 4;
const BESIDE: usize = 5;

// How often a list was made of its stored form, by this thread.
thread_local! {
    static MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn list(name: &'static str, changes: bool) -> Port {
    let upload = |v: &Value| v.downcast_ref::<List>().expect("a list").0.clone();
    let download = |w: &[u32], _: Option<Value>, _: crate::PartBits| -> Value {
        MADE.set(MADE.get() + 1);
        Box::new(List(w.to_vec()))
    };
    let port = Port::of::<List>(name).stored(crate::Stored::new(1, upload, download));
    if changes { port.changes(crate::end_to_end) } else { port }
}

/// Logs what it takes and hands it on; taking nothing, makes 1, 2, 3, ... one a run.
struct Logged(Logs, usize, bool);

impl DynInstance for Logged {
    fn call(&mut self, _: usize, io: &mut Io) {
        let log = &mut self.0.lock().unwrap()[self.1];
        let value = if self.2 { io.input::<List>(0).0.clone() } else { vec![log.len() as u32 + 1] };
        log.push(value.clone());
        io.put(0, List(value));
    }
}

/// Holds its readers in one section.
struct Joins;

impl DynInstance for Joins {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.put(0, List(vec![]));
    }
}

fn library(logs: &Logs, changes: bool) -> Library {
    let instance = |inputs: Vec<Port>, new| {
        let reads = (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect();
        let writes = vec![Write::Output { port: 0, how: Out::One }];
        Node {
            inputs,
            outputs: vec![list("out", changes)],
            functions: vec![FnDecl { reads, writes, apis: vec!["native"], pure: false, ..FnDecl::new("f", Domain::Once) }],
            knobs: vec![KnobDecl { name: "log", ..KnobDecl::NONE }],
            doc: "",
            ..Node::new(new)
        }
    };
    let logged = |takes: bool| {
        let logs = logs.clone();
        crate::instance_maker(move |k| Box::new(Logged(logs.clone(), k.get("log") as usize, takes)))
    };
    let makes = instance(vec![], logged(false));
    let takes = instance(vec![list("in", changes)], logged(true));
    let joins = instance(["a", "b", "c"].map(|n| list(n, changes)).to_vec(), crate::instance_maker(|_| Box::new(Joins)));
    let counted = {
        let logs = logs.clone();
        crate::instance_maker(move |k| Box::new(Counted(logs.clone(), k.get("log") as usize)))
    };
    let counts = instance(vec![list("in", changes).reads_number()], counted);
    let all = [("makes", makes), ("takes", takes), ("joins", joins), ("counts", counts)];
    let apis = super::tests::apis().into_iter().filter(|a| a.0 == "native").collect();
    Library::new(all.into_iter().map(|(n, c)| (n, crate::node_maker(move || c.clone()))).collect(), vec![], apis)
}

/// The source `s` read by `slow`, a section `waiting` values may wait for, whose values the main
/// section reads back; and, where `fast`, by the main section too. `s` is a section of its own or,
/// where `main`, of the main one. The slow reader's edge is `observed` or not.
fn compiled((main, fast, observed): (bool, bool, bool), waiting: f64, changes: bool) -> (CompiledPipeline, Logs) {
    let logs = Logs::default();
    let pipeline = Pipeline::default();
    let instance = |node: Planted, name: &str, log: usize| pipeline.add(node).named(name).knob("log", log as f64);
    let (s, slow, back) = (instance(Planted::Makes, "s", S), instance(Planted::Takes, "slow", SLOW), instance(Planted::Takes, "back", BACK));
    let edge = slow.read("in", s.out("out")).asynchronous().knob("waiting", waiting);
    if observed {
        edge.observe("seen");
    }
    back.read("in", slow.out("out")).asynchronous();
    let all = pipeline.add(Planted::Joins).named("all");
    all.read("a", back.out("out"));
    if fast {
        let reader = instance(Planted::Takes, "fast", FAST);
        reader.read("in", s.out("out")).asynchronous();
        all.read("b", reader.out("out"));
    } else {
        all.read("b", instance(Planted::Makes, "beside", BESIDE).out("out"));
    }
    match main {
        true => all.read("c", s.out("out")),
        false => all.read("c", instance(Planted::Makes, "another", ANOTHER).out("out")),
    };
    pipeline.output(all.out("out")).named("out");
    (made(&pipeline, &logs, changes), logs)
}

fn made(pipeline: &Pipeline, logs: &Logs, changes: bool) -> CompiledPipeline {
    let options = Options { deterministic: true, merge: Merge::Off, ..Options::default() };
    let g = pipeline.built().unwrap_or_else(|e| panic!("{e}"));
    CompiledPipeline::compile_with(&g, &library(logs, changes), options).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The section holding `instance` starts no run until this is dropped.
fn paused(p: &CompiledPipeline, instance: &str) -> Paused {
    let at = p.producers.iter().position(|s| s.has(instance)).expect("a section of its own");
    Paused::new(&p.producers[at..=at])
}

fn ask(p: &mut CompiledPipeline, times: usize) {
    (0..times).for_each(|_| drop(p.next_values().unwrap_or_else(|f| panic!("{f}"))));
}

fn runs(logs: &Logs) -> Vec<usize> {
    logs.lock().unwrap().iter().map(Vec::len).collect()
}

fn all_of(logs: &Logs, log: usize) -> Vec<u32> {
    logs.lock().unwrap()[log].concat()
}

/// A source with a fast reader and a slow one runs for the fast one, which misses nothing. Of
/// changes the slow one takes every one, in order; of whole states the newest as many as may wait,
/// the number of the rest counted. Alike whether the source is of the main section or not.
#[test]
fn a_slow_reader_holds_nobody_up_and_what_it_misses_is_counted() {
    for (main, changes, waiting) in [false, true].into_iter().flat_map(|m| [(m, false, 1), (m, false, 3), (m, true, 1), (m, true, 3)]) {
        let what = format!("main: {main}, changes: {changes}, waiting: {waiting}");
        let (mut p, logs) = compiled((main, true, false), waiting as f64, changes);
        let slow = paused(&p, "slow");
        ask(&mut p, 10);
        assert_eq!(runs(&logs)[S], 10, "{what}: a run each time it was asked");
        assert_eq!(all_of(&logs, FAST), (1..=9).collect::<Vec<u32>>(), "{what}: the fast reader");
        assert_eq!(runs(&logs)[SLOW], 0, "{what}");
        let missed = |n: u64| if changes { vec![] } else { vec![("s".to_string(), n)] };
        assert_eq!(p.replaced(), missed(10 - waiting), "{what}");
        drop(slow);
        // Nothing more is made: the main section's runs are the caller's asking.
        let held = (!main).then(|| paused(&p, "s"));
        crate::asynchronous::round(&p.producers);
        let first: Vec<u32> = if changes { (1..=10).collect() } else { vec![10 - waiting as u32 + 1] };
        assert_eq!(all_of(&logs, SLOW), first, "{what}: what the slow one takes first");
        drop(held);
        ask(&mut p, 10);
        let (made, took) = (runs(&logs)[S], all_of(&logs, SLOW));
        assert_eq!(made, 20, "{what}");
        assert!(took.windows(2).all(|w| w[0] < w[1]), "{what}: none twice, in order: {took:?}");
        let missed = p.replaced().iter().map(|r| r.1).sum::<u64>();
        let waits = made as u64 - missed - took.len() as u64;
        assert!(waits <= waiting, "{what}: {made} made, {missed} missed, {took:?} taken");
        if changes {
            assert_eq!(took, (1..=took.len() as u32).collect::<Vec<_>>(), "{what}: every change");
            assert_eq!(missed, 0, "{what}");
        }
    }
}

/// A section with one reader makes as many values as may wait for it and no more, however often
/// the pipeline asks for others: the reader misses none. Observing its edge changes none of it.
#[test]
fn a_single_reader_misses_nothing() {
    let cases = [(false, 1), (false, 3), (true, 1), (true, 3)];
    for (observed, (changes, waiting)) in [false, true].into_iter().flat_map(|o| cases.map(|c| (o, c))) {
        let what = format!("observed: {observed}, changes: {changes}, waiting: {waiting}");
        let (mut p, logs) = compiled((false, false, observed), f64::from(waiting), changes);
        // Its reader's first run starts it.
        ask(&mut p, 1);
        let slow = paused(&p, "slow");
        ask(&mut p, 10);
        let took = all_of(&logs, SLOW).len();
        assert_eq!(runs(&logs)[S], took + waiting as usize, "{what}");
        drop(slow);
        ask(&mut p, 10);
        let took = all_of(&logs, SLOW);
        assert_eq!(took, (1..=took.len() as u32).collect::<Vec<_>>(), "{what}");
        assert!(took.len() >= 9, "{what}: {took:?}");
        assert_eq!(p.replaced(), [], "{what}");
    }
}

/// Once each reader has the values it may, no section runs, however often it is given its turn;
/// a value taken is one more wanted.
#[test]
fn a_section_nobody_wants_a_value_of_stands_still() {
    let (mut p, logs) = compiled((false, true, false), 2.0, false);
    let turns = |p: &CompiledPipeline| (0..20).for_each(|_| crate::asynchronous::round(&p.producers));
    ask(&mut p, 1);
    turns(&p);
    let stands = runs(&logs);
    turns(&p);
    assert_eq!(runs(&logs), stands);
    ask(&mut p, 1);
    turns(&p);
    assert!(runs(&logs)[S] > stands[S] && runs(&logs)[SLOW] == stands[SLOW] + 1, "{stands:?}, then {:?}", runs(&logs));
}

/// A value of an output replaced before the pipeline took it is counted as one of an edge is, under
/// the node instance making it.
#[test]
fn an_output_replaced_untaken_is_counted() {
    let logs = Logs::default();
    let pipeline = Pipeline::default();
    let s = pipeline.add(Planted::Makes).named("s").knob("log", S as f64);
    let reader = pipeline.add(Planted::Takes).named("reader").knob("log", FAST as f64);
    reader.read("in", s.out("out")).asynchronous();
    pipeline.output(s.out("out")).named("s");
    pipeline.output(reader.out("out")).named("read");
    let mut p = made(&pipeline, &logs, false);
    ask(&mut p, 1);
    (0..20).for_each(|_| crate::asynchronous::round(&p.producers));
    // The reader took the first and wanted another, which took the place of the pipeline's.
    assert_eq!((runs(&logs)[S], all_of(&logs, FAST)), (2, vec![1]));
    assert_eq!(p.replaced(), [("s".to_string(), 1)]);
    assert_eq!(p.next_values().unwrap()[0].words.to_vec(), [2]);
}

/// Logs the number of what it takes, first and last, and then the value; hands the value on.
struct Counted(Logs, usize);

impl DynInstance for Counted {
    fn call(&mut self, _: usize, io: &mut Io) {
        let value = io.input::<List>(0).0.clone();
        let (first, last) = io.number(0).unwrap_or((0, 0));
        self.0.lock().unwrap()[self.1].push([vec![first as u32, last as u32], value.clone()].concat());
        io.put(0, List(value));
    }
}

/// Every value waiting on an edge has a number, the edge's count of its source's values. A whole
/// state is held between arrivals under the number it came with, so a reader running five times
/// between two values of a slow writer reads the same value under one number; of changes such a
/// run holds none, and several taken as one say their first and last. So a reader adding up by
/// the number counts each value once. And a state held costs no copy a run.
#[test]
fn a_state_is_held_under_one_number_and_changes_are_counted_once() {
    for changes in [false, true] {
        let logs = Logs::default();
        let lib = library(&logs, changes);
        let pipeline = Pipeline::default();
        let instance = |node: Planted, name: &str, log: usize| pipeline.add(node).named(name).knob("log", log as f64);
        let (s, slow, back) = (instance(Planted::Makes, "s", S), instance(Planted::Counts, "slow", SLOW), instance(Planted::Takes, "back", BACK));
        slow.read("in", s.out("out")).asynchronous().knob("waiting", 3.0);
        back.read("in", slow.out("out")).asynchronous();
        let all = pipeline.add(Planted::Joins).named("all");
        all.read("a", back.out("out"));
        all.read("b", instance(Planted::Makes, "beside", BESIDE).out("out"));
        all.read("c", instance(Planted::Makes, "another", ANOTHER).out("out"));
        pipeline.output(all.out("out")).named("out");
        let options = Options { deterministic: true, merge: Merge::Off, ..Options::default() };
        let mut p = CompiledPipeline::compile_with(&pipeline.built().unwrap(), &lib, options).unwrap_or_else(|e| panic!("{e:?}"));
        ask(&mut p, 3);
        let writer = paused(&p, "s");
        ask(&mut p, 1);
        let made = MADE.get();
        ask(&mut p, 5);
        // A state held is in its slot already: nothing is made of its stored form again, where
        // changes, of which none are held, are made empty each run. (The slow reader's own value
        // arrives anew each run, a copy each.)
        let again = MADE.get() - made;
        assert_eq!(again, if changes { 10 } else { 5 }, "changes {changes}: copies in five runs");
        let still = logs.lock().unwrap()[SLOW].clone();
        let held = &still[still.len() - 5..];
        assert!(held[0][1] > 0, "changes {changes}: a value arrived: {still:?}");
        assert!(held.iter().all(|run| run[..2] == held[0][..2]), "changes {changes}: one number while nothing arrives: {still:?}");
        match changes {
            true => assert!(held.iter().all(|run| run.len() == 2), "no change twice: {still:?}"),
            false => assert!(held.iter().all(|run| run.len() == 3 && run == &held[0]), "the last state, held: {still:?}"),
        }
        drop(writer);
        let reader = paused(&p, "slow");
        ask(&mut p, 4);
        drop(reader);
        ask(&mut p, 6);
        let took = logs.lock().unwrap()[SLOW].clone();
        // Adding up by the number: a run whose last is the one before's brings nothing new.
        let (mut last, mut sum, mut joined) = (0, Vec::<u32>::new(), false);
        for run in &took {
            let (first, newest) = (run[0], run[1]);
            if newest == last {
                continue;
            }
            assert_eq!(first, last + 1, "changes {changes}: none passed over, none twice: {took:?}");
            joined |= newest > first;
            sum.extend(&run[2..]);
            last = newest;
        }
        let made = all_of(&logs, S);
        assert!(last >= 6, "changes {changes}: {took:?}");
        assert_eq!(sum, made[..last as usize], "changes {changes}: each value once, in order: {took:?}");
        assert_eq!(joined, changes, "changes {changes}: several changes taken as one say first and last: {took:?}");
    }
}
