//! The boundary in the editor, without a window: fields typed and driven, worlds, where outputs
//! go and their features, options, the worker process and the check, all by the commands of a script.
use crate::common;

use common::{Replaced, make, source_of, until_shown as until, world_lines};
use mr_testing::{unfed, edge_between, pipeline_fed, rays, shown};
use mr_testing::{built, show};
use std::{
    env, fs,
    path::PathBuf,
    process::{Command as Process, Stdio},
    time::{Duration, Instant},
};

use mr_core::{BuiltPipeline, Options, pipeline::{Assembled, Settings}, CompiledPipeline, Status, Unmade, worker};
use eframe::egui_wgpu;
use mr_editor::{
    App,
    boundary::{self, Around, By, Line, Outside, Row, Sets},
    choose,
    choose::Choice,
    command::{Ask, Asked, Command, Which},
    doc::{Item, Typing},
    editor::{Editor, Open},
    explain,
    session::{Launch, State},
    window::{self, Window},
};
use mr_parts::image::Image;
use mr_parts::parts::{
    ChangesVolume, DirectLights, LightShares, LitShading, QueryHits, Shading, SideLights,
    SurfaceColours, ViewCamera, VolumeQuery,
};

/// The plain pipeline's rays and its edges, found by the pipeline's shape: the rays' id, the
/// camera's edge into them (as `unbind` gives it), the rays' hits and the pipeline's output (the
/// shading's).
fn spine_ids() -> (String, String, String, String) {
    let g = pipeline_fed("plain");
    let prim = rays(&g);
    let wire = edge_between(&g, &unfed(&g).id, &prim.id);
    let hits = edge_between(&g, &prim.id, &shown(&g).id);
    (prim.id.clone(), format!("{} {}", wire.from, wire.to), hits.from.to_string(), g.outputs[0].1.to_string())
}

/// Set for a worker process this test binary is.
const CHILD: &str = "MR_EDITOR_BOUNDARY_CHILD";

/// Serves as the worker process of these tests.
#[test]
fn child() {
    if env::var(CHILD).is_err() || !worker::asked_to_serve() {
        return;
    }
    let build = |name: &str, settings: &Settings| mr_parts::pipeline(name).ok_or(format!("no shipped pipeline {name}"))?.assembled_with(settings);
    let by_name = move |name: &str| {
        let made = build(name, &Settings::default())?;
        CompiledPipeline::compile_with(&made.pipeline, &made.library, Options::default()).map_err(Unmade::from)
    };
    let handed = |a: &Assembled| CompiledPipeline::compile_with(&a.pipeline, &a.library, Options::default());
    worker::serve_given(by_name, build, handed).unwrap();
}

/// This test binary started as a worker process ([`child`]).
const IN_PROCESS: Launch = Launch::Process(|_| {
    let mut command = Process::new(env::current_exe().unwrap());
    command.args(["--exact", mr_testing::test_name(module_path!(), "child").as_str(), "--nocapture", "--test-threads=1"]).env(CHILD, "1").stdout(Stdio::null());
    Ok(command)
});

/// An editor on a pipeline's source building `g` ([`source_of`]), no world chosen, its
/// renderers on the test harness's thread.
fn unchosen(g: &BuiltPipeline) -> Editor {
    unchosen_by(g, Launch::TestThread)
}

/// [`unchosen`], its renderers started by `launch`.
fn unchosen_by(g: &BuiltPipeline, launch: Launch) -> Editor {
    unchosen_at(&source_of(g), launch)
}

/// [`unchosen_by`], on the pipeline's source at `path`.
fn unchosen_at(path: &str, launch: Launch) -> Editor {
    let mut e = Editor::launched(launch);
    make(&mut e, &[&format!("open {path}")]);
    e
}

/// [`unchosen`], the tests' world chosen for its inputs.
fn editor(g: &BuiltPipeline) -> Editor {
    editor_by(g, Launch::TestThread)
}

/// [`editor`], its renderers started by `launch`.
fn editor_by(g: &BuiltPipeline, launch: Launch) -> Editor {
    let mut e = unchosen_by(g, launch);
    let worlds = world_lines(g);
    make(&mut e, &worlds.iter().map(String::as_str).collect::<Vec<_>>());
    e
}

/// An editor on the shipped pipeline `name`, the world it holds the tests', its renderers started by
/// `launch`.
fn shipped_by(name: &str, launch: Launch) -> Editor {
    let mut e = Editor::launched(launch);
    make(&mut e, &[&format!("open {}", in_the_tests_world(name))]);
    without_what_it_lacks(&mut e, name);
    e
}

/// The shipped pipeline `name`, holding the tests' world.
fn in_the_tests_world(name: &str) -> String {
    format!("{name} world={}", mr_testing::tests_world())
}

/// Asks in `e` for nothing of the tests' world that the shipped pipeline `name`, holding it, lacks: no
/// world is chosen for an input, there being none.
fn without_what_it_lacks(e: &mut Editor, name: &str) {
    let lines: Vec<String> = common::shipped_lines(name).into_iter().filter(|l| !l.starts_with("world ")).collect();
    make(e, &lines.iter().map(String::as_str).collect::<Vec<_>>());
}

/// Why a command is refused.
fn refused(e: &mut Editor, line: &str) -> String {
    e.push(Command::parse(line).unwrap());
    let why = e.settle();
    assert_eq!(why.len(), 1, "{line}: {why:?}");
    why.join("")
}

fn open(e: &Editor) -> &Open {
    e.shown().unwrap()
}

const SIZE: [u32; 2] = [64, 40];

/// Until the newest pipeline gave a frame asked for after now and, by what it told of one since
/// ([`Status::settled`]), has nothing more to show: a world may come in pieces, each asked for by the
/// frame that took the one before, so how many frames that is the world and the storage say.
fn settled(e: &mut Editor, size: [u32; 2]) -> std::sync::Arc<[u32]> {
    until(e, size, "compiled", |e| e.compiled() && !open(e).session.outputs().is_empty());
    let n = open(e).session.counts().1;
    until(e, size, "two more frames", |e| open(e).session.counts().1 >= n + 2);
    let told = |e: &Editor| open(e).session.status().map(std::ptr::from_ref);
    let before = told(e);
    until(e, size, "all shown", |e| told(e) != before && open(e).session.status().is_some_and(|s| s.settled));
    open(e).session.outputs()[0].words.clone()
}

fn lines(e: &Editor, item: &str) -> Vec<Line> {
    let (o, g) = (open(e), open(e).doc.graph());
    match g.inputs.iter().find(|i| i.name == item) {
        Some(i) => boundary::input(g, &e.library, &e.outside(o), i),
        None => boundary::output(g, &e.library, &e.outside(o), item),
    }
}

fn row(lines: &[Line], name: &str) -> Row {
    let rows = lines.iter().filter_map(|l| if let Line::Row(r) = l { Some(r) } else { None });
    rows.clone().find(|r| r.name == name).unwrap_or_else(|| panic!("no row {name}: {lines:?}")).clone()
}

/// Whether `lines` say `feature` is left out (among others, maybe).
fn leaves(lines: &[Line], feature: &str) -> bool {
    let of = |t: &str| t.strip_prefix("left out: ").is_some_and(|r| r.split(", ").any(|f| f == feature));
    lines.iter().any(|l| matches!(l, Line::Said(t) if of(t)))
}

fn says(lines: &[Line], text: &str) -> bool {
    lines.iter().any(|l| matches!(l, Line::Said(t) if t == text) || matches!(l, Line::Pick { text: t, .. } if t == text))
}

#[test]
fn fields_are_driven_until_typed() {
    let mut e = editor(&pipeline_fed("spine"));
    let before = settled(&mut e, SIZE);
    assert_eq!(open(&e).session.outputs()[0].extent, Some(SIZE));
    // At first flown and following the view, the other fields typed.
    let by = |e: &Editor, f: &str| row(&lines(e, "view"), f).by.unwrap();
    let of = |e: &Editor| ["x", "y", "z", "tx", "ty", "tz", "w", "h", "fov", "shift"].map(|f| by(e, f));
    assert_eq!(of(&e), [By::Flown, By::Flown, By::Flown, By::Flown, By::Flown, By::Flown, By::View, By::View, By::Typed, By::Typed]);
    assert_eq!((row(&lines(&e, "view"), "w").value, row(&lines(&e, "view"), "fov").value), (64.0, 60.0));
    assert!(row(&lines(&e, "view"), "fov").other.is_none());
    // The pose reaches the pipeline; so does the size, once it rested.
    make(&mut e, &["fly 3 0 2 0.2 0"]);
    let moved = settled(&mut e, SIZE);
    assert_ne!(moved, before);
    let eye = e.pose.unwrap().eye;
    assert_eq!(row(&lines(&e, "view"), "y").value as f32, eye[1] as f32);
    until(&mut e, [80, 30], "the size", |e| open(e).session.outputs()[0].extent == Some([80, 30]));
    until(&mut e, SIZE, "the size", |e| open(e).session.outputs()[0].extent == Some(SIZE));
    assert_eq!(settled(&mut e, SIZE), moved);
    // Switched by the mark to the value typed: it has the one it had, in the pipeline's text.
    e.push(row(&lines(&e, "view"), "y").other.unwrap());
    e.push(row(&lines(&e, "view"), "w").other.unwrap());
    assert!(e.frame().is_empty());
    let spec = |e: &Editor, f: &str| open(e).doc.graph().inputs[0].fields.iter().find(|g| g.0 == f).unwrap().1;
    assert_eq!((spec(&e, "y") as f32, spec(&e, "w")), (eye[1] as f32, 64.0));
    // The editor's: kept beside the pipeline, its source as it was.
    assert!(!open(&e).doc.dirty() && open(&e).doc.around().fields.iter().any(|f| f.1 == "w" && f.2 == 64.0), "{:?}", open(&e).doc.around().fields);
    assert_eq!((by(&e, "y"), by(&e, "w"), by(&e, "h")), (By::Typed, By::Typed, By::View));
    assert_eq!(settled(&mut e, SIZE), moved);
    // It follows no longer; the others do.
    make(&mut e, &["fly 0 0 5 0 0"]);
    until(&mut e, [80, 30], "the height alone", |e| open(e).session.outputs()[0].extent == Some([64, 30]));
    assert_eq!(row(&lines(&e, "view"), "y").value as f32, eye[1] as f32);
    until(&mut e, SIZE, "the size", |e| open(e).session.outputs()[0].extent == Some(SIZE));
    let typed = settled(&mut e, SIZE);
    // A restart shows the same view.
    make(&mut e, &["restart"]);
    assert_eq!(settled(&mut e, SIZE), typed);
    // Typed over, then driven again: as flown all the time.
    make(&mut e, &["lock view y 30.5"]);
    assert_eq!(spec(&e, "y"), 30.5);
    assert_ne!(settled(&mut e, SIZE), typed);
    make(&mut e, &["drive view y", "drive view w"]);
    let compiled = open(&e).session.counts().0;
    let flown = settled(&mut e, SIZE);
    assert_eq!((row(&lines(&e, "view"), "y").value as f32, open(&e).session.counts().0), (e.pose.unwrap().eye[1] as f32, compiled));
    make(&mut e, &["fly 0 0 -5 0 0"]);
    assert_ne!(settled(&mut e, SIZE), flown);
    assert_eq!(settled(&mut e, SIZE), moved);
    // A value typed into a driven row types the field.
    e.push(row(&lines(&e, "view"), "fov").set(Some(45.0)));
    e.push(row(&lines(&e, "view"), "x").set(Some(1.5)));
    assert!(e.frame().is_empty());
    assert_eq!((spec(&e, "fov"), spec(&e, "x"), by(&e, "x")), (45.0, 1.5, By::Typed));
    // Renamed, it keeps who sets it.
    make(&mut e, &["rename-input view eye"]);
    assert_eq!(row(&lines(&e, "eye"), "x").by, Some(By::Typed));
    for no in ["lock eye nothing", "lock nothing x", "drive eye fov", "goes nothing view"] {
        assert!(!refused(&mut e, no).is_empty());
    }
}

/// The plain pipeline showing beside its picture an input of its own, `sky`, of the type of the
/// world's sky: a pipeline of two inputs a world feeds.
fn world_and_sky() -> BuiltPipeline {
    let mut g = pipeline_fed("plain");
    let at = g.inputs.iter().position(|i| i.name == "world").unwrap();
    let mut sky = g.inputs[at].clone();
    (sky.name, sky.ty) = ("sky".into(), "lights".into());
    g.inputs.insert(at + 1, sky);
    show(&mut g, "sky", "sky");
    g
}

/// The plain pipeline, its rays' hits an output `hits` too.
fn with_hits() -> BuiltPipeline {
    let mut g = pipeline_fed("plain");
    show(&mut g, "hits", &spine_ids().2);
    g
}

/// The world feeding each input of `e`'s shown pipeline, by input, sorted.
fn fed(e: &Editor) -> Vec<(String, String)> {
    let o = open(e);
    let mut all: Vec<_> = o.doc.graph().inputs.iter().filter_map(|i| Some((i.name.clone(), o.doc.around().world(&e.library, i)?.name.to_string()))).collect();
    all.sort();
    all
}

/// With several worlds and none chosen, each input a world could feed says so on its world line,
/// which opens the one world chooser, listing for each input exactly the worlds feeding it; a
/// world picked there feeds every input it can, the second saying it is fed by the same world;
/// another picked after replaces it for all; the pipeline runs.
#[test]
fn each_inputs_world_line_picks_the_one_world_for_every_input() {
    let mut e = unchosen(&world_and_sky());
    let tests = mr_testing::tests_world();
    let graph = open(&e).doc.graph().clone();
    let listed = boundary::feeders(&graph, &e.library);
    for input in ["sky", "world"] {
        let ty = &graph.inputs.iter().find(|i| i.name == input).unwrap().ty;
        let feeding: Vec<_> = e.library.feeding(ty).iter().map(|w| w.name).collect();
        let offered: Vec<_> = listed.iter().filter(|(_, fed)| fed.iter().any(|f| f == input)).map(|(w, _)| w.name).collect();
        assert_eq!(offered, feeding, "{input}");
    }
    let other = e.library.worlds.iter().map(|w| w.name).find(|w| *w != tests).expect("several worlds");
    for i in ["world", "sky"] {
        assert!(says(&lines(&e, i), "world: none chosen"), "{i}: {:?}", lines(&e, i));
        let picks: Vec<_> = lines(&e, i).into_iter().filter_map(|l| if let Line::Pick { choice, .. } = l { Some(choice) } else { None }).collect();
        assert_eq!(picks, [Choice::Feeds { input: i.into() }], "{i}");
    }
    let these = |w: [&str; 2]| ["sky", "world"].into_iter().zip(w).map(|(i, w)| (i.to_string(), w.to_string())).collect::<Vec<_>>();
    // Picked on `sky`'s line: both take it (its settings held on the first, `world`).
    e.push(Command::Ask(Ask::pick(Choice::Feeds { input: "sky".into() })));
    e.push(Command::Choose(other.into()));
    assert!(e.frame().is_empty() && e.asked.is_none());
    assert_eq!(open(&e).doc.around().world.as_deref(), Some(other));
    assert_eq!(fed(&e), these([other, other]));
    assert!(says(&lines(&e, "sky"), &format!("world: {other}")) && says(&lines(&e, "sky"), "fed by the same world"), "{:?}", lines(&e, "sky"));
    // Another: it feeds both.
    make(&mut e, &[&format!("world {tests}")]);
    assert_eq!(fed(&e), these([tests, tests]));
    settled(&mut e, SIZE);
}

/// The worlds feeding a pipeline: their list has every world feeding an input of the pipeline with
/// the inputs it feeds; one picked feeds every input it can, replacing the one chosen before; a
/// world that feeds none is refused, naming those that do; the pipeline runs.
#[test]
fn one_world_picked_feeds_every_input_it_can() {
    let mut e = unchosen(&pipeline_fed("spine"));
    let tests = mr_testing::tests_world();
    let listed = boundary::feeders(open(&e).doc.graph(), &e.library);
    let feeding = |i: &str| e.library.feeding(&open(&e).doc.graph().inputs.iter().find(|n| n.name == i).unwrap().ty).len();
    assert_eq!(listed.iter().filter(|(_, fed)| fed.iter().any(|f| f == "world")).count(), feeding("world"));
    let other = listed.iter().map(|(w, _)| w.name).find(|w| *w != tests).expect("several worlds");
    let all = |w: &str| ["world"].map(|i| (i.to_string(), w.to_string())).to_vec();
    make(&mut e, &[&format!("world {tests}"), &format!("world {other}")]);
    assert_eq!(fed(&e), all(other));
    let said = refused(&mut e, "world no_such_world");
    assert!(said.contains("no world `no_such_world`") && said.contains(other), "{said}");
    assert_eq!(fed(&e), all(other));
    make(&mut e, &[&format!("world {tests}")]);
    assert_eq!(fed(&e), all(tests));
    settled(&mut e, SIZE);
}

#[test]
fn one_world_feeds_its_inputs() {
    let mut e = editor(&pipeline_fed("spine"));
    let before = settled(&mut e, SIZE);
    let world = e.library.worlds.iter().find(|w| w.name == mr_testing::tests_world()).unwrap().clone();
    let named = format!("world: {}", world.name);
    // Its settings on the world input.
    let first = lines(&e, "world");
    assert!(says(&first, &named));
    for k in world.settings {
        let r = &row(&first, k.name);
        assert_eq!((r.value, r.decl, r.by), (k.default_value(), Some(*k), None));
        // Drawn as a node's knob is: its range walked by a slider.
        assert_eq!(mr_editor::ui::knobs::Row::of(r).decl.map(|d| d.range), Some(k.range));
        assert!(k.range.is_some() || !k.modes.is_empty(), "{}", k.name);
    }
    // The picker of its worlds.
    let Some(Line::Pick { choice, .. }) = first.first() else { panic!("{first:?}") };
    e.push(Command::Ask(Ask::pick(choice.clone())));
    e.push(Command::Choose(world.name.into()));
    assert!(e.frame().is_empty() && e.asked.is_none());
    let mut all = mr_testing::worlds_chosen(&pipeline_fed("spine"));
    all.sort();
    assert_eq!(fed(&e), all);
    settled(&mut e, SIZE);
    // A setting changed: another world, the whole of it given again; and back.
    let set = format!("setting {} size", world.name);
    make(&mut e, &[&format!("{set} 20")]);
    let small = settled(&mut e, SIZE);
    assert_ne!(small, before);
    assert_eq!(row(&lines(&e, "world"), "size").value, 20.0);
    make(&mut e, &["restart"]);
    assert_eq!(settled(&mut e, SIZE), small);
    make(&mut e, &[&format!("{set} -")]);
    assert_eq!(settled(&mut e, SIZE), before);
    // Its edits go on until paused, by the tick too.
    make(&mut e, &[&format!("setting {} edits 20", world.name), "fly 0 0 8 0 -0.4"]);
    let t = Instant::now();
    let mut seen = vec![];
    while seen.len() < 4 {
        assert!(t.elapsed() < Duration::from_secs(600));
        let w = settled(&mut e, SIZE);
        if seen.last() != Some(&w) {
            seen.push(w);
        }
    }
    e.push(row(&lines(&e, "world"), "paused").set(Some(1.0)));
    assert!(e.frame().is_empty() && e.held);
    let held = settled(&mut e, SIZE);
    for _ in 0..4 {
        assert_eq!(settled(&mut e, SIZE), held);
    }
    assert!(refused(&mut e, &format!("setting {} nothing 1", world.name)).contains("has no setting"));
    assert!(refused(&mut e, "world nothing").contains("no world"));
    assert!(refused(&mut e, "setting nothing size 1").contains("no world"));
}

#[test]
fn inputs_nothing_feeds_or_reads_say_so() {
    let mut e = editor(&pipeline_fed("spine"));
    // Every stored type of the library names its fields: one it has not is what has none.
    make(&mut e, &["add-input nobodys SomeType"]);
    let l = lines(&e, "nobodys");
    assert!(says(&l, "empty value") && says(&l, "not read: dropped when compiled"), "{l:?}");
    assert!(!says(&lines(&e, "view"), "not read: dropped when compiled"));
    // Drawn so; a field it has not is refused by the editor (the values of the fields are its
    // own), saying so.
    make(&mut e, &["input-field view fov 70"]);
    e.push(Command::parse("input-field view nothing 3").unwrap());
    let refused = e.settle();
    assert!(refused.len() == 1 && refused[0].contains("has no field `nothing`"), "{refused:?}");
    let fov = placed(&e, "fov");
    assert_eq!(fov.value, 70.0);
    assert!(fov.refused.is_empty());
}

#[test]
fn features_are_rows_of_outputs() {
    // Its own source: an output is added and saved into it.
    let g = pipeline_fed("plain");
    let file = common::own_source_of(&g);
    let mut e = unchosen_at(file.to_str().unwrap(), Launch::TestThread);
    make(&mut e, &world_lines(&g).iter().map(String::as_str).collect::<Vec<_>>());
    let lit = settled(&mut e, SIZE);
    until(&mut e, SIZE, "the status", |e| open(e).session.status().is_some_and(|s| !s.features.is_empty()));
    let features = open(&e).session.status().unwrap().features.clone();
    // The first it supports that the view requests.
    let on = *features[0].supported.iter().find(|f| !features[0].left_out.iter().any(|l| l == *f)).unwrap();
    // Requested by the view (its knob; as the world uses it where unsaid); off it is another
    // frame, and said in the pipeline, on the view.
    let r = row(&lines(&e, "image"), on);
    assert_eq!((r.value, r.decl.map(|d| d.default_value())), (1.0, Some(1.0)));
    e.push(r.set(Some(0.0)));
    assert!(e.frame().is_empty());
    assert!(!open(&e).doc.dirty() && open(&e).doc.around().fields.iter().any(|f| f.1 == on && f.2 == 0.0), "{:?}", open(&e).doc.around().fields);
    until(&mut e, SIZE, "the other frame", |e| e.compiled() && open(e).session.outputs()[0].words != lit);
    assert_eq!(row(&lines(&e, "image"), on).value, 0.0);
    assert!(leaves(&lines(&e, "image"), on));
    until(&mut e, SIZE, "built", |e| open(e).session.state() != State::Building);
    let State::Runs { left_out } = open(&e).session.state() else { panic!("{:?}", open(&e).session.state()) };
    assert!(left_out.contains(&format!("{on} (image)")), "{left_out:?}");
    // Asked again: the pipeline running refuses it, the one compiled anew gives it.
    e.push(row(&lines(&e, "image"), on).set(Some(1.0)));
    assert!(e.frame().is_empty());
    until(&mut e, SIZE, "the frame lit", |e| e.compiled() && open(e).session.outputs()[0].words == lit);
    // Those nothing on the path gives are listed.
    let g = open(&e).doc.graph().clone();
    // An output is the pipeline's: added to its source, built once saved.
    make(&mut e, &[&format!("add-output seen {}", spine_ids().2), "save"]);
    until(&mut e, SIZE, "the second output", |e| e.compiled() && open(e).session.status().is_some_and(|s| s.features.len() == 2));
    assert_ne!(*open(&e).doc.graph(), g);
    assert!(says(&lines(&e, "seen"), &format!("{on}: does not apply here")), "{:?}", lines(&e, "seen"));
}

/// What the lines of input node `view` say of `feature`: its row as drawn, the reasons of the
/// pipeline not compiling at the row they name.
fn placed(e: &Editor, feature: &str) -> Row {
    let o = open(e);
    let mut rows = lines(e, "view");
    boundary::place(&mut rows, explain::reasons(&e.library, o, &Item::Input("view".into())));
    row(&rows, feature)
}

/// A world chosen that uses what the pipeline lacks: refused at the view's own rows, each the
/// feature asked for as the world uses it; set off there it runs, the view saying what it does
/// without; back at the default it is refused again. The pipeline's source says none of it.
#[test]
fn a_world_using_what_the_pipeline_lacks_is_refused_at_the_view_s_rows() {
    let mut e = Editor::launched(Launch::TestThread);
    make(&mut e, &[&format!("open {}", common::source("plain")), "world glass_shell"]);
    let lacking = ["textures", "transparency"];
    let refused = |e: &Editor| !open(e).session.reasons().is_empty();
    until(&mut e, SIZE, "refused", refused);
    for f in lacking {
        let r = placed(&e, f);
        assert_eq!((r.value, r.decl.map(|d| d.default_value())), (1.0, Some(1.0)), "{f}");
        assert!(r.refused.iter().any(|w| w.contains("does not support")), "{f}: {:?}", open(&e).session.reasons());
    }
    assert!(placed(&e, "lighting").refused.is_empty());
    for f in lacking {
        e.push(placed(&e, f).set(Some(0.0)));
    }
    assert!(e.frame().is_empty());
    settled(&mut e, SIZE);
    assert!(!refused(&e) && !open(&e).doc.dirty(), "{:?}", open(&e).session.reasons());
    for f in lacking {
        let r = placed(&e, f);
        assert_eq!((r.value, r.decl.map(|d| d.default_value()), r.refused.len()), (0.0, Some(1.0), 0), "{f}");
        assert!(says(&lines(&e, "view"), &format!("without {f}, which glass_shell uses")), "{:?}", lines(&e, "view"));
    }
    e.push(placed(&e, "transparency").set(None));
    assert!(e.frame().is_empty());
    until(&mut e, SIZE, "refused again", refused);
    assert!(!placed(&e, "transparency").refused.is_empty() && placed(&e, "textures").refused.is_empty());
}

/// A view's knob of the system itself is a row of an output beside the features, on where unsaid,
/// and one of the view's own lines; set off, on by no word said, and off again it reaches the
/// pipeline running, none compiled for it, and the frame is the same.
#[test]
fn an_output_shows_the_view_s_knobs_of_the_system_and_sets_them_live() {
    const SKIP: &str = mr_core::compile::SKIP_UNCHANGED.name;
    let mut e = editor(&two_views());
    let lit = settled(&mut e, SIZE);
    until(&mut e, SIZE, "the status", |e| open(e).session.status().is_some_and(|s| s.features.len() == 2));
    let r = row(&lines(&e, "lit"), SKIP);
    let sets = Sets::Field { input: "near".into(), field: SKIP.into(), driven: false };
    let k = r.decl.expect("a knob declared");
    assert_eq!((r.value, k.default_value(), k.modes.len(), r.sets.clone()), (1.0, 1.0, 2, sets));
    assert!(!k.doc.is_empty());
    assert_eq!(row(&lines(&e, "near"), SKIP).value, 1.0);
    for (to, shown) in [(Some(0.0), 0.0), (None, 1.0), (Some(0.0), 0.0)] {
        e.push(row(&lines(&e, "lit"), SKIP).set(to));
        assert!(e.frame().is_empty());
        assert_eq!(row(&lines(&e, "lit"), SKIP).value, shown);
        assert_eq!(row(&lines(&e, "flat"), SKIP).value, 1.0, "the other view's own");
        let live = ("near".to_string(), SKIP.to_string(), shown);
        until(&mut e, SIZE, "set live", |e| open(e).session.status().is_some_and(|s| s.knobs_set.contains(&live)));
    }
    assert_eq!(open(&e).session.outputs()[0].words, lit);
}

/// Two views over one world, `near` requesting the lighting and `far` not, each seen through
/// a spine of its own into an output of its own.
fn two_views() -> BuiltPipeline {
    built(|s| {
        let near = s.input("camera data").named("near").field("w", 64).field("h", 40);
        let near = near.field("lighting", 1).field("media", 0);
        let far = s.input("camera data").named("far").field("w", 64).field("h", 40);
        let far = far.field("lighting", 0).field("media", 0);
        let world = s.input("world").named("world");
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        store.changes(world);
        walk.volume(store.volume);
        for (view, mark, output) in [(near, "n", "lit"), (far, "f", "flat")] {
            let cam = s.add(ViewCamera::PinholeCamera).named(&format!("cam_{mark}"));
            let prim = s.add(QueryHits::Primary).named(&format!("prim_{mark}"));
            let shade = s.add(Shading::FaceShade).named(&format!("shade_{mark}"));
            cam.view(view);
            prim.camera(cam.camera);
            prim.query(walk.query);
            prim.view(view);
            shade.hits(prim.hits);
            shade.materials(world);
            shade.sky(world);
            shade.lights(world);
            shade.view(view);
            s.output(shade.colour).named(output);
        }
    })
}

#[test]
fn each_output_shows_the_features_of_its_own_view() {
    let mut e = editor(&two_views());
    until(&mut e, SIZE, "the status", |e| open(e).session.status().is_some_and(|s| s.features.len() == 2));
    let views: Vec<_> = open(&e).session.status().unwrap().features.iter().map(|f| (f.output.clone(), f.views.clone())).collect();
    let named = |o: &str, v: &str| (o.to_string(), vec![v.to_string()]);
    assert_eq!(views, [named("lit", "near"), named("flat", "far")]);
    // Nothing is made twice for a feature: every edge of the pipeline is made once, but those
    // the far view's lighting, not requested, leaves out.
    let made = &open(&e).session.status().unwrap().made_from;
    let edges = open(&e).doc.graph().edges.iter().map(|g| format!("{} -> {}", g.from, g.to));
    let kept: Vec<String> = edges.filter(|g| !["world.value -> shade_f.sky", "world.value -> shade_f.lights", "faintest.faintest -> shade_f.faintest"].contains(&g.as_str())).collect();
    assert_eq!(*made, kept);
    // Each output's row is its own view's knob, its `left out` line its own view's.
    let sets = |input: &str| Sets::Field { input: input.into(), field: "lighting".into(), driven: false };
    let (lit, flat) = (row(&lines(&e, "lit"), "lighting"), row(&lines(&e, "flat"), "lighting"));
    assert_eq!((lit.value, lit.sets.clone()), (1.0, sets("near")));
    assert_eq!((flat.value, flat.sets.clone()), (0.0, sets("far")));
    assert!(!leaves(&lines(&e, "lit"), "lighting"), "{:?}", lines(&e, "lit"));
    assert!(leaves(&lines(&e, "flat"), "lighting"), "{:?}", lines(&e, "flat"));
    // Each view input shows its own knob.
    assert_eq!(row(&lines(&e, "near"), "lighting").value, 1.0);
    assert_eq!(row(&lines(&e, "far"), "lighting").value, 0.0);
    // Setting the far output's row sets the far view's field alone.
    e.push(flat.set(Some(1.0)));
    assert!(e.frame().is_empty());
    let lit = |i: &mr_core::pipeline::InputSpec| i.fields.contains(&("lighting".into(), 1.0));
    assert!(open(&e).doc.graph().inputs.iter().filter(|i| i.ty == "camera data").all(lit), "{}", open(&e).doc.text());
    until(&mut e, SIZE, "compiled anew", |e| e.compiled() && open(e).session.status().is_some_and(|s| s.features.iter().all(|f| !f.left_out.contains(&"lighting"))));
    assert_eq!(row(&lines(&e, "flat"), "lighting").value, 1.0);
    assert!(!leaves(&lines(&e, "flat"), "lighting"), "{:?}", lines(&e, "flat"));
}

/// A window's device as the editor's window opens its own, though no window is drawn by it; why not,
/// where none opens here.
fn window() -> Result<std::sync::Arc<Window>, String> {
    let all = window::configuration();
    let instance = pollster::block_on(all.wgpu_setup.new_instance());
    let state = pollster::block_on(egui_wgpu::RenderState::create(&all, &instance, None, Default::default()));
    state.map(|s| Window::of(s, &Default::default())).map_err(|e| e.to_string())
}

/// A picture a worker process makes on the GPU reaches its tile without words: given in shared
/// memory, drawn by a texture of the window's device. The element pointed at, a pipeline paused, is
/// read of the memory held, no frame asked for; so is the output written once. A field of it
/// brings words from a next frame on, and the picture shown again none.
#[test]
fn a_tiles_picture_is_made_on_the_windows_device() {
    const ON_GPU: &str = "spine cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu";
    if mr_testing::compiled(&pipeline_fed(ON_GPU), &mr_parts::library(), Options::default()).is_none() {
        return eprintln!("SKIPPED: no device opens");
    }
    let window = match window() {
        Ok(w) => w,
        Err(e) => return eprintln!("SKIPPED: {e}"),
    };
    let app = App::new(&[in_the_tests_world(ON_GPU)], None, IN_PROCESS);
    let mut h = common::Hand { app, ctx: egui::Context::default(), time: 0.0, start: Instant::now(), mods: egui::Modifiers::NONE, texts: vec![], clipped: vec![], shapes: vec![], pictures: vec![], size: egui::vec2(1200.0, 800.0), cursor: egui::CursorIcon::Default, file: PathBuf::new(), own: None };
    h.app.editor.window = Some(window.clone());
    without_what_it_lacks(&mut h.app.editor, ON_GPU);
    let given = |h: &common::Hand| open(&h.app.editor).session.given();
    let until = |h: &mut common::Hand, what: &str, done: &dyn Fn(&common::Hand) -> bool| {
        while !done(h) {
            let log: Vec<&str> = h.app.editor.log.iter().map(|l| l.text.as_str()).collect();
            assert!(h.start.elapsed() < Duration::from_secs(200), "{what}: {}: {log:?}", open(&h.app.editor).session.state());
            h.frame(vec![]);
        }
    };
    // Until a frame begun after the tile was drawn as it is now to be shown: one frame of the window
    // draws it so, the next tells the session what that asks for and takes what was given till
    // then; the frame under way there may have been begun before, the one after it was not.
    let as_drawn = |h: &mut common::Hand, what: &str| {
        (0..2).for_each(|_| h.frame(vec![]));
        let n = open(&h.app.editor).session.counts().1;
        until(h, what, &|h| open(&h.app.editor).session.counts().1 >= n + 2);
    };
    // The one picture drawn, if it is of the window's device.
    let there = |h: &common::Hand| h.pictures.iter().find(|p| matches!(p.0, egui::TextureId::User(_))).map(|p| p.1);
    until(&mut h, "a frame", &|h| !given(h).is_empty());
    let (name, ty) = (given(&h)[0].name.clone(), given(&h)[0].ty.clone());
    if !window.shows(&ty) {
        return eprintln!("SKIPPED: the window's device opens no shared memory");
    }
    until(&mut h, "shared memory", &|h| given(h)[0].shared.is_some() || given(h)[0].instead.is_some());
    if let Some(why) = &given(&h)[0].instead {
        assert!(!why.contains("on the host"), "made on the GPU: {why}");
        return eprintln!("SKIPPED: not shared here: {why}");
    }
    until(&mut h, "its picture", &|h| there(h).is_some());
    assert!(given(&h)[0].words.is_empty());

    // Paused: pointed at, written, all of the memory held.
    make(&mut h.app.editor, &["pause"]);
    until(&mut h, "idle", &|h| !open(&h.app.editor).session.busy());
    (0..5).for_each(|_| h.frame(vec![]));
    let frames = open(&h.app.editor).session.counts();
    let expected = mr_testing::opened(given(&h)[0].shared.as_ref().unwrap()).unwrap().words();
    let place = there(&h).unwrap();
    h.at(place.center());
    until(&mut h, "the element pointed at", &|h| h.pictures.iter().any(|p| matches!(p.0, egui::TextureId::Managed(_))));
    h.frame(vec![]);
    let [w, height] = given(&h)[0].extent.unwrap();
    let head = h.texts.iter().filter_map(|t| t.0.split_once(", ")).find_map(|(x, y)| Some([x.parse::<u32>().ok()?, y.parse::<u32>().ok()?]));
    let [x, y] = head.expect("the element's place is said");
    assert!(x < w && y < height);
    let first = f32::from_bits(expected[3 * (y * w + x) as usize]);
    assert!(h.texts.iter().any(|t| t.0 == format!("{first}") || t.0 == format!("{first:e}")), "{first} at {x}, {y}: {:?}", h.texts);
    let file = mr_testing::Scratch::new("written-once").file("words");
    make(&mut h.app.editor, &[&format!("goes-also {name} file {}", file.display()), &format!("write-one {name}")]);
    assert_eq!(mr_parts::sink::words_of(&fs::read(&file).unwrap()), expected);
    assert!(given(&h)[0].words.is_empty());
    assert_eq!(open(&h.app.editor).session.counts(), frames, "no frame was asked for");
    // A frame made while it is pointed at has words; those made once it is not, until the window
    // has drawn it by a field, have none: whichever the driver was at, they were asked for before.
    let given_anew = |h: &mut common::Hand| {
        let n = open(&h.app.editor).session.counts().1;
        make(&mut h.app.editor, &["place 4 0 2 0.3 0"]);
        while open(&h.app.editor).session.counts().1 == n {
            assert!(h.start.elapsed() < Duration::from_secs(200), "a frame though paused: {}", open(&h.app.editor).session.state());
            h.app.editor.frame();
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    given_anew(&mut h);
    assert!(given(&h)[0].shared.is_none() && !given(&h)[0].words.is_empty());
    h.at(egui::pos2(0.0, 0.0));
    make(&mut h.app.editor, &[&format!("show-as {name} by x")]);
    (0..3).for_each(|_| given_anew(&mut h));
    assert!(given(&h)[0].shared.is_some() && given(&h)[0].words.is_empty());

    // By a field of it: words, and of the picture none again.
    make(&mut h.app.editor, &["run"]);
    as_drawn(&mut h, "frames by the field");
    assert!(given(&h)[0].shared.is_none() && !given(&h)[0].words.is_empty());
    until(&mut h, "the field", &|h| there(h).is_none() && h.seen("max: 99th percentile").is_some());
    make(&mut h.app.editor, &[&format!("show-as {name} image")]);
    as_drawn(&mut h, "frames of the picture");
    assert!(given(&h)[0].shared.is_some() && given(&h)[0].words.is_empty());
    until(&mut h, "its picture again", &|h| there(h).is_some());
    let log = &h.app.editor.log;
    assert!(log.iter().all(|l| !l.text.contains("comes as words")), "{:?}", log.iter().map(|l| &l.text).collect::<Vec<_>>());
}

#[cfg(unix)]
#[test]
fn an_output_is_written_once_off_the_ui_thread() {
    let mut e = editor(&with_hits());
    settled(&mut e, SIZE);
    let pipe = common::pipe::Pipe::new("hits");
    let held = pipe.path();
    make(&mut e, &[&format!("goes hits file {}", held.display()), "pause"]);
    until(&mut e, SIZE, "idle", |e| !open(e).session.busy());
    let hits = open(&e).session.outputs().iter().find(|o| o.name == "hits").unwrap().words.clone();
    e.push(Command::parse("write-one hits").unwrap());
    // Frames go on while nobody reads the file.
    let during: Vec<String> = (0..20).flat_map(|_| e.frame()).collect();
    let words = e.files.words();
    // Read before any assertion: one that fails with the write held ends only as the pipe gives up.
    let bytes = pipe.read();
    assert!(during.is_empty(), "{during:?}");
    assert_eq!(words, ["writing hits"]);
    assert_eq!(mr_parts::sink::words_of(&bytes), *hits);
    assert!(e.settle().is_empty());
    assert!(says(&lines(&e, "hits"), &format!("wrote {}", held.display())));
    // One that cannot be written is refused once it failed.
    make(&mut e, &[&format!("goes hits file {}/x", held.display())]);
    let why = refused(&mut e, "write-one hits");
    assert!(why.contains("output `hits`"), "{why}");
}

#[test]
fn outputs_go_where_they_are_told() {
    let dir = mr_testing::Scratch::new("outputs");
    let (ppm, words) = (dir.join("image.ppm"), dir.join("hits"));
    let mut e = editor(&with_hits());
    settled(&mut e, SIZE);
    assert!(says(&lines(&e, "image"), "to view") && says(&lines(&e, "hits"), "to view"));
    assert!(refused(&mut e, "goes seen view").contains("no output node or observed edge"));
    assert!(refused(&mut e, "write-one image").contains("goes to no file"));
    // By the picker, the path typed in it.
    let typed = format!("file {}", ppm.display());
    make(&mut e, &[&format!("ask goes image filter {typed}")]);
    let Some((_, Ask { asked: Asked::Pick(choice), filter, .. })) = e.asked.clone() else { panic!() };
    let groups = choose::filtered(&choose::groups(&e.offer(&filter), &choice), &filter);
    assert_eq!(groups.iter().flat_map(|g| &g.entries).map(|e| e.key.as_str()).collect::<Vec<_>>(), [typed.as_str()]);
    make(&mut e, &[&format!("choose {typed}"), &format!("goes hits file {}", words.display())]);
    assert!(says(&lines(&e, "image"), &format!("to view and {typed}")) && says(&lines(&e, "image"), "nothing written yet"));
    settled(&mut e, SIZE);
    assert!(!ppm.exists());
    // Once.
    make(&mut e, &["write-one image", "write-one hits"]);
    let shown = mr_parts::show(&open(&e).session.outputs()[0], Some(SIZE)).unwrap();
    let saved = |image: &Image| {
        image.save_ppm(&dir.join("again.ppm")).unwrap();
        fs::read(dir.join("again.ppm")).unwrap()
    };
    assert_eq!(fs::read(&ppm).unwrap(), saved(&shown));
    let hits = open(&e).session.outputs().iter().find(|o| o.name == "hits").unwrap().words.clone();
    assert_eq!(mr_parts::sink::words_of(&fs::read(&words).unwrap()), *hits);
    assert!(says(&lines(&e, "image"), &format!("wrote {}", ppm.display())));
    fs::remove_file(&ppm).unwrap();
    settled(&mut e, SIZE);
    assert!(!ppm.exists());
    // Every frame, while ticked.
    e.push(row(&lines(&e, "image"), "write").set(Some(1.0)));
    e.frame();
    until(&mut e, SIZE, "a file", |_| ppm.exists());
    make(&mut e, &["fly 4 0 2 0.3 0"]);
    settled(&mut e, SIZE);
    make(&mut e, &["pause"]);
    until(&mut e, SIZE, "idle", |e| !open(e).session.busy());
    assert_eq!(fs::read(&ppm).unwrap(), saved(&mr_parts::show(&open(&e).session.outputs()[0], Some(SIZE)).unwrap()));
    make(&mut e, &["run", "write image off"]);
    settled(&mut e, SIZE);
    fs::remove_file(&ppm).unwrap();
    settled(&mut e, SIZE);
    assert!(!ppm.exists());
    // The hits read by nobody long enough: the pipeline computes them no more.
    until(&mut e, SIZE, "narrowed", |e| open(e).session.status().is_some_and(|s| s.asking.computes.is_some()));
    // What cannot be written is said, once.
    make(&mut e, &[&format!("goes hits file {}/hits/x", words.display()), "write hits on"]);
    settled(&mut e, SIZE);
    settled(&mut e, SIZE);
    assert_eq!(e.log.iter().filter(|l| l.text.starts_with("output hits: not written")).count(), 1);
    // An output renamed goes where it went.
    make(&mut e, &["rename-output image picture"]);
    assert!(says(&lines(&e, "picture"), &format!("to view and {typed}")));
}

/// One output goes to several places: shown and written to two files, each said and kept in the
/// form its pipeline is kept in; one taken out, the others stay, and shown again where it was not
/// its file stays. The last taken out, it goes nowhere.
#[test]
fn an_output_goes_to_several_places() {
    let dir = mr_testing::Scratch::new("several-places");
    let (ppm, words) = (dir.join("image.ppm"), dir.join("image words"));
    let mut e = editor(&pipeline_fed("spine"));
    settled(&mut e, SIZE);
    make(&mut e, &[&format!("goes-also image file {}", ppm.display()), &format!("goes-also image file {}", words.display())]);
    let all = format!("to view and file {} and file {}", ppm.display(), words.display());
    assert!(says(&lines(&e, "image"), &all), "{:?}", lines(&e, "image"));
    settled(&mut e, SIZE);
    make(&mut e, &["write-one image"]);
    assert!(ppm.exists());
    assert_eq!(mr_parts::sink::words_of(&fs::read(&words).unwrap()), *open(&e).session.outputs()[0].words);
    let wrote = format!("wrote {}; wrote {}", ppm.display(), words.display());
    assert!(says(&lines(&e, "image"), &wrote), "{:?}", lines(&e, "image"));
    for f in [&ppm, &words] {
        fs::remove_file(f).unwrap();
    }
    make(&mut e, &["write image on"]);
    until(&mut e, SIZE, "both files", |_| ppm.exists() && words.exists());
    make(&mut e, &["write image off"]);
    // Kept, and read back.
    let mut again = Around::default();
    for line in open(&e).doc.around().lines() {
        let Command::Around(_, c) = Command::parse(&line).unwrap() else { panic!("{line}") };
        again.take(&c);
    }
    assert_eq!(&again, open(&e).doc.around());
    // By the picker: what it goes to is marked, and picked is taken out or put in.
    make(&mut e, &["ask goes image", "choose view"]);
    let files = format!("to file {} and file {}", ppm.display(), words.display());
    assert!(says(&lines(&e, "image"), &files), "{:?}", lines(&e, "image"));
    let from = open(&e).doc.graph().outputs[0].1.to_string();
    make(&mut e, &["dismiss", &format!("show-port {from}")]);
    assert!(says(&lines(&e, "image"), &format!("{files} and view")), "{:?}", lines(&e, "image"));
    make(&mut e, &[&format!("goes-not image file {}", ppm.display()), &format!("goes-not image file {}", words.display())]);
    assert!(says(&lines(&e, "image"), "to view"));
    make(&mut e, &["goes-not image view"]);
    assert!(says(&lines(&e, "image"), "to nowhere"));
    make(&mut e, &["goes-also image view"]);
    assert!(says(&lines(&e, "image"), "to view"));
}

/// What a thread and a worker process report alike (what a build or a compile took, and from where, is as it happened;
/// so is what the last frame ran, of a status told after some frame: the one after a swap runs
/// everything; and how many values each source gave, each pipeline going at a pace of its own:
/// which ones gave is compared).
fn alike(s: &Status) -> Status {
    let (ran, runs_of_calls) = (vec![], 0);
    let asking = mr_core::Asking { compiles: vec![], ..s.asking.clone() };
    let arrived = s.arrived.iter().map(|(source, _)| (source.clone(), 0)).collect();
    Status { asking, arrived, builds: vec![], waits: 0, relayed: 0, dropped: 0, ran, runs_of_calls, settled: true, holds_all: true, ..s.clone() }
}

/// A storage a knob remakes is filled again from the world through the session, as at the first
/// frame: for each knob the spine's storage declares, each value other than its default, the
/// image after the knob is set live equals the image of the pipeline made with the value, and
/// setting it back gives the image before; so too while the world is held, on the test
/// harness's thread; the shipped pipeline in a worker process gives the frame of the thread.
#[test]
fn a_storage_remade_by_a_knob_is_filled_again_from_the_world() {
    let g = pipeline_fed("spine");
    let store = mr_testing::storage(&pipeline_fed("plain")).clone();
    assert!(g.instances.iter().any(|n| (&n.id, &n.node) == (&store.id, &store.node)), "the shipped pipeline's storage");
    let knobs = mr_parts::library().node(&store.node).expect("the storage's node").knobs;
    let mut cases = vec![];
    for k in &knobs {
        for value in mr_testing::other_values(k) {
            let mut fresh = g.clone();
            fresh.instances.iter_mut().find(|n| n.id == store.id).unwrap().knobs.push((k.name.into(), value));
            cases.push((k.name, k.default_value(), value, settled(&mut editor(&fresh), SIZE)));
        }
    }
    assert!(!cases.is_empty(), "{} declares no knob", store.node);
    let tried = |e: &mut Editor, before: &std::sync::Arc<[u32]>, how: &str| {
        for (knob, default, value, expected) in &cases {
            make(e, &[&format!("knob {} {knob} {value}", store.id)]);
            assert!(settled(e, SIZE) == *expected, "{how}: knob `{knob}` at {value}");
            make(e, &[&format!("knob {} {knob} {default}", store.id)]);
            assert!(settled(e, SIZE) == *before, "{how}: knob `{knob}` back at {default}");
        }
    };
    let mut e = editor(&g);
    let here = settled(&mut e, SIZE);
    tried(&mut e, &here, "by thread");
    e.push(row(&lines(&e, mr_testing::world(&g)), "paused").set(Some(1.0)));
    assert!(e.frame().is_empty() && e.held);
    tried(&mut e, &here, "the world held");
    // The shipped pipeline's code run in a worker process gives the same frame, and opened with
    // settings the frame of the pipeline they give, not the pipeline's own.
    assert!(settled(&mut shipped_by("spine", IN_PROCESS), SIZE) == here, "in a process");
    let set = "spine cam=orthographic_camera";
    let there = settled(&mut shipped_by(set, IN_PROCESS), SIZE);
    assert!(there == settled(&mut shipped_by(set, Launch::TestThread), SIZE), "{set} in a process");
    assert!(there != here, "{set} shows what the spine does");
}

#[test]
fn options_compile_anew_and_a_worker_process_runs_alike() {
    let mut e = editor(&mr_testing::pipeline("spine"));
    let first = settled(&mut e, SIZE);
    let done = |e: &mut Editor| {
        settled(e, SIZE);
        // Its outputs narrowed to those asked for as well: that comes after so many runs.
        let made = |s: &Status| s.building.is_empty() && s.made && s.asking.computes == s.asking.asked;
        until(e, SIZE, "built", |e| open(e).session.status().is_some_and(made));
        let n = open(e).session.counts().1;
        until(e, SIZE, "more frames", |e| open(e).session.counts().1 > n + 2);
    };
    // Every option is a row with its doc, its default the core's.
    let run = boundary::page(&Outside::of(&Around::default()));
    for (words, k) in Options::KNOBS.iter().map(|o| (o.words, &o.knob)) {
        assert!(!words.contains('_'), "{words}");
        let r = row(&run, words);
        assert_eq!((Some(r.value), r.decl), (Options::default().get(k.name), Some(*k)));
        assert!(matches!(r.sets, Sets::Option(n) if n == k.name));
    }
    done(&mut e);
    let before = open(&e).session.counts().0;
    let edges = open(&e).session.status().unwrap().edges.clone();
    make(&mut e, &["option fuse 0"]);
    assert_eq!(open(&e).session.counts().0, before + 1);
    done(&mut e);
    assert_ne!(open(&e).session.status().unwrap().edges, edges);
    assert_eq!(open(&e).session.outputs()[0].words, first);
    assert!(refused(&mut e, "option fuse 2").contains("off"));
    assert!(refused(&mut e, "option nothing 1").contains("no option"));
    make(&mut e, &["option fuse -"]);
    done(&mut e);
    let thread = alike(open(&e).session.status().unwrap());
    // The shipped pipeline's code in a worker process, handed its pipeline: the same frames, the
    // same report.
    let mut t = shipped_by("spine", IN_PROCESS);
    done(&mut t);
    assert_eq!(open(&t).session.outputs()[0].words, first);
    assert_eq!(alike(open(&t).session.status().unwrap()), thread);
}

/// The world of known pictures, among those the editor offers for pictures.
fn textured(e: &Editor) -> &'static str {
    let one = mr_testing::pictured_by_side();
    assert!(e.library.feeding("pictures").iter().any(|w| w.name == one), "{one}");
    one
}

/// Blocks seen by primary rays over the dda, shaded per face with pictures; every input fed by
/// the world of known pictures.
fn pictured() -> Editor {
    pictured_beside(false)
}

/// [`pictured`]; `hits`: the rays' hits an output of that name too.
fn pictured_beside(hits: bool) -> Editor {
    let g = built(|s| {
        let mut view = s.input("camera data").named("view").field("w", 64).field("h", 40);
        view = view.field("x", 2).field("y", 1.5).field("z", -4);
        view = view.field("tx", 2).field("ty", 0.5).field("tz", 0.5);
        view = view.field("lighting", 1).field("textures", 1);
        let cells = s.input("world").named("cells");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        let prim = s.add(QueryHits::Primary).named("prim");
        let shade = s.add(Shading::FaceShade).named("shade");
        cam.view(view);
        store.changes(cells);
        walk.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        prim.view(view);
        shade.hits(prim.hits);
        shade.materials(cells);
        shade.sky(cells);
        shade.lights(cells);
        shade.view(view);
        shade.pictures(cells);
        s.output(shade.colour).named("image");
        if hits {
            s.output(prim.hits).named("hits");
        }
    });
    let mut e = unchosen(&g);
    let world = textured(&e);
    make(&mut e, &[&format!("world {world}")]);
    e
}

#[test]
fn textures_are_a_feature_of_outputs_fed_by_the_textured_world() {
    let mut e = pictured();
    // The world is listed for the pictures, its knobs shown.
    let feeders = boundary::feeders(open(&e).doc.graph(), &e.library);
    let inputs: Vec<String> = feeders.iter().find(|(w, _)| w.name == textured(&e)).map(|(_, i)| i.clone()).unwrap_or_default();
    assert!(inputs.iter().any(|i| i == "cells"), "{inputs:?}");
    // One of its inputs holds its settings, the others say they are fed by the same world.
    let rows = |i: &String| lines(&e, i).into_iter().filter_map(|l| if let Line::Row(r) = l { Some(r) } else { None }).collect::<Vec<_>>();
    let held: Vec<Vec<Row>> = inputs.iter().map(rows).filter(|r| r.iter().any(|r| r.name == "size")).collect();
    assert_eq!(held.len(), 1, "{inputs:?}");
    assert_eq!(held[0].iter().take(3).map(|r| (r.name.as_str(), r.value)).collect::<Vec<_>>(), [("size", 3.0), ("edits", 0.0), ("seed", 0.0)]);
    let lit = settled(&mut e, SIZE);
    until(&mut e, SIZE, "the status", |e| open(e).session.status().is_some_and(|s| !s.features.is_empty()));
    // Requested by the view: its knob, as the world uses it where unsaid.
    let r = row(&lines(&e, "image"), "textures");
    assert_eq!((r.value, r.decl.map(|d| d.default_value())), (1.0, Some(1.0)));
    // Off: rebuilt, another frame, the view's knob said so.
    e.push(r.set(Some(0.0)));
    assert!(e.frame().is_empty());
    assert!(!open(&e).doc.dirty() && open(&e).doc.around().fields.iter().any(|f| f.1 == "textures" && f.2 == 0.0), "{:?}", open(&e).doc.around().fields);
    until(&mut e, SIZE, "the other frame", |e| e.compiled() && open(e).session.outputs()[0].words != lit);
    assert_eq!(row(&lines(&e, "image"), "textures").value, 0.0);
    assert!(leaves(&lines(&e, "image"), "textures"), "{:?}", lines(&e, "image"));
    // Asked again: the pipeline running refuses it, the one compiled anew gives it.
    e.push(row(&lines(&e, "image"), "textures").set(Some(1.0)));
    assert!(e.frame().is_empty());
    until(&mut e, SIZE, "the textured frame", |e| e.compiled() && open(e).session.outputs()[0].words == lit);
}

#[test]
fn a_pipeline_fed_no_pictures_says_textures_are_not_supported() {
    let mut e = editor(&pipeline_fed("spine"));
    settled(&mut e, SIZE);
    until(&mut e, SIZE, "the status", |e| open(e).session.status().is_some_and(|s| !s.features.is_empty()));
    let l = lines(&e, "image");
    assert!(says(&l, "textures: not supported here"), "{l:?}");
}

/// Whether feature `feature` of the view runs switched on (`None`: it is not stated switchable).
fn switched(e: &Editor, feature: &str) -> Option<bool> {
    let s = open(e).session.status()?.switching.as_ref()?;
    s.set.iter().position(|m| m.input == "view" && m.feature == feature).map(|k| s.present[k])
}

/// The words last given of output `name`.
fn words(e: &Editor, name: &str) -> std::sync::Arc<[u32]> {
    open(e).session.outputs().iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}")).words.clone()
}

/// A feature one output uses and another does not is switched off in what runs while the one using
/// it is not shown, and on again once it is: no pipeline started, the value shown the same, the
/// user's choice and its row as they were, the row saying what runs. Set off by the user it stays
/// off, shown or not; a pipeline of one output states none.
#[test]
fn a_feature_no_value_shown_uses_is_switched_off() {
    let mut e = pictured_beside(true);
    settled(&mut e, SIZE);
    until(&mut e, SIZE, "the features stated, on", |e| switched(e, "textures") == Some(true));
    let (lit, hit) = (words(&e, "image"), words(&e, "hits"));
    let started = open(&e).session.counts().0;
    let fields = open(&e).doc.around().fields.clone();
    let graph = open(&e).doc.graph().clone();
    let off = "textures: off while no view shown uses it";
    assert!(!says(&lines(&e, "image"), off));
    make(&mut e, &["goes image nowhere"]);
    until(&mut e, SIZE, "switched off", |e| switched(e, "textures") == Some(false));
    until(&mut e, SIZE, "said", |e| says(&lines(e, "image"), off));
    let n = open(&e).session.counts().1;
    until(&mut e, SIZE, "two more frames", |e| open(e).session.counts().1 >= n + 2);
    assert_eq!(words(&e, "hits"), hit, "the value shown is the same");
    assert_eq!(row(&lines(&e, "image"), "textures").value, 1.0);
    assert!(!leaves(&lines(&e, "image"), "textures"), "{:?}", lines(&e, "image"));
    assert_eq!((&open(&e).doc.around().fields, open(&e).doc.graph()), (&fields, &graph));
    // The switch has its code built beside the frames going on.
    until(&mut e, SIZE, "the switched form built", |e| matches!(open(e).session.state(), State::Runs { .. }));
    let State::Runs { left_out } = open(&e).session.state() else { panic!("{:?}", open(&e).session.state()) };
    assert!(!left_out.iter().any(|l| l.starts_with("textures")), "{left_out:?}");
    // Shown again: on, the picture as it was.
    make(&mut e, &["goes image view"]);
    until(&mut e, SIZE, "switched on", |e| switched(e, "textures") == Some(true));
    until(&mut e, SIZE, "the picture", |e| words(e, "image") == lit);
    assert!(!says(&lines(&e, "image"), off));
    assert_eq!(open(&e).session.counts().0, started, "{:?}", e.log.iter().map(|l| &l.text).collect::<Vec<_>>());
    let told: Vec<_> = e.log.iter().map(|l| &l.text).filter(|t| t.contains("is made without") && t.contains("`textures`")).collect();
    assert!(told.is_empty(), "the user requests it: {told:?}");
    // The user's own 0 stays, hidden and shown.
    make(&mut e, &["input-field view textures 0"]);
    until(&mut e, SIZE, "the other frame", |e| e.compiled() && words(e, "image") != lit);
    let bare = words(&e, "image");
    for to in ["nowhere", "view"] {
        make(&mut e, &[&format!("goes image {to}")]);
        settled(&mut e, SIZE);
        assert_eq!(row(&lines(&e, "image"), "textures").value, 0.0);
        assert!(leaves(&lines(&e, "image"), "textures") && !says(&lines(&e, "image"), off), "{:?}", lines(&e, "image"));
    }
    assert_eq!(words(&e, "image"), bare);
    let mut one = pictured();
    settled(&mut one, SIZE);
    until(&mut one, SIZE, "the status", |e| open(e).session.status().is_some_and(|s| !s.features.is_empty()));
    assert_eq!(open(&one).session.status().unwrap().switching, None);
}

/// Whether the frame last given has output `name`.
fn gives(e: &Editor, name: &str) -> bool {
    open(e).session.outputs().iter().any(|o| o.name == name)
}

/// Until the pipeline shown runs with `hits` observed or not, its image as `like` says of it.
fn until_seen(e: &mut Editor, what: &str, hits: bool, like: impl Fn(&[u32]) -> bool) {
    until(e, SIZE, what, |e| {
        let observed = open(e).session.observed().iter().any(|o| o.0 == "hits");
        e.compiled() && observed == hits && gives(e, "image") && (!hits || gives(e, "hits")) && like(&words(e, "image"))
    });
}

/// What stands around a pipeline is undone and made again as its edits are, on their one history:
/// a field typed and an edge observed, one after the other and after the pipeline was started
/// anew, on a thread and in a worker process, the frames following. Where a value's pane is and
/// that times are measured are no step, and stay over one.
#[test]
fn what_stands_around_a_pipeline_is_undone() {
    let (_, _, hits, _) = spine_ids();
    let g = pipeline_fed("plain");
    let to = g.edges.iter().find(|x| x.from.to_string() == hits).unwrap().to.to_string();
    for launch in [Launch::TestThread, IN_PROCESS] {
        let mut e = shipped_by("spine", launch);
        let first = settled(&mut e, SIZE);
        let (world, shown) = (open(&e).doc.around().clone(), open(&e).doc.graph().clone());
        make(&mut e, &["input-field view fov 30"]);
        until_seen(&mut e, "the field", false, |w| w != &first[..]);
        let near = settled(&mut e, SIZE);
        make(&mut e, &[&format!("observe {hits} {to} hits")]);
        until_seen(&mut e, "the edge", true, |w| w == &near[..]);
        let all = open(&e).doc.around().clone();
        make(&mut e, &["undo"]);
        until_seen(&mut e, "the edge undone", false, |w| w == &near[..]);
        make(&mut e, &["undo"]);
        assert_eq!((open(&e).doc.around(), open(&e).doc.graph()), (&world, &shown));
        until_seen(&mut e, "the field undone", false, |w| w == &first[..]);
        make(&mut e, &["redo", "redo"]);
        assert_eq!(open(&e).doc.around(), &all);
        until_seen(&mut e, "both again", true, |w| w == &near[..]);
        // Started anew, it runs with both, and each is undone as before.
        make(&mut e, &["restart", "view-pane hits left", "option time_functions 1"]);
        until_seen(&mut e, "both, started anew", true, |w| w == &near[..]);
        make(&mut e, &["undo", "undo"]);
        until_seen(&mut e, "both undone", false, |w| w == &first[..]);
        let around = open(&e).doc.around();
        assert_eq!((&around.fields, around.observed.len()), (&world.fields, 0));
        assert!(around.apart("hits").is_some() && around.options.time_functions, "{around:?}");
        // A driven field typed is driven again, and typed again.
        make(&mut e, &["lock view y 30.5"]);
        until_seen(&mut e, "a driven field typed", false, |w| w != &first[..]);
        let by = |e: &Editor| row(&lines(e, "view"), "y").by;
        assert_eq!(by(&e), Some(By::Typed));
        make(&mut e, &["undo"]);
        until_seen(&mut e, "driven again", false, |w| w == &first[..]);
        assert_eq!(by(&e), Some(By::Flown));
        make(&mut e, &["redo"]);
        assert_eq!(by(&e), Some(By::Typed));
        make(&mut e, &["undo"]);
        // Shown by one command, an edge is observed and in the view by one step.
        let before = open(&e).doc.around().clone();
        make(&mut e, &[&format!("show-edge {hits} {to}")]);
        assert_ne!(open(&e).doc.around(), &before);
        make(&mut e, &["undo"]);
        assert_eq!(open(&e).doc.around(), &before);
    }
}

/// On one history with the edits of the source: undone in the order made, also those made of the
/// shipped pipeline its source is the user's own copy of; an edge observed at a node renamed
/// since is observed again once that is undone. Its source saved and built anew runs with the
/// field and the edge as before, and both are undone after it.
#[test]
fn what_stands_around_a_pipeline_is_undone_among_the_edits_of_its_source() {
    let (prim, _, hits, _) = spine_ids();
    let to = pipeline_fed("plain").edges.iter().find(|x| x.from.to_string() == hits).unwrap().to.to_string();
    let mut e = shipped_by("spine", IN_PROCESS);
    let pipelines = mr_testing::Scratch::new("undone-around");
    e.pipelines = pipelines.to_path_buf();
    let first = settled(&mut e, SIZE);
    let state = |e: &Editor| (open(e).doc.text(), open(e).doc.around().clone(), open(e).doc.graph().clone());
    let mut states = vec![state(&e)];
    let renamed = hits.replaced(&prim, "rays");
    for line in ["input-field view fov 30", &format!("observe {hits} {to} hits"), &format!("rename-instance {prim} rays"), "input-field view fov 40", "rename-output image picture", &format!("observe {renamed} {to} seen")] {
        make(&mut e, &[line]);
        assert_ne!(state(&e), states[states.len() - 1], "{line}");
        states.push(state(&e));
    }
    assert!(open(&e).doc.shipped().is_none() && open(&e).doc.dirty(), "the user's own copy");
    for want in states.iter().rev().skip(1) {
        make(&mut e, &["undo"]);
        assert!(state(&e) == *want, "{:?}\nnot\n{:?}", state(&e).1, want.1);
    }
    for want in &states[1..] {
        make(&mut e, &["redo"]);
        assert!(state(&e) == *want, "{:?}\nnot\n{:?}", state(&e).1, want.1);
    }
    // Back to where the field and the edge alone are set, then an edit saved: built anew.
    make(&mut e, &["undo", "undo", "undo", "undo"]);
    until_seen(&mut e, "the field and the edge", true, |w| w != &first[..]);
    let near = settled(&mut e, SIZE);
    // (It states the lighting its world asks for: the edge is all its own pipeline lacks.)
    let saved = open(&e).doc.text().replaced(".field(\"h\", 200)", ".field(\"h\", 200).field(\"lighting\", 1)");
    assert_ne!(saved, open(&e).doc.text());
    e.push(Command::Code(Which::Shown, Typing::Text(saved.clone())));
    let started = open(&e).session.counts().0;
    make(&mut e, &["save"]);
    until(&mut e, SIZE, "the build", |e| open(e).session.runs() == Some(saved.as_str()));
    until_seen(&mut e, "both, built anew", true, |w| w == &near[..]);
    settled(&mut e, SIZE);
    assert_eq!(open(&e).session.counts().0, started + 1, "one pipeline, of the edge from its start");
    // The typing goes back in the text alone, the pipeline being of another build.
    make(&mut e, &["undo", "undo"]);
    until_seen(&mut e, "the edge undone", false, |w| w == &near[..]);
    make(&mut e, &["undo"]);
    until_seen(&mut e, "the field undone", false, |w| w == &first[..]);
}

/// A switch that waited for its compile starts state over as a frame begins, and names the input
/// filling it: the editor gives that whole in the next. The light rays alone walk a storage of
/// their own, so the lighting switched off leaves it out, and on again it is empty until the
/// world is given; a knob set just before (one its rays through the centres show nothing of) has
/// every pipeline of the switch compiled again.
#[test]
fn a_switch_that_waited_for_its_compile_is_given_the_world_again() {
    let g = built(|s| {
        let view = s.input("camera data").named("view").field("w", 64).field("h", 40).field("lighting", 1).field("media", 0);
        let world = s.input("world").named("world");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        cam.view(view);
        let query = |store: &str, walk: &str| {
            let (store, walk) = (s.add(ChangesVolume::DenseGrid).named(store), s.add(VolumeQuery::Dda).named(walk));
            store.changes(world);
            walk.volume(store.volume);
            walk.query
        };
        let (seen, lit) = (query("store", "walk"), query("shadowing", "between"));
        let prim = s.add(QueryHits::JitteredRays).named("prim").knob("grid", 1);
        prim.camera(cam.camera);
        prim.query(seen);
        prim.view(view);
        let share = s.add(LightShares::LightRays).named("share");
        share.hits(prim.hits);
        share.camera(cam.camera);
        share.lights(world);
        share.query(lit);
        share.view(view);
        let shade = s.add(LitShading::LitShade).named("shade");
        shade.hits(prim.hits);
        let surface = s.add(SurfaceColours::MaterialColour).named("surface");
        surface.materials(world).view(view);
        let direct = s.add(DirectLights::LightsSummed).named("direct");
        direct.lights(world).light_textures(world).share(share.share).view(view);
        let side = s.add(SideLights::SkySide).named("side");
        side.sky(world).lights(world).view(view);
        shade.surface(surface.surface).sky(world).direct(direct.direct).side(side.side);
        shade.camera(cam.camera);
        shade.query(lit);
        shade.view(view);
        s.output(shade.colour).named("image");
        s.output(prim.hits).named("hits");
    });
    let mut e = editor(&g);
    settled(&mut e, SIZE);
    until(&mut e, SIZE, "lighting stated, on", |e| switched(e, "lighting") == Some(true));
    let lit = words(&e, "image");
    let started = open(&e).session.counts().0;
    for seed in 2..5 {
        make(&mut e, &["goes image nowhere"]);
        until(&mut e, SIZE, "switched off", |e| switched(e, "lighting") == Some(false));
        make(&mut e, &[&format!("knob prim seed {seed}")]);
        make(&mut e, &["goes image view"]);
        until(&mut e, SIZE, "switched on", |e| switched(e, "lighting") == Some(true));
        // The value kept from before is shown until the first of the switched pipeline, which may
        // be without the world; the second frame after it was asked for with the world given.
        until(&mut e, SIZE, "its image given", Editor::compiled);
        let n = open(&e).session.counts().1;
        until(&mut e, SIZE, "two more frames", |e| open(e).session.counts().1 >= n + 2);
        assert!(words(&e, "image") == lit, "the shadows are the world's");
    }
    assert_eq!(open(&e).session.counts().0, started, "one pipeline throughout");
}
