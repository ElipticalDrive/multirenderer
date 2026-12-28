//! The scheduler: the parts a pipeline falls into at its asynchronous edges run when what they
//! need is there, on the cores there are. Producers in chains, more of them than the machine has
//! cores, run no more at once than there are cores, and none on the caller's thread; every value
//! arrives once, oldest first. A part that needs a value (made only of a gate) does not run while the producer
//! it reads is held, however often the caller asks, and runs once a value. With the option
//! `deterministic` every part runs on the caller's thread and two compilations of one pipeline (two
//! producers feeding one reader, one of them fed by a third) run their parts in the same order
//! and give the same values; nothing runs between two asks. Two producers reading each other
//! asynchronously go on, neither waiting for the other, in both schedules; where each has a value
//! waiting for the other and for the caller they stand, and go on as the caller asks. A producer
//! that crashes fails the pipeline naming its node, deterministic at the same ask each time.
//! Dropping a pipeline whose producers never have to wait ends the run under way and starts no
//! other. A node may ask to be called ([`mr_core::Timer`]): it is, with nothing new for it and nobody
//! wanting its value, one call at a time, also once a pipeline handed took over; and while it waits
//! for that call it is called for something new to read alone, never because its reader has room or
//! another node of its section runs; dropped or started
//! over, a pipeline calls for nothing asked before; the caller is told what its own section asks;
//! and where no node asks no thread waits by the clock.
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use mr_core::{
    Access, Node, Domain, DynInstance, Failure, FnDecl, Io, KnobDecl, Library, Options, OutputRole,
    Port, PortRole, CompiledPipeline, Read, Stored, Timer,
};
use mr_core::pipeline::{Gate, Pipeline};
use mr_testing::built;

mr_core::roles! { in { a, b, r#in, steps } out { out, steps } }

mr_core::parts! { Planted { Source = "source", One = "one", Two = "two", Clock = "clock", Hears = "hears", Steps = "steps", Sums = "sums" } }

impl mr_core::GivesEdge<{ Out::out as usize }> for Out {
    type Edge = Vec<u32>;
}

impl mr_core::GivesEdge<{ Out::steps as usize }> for Out {
    type Edge = Steps;
}

impl mr_core::TakesEdge<{ In::r#in as usize }> for In {
    type Edge = Vec<u32>;
}

impl mr_core::TakesEdge<{ In::steps as usize }> for In {
    type Edge = Steps;
}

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

fn planted(seen: &Arc<Seen>, code: impl FnOnce(&Pipeline), deterministic: bool) -> CompiledPipeline {
    let mut lib: Library = mr_parts::library();
    lib.nodes_mut().extend([("source", step(seen, &[])), ("one", step(seen, &["in"])), ("two", step(seen, &["a", "b"]))]);
    let options = Options { deterministic, ..Options::default() };
    // Its outputs arrive together: their readers are the caller's section.
    let mut g = built(code);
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

/// What a planted node asks of its timer, and in which of its calls.
#[derive(Clone, Copy)]
enum Asks {
    /// An interval, in the first.
    Every(Duration),
    /// One call more after a time, in each of the first so many.
    After(Duration, u32),
}

/// What the calls of a planted clock did.
struct Told {
    asks: Asks,
    /// Whether it asks at all.
    asking: AtomicBool,
    calls: AtomicUsize,
    under_way: AtomicUsize,
    /// What a node reading something read, per call.
    heard: Mutex<Vec<u32>>,
}

impl Told {
    fn new(asks: Asks) -> Arc<Told> {
        Arc::new(Told { asks, asking: AtomicBool::new(true), calls: AtomicUsize::new(0), under_way: AtomicUsize::new(0), heard: Mutex::default() })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    /// Waits, asking the pipeline for nothing, until so many calls were made (60 s bound a hang).
    fn until(&self, calls: usize) {
        let start = Instant::now();
        while self.calls() < calls {
            assert!(start.elapsed() < Duration::from_secs(60), "{} calls of {calls}", self.calls());
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Counts its calls and gives the count, reading nothing.
struct Clock(Arc<Told>, u32);

#[mr_macros::functions]
impl Clock {
    #[function(gives = Out::out)]
    pub fn tick(&mut self, timer: &Timer) -> Vec<u32> {
        let told = &self.0;
        assert_eq!(told.under_way.fetch_add(1, Ordering::SeqCst), 0, "two calls at once");
        self.1 += 1;
        if told.asking.load(Ordering::SeqCst) {
            match told.asks {
                Asks::Every(interval) if self.1 == 1 => timer.every(interval.as_secs_f64()),
                Asks::After(wait, most) if self.1 <= most => timer.after(wait.as_secs_f64()),
                _ => {}
            }
        }
        // Some calls last longer than what is asked for.
        if self.1.is_multiple_of(4) {
            std::thread::sleep(3 * BEAT);
        }
        told.calls.fetch_add(1, Ordering::SeqCst);
        told.under_way.fetch_sub(1, Ordering::SeqCst);
        vec![self.1]
    }
}

/// Notes what it reads in each call, and asks once for a call an hour from then on.
struct Hears(Arc<Told>, u32);

#[mr_macros::functions]
impl Hears {
    #[function(gives = Out::out)]
    #[allow(clippy::ptr_arg)] // The value the edge carries.
    pub fn hear(&mut self, r#in: &Vec<u32>, timer: &Timer) -> Vec<u32> {
        self.1 += 1;
        timer.every(HOUR.as_secs_f64());
        self.0.heard.lock().unwrap().push(r#in.first().copied().unwrap_or(0));
        self.0.calls.fetch_add(1, Ordering::SeqCst);
        vec![self.1]
    }
}

/// Changes: numbers to add.
pub struct Steps(Vec<u32>);

fn steps(name: &'static str) -> Port {
    let words = |v: &mr_core::Value| v.downcast_ref::<Steps>().expect("steps").0.clone();
    Port::of::<Steps>(name).stored(Stored::new(1, words, |w, _, _| Box::new(Steps(w.to_vec())))).changes(mr_core::end_to_end)
}

/// Gives the change of one in each call, asking for the next an hour later.
struct Stepping(Arc<Told>);

#[mr_macros::functions]
impl Stepping {
    #[function(gives = Out::steps)]
    pub fn step(&mut self, timer: &Timer, anew: &mr_core::Anew) -> Steps {
        if anew.is() {
            return Steps(vec![self.0.calls.load(Ordering::SeqCst) as u32]);
        }
        timer.every(HOUR.as_secs_f64());
        self.0.calls.fetch_add(1, Ordering::SeqCst);
        Steps(vec![1])
    }
}

/// Adds up the changes it reads.
#[derive(Default)]
struct Sums(u32);

#[mr_macros::functions]
impl Sums {
    #[function(gives = Out::out)]
    pub fn sum(&mut self, steps: &Steps) -> Vec<u32> {
        self.0 += steps.0.iter().sum::<u32>();
        vec![self.0]
    }
}

const HOUR: Duration = Duration::from_secs(3600);

const BEAT: Duration = Duration::from_millis(4);

fn clocked(told: &Arc<Told>) -> Library {
    let mut lib = mr_parts::library();
    let native = lib.native_apis()[0];
    let of = told.clone();
    let clock = mr_core::node_maker(move || {
        let told = of.clone();
        let node = Node {
            outputs: vec![numbers("out")],
            doc: "A planted clock.",
            ..Node::new(mr_core::instance_maker(move |_| Box::new(Clock(told.clone(), 0))))
        };
        node.formed(Clock::forms(), native, None)
    });
    let of = told.clone();
    let hears = mr_core::node_maker(move || {
        let told = of.clone();
        let node = Node {
            inputs: vec![numbers("in")],
            outputs: vec![numbers("out")],
            doc: "A planted node waiting for a call as it reads.",
            ..Node::new(mr_core::instance_maker(move |_| Box::new(Hears(told.clone(), 0))))
        };
        node.formed(Hears::forms(), native, None)
    });
    let of = told.clone();
    let stepping = mr_core::node_maker(move || {
        let told = of.clone();
        let node = Node {
            outputs: vec![steps("steps")],
            doc: "A planted giver of changes.",
            ..Node::new(mr_core::instance_maker(move |_| Box::new(Stepping(told.clone()))))
        };
        node.formed(Stepping::forms(), native, None)
    });
    let sums = mr_core::node_maker(move || {
        let node = Node {
            inputs: vec![steps("steps")],
            outputs: vec![numbers("out")],
            doc: "A planted reader of changes.",
            ..Node::new(mr_core::instance_maker(|_| Box::new(Sums::default())))
        };
        node.formed(Sums::forms(), native, None)
    });
    let seen = Seen::new(0);
    lib.nodes_mut().extend([("clock", clock), ("hears", hears), ("steps", stepping), ("sums", sums)]);
    lib.nodes_mut().extend([("one", step(&seen, &["in"])), ("two", step(&seen, &["a", "b"])), ("source", step(&seen, &[]))]);
    lib
}

/// `node` on a core of its own, read at its own pace by a node of the caller's section; `through`:
/// by way of another, in its section.
fn read_from(node: Planted, through: bool) -> mr_core::BuiltPipeline {
    built(|s| {
        let own = s.unit(&["cpu"]).cores(1).named("own");
        let mut out = s.add(node).named("t").within(own).out(Out::out);
        if through {
            let by = s.add(Planted::One).named("by").within(own);
            by.read(In::r#in, out);
            out = by.out(Out::out);
        }
        let r = s.add(Planted::One).named("r");
        r.read(In::r#in, out).asynchronous();
        s.output(r.out(Out::out)).named("r");
    })
}

fn compiled(pipeline: &mr_core::BuiltPipeline, told: &Arc<Told>, options: Options) -> CompiledPipeline {
    CompiledPipeline::compile_with(pipeline, &clocked(told), options).unwrap_or_else(|e| panic!("{e:?}"))
}

/// How often a thread of the unit `own` waited by the clock.
fn timed_waits(p: &CompiledPipeline) -> u64 {
    p.ran_on().iter().find(|r| r.units.contains(&"own".to_string())).expect("the unit ran something").timed_waits
}

/// Waits until none of `p`'s sections has anything to do (60 s bound a hang).
fn rests(p: &CompiledPipeline) {
    let start = Instant::now();
    while !p.settled() {
        assert!(start.elapsed() < Duration::from_secs(60), "it never rested");
        std::thread::yield_now();
    }
}

/// Asked for values once, the pipeline wants no more than one more: the calls after are the
/// timer's. What a slow reader has not taken is replaced, and said so.
#[test]
fn a_node_is_called_at_its_interval_with_nothing_new() {
    let told = Told::new(Asks::Every(BEAT));
    let mut p = compiled(&read_from(Planted::Clock, false), &told, Options::default());
    values(&mut p).unwrap();
    told.until(20);
    assert!(timed_waits(&p) > 0);
    assert!(p.replaced().iter().any(|(node, n)| node == "t" && *n > 0), "{:?}", p.replaced());
    assert!(p.edges().iter().any(|e| e.replaces), "the edge says that values may be replaced");
    // The pipeline handed holds another node in the clock's section, which counts on and asks no
    // more: what it asked goes on.
    p.take_pipeline(&read_from(Planted::Clock, true));
    let start = Instant::now();
    loop {
        values(&mut p).unwrap();
        match p.took_pipeline() {
            Some(took) => break took.unwrap(),
            None => assert!(start.elapsed() < Duration::from_secs(60), "it never took over"),
        }
    }
    told.until(told.calls() + 20);
}

/// Its reader takes each value at once and has room for the next: the clock is called for each time
/// due and for nothing else, however quick the reader or slow the machine.
#[test]
fn a_node_waiting_for_its_time_is_not_called_for_a_reader_with_room() {
    let told = Told::new(Asks::Every(HOUR));
    let mut p = compiled(&read_from(Planted::Clock, false), &told, Options::default());
    for _ in 0..50 {
        values(&mut p).unwrap();
        rests(&p);
    }
    assert_eq!(told.calls(), 1, "nothing was due");
    // Handed another pipeline, which goes on with it, as nothing it reads is new.
    p.take_pipeline(&read_from(Planted::Clock, true));
    let start = Instant::now();
    loop {
        values(&mut p).unwrap();
        match p.took_pipeline() {
            Some(took) => break took.unwrap(),
            None => assert!(start.elapsed() < Duration::from_secs(60), "it never took over"),
        }
    }
    for _ in 0..50 {
        values(&mut p).unwrap();
        rests(&p);
    }
    assert_eq!(told.calls(), 1, "nothing was due after the pipeline handed took over");
    let told = Told::new(Asks::Every(BEAT));
    let start = Instant::now();
    let mut p = compiled(&read_from(Planted::Clock, false), &told, Options::default());
    while told.calls() < 20 {
        values(&mut p).unwrap();
        let calls = told.calls();
        // The first asked; since, no more beats were due than the time holds.
        assert!(calls <= 1 + (start.elapsed().as_nanos() / BEAT.as_nanos()) as usize, "{calls} calls in {:?}", start.elapsed());
        assert!(start.elapsed() < Duration::from_secs(60), "{calls} calls");
    }
}

/// Beside it in its section a node that never asked runs as its reader has room; the one waiting is
/// not called with it, and what it gave stands. So with unchanged work done again too, and in the
/// caller's own section.
#[test]
fn a_node_waiting_for_its_time_is_not_called_for_another_of_its_section() {
    for (apart, skips) in [(true, true), (true, false), (false, true), (false, false)] {
        let told = Told::new(Asks::Every(HOUR));
        let pipeline = built(|s| {
            let own = s.unit(&["cpu"]).cores(1).named("own");
            let both = s.add(Planted::Two).named("both");
            both.read(In::a, s.add(Planted::Clock).named("t").out(Out::out));
            both.read(In::b, s.add(Planted::Source).named("source").out(Out::out));
            let mut out = both.out(Out::out);
            if apart {
                let r = s.add(Planted::One).named("r");
                r.read(In::r#in, out).asynchronous();
                out = r.out(Out::out);
                both.within(own);
            }
            s.output(out).named("r");
        });
        let lib = clocked(&told);
        let pipeline = if skips { pipeline } else { mr_testing::without(&pipeline, &lib, mr_core::compile::SKIP_UNCHANGED.name) };
        let mut p = CompiledPipeline::compile_with(&pipeline, &lib, Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
        let mut last = 0;
        for _ in 0..20 {
            last = values(&mut p).unwrap()[0];
            rests(&p);
        }
        assert_eq!(told.calls(), 1, "apart {apart}, skips {skips}");
        if !apart {
            // Read ten times: the clock's one, and the 20 runs of the source.
            assert_eq!(last, (10 + 20) * 1000 + 20, "skips {skips}");
        } else {
            assert!(last / 1000 > 5, "the node beside it stood: {last}");
        }
    }
}

/// Its time an hour off, a node is called once for each value that arrives, and not again for one
/// it has read.
#[test]
fn a_node_waiting_for_its_time_is_called_for_what_is_new() {
    let told = Told::new(Asks::Every(HOUR));
    let pipeline = built(|s| {
        let hears = s.add(Planted::Hears).named("hears");
        hears.read(In::r#in, s.add(Planted::Source).named("source").out(Out::out)).asynchronous();
        let r = s.add(Planted::One).named("r");
        r.read(In::r#in, hears.out(Out::out)).asynchronous();
        s.output(r.out(Out::out)).named("r");
    });
    let mut p = compiled(&pipeline, &told, Options::default());
    for _ in 0..30 {
        values(&mut p).unwrap();
        rests(&p);
    }
    let heard = told.heard.lock().unwrap().clone();
    assert!(heard.len() > 5, "{heard:?}");
    assert!(heard.windows(2).all(|w| w[1] == w[0] + 1), "each once, in order: {heard:?}");
}

/// Nor for one given again as it was: beside the clock it reads, in that one's section, a node runs
/// each time, and what the clock gave stands. So with unchanged work done again too, however many
/// values may wait between them, and through gates, which it crossed as it was new.
#[test]
fn a_node_waiting_for_its_time_is_not_called_for_a_value_kept() {
    for (skips, most, gates) in [(true, 1, 0), (false, 1, 0), (true, 3, 0), (true, 1, 1), (false, 1, 1), (true, 3, 2)] {
        let told = Told::new(Asks::Every(HOUR));
        let pipeline = built(|s| {
            let clock = s.add(Planted::Clock).named("t");
            let both = s.add(Planted::Two).named("both");
            both.read(In::a, clock.out(Out::out));
            both.read(In::b, s.add(Planted::Source).named("source").out(Out::out));
            let hears = s.add(Planted::Hears).named("hears");
            let mut edge = hears.read(In::r#in, clock.out(Out::out)).asynchronous().knob("waiting", most);
            for _ in 0..gates {
                edge = edge.gate(Gate::default().knob("latency", 0));
            }
            for (name, out) in [("r", both.out(Out::out)), ("heard", hears.out(Out::out))] {
                let r = s.add(Planted::One).named(name);
                r.read(In::r#in, out).asynchronous();
                s.output(r.out(Out::out)).named(name);
            }
        });
        let lib = clocked(&told);
        let pipeline = if skips { pipeline } else { mr_testing::without(&pipeline, &lib, mr_core::compile::SKIP_UNCHANGED.name) };
        let mut p = CompiledPipeline::compile_with(&pipeline, &lib, Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
        for _ in 0..30 {
            values(&mut p).unwrap();
            rests(&p);
        }
        // It may have begun on nothing, before the first arrived.
        let heard: Vec<u32> = told.heard.lock().unwrap().iter().copied().skip_while(|v| *v == 0).collect();
        assert_eq!(heard, [1], "skips {skips}, {most} may wait, {gates} gates");
        // Nor did the one beside it stand.
        assert!(values(&mut p).unwrap()[0] / 1000 % 1000 > 5, "skips {skips}, {most} may wait, {gates} gates");
    }
}

/// The changes a node gave are given once: while it waits, its reader in the same section, run for
/// another node there, reads none.
#[test]
fn a_node_waiting_for_its_time_gives_its_changes_once() {
    for skips in [true, false] {
        let told = Told::new(Asks::Every(HOUR));
        let pipeline = built(|s| {
            let both = s.add(Planted::Two).named("both");
            let sums = s.add(Planted::Sums).named("sums");
            sums.read(In::steps, s.add(Planted::Steps).named("steps").out(Out::steps));
            both.read(In::a, sums.out(Out::out));
            both.read(In::b, s.add(Planted::Source).named("source").out(Out::out));
            s.output(both.out(Out::out)).named("r");
        });
        let lib = clocked(&told);
        let pipeline = if skips { pipeline } else { mr_testing::without(&pipeline, &lib, mr_core::compile::SKIP_UNCHANGED.name) };
        let mut p = CompiledPipeline::compile_with(&pipeline, &lib, Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
        for run in 1..=10 {
            assert_eq!(values(&mut p).unwrap(), [(10 + run) * 1000 + run], "skips {skips}");
        }
        assert_eq!(told.calls(), 1);
    }
}

#[test]
fn a_node_is_called_once_for_each_time_it_asked_for() {
    let told = Told::new(Asks::After(BEAT, 5));
    let mut p = compiled(&read_from(Planted::Clock, false), &told, Options::default());
    values(&mut p).unwrap();
    told.until(6);
    rests(&p);
    // One more where the caller took a value as it asked.
    assert!((6..=7).contains(&told.calls()), "{} calls", told.calls());
}

#[test]
fn without_a_timer_no_thread_waits_by_the_clock() {
    let told = Told::new(Asks::Every(BEAT));
    let mut p = compiled(&read_from(Planted::Source, false), &told, Options::default());
    for _ in 0..20 {
        values(&mut p).unwrap();
        rests(&p);
    }
    assert_eq!((timed_waits(&p), p.next_due()), (0, None));
}

/// One call is pending as the pipeline starts over or ends. Started over, the node asks for none:
/// it is called for what is wanted of it, then no more.
#[test]
fn what_was_asked_before_a_restart_or_a_drop_calls_nobody() {
    let told = Told::new(Asks::Every(BEAT));
    let mut p = compiled(&read_from(Planted::Clock, false), &told, Options::default());
    values(&mut p).unwrap();
    told.until(5);
    told.asking.store(false, Ordering::SeqCst);
    p.restart().unwrap();
    values(&mut p).unwrap();
    rests(&p);
    let calls = told.calls();
    std::thread::sleep(10 * BEAT);
    assert_eq!(told.calls(), calls, "called for what was asked before the restart");
    told.asking.store(true, Ordering::SeqCst);
    p.restart().unwrap();
    values(&mut p).unwrap();
    told.until(calls + 5);
    drop(p);
    let calls = told.calls();
    assert_eq!(told.under_way.load(Ordering::SeqCst), 0, "a call outlived the pipeline");
    std::thread::sleep(10 * BEAT);
    assert_eq!(told.calls(), calls, "called after its pipeline was dropped");
}

/// The caller runs its own section: it is told when, and a restart asks for nothing.
#[test]
fn the_caller_is_told_when_its_own_section_is_to_be_called() {
    let told = Told::new(Asks::Every(BEAT));
    let pipeline = built(|s| {
        s.output(s.add(Planted::Clock).named("t").out(Out::out)).named("t");
    });
    let mut p = compiled(&pipeline, &told, Options::default());
    assert_eq!(p.next_due(), None);
    values(&mut p).unwrap();
    let first = p.next_due().expect("asked");
    std::thread::sleep(first.saturating_duration_since(Instant::now()));
    assert_eq!(told.calls(), 1, "nobody but the caller calls it");
    assert_eq!(values(&mut p).unwrap(), [2]);
    assert!(p.next_due().expect("asked again and again") > first);
    p.restart().unwrap();
    assert_eq!(p.next_due(), None);
}

/// Deterministic, no clock is looked at: a clock is called once each time the caller asks.
#[test]
fn a_deterministic_schedule_calls_as_the_caller_asks() {
    let told = Told::new(Asks::Every(Duration::from_secs(3600)));
    let options = Options { deterministic: true, ..Options::default() };
    let mut p = compiled(&read_from(Planted::Clock, false), &told, options);
    for asked in 1..=5 {
        values(&mut p).unwrap();
        assert_eq!(told.calls(), asked);
    }
}
