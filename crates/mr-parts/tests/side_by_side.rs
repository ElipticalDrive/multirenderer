//! Renderers side by side, each isolated by a thread of its own: several pipelines run at once,
//! every run equal to the same pipeline run alone; one failing (a crash in a node instance, a crash
//! in the work handed to it, a pipeline that cannot be compiled, a crash while making it) is shown
//! as that renderer's failure, while the others go on. A failed renderer stays failed until
//! restarted: then its runs are those of a pipeline compiled anew with the knobs set since
//! its start (and the inputs: a run with none set anew is the same), whether a node instance, the
//! work handed to it or setting a knob again crashed it or its thread died; a restart that cannot
//! compile shows why and may be tried again, a knob it refuses is kept for the next, and a healthy
//! renderer restarted starts over. Names no node: a crash is injected by wrapping a node instance's
//! node found from the pipeline.
use mr_testing::{around::around, compiled, pipeline_fed, outputs_at, sized};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::channel;

use mr_core::{Node, DynInstance, MakeNode, BuiltPipeline, InputElement, Io, Isolated, Knob, Library, Options, CompiledPipeline, RendererThread};

mr_core::roles! { out { image } }

mr_core::parts! { Planted { NoSuchNode = "no_such_node" } }

const SCREEN: [u32; 2] = [64, 48];
/// The spine shaded through a medium: primary rays (`prim`) and shading, two nodes with knobs.
const MEDIUM: &str = "spine-lit-medium";
const RUNS: usize = 3;
const NAMES: [&str; 4] = ["spine", "faces.rs", "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu", "faces raster.place=gpu shade.place=gpu"];

/// `g` compiled, or `None` where its devices cannot be opened here.
fn compile(g: &BuiltPipeline, lib: &Library, options: Options) -> Option<Result<CompiledPipeline, String>> {
    compiled(g, lib, options).map(|made| made.map_err(|e| format!("{e:?}")))
}

/// One run's outputs.
type Run = Vec<mr_core::compile::Output>;

/// The pipelines whose devices can be opened, with their runs made alone, one after another.
fn alone() -> Vec<(&'static str, Vec<Run>)> {
    NAMES
        .iter()
        .filter_map(|&name| {
            let mut p = compile(&pipeline_fed(name), &mr_parts::library(), Options::default())?.unwrap();
            let runs = (0..RUNS).map(|_| outputs_at(&mut p, SCREEN).unwrap()).collect();
            Some((name, runs))
        })
        .collect()
}

/// A renderer running pipeline `name` as compiled with the default options.
fn start(name: &'static str) -> RendererThread {
    RendererThread::start(name, move || {
        compile(&pipeline_fed(name), &mr_parts::library(), Options::default()).unwrap()
    })
}

#[test]
fn renderers_run_side_by_side() {
    let alone = alone();
    let renderers: Vec<RendererThread> = alone.iter().map(|(name, _)| start(name)).collect();
    // Every piece of work handed over before any answer is waited for.
    let threads: Vec<_> = renderers.iter().map(|r| r.ask(|_| std::thread::current().id())).collect();
    let runs: Vec<Vec<_>> = renderers
        .iter()
        .map(|r| (0..RUNS).map(|_| r.ask(|p| outputs_at(p, SCREEN))).collect())
        .collect();
    let threads: HashSet<_> = threads.into_iter().map(|t| t.wait().unwrap()).collect();
    assert_eq!(threads.len(), renderers.len(), "a thread each");
    assert!(!threads.contains(&std::thread::current().id()));
    for ((name, expected), replies) in alone.iter().zip(runs) {
        for (i, (reply, expected)) in replies.into_iter().zip(expected).enumerate() {
            let got = reply.wait().unwrap().unwrap_or_else(|f| panic!("{name}: {f}"));
            assert_eq!(&got, expected, "{name}, run {i}");
        }
    }
    println!("side by side, each run as alone: {:?}", alone.iter().map(|a| a.0).collect::<Vec<_>>());
}

/// A node crashing whenever one of its functions is called.
struct Crashing;

impl DynInstance for Crashing {
    fn call(&mut self, _: usize, _: &mut Io) {
        panic!("injected crash");
    }
}

/// Node `make`, its node instances crashing.
fn crashing(make: MakeNode) -> MakeNode {
    mr_core::node_maker(move || Node { new: mr_core::instance_maker(|_| Box::new(Crashing)), ..make() })
}

#[test]
fn one_failing_leaves_the_others_going_on() {
    let alone = alone();
    let healthy: Vec<RendererThread> = alone.iter().map(|(name, _)| start(name)).collect();

    // A crash in a node: the first node of the first pipeline.
    let mut g = pipeline_fed(NAMES[0]);
    let mut lib = mr_parts::library();
    let make = lib.listed(&g.instances[0].node).unwrap().1.clone();
    lib.nodes_mut().push(("crashing", crashing(make)));
    g.instances[0].node = "crashing".into();
    let instance = g.instances[0].id.clone();
    let unfused = Options {
        fuse: false,
        ..Options::default()
    };
    let in_instance = RendererThread::start("crash in a node instance", move || compile(&g, &lib, unfused).unwrap());
    // A crash in the work handed to the renderer, outside its pipeline.
    let in_work = start(NAMES[0]);
    // A pipeline that cannot be compiled, and a crash while making the pipeline's code.
    let invalid = RendererThread::start("invalid", || {
        let g = mr_testing::built(|s| {
            let a = s.add(Planted::NoSuchNode).named("a");
            s.output(a.out(Out::image)).named("image");
        });
        compile(&g, &mr_parts::library(), Options::default()).unwrap()
    });
    let making = RendererThread::start("crash while making", || -> Result<CompiledPipeline, String> { panic!("injected crash") });

    let instance_failed = in_instance.ask(|p| outputs_at(p, SCREEN)).wait().unwrap().expect_err("a crash gave values");
    println!("crash in a node instance: {instance_failed}");
    assert!(instance_failed.at.starts_with(&instance) && instance_failed.reason.contains("injected crash"));
    let work_failed = in_work.ask(|_| panic!("injected crash")).wait().expect_err("a crash gave an answer");
    println!("crash in the work: {work_failed}");
    assert!(work_failed.at.contains("thread") && work_failed.reason.contains("injected crash"));
    let invalid_failed = invalid.ask(|_| ()).wait().expect_err("an invalid pipeline ran");
    println!("invalid pipeline: {invalid_failed}");
    assert!(invalid_failed.reason.contains("no_such_node"));
    let making_failed = making.ask(|_| ()).wait().expect_err("a crashed renderer ran");
    println!("crash while making: {making_failed}");
    assert!(making_failed.reason.contains("injected crash"));

    // The failed stay failed, with the same failure; the healthy give every run as alone.
    for i in 0..RUNS {
        let asked: Vec<_> = healthy.iter().map(|r| r.ask(|p| outputs_at(p, SCREEN))).collect();
        assert_eq!(in_instance.ask(|p| outputs_at(p, SCREEN)).wait().unwrap(), Err(instance_failed.clone()));
        assert_eq!(in_work.ask(|p| outputs_at(p, SCREEN)).wait().map(|_| ()), Err(work_failed.clone()));
        assert_eq!(invalid.ask(|_| ()).wait(), Err(invalid_failed.clone()));
        assert_eq!(making.ask(|_| ()).wait(), Err(making_failed.clone()));
        for ((name, expected), reply) in alone.iter().zip(asked) {
            let got = reply.wait().unwrap().unwrap_or_else(|f| panic!("{name}: {f}"));
            assert_eq!(got, expected[i], "{name}, run {i}");
        }
    }
}

/// What the test tells the failing parts to do, shared by the test and what it makes.
#[derive(Default)]
struct Steer {
    /// Set: the failing node panics when called.
    call_panics: AtomicBool,
    /// Set: the failing node panics when made with its `grid` knob lowered (as a restart sets it).
    knob_panics: AtomicBool,
    /// What the next making of the restarted renderer's pipeline meets ([`SOUND`] and on).
    making: AtomicU8,
}

const SOUND: u8 = 0;
const INVALID: u8 = 1;
const PANICS: u8 = 2;
/// The pipeline with its node [`SHAFTS`] renamed, so a knob of that node is refused.
const RENAMED: u8 = 3;
/// The node whose knob `steps` is set.
const SHAFTS: &str = "shafts";

/// Node `make`, its node instances failing when told to.
fn failing(make: MakeNode, steer: Arc<Steer>) -> MakeNode {
    mr_core::node_maker(move || {
        let c = make();
        let new = c.new.clone();
        let steer = steer.clone();
        Node {
            new: mr_core::instance_maker(move |k| {
                assert!(
                    !(steer.knob_panics.load(Ordering::SeqCst) && k.get("grid") < 4.0),
                    "injected crash in a knob change"
                );
                let steer = steer.clone();
                around(new(k), move |inner, f, io| {
                    assert!(!steer.call_panics.load(Ordering::SeqCst), "injected crash");
                    inner.call(f, io);
                })
            }),
            ..c
        }
    })
}

/// spine-lit-medium (the spine shaded through a medium: primary rays and shading, two
/// nodes with knobs) with its node instance `prim`, rays with knobs, failing when told to, compiled
/// unfused as `steer.making` says.
fn failing_spine(steer: &Arc<Steer>) -> Result<CompiledPipeline, String> {
    let (mut g, mut lib) = (pipeline_fed(MEDIUM), mr_parts::library());
    let at = g.instances.iter().position(|n| n.id == "prim").unwrap();
    let make = lib.listed("jittered_rays").unwrap().1.clone();
    lib.nodes_mut().push(("failing", failing(make, steer.clone())));
    g.instances[at].node = "failing".into();
    match steer.making.load(Ordering::SeqCst) {
        INVALID => g.instances[at].node = "no_such_node".into(),
        PANICS => panic!("injected crash while making"),
        RENAMED => {
            for n in g.instances.iter_mut().filter(|n| n.id == SHAFTS) {
                n.id = "renamed".into();
            }
            for end in g.edges.iter_mut().flat_map(|e| [&mut e.from, &mut e.to]).filter(|end| end.instance == SHAFTS) {
                end.instance = "renamed".into();
            }
            for (_, end) in g.outputs.iter_mut().filter(|(_, end)| end.instance == SHAFTS) {
                end.instance = "renamed".into();
            }
        }
        _ => {}
    }
    let unfused = Options {
        fuse: false,
        ..Options::default()
    };
    compile(&g, &lib, unfused).unwrap()
}

/// The next [`RUNS`] runs of a renderer.
fn runs(r: &RendererThread) -> Vec<Run> {
    (0..RUNS)
        .map(|i| {
            let shot = r.shoot_with(vec![], sized(&pipeline_fed(MEDIUM), SCREEN), true).wait().unwrap_or_else(|f| panic!("run {i}: {f}"));
            shot.outputs.unwrap_or_else(|f| panic!("run {i}: {f}"))
        })
        .collect()
}

/// A value whose drop crashes: given as an answer nobody waits for, it ends the thread.
struct Bomb;

impl Drop for Bomb {
    fn drop(&mut self) {
        panic!("injected crash ending the thread");
    }
}

#[test]
fn a_restart_starts_over_and_compiles_only_what_is_gone() {
    if compile(&pipeline_fed("spine"), &mr_parts::library(), Options::default()).is_none() {
        return;
    }
    let steer = Arc::new(Steer::default());
    let alone = alone();
    let healthy: Vec<RendererThread> = alone.iter().map(|(name, _)| start(name)).collect();
    // The others give their next run as alone, whatever happens to the one restarted.
    let others = |i: usize| {
        for ((name, expected), r) in alone.iter().zip(&healthy) {
            let got = r.ask(|p| outputs_at(p, SCREEN)).wait().unwrap().unwrap_or_else(|f| panic!("{name}: {f}"));
            assert_eq!(got, expected[i], "{name}, run {i}");
        }
    };
    let (shade, rays) = ("steps", "grid");
    let (rays_id, shade_id) = ("prim".to_string(), SHAFTS.to_string());
    let knobs: Vec<Knob> = vec![(rays_id, rays.into(), 2.0), (shade_id.clone(), shade.into(), 2.0)];
    let (expected, plain) = {
        let mut p = failing_spine(&steer).unwrap();
        let plain: Vec<Run> = (0..RUNS).map(|_| outputs_at(&mut p, SCREEN).unwrap()).collect();
        let mut p = failing_spine(&steer).unwrap();
        for (n, k, v) in &knobs {
            p.set_knob(n, k, *v).unwrap();
        }
        let expected: Vec<Run> = (0..RUNS).map(|_| outputs_at(&mut p, SCREEN).unwrap()).collect();
        (expected, plain)
    };
    assert_ne!(expected[0], plain[0], "the knobs do not show");

    let mut r = RendererThread::start("restarted", {
        let steer = steer.clone();
        move || failing_spine(&steer)
    });
    // One knob set by a shot (with one refused, which is not kept), one by work handed over.
    let shot = r
        .shoot(vec![knobs[0].clone(), ("no_such_instance".into(), "x".into(), 1.0)], false)
        .wait()
        .unwrap();
    assert_eq!(shot.refused.len(), 1);
    r.ask({ let shade_id = shade_id.clone(); move |p| p.set_knob(&shade_id, "steps", 2.0) }).wait().unwrap().unwrap();
    assert_eq!(runs(&r), expected);

    // A crash in a node: failed with the same failure until restarted.
    steer.call_panics.store(true, Ordering::SeqCst);
    let failure = r.shoot_with(vec![], sized(&pipeline_fed(MEDIUM), SCREEN), true).wait().unwrap().outputs.expect_err("a crash gave values");
    steer.call_panics.store(false, Ordering::SeqCst);
    println!("crash in a node instance: {failure}");
    others(0);
    for run in [true, false] {
        assert_eq!(r.shoot(vec![], run).wait().unwrap().outputs, Err(failure.clone()));
    }
    let in_place = |r: &mut RendererThread| assert_eq!(r.restart().wait().map(|r| (r.refused, r.compiled)), Ok((vec![], None)));
    in_place(&mut r);
    assert_eq!(runs(&r), expected, "after a crash in a node instance");
    // Restarted without having failed: its state starts over.
    in_place(&mut r);
    assert_eq!(runs(&r), expected, "restarted healthy");

    // A crash in the work handed to it.
    let failure = r.ask::<()>(|_| panic!("injected crash")).wait().expect_err("a crash gave an answer");
    assert_eq!(r.shoot_with(vec![], sized(&pipeline_fed(MEDIUM), SCREEN), true).wait(), Err(failure));
    assert_eq!(r.restart().wait().map(|r| r.refused), Ok(vec![]));
    assert_eq!(runs(&r), expected, "after a crash in the work");

    // The thread itself dying.
    let dies = |r: &RendererThread| {
        let (go, wait) = channel::<()>();
        drop(r.ask(move |_| {
            wait.recv().unwrap();
            Bomb
        }));
        go.send(()).unwrap();
        r.shoot_with(vec![], sized(&pipeline_fed(MEDIUM), SCREEN), true).wait().expect_err("a dead thread answered")
    };
    let failure = dies(&r);
    println!("thread died: {failure}");
    assert_eq!(r.shoot_with(vec![], sized(&pipeline_fed(MEDIUM), SCREEN), true).wait(), Err(failure));
    let restarted = r.restart().wait().unwrap();
    assert_eq!((restarted.refused, restarted.compiled.is_some()), (vec![], true));
    assert_eq!(runs(&r), expected, "after the thread died");
    others(1);

    // Restarts that cannot compile, or crash while making or setting a knob: shown, kept,
    // and tried again.
    for (making, says) in [(INVALID, "no_such_node"), (PANICS, "injected crash while making")] {
        dies(&r);
        steer.making.store(making, Ordering::SeqCst);
        for _ in 0..2 {
            let failure = r.restart().wait().expect_err("restarted what cannot be made");
            println!("restart: {failure}");
            assert!(failure.reason.contains(says), "{failure}");
            assert_eq!(r.shoot_with(vec![], sized(&pipeline_fed(MEDIUM), SCREEN), true).wait(), Err(failure));
        }
        steer.making.store(SOUND, Ordering::SeqCst);
        assert_eq!(r.restart().wait().map(|r| r.refused), Ok(vec![]));
        assert_eq!(runs(&r), expected, "after a restart that could not be made");
    }
    dies(&r);
    steer.knob_panics.store(true, Ordering::SeqCst);
    let failure = r.restart().wait().expect_err("a crashing knob was set again");
    steer.knob_panics.store(false, Ordering::SeqCst);
    println!("restart: {failure}");
    assert!(failure.reason.contains("injected crash in a knob change"), "{failure}");
    assert_eq!(r.shoot_with(vec![], sized(&pipeline_fed(MEDIUM), SCREEN), true).wait().unwrap().outputs, Err(failure));
    assert_eq!(r.restart().wait().map(|r| r.refused), Ok(vec![]));
    assert_eq!(runs(&r), expected, "after a restart a knob crashed");

    // A knob refused at a restart is said, and set again by the next that compiles.
    dies(&r);
    steer.making.store(RENAMED, Ordering::SeqCst);
    let refused = r.restart().wait().unwrap().refused;
    assert!(refused.len() == 1 && refused[0].contains(&format!("no node instance `{shade_id}`")), "{refused:?}");
    r.shoot_with(vec![], sized(&pipeline_fed(MEDIUM), SCREEN), true).wait().unwrap().outputs.unwrap();
    dies(&r);
    steer.making.store(SOUND, Ordering::SeqCst);
    assert_eq!(r.restart().wait().map(|r| r.refused), Ok(vec![]));
    assert_eq!(runs(&r), expected, "after a refused knob");
    others(2);
}

/// The inputs set before a restart (whole, by field, and one refused, which is not kept) are in
/// force after it, the crash of a run or none between.
#[test]
fn a_restart_sets_the_inputs_again() {
    let make = || compile(&pipeline_fed("spine"), &mr_parts::library(), Options::default()).unwrap();
    if compile(&pipeline_fed("spine"), &mr_parts::library(), Options::default()).is_none() {
        return;
    }
    let mut r = RendererThread::start("inputs", make);
    let view = mr_testing::input_of(&pipeline_fed("spine"), "camera data").to_string();
    let plain = r.shoot(vec![], true).wait().unwrap().outputs.unwrap();
    let shot = r.shoot_with(vec![], sized(&pipeline_fed("spine"), SCREEN), false).wait().unwrap();
    assert_eq!(shot.refused, Vec::<String>::new());
    r.ask({ let view = view.clone(); move |p| p.set_input_field(&view, "x", 3.0) }).wait().unwrap().unwrap();
    let refused = r.shoot_with(vec![], vec![(view.clone(), InputElement::of("camera data", &[]), vec![1])], false).wait().unwrap().refused;
    assert_eq!(refused.len(), 1);
    let set = r.shoot(vec![], true).wait().unwrap().outputs.unwrap();
    assert_ne!(set, plain, "the inputs do not show");
    for _ in 0..2 {
        assert_eq!(r.restart().wait().map(|r| r.refused), Ok(vec![]));
        assert_eq!(r.shoot(vec![], true).wait().unwrap().outputs.unwrap(), set);
    }
    let _ = r.ask::<()>(|_| panic!("injected crash")).wait();
    assert_eq!(r.restart().wait().map(|r| r.refused), Ok(vec![]));
    assert_eq!(r.shoot(vec![], true).wait().unwrap().outputs.unwrap(), set, "after a crash");
}

#[test]
fn a_renderer_reports_its_pipeline_and_why_it_has_none() {
    let name = "plain";
    let Some(Ok(_)) = compile(&pipeline_fed(name), &mr_parts::library(), Options::default()) else { return };
    let r = RendererThread::start(name, move || {
        let waiting = Options::default();
        CompiledPipeline::compile_with(&pipeline_fed(name), &mr_parts::library(), waiting)
    });
    r.shoot_with(vec![], sized(&pipeline_fed("plain"), SCREEN), true).wait().unwrap();
    let status = r.status().wait().unwrap();
    assert!(status.made && status.failure.is_none() && status.invalid.is_empty());
    assert_eq!(status.edges.len(), pipeline_fed(name).edges.len(), "every edge, shown");
    assert!(!status.ran.is_empty() && !status.outputs.is_empty());
    println!("{name}: {:?}", status.edges.iter().map(|e| (&e.edge, &e.how)).collect::<Vec<_>>());

    // A pipeline that cannot be compiled: the reasons, each with its place, and the failure text.
    let mut g = pipeline_fed(name);
    g.instances[0].node = "no_such_node".into();
    let reasons = CompiledPipeline::compile(&g, &mr_parts::library()).err().expect("invalid");
    let bad = RendererThread::start("invalid", move || CompiledPipeline::compile(&g, &mr_parts::library()));
    let status = bad.status().wait().unwrap();
    assert!(!status.made);
    assert_eq!(status.invalid, reasons);
    assert!(status.invalid.iter().all(|i| !i.at.is_empty()));
    let failure = status.failure.expect("the failure of the renderer");
    assert_eq!(failure.at, "making the pipeline");
    assert!(failure.reason.contains("no_such_node"), "{failure}");
    // A pipeline made from a text error has the text only.
    let text = RendererThread::start("text", || Err::<CompiledPipeline, _>("no way".to_string()));
    let status = text.status().wait().unwrap();
    assert!(status.invalid.is_empty() && status.failure.unwrap().reason == "no way");
}

#[test]
fn a_renderer_failed_by_its_work_reports_the_failure() {
    let r = RendererThread::start("crashed", || compile(&pipeline_fed("spine"), &mr_parts::library(), Options::default()).unwrap());
    let failure = r.ask(|_| -> () { panic!("injected crash") }).wait().unwrap_err();
    let status = r.status().wait().unwrap();
    assert!(!status.made);
    assert_eq!(status.failure, Some(failure));
}
