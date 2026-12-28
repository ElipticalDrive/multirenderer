//! The topology: a pipeline's units, each some cores of the CPU, all of it, or a device's domain of
//! control, and its nodes run on the unit it places them on. Producers on a unit of one core and
//! on one of two run there, the scheduler's counts naming them, no more of a unit's running at
//! once than it has cores (counted by the scheduler and by the nodes themselves); one placed
//! nowhere runs on the default unit, stated or not. A producer whose nodes are on two units has
//! each run on its own; two producers in lockstep but for their units stay apart, unless the
//! option `merge` merges parts on units of one machine too: a chain over two units gives the same
//! values with no part merged, those on one unit, and all of them, each node on its unit. The
//! deterministic schedule gives the values the free one gives. A pipeline of the caller's section
//! with its nodes on two units, and one driving a GPU from a unit of one core, give the values they
//! give on one. What no topology is, is refused, saying why; and a pipeline is written with all
//! of it. Units together owning more cores than the machine has are said so by the status.
//!
//! Nodes on several GPUs, in a process whose run gives them (`MR_GPU`): one card named twice (two
//! devices, neither taking the other's buffers) gives the values of one device, for values and for
//! state crossing between them, and for a node split over both; a card beside a software adapter
//! gives planted whole numbers as worked by hand. A GPU the run does not give is refused by name.
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mr_core::pipeline::{Part as _, Pipeline, Unit};
use mr_core::{
    Access, Node, Domain, DynInstance, Extent, FnDecl, BuiltPipeline, Io, KnobDecl, Library,
    Merge, Options, OutputRole, Port, CompiledPipeline, RanOn, Read, Stored, Why, Invalid,
};
use mr_testing::planted::{self, EveryNth, divided};
use mr_testing::{built, run_stored, pipeline, unopened};

mr_core::roles! { in { r#in, all, size, v } out { out, size } }

mr_core::parts! {
    Planted {
        Size = "size", Ramp = "ramp", Mixed = "mixed", Source = "source", One = "one",
    }
}

/// The device slot the system itself runs on.
const HOST: &str = "cpu";

/// What the planted nodes of a pipeline did.
#[derive(Default)]
struct Seen {
    /// Per run of a planted node: its knob `id`, what it gave.
    runs: Mutex<Vec<(u32, u32)>>,
    /// Per knob `unit`, the runs under way and the most there were.
    now: [AtomicUsize; 4],
    most: [AtomicUsize; 4],
}

impl Seen {
    /// What node instance `id` gave, but for what it gave of nothing, in order.
    fn gave(&self, id: u32) -> Vec<u32> {
        self.runs.lock().unwrap().iter().filter(|r| r.0 == id && r.1 > 0).map(|r| r.1).collect()
    }

    fn most(&self, unit: usize) -> usize {
        self.most[unit].load(Ordering::SeqCst)
    }
}

fn numbers(name: &'static str) -> Port {
    let words = |v: &mr_core::Value| v.downcast_ref::<Vec<u32>>().expect("numbers").clone();
    Port::of::<Vec<u32>>(name).stored(Stored::new(1, words, |w, _, _| Box::new(w.to_vec())))
}

/// Gives which of its runs this is, or, reading, ten times what it reads and 1 (0 of nothing).
struct Step {
    seen: Arc<Seen>,
    reads: bool,
    id: u32,
    unit: usize,
    runs: u32,
}

impl DynInstance for Step {
    fn call(&mut self, _: usize, io: &mut Io) {
        let seen = &self.seen;
        let now = seen.now[self.unit].fetch_add(1, Ordering::SeqCst) + 1;
        seen.most[self.unit].fetch_max(now, Ordering::SeqCst);
        self.runs += 1;
        std::thread::sleep(Duration::from_micros(200));
        let gives = match self.reads {
            true => io.read::<Vec<u32>>(In::r#in).first().map_or(0, |v| if *v == 0 { 0 } else { v * 10 + 1 }),
            false => self.runs,
        };
        seen.runs.lock().unwrap().push((self.id, gives));
        seen.now[self.unit].fetch_sub(1, Ordering::SeqCst);
        io.write(Out::out, vec![gives]);
    }
}

fn library(seen: &Arc<Seen>) -> Library {
    let mut lib = mr_parts::library();
    let native: Vec<&'static str> = lib.native_apis();
    let step = |reads: bool| {
        let (seen, native) = (seen.clone(), native.clone());
        mr_core::node_maker(move || {
            let seen = seen.clone();
            let knob = |name| KnobDecl { name, ..Default::default() };
            Node {
                inputs: if reads { vec![numbers("in")] } else { vec![] },
                outputs: vec![numbers("out")],
                knobs: vec![knob("id"), knob("unit")],
                functions: vec![FnDecl {
                    reads: if reads { vec![Read::Input { input: 0, how: Access::AtAny }] } else { vec![] },
                    writes: vec![Out::out.write(mr_core::Out::One)],
                    apis: native.clone(),
                    pure: reads,
                    ..FnDecl::new("run", Domain::Once)
                }],
                doc: "A planted node instance.",
                ..Node::new(
                    mr_core::instance_maker(move |k| Box::new(Step { seen: seen.clone(), reads, id: k.get("id") as u32, unit: k.get("unit") as usize, runs: 0 })),
                )
            }
        })
    };
    lib.nodes_mut().extend([("source", step(false)), ("one", step(true))]);
    lib
}

fn planted(g: &BuiltPipeline, deterministic: bool) -> (CompiledPipeline, Arc<Seen>) {
    let seen = Arc::new(Seen::default());
    let options = Options { deterministic, ..Options::default() };
    (CompiledPipeline::compile_with(g, &library(&seen), options).unwrap_or_else(|e| panic!("{e:?}")), seen)
}

/// Asks `p` for values until `is` (60 s bound a hang).
fn until(p: &mut CompiledPipeline, is: impl Fn(&CompiledPipeline) -> bool) {
    let start = Instant::now();
    while !is(p) {
        assert!(start.elapsed() < Duration::from_secs(60), "what is waited for never came: {:?}", p.ran_on());
        p.next_stored().unwrap_or_else(|f| panic!("{f}"));
    }
}

/// `n` producers named `LETTER0`.., their nodes on `unit` (its number `at`, their ids from
/// `100 at`), each read by a node instance `rLETTER0`.. placed nowhere, which shows what the last
/// gave: an output in no group, so made apart, by a producer of the default unit.
fn producers<'s>(s: &'s Pipeline, unit: Option<Unit<'s>>, letter: &str, at: usize, n: usize) {
    for k in 0..n {
        let named = |node: Planted, name: String| s.add(node).named(&name);
        let made = named(Planted::Source, format!("{letter}{k}")).knob("id", (100 * at + k) as i32).knob("unit", at as i32);
        let made = if let Some(unit) = unit { made.within(unit) } else { made };
        let reader = named(Planted::One, format!("r{letter}{k}")).knob("id", 1000).knob("unit", 3);
        reader.read(In::r#in, made.out(Out::out)).asynchronous();
        s.output(reader.out(Out::out)).named(&format!("{letter}{k}"));
    }
}

/// What ran on the cores of unit `unit`.
fn on<'a>(ran: &'a [RanOn], unit: &str) -> &'a RanOn {
    ran.iter().find(|r| r.units.iter().any(|u| u == unit)).unwrap_or_else(|| panic!("no {unit} in {ran:?}"))
}

fn names(ran: &RanOn) -> Vec<&str> {
    ran.calls.iter().map(|c| c.0.as_str()).collect()
}

/// Four producers on a unit of one core, four on one of two, two placed nowhere (or on `stated`,
/// the default unit, of one core).
fn units(s: &Pipeline, stated: bool) {
    producers(s, Some(s.unit(&[HOST]).cores(1).named("one")), "a", 0, 4);
    producers(s, Some(s.unit(&[HOST]).cores(2).named("two")), "b", 1, 4);
    producers(s, None, "c", 2, 2);
    if stated {
        s.default_unit(s.unit(&[HOST]).cores(1).named("rest"));
    }
}

#[test]
fn each_unit_runs_what_is_placed_on_it_on_its_cores() {
    for stated in [false, true] {
        let g = built(|s| units(s, stated));
        let (mut p, seen) = planted(&g, false);
        // Ten producers and their ten readers: these run at their own pace, so each is waited for,
        // and so are the two cores of a unit busy at once, which a loaded machine makes rare.
        until(&mut p, |p| {
            let ran = p.ran_on();
            let calls: Vec<u64> = ran.iter().flat_map(|r| r.calls.iter().map(|c| c.1)).collect();
            calls.len() == 20 && calls.iter().all(|&n| n >= 20) && on(&ran, "two").at_once >= 2
        });
        let ran = p.ran_on();
        let (one, two) = (on(&ran, "one"), on(&ran, "two"));
        assert_eq!((one.cores, names(one)), (1, vec!["a0", "a1", "a2", "a3"]));
        assert_eq!((two.cores, names(two)), (2, vec!["b0", "b1", "b2", "b3"]));
        let rest = on(&ran, if stated { "rest" } else { "the default unit" });
        let readers = ["ra0", "ra1", "ra2", "ra3", "rb0", "rb1", "rb2", "rb3", "rc0", "rc1"];
        let nowhere: Vec<&str> = ["c0", "c1"].into_iter().chain(readers).collect();
        assert_eq!(names(rest), nowhere, "placed nowhere, on the default unit");
        assert_eq!(ran.len(), 3, "{ran:?}");
        for (k, r) in [(0, one), (1, two), (2, rest)] {
            assert!(r.at_once >= 1 && r.at_once <= r.cores, "{r:?}");
            assert!(seen.most(k) <= r.cores, "{} at once: {r:?}", seen.most(k));
            assert!(r.calls.iter().all(|c| c.1 >= 20), "{r:?}");
        }
    }
}

/// A chain of three in the producer: its first and last node on unit `one`, the second on `two`;
/// then, read asynchronously, one on `two`, in lockstep with it but for its unit.
fn across(s: &Pipeline) {
    let (one, two) = (s.unit(&[HOST]).cores(1).named("one"), s.unit(&[HOST]).cores(1).named("two"));
    let instance = |node: Planted, name: &str, id: i32, unit: i32| s.add(node).named(name).knob("id", id).knob("unit", unit);
    let a = instance(Planted::Source, "a", 0, 0).within(one);
    let b = instance(Planted::One, "b", 1, 1).within(two);
    let c = instance(Planted::One, "c", 2, 0).within(one);
    let d = instance(Planted::One, "d", 3, 1).within(two);
    let r = instance(Planted::One, "r", 4, 3);
    b.read(In::r#in, a.out(Out::out));
    c.read(In::r#in, b.out(Out::out));
    d.read(In::r#in, c.out(Out::out)).asynchronous();
    r.read(In::r#in, d.out(Out::out)).asynchronous();
    s.output(r.out(Out::out)).named("r");
}

#[test]
fn a_part_across_units_runs_each_node_on_its_own() {
    let mut gave: Vec<Vec<Vec<u32>>> = vec![];
    for deterministic in [false, true] {
        let (mut p, seen) = planted(&built(across), deterministic);
        until(&mut p, |_| seen.gave(4).len() >= 20);
        assert_eq!(p.tasks(), 2);
        let apart = p.edges().iter().find(|e| e.edge == "c.out -> d.in").unwrap().lockstep.clone();
        assert_eq!(apart, Some(Err("its two parts run on the cores of two units".into())));
        let ran = p.ran_on();
        assert_eq!(names(on(&ran, "one")), ["a", "c"]);
        assert_eq!(names(on(&ran, "two")), ["b", "d"]);
        for (k, unit) in ["one", "two"].into_iter().enumerate() {
            // Deterministic, on the caller's thread: no core is taken.
            assert_eq!((on(&ran, unit).at_once, seen.most(k)), (usize::from(!deterministic), 1), "{ran:?}");
        }
        gave.push((0..5).map(|id| seen.gave(id)[..20].to_vec()).collect());
    }
    // Every value once, in order, matched by the run of `a` it was made from.
    assert_eq!(gave[0], gave[1]);
    assert_eq!(gave[0][4], (1..=20).map(|k| k * 10_000 + 1_111).collect::<Vec<u32>>());
}

/// A chain read asynchronously all along: `a` and `b` on unit `one`, `c` on unit `two`, `r`
/// of the caller's section.
fn chain_over_two_units(s: &Pipeline) {
    let (one, two) = (s.unit(&[HOST]).cores(1).named("one"), s.unit(&[HOST]).cores(1).named("two"));
    let instance = |node: Planted, name: &str, id: i32, unit: i32| s.add(node).named(name).knob("id", id).knob("unit", unit);
    let a = instance(Planted::Source, "a", 0, 0).within(one);
    let b = instance(Planted::One, "b", 1, 0).within(one);
    let c = instance(Planted::One, "c", 2, 1).within(two);
    let r = instance(Planted::One, "r", 4, 3);
    b.read(In::r#in, a.out(Out::out)).asynchronous();
    c.read(In::r#in, b.out(Out::out)).asynchronous();
    r.read(In::r#in, c.out(Out::out)).asynchronous();
    s.output(r.out(Out::out)).named("r");
}

#[test]
fn merging_parts_across_units_is_an_option_giving_the_same_values_at_each_setting() {
    let g = built(chain_over_two_units);
    let off = "they are in lockstep, but the option `merge` is off";
    let units = "its two parts run on the cores of two units";
    let mut gave: Vec<Vec<Vec<u32>>> = vec![];
    for (merge, tasks, a_b, b_c) in [(Merge::Off, 3, Some(off), Some(units)), (Merge::Unit, 2, None, Some(units)), (Merge::Machine, 1, None, None)] {
        let seen = Arc::new(Seen::default());
        let options = Options { merge, ..Options::default() };
        let mut p = CompiledPipeline::compile_with(&g, &library(&seen), options).unwrap_or_else(|e| panic!("{e:?}"));
        until(&mut p, |_| seen.gave(4).len() >= 20);
        assert_eq!(p.tasks(), tasks, "{merge:?}");
        for (edge, why) in [("a.out -> b.in", a_b), ("b.out -> c.in", b_c)] {
            let shown = p.edges().iter().find(|e| e.edge == edge).unwrap().lockstep.clone();
            match why {
                Some(why) => assert_eq!(shown, Some(Err(why.into())), "{merge:?} {edge}"),
                None => assert!(matches!(shown, Some(Ok(_))), "{merge:?} {edge}: {shown:?}"),
            }
        }
        // Merged or not, each node runs on the cores of its own unit.
        let ran = p.ran_on();
        assert_eq!((names(on(&ran, "one")), names(on(&ran, "two"))), (vec!["a", "b"], vec!["c"]), "{merge:?}");
        gave.push([0, 1, 2, 4].into_iter().map(|id| seen.gave(id)[..20].to_vec()).collect());
    }
    // Every value once, in order, matched by the run of `a` it was made from.
    assert!(gave.iter().all(|g| *g == gave[0]), "{gave:?}");
    assert_eq!(gave[0][3], (1..=20).map(|k| k * 1_000 + 111).collect::<Vec<u32>>());
}

#[test]
fn the_deterministic_schedule_gives_the_values_the_free_one_gives() {
    let g = built(|s| units(s, true));
    let gave = |deterministic: bool| -> HashMap<u32, Vec<u32>> {
        let (mut p, seen) = planted(&g, deterministic);
        let ids: Vec<u32> = (0..4).chain(100..104).chain(200..202).collect();
        until(&mut p, |_| ids.iter().all(|&id| seen.gave(id).len() >= 10));
        assert_eq!(names(on(&p.ran_on(), "two")), ["b0", "b1", "b2", "b3"]);
        ids.iter().map(|&id| (id, seen.gave(id)[..10].to_vec())).collect()
    };
    assert_eq!(gave(true), gave(false));
}

/// The outputs of three runs of `g`, a shipped pipeline changed, and what ran where; none where a
/// device it needs cannot be opened.
fn shown(g: &BuiltPipeline) -> Option<(Vec<Vec<u32>>, Vec<RanOn>)> {
    let compiled = match CompiledPipeline::compile(g, &mr_parts::library()) {
        Ok(p) => p,
        Err(e) => {
            assert!(unopened(&e) || e.iter().all(|e| e.why == Why::Unknown && e.reason.contains("`gpu`")), "{e:?}");
            eprintln!("SKIPPED: {e:?}");
            return None;
        }
    };
    let mut p = mr_testing::running(compiled);
    let words = (0..3).flat_map(|_| run_stored(&mut p, [48, 32]).unwrap_or_else(|f| panic!("{f}"))).map(|o| o.1.to_vec()).collect();
    Some((words, p.ran_on()))
}

#[test]
fn the_callers_part_on_two_units_gives_what_it_gives_on_one() {
    let whole = pipeline("spine");
    let mut split = whole.clone();
    let pair = built(|s| {
        s.unit(&[HOST]).cores(1).named("one");
        s.unit(&[HOST]).cores(2).named("two");
    });
    split.topology = pair.topology;
    // The world and its day run beside the caller's part, at any time: they stay on neither unit.
    let beside = |id: &str| ["world", "day"].contains(&id);
    for (k, n) in split.instances.iter_mut().filter(|n| !beside(&n.id)).enumerate() {
        n.unit = Some(["one", "two"][k % 2].into());
    }
    let (on_one, ran) = shown(&whole).expect("on the CPU");
    assert!(ran.iter().flat_map(|r| &r.calls).all(|c| beside(&c.0)), "the caller's section ran elsewhere: {ran:?}");
    let (on_two, ran) = shown(&split).expect("on the CPU");
    assert!(on_one == on_two, "other values on two units");
    for unit in ["one", "two"] {
        assert!(!on(&ran, unit).calls.is_empty(), "{ran:?}");
        assert_eq!(on(&ran, unit).at_once, 1, "one run, one core at a time: {ran:?}");
    }
}

#[test]
fn a_gpu_is_a_unit_driven_from_the_cores_of_another() {
    let g = pipeline("spine walk.place=gpu prim.place=gpu shade.place=gpu");
    let placed: Vec<String> = g.instances.iter().filter(|n| n.unit.as_deref() == Some("gpu")).map(|n| n.id.clone()).collect();
    assert!(!placed.is_empty());
    let mut driven = g.clone();
    let units = built(|s| {
        let drives = s.unit(&[HOST]).cores(1).named("drives");
        s.unit(&["gpu"]).named("gpu").driven_by(drives);
    });
    driven.topology = units.topology;
    let Some((by_default, _)) = shown(&g) else { return };
    let (by_one, ran) = shown(&driven).expect("the device is there");
    assert!(by_default == by_one, "other values driven from another unit");
    let drives = on(&ran, "gpu");
    assert_eq!((&drives.units[..], drives.cores, drives.at_once), (&["drives".to_string(), "gpu".to_string()][..], 1, 1));
    assert!(names(drives).iter().all(|n| placed.iter().any(|p| p == n)) && !drives.calls.is_empty(), "{ran:?}");
}

/// What the child process [`several_gpus`] starts runs, by name.
const CHILD: &str = "MR_TOPOLOGY_CHILD";

/// Runs [`nodes_run_on_several_gpus`] as a process doing `what`, its run giving the GPUs `gpus`;
/// what it skipped is said here.
fn several_gpus(what: &str, gpus: Option<&str>) {
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    let name = mr_testing::test_name(module_path!(), "nodes_run_on_several_gpus");
    command.args(["--exact", &name, "--nocapture", "--test-threads=1"]).env(CHILD, what).env_remove("MR_GPU");
    let out = command.envs(gpus.map(|g| ("MR_GPU", g))).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && text.contains("1 passed"), "`{what}` with the GPUs {gpus:?} failed:\n{text}");
    text.lines().filter(|l| l.contains("SKIPPED")).for_each(|l| eprintln!("{l}"));
}

#[test]
fn nodes_run_on_several_gpus() {
    let _keep = mr_core::Keep::new();
    match std::env::var(CHILD).as_deref() {
        Ok("shipped") => return shipped_over_two_gpus(),
        Ok("whole numbers") => return whole_numbers_over_two_gpus(),
        Ok("not given") => return a_gpu_not_given_is_refused(),
        _ => {}
    }
    several_gpus("not given", None);
    let Some(p) = mr_testing::made(&pipeline("spine walk.place=gpu"), &mr_parts::library(), Options::default()) else {
        return eprintln!("SKIPPED: no GPU opens here");
    };
    // Its name up to a comma, which parts the entries.
    let card = p.device_names().remove(0);
    let card = card.split(',').next().unwrap();
    let twice = format!("{card},{card}");
    several_gpus("shipped", Some(&twice));
    several_gpus("whole numbers", Some(&twice));
    if !card.starts_with("llvmpipe") {
        several_gpus("whole numbers", Some(&format!("{card},llvmpipe")));
    }
}

/// Shipped pipelines with nodes on two GPUs give what they give on one: values crossing there and
/// back, and state one GPU owns, its nodes' functions writing it there, called on the other.
fn shipped_over_two_gpus() {
    for (whole, moved) in [("spine walk.place=gpu prim.place=gpu shade.place=gpu", "prim"), ("spine store.place=gpu walk.place=gpu prim.place=gpu", "store")] {
        let (one, two) = (pipeline(whole), pipeline(&format!("{whole} {moved}.place=gpu2")));
        let runs = |g| shown(g).expect("the parent opened it").0;
        assert!(runs(&one) == runs(&two), "{whole}: other values with `{moved}` on a second GPU");
        let p = CompiledPipeline::compile(&two, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}"));
        let on = |gpu: &str| p.placement().iter().any(|(_, at)| at.iter().any(|e| e.ends_with(&format!(" on {gpu}"))));
        assert!(on("gpu") && on("gpu2"), "{whole}: {:?}", p.placement());
    }
}

/// The run of the planted whole numbers: no side a multiple of the devices.
const ROWS: [u32; 2] = [13, 7];

/// A node whose code is all the device's.
struct OnDevice;

impl DynInstance for OnDevice {
    fn call(&mut self, _: usize, _: &mut Io) {
        unreachable!("runs on the device")
    }
}

/// Planted nodes in the API of text alone: `ramp`, numbers over an image, and `mixed`, each of what
/// it reads with the next one.
fn whole_numbers() -> Library {
    let mut lib = mr_parts::library();
    let apis = planted::apis(&lib);
    let list = move |name| divided::<EveryNth>(planted::list(name, apis));
    let over = move |name, inputs: Vec<Port>, reads, code| {
        let run = Domain::Grid(Extent { input: 0, shape: &planted::ROWS });
        let writes = vec![Out::out.write(mr_core::Out::One)];
        Node {
            inputs: [vec![planted::list("size", apis)], inputs].concat(),
            outputs: vec![list("out")],
            functions: vec![FnDecl { reads, writes, apis: vec![apis.1], ..FnDecl::new(name, run) }],
            code: vec![(apis.1, code)],
            doc: "Planted whole numbers.",
            ..Node::new(mr_core::instance_maker(|_| Box::new(OnDevice)))
        }
    };
    let ramp = move || {
        over("ramp", vec![], vec![], "fn $self.ramp(px: vec2<u32>, extent: vec2<u32>) -> u32 { return px.x + 100u * px.y; }")
    };
    let mixed = move || {
        let reads = vec![Read::Input { input: 1, how: Access::AtOwn }, Read::Input { input: 2, how: Access::AtAny }];
        let code = "fn $self.mixed(px: vec2<u32>, extent: vec2<u32>, v: u32) -> u32 {
            return 3u * v + $any.all((px.y * extent.x + px.x + 1u) % $count.all);
        }";
        over("mixed", vec![list("v"), list("all")], reads, code)
    };
    lib.nodes_mut().extend([
        (Planted::Size.name(), mr_core::node_maker(move || planted::size(&ROWS, apis))),
        (Planted::Ramp.name(), mr_core::node_maker(ramp)),
        (Planted::Mixed.name(), mr_core::node_maker(mixed)),
    ]);
    lib
}

/// Whole numbers made on `gpu`, mixed on `gpu2`, on `gpu` again, and by both, a share each, are
/// those worked by hand.
fn whole_numbers_over_two_gpus() {
    let g = built(|s| {
        let (first, second) = (s.unit(&["gpu"]).named("first"), s.unit(&["gpu2"]).named("second"));
        let both = s.unit(&["gpu", "gpu2"]).named("both");
        let size = s.add(Planted::Size).named("size");
        let ramp = s.add(Planted::Ramp).named("ramp").within(first);
        ramp.read(In::size, size.out(Out::size));
        let there = s.add(Planted::Mixed).named("there").within(second);
        let back = s.add(Planted::Mixed).named("back").within(first);
        let shared = s.add(Planted::Mixed).named("shared").within(both).on(&["gpu", "gpu2"]);
        for (instance, from) in [(&there, &ramp), (&back, &there), (&shared, &back)] {
            instance.read(In::size, size.out(Out::size));
            instance.read(In::v, from.out(Out::out)).apart();
            instance.read(In::all, from.out(Out::out));
        }
        s.output(back.out(Out::out)).named("back");
        s.output(shared.out(Out::out)).named("shared");
    });
    let mut p = match CompiledPipeline::compile(&g, &whole_numbers()) {
        Err(e) if e.iter().all(|e| e.at == "gpu2" && e.reason.contains("no GPU adapter's name contains")) => {
            return eprintln!("SKIPPED: {e:?}");
        }
        made => made.unwrap_or_else(|e| panic!("{e:?}")),
    };
    let at = |instance: &str| p.placement().into_iter().find(|n| n.0 == instance).expect("placed").1;
    let api = planted::apis(&mr_parts::library()).1;
    assert_eq!((at("there"), at("back")), (vec![format!("{api} on gpu2")], vec![format!("{api} on gpu")]));
    assert_eq!(at("shared"), [format!("{api} on gpu"), format!("{api} on gpu2")]);
    let [w, h] = ROWS;
    let mixed = |v: &[u32]| (0..v.len()).map(|i| 3 * v[i] + v[(i + 1) % v.len()]).collect::<Vec<u32>>();
    let back = mixed(&mixed(&(0..w * h).map(|i| i % w + 100 * (i / w)).collect::<Vec<_>>()));
    for _ in 0..2 {
        let got: HashMap<String, Vec<u32>> = mr_testing::stored_words(&mut p);
        assert_eq!(got["back"], back);
        assert_eq!(got["shared"], mixed(&back));
    }
    eprintln!("whole numbers over {:?}", p.device_names());
}

/// Where the run gives one GPU, a second is refused by name, whatever adapters there are.
fn a_gpu_not_given_is_refused() {
    let g = built(|s| {
        s.output(s.add(Planted::Source).named("a").within(s.unit(&["gpu2"]).named("u")).out(Out::out)).named("a");
    });
    let said = CompiledPipeline::refused(&g, &library(&Arc::default()), Options::default());
    assert!(said == [(Why::Unknown, "u")] && said[0].reason.contains("`gpu2`") && said[0].reason.contains("cpu, gpu"), "{said:?}");
}

/// What states a topology, the kind of its refusal and what that names.
type Case<'a> = (&'a dyn Fn(&Pipeline), Why, String);

#[test]
fn what_is_no_topology_is_refused_saying_why() {
    let refused = |state: &dyn Fn(&Pipeline)| -> Vec<Invalid> {
        let g = built(|s| {
            state(s);
            s.output(s.add(Planted::Source).named("a").out(Out::out)).named("a");
        });
        CompiledPipeline::refused(&g, &library(&Arc::default()), Options::default())
    };
    assert!(refused(&|s| { s.unit(&[HOST]).cores(1).named("u"); }).is_empty());
    let machine = mr_core::cores::Pool::machine().size();
    let cases: [Case; 11] = [
        (&|s| { s.unit(&[HOST]).cores(0).named("u"); }, Why::Placement, "one core".into()),
        (&|s| { s.unit(&[HOST]).cores(1 << 20).named("u"); }, Why::Placement, format!("{} cores, and there are {machine}", 1 << 20)),
        (
            &|s| {
                let by = s.unit(&[HOST]).named("by");
                s.unit(&[HOST]).named("u").driven_by(by);
            },
            Why::Placement,
            "`by`".into(),
        ),
        (&|s| { s.unit(&["nowhere"]).named("u"); }, Why::Unknown, "`nowhere`".into()),
        (
            &|s| { s.unit(&["nowhere"]).cores(2).named("u"); },
            Why::Placement,
            "nowhere".into(),
        ),
        (
            &|s| {
                let here = s.unit(&[HOST]).cores(1).named("here");
                let there = s.unit(&[HOST]).named("there").on_machine("far");
                s.work_group(&[here, there]).named("u");
            },
            Why::Placement,
            "`here` is on this machine, and `there` on machine `far`".into(),
        ),
        // What a far machine's fallback cannot be, said at the machine.
        (
            &|s| s.fallback("u", s.unit(&[HOST]).named("here")),
            Why::Unknown,
            "`here`".into(),
        ),
        (
            &|s| {
                s.unit(&[HOST]).named("there").on_machine("u");
                s.fallback("u", s.unit(&[HOST]).named("one"));
                s.fallback("u", s.unit(&[HOST]).named("other"));
            },
            Why::Twice,
            "`other`, and unit `one`".into(),
        ),
        (
            &|s| {
                s.unit(&[HOST]).named("there").on_machine("u");
                s.fallback("u", s.work_group(&[s.unit(&[HOST]).cores(1)]).named("all"));
            },
            Why::Placement,
            "`all`".into(),
        ),
        (
            &|s| {
                s.unit(&[HOST]).named("there").on_machine("u");
                s.fallback("u", s.unit(&[HOST]).named("away").on_machine("elsewhere"));
            },
            Why::NotBuilt,
            "`away` on machine `elsewhere`".into(),
        ),
        // What is placed there, in a pipeline of its own, is said nothing of.
        (&|s| producers(s, Some(s.unit(&["nowhere"]).named("u")), "p", 0, 1), Why::Unknown, "`nowhere`".into()),
    ];
    for (state, why, named) in cases {
        let said = refused(state);
        assert_eq!(said.iter().filter(|e| e.why == why && e.reason.contains(&named)).count(), 1, "{why:?}, {named}: {said:?}");
        assert!(said.iter().all(|e| e.at == "u"), "{why:?}, {named}: {said:?}");
        // Beside a node no unit has to do with, bound to nothing: each says what it says alone.
        let mut beside = refused(&|s| {
            state(s);
            s.add(Planted::One).named("other");
        });
        assert!(beside.pop().is_some_and(|e| e == (Why::MissingInput, "other")), "{why:?}, {named}");
        assert_eq!(beside, said);
    }
}

#[test]
fn a_pipeline_is_written_with_its_topology() {
    let g = built(|s| {
        let rest = s.unit(&[HOST]).cores(2).named("rest");
        let far = s.unit(&["far"]).named("far").driven_by(rest);
        s.default_unit(rest);
        s.output(s.add(Planted::Source).named("a").within(far).out(Out::out)).named("a");
    });
    let compiled = mr_core::pipeline::by_name(&g).unwrap();
    for statement in [
        "let rest = s.unit(&[\"cpu\"]).named(\"rest\").cores(2);",
        "let far = s.unit(&[\"far\"]).named(\"far\");",
        "far.driven_by(rest);",
        "s.default_unit(rest);",
        ".within(far)",
    ] {
        assert!(compiled.contains(statement), "{statement} in\n{compiled}");
    }
}

/// Units together owning more cores than the machine has run all the same, and the pipeline's
/// status says so, naming the cores they own and those it has; within them, it says nothing.
#[test]
fn units_owning_more_cores_than_the_machine_has_are_said_so() {
    let machine = mr_core::cores::Pool::machine().size();
    let over = |cores: [usize; 2]| {
        let g = built(|s| {
            for (k, n) in cores.into_iter().enumerate() {
                let unit = s.unit(&[HOST]).cores(n).named(&format!("u{k}"));
                let instance = s.add(Planted::Source).named(&format!("a{k}")).knob("id", k as i32).knob("unit", k as i32).within(unit);
                s.output(instance.out(Out::out)).named(&format!("a{k}"));
            }
        });
        let (p, _) = planted(&g, true);
        assert_eq!(p.cores_over(), mr_core::Status::of(&p).cores_over);
        p.cores_over()
    };
    if machine >= 2 {
        assert_eq!(over([1, 1]), None);
    }
    assert_eq!(over([machine, 1]), Some((machine + 1, machine)));
    assert_eq!(over([machine, machine]), Some((2 * machine, machine)));
}
