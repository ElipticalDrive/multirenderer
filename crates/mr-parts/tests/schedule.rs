//! The scheduler: the parts a pipeline falls into at its asynchronous edges run when what they
//! need is there, on the cores there are. Producers in chains, more of them than the machine has
//! cores, run no more at once than there are cores, and none on the caller's thread; every value
//! arrives once, oldest first. A part that needs a value (made only of a gate) does not run while the producer
//! it reads is held, however often the caller asks, and runs once a value. With the option
//! `deterministic` every part runs on the caller's thread and two pipelines of a pipeline (two
//! producers feeding one reader, one of them fed by a third) run their parts in the same order
//! and give the same values; nothing runs between two asks. Two producers reading each other
//! asynchronously go on, neither waiting for the other, in both schedules; where each has a value
//! waiting for the other and for the caller they stand, and go on as the caller asks. A producer
//! that crashes fails the pipeline naming its node, deterministic at the same ask each time.
//! Dropping a pipeline whose producers never have to wait ends the run under way and starts no
//! other.
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use mr_core::{
    Access, Node, Domain, DynInstance, Failure, FnDecl, Io, KnobDecl, Library, Options, OutputRole,
    Port, PortRole, CompiledPipeline, Read, Stored,
};
use mr_core::pipeline::{Gate, Pipeline};
use mr_testing::built;

mr_core::roles! { in { a, b, r#in } out { out } }

mr_core::parts! { Planted { Source = "source", One = "one", Two = "two" } }

/// What the planted nodes of a pipeline did, and what holds them.
struct Seen {
    /// Per run of a planted node, in the order they began: its knob `id`, what it gave.
    runs: Mutex<Vec<(u32, u32)>>,
    /// Per run of a node of one input that found a value there: its knob `id`, the value's number on
    /// its edge, the count it holds.
    read: Mutex<Vec<(u32, u64, u32)>>,
    /// The knob `id` of each and the threads it ran on.
    by: Mutex<HashSet<(u32, ThreadId)>>,
    /// The runs of a node with the knob `held` beyond this many are held until it is raised.
    let_: AtomicU64,
    /// The planted runs under way.
    under_way: AtomicUsize,
}

impl Seen {
    fn new(let_: u64) -> Arc<Seen> {
        Arc::new(Seen { runs: Mutex::default(), read: Mutex::default(), by: Mutex::default(), let_: AtomicU64::new(let_), under_way: AtomicUsize::new(0) })
    }

    fn runs(&self) -> Vec<(u32, u32)> {
        self.runs.lock().unwrap().clone()
    }

    /// What arrived at node instance `id`, in order: the count each value holds. A run none arrived
    /// in reads the value held, under the number it had. A source's k-th value holds k and is
    /// number k: one given twice has a number not its own.
    fn arrived(&self, id: u32) -> Vec<u32> {
        let mut read: Vec<(u64, u32)> = self.read.lock().unwrap().iter().filter(|r| r.0 == id).map(|r| (r.1, r.2)).collect();
        assert!(read.iter().all(|&(number, count)| number == u64::from(count)), "number and count: {read:?}");
        read.dedup_by_key(|r| r.0);
        read.into_iter().map(|r| r.1).collect()
    }

    fn runs_of(&self, id: u32) -> usize {
        self.runs().iter().filter(|r| r.0 == id).count()
    }
}

fn numbers(name: &'static str) -> Port {
    let words = |v: &mr_core::Value| v.downcast_ref::<Vec<u32>>().expect("numbers").clone();
    Port::of::<Vec<u32>>(name).stored(Stored::new(1, words, |w, _, _| Box::new(w.to_vec())))
}

/// A planted node: counts its runs and gives its count (below 1000) and, 1000 times, the count of
/// what it reads (of two, the first's ten times and the second's; 0 where nothing came).
struct Step {
    seen: Arc<Seen>,
    inputs: Vec<PortRole>,
    id: u32,
    held: bool,
    crash_at: u32,
    runs: u32,
}

impl DynInstance for Step {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.runs += 1;
        self.seen.under_way.fetch_add(1, Ordering::SeqCst);
        let start = Instant::now();
        while self.held && self.seen.let_.load(Ordering::SeqCst) < u64::from(self.runs) {
            assert!(start.elapsed() < Duration::from_secs(30), "nothing let the run go on");
            std::thread::sleep(Duration::from_millis(1));
        }
        if let [input] = self.inputs[..] && let Some((first, last)) = io.read_number(input) {
            assert_eq!(first, last, "a whole value is one");
            self.seen.read.lock().unwrap().push((self.id, last, io.read::<Vec<u32>>(input).first().map_or(0, |v| v % 1000)));
        }
        let read = self.inputs.iter().map(|input| io.read::<Vec<u32>>(*input).first().copied().unwrap_or(0) % 1000);
        let gives = read.fold(0, |sum, v| sum * 10 + v) * 1000 + self.runs % 1000;
        self.seen.runs.lock().unwrap().push((self.id, gives));
        self.seen.by.lock().unwrap().insert((self.id, std::thread::current().id()));
        self.seen.under_way.fetch_sub(1, Ordering::SeqCst);
        assert!(self.runs != self.crash_at, "planted crash");
        io.write(Out::out, vec![gives]);
    }
}

/// A planted node taking `inputs`, each asynchronously or not.
fn step(seen: &Arc<Seen>, inputs: &'static [&'static str]) -> mr_core::MakeNode {
    let seen = seen.clone();
    let native: Vec<&'static str> = mr_parts::library().native_apis();
    let knob = |name| KnobDecl { name, ..Default::default() };
    mr_core::node_maker(move || {
        let seen = seen.clone();
        Node {
            inputs: inputs.iter().map(|&n| numbers(n).reads_number()).collect(),
            outputs: vec![numbers("out")],
            knobs: vec![knob("id"), knob("held"), knob("crash_at")],
            functions: vec![FnDecl {
                reads: (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect(),
                writes: vec![Out::out.write(mr_core::Out::One)],
                apis: native.clone(),
                pure: false,
                ..FnDecl::new("run", Domain::Once)
            }],
            doc: "A planted node instance.",
            ..Node::new(mr_core::instance_maker(move |k| {
                Box::new(Step { seen: seen.clone(), inputs: inputs.iter().map(|&n| numbers(n).role()).collect(), id: k.get("id") as u32, held: k.get("held") != 0.0, crash_at: k.get("crash_at") as u32, runs: 0 })
            }))
        }
    })
}

fn planted(seen: &Arc<Seen>, compiled: impl FnOnce(&Pipeline), deterministic: bool) -> CompiledPipeline {
    let mut lib: Library = mr_parts::library();
    lib.nodes_mut().extend([("source", step(seen, &[])), ("one", step(seen, &["in"])), ("two", step(seen, &["a", "b"]))]);
    let options = Options { deterministic, ..Options::default() };
    // Its outputs arrive together: their readers are the caller's section.
    let mut g = built(compiled);
    mr_testing::together(&mut g, &mut lib);
    CompiledPipeline::compile_with(&g, &lib, options).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The value of each output, by its first number (0: none came).
fn values(p: &mut CompiledPipeline) -> Result<Vec<u32>, Failure> {
    Ok(p.next_stored()?.iter().map(|o| o.1.first().copied().unwrap_or(0)).collect())
}

/// Asks `p` for values until `is` (60 s bound a hang).
fn until(p: &mut CompiledPipeline, what: &str, is: impl Fn() -> bool) {
    let start = Instant::now();
    while !is() {
        assert!(start.elapsed() < Duration::from_secs(60), "{what}");
        values(p).unwrap_or_else(|f| panic!("{f}"));
    }
}

/// `n` chains of three producers, `held` or not, each read by a node of the caller's section.
fn chains(n: usize, held: bool) -> impl FnOnce(&Pipeline) {
    move |s: &Pipeline| {
        for k in 0..n {
            let part = |node: Planted, letter: &str, at: usize| {
                s.add(node).named(&format!("{letter}{k}")).knob("id", f64::from((4 * k + at) as u32))
            };
            let producer = |node: Planted, letter: &str, at: usize| {
                part(node, letter, at).knob("held", f64::from(u8::from(held)))
            };
            let (a, b) = (producer(Planted::Source, "a", 0), producer(Planted::One, "b", 1));
            let (c, r) = (producer(Planted::One, "c", 2), part(Planted::One, "r", 3));
            b.read(In::r#in, a.out(Out::out)).asynchronous();
            c.read(In::r#in, b.out(Out::out)).asynchronous();
            r.read(In::r#in, c.out(Out::out)).asynchronous();
            s.output(r.out(Out::out)).named(&format!("r{k}"));
        }
    }
}

/// Every producer's first run held where it is, as many are under way as the machine has cores and
/// no more, though more are ready; so no producer has a thread of its own. (How many threads ran
/// them in the end is no measure of it: where a step waits, as on a caller dropping a pipeline
/// beside, its core is another thread's meanwhile, and one more may be started.)
#[test]
fn chains_of_three_producers_run_without_a_thread_each() {
    let cores = mr_core::cores::Pool::machine().size();
    // More producers than cores.
    let n = cores / 3 + 1;
    let seen = Seen::new(0);
    let mut p = planted(&seen, chains(n, true), false);
    // The caller's own runs are over as it looks.
    let under_way = || seen.under_way.load(Ordering::SeqCst);
    until(&mut p, "a core ran no producer", || under_way() >= cores);
    for _ in 0..50 {
        values(&mut p).unwrap();
        assert!(under_way() <= cores, "{} of {} producers run at once on {cores} cores", under_way(), 3 * n);
    }
    seen.let_.store(u64::MAX, Ordering::SeqCst);
    until(&mut p, "a chain stopped", || (0..n).all(|k| seen.runs_of(4 * k as u32 + 2) >= 5));
    drop(p);
    let me = std::thread::current().id();
    // The nodes of a chain, by their places in it, that ran on the caller's thread or on others.
    let on = |callers: bool| -> HashSet<u32> {
        let by = seen.by.lock().unwrap();
        by.iter().filter(|b| (b.1 == me) == callers).map(|b| b.0 % 4).collect()
    };
    assert_eq!(on(true), HashSet::from([3]), "the caller's section alone runs where the caller asks");
    assert_eq!(on(false), HashSet::from([0, 1, 2]));
    // Deterministic, on none but the caller's.
    let seen = Seen::new(0);
    let mut p = planted(&seen, chains(1, false), true);
    (0..10).for_each(|_| drop(values(&mut p).unwrap()));
    assert!(seen.runs_of(2) >= 5);
    assert!(seen.by.lock().unwrap().iter().all(|b| b.1 == me));
}

#[test]
fn a_part_runs_only_once_its_inputs_are_there() {
    for deterministic in [false, true] {
        // The gate is a part of its own, which needs the source's value.
        let seen = Seen::new(if deterministic { u64::MAX } else { 0 });
        let mut p = planted(&seen, |s: &Pipeline| {
            let s_2 = s.add(Planted::Source).named("s").knob("id", 0).knob("held", 1);
            let r = s.add(Planted::One).named("r").knob("id", 1);
            r.read(In::r#in, s_2.out(Out::out)).asynchronous().gate(Gate::default().knob("latency", 0));
            s.output(r.out(Out::out)).named("r");
        }, deterministic);
        let traffic = p.traffic();
        if !deterministic {
            until(&mut p, "the source never ran", || seen.under_way.load(Ordering::SeqCst) == 1);
            for _ in 0..50 {
                assert_eq!(values(&mut p).unwrap()[0] / 1000, 0, "a value came from a run under way");
            }
            assert_eq!(traffic.taken(), 0, "the gate ran with nothing to carry");
            seen.let_.store(u64::MAX, Ordering::SeqCst);
        }
        let (mut got, mut crossed) = (vec![], HashSet::new());
        let start = Instant::now();
        while got.len() < 5 {
            assert!(start.elapsed() < Duration::from_secs(60), "no value came: {got:?}");
            let before = traffic.taken();
            let given = values(&mut p).unwrap()[0] / 1000;
            got = seen.arrived(1);
            // A value held stays: what the run gave is the last that arrived.
            assert_eq!(given, got.last().copied().unwrap_or(0));
            // Taken from the edge as often as a new one was read.
            assert_eq!(p.arrived().iter().map(|a| a.1).sum::<u64>(), got.len() as u64, "{got:?}");
            crossed.insert(traffic.taken() - before);
        }
        assert_eq!(got, [1, 2, 3, 4, 5], "each value once, in order");
        // An ask in which the gate had no value sent nothing, any other one value whole.
        crossed.remove(&0);
        assert!(!deterministic || crossed.len() == 1, "{crossed:?} bytes crossed an ask");
    }
}

fn two_into_one(s: &Pipeline) {
    let c = s.add(Planted::Source).named("c").knob("id", 0);
    let a = s.add(Planted::One).named("a").knob("id", 1);
    let b = s.add(Planted::Source).named("b").knob("id", 2);
    let r = s.add(Planted::Two).named("r").knob("id", 3);
    a.read(In::r#in, c.out(Out::out)).asynchronous();
    r.read(In::a, a.out(Out::out)).asynchronous();
    r.read(In::b, b.out(Out::out)).asynchronous().knob("waiting", 2);
    s.output(r.out(Out::out)).named("r");
}

#[test]
fn a_deterministic_schedule_gives_the_same_order_twice() {
    let run = || {
        let seen = Seen::new(0);
        let mut p = planted(&seen, two_into_one, true);
        let gave: Vec<Vec<u32>> = (0..20)
            .map(|_| {
                let gave = values(&mut p).unwrap();
                let runs = seen.runs().len();
                assert!(p.settled());
                std::thread::yield_now();
                assert_eq!(seen.runs().len(), runs, "a part ran between two asks");
                gave
            })
            .collect();
        (gave, seen.runs())
    };
    let (gave, order) = run();
    assert!((0..4).all(|id| order.iter().filter(|r| r.0 == id).count() >= 10), "a part hardly ran: {order:?}");
    for _ in 0..5 {
        assert_eq!(run(), (gave.clone(), order.clone()));
    }
}

#[test]
fn a_cycle_of_asynchronous_edges_does_not_wait_on_itself() {
    for deterministic in [false, true] {
        let seen = Seen::new(0);
        let text = |s: &Pipeline| {
            let a = s.add(Planted::One).named("a").knob("id", 0);
            let b = s.add(Planted::One).named("b").knob("id", 1);
            let r = s.add(Planted::One).named("r").knob("id", 2);
            b.read(In::r#in, a.out(Out::out)).asynchronous();
            a.read(In::r#in, b.out(Out::out)).asynchronous();
            r.read(In::r#in, a.out(Out::out)).asynchronous();
            s.output(r.out(Out::out)).named("r");
        };
        let mut p = planted(&seen, text, deterministic);
        until(&mut p, "the cycle stopped", || seen.runs_of(0) >= 10 && seen.runs_of(1) >= 10);
        let took = |id: u32| -> Vec<u32> { seen.runs().iter().filter(|r| r.0 == id).map(|r| r.1 / 1000).collect() };
        assert!(took(0)[0] == 0 || took(1)[0] == 0, "the first to run found a value");
        let came = [0, 1].map(|id| seen.arrived(id));
        assert!(came.iter().all(|c| c.len() >= 5 && c.windows(2).all(|w| w[0] < w[1])), "{came:?}");
        // `b` runs for `a` alone, which misses none; `a` for the caller too.
        assert!(came[0].iter().copied().eq(1..=came[0].len() as u32), "{came:?}");
    }
}

/// Both begun on nothing before either ended, each has a value waiting for the other and one for
/// the caller: nobody wants more, so both stand. The caller's next asking takes one, and both go
/// on.
#[test]
fn a_cycle_each_of_which_waits_to_be_wanted_goes_on_as_the_caller_asks() {
    let seen = Seen::new(0);
    let mut p = planted(&seen, |s: &Pipeline| {
        let instance = |name: &str, id: i32| s.add(Planted::One).named(name).knob("id", id);
        let (a, b, r) = (instance("a", 0).knob("held", 1), instance("b", 1).knob("held", 1), instance("r", 2));
        b.read(In::r#in, a.out(Out::out)).asynchronous();
        a.read(In::r#in, b.out(Out::out)).asynchronous();
        r.read(In::r#in, a.out(Out::out)).asynchronous();
        s.output(r.out(Out::out)).named("r");
    }, false);
    // One asking starts `a`, and `b` is wanted by it.
    values(&mut p).unwrap();
    until(&mut p, "only one of the two began", || seen.under_way.load(Ordering::SeqCst) == 2);
    seen.let_.store(u64::MAX, Ordering::SeqCst);
    let start = Instant::now();
    while !p.settled() {
        assert!(start.elapsed() < Duration::from_secs(30), "they never stood");
        std::thread::yield_now();
    }
    assert_eq!((seen.runs_of(0), seen.runs_of(1)), (1, 1));
    until(&mut p, "the cycle stopped", || seen.runs_of(0) >= 10 && seen.runs_of(1) >= 10);
}

#[test]
fn a_failing_producer_fails_the_pipeline() {
    let text = |s: &Pipeline| {
        let s_2 = s.add(Planted::Source).named("s").knob("id", 0).knob("crash_at", 3);
        let b = s.add(Planted::One).named("b").knob("id", 1);
        let r = s.add(Planted::One).named("r").knob("id", 2);
        b.read(In::r#in, s_2.out(Out::out)).asynchronous();
        r.read(In::r#in, b.out(Out::out)).asynchronous();
        s.output(r.out(Out::out)).named("r");
    };
    let fails = |deterministic: bool| {
        let mut p = planted(&Seen::new(0), text, deterministic);
        let start = Instant::now();
        let mut asked = 0;
        let failure = loop {
            asked += 1;
            match values(&mut p) {
                Ok(_) => assert!(start.elapsed() < Duration::from_secs(60), "the crash was not shown"),
                Err(f) => break f,
            }
        };
        assert!(failure.at.starts_with("s.") && failure.reason.contains("planted crash"), "{failure}");
        assert_eq!(values(&mut p).unwrap_err(), failure);
        asked
    };
    fails(false);
    assert_eq!(fails(true), fails(true), "deterministic, at the same ask");
}

#[test]
fn dropping_the_pipeline_stops_every_task() {
    let seen = Seen::new(0);
    // Any number may wait: the producers never have to.
    let text = |s: &Pipeline| {
        let a = s.add(Planted::Source).named("a").knob("id", 0);
        let b = s.add(Planted::One).named("b").knob("id", 1);
        let r = s.add(Planted::One).named("r").knob("id", 2);
        b.read(In::r#in, a.out(Out::out)).asynchronous().knob("waiting", f64::INFINITY);
        r.read(In::r#in, b.out(Out::out)).asynchronous().knob("waiting", f64::INFINITY);
        s.output(r.out(Out::out)).named("r");
    };
    let mut p = planted(&seen, text, false);
    values(&mut p).unwrap();
    let start = Instant::now();
    while seen.runs_of(0) < 100 || seen.runs_of(1) < 100 {
        assert!(start.elapsed() < Duration::from_secs(60), "a producer waited");
        std::thread::yield_now();
    }
    drop(p);
    let runs = seen.runs().len();
    assert_eq!(seen.under_way.load(Ordering::SeqCst), 0, "a run outlived the pipeline");
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(seen.runs().len(), runs, "a part ran after its pipeline was dropped");
}
