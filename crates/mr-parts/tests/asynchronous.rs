//! Asynchronous edges (`async`), streaming from a source. Every edge of a pipeline marked
//! asynchronous in turn: one into an input that does not declare it takes one is refused as a
//! mismatch of types, one the system cannot run yet is refused saying so, one between two nodes
//! makes its source a section of its own, whose values the runs show in order, none replaced,
//! and once settled the newest, and the world source's edge streams: its producer runs beside the
//! caller's section, and each run shows the
//! world as the plain pipeline showed it after as many of the source's values as have arrived
//! (each value in one run), an empty world before the first; on the CPU, the GPU and across.
//! A slow producer never holds the run up (runs end while its run is held); a change asked
//! of a producer whose thread then dies is answered; a producer set faster than it runs
//! delivers; a producer that crashes fails the pipeline, naming
//! its node; a knob of a producer's node is changed between its runs. A source joined to the
//! pipeline's outputs is produced by the caller's section: each run's input is the value the
//! source made in the run before, the empty value in the first, as over the same edge marked late,
//! a change of the image's size too. Planted open functions whose type states no empty value are
//! a type mismatch on an asynchronous edge; with one, each value arrives as the open functions
//! over the state of the source and of the node they call as the producer's run ended, made
//! again in the reading pipeline (natively and compiled into a reader on the GPU), the empty
//! value in a run with none; the same values with the asynchronous edge gated (latency 0
//! and 5 ms), the called edge gated, or both. Planted open functions reading a stored value
//! (also calling others): the value crosses beside the nodes' words and what arrives gives
//! what the producer's run gave, natively and on the GPU, asynchronously, gated, with the
//! value's own edge gated, the value read by two nodes; through a gate in the reader's run
//! (latency 0 and 2 ms) each run gives the ungated value; every piece lost, the run is made or
//! fails contained. No input of the library takes open functions asynchronously.
//!
//! A producer takes asynchronous edges as the caller's section does: with a planted node instance
//! `relay` between the world source and its reader (taking what the reader takes, giving what the
//! source gives), every pair of edges marked asynchronous is refused or streams, and the pair
//! through the relay streams, the relay's producer reading the world's: each run shows the world as
//! the plain pipeline did after some number of the source's values, never fewer than before and
//! never more than have arrived, an empty world before the first. The world's producer crashing
//! fails the pipeline naming its node, through the relay's; its knob reaches it; the relay reading
//! itself runs. A cycle of two planted producers `tick` and a tick feeding itself run without
//! hanging: each run of a producer takes the oldest value of the other waiting for it, none
//! twice, oldest first; the one the other alone reads has each of its values taken.
//! An input node read by a producer: the value the caller sets reaches every later run. The
//! world input of the plain pipeline, any number waiting, streams to the storage. Elsewhere each
//! reader of the pipelines' world input that takes an asynchronous edge reads a planted node
//! instance `world` in its place (the nodes this test builds itself keep the names it gave them:
//! world, relay, q, k, b; the nodes of a loaded pipeline are found by the pipeline's shape)
//! standing in for a loader of the test world (24 edits a value); its other readers read the input.
//! A slow producer reading the caller's section's value never holds the run: with one value let
//! wait it sees them in order with gaps, each given value replaced (counted), taken or waiting;
//! with any number every value once in order, none replaced; what it gives reaches the caller's
//! section.
//!
//! How many finished values may wait on an edge is its knob `waiting`: with no run taking
//! them, the producer finishes exactly that many (one by default) and waits, and any number
//! with `inf`; every value then arrives once, in order, a run taking every one waiting (the
//! world's volume is changes, joined); a producer reading a producer is bounded alike. One output
//! of a planted source read by two inputs of the caller's section and by a producer, whose output
//! the caller's section reads: no reading section gets a value twice, and each gets them oldest
//! first, both inputs of the caller's section the same in the same run; the source runs while
//! either part has room, the smallest bound of a part's edges holding, and stops with the newest
//! values waiting for each, as many as it lets, the rest counted; a slow reading producer holds
//! neither the run nor the source. A knob the edge's timing does not declare, and a value that is
//! no such number, are refused with the reason.
//!
//! A planted type stating that its values are changes: a reader slower than its source takes
//! every value waiting in one run, in order, the source finishing as many as may wait again
//! (any other type: the oldest, room for one); an output of changes another part makes gives
//! the empty value in a run in which none arrived (any other: the last again); long work asking
//! whether a newer value waits stops once one does, work not asking finishes. Pipelines are
//! configured only by node instance ids; no node is named.
//!
//! A pipeline restarted gives in its runs what one that never ran does, whatever ran before.
//!
//! What one section makes on a device and another reads there crosses as the buffer it is in: read
//! back by nobody, and written again only once the last reader let it go. A unit run again because
//! something in it outgrew its room calls late open functions over the state its run began with.
use mr_core::scoring::Bench;
use mr_testing::{around::around, compiled, run_at, run_stored};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mr_parts::passed;
use mr_parts::image::Image;
use mr_testing::planted::within;
use mr_core::EdgeFn;
use mr_core::pipeline::{Edge, End, Gate, NodeInstance, InstanceSpec, Part as _, Pipeline, Timing};
use mr_core::{
    Role as _, Access, Node, Domain, DynInstance, EdgeHow, FnDecl, BuiltPipeline, InputElement,
    InputRole, Io, KnobDecl, Knobs, Library, Options, OutputRole, Port, PortRole, CompiledPipeline, Read,
    Stored, Write, Why,
};
use mr_testing::{built, edge_mut, instance_mut, on_gpu, placed};

mr_core::roles! { in { r#in, b, f, n, seen, levels, beside, readings } out { out, f, g, shown, levels, readings } }

mr_core::parts! {
    Planted {
        Number = "number", SomePart = "some_part", Take = "take", Added = "added", Note = "note",
        Two = "two", Step = "step", Free = "free", Show = "show", Pass = "pass",
        Readings = "planted_source", Shows = "shows", Base = "base", Give = "give", Count = "count",
        Reads = "reads", Tick = "tick", KeptShows = "kept_shows", Kept = "planted_kept",
        BaseNw = "base_nw", TickingFed = "ticking_fed", TickingNw = "ticking_nw",
        Ticking = "ticking", Patched = "patched", Tell = "tell", Hear = "hear", Mix = "mix",
        Sums = "sums", Halts = "halts",
    }
}

const SCREEN: [u32; 2] = [80, 50];
/// Values of the source each streaming run waits for.
const VALUES: u64 = 5;
const NAMES: [&str; 5] = [
    "plain",
    "plain walk.place=gpu prim.place=gpu shade.place=gpu",
    "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu",
    "faces.rs",
    "faces raster.place=gpu shade.place=gpu",
];

/// An asynchronous edge as it comes out unless it says otherwise.
const ONE_WAITS: EdgeHow = EdgeHow::Asynchronous { waiting: Some(1) };

/// Whether `instance` is joined to the outputs of `g` by edges that are not asynchronous: an input
/// node joins nothing by being read, each part reading it holding it.
fn in_run(g: &BuiltPipeline, instance: &str) -> bool {
    let (mut seen, mut next) = (vec![instance.to_string()], vec![instance.to_string()]);
    while let Some(n) = next.pop() {
        if g.outputs.iter().any(|(_, e)| e.instance == n) {
            return true;
        }
        let from_input = |e: &mr_core::pipeline::EdgeSpec| g.inputs.iter().any(|i| i.name == e.from.instance);
        for e in g.edges.iter().filter(|e| !e.timing.is_asynchronous() && !from_input(e)) {
            for (a, b) in [(&e.from.instance, &e.to.instance), (&e.to.instance, &e.from.instance)] {
                if *a == n && !seen.contains(b) {
                    seen.push(b.clone());
                    next.push(b.clone());
                }
            }
        }
    }
    false
}

/// A planted source standing in for a loader of the world: each run the next value of the
/// world this pipeline feeds an input of its type with ([`mr_parts::Feeder`]), the whole world
/// first, then `edits` cells a value. Of a type of members, it gives each member (to any depth)
/// where it is held, as the feeder feeds an input's members; one the world states none of is its
/// type's empty value, as an input's is. (An input node streamed gives the value its caller set
/// last, each run: values set between two runs are not each produced; see
/// [`an_input_node_streams_to_its_reader`].)
struct Stream {
    feeder: mr_parts::Feeder,
    /// Per member held: its output, the input of the feeder it is fed at (none: the world states
    /// none), its port.
    held: Vec<(PortRole, Option<String>, Port)>,
    /// What it gave of each, in its stored form: of changes all, of others the last.
    given: Vec<Vec<Vec<u32>>>,
}

impl DynInstance for Stream {
    fn call(&mut self, _: usize, io: &mut Io) {
        let anew = io.anew().is();
        let mut values = if anew { vec![] } else { self.feeder.values(&[]) };
        for ((out, input, port), given) in self.held.iter().zip(&mut self.given) {
            let stored = port.stored.expect("a stored form");
            if anew {
                let all: Vec<&[u32]> = given.iter().map(|w| &w[..]).collect();
                let mut whole = vec![];
                port.changes.unwrap_or(mr_core::end_to_end)(&all, &mut whole);
                io.write_value(*out, (stored.download)(&whole, None, stored.held));
                continue;
            }
            let fed = input.as_ref().map(|input| {
                let k = values.iter().position(|v| &v.0 == input).expect("each member the world states fed");
                values.remove(k).2
            });
            let fed = fed.as_deref().unwrap_or(&[]);
            if port.changes.is_none() {
                given.clear();
            }
            given.push(fed.to_vec());
            io.write_value(*out, (stored.download)(fed, None, stored.held));
        }
    }
}

/// The members of `port` that are no type of members, to any depth, by path (`PART.SUB`), with
/// their ports; `port` itself (path empty) where it has no members.
fn leaves(port: &Port) -> Vec<(String, Port)> {
    let Some(parts) = port.parts.as_ref().filter(|p| p.members) else { return vec![(String::new(), port.clone())] };
    (0..parts.parts.len())
        .flat_map(|k| {
            let name = parts.parts[k].name;
            leaves(&port.member(k)).into_iter().map(move |(sub, m)| (if sub.is_empty() { name.to_string() } else { format!("{name}.{sub}") }, m))
        })
        .collect()
}

/// The planted stream of the type of input port `port`, stored as it says (as its members where
/// it has them).
fn stream(port: Port) -> Node {
    let leaves = leaves(&port);
    let mut out = Port { name: "changes", ..port.clone() };
    for (path, _) in leaves.iter().filter(|l| !l.0.is_empty()) {
        out = out.gives(String::leak(path.clone()));
    }
    let role = out.role();
    let world = mr_parts::worlds().into_iter().find(|w| w.0 == mr_testing::tests_world()).expect("the tests' world").1;
    let stated = move |path: &str| (world.feed)(path).is_some();
    Node {
        outputs: vec![out],
        knobs: vec![KnobDecl { name: "edits", doc: "cells changed each value after the first", ..Default::default() }],
        functions: vec![FnDecl {
            reads: vec![Read::State],
            writes: vec![Write::State, Write::Output { port: 0, how: mr_core::Out::Emit }],
            apis: mr_parts::library().native_apis(),
            anew: true,
            ..FnDecl::new("changes", Domain::Once)
        }],
        doc: "The test world's values, one a run.",
        ..Node::new(mr_core::instance_maker(move |k: &Knobs| {
            let input = |path: &str| if path.is_empty() { "world".to_string() } else { format!("world.{path}") };
            let fed: Vec<(String, String)> = leaves.iter().map(|(path, m)| (input(path), m.category_name())).collect();
            let mut feeder = mr_testing::feeder(&fed);
            feeder.set("world", "edits", k.get("edits")).unwrap();
            let held = leaves
                .iter()
                .filter_map(|(path, m)| {
                    let out = member_at(role, path, |o, part| k.member_written(o, part))?;
                    Some((out, stated(path).then(|| input(path)), m.clone()))
                })
                .collect::<Vec<_>>();
            Box::new(Stream { feeder, given: vec![vec![]; held.len()], held })
        }))
    }
}

/// The library with the planted stream, of the type of the plain pipeline's world input.
fn library() -> Library {
    let g = mr_testing::pipeline_fed("plain");
    let name = mr_testing::world(&g);
    let ty = g.inputs.iter().find(|i| i.name == name).unwrap().ty.clone();
    let port = mr_core::input::stored_type(&mr_parts::library(), &ty).unwrap();
    let mut lib = mr_parts::library();
    lib.nodes_mut().push(("stream", mr_core::node_maker(move || stream(port.clone()))));
    lib
}

/// The pipeline with node instance `world`, the planted stream giving 24 edits a value, in place of
/// its world input for each reader of its changes; the world input, renamed `world_fed`, stays for
/// the other readers (fed as a pipeline's inputs are).
fn pipeline(name: &str) -> BuiltPipeline {
    let mut g = mr_testing::pipeline_fed(name);
    let name = mr_testing::world(&g).to_string();
    let streamed: Vec<bool> = g.edges.iter().map(|e| e.from.instance == name && e.to.port.starts_with("changes")).collect();
    g.inputs.iter_mut().find(|i| i.name == name).unwrap().name = "world_fed".into();
    for (e, streamed) in g.edges.iter_mut().zip(streamed) {
        if streamed {
            e.from = End { instance: "world".into(), port: "changes".into() };
        } else if e.from.instance == name {
            e.from.instance = "world_fed".into();
        }
    }
    g.instances.push(InstanceSpec { id: "world".into(), node: "stream".into(), knobs: vec![("edits".into(), 24.0)], unit: None, api: None, on: vec![], by: None, of: None, choices: vec![], places: Default::default() });
    g
}

fn options() -> Options {
    Options::default()
}

/// `g` compiled; `None` where its devices cannot be opened here.
fn compile(g: &BuiltPipeline, lib: &Library) -> Option<Result<CompiledPipeline, Vec<mr_core::Invalid>>> {
    compiled(g, lib, options())
}

fn image(p: &mut CompiledPipeline) -> Image {
    run_at(p, SCREEN)
        .unwrap_or_else(|f| panic!("{f}"))
        .remove(0)
        .1
}

/// [`image`], settled: the next value of every source of a section of its own arrived.
fn settled(p: &mut CompiledPipeline) -> Image {
    mr_testing::settled_run(p, SCREEN).unwrap_or_else(|f| panic!("{f}")).remove(0).1
}

/// The values of the world that have arrived: of the planted stream `world`, or, of a world the
/// pipeline feeds, of its changes (its other parts, given whole, come at a pace of their own).
fn arrived(p: &CompiledPipeline) -> u64 {
    p.arrived()
        .iter()
        .find(|(n, _)| n == "world" || n == "world.volume")
        .map_or(0, |a| a.1)
}

/// A pipeline as its file gives it, its world input (no planted stream) fed the test world with 24
/// edits a run.
fn fed(g: &BuiltPipeline, lib: &Library) -> Option<Result<mr_parts::Fed, Vec<mr_core::Invalid>>> {
    Some(compile(g, lib)?.map(|p| {
        let mut p = mr_testing::fed(p);
        p.feeder.set(mr_testing::world(g), "edits", 24.0).unwrap();
        p
    }))
}

/// One run of `p`, its world fed first: the first image.
fn fed_image(p: &mut mr_parts::Fed) -> Image {
    let _ = mr_parts::set_size(p, SCREEN);
    let out = p.run_once().unwrap_or_else(|f| panic!("{f}"));
    mr_parts::images(&out, Some(SCREEN)).remove(0).1
}

/// Every edge of the pipelines, their world an input the pipeline's code feeds, marked asynchronous
/// in turn: refused, or streaming. The world's edge streams with any number waiting: each value the
/// caller set reaches the storage in a run of its own, so each run shows the world as the plain
/// pipeline did after as many values as have arrived, an empty world before the first, none
/// replaced. An edge between two nodes makes its source a section of its own, joined to the run by
/// no input both read: which of the world's values a run shows goes by that section's pace, so
/// what is seen is their order, and the newest of them once the section settled ([`section_streams`]).
#[test]
fn an_asynchronous_edge_streams_from_its_producer() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    for name in NAMES {
        let g = mr_testing::pipeline_fed(name);
        let Some(plain) = fed(&g, &lib) else {
            eprintln!("SKIPPED: {name}");
            continue;
        };
        let mut plain = plain.unwrap();
        let plain: Vec<Image> = (0..2 * VALUES).map(|_| fed_image(&mut plain)).collect();
        let (mut streamed, mut sections) = (0, 0);
        for k in 0..g.edges.len() {
            let edge = format!("{} -> {}", g.edges[k].from, g.edges[k].to);
            let mut with = g.clone();
            // An input the caller feeds: any number of its values may wait.
            let from_input = g.inputs.iter().any(|i| i.name == g.edges[k].from.instance);
            let knobs = if from_input { vec![("waiting".into(), f64::INFINITY)] } else { vec![] };
            with.edges[k].timing = Timing::Asynchronous { knobs };
            let mut p = match fed(&with, &lib).unwrap() {
                Ok(p) => p,
                Err(e) => {
                    assert!(
                        e.iter().all(|e| e.why == Why::TypeMismatch),
                        "{name}, {edge} async: {e:?}"
                    );
                    continue;
                }
            };
            let shown = p.edge_shown(k).unwrap();
            assert_eq!(shown.how, if from_input { EdgeHow::Asynchronous { waiting: None } } else { ONE_WAITS }, "{name}, {edge}");
            // The world before any value, or the same edge from the previous run.
            let mut late = mr_testing::before_its_world(&g, mr_testing::world(&g));
            if !mr_testing::only_asynchronous(&lib, &g, k) {
                late = g.clone();
                late.edges[k].timing = Timing::Late;
            }
            let mut late = fed(&late, &lib).unwrap().unwrap();
            let empty = fed_image(&mut late);
            if !from_input {
                assert!(!in_run(&with, &with.edges[k].from.instance), "{name}, {edge}: its source is joined to the run");
                section_streams(&mut p, &with.edges[k].from.instance, &empty, &plain, &format!("{name}, {edge}"));
                sections += 1;
                continue;
            }
            let (mut all_runs, mut waited) = (0, 0);
            let start = Instant::now();
            while arrived(&p) < VALUES {
                assert!(start.elapsed() < Duration::from_secs(60), "{name}, {edge}: values stopped arriving");
                let shown = fed_image(&mut p);
                let n = arrived(&p);
                let want = if n == 0 { &empty } else { &plain[n as usize - 1] };
                assert!(shown.rgb == want.rgb, "{name}, {edge}: run {all_runs}, {n} values arrived");
                all_runs += 1;
                if n == 0 {
                    waited += 1;
                }
            }
            assert!(p.replaced().is_empty(), "{name}, {edge}: {:?} replaced", p.replaced());
            println!("{name}, {edge}: {VALUES} values in {all_runs} runs ({waited} before the first)");
            streamed += 1;
        }
        assert!(streamed > 0, "{name}: no edge streams");
        assert!(sections > 0, "{name}: no edge makes its source a section of its own");
    }
}

/// The runs of `p`, a section of whose own, of node instance `source`, makes what they show of the
/// world, show its values in order whatever its pace. Done before the first run takes what arrived,
/// that run shows the first value. Then each shows the world after no fewer values than the last
/// run did and no more than were fed, the same picture where nothing arrived. Settled, a run shows
/// all that was fed. `empty` is the picture before any value, `plain` those after 1, 2, ... values.
fn section_streams(p: &mut mr_parts::Fed, source: &str, empty: &Image, plain: &[Image], what: &str) {
    let of_source = |p: &CompiledPipeline| of(&p.arrived(), source);
    let settled = |p: &mut CompiledPipeline| {
        p.settle();
        let out = p.next_values().unwrap_or_else(|f| panic!("{what}: {f}"));
        mr_parts::images(&out, Some(SCREEN)).remove(0).1
    };
    let _ = mr_parts::set_size(p, SCREEN);
    let first = p.run_settled().unwrap_or_else(|f| panic!("{what}: {f}"));
    let mut last = mr_parts::images(&first, Some(SCREEN)).remove(0).1;
    assert!(plain[0].rgb != empty.rgb && last.rgb == plain[0].rgb, "{what}: settled, the first run lacks the first value");
    assert_eq!(of_source(p), 1, "{what}: the first run");
    let (mut shows, mut told) = (1, 0);
    for fed in 2..=plain.len() {
        let before = of_source(p);
        let shown = fed_image(p);
        let took = of_source(p) - before;
        assert!(took <= 1, "{what}: run {fed} took {took} values");
        assert!(took == 1 || shown.rgb == last.rgb, "{what}: run {fed} shows another world, and nothing arrived");
        shows = (shows..=fed)
            .find(|&n| shown.rgb == plain[n - 1].rgb)
            .unwrap_or_else(|| panic!("{what}: run {fed} shows the world after none of {shows}..={fed} values"));
        last = shown;
        if fed % 3 == 0 {
            // A value made before the last was fed may wait, and the section with it: a run
            // takes that one, the next what was made of all fed.
            settled(p);
            last = settled(p);
            assert!(last.rgb == plain[fed - 1].rgb, "{what}: settled, not the world after {fed} values");
            told += usize::from(plain[fed - 1].rgb != plain[fed - 2].rgb);
            shows = fed;
        }
    }
    assert!(told > 0, "{what}: no value settled for changes the picture");
    assert_eq!(of(&p.replaced(), source), 0, "{what}: replaced");
    println!("{what}: {} values fed, {} of the section's arrived", plain.len(), of_source(p));
}

/// A wait this long is a hang. Not less: how long a value takes depends on the machine's load (a
/// producer faster than the caller's section lets values pile up before it, each taking a run).
const HANG: Duration = Duration::from_secs(600);

/// Runs taken until `is`, [`HANG`] at most.
fn runs_until(p: &mut CompiledPipeline, is: impl Fn(&CompiledPipeline) -> bool, what: &str) {
    let start = Instant::now();
    while !is(p) {
        assert!(start.elapsed() < HANG, "{what}");
        run_stored(p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
    }
}

/// The state the planted nodes share, one per test: tests run side by side.
struct Slow {
    /// The source's calls sleep this long (ms) first.
    delay: AtomicU64,
    /// Set: the source's next call crashes.
    armed: AtomicBool,
    /// A planted run numbered beyond this (from 1) is held until it is raised.
    let_: AtomicU64,
    /// The number of the run held last.
    begun: AtomicU64,
    /// How many runs of the source and of the relay began.
    source_runs: AtomicU64,
    relay_runs: AtomicU64,
    /// Per planted reader (its knob `log`), what its input held in each of its runs.
    logs: Mutex<Vec<Vec<Vec<u32>>>>,
    /// Set: the next run held crashes with what crashes again when dropped ([`Bomb`]).
    bomb: AtomicBool,
}

impl Default for Slow {
    fn default() -> Slow {
        Slow {
            delay: AtomicU64::new(0),
            armed: AtomicBool::new(false),
            let_: AtomicU64::new(u64::MAX),
            begun: AtomicU64::new(0),
            source_runs: AtomicU64::new(0),
            relay_runs: AtomicU64::new(0),
            logs: Mutex::new(Vec::new()),
            bomb: AtomicBool::new(false),
        }
    }
}

impl Slow {
    /// The run numbered `run` begins, and is held until let go on.
    fn hold(&self, run: u64) {
        self.begun.store(run, Ordering::SeqCst);
        let start = Instant::now();
        while self.let_.load(Ordering::SeqCst) < run {
            assert!(start.elapsed() < Duration::from_secs(30), "nothing let run {run} go on");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Nothing held, no run held yet.
    fn let_all(&self) {
        self.let_.store(u64::MAX, Ordering::SeqCst);
        self.begun.store(0, Ordering::SeqCst);
    }

    /// The numbers a reader got, in the order it got them.
    fn got(&self, log: usize) -> Vec<u32> {
        self.logs.lock().unwrap()[log].concat()
    }

    fn logged(&self, log: usize) -> usize {
        self.logs.lock().unwrap()[log].len()
    }
}

/// `make` as a maker of a planted node sharing `slow`.
fn maker(slow: &Arc<Slow>, make: fn(Arc<Slow>) -> Node) -> mr_core::MakeNode {
    let slow = slow.clone();
    mr_core::node_maker(move || make(slow.clone()))
}

/// Node `make`, its node instances slowed.
fn slowed(make: mr_core::MakeNode, slow: &Arc<Slow>) -> mr_core::MakeNode {
    let slow = slow.clone();
    mr_core::node_maker(move || {
        let c = make();
        let (new, slow) = (c.new.clone(), slow.clone());
        let new = mr_core::instance_maker(move |k| {
            let slow = slow.clone();
            around(new(k), move |inner, function, io| {
                if function == 0 {
                    slow.hold(slow.source_runs.fetch_add(1, Ordering::SeqCst) + 1);
                }
                std::thread::sleep(Duration::from_millis(slow.delay.load(Ordering::SeqCst)));
                if slow.armed.load(Ordering::SeqCst) {
                    panic!("injected crash");
                }
                inner.call(function, io);
            })
        });
        Node { new, ..c }
    })
}

/// The plain pipeline with its world source wrapped and its edge made asynchronous.
fn wrapped_spine(slow: &Arc<Slow>) -> (BuiltPipeline, Library) {
    let mut g = pipeline("plain");
    let mut lib = library();
    let w = g.instances.iter().position(|n| n.id == "world").unwrap();
    let make = lib
        .nodes()
        .iter()
        .find(|(n, _)| *n == g.instances[w].node)
        .unwrap()
        .1
        .clone();
    lib.nodes_mut().push(("slowed", slowed(make, slow)));
    g.instances[w].node = "slowed".into();
    for e in g.edges.iter_mut().filter(|e| e.from.instance == "world") {
        e.timing = Timing::asynchronous();
    }
    (g, lib)
}

/// Runs go on while a run of the producer is under way, which ends only after them.
#[test]
fn a_slow_producer_never_holds_the_run_up() {
    let slow = Arc::new(Slow::default());
    let free = slow.clone();
    within(Duration::from_secs(60), move || free.let_all(), move || {
        slow.armed.store(false, Ordering::SeqCst);
        slow.delay.store(0, Ordering::SeqCst);
        let (g, lib) = wrapped_spine(&slow);
        slow.let_all();
        slow.let_.store(0, Ordering::SeqCst);
        slow.source_runs.store(0, Ordering::SeqCst);
        let mut p = compile(&g, &lib).unwrap().unwrap();
        for k in 0..3 {
            runs_until(&mut p, |_| slow.begun.load(Ordering::SeqCst) == k + 1, "the next run never began");
            run_at(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
            assert_eq!(arrived(&p), k, "a run under way gave its value");
            slow.let_.store(k + 1, Ordering::SeqCst);
            runs_until(&mut p, |p| arrived(p) == k + 1, "no value arrived");
        }
        slow.let_all();
    });
}

#[test]
fn a_producer_crashing_fails_the_pipeline_and_its_knobs_change_on_its_thread() {
    let slow = Arc::new(Slow::default());
    let free = slow.clone();
    within(Duration::from_secs(60), move || free.let_all(), move || {
        slow.delay.store(0, Ordering::SeqCst);
        slow.armed.store(false, Ordering::SeqCst);
        let (mut g, lib) = wrapped_spine(&slow);
        let prim = mr_testing::rays(&g).id.clone();
        // Rays with a knob.
        mr_testing::instance_mut(&mut g, &prim).node = "jittered_rays".into();
        let mut p = compile(&g, &lib).unwrap().unwrap();
        while arrived(&p) < 2 {
            run_at(&mut p, SCREEN).unwrap();
        }
        p.set_knob("world", "edits", 3.0).unwrap();
        assert!(p.set_knob("world", "nothing", 1.0).is_err());
        p.set_knob(&prim, "grid", 2.0).unwrap();
        slow.armed.store(true, Ordering::SeqCst);
        let start = Instant::now();
        let failure = loop {
            match run_at(&mut p, SCREEN) {
                Ok(_) => assert!(
                    start.elapsed() < Duration::from_secs(30),
                    "the crash was not shown"
                ),
                Err(f) => break f,
            }
        };
        slow.armed.store(false, Ordering::SeqCst);
        assert!(failure.at.starts_with("world."), "{failure}");
        assert!(failure.reason.contains("injected crash"), "{failure}");
        assert_eq!(run_at(&mut p, SCREEN).unwrap_err(), failure);
        assert!(p.set_knob(&prim, "grid", 3.0).is_err());
        // Compiled anew, it runs.
        let mut p = compile(&g, &lib).unwrap().unwrap();
        while arrived(&p) < 1 {
            run_at(&mut p, SCREEN).unwrap();
        }
    });
}

#[test]
fn a_source_joined_to_the_outputs_is_produced_by_the_run() {
    let slow = Arc::new(Slow::default());
    // The world, shown too, and read asynchronously: each value a run after the one it is made in.
    // The image and the world arrive together: one section, the caller's.
    let mut g = pipeline("plain");
    let k = g.edges.iter().position(|e| e.from.instance == "world").unwrap();
    g.outputs.push(("world".into(), g.edges[k].from.clone()));
    let mut lib = library();
    mr_testing::together(&mut g, &mut lib);
    let mut p = compile(&g, &lib).unwrap().unwrap_or_else(|e| panic!("{e:?}"));
    let (empty, plain) = plain_runs(VALUES as usize);
    for (f, want) in std::iter::once(&empty).chain(&plain).enumerate() {
        assert!(image(&mut p).rgb == want.rgb, "run {f}");
    }
    // A planted source: each run's input is the value of the run before, kept across a
    // change of the image's size, as over the late edge.
    let sourced = |mark: Mark| {
        built(|s| {
            let src = s.add(Planted::Number).named("src");
            let f = logging(s, Planted::Note, "f", 0);
            s.output(src.out(Out::out)).named("s");
            s.output(f.out(Out::out)).named("f");
            mark(f.read(In::r#in, src.out(Out::out)));
        })
    };
    let other = [40, 30];
    let sizes = [SCREEN, SCREEN, SCREEN, other, other, SCREEN];
    let mut logs = vec![];
    for (timing, mark) in [("async", ASYNC), ("late", LATE)] {
        *slow.logs.lock().unwrap() = vec![vec![]];
        let mut lib = library();
        lib.nodes_mut().extend([("number", maker(&slow, number)), ("note", maker(&slow, note))]);
        // The source and its reader shown together: one section, the caller's.
        let mut g = sourced(mark);
        mr_testing::together(&mut g, &mut lib);
        let mut p = compile(&g, &lib).unwrap().unwrap();
        if timing == "async" {
            assert_eq!(p.edges()[0].how, ONE_WAITS);
        }
        for s in sizes {
            run_stored(&mut p, s).unwrap_or_else(|f| panic!("{f}"));
        }
        logs.push(slow.logs.lock().unwrap()[0].clone());
    }
    let none: Vec<u32> = vec![];
    assert_eq!(logs[0], [none, vec![1], vec![2], vec![3], vec![4], vec![5]], "async");
    assert_eq!(logs[0], logs[1], "as over the late edge");
}

/// The planted relay's ports: what it takes, what it gives and how it writes it; the native
/// APIs running it.
type RelayPorts = (Port, Port, mr_core::Out, Vec<&'static str>);

/// Hands on what it takes, through the value's stored form: per member held (to any depth; the
/// value itself where its type has none), its input, its output and its stored form.
struct Relay(Vec<(PortRole, PortRole, Stored)>, Arc<Slow>);

impl DynInstance for Relay {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.1.relay_runs.fetch_add(1, Ordering::SeqCst);
        for (input, output, stored) in &self.0 {
            let words = (stored.upload)(io.read_value(*input).expect("the relay's input is connected"));
            io.write_value(*output, (stored.download)(&words, None, stored.held));
        }
    }
}

/// The member at `path` (`PART.SUB`, empty: the port itself) of port 0, by `member` (input or
/// output); none where it is not held.
fn member_at(port: PortRole, path: &str, member: impl Fn(PortRole, &str) -> Option<PortRole>) -> Option<PortRole> {
    path.split('.').filter(|p| !p.is_empty()).try_fold(port, member)
}

/// The planted relay of these ports.
fn relay((input, output, how, apis): RelayPorts, slow: Arc<Slow>) -> Node {
    // It reads what its reader reads (its input is the reader's) and gives every member.
    let leaves = leaves(&output);
    let mut output = output;
    for (path, _) in leaves.iter().filter(|l| !l.0.is_empty()) {
        output = output.gives(String::leak(path.clone()));
    }
    // It wants nothing of its own, whatever its reader does.
    let input = Port { receiver: input.receiver.as_ref().map(|_| mr_core::Receiver::Passive), ..input };
    let (from, to) = (input.role(), output.role());
    Node {
        inputs: vec![input],
        outputs: vec![output],
        functions: vec![FnDecl {
            reads: vec![from.read(Access::AtAny)],
            writes: vec![to.write(how)],
            apis,
            ..FnDecl::new("relay", Domain::Once)
        }],
        doc: "Hands on what it takes.",
        ..Node::new(mr_core::instance_maker(move |k: &Knobs| {
            let held = leaves
                .iter()
                .filter_map(|(path, m)| {
                    let given = member_at(to, path, |o, part| k.member_written(o, part))?;
                    let taken = member_at(from, path, |i, part| k.member_read(i, part))?;
                    Some((taken, given, m.stored.expect("a stored form")))
                })
                .collect();
            Box::new(Relay(held, slow.clone()))
        }))
    }
}

/// `g` with a node instance `relay` between node instance `world` and the input it feeds, `lib`
/// with the relay; the world's edge and the relay's two edges are given back.
fn relayed(g: &BuiltPipeline, lib: &mut Library, slow: &Arc<Slow>) -> (BuiltPipeline, usize, [usize; 2]) {
    let k = g.edges.iter().position(|e| e.from.instance == "world").unwrap();
    let e = &g.edges[k];
    let node = |id: &str| {
        let c = &g.instances.iter().find(|n| n.id == id).unwrap().node;
        (lib.listed(c).unwrap().1)()
    };
    let (source, reader) = (node(&e.from.instance), node(&e.to.instance));
    let out = source.outputs.iter().position(|p| p.name == e.from.port).unwrap();
    let how = source
        .functions
        .iter()
        .find_map(|f| {
            f.writes.iter().find_map(|w| match w {
                Write::Output { port, how } if *port == out => Some(*how),
                _ => None,
            })
        })
        .unwrap();
    let input = reader.inputs.iter().find(|p| p.name == e.to.port).unwrap().clone();
    let (taken, given) = (input.name, source.outputs[out].name);
    let ports: RelayPorts = (input, source.outputs[out].clone(), how, lib.native_apis());
    lib.nodes_mut().retain(|(n, _)| *n != "relay");
    lib.nodes_mut().push(("relay", { let slow = slow.clone(); mr_core::node_maker(move || relay(ports.clone(), slow.clone())) }));
    let mut r = g.clone();
    r.instances.push(InstanceSpec {
        id: "relay".into(),
        node: "relay".into(),
        knobs: vec![],
        unit: None,
        api: None,
        on: vec![],
        by: None,
        of: None,
        choices: vec![],
        places: Default::default(),
    });
    let mut to_relay = e.clone();
    to_relay.to = End {
        instance: "relay".into(),
        port: taken.into(),
    };
    r.edges[k].from = End {
        instance: "relay".into(),
        port: given.into(),
    };
    r.edges.push(to_relay);
    let last = r.edges.len() - 1;
    (r, k, [last, k])
}

#[test]
fn a_producer_takes_asynchronous_edges_as_the_run_does() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    let slow = Arc::new(Slow::default());
    for name in NAMES {
        let g = pipeline(name);
        let mut lib = library();
        let Some(plain) = compile(&g, &lib) else {
            eprintln!("SKIPPED: {name}");
            continue;
        };
        let mut plain = plain.unwrap();
        // Values shown by the same image (edits out of sight) leave which ones arrived open: as
        // many as may have arrived are kept.
        let plain: Vec<Image> = (0..2 * VALUES).map(|_| settled(&mut plain)).collect();
        let (r, ..) = relayed(&g, &mut lib, &slow);
        let empty = settled(&mut compile(&mr_testing::before_its_world(&g, "world"), &lib).unwrap().unwrap());
        let mut streamed = 0;
        for a in 0..r.edges.len() {
            for b in a + 1..r.edges.len() {
                let shown = |k: usize| format!("{} -> {}", r.edges[k].from, r.edges[k].to);
                let pair = format!("{} and {}", shown(a), shown(b));
                let mut with = r.clone();
                for k in [a, b] {
                    with.edges[k].timing = Timing::asynchronous();
                }
                let mut p = match compile(&with, &lib).unwrap() {
                    Ok(p) => p,
                    Err(e) => {
                        assert!(
                            e.iter().all(|e| e.why == Why::TypeMismatch),
                            "{name}, {pair} async: {e:?}"
                        );
                        continue;
                    }
                };
                for k in [a, b] {
                    let edge = shown(k);
                    let e = p.edge_shown(k).unwrap();
                    assert_eq!(e.how, ONE_WAITS, "{name}, {edge}");
                }
                for k in [a, b] {
                    assert!(!in_run(&with, &with.edges[k].from.instance), "{name}, {}: its source is joined to the run", shown(k));
                }
                // The source's values the caller's section shows: never fewer than before, never
                // more than the relay took.
                let (mut shows, mut all_runs) = (0, 0);
                let start = Instant::now();
                while shows < VALUES as usize {
                    assert!(
                        start.elapsed() < Duration::from_secs(60),
                        "{name}, {pair}: values stopped arriving"
                    );
                    let got = image(&mut p);
                    let most = (arrived(&p) as usize).min(plain.len());
                    shows = (shows..=most)
                        .find(|&m| got.rgb == if m == 0 { &empty } else { &plain[m - 1] }.rgb)
                        .unwrap_or_else(|| {
                            panic!("{name}, {pair}: run {all_runs} shows none of {shows}..={most} values")
                        });
                    all_runs += 1;
                }
                println!("{name}, {pair}: {VALUES} values in {all_runs} runs");
                streamed += 1;
            }
        }
        assert!(streamed > 0, "{name}: no pair streams");
    }
}

/// wrapped_spine with the relay between its world source and the reader, both edges
/// asynchronous: the world's producer read by the relay's.
fn wrapped_relayed_spine(slow: &Arc<Slow>) -> (BuiltPipeline, Library) {
    let (g, mut lib) = wrapped_spine(slow);
    let mut plain = g.clone();
    for e in plain.edges.iter_mut().filter(|e| e.timing.is_asynchronous()) {
        e.timing = Timing::default();
    }
    let (mut r, _, pair) = relayed(&plain, &mut lib, slow);
    for k in pair {
        r.edges[k].timing = Timing::asynchronous();
    }
    (r, lib)
}

#[test]
fn an_inner_producer_crashing_fails_the_pipeline_and_its_knob_reaches_it() {
    let slow = Arc::new(Slow::default());
    let free = slow.clone();
    within(Duration::from_secs(60), move || free.let_all(), move || {
        slow.delay.store(0, Ordering::SeqCst);
        slow.armed.store(false, Ordering::SeqCst);
        let (g, lib) = wrapped_relayed_spine(&slow);
        let mut p = compile(&g, &lib).unwrap().unwrap();
        let until = |p: &mut CompiledPipeline, n: u64| {
            let start = Instant::now();
            while arrived(p) < n {
                run_at(p, SCREEN).unwrap();
                assert!(start.elapsed() < Duration::from_secs(30), "values stopped arriving");
            }
            image(p)
        };
        until(&mut p, 2);
        assert!(p.set_knob("world", "nothing", 1.0).is_err());
        // No edits from the next value on: once those reached the caller's section, it stays the
        // same.
        p.set_knob("world", "edits", 0.0).unwrap();
        let n = arrived(&p);
        let settled = until(&mut p, n + 3);
        assert!(until(&mut p, n + 6).rgb == settled.rgb, "the knob did not reach the world");
        slow.armed.store(true, Ordering::SeqCst);
        let start = Instant::now();
        let failure = loop {
            match run_at(&mut p, SCREEN) {
                Ok(_) => assert!(
                    start.elapsed() < Duration::from_secs(30),
                    "the crash was not shown"
                ),
                Err(f) => break f,
            }
        };
        slow.armed.store(false, Ordering::SeqCst);
        assert!(failure.at.starts_with("world."), "{failure}");
        assert!(failure.reason.contains("injected crash"), "{failure}");
        assert_eq!(run_at(&mut p, SCREEN).unwrap_err(), failure);
    });
}

#[test]
fn a_producer_reading_itself_runs() {
    let slow = Arc::new(Slow::default());
    let mut lib = library();
    let (mut g, world, [to_relay, _]) = relayed(&pipeline("plain"), &mut lib, &slow);
    // The relay reads what it gives, and the caller's section reads it too.
    g.edges[to_relay].from = g.edges[world].from.clone();
    for e in g.edges.iter_mut().filter(|e| e.from.instance == "relay") {
        e.timing = Timing::asynchronous();
    }
    let mut p = compile(&g, &lib).unwrap().unwrap_or_else(|e| panic!("{e:?}"));
    for _ in 0..VALUES {
        image(&mut p);
    }
}

/// Sees that `runs` stops at `want` with no run made, by the order of events: once at least
/// `want` and every producer of `p` waits with nothing to wake it ([`CompiledPipeline::settled`]),
/// they run nothing more until a run is made, so `runs` is then all there is (30 s bound a hang).
fn runs_stop_at(p: &CompiledPipeline, runs: &AtomicU64, want: impl Fn() -> u64, what: &str) {
    runs_stop_at_with(p, || runs.load(Ordering::SeqCst), want, what);
}

fn runs_stop_at_with(p: &CompiledPipeline, runs: impl Fn() -> u64, want: impl Fn() -> u64, what: &str) {
    let start = Instant::now();
    while runs() < want() || !p.settled() {
        assert!(start.elapsed() < Duration::from_secs(30), "{what}: {} runs of {}, settled: {}", runs(), want(), p.settled());
        std::thread::yield_now();
    }
    assert_eq!(runs(), want(), "{what}: runs went on");
}

/// The empty world's image and the plain pipeline's first `n` runs.
fn plain_runs(n: usize) -> (Image, Vec<Image>) {
    let lib = library();
    let g = pipeline("plain");
    let empty = settled(&mut compile(&mr_testing::before_its_world(&g, "world"), &lib).unwrap().unwrap());
    let mut plain = compile(&g, &lib).unwrap().unwrap();
    (empty, (0..n).map(|_| settled(&mut plain)).collect())
}

/// A world comes to its storage over an asynchronous edge alone: a picture taken at once shows it
/// whole or not yet, never a part of it, and one settled is that of the references of the types of
/// its nodes.
#[test]
fn the_first_picture_may_hold_no_world_and_the_settled_one_equals_the_reference() {
    // Its world made by a section of its own, once: nothing changes after.
    let (lib, mut g) = (library(), pipeline("plain"));
    g.instances.iter_mut().find(|n| n.id == "world").unwrap().knobs = vec![("edits".into(), 0.0)];
    let mut by_references = g.clone();
    for instance in &mut by_references.instances {
        let is = lib.node(&instance.node).unwrap();
        if let Some(reference) = mr_core::scoring::references_of(&lib, &is).first() {
            (instance.node, instance.knobs) = (reference.to_string(), Default::default());
        }
    }
    let exchanged = g.instances.iter().zip(&by_references.instances).filter(|(a, b)| a.node != b.node).count();
    assert!(exchanged > 0, "every node instance of it is a reference");
    let want = settled(&mut compile(&by_references, &lib).unwrap().unwrap());
    let before = mr_testing::before_its_world(&g, "world");
    let empty = settled(&mut compile(&before, &lib).unwrap().unwrap());
    assert!(want != empty, "the world does not show");
    for _ in 0..16 {
        let mut p = compile(&g, &lib).unwrap().unwrap();
        let first = image(&mut p);
        assert!(first == empty || first == want, "the first picture shows a part of the world");
        assert!(settled(&mut p) == want, "the settled picture is not the references'");
        // Settled before any picture, the first shows it.
        assert!(settled(&mut compile(&g, &lib).unwrap().unwrap()) == want, "a first picture settled lacks the world");
    }
}

#[test]
fn as_many_values_wait_on_an_edge_as_it_says() {
    let slow = Arc::new(Slow::default());
    slow.armed.store(false, Ordering::SeqCst);
    slow.delay.store(0, Ordering::SeqCst);
    let (empty, plain) = plain_runs(16);
    let changes: Vec<bool> = plain.windows(2).map(|w| w[0] != w[1]).collect();
    // A value whose edits are out of sight shows as the one before it; most change the image.
    assert!(changes.iter().filter(|&&c| c).count() >= 10, "the values do not show: {changes:?}");
    // Said nothing (one waits), one, four.
    for (said, most) in [(None, 1), (Some(1.0), 1), (Some(4.0), 4)] {
        let (mut g, lib) = wrapped_spine(&slow);
        let k = g.edges.iter().position(|e| e.timing.is_asynchronous()).unwrap();
        g.edges[k].timing = Timing::Asynchronous { knobs: said.map(|v| ("waiting".to_string(), v)).into_iter().collect() };
        slow.source_runs.store(0, Ordering::SeqCst);
        let mut p = compile(&g, &lib).unwrap().unwrap();
        assert_eq!(p.edges()[k].how, EdgeHow::Asynchronous { waiting: Some(most) });
        // The first run gives the producer its size.
        let first = image(&mut p);
        assert!(first == if arrived(&p) == 0 { &empty } else { &plain[0] }.clone());
        while arrived(&p) < 10 {
            // No run taken: exactly as many finished as may wait, then none.
            runs_stop_at(&p, &slow.source_runs, || arrived(&p) + most, "runs not taken");
            let before = arrived(&p);
            let shown = image(&mut p);
            // As many waited, and this run takes them all: the world's volume is changes.
            let now = before + most;
            assert_eq!(arrived(&p), now, "{most} waiting");
            assert!(shown == plain[now as usize - 1], "{most} waiting: the world after {now} values");
        }
        println!("{most} waiting: {} values, each once, in order", arrived(&p));
    }
    // Any number.
    let (mut g, lib) = wrapped_spine(&slow);
    let k = g.edges.iter().position(|e| e.timing.is_asynchronous()).unwrap();
    g.edges[k].timing = Timing::Asynchronous { knobs: vec![("waiting".into(), f64::INFINITY)] };
    slow.delay.store(1, Ordering::SeqCst);
    slow.source_runs.store(0, Ordering::SeqCst);
    let mut p = compile(&g, &lib).unwrap().unwrap();
    assert_eq!(p.edges()[k].how, EdgeHow::Asynchronous { waiting: None });
    image(&mut p);
    let start = Instant::now();
    while slow.source_runs.load(Ordering::SeqCst) < 40 {
        assert!(start.elapsed() < Duration::from_secs(30), "the producer waited");
        std::thread::sleep(Duration::from_millis(1));
    }
    // The run takes every one waiting, joined: the world after as many values.
    let shown = image(&mut p);
    let n = arrived(&p) as usize;
    assert!(n >= 40, "{n}: not every value waiting was taken");
    assert!(shown == plain_runs(n).1[n - 1], "any number waiting: not the world after {n} values");
    slow.delay.store(0, Ordering::SeqCst);
}

#[test]
fn a_producer_reading_a_producer_is_bounded_alike() {
    let slow = Arc::new(Slow::default());
    slow.armed.store(false, Ordering::SeqCst);
    slow.delay.store(0, Ordering::SeqCst);
    let (empty, plain) = plain_runs(40);
    let (mut g, lib) = wrapped_relayed_spine(&slow);
    // The world's values wait for the relay, the relay's for the run.
    let (world_most, relay_most) = (3, 2);
    for e in g.edges.iter_mut().filter(|e| e.timing.is_asynchronous()) {
        let most = if e.from.instance == "world" { world_most } else { relay_most };
        e.timing = Timing::Asynchronous { knobs: vec![("waiting".into(), most as f64)] };
    }
    slow.source_runs.store(0, Ordering::SeqCst);
    slow.relay_runs.store(0, Ordering::SeqCst);
    let mut p = compile(&g, &lib).unwrap().unwrap();
    for (k, e) in g.edges.iter().enumerate() {
        let shown = p.edge_shown(k).unwrap();
        if e.timing.is_asynchronous() {
            let most = if e.from.instance == "world" { world_most } else { relay_most };
            assert_eq!(shown.how, EdgeHow::Asynchronous { waiting: Some(most) });
        }
    }
    let of = |p: &CompiledPipeline, instance: &str| {
        p.arrived().iter().find(|(n, _)| n == instance).map_or(0, |a| a.1)
    };
    // The counts of world values the caller's section may show: edits out of sight leave several.
    let mut may_show = vec![0usize];
    let first = image(&mut p);
    assert!(first == empty);
    let start = Instant::now();
    while may_show.iter().all(|&m| m < 10) {
        assert!(start.elapsed() < Duration::from_secs(60), "values stopped arriving");
        runs_stop_at(&p, &slow.relay_runs, || of(&p, "relay") + relay_most, "the relay");
        runs_stop_at(&p, &slow.source_runs, || of(&p, "world") + world_most, "the world");
        let got = image(&mut p);
        // Each run takes the relay's values waiting, each holding the world's that waited for
        // it, joined (the world's volume is changes): never fewer than before, nor more than
        // as many as may wait on both.
        let mut next: Vec<usize> = may_show.iter().flat_map(|&m| m..=m + (world_most * relay_most) as usize).collect();
        next.sort_unstable();
        next.dedup();
        next.retain(|&m| got == *if m == 0 { &empty } else { &plain[m - 1] });
        assert!(!next.is_empty(), "a value of the world was lost or out of order: {may_show:?}");
        may_show = next;
    }
}

fn numbers(name: &'static str) -> Port {
    Port::of::<Vec<u32>>(name).stored(Stored {
        ..Stored::new(
            1,
            |v| v.downcast_ref::<Vec<u32>>().expect("numbers").clone(),
            |w, _, _| Box::new(w.to_vec()),
        )
    })
}

/// Gives 1, 2, 3, ... one a run.
struct Number(u32, Arc<Slow>);

impl DynInstance for Number {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.1.source_runs.fetch_add(1, Ordering::SeqCst);
        self.0 += 1;
        io.write(Out::out, vec![self.0]);
    }
}

/// Hands on what it takes, logging it, after sleeping `delay` ms, where told held until let go
/// on ([`hold`]), then crashing where [`BOMB`] says so.
struct Note {
    slow: Arc<Slow>,
    log: usize,
    delay: u64,
    held: bool,
}

/// A crash's payload whose drop crashes: past what contains a crash in a run.
struct Bomb;

impl Drop for Bomb {
    fn drop(&mut self) {
        panic!("crashed dropping");
    }
}

impl DynInstance for Note {
    fn call(&mut self, _: usize, io: &mut Io) {
        let value = io.read::<Vec<u32>>(In::r#in).clone();
        std::thread::sleep(Duration::from_millis(self.delay));
        if self.held {
            self.slow.hold(self.slow.logged(self.log) as u64 + 1);
            if self.slow.bomb.swap(false, Ordering::SeqCst) {
                std::panic::panic_any(Bomb);
            }
        }
        self.slow.logs.lock().unwrap()[self.log].push(value.clone());
        io.write(Out::out, value);
    }
}

fn once(
    inputs: Vec<Port>,
    output: Port,
    knobs: Vec<KnobDecl>,
    new: impl Fn(&Knobs) -> Box<dyn DynInstance> + Send + Sync + 'static,
) -> Node {
    let reads = (0..inputs.len())
        .map(|input| Read::Input { input, how: Access::AtAny })
        .collect();
    let native = library().native_apis();
    Node {
        inputs,
        outputs: vec![output],
        knobs,
        functions: vec![FnDecl {
            reads,
            writes: vec![Write::Output { port: 0, how: mr_core::Out::One }],
            apis: native,
            pure: false,
            ..FnDecl::new("run", Domain::Once)
        }],
        doc: "A planted node instance.",
        ..Node::new(mr_core::instance_maker(new))
    }
}

fn number(slow: Arc<Slow>) -> Node {
    once(vec![], numbers("out"), vec![], move |_| Box::new(Number(0, slow.clone())))
}

fn note(slow: Arc<Slow>) -> Node {
    let knob = |name| KnobDecl { name, ..Default::default() };
    once(
        vec![numbers("in")],
        numbers("out"),
        vec![knob("log"), knob("delay"), knob("held")],
        move |k| Box::new(Note { slow: slow.clone(), log: k.get("log") as usize, delay: k.get("delay") as u64, held: k.get("held") != 0.0 }),
    )
}

/// The source's output into `f` and `h` of the run and into the producer `q`, which the
/// run reads through `g`; each edge saying how many may wait, in that order; `q`'s runs held
/// where `held` ([`hold`]).
fn fanned(slow: &Arc<Slow>, waiting: [Option<f64>; 4], held: bool) -> CompiledPipeline {
    let mut pipeline = built(|s| {
        let src = s.add(Planted::Number).named("src");
        let (f, h) = (logging(s, Planted::Note, "f", 0), logging(s, Planted::Note, "h", 1));
        let q = logging(s, Planted::Note, "q", 2).knob("held", i32::from(held));
        let g = logging(s, Planted::Note, "g", 3);
        for (name, n) in [("f", f), ("h", h), ("g", g)] {
            s.output(n.out(Out::out)).named(name);
        }
        for ((from, to), w) in [(src, f), (src, h), (src, q), (q, g)].into_iter().zip(waiting) {
            let e = to.read(In::r#in, from.out(Out::out)).asynchronous();
            if let Some(w) = w {
                e.knob("waiting", w);
            }
        }
    });
    let mut lib = library();
    lib.nodes_mut().extend([("number", maker(slow, number)), ("note", maker(slow, note))]);
    // The run's three outputs arrive together: one part, the caller's.
    mr_testing::together(&mut pipeline, &mut lib);
    *slow.logs.lock().unwrap() = vec![vec![]; 4];
    slow.source_runs.store(0, Ordering::SeqCst);
    compile(&pipeline, &lib).unwrap().unwrap()
}

/// One run's values of `f`, `h` and `g`.
fn taken(p: &mut CompiledPipeline) -> [Vec<u32>; 3] {
    let out = run_stored(p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
    ["o.f", "o.h", "o.g"].map(|n| out.iter().find(|o| o.0 == n).expect("an output").1.to_vec())
}

/// Oldest first: none after a newer one. One is seen again in a run nothing arrived in.
fn oldest_first(values: &[u32], what: &str) {
    assert!(values.windows(2).all(|w| w[0] <= w[1]), "{what}: {values:?}");
}

/// Waits until no producer of `p` has anything to do until a run is made.
fn until_settled(p: &CompiledPipeline, what: &str) {
    let start = Instant::now();
    while !p.settled() {
        assert!(start.elapsed() < Duration::from_secs(30), "{what}: never settled");
        std::thread::yield_now();
    }
}

fn in_order(values: &[u32], what: &str) {
    assert!(values.iter().copied().eq(1..=values.len() as u32), "{what}: {values:?}");
}

#[test]
fn every_part_reading_a_source_gets_no_value_twice_oldest_first() {
    let slow = Arc::new(Slow::default());
    let free = slow.clone();
    within(Duration::from_secs(120), move || free.let_all(), move || {
        const INF: Option<f64> = Some(f64::INFINITY);
        let cases = [
            [None; 4],
            [Some(4.0), Some(2.0), Some(3.0), Some(2.0)],
            [Some(2.0), Some(4.0), Some(5.0), None],
            [INF, Some(3.0), Some(1.0), None],
        ];
        for waiting in cases {
            let most = |w: Option<f64>| w.unwrap_or(1.0);
            let [f, h, q, g] = waiting.map(most);
            let run_most = f.min(h);
            let mut p = fanned(&slow, waiting, false);
            let of = |p: &CompiledPipeline, instance: &str| {
                p.arrived().iter().find(|(n, _)| n == instance).map_or(0, |a| a.1)
            };
            // The first run gives the producers their size.
            taken(&mut p);
            let start = Instant::now();
            while slow.got(0).len() < 8 || slow.got(2).len() < 8 || slow.got(3).len() < 8 {
                assert!(start.elapsed() < Duration::from_secs(60), "{waiting:?}: values stopped arriving");
                // No run taken: q finishes as many as may wait for the caller's section, the source
                // runs until as many as may wait for each part, the newest it made.
                until_settled(&p, "the producers");
                assert_eq!(slow.logged(2) as u64, of(&p, "q") + g as u64, "{waiting:?}: the producer");
                let made = slow.source_runs.load(Ordering::SeqCst);
                // One held is got again by a run nothing arrived in: counted once.
                let values = |log: usize| {
                    let mut got = slow.got(log);
                    got.dedup();
                    got.len() as u64
                };
                let (by_run, by_q) = (values(0), values(2));
                assert_eq!(of(&p, "src"), by_run.min(by_q));
                let missed = (made - by_run - run_most as u64).max(made - by_q - q as u64);
                assert_eq!(self::of(&p.replaced(), "src"), missed, "{waiting:?}: {made} made");
                assert_eq!(self::of(&p.replaced(), "q"), 0, "{waiting:?}: read by the caller's section alone");
                let q_taken = of(&p, "q") as usize;
                let [in_f, in_h, in_g] = taken(&mut p);
                assert_eq!(in_f, in_h, "{waiting:?}: one value per reading section");
                assert_eq!(in_f, [(made - run_most as u64) as u32 + 1], "{waiting:?}: the oldest waiting");
                // The run takes the producer's next value, whatever it held.
                assert_eq!(of(&p, "q"), q_taken as u64 + 1, "{waiting:?}");
                assert_eq!(in_g, slow.logs.lock().unwrap()[2][q_taken], "{waiting:?}: q's value {q_taken}");
            }
            for (log, what) in ["f", "h", "q", "g"].into_iter().enumerate() {
                oldest_first(&slow.got(log), what);
            }
            println!(
                "{waiting:?}: f got {}, q got {}, g got {} values, none twice, oldest first",
                slow.got(0).len(),
                slow.got(2).len(),
                slow.got(3).len()
            );
        }
    });
}

#[test]
fn a_slow_producer_reading_a_source_never_holds_the_run_up() {
    let slow = Arc::new(Slow::default());
    let free = slow.clone();
    within(Duration::from_secs(60), move || free.let_all(), move || {
        slow.let_all();
        slow.let_.store(0, Ordering::SeqCst);
        let mut p = fanned(&slow, [None; 4], true);
        let mut k = 0;
        // Its first runs may have begun before the source's first value.
        while slow.got(2).len() < 3 {
            runs_until(&mut p, |_| slow.begun.load(Ordering::SeqCst) == k + 1, "the producer's next run never began");
            taken(&mut p);
            // Nor does it hold the source: the run takes its values as it did.
            let took = slow.got(0).len();
            runs_until(&mut p, |_| slow.got(0).len() >= took + 5, "the source waits for the producer held");
            assert_eq!(slow.logged(2) as u64, k, "a run held went on");
            k += 1;
            slow.let_.store(k, Ordering::SeqCst);
            runs_until(&mut p, |_| slow.logged(2) as u64 == k, "the producer's run never ended");
        }
        slow.let_all();
        for (log, what) in ["f", "h", "q", "g"].into_iter().enumerate() {
            oldest_first(&slow.got(log), what);
        }
    });
}

/// A change asked of a producer during its run, whose thread then dies (the crash of the run
/// crashing again past what contains it), is answered; the pipeline has failed.
#[test]
fn a_change_asked_of_a_producer_whose_thread_dies_is_answered() {
    let slow = Arc::new(Slow::default());
    slow.let_all();
    slow.let_.store(0, Ordering::SeqCst);
    let (tell, told) = std::sync::mpsc::channel();
    let thread_slow = slow.clone();
    std::thread::spawn(move || {
        let slow = thread_slow;
        let held = |s: &Pipeline| {
            through_q(s).0.knob("held", 1);
        };
        let mut p = planted(&slow, held, 2);
        runs_until(&mut p, |_| slow.begun.load(Ordering::SeqCst) == 1, "the run never began");
        slow.bomb.store(true, Ordering::SeqCst);
        let asked = p.asked_in_runs();
        let before = asked.count();
        std::thread::spawn(move || {
            // Once the change waits for the run to end (30 s bound a hang).
            let start = Instant::now();
            while asked.count() == before && start.elapsed() < Duration::from_secs(30) {
                std::thread::yield_now();
            }
            slow.let_.store(u64::MAX, Ordering::SeqCst);
        });
        let answer = p.set_knob("q", "delay", 1.0);
        let start = Instant::now();
        let failure = loop {
            match run_stored(&mut p, SCREEN) {
                Ok(_) => assert!(start.elapsed() < Duration::from_secs(30), "the failure was not shown"),
                Err(f) => break f,
            }
        };
        tell.send((answer, failure, p.set_knob("q", "delay", 2.0))).unwrap();
    });
    let (answer, failure, after) = told.recv_timeout(Duration::from_secs(60)).expect("the change is answered");
    let why = answer.unwrap_err();
    assert!(why.contains("producer's thread"), "{why}");
    assert!(failure.at.contains("producer's thread") && failure.reason.contains("crashed dropping"), "{failure}");
    assert!(after.is_err());
    slow.let_all();
}

#[test]
fn a_knob_an_edge_does_not_have_is_refused() {
    let lib = library();
    let set = |knob: &str, value: f64| {
        let mut g = mr_testing::pipeline_fed("plain");
        edge_mut(&mut g, "world", "store.changes").timing = Timing::Asynchronous { knobs: vec![(knob.into(), value)] };
        g
    };
    let refused = |knob: &str, value: f64, why: Why| {
        let with = format!("async {knob}={value}");
        let g = set(knob, value);
        let e = compile(&g, &lib).unwrap().err().unwrap_or_else(|| panic!("`{with}` compiled"));
        println!("{with}: {}", e[0]);
        assert!(
            // Said at the edge, or at each member's edge it is made of.
            e.iter().any(|e| e.why == why && e.at.contains("-> store.changes") && e.reason.contains(&format!("`{knob}`"))),
            "{with}: {e:?}"
        );
    };
    refused("depth", 2.0, Why::Unknown);
    // An edge of another timing holds none: the pipeline stating one is refused.
    type Mark = fn(Edge) -> Edge;
    let others: [(Mark, &str); 5] =
        [(|e| e, "in this run"), (|e| e.late(), "late"), (|e| e.iterated(), "iterated"), (|e| e.apart(), "in this run"), (|e| e.fuse(), "in this run")];
    for (marked, timing) in others {
        let s = mr_core::Pipeline::default();
        let (a, b) = (s.add(Planted::SomePart).named("a"), s.add(Planted::SomePart).named("b"));
        marked(b.read(In::r#in, a.out(Out::out))).knob("waiting", 2);
        let why = format!("edge a.out -> b.in: the edge has no knob `waiting` (its timing, {timing}, declares none)");
        assert_eq!(s.built().unwrap_err(), why);
    }
    for value in [0.0, 0.4, -1.0, f64::NAN, f64::NEG_INFINITY] {
        refused("waiting", value, Why::Value);
    }
    // Set, it is taken, and the pipeline runs.
    image(&mut compile(&set("waiting", 2.0), &lib).unwrap().unwrap());
}

/// The plain pipeline, its world input streamed to the storage, any number of values waiting.
/// The caller never waits: values set with no run between all wait, none replaced. The
/// world's volume is changes: a run takes every value waiting, joined, so the runs are
/// the plain pipeline's (24 edits a run, the reader kept in step) after as many values as
/// arrived. With one value let wait, those set join the one waiting, none replaced: the
/// slower reader sees the same world as the plain pipeline after as many values.
#[test]
fn an_input_node_streams_to_its_reader() {
    let lib = mr_parts::library();
    let parse = mr_testing::pipeline_fed;
    let mut plain = fed(&parse("plain"), &lib).unwrap().unwrap();
    let plain: Vec<Image> = (0..2 * VALUES).map(|_| fed_image(&mut plain)).collect();
    let mut g = parse("plain");
    let (world, store) = (mr_testing::world(&g).to_string(), mr_testing::storage(&g).id.clone());
    let k = g.edges.iter().position(|e| e.from.instance == world && e.to.instance == store).unwrap();
    g.edges[k].timing = Timing::Asynchronous { knobs: vec![("waiting".into(), f64::INFINITY)] };
    let mut p = fed(&g, &lib).unwrap().unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(p.edge_shown(k).map(|e| &e.how), Some(&EdgeHow::Asynchronous { waiting: None }), "{:?}", p.edges());
    // Values set with no run between: all wait.
    for _ in 0..VALUES {
        p.feeder.feed(&mut p.compiled).unwrap();
    }
    // Of the edge any number waits on; of the world's states one waits, the newest.
    let none_replaced = |p: &CompiledPipeline| p.replaced().iter().all(|r| r.0 != "world.volume");
    assert!(none_replaced(&p), "{:?}", p.replaced());
    // The first run takes those and the one it sets; then one a run.
    let n = VALUES as usize;
    for f in 0..n {
        let got = fed_image(&mut p);
        assert_eq!(arrived(&p), (n + f + 1) as u64, "run {f}");
        assert!(got.rgb == plain[n + f].rgb, "run {f}: not the plain pipeline's after {} values", n + f + 1);
    }
    assert!(none_replaced(&p));
    // One may wait: three set join the one waiting, none replaced; the run takes them and the
    // one it sets. Then five more set, and a run.
    let mut one = g.clone();
    one.edges.iter_mut().filter(|e| e.timing.is_asynchronous()).for_each(|e| e.timing = Timing::Asynchronous { knobs: vec![("waiting".into(), 1.0)] });
    let mut p = fed(&one, &lib).unwrap().unwrap();
    for (set, seen) in [(3, 4), (5, 10)] {
        for _ in 0..set {
            p.feeder.feed(&mut p.compiled).unwrap();
        }
        assert!(none_replaced(&p), "{:?}", p.replaced());
        let got = fed_image(&mut p);
        assert_eq!(arrived(&p), seen as u64);
        assert!(got.rgb == plain[seen - 1].rgb, "not the plain pipeline's after {seen} values");
    }
}

/// Logs what it takes; gives `base` plus the number of its runs.
struct Tick {
    slow: Arc<Slow>,
    log: usize,
    base: u32,
    runs: u32,
}

impl DynInstance for Tick {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.slow.logs.lock().unwrap()[self.log].push(io.read::<Vec<u32>>(In::r#in).clone());
        self.runs += 1;
        io.write(Out::out, vec![self.base + self.runs]);
    }
}

fn tick(slow: Arc<Slow>) -> Node {
    let knob = |name| KnobDecl { name, ..Default::default() };
    once(
        vec![numbers("in")],
        numbers("out"),
        vec![knob("log"), knob("base")],
        move |k| Box::new(Tick { slow: slow.clone(), log: k.get("log") as usize, base: k.get("base") as u32, runs: 0 }),
    )
}

/// The node instance `id` of `node` writing into log `log`.
fn logging<'s>(s: &'s Pipeline, node: Planted, id: &str, log: i32) -> NodeInstance<'s> {
    s.add(node).named(id).knob("log", log)
}

/// The input `k` read by the producer `q` (log 0), whose value `f` (log 1) reads
/// asynchronously and is shown as `f`: `q`, and the edge from it.
fn through_q(s: &Pipeline) -> (NodeInstance<'_>, Edge<'_>) {
    let k = s.input("Vec<u32>").named("k");
    let q = logging(s, Planted::Note, "q", 0);
    let f = logging(s, Planted::Note, "f", 1);
    q.read(In::r#in, k);
    let e = f.read(In::r#in, q.out(Out::out)).asynchronous();
    s.output(f.out(Out::out)).named("f");
    (q, e)
}

/// How an edge is marked and gated.
type Mark = fn(Edge<'_>) -> Edge<'_>;
const PLAIN: Mark = |e| e;
const LATE: Mark = |e| e.late();
const ASYNC: Mark = |e| e.asynchronous();
const GATE: Mark = |e| e.gate(Gate::default());
const GATE_0: Mark = |e| e.gate(Gate::default().knob("latency", 0));
const GATE_2: Mark = |e| e.gate(Gate::default().knob("latency", 2));
const GATE_GATE: Mark = |e| e.gate(Gate::default()).gate(Gate::default());
const LATE_GATE: Mark = |e| e.late().gate(Gate::default());
const ASYNC_GATE: Mark = |e| e.asynchronous().gate(Gate::default());
const ASYNC_GATE_2: Mark = |e| e.asynchronous().gate(Gate::default().knob("latency", 2));
const ASYNC_GATE_GATE: Mark = |e| GATE_GATE(e.asynchronous());

/// A node of each `(id, node)` of `instances`, the value of the last one the output `shown`;
/// `wire` gives the edges between them.
fn wired_as<const N: usize>(
    shown: &str,
    instances: [(&str, Planted); N],
    wire: impl for<'s> FnOnce(&'s Pipeline, [NodeInstance<'s>; N]),
) -> BuiltPipeline {
    built(|s| {
        let made = instances.map(|(id, node)| s.add(node).named(id));
        s.output(made[N - 1].out(Out::out)).named(shown);
        wire(s, made);
    })
}

/// As [`wired_as`], the output under the last node's id.
fn wired<const N: usize>(
    instances: [(&str, Planted); N],
    wire: impl for<'s> FnOnce(&'s Pipeline, [NodeInstance<'s>; N]),
) -> BuiltPipeline {
    wired_as(instances[N - 1].0, instances, wire)
}

/// `g`, its node instance `t` put on the GPU where `gpu`.
fn t_on_gpu(g: &BuiltPipeline, gpu: bool) -> BuiltPipeline {
    let mut g = g.clone();
    if gpu {
        on_gpu(&mut g, |n| n.id == "t");
    }
    g
}

/// `g` as it runs natively and with its node instance `t` on the GPU, each with where it runs.
fn on_both(g: &BuiltPipeline) -> [(BuiltPipeline, &'static str); 2] {
    [(g.clone(), "natively"), (t_on_gpu(g, true), "on the GPU")]
}

const GIVEN: [(&str, Planted); 3] = [("b", Planted::Base), ("g", Planted::Give), ("t", Planted::Take)];
const TWICE: [(&str, Planted); 4] = [("b", Planted::Base), ("g", Planted::Give), ("h", Planted::Give), ("t", Planted::Take)];
const READ: [(&str, Planted); 4] = [("b", Planted::Base), ("c", Planted::Count), ("a", Planted::Reads), ("t", Planted::Take)];

/// `b`'s open function given by `g` to `t`: the edge into `g` marked `first`, that into `t`
/// `second`.
fn given(first: Mark, second: Mark) -> BuiltPipeline {
    wired(GIVEN, |_, [b, g, t]| {
        first(g.read(In::b, b.out(Out::f)));
        second(t.read(In::f, g.out(Out::f)));
    })
}

/// `b`'s open function given by `g` and then `h` to `t`, each edge marked in turn.
fn given_twice(first: Mark, second: Mark, third: Mark) -> BuiltPipeline {
    wired(TWICE, |_, [b, g, h, t]| {
        first(g.read(In::b, b.out(Out::f)));
        second(h.read(In::b, g.out(Out::f)));
        third(t.read(In::f, h.out(Out::f)));
    })
}

/// `t` reading what `a` makes of `b`'s open function and `c`'s count: the edge of the count
/// marked `count`, that into `t` as `taken` says.
fn read_by_a(count: Mark, taken: impl for<'s> FnOnce(Edge<'s>) -> Edge<'s>) -> BuiltPipeline {
    wired(READ, |_, [b, c, a, t]| {
        a.read(In::b, b.out(Out::f));
        count(a.read(In::n, c.out(Out::out)));
        taken(t.read(In::f, a.out(Out::f)));
    })
}

/// `added`, `b`, read by `t`, whose value is the output `o`, over an edge marked `mark`.
fn adds(mark: Mark) -> BuiltPipeline {
    wired_as("o", [("b", Planted::Added), ("t", Planted::Take)], |_, [b, t]| {
        mark(t.read(In::f, b.out(Out::f)));
    })
}

/// As [`adds`], with `give`, `g`, between them: the edge into `g` marked `first`, that into
/// `t` `second`.
fn adds_over(first: Mark, second: Mark) -> BuiltPipeline {
    wired_as("o", [("b", Planted::Added), ("g", Planted::Give), ("t", Planted::Take)], |_, [b, g, t]| {
        first(g.read(In::b, b.out(Out::f)));
        second(t.read(In::f, g.out(Out::f)));
    })
}

fn planted(slow: &Arc<Slow>, compiled_pipeline: impl FnOnce(&Pipeline), logs: usize) -> CompiledPipeline {
    let mut lib = library();
    lib.nodes_mut().extend([("number", maker(slow, number)), ("note", maker(slow, note)), ("tick", maker(slow, tick))]);
    *slow.logs.lock().unwrap() = vec![vec![]; logs];
    compile(&built(compiled_pipeline), &lib).unwrap().unwrap_or_else(|e| panic!("{e:?}"))
}

/// What log `log` got in each run that got something: each one number, `base` + 1, + 2, ...
fn each_once_in_order(slow: &Slow, log: usize, base: u32, what: &str) -> usize {
    let got = slow.logs.lock().unwrap()[log].clone();
    let mut values: Vec<u32> = got.iter().filter(|v| !v.is_empty()).map(|v| {
        assert_eq!(v.len(), 1, "{what}: {got:?}");
        v[0]
    }).collect();
    // A run nothing arrived in holds the last again.
    values.dedup();
    assert!(values.iter().copied().eq(base + 1..=base + values.len() as u32), "{what}: {got:?}");
    values.len()
}

#[test]
fn a_cycle_of_producers_runs_none_taking_a_value_twice() {
    let slow = Arc::new(Slow::default());
    let free = slow.clone();
    within(Duration::from_secs(60), move || free.let_all(), move || {
        for waiting in [1, 3] {
            let cycle = |s: &Pipeline| {
                let a = logging(s, Planted::Tick, "a", 0).knob("base", 100);
                let b = logging(s, Planted::Tick, "b", 1).knob("base", 200);
                let f = logging(s, Planted::Note, "f", 2);
                for (from, to) in [(a, b), (b, a), (a, f)] {
                    to.read(In::r#in, from.out(Out::out)).asynchronous().knob("waiting", waiting as f64);
                }
                s.output(f.out(Out::out)).named("f");
            };
            let mut p = planted(&slow, cycle, 3);
            let start = Instant::now();
            // `b`, which `a` alone reads, has each value taken; `a`, which the caller's section
            // reads too, runs for either, so each may miss some.
            let went = |p: &mut CompiledPipeline, n: usize| {
                while each_once_in_order(&slow, 0, 200, "a") < n || numbers_got(&slow, 1).len() < n || numbers_got(&slow, 2).len() < n {
                    assert!(start.elapsed() < Duration::from_secs(50), "{waiting}: the cycle stopped");
                    run_stored(p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
                }
            };
            went(&mut p, 10);
            let first = |log: usize| slow.logs.lock().unwrap()[log][0].clone();
            assert!(first(0).is_empty() || first(1).is_empty(), "the first to run found a value");
            for (log, what) in [(1, "b"), (2, "the caller's section")] {
                oldest_first(&numbers_got(&slow, log), what);
            }
            assert_eq!(of(&p.replaced(), "b"), 0, "{waiting}: read by `a` alone");
            println!("waiting={waiting}: a took {}, b {}, the caller's section {} values, none twice",
                each_once_in_order(&slow, 0, 200, "a"), numbers_got(&slow, 1).len(), numbers_got(&slow, 2).len());
        }
    });
}

#[test]
fn a_producer_feeding_itself_takes_each_of_its_values_in_its_next_run() {
    let slow = Arc::new(Slow::default());
    let itself = |s: &Pipeline| {
        let own = logging(s, Planted::Tick, "s", 0).knob("base", 300);
        let f = logging(s, Planted::Note, "f", 1);
        own.read(In::r#in, own.out(Out::out)).asynchronous();
        f.read(In::r#in, own.out(Out::out)).asynchronous();
        s.output(f.out(Out::out)).named("f");
    };
    let mut p = planted(&slow, itself, 2);
    let start = Instant::now();
    while slow.logged(0) < 10 {
        assert!(start.elapsed() < Duration::from_secs(60), "the producer stopped");
        run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
    }
    let got = slow.logs.lock().unwrap()[0].clone();
    assert!(got[0].is_empty(), "{got:?}");
    assert!(got[1..].iter().enumerate().all(|(k, v)| *v == [301 + k as u32]), "{got:?}");
    each_once_in_order(&slow, 1, 300, "f");
    // No run taking: it stops as many runs ahead as may wait.
    let taken = each_once_in_order(&slow, 1, 300, "f");
    runs_stop_at_with(&p, || slow.logged(0) as u64, || taken as u64 + 1, "s");
}

#[test]
fn an_input_read_by_a_producer_reaches_its_later_runs() {
    let slow = Arc::new(Slow::default());
    let fed = |s: &Pipeline| {
        through_q(s);
    };
    let mut p = planted(&slow, fed, 2);
    assert_eq!(p.inputs(), [("k".to_string(), "Vec<u32>".to_string())]);
    let all_runs = |p: &mut CompiledPipeline, n: usize| {
        for _ in 0..n {
            run_stored(p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    all_runs(&mut p, 5);
    assert!(slow.logs.lock().unwrap()[0].iter().all(Vec::is_empty), "unset: empty");
    p.set_input("k", &InputElement::of("Vec<u32>", &[]), vec![7, 8]).unwrap();
    let from = slow.logged(0);
    let start = Instant::now();
    while !slow.logs.lock().unwrap()[1].contains(&vec![7, 8]) {
        assert!(start.elapsed() < Duration::from_secs(30), "the value never reached the caller's section");
        all_runs(&mut p, 1);
    }
    all_runs(&mut p, 5);
    let got = slow.logs.lock().unwrap()[0].clone();
    // The run going on when the value was set may have read before it.
    assert!(got.len() > from + 1 && got[from + 1..].iter().all(|v| *v == [7, 8]), "after run {from}: {got:?}");
    assert!(p.set_input("nobody", &InputElement::of("Vec<u32>", &[]), vec![]).is_err());
}

/// A producer whose input the caller sets at every run, more often than it runs, still runs:
/// the values set arrive, in order. Through a gate each value set waits its turn (as many as
/// the edge lets, the newest replacing the oldest): each arrives at most once. Without, as many
/// as there are wait: what arrived is every value the producer gave so far, none lost.
#[test]
fn a_producer_set_faster_than_it_runs_delivers() {
    let slow = Arc::new(Slow::default());
    // Whether each value arrives at most once: an input node held by a producer's node holds
    // its value from run to run, one led through a gate is a value of an asynchronous edge.
    let held: fn(&Pipeline) = |s| {
        let (q, e) = through_q(s);
        q.knob("delay", 20);
        e.knob("waiting", f64::INFINITY);
    };
    let gated: fn(&Pipeline) = |s| {
        let k = s.input("Vec<u32>").named("k");
        let f = logging(s, Planted::Note, "f", 1);
        let e = f.read(In::r#in, k).asynchronous().knob("waiting", 2);
        e.gate(Gate::default().knob("latency", 20));
        s.output(f.out(Out::out)).named("f");
    };
    for (compiled_pipeline, once) in [(held, false), (gated, true)] {
        let text = built(compiled_pipeline);
        let mut p = planted(&slow, compiled_pipeline, 2);
        let start = Instant::now();
        let mut set = 0;
        let arrived = || numbers_got(&slow, 1);
        while arrived().iter().collect::<std::collections::HashSet<_>>().len() < 5 {
            assert!(start.elapsed() < HANG, "{text}: set {set} times, arrived {:?}", arrived());
            set += 1;
            p.set_input("k", &InputElement::of("Vec<u32>", &[]), vec![set]).unwrap();
            run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
        }
        // Set no more: the last one set arrives.
        runs_until(&mut p, |_| arrived().contains(&set), "the last value never arrived");
        let mut got = arrived();
        assert!(got.windows(2).all(|w| w[0] <= w[1]) && got.iter().all(|&v| v >= 1 && v <= set), "{text}: {got:?}");
        got.dedup();
        let mut gave = numbers_got(&slow, 0);
        gave.dedup();
        assert!(once || gave.starts_with(&got), "{text}: gave {gave:?}, arrived {got:?}");
    }
}

/// A source counting its runs read in its producer, observed on and off on the running pipeline:
/// what its runs gave is shown in order, the last held where nothing arrived since.
#[test]
fn an_edge_within_a_producer_observed_shows_its_runs_in_order() {
    let slow = Arc::new(Slow::default());
    let within_q = |s: &Pipeline| {
        let n = s.add(Planted::Number).named("n");
        let q = logging(s, Planted::Note, "q", 0);
        let f = logging(s, Planted::Note, "f", 1);
        q.read(In::r#in, n.out(Out::out));
        f.read(In::r#in, q.out(Out::out)).asynchronous();
        s.output(f.out(Out::out)).named("f");
    };
    let mut p = planted(&slow, within_q, 2);
    let mut last = 0;
    for round in 0..3 {
        p.observe(0, Some("seen")).unwrap_or_else(|e| panic!("{e}"));
        let start = Instant::now();
        let mut shown = 0;
        while shown < 5 {
            assert!(start.elapsed() < Duration::from_secs(30), "round {round}: {shown} shown");
            let out = run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
            for &v in out.iter().find(|o| o.0 == "seen").expect("observed").1.iter() {
                assert!(v >= last, "round {round}: {v} after {last}");
                shown += usize::from(v > last);
                last = v;
            }
        }
        p.observe(0, None).unwrap_or_else(|e| panic!("{e}"));
        run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
    }
}

/// What `counts` says of node instance `instance` (0 when it says nothing).
fn of(counts: &[(String, u64)], instance: &str) -> u64 {
    counts.iter().find(|(n, _)| n == instance).map_or(0, |c| c.1)
}

/// The numbers a reader got in the runs that got any, each run one number: one held while
/// nothing arrives, got again by each such run, once.
fn numbers_got(slow: &Slow, log: usize) -> Vec<u32> {
    let mut got: Vec<u32> = slow.logs.lock().unwrap()[log].iter().filter(|v| !v.is_empty()).map(|v| {
        assert_eq!(v.len(), 1, "{v:?}");
        v[0]
    }).collect();
    got.dedup();
    got
}

/// The caller's section's source `src` (1, 2, 3, ... a run) read by a slow producer `q` (`delay` ms
/// a run) over an edge on which `waiting` may wait; `q`'s value read back by the caller's section's
/// `g`.
fn from_the_run(slow: &Arc<Slow>, waiting: f64, delay: u64) -> CompiledPipeline {
    let read_back = |s: &Pipeline| {
        let src = s.add(Planted::Number).named("src");
        let q = logging(s, Planted::Note, "q", 0).knob("delay", delay as f64);
        let g = logging(s, Planted::Note, "g", 1);
        q.read(In::r#in, src.out(Out::out)).asynchronous().knob("waiting", waiting);
        g.read(In::r#in, q.out(Out::out)).asynchronous().knob("waiting", waiting);
        s.output(src.out(Out::out)).named("s");
        s.output(g.out(Out::out)).named("g");
    };
    // The caller's section's source and what it reads back arrive together: one section, the
    // caller's.
    let mut lib = library();
    lib.nodes_mut().extend([("number", maker(slow, number)), ("note", maker(slow, note))]);
    let mut g = built(read_back);
    mr_testing::together(&mut g, &mut lib);
    *slow.logs.lock().unwrap() = vec![vec![]; 2];
    let mut p = compile(&g, &lib).unwrap().unwrap_or_else(|e| panic!("{e:?}"));
    let shown = p.edges().iter().find(|e| e.edge == "src.out -> q.in").unwrap().clone();
    assert!(shown.replaces && shown.to_string().contains(mr_core::REPLACES), "{shown}");
    assert!(!p.edges().iter().find(|e| e.edge == "q.out -> g.in").unwrap().replaces);
    assert_eq!(p.outputs().iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), ["o.s", "o.g"]);
    run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
    p
}

#[test]
fn a_producer_reading_the_run_never_holds_it_and_replaced_values_are_counted() {
    let slow = Arc::new(Slow::default());
    let free = slow.clone();
    within(Duration::from_secs(60), move || free.let_all(), move || {
        // One may wait: the producer, ten times slower than needed, sees values in order with
        // gaps, the run never held; every value given was replaced, taken or waits.
        let mut p = from_the_run(&slow, 1.0, 100);
        let start = Instant::now();
        let mut given = 1;
        // Held at each of its runs, it would give no value replacing another.
        while of(&p.replaced(), "src") == 0 || of(&p.arrived(), "src") < 2 {
            assert!(start.elapsed() < Duration::from_secs(30), "replaced {:?}, taken {:?}", p.replaced(), p.arrived());
            run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
            given += 1;
            std::thread::sleep(Duration::from_millis(10));
        }
        let (replaced, taken) = (of(&p.replaced(), "src"), of(&p.arrived(), "src"));
        assert!(replaced + taken <= given && given - replaced - taken <= 1, "replaced {replaced} + taken {taken} vs given {given}");
        let got = numbers_got(&slow, 0);
        assert!(got.windows(2).all(|w| w[0] < w[1]) && got.len() < given as usize, "{got:?}");
        // What the producer gave reaches the caller's section.
        while numbers_got(&slow, 1).is_empty() {
            assert!(start.elapsed() < Duration::from_secs(30), "nothing came back");
            run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
            std::thread::sleep(Duration::from_millis(10));
        }
        let back = numbers_got(&slow, 1);
        assert!(back.windows(2).all(|w| w[0] < w[1]) && back.iter().all(|v| numbers_got(&slow, 0).contains(v)), "{back:?}");
        println!("waiting=1: {} of {given} given taken, {replaced} replaced; came back {back:?}", got.len());
        drop(p);

        // Any number may wait: every value once in order, none replaced.
        let mut p = from_the_run(&slow, f64::INFINITY, 5);
        for _ in 0..29 {
            run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
        }
        let start = Instant::now();
        while numbers_got(&slow, 0).len() < 30 {
            assert!(start.elapsed() < Duration::from_secs(30), "stopped at {:?}", numbers_got(&slow, 0));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(numbers_got(&slow, 0), (1..=30).collect::<Vec<u32>>());
        assert_eq!((of(&p.replaced(), "src"), of(&p.arrived(), "src")), (0, 30));
        while numbers_got(&slow, 1).len() < 30 {
            assert!(start.elapsed() < Duration::from_secs(30), "came back {:?}", numbers_got(&slow, 1));
            run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
        }
        assert_eq!(numbers_got(&slow, 1)[..30], (1..=30).collect::<Vec<u32>>());
    });
}

/// A planted type of open functions (natively a function of a number).
type Opened = std::sync::Arc<dyn Fn(u32) -> u32 + Send + Sync>;

/// A planted node with a count as its state, raised by `step` each run; its open functions
/// add the count (and, given one, what the open functions it calls give for 0).
struct Counter {
    count: u32,
    step: u32,
}

impl DynInstance for Counter {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            self.count += self.step;
            return;
        }
        let count = self.count;
        // The counting by 1 calls another (see `opened_parts`).
        let called: Option<Opened> = (self.step == 1).then(|| io.read::<Opened>(In::b).clone());
        io.write::<Opened>(Out::f, std::sync::Arc::new(move |x: u32| x + count + called.as_ref().map_or(0, |c| c(0))));
    }
    fn words_version(&self) -> u64 {
        self.count as u64
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.count]]
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        self.count = words[0][0];
    }
}

/// Hands on what the open functions it takes give for a number.
struct Asks(u32);

impl DynInstance for Asks {
    fn call(&mut self, _: usize, io: &mut Io) {
        let f = io.read::<Opened>(In::f).clone();
        io.write(Out::out, vec![f(self.0)]);
    }
}

/// The API holding words the planted are written for.
fn words_api() -> &'static str {
    mr_testing::planted::apis(&mr_parts::library()).1
}

/// Numbers with a stored form in the API holding words too (one `u32` each).
fn words_numbers(name: &'static str) -> Port {
    static TYPES: std::sync::OnceLock<[mr_core::ApiType; 1]> = std::sync::OnceLock::new();
    let types = TYPES.get_or_init(|| [mr_core::ApiType { api: words_api(), name: "u32", decls: "" }]);
    let mut port = numbers(name);
    port.stored.as_mut().expect("stored").types = types;
    port
}

/// The code of the planted counting nodes and reader in the API holding words.
const COUNTER_CODE: &str = "@group(0) @binding($bind.0) var<storage, read_write> $self.count: array<u32>;\n\
     fn $self.f.f(x: u32) -> u32 { return x + $self.count[0]; }\n";
const CALLING_CODE: &str = "@group(0) @binding($bind.0) var<storage, read_write> $self.count: array<u32>;\n\
     fn $self.f.f(x: u32) -> u32 { return x + $self.count[0] + $b.f(0u); }\n";
const ASKING_CODE: &str = "fn $self.run() -> u32 { return $f.f(0u); }\n";

/// A planted counting source of open functions (`base`: by 100, calling nothing; `give`: by 1,
/// calling one, which it may take asynchronously), and a reader taking them asynchronously, the type stating an empty value
/// (every number 0) or not; their open functions and the reader also in the API holding words.
fn opened_parts(empty: bool) -> [Node; 3] {
    let mut port = Port::of::<Opened>("f").functions(const { &[EdgeFn::closure("f", &[("x", passed::COUNT)], passed::COUNT)] });
    if empty {
        static EMPTY: std::sync::OnceLock<[(&'static str, &'static str); 1]> = std::sync::OnceLock::new();
        let code = EMPTY.get_or_init(|| [(words_api(), "fn $self.value.f(x: u32) -> u32 { return 0u; }\n")]);
        port = port.empty(mr_core::Empty { native: || Box::new(std::sync::Arc::new(|_: u32| 0u32) as Opened), code, offers: &[] });
    }
    let native: Vec<&'static str> = mr_parts::library().native_apis();
    let both: Vec<&'static str> = native.iter().copied().chain([words_api()]).collect();
    let counter = |calls: bool, new: fn(&Knobs) -> Box<dyn DynInstance>| {
        let mut reads = vec![Read::State];
        if calls {
            reads.push(Read::Input { input: 0, how: Access::Calls });
        }
        Node {
            inputs: if calls { vec![Port { name: "b", ..port.clone() }] } else { vec![] },
            outputs: vec![port.clone()],
            functions: vec![
                FnDecl { reads: vec![Read::State], writes: vec![Write::State], apis: native.clone(), pure: false, ..FnDecl::new("tick", Domain::Once) },
                FnDecl {
                    reads,
                    writes: vec![Out::f.write(mr_core::Out::Callable)],
                    apis: both.clone(),
                    ..FnDecl::new("f", Domain::Open)
                },
            ],
            code: vec![(words_api(), if calls { CALLING_CODE } else { COUNTER_CODE })],
            doc: "A planted node instance.",
            ..Node::new(mr_core::instance_maker(new))
        }
    };
    let base = counter(false, |_| Box::new(Counter { count: 0, step: 100 }));
    let give = counter(true, |_| Box::new(Counter { count: 0, step: 1 }));
    let mut take = once(vec![port], words_numbers("out"), vec![], |_| Box::new(Asks(0)));
    take.functions[0].reads = vec![Read::Input { input: 0, how: Access::Calls }];
    take.functions[0].apis = both;
    take.code = vec![(words_api(), ASKING_CODE)];
    [base, give, take]
}

fn opened(empty: bool) -> Library {
    let mut lib = mr_parts::library();
    let parts: [fn() -> Node; 3] = if empty {
        [|| opened_parts(true)[0].clone(), || opened_parts(true)[1].clone(), || opened_parts(true)[2].clone()]
    } else {
        [|| opened_parts(false)[0].clone(), || opened_parts(false)[1].clone(), || opened_parts(false)[2].clone()]
    };
    lib.nodes_mut().extend([(Planted::Base.name(), mr_core::node_maker(parts[0])), (Planted::Give.name(), mr_core::node_maker(parts[1])), (Planted::Take.name(), mr_core::node_maker(parts[2]))]);
    lib
}

#[test]
fn open_functions_cross_as_the_state_of_the_nodes_they_are_made_over() {
    let pipeline = given(PLAIN, ASYNC);
    // Without an empty value: a mismatch of types.
    let e = compile(&pipeline, &opened(false)).unwrap().err().expect("refused");
    assert!(e.len() == 1 && e[0].why == Why::TypeMismatch && e[0].at.starts_with("g.f -> "), "{e:?}");
    // With one: each value the producer finished, the open functions over the state of the
    // source and of the node they call as the run ended (k runs: k + 100 k), arrives in one
    // run, oldest first; a run with none holds the empty value (0). The reading pipeline
    // made its own nodes: what they give comes from the words alone.
    // The reader natively, then on the GPU (the open functions compiled into it, their nodes'
    // state uploaded there).
    arrive_counted(&pipeline, "", 101);
}

/// What arrived of the values `given`, a run each: those other than `empty`, one held between
/// arrivals and called again by the runs none arrived in once.
fn each_arrival(given: &[u32], empty: u32) -> Vec<u32> {
    let mut arrived: Vec<u32> = given.iter().copied().filter(|&x| x != empty).collect();
    arrived.dedup();
    arrived
}

/// `text` (the planted counting sources read asynchronously by `t`) run with the reader
/// natively, then on the GPU: the first five values arrived are `per` k for the k-th.
fn arrive_counted(g: &BuiltPipeline, how: &str, per: u32) {
    for (pipeline, on) in on_both(g) {
        let Some(p) = compile(&pipeline, &opened(true)) else {
            eprintln!("SKIPPED: {on}");
            continue;
        };
        let mut p = p.unwrap_or_else(|e| panic!("{how}{on}: {e:?}"));
        let start = Instant::now();
        let (mut got, mut empty) = (vec![], 0);
        while got.len() < 5 {
            assert!(start.elapsed() < Duration::from_secs(30), "{how}{on}: arrived {got:?}");
            let out = run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{how}{on}: {f}"));
            match out.iter().find(|o| o.0 == "t").expect("an output").1[0] {
                0 => empty += 1,
                // Held between arrivals: called again by a run none arrived in.
                v if got.last() == Some(&v) => {}
                v => got.push(v),
            }
        }
        assert_eq!(got, (1..=5).map(|k| per * k).collect::<Vec<u32>>(), "{how}{on}");
        println!("{how}{on}: arrived {got:?}, {empty} runs empty");
    }
}

#[test]
fn open_functions_crossing_gates_arrive_as_ungated() {
    // The state of the nodes they are made over crosses each gate in the producer, which makes
    // them again past it; the reading pipeline makes those again from what arrived.
    let at_5: Mark = |e| e.asynchronous().gate(Gate::default().knob("latency", 5));
    for (first, second, how) in [
        (PLAIN, ASYNC_GATE, "the asynchronous edge gated, "),
        (PLAIN, at_5, "the asynchronous edge gated at 5 ms, "),
        (GATE_2, ASYNC_GATE, "both edges gated, "),
        (GATE, ASYNC, "the called edge gated, "),
    ] {
        arrive_counted(&given(first, second), how, 101);
    }
}

/// Gives [1], [2], [3], ... one a run.
struct Count(u32);

impl DynInstance for Count {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += 1;
        io.write(Out::out, vec![self.0]);
    }
}

/// A planted node whose open functions read a stored value: they add the first number of
/// `n` and what the open functions of `b` give for 0.
struct Reads;

impl DynInstance for Reads {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (called, n) = (io.read::<Opened>(In::b).clone(), io.read::<Vec<u32>>(In::n).first().copied().unwrap_or(0));
        io.write::<Opened>(Out::f, std::sync::Arc::new(move |x: u32| x + n + called(0)));
    }
}

const READS_CODE: &str = "fn $self.f.f(x: u32) -> u32 { return x + $any.n(0u) + $b.f(0u); }\n";

/// The planted counting parts ([`opened`], with an empty value) and `count` (numbers counting
/// runs) and `reads` (open functions reading a stored value, [`Reads`]), also in the API
/// holding words.
fn reading() -> Library {
    let mut lib = opened(true);
    let count = || once(vec![], words_numbers("out"), vec![], |_| Box::new(Count(0)));
    lib.nodes_mut().push((Planted::Count.name(), mr_core::node_maker(count)));
    let reads = || {
        let port = opened_parts(true)[0].outputs[0].clone();
        let both: Vec<&'static str> =
            library().native_apis().into_iter().chain([words_api()]).collect();
        Node {
            inputs: vec![Port { name: "b", ..port.clone() }, words_numbers("n")],
            outputs: vec![port],
            functions: vec![FnDecl {
                reads: vec![Read::Input { input: 0, how: Access::Calls }, In::n.read(Access::AtAny)],
                writes: vec![Write::Output { port: 0, how: mr_core::Out::Callable }],
                apis: both,
                ..FnDecl::new("f", Domain::Open)
            }],
            code: vec![(words_api(), READS_CODE)],
            doc: "A planted node instance.",
            ..Node::new(mr_core::instance_maker(|_| Box::new(Reads)))
        }
    };
    lib.nodes_mut().push((Planted::Reads.name(), mr_core::node_maker(reads)));
    // `take`, asking for 7.
    lib.nodes_mut().push(("take7", mr_core::node_maker(|| Node {
        new: mr_core::instance_maker(|_| Box::new(Asks(7))),
        code: vec![(words_api(), "fn $self.run() -> u32 { return $f.f(7u); }\n")],
        ..opened_parts(true)[2].clone()
    })));
    lib
}

/// `text` run as [`arrive_counted`] does, over the library with the reading sections.
fn arrive_reading(g: &BuiltPipeline, how: &str, per: u32) {
    for (pipeline, on) in on_both(g) {
        let Some(p) = compile(&pipeline, &reading()) else {
            eprintln!("SKIPPED: {on}");
            continue;
        };
        let mut p = p.unwrap_or_else(|e| panic!("{how}{on}: {e:?}"));
        let start = Instant::now();
        let (mut got, mut empty) = (vec![], 0);
        while got.len() < 5 {
            assert!(start.elapsed() < Duration::from_secs(30), "{how}{on}: arrived {got:?}");
            let out = run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{how}{on}: {f}"));
            match out.iter().find(|o| o.0 == "t").expect("an output").1[0] {
                0 => empty += 1,
                // Held between arrivals: called again by a run none arrived in.
                v if got.last() == Some(&v) => {}
                v => got.push(v),
            }
        }
        assert_eq!(got, (1..=5).map(|k| per * k).collect::<Vec<u32>>(), "{how}{on}");
        println!("{how}{on}: arrived {got:?}, {empty} runs empty");
    }
}

#[test]
fn open_functions_reading_a_stored_value_carry_it_across() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    // The producer's run k: `c` gives [k], `b` counts 100 k; the open functions of `a` read
    // both, so what arrives gives k + 100 k: the stored value crossed beside the nodes' words.
    for (count, taken, how) in [
        (PLAIN, ASYNC, "asynchronous, "),
        (PLAIN, ASYNC_GATE_2, "asynchronous and gated at 2 ms, "),
        (GATE, ASYNC, "the value's edge gated, "),
    ] {
        arrive_reading(&read_by_a(count, taken), how, 101);
    }
    // Read by two nodes of the closure (crossing once): k + (k + 100 k).
    let twice = [("b", Planted::Base), ("c", Planted::Count), ("a", Planted::Reads), ("d", Planted::Reads), ("t", Planted::Take)];
    let two = wired(twice, |_, [b, c, a, d, t]| {
        a.read(In::b, b.out(Out::f));
        d.read(In::b, a.out(Out::f));
        a.read(In::n, c.out(Out::out));
        d.read(In::n, c.out(Out::out));
        t.read(In::f, d.out(Out::f)).asynchronous();
    });
    arrive_reading(&two, "read twice, ", 102);
    // Through a gate in the reader's own run (latency 0 and 2 ms): run k gives k + 100 k.
    for (latency, gated) in [(0, GATE_0), (2, GATE_2)] {
        for (pipeline, on) in on_both(&read_by_a(PLAIN, gated)) {
            let Some(p) = compile(&pipeline, &reading()) else {
                eprintln!("SKIPPED: {on}");
                continue;
            };
            let mut p = p.unwrap_or_else(|e| panic!("gated at {latency} ms {on}: {e:?}"));
            let got: Vec<u32> = (0..5)
                .map(|_| run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}")).iter().find(|o| o.0 == "t").unwrap().1[0])
                .collect();
            assert_eq!(got, (1..=5).map(|k| 101 * k).collect::<Vec<u32>>(), "gated at {latency} ms {on}");
        }
    }
    // Every piece lost: a hole of zeros in the place of each word (`b`'s count, the value
    // read), so the run goes on over them: 0 + [0] + 0, asked for 7 to be told from the empty
    // value's 0. One piece a word and a seed losing some: each word as sent or zero.
    let whole = Gate::default().knob("loss", 1);
    let pieces = Gate::default().knob("loss", 0.5).knob("piece", 4).knob("seed", 3);
    for (gate, lost) in [(whole, true), (pieces, false)] {
        for gpu in [false, true] {
            for (timing, apart) in [(PLAIN, false), (ASYNC, true)] {
                let mut g = read_by_a(PLAIN, |e| timing(e).gate(gate.clone()));
                instance_mut(&mut g, "t").node = "take7".into();
                let text = t_on_gpu(&g, gpu);
                let Some(p) = compile(&text, &reading()) else { continue };
                let mut p = p.unwrap_or_else(|e| panic!("{text}: {e:?}"));
                let (start, mut got) = (Instant::now(), vec![]);
                while got.len() < 12 {
                    assert!(start.elapsed() < Duration::from_secs(30), "{text}: gave {got:?}");
                    let taken = |p: &CompiledPipeline| p.arrived().iter().map(|a| a.1).sum::<u64>();
                    let before = taken(&p);
                    let out = run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{text}: {f}"));
                    // Apart, a run none arrived in calls the one held again: no value of its own.
                    let fresh = !apart || taken(&p) > before;
                    got.extend(Some(out.iter().find(|o| o.0 == "t").unwrap().1[0]).filter(|&v| v != 0 && fresh));
                }
                for (k, &v) in (1..).zip(&got) {
                    let v = v - 7;
                    let whole: &[u32] = if lost { &[0] } else { &[0, k, 100 * k, 101 * k] };
                    assert!(whole.contains(&v), "{text}: value {k} of {got:?}");
                }
                assert!(lost || (got.iter().any(|&v| v != 7) && (1..).zip(&got).any(|(k, &v)| v != 7 + 101 * k)), "{text}: {got:?}");
            }
        }
    }
}

#[test]
fn late_open_functions_read_what_they_read_as_it_stood_the_run_before() {
    // Run k: `c` gives [k], `b` counts 100 k. `a` reads `c` late (k - 1) and is read late
    // itself: run k calls `a` as it stood at the end of run k - 1, over `b` then (100 (k -
    // 1)) and `n` then (k - 2, the value of two runs before); the first run calls the
    // empty value, the second reads `n` empty.
    let want = vec![0, 100, 201, 302, 403];
    for (pipeline, on) in on_both(&read_by_a(LATE, LATE)) {
        let Some(p) = compile(&pipeline, &reading()) else {
            eprintln!("SKIPPED: {on}");
            continue;
        };
        let mut p = p.unwrap_or_else(|e| panic!("{on}: {e:?}"));
        let got: Vec<u32> = (0..5)
            .map(|_| run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{on}: {f}")).iter().find(|o| o.0 == "t").unwrap().1[0])
            .collect();
        assert_eq!(got, want, "{on}");
    }
}

#[test]
fn late_open_functions_call_late_ones_as_they_stood_the_run_before() {
    // Run k: `b` counts 100 k, `g` and `h` count k. `t` calls `g` late, which calls `b`
    // late: `g` as it stood at the end of run k - 1 (k - 1), over `b` as `g` then called it,
    // at the end of run k - 2 (100 (k - 2)); the first run calls the empty value (0), the
    // second `g` calling `b` empty.
    let two = &given(LATE, LATE);
    // A chain of three: `h` (k - 1) calls `g` (k - 2) calls `b` (100 (k - 3)).
    let three = &given_twice(LATE, LATE, LATE);
    let five = |v: &[u32]| v.len() == 5;
    for gpu in [false, true] {
        let Some(got) = given_by_t(two, gpu, five) else {
            eprintln!("SKIPPED: on the GPU");
            continue;
        };
        assert_eq!(got, vec![0, 1, 102, 203, 304], "two, gpu {gpu}");
        assert_eq!(given_by_t(three, gpu, five).unwrap(), vec![0, 1, 3, 105, 207], "three, gpu {gpu}");
    }
    // `b` raised on the GPU, its state written there in place: the words of two runs before
    // are a copy of their own.
    let mut ticking = two.clone();
    instance_mut(&mut ticking, "b").node = "ticking".into();
    on_gpu(&mut ticking, |n| n.id != "g");
    if let Some(p) = compile(&ticking, &wordless()) {
        let mut p = p.unwrap_or_else(|e| panic!("{e:?}"));
        let got: Vec<u32> = (0..5).map(|_| run_stored(&mut p, SCREEN).unwrap().iter().find(|o| o.0 == "t").unwrap().1[0]).collect();
        assert_eq!(got, vec![0, 1, 102, 203, 304], "b ticking on the GPU");
    }
    // `b` raised from what `t` gives, so after every function calling open functions late has
    // run: `b` as the run before ended needs no copy for those calling it in the run, but for
    // `g` late over it, which takes its words at the next run's start.
    let looped = [("b", Planted::TickingFed), ("g", Planted::Give), ("t", Planted::Take)];
    let mut fed = wired(looped, |_, [b, g, t]| {
        b.read(In::n, t.out(Out::out));
        g.read(In::b, b.out(Out::f)).late();
        t.read(In::f, g.out(Out::f)).late();
    });
    on_gpu(&mut fed, |n| n.id != "g");
    if let Some(p) = compile(&fed, &wordless()) {
        let mut p = p.unwrap_or_else(|e| panic!("{e:?}"));
        let got: Vec<u32> = (0..6).map(|_| run_stored(&mut p, SCREEN).unwrap().iter().find(|o| o.0 == "t").unwrap().1[0]).collect();
        assert_eq!(got, vec![0, 1, 102, 203, 304, 405], "b raised last");
    }
    // Late edges calling each other in a cycle would need as many runs as have run.
    let cycle = wired([("g", Planted::Give), ("h", Planted::Give), ("t", Planted::Take)], |_, [g, h, t]| {
        h.read(In::b, g.out(Out::f)).late();
        g.read(In::b, h.out(Out::f)).late();
        t.read(In::f, h.out(Out::f)).late();
    });
    let e = compile(&cycle, &opened(true)).unwrap().err().expect("refused");
    assert!(!e.is_empty() && e.iter().all(|e| e.why == Why::SelfReference), "{e:?}");
}

/// A planted node as `Counter`, except that it cannot take its words back.
struct NoWords(Counter);

impl DynInstance for NoWords {
    fn call(&mut self, f: usize, io: &mut Io) {
        self.0.call(f, io);
    }
    fn words_version(&self) -> u64 {
        self.0.words_version()
    }
    fn words(&self) -> Vec<Vec<u32>> {
        self.0.words()
    }
}

/// The counting by 100 raised in the API holding words too.
const TICKING_CODE: &str = "@group(0) @binding($bind.0) var<storage, read_write> $self.count: array<u32>;\n\
     fn $self.f.f(x: u32) -> u32 { return x + $self.count[0]; }\n\
     fn $self.tick() { $self.count[0] = $self.count[0] + 100u; }\n";

/// The same, raised by 100 whatever the numbers it reads.
const TICKING_FED_CODE: &str = "@group(0) @binding($bind.0) var<storage, read_write> $self.count: array<u32>;\n\
     fn $self.f.f(x: u32) -> u32 { return x + $self.count[0]; }\n\
     fn $self.tick() { $self.count[0] = $self.count[0] + max(100u, min($any.n(0u), 1u)); }\n";

/// The planted counting parts ([`opened`], with an empty value) and the counting by 100 as
/// `base_nw` (cannot take its words), `ticking` (raised in the API holding words too),
/// `ticking_fed` (so too, after what it reads) and `ticking_nw` (both the first).
fn wordless() -> Library {
    let mut lib = opened(true);
    lib.nodes_mut().push(("base_nw", mr_core::node_maker(|| Node { new: mr_core::instance_maker(|_| Box::new(NoWords(Counter { count: 0, step: 100 }))), ..opened_parts(true)[0].clone() })));
    fn ticking(new: fn(&Knobs) -> Box<dyn DynInstance>) -> Node {
        let mut c = opened_parts(true)[0].clone();
        c.functions[0].apis = c.functions[1].apis.clone();
        c.code = vec![(words_api(), TICKING_CODE)];
        Node { new: mr_core::instance_maker(new), ..c }
    }
    lib.nodes_mut().push(("ticking", mr_core::node_maker(|| ticking(|_| Box::new(Counter { count: 0, step: 100 })))));
    lib.nodes_mut().push(("ticking_fed", mr_core::node_maker(|| {
        let mut c = ticking(|_| Box::new(Counter { count: 0, step: 100 }));
        c.inputs = vec![words_numbers("n")];
        c.functions[0].reads.push(Read::Input { input: 0, how: Access::AtAny });
        c.code = vec![(words_api(), TICKING_FED_CODE)];
        c
    })));
    lib.nodes_mut().push(("ticking_nw", mr_core::node_maker(|| ticking(|_| Box::new(NoWords(Counter { count: 0, step: 100 }))))));
    lib
}

#[test]
fn open_functions_called_natively_over_words_need_their_node_to_take_them() {
    // An open function runs where its caller runs, over its state in a form its node
    // gives: called natively over words (arrived from another pipeline, or living on the GPU),
    // a node that cannot take its words lacks the implementation that placement needs.
    let called = |node: Planted, mark: Mark| {
        wired([("b", node), ("t", Planted::Take)], |_, [b, t]| {
            mark(t.read(In::f, b.out(Out::f)));
        })
    };
    let arrive = called(Planted::BaseNw, ASYNC);
    let e = compile(&arrive, &wordless()).unwrap().err().expect("refused");
    assert!(e == [(Why::Unfit, "b as it arrived.f")], "{e:?}");
    arrive_counted(&called(Planted::Base, ASYNC), "taking its words, ", 100);
    let ticking = |node: Planted| {
        let mut g = called(node, PLAIN);
        on_gpu(&mut g, |n| n.id == "b");
        g
    };
    let Some(p) = compile(&ticking(Planted::Ticking), &wordless()) else {
        eprintln!("SKIPPED: on the GPU");
        return;
    };
    // Taking its words: run k gives the count raised on the GPU, 100 k.
    let mut p = p.unwrap_or_else(|e| panic!("{e:?}"));
    let got: Vec<u32> = (0..3).map(|_| run_stored(&mut p, SCREEN).unwrap().iter().find(|o| o.0 == "t").unwrap().1[0]).collect();
    assert_eq!(got, vec![100, 200, 300]);
    let e = compile(&ticking(Planted::TickingNw), &wordless()).unwrap().err().expect("refused");
    assert!(e.len() == 1 && e[0].why == Why::Unfit && e[0].at.starts_with("b."), "{e:?}");
}

/// Open functions observed whose state arrived, called by their reader in the API holding words:
/// a handle has a value where their node takes its words; where it takes none it says why,
/// in the pipeline's text and observed while running, the reader going on as it did.
#[test]
fn a_handle_over_a_state_whose_node_takes_no_words_says_why() {
    for (node, takes) in [(Planted::Base, true), (Planted::BaseNw, false)] {
        let taken = wired([("b", node), ("t", Planted::Take)], |_, [b, t]| {
            t.read(In::f, b.out(Out::f)).asynchronous();
        });
        for written in [true, false] {
            let mut g = t_on_gpu(&taken, true);
            if written {
                g.edges[0].observe = Some("seen".into());
            }
            let Some(p) = compile(&g, &wordless()) else { return eprintln!("SKIPPED: no GPU") };
            let mut p = p.unwrap_or_else(|e| panic!("{e:?}"));
            if !written {
                runs_until(&mut p, |p| of(&p.arrived(), "b") > 0, "nothing arrived");
                p.observe(0, Some("seen")).unwrap_or_else(|e| panic!("{e}"));
            }
            let handles = p.handles();
            assert!(handles.len() == 1 && handles[0].0 == "seen" && handles[0].1.is_ok() == takes, "{node:?}: {handles:?}");
            let start = Instant::now();
            let mut came = 0;
            while came < 3 {
                assert!(start.elapsed() < Duration::from_secs(30), "{node:?}: {came} came");
                let v = run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{f}")).iter().find(|o| o.0 == "t").unwrap().1[0];
                assert!(v.is_multiple_of(100), "{node:?}: {v}");
                came += u32::from(v > 0);
                match p.handle("seen") {
                    Ok(f) if takes => assert_eq!(f.downcast_ref::<Opened>().expect("open functions")(0), v),
                    Err(why) if !takes => assert!(why.contains("`b as it arrived.f`") && why.contains("no code to rebuild its state there"), "{why}"),
                    other => panic!("{node:?}: {:?}", other.map(|_| "a value")),
                }
            }
        }
    }
}

/// What `t` gives run by run over `text` (the planted counting parts, [`opened`] with an
/// empty value), `t` natively or on the GPU, until `enough` holds of what it gave (30 s at
/// most); `None` where there is no GPU.
fn given_by_t(g: &BuiltPipeline, gpu: bool, enough: impl Fn(&[u32]) -> bool) -> Option<Vec<u32>> {
    given_by_t_of(&opened(true), g, gpu, enough)
}

/// As [`given_by_t`], over the parts of `lib`.
fn given_by_t_of(
    lib: &Library,
    g: &BuiltPipeline,
    gpu: bool,
    enough: impl Fn(&[u32]) -> bool,
) -> Option<Vec<u32>> {
    let pipeline = t_on_gpu(g, gpu);
    let mut p = compile(&pipeline, lib)?.unwrap_or_else(|e| panic!("{pipeline}: {e:?}"));
    let (start, mut got) = (Instant::now(), vec![]);
    while !enough(&got) {
        assert!(start.elapsed() < Duration::from_secs(30), "{pipeline}: gave {got:?}");
        let out = run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{pipeline}: {f}"));
        got.push(out.iter().find(|o| o.0 == "t").expect("an output").1[0]);
    }
    Some(got)
}

/// Checks that `got`, values of open functions of `g` (counting by 1) calling those of `b`
/// (counting by 100) as they arrived, the k-th of them made over `g`'s count k - `shift` (0
/// for the first `shift`, the empty value), called each value of `b` once in order, those
/// made when none had arrived calling the empty value: k - shift + 100 j, j counting those
/// arrived. Returns how many arrived, and how many were called empty.
fn arrived_once_in_order(got: &[u32], shift: u32, what: &str) -> (u32, u32) {
    let (mut j, mut empty) = (0, 0);
    for (k, &v) in (1..).zip(got) {
        if k <= shift {
            assert_eq!(v, 0, "{what}: {got:?}");
            continue;
        }
        let d = v.checked_sub(k - shift).unwrap_or_else(|| panic!("{what}: {got:?}"));
        assert_eq!(d % 100, 0, "{what}: {got:?}");
        match d / 100 {
            0 => empty += 1,
            // Held between arrivals: called again by a run none arrived in.
            held if held == j => {}
            next => {
                assert_eq!(next, j + 1, "{what}: {got:?}");
                j = next;
            }
        }
    }
    (j, empty)
}

#[test]
fn open_functions_crossing_call_late_and_arrived_ones_as_their_sender_held_them() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    let five = |v: &[u32]| v.len() == 5;
    // Calling a late one: the caller's section's k-th value is k + 100 (k - 1), the first calling
    // the empty value; through a gate in the caller's section (at 0 and 2 ms) as without it.
    let late_want: Vec<u32> = (1..=5).map(|k| k + 100 * (k - 1)).collect();
    for gpu in [false, true] {
        let Some(plain) = given_by_t(&given(LATE, PLAIN), gpu, five) else {
            eprintln!("SKIPPED: on the GPU");
            continue;
        };
        assert_eq!(plain, late_want, "ungated, gpu {gpu}");
        for (gate, mark) in [("gate", GATE), ("gate latency=2", GATE_2)] {
            let got = given_by_t(&given(LATE, mark), gpu, five).unwrap();
            assert_eq!(got, plain, "{gate}, gpu {gpu}");
        }
        // Handed to the run by a producer, gated or not: each arrives once in order, the
        // values of the runs above (the caller's section's own delay aside).
        let arriving =
            [("async", ASYNC), ("async gate", ASYNC_GATE), ("async gate latency=2", ASYNC_GATE_2)];
        for (edge, mark) in arriving {
            let text = given(LATE, mark);
            let got = given_by_t(&text, gpu, |v| each_arrival(v, 0).len() == 5).unwrap();
            assert_eq!(each_arrival(&got, 0), plain, "{edge}, gpu {gpu}");
        }
        // Calling one that arrived: each value of `b` called once in order, by the run
        // through a gate in it (at 0 and 2 ms, and late: the first run empty), or by a
        // producer handing them on (gated or not).
        for (edge, mark, shift, arrives) in [
            ("", PLAIN, 0, false),
            ("gate", GATE, 0, false),
            ("gate latency=2", GATE_2, 0, false),
            ("late gate", LATE_GATE, 1, false),
            ("async", ASYNC, 0, true),
            ("async gate latency=2", ASYNC_GATE_2, 0, true),
        ] {
            let what = format!("`async` into g, `{edge}` into t, gpu {gpu}");
            let text = given(ASYNC, mark);
            let take = |v: &[u32]| -> Vec<u32> { if arrives { each_arrival(v, 0) } else { v.to_vec() } };
            let got = given_by_t(&text, gpu, |v| {
                let v = take(v);
                v.len() >= 5 && arrived_once_in_order(&v, shift, "").0 >= 2
            })
            .unwrap();
            let (j, empty) = arrived_once_in_order(&take(&got), shift, &what);
            println!("{what}: {j} of b arrived in order, {empty} called empty");
        }
    }
}

/// The planted counting parts ([`opened_parts`]), their type's empty value giving 7 for every
/// number: another than a node not yet run gives.
fn sevens() -> Library {
    fn part(k: usize) -> Node {
        static CODE: std::sync::OnceLock<[(&'static str, &'static str); 1]> = std::sync::OnceLock::new();
        let code = CODE.get_or_init(|| [(words_api(), "fn $self.value.f(x: u32) -> u32 { return 7u; }\n")]);
        let mut c = opened_parts(true)[k].clone();
        for p in c.inputs.iter_mut().chain(&mut c.outputs).filter(|p| p.empty.is_some()) {
            p.empty = Some(mr_core::Empty { native: || Box::new(std::sync::Arc::new(|_: u32| 7u32) as Opened), code, offers: &[] });
        }
        c
    }
    let mut lib = mr_parts::library();
    let parts: [fn() -> Node; 3] = [|| part(0), || part(1), || part(2)];
    lib.nodes_mut().extend([(Planted::Base.name(), mr_core::node_maker(parts[0])), (Planted::Give.name(), mr_core::node_maker(parts[1])), (Planted::Take.name(), mr_core::node_maker(parts[2]))]);
    lib
}

#[test]
fn open_functions_crossing_call_the_empty_value_of_a_late_one_not_its_first_state() {
    // The first of them calls the empty value, the k-th what `b` gave at k - 1.
    let want: Vec<u32> = (1..=4).map(|k| k + if k == 1 { 7 } else { 100 * (k - 1) }).collect();
    let lib = sevens();
    for gpu in [false, true] {
        for (edge, mark) in [
            ("", PLAIN),
            ("gate", GATE),
            ("gate latency=2", GATE_2),
            ("async", ASYNC),
            ("async gate", ASYNC_GATE),
            ("async gate latency=2", ASYNC_GATE_2),
        ] {
            let text = given(LATE, mark);
            // A run in which none has arrived gives the empty value itself.
            let arrived = |v: &[u32]| each_arrival(v, 7);
            let Some(got) = given_by_t_of(&lib, &text, gpu, |v| arrived(v).len() == want.len()) else {
                eprintln!("SKIPPED: on the GPU");
                continue;
            };
            assert_eq!(arrived(&got), want, "`{edge}`, gpu {gpu}");
            assert!(edge.starts_with("async") || got.len() == want.len(), "`{edge}`, gpu {gpu}: {got:?}");
        }
    }
}

/// Open functions crossing a gate, or handed on by a producer, that call late ones calling late
/// ones: each as its sender held it, the late ones of two runs before among them, whether only
/// those cross or the late ones they call too.
#[test]
fn open_functions_crossing_call_late_ones_over_late_ones_as_their_sender_held_them() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    // Run k: `h` (k) calls `g` late (k - 1), which calls `b` late (100 (k - 2)).
    // With `beside`, `u` takes `g` through a gate of its own: `b` late crosses there.
    let over = |taken: Mark, beside: bool| {
        wired(TWICE, |s, [b, g, h, t]| {
            g.read(In::b, b.out(Out::f)).late();
            h.read(In::b, g.out(Out::f)).late();
            if beside {
                let u = s.add(Planted::Take).named("u");
                s.output(u.out(Out::out)).named("u");
                u.read(In::f, g.out(Out::f)).gate(Gate::default());
            }
            taken(t.read(In::f, h.out(Out::f)));
        })
    };
    let five = |v: &[u32]| v.len() == 5;
    let arrived = |v: &[u32]| each_arrival(v, 0);
    for gpu in [false, true] {
        let Some(plain) = given_by_t(&over(PLAIN, false), gpu, five) else {
            eprintln!("SKIPPED: on the GPU");
            continue;
        };
        assert_eq!(plain, vec![1, 3, 105, 207, 309], "ungated, gpu {gpu}");
        for beside in [false, true] {
            for (edge, mark) in [("gate", GATE), ("gate gate", GATE_GATE), ("gate latency=2", GATE_2)] {
                let got = given_by_t(&over(mark, beside), gpu, five).unwrap();
                assert_eq!(got, plain, "{edge}, {beside:?}, gpu {gpu}");
            }
        }
        for (edge, mark) in [("async", ASYNC), ("async gate", ASYNC_GATE)] {
            let got = given_by_t(&over(mark, false), gpu, |v| arrived(v).len() == 5).unwrap();
            assert_eq!(arrived(&got), plain, "{edge}, gpu {gpu}");
        }
    }
}

/// What `t` gives run by run, natively or on the GPU, over the library with the reading
/// parts, until a third value arrived: the k-th of them (of those that arrived themselves where
/// `arrives`) is `own` k, and, beyond the `shift`-th, at most the next arrived value more, the
/// j-th being `value` j.
fn late_open_over_arrived(
    g: &BuiltPipeline,
    gpu: bool,
    arrives: bool,
    own: fn(u32) -> u32,
    value: fn(u32) -> u32,
    shift: u32,
) -> Option<()> {
    let text = t_on_gpu(g, gpu);
    let mut p = compile(&text, &reading())?.unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let (start, mut got, mut j, mut empty) = (Instant::now(), vec![], 0, 0);
    while j < 3 {
        assert!(start.elapsed() < Duration::from_secs(30), "{text}: gave {got:?}");
        let out = run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{text}: {f}"));
        let v = out.iter().find(|o| o.0 == "t").expect("an output").1[0];
        // Arriving, they are held between arrivals: called again by a run none arrived in.
        if arrives && (v == 0 || got.last() == Some(&v)) {
            continue;
        }
        got.push(v);
        let k = got.len() as u32;
        let d = v.checked_sub(own(k)).unwrap_or_else(|| panic!("{text}: {got:?}"));
        if d == 0 || k <= shift {
            assert_eq!(d, 0, "{text}: {got:?}");
            empty += 1;
        } else if j > 0 && d == value(j) {
            // Held between arrivals: called again by a run none arrived in.
        } else {
            j += 1;
            assert_eq!(d, value(j), "{text}: {got:?}");
        }
    }
    println!("{text}gpu {gpu}: {j} arrived in order, {empty} runs empty");
    Some(())
}

/// A late edge whose open functions call, with no gate, ones that arrived: run k calls them
/// over the state that arrived in run k - 1 (the empty value where none did), each arrived
/// value called once in order; through two late edges that of run k - 2; what arrived reading
/// a stored value, or calling late functions of its producer; and in a producer itself.
#[test]
fn late_open_functions_call_arrived_ones_as_they_stood_the_run_before() {
    // Counts of run k of one late node, of two in a chain, of one read late and one not.
    let one = |k: u32| k - 1;
    let two = |k: u32| if k < 2 { 0 } else { (k - 1) + (k - 2) };
    let both = |k: u32| k + (k - 1);
    let hundreds = |j: u32| 100 * j;
    for gpu in [false, true] {
        let plain = given(ASYNC, LATE);
        let Some(()) = late_open_over_arrived(&plain, gpu, false, one, hundreds, 1) else {
            eprintln!("SKIPPED: on the GPU");
            continue;
        };
        let chain = given_twice(ASYNC, LATE, LATE);
        late_open_over_arrived(&chain, gpu, false, two, hundreds, 2).unwrap();
        let counted = [("b", Planted::Base), ("c", Planted::Count), ("a", Planted::Reads), ("g", Planted::Give), ("t", Planted::Take)];
        let value = wired(counted, |_, [b, c, a, g, t]| {
            a.read(In::b, b.out(Out::f));
            a.read(In::n, c.out(Out::out));
            g.read(In::b, a.out(Out::f)).asynchronous();
            t.read(In::f, g.out(Out::f)).late();
        });
        late_open_over_arrived(&value, gpu, false, one, |j| 101 * j, 1).unwrap();
        let late = given_twice(LATE, ASYNC, LATE);
        late_open_over_arrived(&late, gpu, false, one, |j| j + 100 * (j - 1), 1).unwrap();
        let producer = given_twice(ASYNC, LATE, ASYNC);
        late_open_over_arrived(&producer, gpu, true, both, hundreds, 1).unwrap();
    }
}

/// A planted storage whose code on the device counts its runs in its state, in place: `$self.count[0]`,
/// and with room for no more words than runs so far where it `grows`, so that every few runs its unit
/// runs again.
struct Patched {
    words: Vec<u32>,
    version: u64,
    grows: bool,
}

impl DynInstance for Patched {
    fn call(&mut self, _: usize, _: &mut Io) {
        unreachable!("on the device")
    }
    fn words_version(&self) -> u64 {
        self.version
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![self.words.clone()]
    }
    fn grow(&mut self, read: &mut dyn FnMut(usize) -> Vec<u32>) -> Option<Vec<Vec<u32>>> {
        let now = read(0);
        (self.grows && now.len() < now[0] as usize).then(|| {
            // As the run left it, but for what that run did, which is done again.
            self.words = vec![0; 2 * now.len()];
            (self.words[0], self.version) = (now[0] - 1, self.version + 1);
            self.words()
        })
    }
    fn grow_reads(&self) -> Vec<usize> {
        vec![0]
    }
}

/// What open functions called through a late edge, or an asynchronous one within the section, are
/// made over is the state as the run before ended, whatever its node's code does to it in place
/// after they are called: also where the unit they are called in is run again, their node having
/// outgrown its room (`grown`) or one beside it (`still`).
#[test]
fn a_unit_run_again_calls_late_open_functions_over_the_state_it_began_with() {
    let mut lib = opened(true);
    lib.nodes_mut().push(("patched", mr_core::node_maker(|| {
        let [base, ..] = opened_parts(true);
        let mut patch = FnDecl {
            reads: vec![In::r#in.read(Access::AtAny), In::beside.read(Access::AtAny), Read::State],
            writes: vec![Write::State],
            apis: vec![words_api()],
            ..FnDecl::new("patch", Domain::Once)
        };
        patch.pure = false;
        let mut f = base.functions[1].clone();
        f.apis = vec![words_api()];
        Node {
            inputs: vec![words_numbers("in"), words_numbers("beside")],
            outputs: base.outputs,
            functions: vec![patch, f],
            knobs: vec![KnobDecl { name: "grows", ..Default::default() }],
            code: vec![(words_api(), "@group(0) @binding($bind.0) var<storage, read_write> $self.count: array<u32>;\n\
                fn $self.patch() { $self.count[0] += 1u + 0u * ($any.in(0u) + $any.beside(0u)); }\n\
                fn $self.f.f(x: u32) -> u32 { return x + $self.count[0]; }\n")],
            doc: "A planted storage.",
            ..Node::new(mr_core::instance_maker(|k| Box::new(Patched { words: vec![0; 2], version: 0, grows: k.get("grows") > 0.0 })))
        }
    })));
    for (how, mark) in [("late", LATE), ("asynchronous", ASYNC)] {
        let mut g = built(|s| {
            // One section, both storages running after both callers.
            let [t, u] = ["still", "grown"].map(|name| s.add(Planted::Take).named(name));
            for (caller, name, id, grows) in [(t, "still", "a", 0), (u, "grown", "b", 1)] {
                let n = s.add(Planted::Patched).named(id).knob("grows", grows);
                mark(caller.read(In::f, n.out(Out::f)));
                n.read(In::r#in, t.out(Out::out));
                n.read(In::beside, u.out(Out::out));
                s.output(caller.out(Out::out)).named(name);
            }
        });
        on_gpu(&mut g, |_| true);
        let Some(p) = compile(&g, &lib) else {
            eprintln!("SKIPPED: on the GPU");
            return;
        };
        let mut p = p.unwrap_or_else(|e| panic!("{how}: {e:?}"));
        let shown: Vec<(u32, u32)> = (0..12)
            .map(|_| {
                let out = run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{how}: {f}"));
                let of = |name| out.iter().find(|o| o.0 == name).expect("an output").1[0];
                (of("still"), of("grown"))
            })
            .collect();
        assert_eq!(shown, (0..12).map(|k| (k, k)).collect::<Vec<_>>(), "{how}");
    }
}

/// What a device was asked through [`Watching`]: per function run its name, the buffers bound as its
/// inputs and as its outputs, and the buffers read back. A buffer seen is known from one made later,
/// and held by nobody for having been seen.
#[derive(Default)]
struct Watched {
    built: Vec<(usize, String, Vec<mr_core::Bind>)>,
    runs: Vec<(String, Vec<SeenBuf>, Vec<SeenBuf>)>,
    read: Vec<SeenBuf>,
}

type SeenBuf = std::sync::Weak<dyn std::any::Any + Send + Sync>;

impl Watched {
    /// The buffers `of` picks of the runs of node instance `instance`, in order.
    fn of(&self, instance: &str, of: impl Fn(&(String, Vec<SeenBuf>, Vec<SeenBuf>)) -> &Vec<SeenBuf>) -> Vec<SeenBuf> {
        self.runs.iter().filter(|r| r.0.starts_with(instance)).flat_map(|r| of(r).clone()).collect()
    }
}

/// Whether `buf` is one of `among`.
fn is_among(buf: &SeenBuf, among: &[SeenBuf]) -> bool {
    among.iter().any(|b| b.ptr_eq(buf))
}

/// Each buffer among `all` once.
fn each_once(all: &[SeenBuf]) -> Vec<SeenBuf> {
    let mut each: Vec<SeenBuf> = vec![];
    for b in all {
        if !is_among(b, &each) {
            each.push(b.clone());
        }
    }
    each
}

/// A back end passing everything on, watched.
struct Watching(Box<dyn mr_core::Backend>, Arc<Mutex<Watched>>);

impl mr_core::Backend for Watching {
    fn device_name(&self) -> String {
        self.0.device_name()
    }
    fn offers(&self, plan: &mr_core::Plan, n: usize, f: usize) -> Result<(), String> {
        self.0.offers(plan, n, f)
    }
    fn build(&self, plan: &mr_core::Plan, n: usize, f: usize) -> Result<(mr_core::Built, Vec<mr_core::Bind>), mr_core::Invalid> {
        let (built, binds) = self.0.build(plan, n, f)?;
        self.1.lock().unwrap().built.push((std::ptr::from_ref(&*built).addr(), plan.name(n, f), binds.clone()));
        Ok((built, binds))
    }
    fn run(&self, built: &mr_core::Built, binds: &[Option<&mr_core::Buf>], calls: mr_core::Calls<'_>, extent: [u32; 2], limit: Option<Duration>) {
        let mut seen = self.1.lock().unwrap();
        let at = std::ptr::from_ref(&**built).addr();
        let (_, name, stated) = seen.built.iter().rfind(|b| b.0 == at).expect("built here").clone();
        let of = |is: fn(&mr_core::Bind) -> bool| stated.iter().zip(binds).filter(|(b, _)| is(b)).filter_map(|(_, b)| Some(Arc::downgrade((*b)?))).collect();
        let (inputs, outputs) = (of(|b| matches!(b, mr_core::Bind::Input(_))), of(|b| matches!(b, mr_core::Bind::Output(_))));
        seen.runs.push((name, inputs, outputs));
        drop(seen);
        self.0.run(built, binds, calls, extent, limit)
    }
    fn upload(&self, words: &[u32]) -> mr_core::Buf {
        self.0.upload(words)
    }
    fn write(&self, buf: &mr_core::Buf, at: usize, words: &[u32]) -> bool {
        self.0.write(buf, at, words)
    }
    fn alloc(&self, words: usize) -> mr_core::Buf {
        self.0.alloc(words)
    }
    fn copy(&self, buf: &mr_core::Buf, words: usize, into: Option<mr_core::Buf>) -> mr_core::Buf {
        self.0.copy(buf, words, into)
    }
    fn read(&self, bufs: &[(&mr_core::Buf, usize)], into: &mut [Vec<u32>]) {
        self.1.lock().unwrap().read.extend(bufs.iter().map(|b| Arc::downgrade(b.0)));
        self.0.read(bufs, into)
    }
}

/// The library with its API holding words watched, and in it, on the device: `tell`, counting its
/// runs; `hear`, what it reads; `mix`, 1000 times that and what is beside it.
fn watched() -> (Library, Arc<Mutex<Watched>>) {
    let (mut lib, seen) = (mr_parts::library(), Arc::new(Mutex::new(Watched::default())));
    let (_, api) = lib.apis_mut().iter_mut().find(|(n, _)| *n == words_api()).expect("listed");
    let (inner, to) = (api.open.clone(), seen.clone());
    api.open = mr_core::opener(move |device| Ok(Box::new(Watching(inner(device)?, to.clone()))));
    let on_device = |inputs: fn() -> Vec<Port>, state: bool, code: &'static str| {
        mr_core::node_maker(move || {
            let ports = inputs();
            let mut run = FnDecl {
                reads: (0..ports.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect(),
                writes: vec![Out::out.write(mr_core::Out::One)],
                apis: vec![words_api()],
                pure: !state,
                ..FnDecl::new("run", Domain::Once)
            };
            if state {
                run.reads.push(Read::State);
                run.writes.push(Write::State);
            }
            Node {
                inputs: ports,
                outputs: vec![words_numbers("out")],
                functions: vec![run],
                code: vec![(words_api(), code)],
                doc: "A planted node instance.",
                ..Node::new(mr_core::instance_maker(|_| Box::new(Patched { words: vec![0; 2], version: 0, grows: false })))
            }
        })
    };
    lib.nodes_mut().extend([
        ("tell", on_device(Vec::new, true, "@group(0) @binding($bind.0) var<storage, read_write> $self.count: array<u32>;\n\
            fn $self.run() -> u32 { $self.count[0] += 1u; return $self.count[0]; }\n")),
        ("hear", on_device(|| vec![words_numbers("in")], false, "fn $self.run() -> u32 { return $any.in(0u); }\n")),
        ("mix", on_device(|| vec![words_numbers("in"), words_numbers("beside")], false, "fn $self.run() -> u32 { return 1000u * $any.in(0u) + $any.beside(0u); }\n")),
    ]);
    (lib, seen)
}

/// What a section makes on a device and gives one reading it there is given as the buffer it is in,
/// by whichever section, the caller's too: the buffer the reader binds is the one the maker wrote,
/// and nobody reads it back. As many values may wait as the edge lets, each unchanged in its buffer
/// until its reader took the next; then the maker writes it again, so there are no more of them than
/// can be held at once: those waiting, the one read, the one taken in its place and the one written.
/// At rest nobody but the maker holds any but those waiting and the one read last.
#[test]
fn a_buffer_is_given_back_after_the_last_reader_and_never_under_a_dispatch() {
    const RUNS: u32 = 30;
    /// Until the maker knows where its value is read.
    const FIRST: usize = 8;
    let waiting = 4;
    let to_caller = built(|s| {
        let hear = s.add(Planted::Hear);
        hear.read(In::r#in, s.add(Planted::Tell).out(Out::out)).asynchronous().knob("waiting", waiting);
        s.output(hear.out(Out::out)).named("shown");
    });
    let from_caller = built(|s| {
        let (tell, hear, mix) = (s.add(Planted::Tell), s.add(Planted::Hear), s.add(Planted::Mix));
        hear.read(In::r#in, tell.out(Out::out)).asynchronous();
        mix.read(In::r#in, hear.out(Out::out)).asynchronous();
        mix.read(In::beside, tell.out(Out::out));
        s.output(mix.out(Out::out)).named("shown");
    });
    /// What a run of a number shows.
    type Shows = fn(u32) -> u32;
    // How many buffers there are at most, and how many wait at rest.
    let shows: [(&str, BuiltPipeline, Shows, usize, usize); 2] = [
        ("to the caller's section", to_caller, |n| n, 6, 4),
        ("from the caller's section", from_caller, |n| 1000 * (n - 1) + n, 4, 0),
    ];
    for (which, mut g, want, held, waits) in shows {
        on_gpu(&mut g, |_| true);
        let (lib, seen) = watched();
        let Some(p) = compile(&g, &lib) else {
            eprintln!("SKIPPED: on the GPU");
            return;
        };
        let mut p = p.unwrap_or_else(|e| panic!("{which}: {e:?}"));
        let shown: Vec<u32> = (0..RUNS)
            .map(|run_at| {
                p.settle();
                if run_at as usize >= FIRST {
                    let made = each_once(&seen.lock().unwrap().of("tell", |r| &r.2));
                    // Its maker keeps each once.
                    let held = made.iter().filter(|b| b.strong_count() > 1).count();
                    assert_eq!(held, waits + 1, "{which}, run {run_at}: buffers held beside the maker's hold");
                }
                run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{which}: {f}"))[0].1[0]
            })
            .collect();
        // Whoever ran a section last, the device is closed as the pipeline is gone.
        drop((p, lib));
        assert_eq!(Arc::strong_count(&seen), 1, "{which}: the device is held after the pipeline");
        assert_eq!(shown, (1..=RUNS).map(want).collect::<Vec<_>>(), "{which}");
        let seen = seen.lock().unwrap();
        let (made, heard) = (seen.of("tell", |r| &r.2), seen.of("hear", |r| &r.1));
        assert!(heard.len() >= RUNS as usize - 1, "{which}: heard {} times", heard.len());
        assert!(heard[FIRST..].iter().all(|b| is_among(b, &made)), "{which}: what is read is not the buffer it was made in");
        let each = each_once(&made[FIRST..]);
        assert!(each.len() <= held, "{which}: {} buffers for {} values", each.len(), made.len());
        let back = seen.read.iter().filter(|b| is_among(b, &each)).count();
        assert!(back <= FIRST, "{which}: read back {back} times");
    }
}

/// What `added` counts by: more than twice what the ones of `g` and `h` come to in any run here.
const STEP: u32 = 100_000;

/// What the count of an `added` made with its knob set begins at, one made without at 0: so a count
/// says of itself, at whatever number it is seen, which beginning it is of.
const BEGUN_SET: u32 = STEP / 2;

/// The counting by [`STEP`] whose open functions also add its knob `add`, as a value of its
/// node's and (the code holding it) of its code.
struct Added {
    counter: Counter,
    add: u32,
}

impl DynInstance for Added {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            return self.counter.call(f, io);
        }
        let sum = self.counter.count + self.add;
        io.write::<Opened>(Out::f, std::sync::Arc::new(move |x: u32| x + sum));
    }
    fn words_version(&self) -> u64 {
        self.counter.words_version()
    }
    fn words(&self) -> Vec<Vec<u32>> {
        self.counter.words()
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        self.counter.take_words(words);
    }
}

/// The planted counting parts ([`opened`], with an empty value), `note` and `added` ([`Added`]).
fn adding(slow: &Arc<Slow>) -> Library {
    let mut lib = opened(true);
    lib.nodes_mut().push(("note", maker(slow, note)));
    lib.nodes_mut().push((Planted::Added.name(), mr_core::node_maker(|| Node {
        knobs: vec![KnobDecl { name: "add", ..Default::default() }],
        new: mr_core::instance_maker(|k| {
            let add = k.get("add") as u32;
            Box::new(Added { counter: Counter { count: if add > 0 { BEGUN_SET } else { 0 }, step: STEP }, add })
        }),
        code: vec![(words_api(), "@group(0) @binding($bind.0) var<storage, read_write> $self.count: array<u32>;\n\
            fn $self.f.f(x: u32) -> u32 { return x + $self.count[0] + u32($knob.add); }\n\
            const_assert u32($knob.add) < 2500000000u;\n")],
        ..opened_parts(true)[0].clone()
    })));
    lib
}

#[test]
fn a_knob_reaches_the_open_functions_over_its_node_wherever_they_are_made_again() {
    let slow = Arc::new(Slow::default());
    let free = slow.clone();
    // Two pipelines of each of 15 pipelines: each has 30 s of its own below.
    within(Duration::from_secs(240), move || free.let_all(), move || {
        // Its many pipelines find the devices open (a keep counts on the thread taking it).
        let _keep = mr_core::Keep::new();
        const ADD: u32 = 2_000_000_000;
        let waiting: Mark = |e| e.asynchronous().knob("waiting", 3);
        let chain = [("b", Planted::Added), ("g", Planted::Give), ("h", Planted::Give), ("t", Planted::Take)];
        let chain = wired_as("o", chain, |_, [b, g, h, t]| {
            g.read(In::b, b.out(Out::f)).late();
            h.read(In::b, g.out(Out::f)).late();
            t.read(In::f, h.out(Out::f)).late();
        });
        // `b` read by the caller's section's `t` and, asynchronously, by `q`, whose value `n`
        // reads.
        let fed = built(|s| {
            let b = s.add(Planted::Added).named("b");
            let (t, q) = (s.add(Planted::Take).named("t"), s.add(Planted::Take).named("q"));
            let n = s.add(Planted::Note).named("n");
            s.output(t.out(Out::out)).named("at");
            s.output(n.out(Out::out)).named("o");
            t.read(In::f, b.out(Out::f));
            q.read(In::f, b.out(Out::f)).asynchronous();
            n.read(In::r#in, q.out(Out::out)).asynchronous();
        });
        for text in [
            adds(PLAIN),
            adds(LATE),
            adds(GATE),
            adds(GATE_GATE),
            adds(LATE_GATE),
            adds(ASYNC),
            adds(ASYNC_GATE),
            adds_over(LATE, LATE),
            adds_over(LATE, GATE),
            adds_over(ASYNC, LATE),
            adds_over(ASYNC, GATE),
            adds_over(LATE, ASYNC),
            adds_over(waiting, waiting),
            chain,
            fed,
        ] {
            for gpu in [false, true] {
                let mut pipeline = text.clone();
                if gpu {
                    on_gpu(&mut pipeline, |n| n.node == "take");
                }
                *slow.logs.lock().unwrap() = vec![vec![]; 1];
                let Some(p) = compile(&pipeline, &adding(&slow)) else {
                    eprintln!("SKIPPED: on the GPU");
                    continue;
                };
                let mut p = p.unwrap_or_else(|e| panic!("{pipeline}: {e:?}"));
                let start = Instant::now();
                // What was counted, where something was.
                let mut got: Vec<u32> = vec![];
                let run = |p: &mut CompiledPipeline, got: &mut Vec<u32>, till: &dyn Fn(&[u32]) -> bool| {
                    while !till(got) {
                        assert!(start.elapsed() < Duration::from_secs(30), "{pipeline}: gave {got:?}");
                        let out = run_stored(p, SCREEN).unwrap_or_else(|f| panic!("{pipeline}: {f}"));
                        let o = &out.iter().find(|o| o.0 == "o").expect("an output").1;
                        got.extend(o.first().filter(|&&v| v >= STEP));
                        // However late a producer runs: within the time limit no count comes to
                        // what tells it from the knob, or the ones from the steps.
                        std::thread::sleep(Duration::from_millis(2));
                    }
                };
                run(&mut p, &mut got, &|v| v.len() >= 8);
                p.set_knob("b", "add", ADD as f64).unwrap_or_else(|e| panic!("{pipeline}: {e}"));
                let before = got.len();
                run(&mut p, &mut got, &|v| v.iter().filter(|&&v| v >= ADD).count() >= 8);
                // First those of before the change, then those of after it, of a count begun with the
                // knob set: never the one's state with the other's knob.
                let new = got.iter().position(|&v| v >= ADD).expect("the knob arrived");
                let counted: Vec<u32> = got.iter().map(|v| v % ADD / STEP).collect();
                assert!(got[new..].iter().all(|&v| v >= ADD), "{pipeline}: {got:?}");
                // How soon is bounded by the run's time limit alone: how many runs pass while code
                // is built anew depends on the machine.
                assert!(new >= before, "{pipeline}: {got:?}");
                assert!(counted[..new].is_sorted() && counted[new..].is_sorted(), "{pipeline}: {got:?}");
                let begun_set = |v: &u32| v % ADD % STEP >= BEGUN_SET;
                assert!(!got[..new].iter().any(begun_set) && got[new..].iter().all(begun_set), "{pipeline}: {got:?}");
                // A value its code does not build with, wherever that code is, is refused: the
                // pipeline runs on with the one before.
                if gpu {
                    p.set_knob("b", "add", 3e9).unwrap();
                    p.finish_builds();
                    let (at, e) = p.unbuilt().pop().expect("refused");
                    assert!(at == "b" && e.starts_with("knob `add` of `b` refused: "), "{pipeline}: {e}");
                    let before = got.len();
                    run(&mut p, &mut got, &|v| v.len() >= before + 8);
                    assert!(got[before..].iter().all(|v| *v >= ADD), "{pipeline}: {got:?}");
                }
            }
        }
    });
}

/// The nodes made again are the system's, over the state of a node of the pipeline: they take its
/// knobs with it, and setting one of theirs is refused, naming the node of the pipeline.
#[test]
fn a_knob_of_a_node_made_again_is_refused_naming_the_node_as_written() {
    let slow = Arc::new(Slow::default());
    let late = "as the run before ended";
    let across = "across gate 1 of b.f -> t.f";
    for (text, ids) in [
        (adds(LATE), vec![format!("b {late}")]),
        (adds(GATE), vec![format!("b {across}")]),
        (adds(LATE_GATE), vec![format!("b {across}"), format!("b {across} {late}")]),
        (adds(ASYNC), vec!["b as it arrived".to_string()]),
        (adds_over(ASYNC, LATE), vec!["b as it arrived".to_string(), format!("b as it arrived {late}")]),
    ] {
        let compiled = compile(&text, &adding(&slow)).expect("on the CPU");
        let mut p = compiled.unwrap_or_else(|e| panic!("{text}: {e:?}"));
        for id in ids {
            for refused in [p.set_knob(&id, "add", 5.0).err(), p.knob_value(&id, "add", "5").err()] {
                let e = refused.unwrap_or_else(|| panic!("{text}: `{id}` took a knob"));
                assert!(e.contains(&format!("`{id}`")) && e.contains("of `b`"), "{text}: {e}");
            }
        }
        assert!(p.knobs_set().is_empty(), "{text}");
        p.set_knob("b", "add", 5.0).unwrap_or_else(|e| panic!("{text}: {e}"));
        // What was set stands when an edge is observed.
        let edge = p.knobs_set().to_vec();
        p.observe(0, Some("seen")).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(p.knobs_set(), edge, "{text}");
    }
}

/// Open functions at two outputs: `f` adds 1, `g` adds 2.
struct Two;

impl DynInstance for Two {
    fn call(&mut self, k: usize, io: &mut Io) {
        io.write::<Opened>([Out::f, Out::g][k], std::sync::Arc::new(move |x: u32| x + 1 + k as u32));
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, _: Vec<Vec<u32>>) {}
}

fn two() -> Node {
    let base = opened_parts(true)[0].clone();
    let open = |name, port| FnDecl { name, writes: vec![Write::Output { port, how: mr_core::Out::Callable }], reads: vec![], ..base.functions[1].clone() };
    Node {
        outputs: vec![base.outputs[0].clone(), Port { name: "g", ..base.outputs[0].clone() }],
        functions: vec![open("f", 0), open("g", 1)],
        new: mr_core::instance_maker(|_| Box::new(Two)),
        code: vec![(words_api(), "fn $self.f.f(x: u32) -> u32 { return x + 1u; }\nfn $self.g.f(x: u32) -> u32 { return x + 2u; }\n")],
        ..base
    }
}

#[test]
fn open_functions_arrive_at_the_output_they_left() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    let mut lib = opened(true);
    lib.nodes_mut().push((Planted::Two.name(), mr_core::node_maker(two)));
    for timing in [ASYNC, ASYNC_GATE, ASYNC_GATE_GATE] {
        for outputs in [&[Out::g][..], &[Out::f], &[Out::g, Out::f], &[Out::f, Out::g]] {
            for gpu in [false, true] {
                let text = built(|s| {
                    let at = gpu.then(|| s.unit(&["gpu"]));
                    let two = s.add(Planted::Two).named("s");
                    for &o in outputs {
                        let t = placed(s.add(Planted::Take).named(&format!("t{}", o.name())), at);
                        timing(t.read(In::f, two.out(o)));
                        s.output(t.out(Out::out)).named(o.name());
                    }
                });
                let Some(p) = compile(&text, &lib) else {
                    eprintln!("SKIPPED: on the GPU");
                    continue;
                };
                let mut p = p.unwrap_or_else(|e| panic!("{text}: {e:?}"));
                let start = Instant::now();
                let mut seen = std::collections::HashSet::new();
                while seen.len() < outputs.len() {
                    assert!(start.elapsed() < Duration::from_secs(30), "{text}: seen {seen:?}");
                    for (name, words, _) in run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{text}: {f}")) {
                        // The empty value until one arrived.
                        // (An output made apart holds no words before its first value.)
                        if words.first().is_some_and(|&w| w != 0) {
                            assert_eq!(words[0], if name == "f" { 1 } else { 2 }, "{text}: {name}");
                            seen.insert(name);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn open_functions_arriving_call_the_output_they_called_past_any_gates() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    let mut lib = opened(true);
    lib.nodes_mut().push((Planted::Two.name(), mr_core::node_maker(two)));
    for gates in [PLAIN, GATE, GATE_GATE] {
        for (output, want) in [(Out::f, 1), (Out::g, 2)] {
            for gpu in [false, true] {
                // `give` (k-th run) adds k to what it calls gives for 0.
                let instances = [("s", Planted::Two), ("x", Planted::Give), ("t", Planted::Take)];
                let through = wired_as("o", instances, |_, [two, x, t]| {
                    gates(x.read(In::b, two.out(output)));
                    t.read(In::f, x.out(Out::f)).asynchronous();
                });
                let text = t_on_gpu(&through, gpu);
                let Some(p) = compile(&text, &lib) else {
                    eprintln!("SKIPPED: on the GPU");
                    continue;
                };
                let mut p = p.unwrap_or_else(|e| panic!("{text}: {e:?}"));
                let (start, mut got) = (Instant::now(), vec![]);
                while got.len() < 3 {
                    assert!(start.elapsed() < Duration::from_secs(30), "{text}: gave {got:?}");
                    let out = run_stored(&mut p, SCREEN).unwrap_or_else(|f| panic!("{text}: {f}"));
                    got.extend(out[0].1.iter().copied().filter(|&v| v != 0));
                    // Held between arrivals: called again by a run none arrived in.
                    got.dedup();
                }
                assert_eq!(got, (1..=3).map(|k| k + want).collect::<Vec<u32>>(), "{text}");
            }
        }
    }
}

// ---- A type whose values are changes, read by a part slower than its writer.

/// A planted list of steps.
struct Steps(Vec<u32>);

/// A port of [`Steps`], stating that its values are changes joined by `join` where one is given.
fn steps(name: &'static str, join: Option<mr_core::ChangesJoin>) -> Port {
    let upload = |v: &mr_core::Value| v.downcast_ref::<Steps>().expect("steps").0.clone();
    let download = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| -> mr_core::Value { Box::new(Steps(w.to_vec())) };
    let port = Port::of::<Steps>(name).stored(Stored::new(1, upload, download));
    match join {
        Some(join) => port.changes(join),
        None => port,
    }
}

/// How many times [`counted_join`] was called, and the words it was given.
static JOINS: AtomicU64 = AtomicU64::new(0);
static JOINED_WORDS: AtomicU64 = AtomicU64::new(0);

/// Steps end to end, counting its calls and the words given.
fn counted_join(values: &[&[u32]], into: &mut Vec<u32>) {
    JOINS.fetch_add(1, Ordering::SeqCst);
    JOINED_WORDS.fetch_add(values.iter().map(|v| v.len() as u64).sum(), Ordering::SeqCst);
    mr_core::end_to_end(values, into);
}

/// What the planted parts of one test of changes share.
#[derive(Default)]
struct Stepped {
    /// The source's runs numbered beyond this (from 1) wait until it is raised.
    let_: AtomicU64,
    /// How many runs of the source began.
    made: AtomicU64,
    /// What the reader took, a list per run.
    took: Mutex<Vec<Vec<u32>>>,
    /// Per run of the reader that worked: how many steps of its work it did.
    worked: Mutex<Vec<u32>>,
}

impl Stepped {
    fn new() -> Arc<Stepped> {
        Arc::new(Stepped { let_: AtomicU64::new(u64::MAX), ..Stepped::default() })
    }
}

/// Gives `[n]` in its nth run, once let (where it grows, `n` times `n`).
struct Step(Arc<Stepped>, bool);

/// A run numbered in [`Stepped::made`] begins, waiting until it is let on: its number.
fn turn(s: &Stepped) -> u64 {
    let n = s.made.fetch_add(1, Ordering::SeqCst) + 1;
    let start = Instant::now();
    while s.let_.load(Ordering::SeqCst) < n {
        assert!(start.elapsed() < Duration::from_secs(30), "nothing let run {n} go on");
        std::thread::sleep(Duration::from_millis(1));
    }
    n
}

impl DynInstance for Step {
    fn call(&mut self, _: usize, io: &mut Io) {
        let n = turn(&self.0);
        io.write(Out::out, Steps(vec![n as u32; if self.1 { n as usize } else { 1 }]));
    }
}

/// Logs what it takes and gives how many steps it took so far; with something taken, works
/// `long` ms first, a millisecond at a time, stopping where `ask` and a newer value waits.
/// Where `held`, its runs are numbered in [`Stepped::made`] and let on as the source's are.
struct Take {
    s: Arc<Stepped>,
    long: u32,
    ask: bool,
    held: bool,
}

impl DynInstance for Take {
    fn call(&mut self, _: usize, io: &mut Io) {
        if self.held {
            turn(&self.s);
        }
        let took = io.read::<Steps>(In::r#in).0.clone();
        if !took.is_empty() && self.long > 0 {
            let mut worked = 0;
            while worked < self.long && !(self.ask && io.newer_waits()) {
                std::thread::sleep(Duration::from_millis(1));
                worked += 1;
            }
            self.s.worked.lock().unwrap().push(worked);
        }
        let mut all = self.s.took.lock().unwrap();
        all.push(took);
        io.write(Out::out, vec![all.concat().len() as u32]);
    }
}

/// The library with the planted `step` (sharing `s`), `free` (a step never held), `take` and
/// `show` (handing on its numbers), of [`Steps`] stating changes where `changes`.
fn stepping(s: &Arc<Stepped>, changes: bool) -> Library {
    stepping_by(s, changes.then_some(mr_core::end_to_end as mr_core::ChangesJoin))
}

/// [`stepping`], the changes joined by `join`.
fn stepping_by(s: &Arc<Stepped>, changes: Option<mr_core::ChangesJoin>) -> Library {
    let mut lib = library();
    let (s, free) = (s.clone(), Stepped::new());
    let step = move |s: Arc<Stepped>| {
        mr_core::node_maker(move || {
            let s = s.clone();
            let knob = KnobDecl { name: "grow", ..Default::default() };
            once(vec![], steps("out", changes), vec![knob], move |k| Box::new(Step(s.clone(), k.get("grow") != 0.0)))
        })
    };
    let show = mr_core::node_maker(|| {
        once(vec![numbers("in")], numbers("out"), vec![], |_| Box::new(Show))
    });
    let take = mr_core::node_maker({
        let s = s.clone();
        move || {
            let s = s.clone();
            let knob = |name| KnobDecl { name, ..Default::default() };
            let knobs = vec![knob("long"), knob("ask"), knob("held")];
            once(vec![steps("in", changes)], numbers("out"), knobs, move |k| {
                let (long, ask, held) = (k.get("long") as u32, k.get("ask") != 0.0, k.get("held") != 0.0);
                Box::new(Take { s: s.clone(), long, ask, held })
            })
        }
    });
    lib.nodes_mut().extend([("step", step(s)), ("free", step(free)), ("take", take), ("show", show)]);
    lib
}

/// Hands on its numbers.
struct Show;

impl DynInstance for Show {
    fn call(&mut self, _: usize, io: &mut Io) {
        let v = io.read::<Vec<u32>>(In::r#in).clone();
        io.write(Out::out, v);
    }
}

/// `step` read by `take` over an asynchronous edge letting `waiting` wait, `take` working
/// `long` and asking where `ask`.
fn stepped(waiting: f64, long: i32, ask: bool) -> BuiltPipeline {
    built(|s| {
        let t = s.add(Planted::Take).named("t").knob("long", long).knob("ask", i32::from(ask));
        t.read(In::r#in, s.add(Planted::Step).named("src").out(Out::out)).asynchronous().knob("waiting", waiting);
        s.output(t.out(Out::out)).named("out");
    })
}

#[test]
fn a_slower_reader_of_changes_takes_every_one_in_order_and_of_any_other_type_one() {
    for changes in [true, false] {
        let s = Stepped::new();
        let mut p = compile(&stepped(3.0, 0, false), &stepping(&s, changes)).unwrap().unwrap();
        // The first run takes nothing; the source then finishes as many as may wait, and stops.
        p.next_values().unwrap();
        runs_stop_at(&p, &s.made, || 3, "the source, three letting wait");
        p.next_values().unwrap();
        // Changes: all three in one run, which makes room for three more; else the oldest, room
        // for one.
        let more = if changes { 6 } else { 4 };
        runs_stop_at(&p, &s.made, || more, "the source, after a run");
        p.next_values().unwrap();
        let took = s.took.lock().unwrap().clone();
        let want: Vec<Vec<u32>> = match changes {
            true => vec![vec![], vec![1, 2, 3], vec![4, 5, 6]],
            false => vec![vec![], vec![1], vec![2]],
        };
        // Changes: every value made before the last run, in order, as a reader taking each as
        // the source makes it sums them.
        assert_eq!(took, want, "changes: {changes}");
        // A reader taking each as the source makes it sums alike: every value made, in order.
        if changes {
            in_order(&took.concat(), "a slower reader of changes");
        }
    }
}

#[test]
fn an_output_of_changes_another_part_makes_holds_no_change_twice() {
    for changes in [true, false] {
        let s = Stepped::new();
        s.let_.store(1, Ordering::SeqCst);
        // Two parts make the outputs: each a producer.
        let g = built(|b| {
            b.output(b.add(Planted::Step).named("a").out(Out::out)).named("a");
            b.output(b.add(Planted::Free).named("b").out(Out::out)).named("b");
        });
        let mut p = compile(&g, &stepping(&s, changes)).unwrap().unwrap();
        let mut a = || -> Vec<u32> {
            let out = p.next_values().unwrap();
            out.iter().find(|o| o.name == "a").expect("output a").words.to_vec()
        };
        let start = Instant::now();
        while a() != [1] {
            assert!(start.elapsed() < Duration::from_secs(30), "the first value never arrived");
        }
        // Nothing new (the second run waits): of changes none, else the last again.
        let again = a();
        s.let_.store(u64::MAX, Ordering::SeqCst);
        assert_eq!(again, if changes { vec![] } else { vec![1] }, "changes: {changes}");
    }
}

#[test]
fn long_work_asking_whether_a_newer_value_waits_stops_early_and_work_not_asking_finishes() {
    for ask in [true, false] {
        let s = Stepped::new();
        s.let_.store(1, Ordering::SeqCst);
        let mut p = compile(&stepped(1.0, 1000, ask), &stepping(&s, true)).unwrap().unwrap();
        p.next_values().unwrap();
        runs_stop_at(&p, &s.made, || 1, "the source");
        // The run taking the first value makes room for the second, which arrives as it works.
        s.let_.store(u64::MAX, Ordering::SeqCst);
        p.next_values().unwrap();
        let worked = s.worked.lock().unwrap().clone();
        assert_eq!(worked.len(), 1, "{worked:?}");
        match ask {
            true => assert!(worked[0] < 1000, "asking, it worked on to the end: {worked:?}"),
            false => assert_eq!(worked, [1000], "not asking, it finished"),
        }
    }
}

#[test]
fn a_run_joining_k_values_of_changes_joins_them_at_once_at_the_cost_of_their_sizes() {
    let s = Stepped::new();
    let mut g = stepped(4.0, 0, false);
    instance_mut(&mut g, "src").knobs.push(("grow".into(), 1.0));
    let mut p = compile(&g, &stepping_by(&s, Some(counted_join))).unwrap().unwrap();
    p.next_values().unwrap();
    runs_stop_at(&p, &s.made, || 4, "the source");
    let before = (JOINS.load(Ordering::SeqCst), JOINED_WORDS.load(Ordering::SeqCst));
    p.next_values().unwrap();
    let after = (JOINS.load(Ordering::SeqCst), JOINED_WORDS.load(Ordering::SeqCst));
    // Values of 1, 2, 3 and 4 steps: one join of their 10 words (not 4 times the largest, 16).
    assert_eq!((after.0 - before.0, after.1 - before.1), (1, 10));
    assert_eq!(s.took.lock().unwrap()[1], [1, 2, 2, 3, 3, 3, 4, 4, 4, 4]);
}

#[test]
fn an_input_node_of_changes_set_several_times_between_a_producers_runs_gives_them_all_once() {
    for changes in [true, false] {
        let s = Stepped::new();
        s.let_.store(1, Ordering::SeqCst);
        let g = built(|b| {
            let t = b.add(Planted::Take).named("t").knob("held", 1);
            t.read(In::r#in, b.input("Steps").named("k"));
            let f = b.add(Planted::Show).named("f");
            f.read(In::r#in, t.out(Out::out)).asynchronous();
            b.output(f.out(Out::out)).named("f");
        });
        let mut p = compile(&g, &stepping(&s, changes)).unwrap().unwrap();
        // The producer's second run waits, what was set taken: three set meanwhile.
        runs_until(&mut p, |_| s.made.load(Ordering::SeqCst) >= 2, "the second run never began");
        let element = InputElement::of("Steps", &[]);
        for v in 1..=3 {
            p.set_input("k", &element, vec![v]).unwrap();
        }
        s.let_.store(u64::MAX, Ordering::SeqCst);
        runs_until(&mut p, |_| s.took.lock().unwrap().len() >= 4, "the fourth run never ended");
        let took = s.took.lock().unwrap().clone();
        // Changes: the third run takes all three, the fourth none; else the last, and again.
        let want: [Vec<u32>; 2] = if changes { [vec![1, 2, 3], vec![]] } else { [vec![3], vec![3]] };
        assert_eq!(took[2..4], want, "changes: {changes}");
    }
}

/// The same of a producer's section whose state begins again: the value given whole once the input
/// was named replaces those set that no run took, and those set after it join it.
#[test]
fn a_value_given_whole_replaces_the_changes_a_producer_has_not_taken() {
    let s = Stepped::new();
    s.let_.store(1, Ordering::SeqCst);
    let g = built(|b| {
        let t = b.add(Planted::Take).named("t").knob("held", 1);
        t.read(In::r#in, b.input("Steps").named("k"));
        let f = b.add(Planted::Show).named("f");
        f.read(In::r#in, t.out(Out::out)).asynchronous();
        b.output(f.out(Out::out)).named("f");
    });
    // Its node holding state, which a knob set begins again.
    let mut lib = stepping(&s, true);
    let mut take = lib.node("take").unwrap();
    take.functions[0].reads.push(Read::State);
    take.functions[0].writes.push(Write::State);
    mr_testing::remade(&mut lib, "take", mr_core::node_maker(move || take.clone()));
    let mut p = compile(&g, &lib).unwrap().unwrap();
    runs_until(&mut p, |_| s.took.lock().unwrap().len() == 1 && s.made.load(Ordering::SeqCst) >= 2, "the second run never began");
    let element = InputElement::of("Steps", &[]);
    let set = |p: &mut CompiledPipeline, v: &[u32]| p.set_input("k", &element, v.to_vec()).unwrap();
    set(&mut p, &[1]);
    // Between two runs: the second ends, a third may not begin.
    s.let_.store(2, Ordering::SeqCst);
    p.set_knob("t", "long", 1.0).unwrap();
    assert_eq!(p.restarted(), ["k"]);
    let taken = s.took.lock().unwrap().concat();
    set(&mut p, &[1, 2]);
    set(&mut p, &[3]);
    s.let_.store(u64::MAX, Ordering::SeqCst);
    runs_until(&mut p, |_| s.took.lock().unwrap().concat().ends_with(&[3]), "the last never arrived");
    let took = s.took.lock().unwrap().concat();
    // A run begun before the state did may have taken the first.
    assert!(took == [&taken[..], &[1, 2, 3]].concat() || took == [1, 1, 2, 3], "{took:?}");
}

/// A planted list of keys, each set to a number: two words an element.
struct Keyed(Vec<u32>);

/// How many times [`last_of_each`] was called, and the most words one call was given.
static KEY_JOINS: AtomicU64 = AtomicU64::new(0);
static KEY_JOIN_MOST: AtomicU64 = AtomicU64::new(0);

/// Each key's last number, where the key first appeared (as the world's volume joins cells).
fn last_of_each(values: &[&[u32]], into: &mut Vec<u32>) {
    KEY_JOINS.fetch_add(1, Ordering::SeqCst);
    KEY_JOIN_MOST.fetch_max(values.iter().map(|v| v.len() as u64).sum(), Ordering::SeqCst);
    let mut at = std::collections::HashMap::new();
    for w in values.iter().flat_map(|v| v.as_chunks::<2>().0) {
        match at.get(&w[0]) {
            Some(&i) => into[i + 1] = w[1],
            None => {
                at.insert(w[0], into.len());
                into.extend_from_slice(w);
            }
        }
    }
}

#[test]
fn values_of_changes_piling_up_for_a_stalled_reader_stay_within_twice_their_join() {
    let keyed = |name| {
        let upload = |v: &mr_core::Value| v.downcast_ref::<Keyed>().expect("keyed").0.clone();
        let download = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| -> mr_core::Value { Box::new(Keyed(w.to_vec())) };
        Port::of::<Keyed>(name).stored(Stored::new(2, upload, download)).changes(last_of_each)
    };
    let mut lib = library();
    lib.nodes_mut().extend([(
        Planted::Pass.name(),
        mr_core::node_maker(move || {
            once(vec![keyed("in")], numbers("out"), vec![], |_| {
                struct Pass;
                impl DynInstance for Pass {
                    fn call(&mut self, _: usize, io: &mut Io) {
                        let v = io.read::<Keyed>(In::r#in).0.clone();
                        io.write(Out::out, v);
                    }
                }
                Box::new(Pass)
            })
        }),
    )]);
    let g = built(|s| {
        let r = s.add(Planted::Pass).named("r");
        r.read(In::r#in, s.input("Keyed").named("k")).asynchronous();
        s.output(r.out(Out::out)).named("out");
    });
    let mut p = compile(&g, &lib).unwrap().unwrap();
    // The reader does not run: 20000 values, each one of four keys, pile up behind the one
    // that may wait.
    let element = InputElement::of("Keyed", &[]);
    let (n, floor) = (20_000u32, mr_core::PILE_FLOOR as u64);
    for i in 0..n {
        p.set_input("k", &element, vec![i % 4, i]).unwrap();
    }
    assert!(p.replaced().is_empty(), "{:?}", p.replaced());
    // Joined each time the pile reaches twice the floor (the join holds 8 words): about
    // 40000 / 8192 times, never given more than the pile's bound; and as often where the pipeline
    // keeps what was set for one made anew, as no run took it.
    let (joins, most) = (KEY_JOINS.load(Ordering::SeqCst), KEY_JOIN_MOST.load(Ordering::SeqCst));
    assert!(joins <= 2 * (u64::from(2 * n) / (2 * floor - 8) + 1), "{joins} joins");
    assert!(most <= 2 * floor + 2, "{most} words waited");
    // The run taking them sees each key's last number, as a reader taking every value would.
    let out = p.next_values().unwrap();
    assert_eq!(out[0].words.to_vec(), [0, n - 4, 1, n - 3, 2, n - 2, 3, n - 1]);
    assert!(KEY_JOIN_MOST.load(Ordering::SeqCst) <= 2 * floor + 2);
    assert_eq!(p.arrived().iter().map(|a| a.1).max(), Some(u64::from(n)), "every value counted as taken");
}

/// What the planted functions showing levels saw, a call each: who, the first level's bits, and
/// whether the object called had taken no reading.
type Showed = Arc<Mutex<Vec<(&'static str, u32, bool)>>>;

/// `show`: gives as `shown` the levels it reads as `seen`, logging the call as `who`'s on the
/// object `inner`.
fn show(who: &'static str, inner: &dyn DynInstance, io: &mut Io, log: &Showed) {
    use mr_testing::planted::changing::Level;
    let levels = io.read::<Vec<Level>>(In::seen).clone();
    let untouched = inner.words().iter().flatten().all(|w| *w == 0);
    log.lock().unwrap().push((who, levels.first().map_or(0, |l| l.0.to_bits()), untouched));
    io.write(Out::shown, levels);
}

/// The library of the planted levels with two nodes more. `kept_shows`: the levels kept
/// ([`mr_testing::planted::changing::KEPT`], state in the device's code) with a function `show`
/// of native code alone, reading the node instance's own levels ([`Port::reads_own`]) and no state.
/// `shows`: that function as a node instance of its own, reading whatever it is given as `seen`;
/// what it is given `beside` it leaves alone.
fn showing(log: &Showed) -> Bench {
    use mr_testing::planted::changing::{self, KEPT};
    let mut lib = changing::library();
    let native = mr_testing::planted::apis(&lib).0;
    let kept = lib.node(KEPT).unwrap();
    let level = kept.outputs[0].clone();
    let levels = move |name| Port { name, ..level.clone() };
    let levels_too = levels.clone();
    let shows = || FnDecl {
        reads: vec![In::seen.read(Access::AtAny)],
        writes: vec![Out::shown.write(mr_core::Out::One)],
        apis: vec![native],
        pure: true,
        ..FnDecl::new("show", Domain::Once)
    };
    let (own, new, logs) = (kept.clone(), kept.new.clone(), log.clone());
    let kept_shows = mr_core::node_maker(move || {
        let (new, logs) = (new.clone(), logs.clone());
        let mut c = own.clone();
        c.inputs.push(levels("seen").reads_own(In::levels));
        c.outputs.push(levels("shown"));
        c.functions.push(shows());
        c.new = mr_core::instance_maker(move |k| {
            let logs = logs.clone();
            around(new(k), move |inner, f, io| match f {
                2 => show("its own", inner, io, &logs),
                _ => inner.call(f, io),
            })
        });
        c
    });
    struct Shows(&'static str, Showed);
    impl DynInstance for Shows {
        fn call(&mut self, _: usize, io: &mut Io) {
            show(self.0, &*self, io, &self.1);
        }
    }
    let logs = log.clone();
    let alone = mr_core::node_maker(move || {
        let logs = logs.clone();
        Node {
            inputs: vec![levels_too("seen"), Port { need: mr_core::Need::Optional, ..levels_too("beside") }],
            outputs: vec![levels_too("shown")],
            functions: vec![FnDecl { reads: vec![In::seen.read(Access::AtAny), In::beside.read(Access::AtAny)], ..shows() }],
            knobs: vec![KnobDecl { name: "last", default: Some(0.0), doc: "whether it is the last to show them", ..Default::default() }],
            doc: "Planted: the levels it is given.",
            ..Node::new(
                mr_core::instance_maker(move |k| Box::new(Shows(if k.get("last") > 0.0 { "last" } else { "another's" }, logs.clone()))),
            )
        }
    });
    lib.nodes_mut().extend([("kept_shows", kept_shows), ("shows", alone)]);
    lib
}

/// The planted readings kept as levels by node instance `n` on the GPU, shown by a function of
/// native code, and what it shows shown again by `last`, in the caller's section, every edge to a
/// `show` asynchronous. `own`: the function is `n`'s own, reading the node's own levels; else a
/// node
/// `r` of its own, reading them by an asynchronous edge the pipeline states. `beside`: the
/// last is given the node's levels too, by an ordinary edge, so the node's part is the caller's.
/// `gpu`: `n` is there.
fn kept_shown(own: bool, beside: bool, gpu: bool) -> BuiltPipeline {
    let mut g = built(|s| {
        let n = s.add(if own { Planted::KeptShows } else { Planted::Kept }).named("n");
        n.read(In::readings, s.add(Planted::Readings).named("source").out(Out::readings));
        let last = s.add(Planted::Shows).named("last").knob("last", 1.0);
        if own {
            last.read(In::seen, n.out(Out::shown));
        } else {
            let r = s.add(Planted::Shows).named("r");
            r.read(In::seen, n.out(Out::levels));
            last.read(In::seen, r.out(Out::shown));
        }
        if beside {
            last.read(In::beside, n.out(Out::levels));
        }
        s.output(last.out(Out::shown)).named("shown");
    });
    for e in g.edges.iter_mut().filter(|e| e.to.port == "seen") {
        e.timing = Timing::asynchronous();
    }
    if gpu {
        on_gpu(&mut g, |n| n.id == "n");
    }
    g
}

/// A function of a node runs natively beside the node's state on a GPU, and no state is read
/// back for it: the planted levels kept in the device's code, with a function of native code
/// alone reading the node's own levels and no state. The node's part runs its other functions
/// on the GPU; the function is a part of its own on the host, called on an object that took no
/// reading, given the levels as any other part's node is. Counted against the same pipeline
/// with that function a node of its own, which holds no state to read: each run of the node's
/// part waits for the device as often and reads as many bytes back, and nothing crosses a
/// gate. Under the deterministic schedule.
#[test]
fn such_a_function_runs_natively_beside_state_on_a_gpu_and_no_state_is_read_back() {
    let options = Options { deterministic: true, ..options() };
    let ran = |own: bool| {
        let log = Showed::default();
        let lib = showing(&log);
        let mut p = match compiled(&kept_shown(own, true, true), &lib, options)? {
            Ok(p) => p,
            Err(e) => panic!("{e:?}"),
        };
        let device = mr_testing::planted::apis(&lib).1;
        let placed = p.placement();
        let on = placed.iter().find(|(instance, _)| instance == "n").unwrap_or_else(|| panic!("{placed:?}"));
        assert!(on.1.iter().all(|e| e.contains(device)), "the node instance's state is on the device: {placed:?}");
        let said: Vec<_> = p.edges().iter().filter_map(|e| e.lockstep_said()).collect();
        let mut counted = vec![];
        let mut given = vec![];
        for _ in 0..6 {
            let out = p.next_values().unwrap_or_else(|f| panic!("{f}"));
            given.push(out[0].words.first().copied().unwrap_or(0));
            counted.push((p.waits(), p.downloaded()));
        }
        let traffic = p.traffic();
        Some((counted, given, log.lock().unwrap().clone(), (traffic.taken(), traffic.relayed()), said))
    };
    let (Some(own), Some(other)) = (ran(true), ran(false)) else {
        eprintln!("SKIPPED: no device");
        return;
    };
    println!("its own: {own:?}\nanother's: {other:?}");
    let (counted, given, log, traffic, said) = own;
    let its_own: Vec<_> = log.iter().filter(|l| l.0 == "its own").collect();
    assert!(its_own.len() >= 4, "the function ran, natively: {log:?}");
    assert!(its_own.iter().all(|l| l.2), "on an object that took no reading: {log:?}");
    // What it made of the levels it saw reached the caller's section.
    assert!(its_own.iter().any(|l| l.1 != 0), "{log:?}");
    assert!(given.iter().any(|g| *g != 0) && given.iter().all(|g| *g == 0 || its_own.iter().any(|l| l.1 == *g)), "{given:?} of {log:?}");
    assert_eq!(counted, other.0, "waits and bytes read back, a run each, as with no function of the node instance's apart");
    assert!(counted.iter().all(|c| c.0 > 0 && c.1 > 0), "the node instance's part waits for its levels alone: {counted:?}");
    assert_eq!((traffic, other.3), ((0, 0), (0, 0)), "nothing crosses a gate");
    assert!(said.iter().any(|s| s.contains("not one part")), "the node instance's own edge says why its parts are two: {said:?}");
    // Where the two parts are in lockstep (the last reads only what the function makes), they are
    // one where the node is on the host, and stay two, the reason told, where it is on the GPU.
    let said = |gpu: bool| {
        let lib = showing(&Showed::default());
        let p = compiled(&kept_shown(true, false, gpu), &lib, options).expect("opened above").unwrap_or_else(|e| panic!("{e:?}"));
        let own = p.edges().iter().find(|e| e.edge.contains("n.levels") && e.edge.contains("n.seen")).map(|e| e.lockstep_said());
        own.flatten().unwrap_or_else(|| panic!("{:?}", p.edges().iter().map(|e| &e.edge).collect::<Vec<_>>()))
    };
    let (host, device) = (said(false), said(true));
    assert!(host.starts_with("in lockstep"), "{host}");
    assert!(device.starts_with("not one part") && device.contains("different engines"), "{device}");
}

/// Hands on what it reads, but crashes while armed: a run cut in the middle.
struct Halts(Arc<AtomicBool>);

impl DynInstance for Halts {
    fn call(&mut self, _: usize, io: &mut Io) {
        let given = io.read::<Vec<u32>>(In::n).clone();
        assert!(!self.0.load(Ordering::SeqCst), "planted: halted");
        io.write(Out::out, given);
    }
}

/// The first number of `n` added to that of `seen`.
struct Sums;

impl DynInstance for Sums {
    fn call(&mut self, _: usize, io: &mut Io) {
        let first = |v: &Vec<u32>| v.first().copied().unwrap_or(0);
        let sum = first(io.read(In::n)) + first(io.read(In::seen));
        io.write(Out::out, vec![sum]);
    }
}

/// Stopped by a crash in the middle of a run, or not at all, and restarted: every run after gives
/// what a pipeline that never ran does, given what is held at its input, and nothing is built. A
/// node counting its runs, read asynchronously, through a gate, and in the run; a sum of its own
/// late value and an input's; the run cut once both counted: natively and with the sum on the GPU.
#[test]
fn a_restart_leaves_nothing_of_the_runs_before_and_builds_nothing() {
    let halted = Arc::new(AtomicBool::new(false));
    let armed = halted.clone();
    let sources = mr_testing::recorded::Sources::default();
    let mut lib = mr_testing::recorded::recording(library(), &sources, |_| true);
    lib.nodes_mut().push((Planted::Count.name(), mr_core::node_maker(|| once(vec![], words_numbers("out"), vec![], |_| Box::new(Count(0))))));
    lib.nodes_mut().push((Planted::Halts.name(), mr_core::node_maker(move || {
        let armed = armed.clone();
        once(vec![words_numbers("n")], words_numbers("out"), vec![], move |_| Box::new(Halts(armed.clone())))
    })));
    lib.nodes_mut().push((Planted::Sums.name(), mr_core::node_maker(|| {
        let mut sums = once(vec![words_numbers("n"), words_numbers("seen")], words_numbers("out"), vec![], |_| Box::new(Sums));
        sums.functions[0].apis.push(words_api());
        sums.functions[0].pure = true;
        sums.code = vec![(words_api(), "fn $self.run() -> u32 { return $any.n(0u) + $any.seen(0u); }\n")];
        sums
    })));
    let g = built(|s| {
        let given = s.input(&words_numbers("n").category_name()).named("given");
        let [t, u, both, all] = ["t", "u", "both", "all"].map(|id| s.add(Planted::Sums).named(id));
        let [here, apart] = ["here", "apart"].map(|id| s.add(Planted::Count).named(id));
        let [cut, taken] = ["cut", "taken"].map(|id| s.add(Planted::Halts).named(id));
        // `t`: the input's value once more each run; `u`: the count of the runs, summed.
        t.read(In::n, given);
        t.read(In::seen, t.out(Out::out)).late();
        u.read(In::n, here.out(Out::out));
        u.read(In::seen, u.out(Out::out)).late();
        cut.read(In::n, u.out(Out::out));
        taken.read(In::n, apart.out(Out::out)).asynchronous().gate(Gate::default());
        // One run gives them all, added.
        both.read(In::n, t.out(Out::out));
        both.read(In::seen, cut.out(Out::out));
        all.read(In::n, both.out(Out::out));
        all.read(In::seen, taken.out(Out::out));
        s.output(all.out(Out::out)).named("all");
    });
    let options = Options { deterministic: true, ..options() };
    let runs = |p: &mut CompiledPipeline| -> Vec<Vec<u32>> {
        let all = (0..4).map(|_| p.next_stored().unwrap_or_else(|f| panic!("{f}")));
        all.map(|out| out.iter().flat_map(|o| o.1.iter().copied()).collect()).collect()
    };
    for (g, on) in on_both(&g) {
        let Some(p) = compiled(&g, &lib, options) else {
            eprintln!("SKIPPED: {on}");
            continue;
        };
        let mut p = p.unwrap_or_else(|e| panic!("{on}: {e:?}"));
        let element = InputElement::of(&words_numbers("n").category_name(), &[]);
        p.set_input("given", &element, vec![5]).unwrap();
        let first = runs(&mut p);
        assert!(first[0][0] > 5 && first[3][0] > 4 * 5 + 10, "{on}, nothing arrived: {first:?}");
        let built = (sources.lock().unwrap().len(), p.builds().len());
        for halts in [true, false] {
            assert_ne!(runs(&mut p), first, "{on}: the runs before do not show");
            halted.store(halts, Ordering::SeqCst);
            if halts {
                let failed = p.next_stored().expect_err("a crash gave values");
                assert!(failed.at.contains("cut") || failed.at.contains("taken"), "{on}: {failed}");
                halted.store(false, Ordering::SeqCst);
                assert_eq!(p.next_stored().map(|_| ()), Err(failed), "{on}: it ran on by itself");
            }
            p.restart().unwrap_or_else(|e| panic!("{on}: {e}"));
            assert_eq!(runs(&mut p), first, "{on}, stopped {halts}");
            assert_eq!((sources.lock().unwrap().len(), p.builds().len()), built, "{on}: built for a restart");
        }
    }
}
