//! The editor without a window: every edit on every shipped pipeline made, on a pipeline's source
//! made and refused, undone and made again; a session through edits, knobs, failures and a restart; the
//! script's text form; the UI drawn by a context of no surface, a tile flown by its keys; where
//! reasons land, knobs typed beside a node instance's line; pipelines built from nothing by the
//! menus' commands, pickers, nodes changed, copying;
//! panes moved, by commands and by the pointer; what is kept, drafts, the table of keys.
use mr_testing::Scratch;
use mr_testing::{unfed, edge_between, pipeline_fed, rays, shown};
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

use mr_core::{
    BuiltPipeline, Need, CompiledPipeline, pipeline::{EdgeSpec, End, Settings},
};
use mr_editor::{command::Ask, editor::Editor};
use mr_editor::session::Launch;
use mr_editor::{
    App,
    boundary::Around,
    choose::{self, Choice, Offer},
    command::{Asked, Command, Which},
    describe::{self, Described},
    gesture::{self, Loose},
    doc::{Content, Document, EdgeId, Edit, Item, Made, Timing},
    docks::{Docks, Group, Place, Side},
    editor::{Asking, Running},
    prefs::{self, Kept, Scales, Was},
    said::Kind,
    script::{self, Script, Step},
    session::{Drive, Leaving, Session, State},
    ui::{keys, panes::Pane},
};
use mr_parts::{flown::Pose, parts::{Shading, Tone}};

#[path = "../../mr-parts/tests/sources/about_the_eye.rs"]
mod about_the_eye;
use crate::common;
use common::*;
#[cfg(unix)]
use common::pipe::Pipe;

mr_core::roles! { in { colour, size } out { cells } }

mr_core::parts! { Planted { Planted = "planted", Cells = "cells" } }


/// [`mr_editor::doc::apply`], of a pipeline defining nothing of its own.
fn apply(content: &Content, edit: &Edit) -> Result<Content, String> {
    mr_editor::doc::apply(content, edit, &mr_parts::library())
}

fn end(instance: &str, port: &str) -> End {
    End { instance: instance.into(), port: port.into() }
}

fn id(e: &EdgeSpec) -> EdgeId {
    EdgeId { from: e.from.clone(), to: e.to.clone() }
}

/// Edits of every kind on `g`, each possible on it alone, and with what it needs before it.
fn edits(g: &BuiltPipeline) -> Vec<Vec<Edit>> {
    let s = str::to_string;
    let (instance, edge) = (&g.instances[0], &g.edges[0]);
    let (n, e) = (instance.id.clone(), id(edge));
    let plain = id(g.edges.iter().find(|e| e.timing == Default::default()).unwrap());
    let (i, o) = (g.inputs[0].name.clone(), g.outputs[0].0.clone());
    let gate = Edit::AddGate { edge: e.clone() };
    let unit = Edit::AddUnit { name: s("kk"), devices: vec![s("a"), s("b")] };
    vec![
        vec![Edit::AddInstance { id: s("nn"), node: s("tone_curve") }],
        vec![Edit::RemoveInstance { id: n.clone() }],
        vec![Edit::RenameInstance { id: n.clone(), to: s("nn") }],
        vec![Edit::DuplicateInstance { id: n.clone(), to: s("nn") }],
        vec![Edit::SetNode { id: n.clone(), node: s("tone_curve") }],
        vec![Edit::SetUnit { id: n.clone(), unit: Some(s("kk")) }, Edit::SetUnit { id: n.clone(), unit: None }],
        vec![Edit::SetApi { id: n.clone(), api: Some(s("aa")) }, Edit::SetApi { id: n.clone(), api: None }],
        vec![Edit::SetDevices { id: n.clone(), on: vec![s("a"), s("b")] }, Edit::SetDevices { id: n.clone(), on: vec![] }],
        vec![
            Edit::SetKnob { id: n.clone(), knob: s("kn"), value: Some(0.1) },
            Edit::SetKnob { id: n.clone(), knob: s("kn"), value: Some(f64::INFINITY) },
            Edit::SetKnob { id: n.clone(), knob: s("kn"), value: None },
        ],
        vec![Edit::Bind(EdgeId { from: end(&n, "colour"), to: end(&n, "view") })],
        vec![Edit::Unbind(e.clone())],
        vec![Edit::Rebind { edge: e.clone(), to: EdgeId { from: end(&n, "colour"), to: e.to.clone() } }],
        [Timing::Late, Timing::Async, Timing::Iterated, Timing::InFrame]
            .map(|timing| Edit::SetTiming { edge: plain.clone(), timing })
            .to_vec(),
        [Some(true), Some(false), None].map(|fuse| Edit::SetFusion { edge: plain.clone(), fuse }).to_vec(),
        vec![
            Edit::SetTiming { edge: plain.clone(), timing: Timing::Async },
            Edit::SetEdgeKnob { edge: plain.clone(), knob: s("waiting"), value: Some(3.0) },
            Edit::SetTiming { edge: plain, timing: Timing::Late },
        ],
        vec![gate.clone(), Edit::RemoveGate { edge: e.clone(), gate: 0 }],
        vec![gate, Edit::SetGateKnob { edge: e.clone(), gate: 0, knob: s("latency"), value: Some(20.0) }],
        vec![Edit::Observe { edge: e.clone(), name: Some(s("seen")) }, Edit::Observe { edge: e, name: None }],
        vec![unit.clone(), Edit::SetUnit { id: n.clone(), unit: Some(s("kk")) }, Edit::RenameUnit { name: s("kk"), to: s("ll") }],
        vec![unit.clone(), Edit::SetUnitDevices { name: s("kk"), devices: vec![s("c")] }],
        vec![unit, Edit::RemoveUnit { name: s("kk") }],
        vec![Edit::AddInput { name: s("ii"), ty: s("SomeType") }],
        vec![Edit::RemoveInput { name: i.clone() }],
        vec![Edit::RenameInput { name: i.clone(), to: s("ii") }],
        vec![Edit::SetInputType { name: i.clone(), ty: s("Arc<Vec<Some>>") }],
        vec![Edit::SetField { name: i.clone(), field: s("ff"), value: Some(-2.5) }, Edit::SetField { name: i, field: s("ff"), value: None }],
        vec![Edit::AddOutput { name: s("oo"), from: end(&n, "colour") }],
        vec![Edit::RenameOutput { name: o.clone(), to: s("oo") }],
        vec![Edit::RemoveOutput { name: o.clone() }],
        vec![Edit::SetOutputFrom { name: o, from: end(&n, "colour") }],
        vec![Edit::Insert(Box::new(mr_testing::built(|s| {
            let kk = s.unit(&["a"]).named("kk");
            let ii = s.input("T").named("ii");
            let nn = s.add(Tone::EdgeOutline).named("nn").within(kk);
            nn.colour(ii.late());
            s.output(nn.colour).named("oo");
        })))],
        vec![Edit::Describe(s("What it is.\n\nAnd more."))],
        vec![Edit::Several(vec![Edit::AddInstance { id: s("nn"), node: s("edge_outline") }, Edit::Bind(EdgeId { from: end("nn", "colour"), to: end(&n, "view") })])],
    ]
}

/// Every edit on every shipped pipeline, applied as the editor applies it: each changes it.
#[test]
fn every_edit_changes_every_shipped_pipeline() {
    for name in shipped() {
        let content = Content { header: String::new(), graph: pipeline_fed(name.to_str().unwrap()) };
        for group in edits(&content.graph) {
            let mut c = content.clone();
            for e in &group {
                let to = apply(&c, e).unwrap_or_else(|why| panic!("{}: {e:?}: {why}", name.display()));
                assert_ne!(to, c, "{}: {e:?} changed nothing", name.display());
                c = to;
            }
        }
    }
}

/// On a pipeline's source, every edit is made in the pipeline shown, as [`apply`] makes it,
/// and in the source, or refused changing neither; undone and made again, both are exactly as
/// they were.
#[test]
fn every_edit_is_exact_and_undone() {
    let g = mr_testing::built(|s| {
        let k = s.unit(&["a"]).named("k");
        let i = s.input("T").named("i");
        let a = s.add(Tone::EdgeOutline).named("a").within(k);
        let b = s.add(Tone::EdgeOutline).named("b");
        a.colour(i);
        b.colour(a.colour);
        s.output(b.colour).named("o");
    });
    let mut doc = made(&g);
    let start = (doc.text(), doc.content().clone());
    let (mut taken, mut refused) = (0, vec![]);
    for group in edits(&g) {
        let mut states = vec![start.clone()];
        for e in &group {
            let before = doc.content().clone();
            if let Err(why) = doc.edit(e) {
                assert_eq!(&(doc.text(), doc.content().clone()), states.last().unwrap(), "{e:?} refused: {why}");
                refused.push(format!("{e:?}: {why}"));
                break;
            }
            taken += 1;
            assert_eq!(Ok(doc.content()), apply(&before, e).as_ref(), "{e:?}: the pipeline is apply's");
            let now = (doc.text(), doc.content().clone());
            assert_ne!(Some(&now), states.last(), "{e:?} changed nothing");
            states.push(now);
        }
        let now = |doc: &Document| (doc.text(), doc.content().clone());
        for t in states.iter().rev().skip(1) {
            assert!(doc.undo());
            assert_eq!(&now(&doc), t, "{group:?}");
        }
        for t in &states[1..] {
            assert!(doc.redo());
            assert_eq!(&now(&doc), t, "{group:?}");
        }
        for _ in &states[1..] {
            doc.undo();
        }
        assert_eq!(now(&doc), start);
    }
    eprintln!("{taken} edits made, refused: {refused:#?}");
    assert!(taken > refused.len(), "{refused:#?}");
}

/// The bound of an asynchronous edge is its timing's: given another, the source says it no more.
#[test]
fn an_edge_no_longer_asynchronous_says_no_bound() {
    let g = |mark: fn(mr_core::pipeline::Edge)| mr_testing::built(|s| {
        let (a, b) = (s.add(Tone::EdgeOutline).named("a"), s.add(Tone::EdgeOutline).named("b"));
        mark(b.instance().read(In::colour, a.colour));
        s.output(b.colour).named("o");
    });
    let mut doc = made(&g(|e| _ = e.asynchronous().knob("waiting", 3)));
    let edge = id(&doc.graph().edges[0]);
    for (timing, mark) in [(Timing::Late, (|e| _ = e.late()) as fn(mr_core::pipeline::Edge)), (Timing::InFrame, |_| {})] {
        doc.edit(&Edit::SetTiming { edge: edge.clone(), timing }).unwrap();
        assert_eq!(doc.text(), made(&g(mark)).text());
    }
}

/// What an edit says, and nothing else.
#[test]
fn edits_drop_and_rename_only_what_they_say() {
    // The pipeline whose node instance `a` is named so; without it where it has no name.
    let stated = |a: Option<&str>| mr_testing::built(|s| {
        let k = s.unit(&["a"]).named("k");
        let i = s.input("T").named("i");
        let a = a.map(|name| s.add(Tone::EdgeOutline).named(name).within(k).knob("x", 1.0));
        let b = s.add(Tone::EdgeOutline).named("b");
        if let Some(a) = a {
            a.colour(i);
            b.colour(a.colour.late());
        }
        s.output(b.colour).named("o");
        if let Some(a) = a {
            s.output(a.colour).named("p");
        }
    });
    let content = Content { header: "# A pipeline.\n".into(), graph: stated(Some("a")) };
    let after = |e: Edit| apply(&content, &e).map(|c| c.graph.to_string());
    let s = str::to_string;
    assert_eq!(content.description(), "A pipeline.");
    // The output showing it stays, showing nothing.
    let mut without = stated(None);
    without.outputs.push((s("p"), end("a", "colour")));
    assert_eq!(apply(&content, &Edit::RemoveInstance { id: s("a") }).unwrap().graph, without);
    assert_eq!(after(Edit::RenameInstance { id: s("a"), to: s("n") }).unwrap(), stated(Some("n")).to_string());
    // Refused: nothing to make it on, a taken name.
    let edge = EdgeId { from: end("a", "colour"), to: end("b", "colour") };
    for refused in [
        Edit::RemoveInstance { id: s("z") },
        Edit::RenameInstance { id: s("a"), to: s("b") },
        Edit::RenameInstance { id: s("a"), to: s("i") },
        Edit::AddInput { name: s("a"), ty: s("T") },
        Edit::SetFusion { edge: edge.clone(), fuse: Some(true) },
        Edit::SetEdgeKnob { edge: edge.clone(), knob: s("waiting"), value: Some(3.0) },
        Edit::Bind(edge.clone()),
        Edit::RemoveGate { edge, gate: 0 },
        Edit::Several(vec![Edit::RemoveInstance { id: s("a") }, Edit::RemoveInstance { id: s("a") }]),
    ] {
        assert!(after(refused.clone()).is_err(), "{refused:?}");
    }
}

/// A frame asked for after now was given.
fn another(s: &mut Session, drive: &Drive) {
    s.tick(drive, &mut vec![]);
    let n = s.counts().1;
    until(s, drive, "two more frames", |s| s.counts().1 >= n + 2);
}

fn edited(g: &BuiltPipeline, e: &str) -> BuiltPipeline {
    let Command::Edit(_, e) = Command::parse(e).unwrap() else { panic!("{e} is no edit") };
    apply(&Content { header: String::new(), graph: g.clone() }, &e).unwrap().graph
}

#[test]
fn a_session_follows_its_pipeline() {
    let drive = Drive { launch: Launch::TestThread, ..Drive::default() };
    // The rays into the open have a knob, and the picture shows it.
    let g = pipeline_fed("spine view.occlusion=1");
    let (prim, _, camera_edge, hits) = spine_ids();
    let mut s = Session::start("spine", &g, &chosen(&g), &drive, Leaving::default());
    s.shown_at([64, 40]);
    assert_eq!(s.state(), State::Compiling { runs: false });
    until(&mut s, &drive, "a frame", |s| !s.outputs().is_empty());
    assert_eq!(s.outputs()[0].extent, Some([64, 40]));
    assert!(matches!(s.state(), State::Runs { .. } | State::Building));
    another(&mut s, &drive);

    // A knob set live: no new pipeline, another frame.
    let before = s.outputs()[0].words.clone();
    let near = edited(&g, "knob openness reach 1");
    s.follow(&near, &drive);
    until(&mut s, &drive, "the knob's frame", |s| s.outputs()[0].words != before);
    assert_eq!(s.counts().0, 1);
    // Taken out of the text, it has its default again.
    s.follow(&g, &drive);
    until(&mut s, &drive, "the default's frame", |s| s.outputs()[0].words == before);
    assert_eq!(s.counts().0, 1);

    // An edit that does not compile: the old pipeline goes on, the reasons are kept.
    let broken = edited(&g, &format!("unbind {camera_edge}"));
    s.follow(&broken, &drive);
    assert_eq!(s.state(), State::Compiling { runs: true });
    until(&mut s, &drive, "the reasons", |s| !s.reasons().is_empty());
    assert_eq!(s.state(), State::NotAsShown(s.reasons().len()));
    assert!(s.reasons().iter().any(|r| r.at.contains(&prim)), "{:?}", s.reasons());
    another(&mut s, &drive);
    assert_eq!((s.counts().0, &s.outputs()[0].words), (2, &before));
    // A knob then compiles anew, what runs being another pipeline's.
    let broken = edited(&broken, "knob openness reach 5");
    s.follow(&broken, &drive);
    assert_eq!((s.counts().0, s.state()), (3, State::Compiling { runs: true }));

    // One that compiles.
    let more = edited(&g, &format!("add-output hits {hits}"));
    s.follow(&more, &drive);
    until(&mut s, &drive, "the second output", |s| s.outputs().len() == 2);
    assert!(s.reasons().is_empty());
    assert!(matches!(s.state(), State::Runs { .. } | State::Building));

    // Resized once it rested.
    s.shown_at([32, 20]);
    assert_eq!(s.size(), Some([64, 40]));
    until(&mut s, &drive, "the new size", |s| s.outputs()[0].extent == Some([32, 20]));

    // Paused, no more frames come.
    let paused = Drive { paused: true, ..drive };
    until(&mut s, &paused, "idle", |s| !s.busy());
    let n = s.counts().1;
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(50) {
        s.tick(&paused, &mut vec![]);
    }
    assert_eq!(s.counts().1, n);
}

#[test]
fn an_output_not_shown_keeps_its_last_value() {
    let drive = Drive { launch: Launch::TestThread, ..Drive::default() };
    let (prim, ..) = spine_ids();
    let mut g = pipeline_fed("plain prim=jittered_rays");
    mr_testing::show(&mut g, "hits", &format!("{prim}.hits"));
    let mut s = Session::start("two", &g, &chosen(&g), &drive, Leaving::default());
    s.shown_at([64, 40]);
    let value = |s: &Session, name: &str| s.outputs().iter().find(|o| o.name == name).map(|o| o.words.clone());
    until(&mut s, &drive, "both outputs", |s| value(s, "image").is_some() && value(s, "hits").is_some());
    another(&mut s, &drive);
    // One shown: the other is not read back, its last value kept.
    s.show(Some(vec!["image".into()]));
    another(&mut s, &drive);
    let (image, hits) = (value(&s, "image").unwrap(), value(&s, "hits").unwrap());
    s.follow(&edited(&g, &format!("knob {prim} grid 1")), &drive);
    until(&mut s, &drive, "the knob's frame", |s| value(s, "image").unwrap() != image);
    another(&mut s, &drive);
    assert_eq!(value(&s, "hits").unwrap(), hits, "an output not shown is read back");
    // Shown again: its newest value.
    s.show(Some(vec!["image".into(), "hits".into()]));
    until(&mut s, &drive, "the shown output's newest value", |s| value(s, "hits").unwrap() != hits);
    let newest = value(&s, "hits").unwrap();
    // Hidden again: still there, with that value.
    s.show(Some(vec!["image".into()]));
    another(&mut s, &drive);
    assert_eq!(value(&s, "hits"), Some(newest));
    assert_eq!(s.counts().0, 1, "showing compiles nothing");
}

/// A session's chain of post effects runs on its frames' outputs, given the whole view: an
/// effect refining the spine's colours and reading the frame's number, which no node of the spine
/// reads (so the pipeline's view does not hold it), is not refused; its output stands under the
/// name of the output it refined, changing the pixels shown and again the next frame, and the
/// bare output is beside it, as the pipeline gives it.
#[test]
fn the_chain_refines_the_shown_output_reading_the_frame_number() {
    let lib = mr_testing::numbered::library();
    let g = pipeline_fed("spine");
    let shown = &g.outputs[0].0;
    let ty = mr_editor::chain::offered(&mr_editor::chain::carriers(&lib), &g, &lib).first().unwrap().1.clone();
    let numbers = mr_parts::view_numbers();
    let numbered = |p: &mr_core::Port| numbers.iter().any(|f| f.ty == p.ty && p.reads.iter().any(|r| r.0 == f.part));
    let reference = |c: &mr_core::Node| mr_core::meta::meaning(&lib, c) == Some(mr_core::Meaning::Reference);
    let effect = mr_editor::chain::carriers(&lib).into_iter().find(|(n, t)| {
        let c = lib.node(n).unwrap();
        *t == ty && !reference(&c) && c.inputs.iter().any(numbered)
    });
    let (effect, _) = effect.expect("a post effect reading the frame's number");
    // As compiled: an input of a type of members stands there as its members.
    let traced = mr_core::members::as_compiled(&g, &lib).unwrap_or_else(|_| panic!("the spine compiles"));
    for i in &traced.pipeline.inputs {
        let (element, port) = traced.input_held(&i.name).unwrap();
        let held = numbers.iter().filter(|f| f.ty == port.ty).any(|f| element.parts.iter().any(|p| p == f.part));
        assert!(!held, "the spine reads the frame's number at `{}`: the test shows nothing", i.name);
    }
    let chain = mr_editor::chain::Chain { effects: vec![mr_editor::chain::Effect::new(effect, &[])], ..Default::default() };
    let drive = Drive { chain: &chain, launch: Launch::TestThread, ..Drive::default() };
    let mut s = Session::with_library("chained", &g, lib.clone(), &chosen(&g), &drive, Leaving::default());
    s.shown_at([64, 40]);
    let bare = format!("{shown} bare");
    let value = |s: &Session, name: &str| s.outputs().iter().find(|o| o.name == name).map(|o| o.words.clone());
    let said = until(&mut s, &drive, "the chain's output", |s| value(s, &bare).is_some());
    let refused: Vec<_> = said.iter().map(|w| w.text.clone()).filter(|w| w.contains("the chain of post effects")).collect();
    assert!(refused.is_empty(), "{effect}: {refused:?}");
    let (first, first_bare) = (value(&s, shown).unwrap(), value(&s, &bare).unwrap());
    assert_eq!(first.len(), first_bare.len());
    assert_ne!(first, first_bare, "{effect} changes no pixel shown");
    another(&mut s, &drive);
    assert_ne!(value(&s, shown).unwrap(), first, "{effect}: the next frame's number changes nothing");
    assert_eq!(value(&s, &bare).unwrap(), first_bare, "the pipeline's own output changed");
}

/// A post effect refining a `ty` that blends it with its own last output.
fn with_a_history(lib: &mr_core::Library, ty: &String) -> &'static str {
    let history = |n: &str, t: &String| {
        let c = lib.node(n).unwrap();
        let out = &c.outputs[0];
        let numbered = mr_parts::view_numbers().iter().any(|f| c.inputs.iter().any(|p| p.ty == f.ty && p.reads.iter().any(|r| r.0 == f.part)));
        // Of the type that blends with its own last output: another effect taking a second field
        // (last colours moved to this frame's pixels) need not show a history of its own.
        let blends = mr_core::meta::type_of(lib, &c).is_some_and(|(n, _)| n == "colour_history");
        t == ty && blends && !numbered && c.inputs.iter().any(|i| i.ty == out.ty && i.name != out.carries[0])
    };
    mr_editor::chain::carriers(lib).into_iter().find(|(n, t)| !n.ends_with("_reference") && history(n, t)).expect("a post effect holding a history").0
}

/// A camera set (`place`) is given with no motion, one flown with what led there: a history-holding
/// post effect's frame after the first is the present picture, as the first is, and a flight leaves
/// the history.
#[test]
fn setting_the_camera_restarts_the_chains_histories() {
    let lib = mr_parts::library();
    let g = pipeline_fed("spine");
    let ty = mr_editor::chain::offered(&mr_editor::chain::carriers(&lib), &g, &lib).first().unwrap().1.clone();
    let effect = with_a_history(&lib, &ty);
    let chain = mr_editor::chain::Chain { effects: vec![mr_editor::chain::Effect::new(effect, &[])], ..Default::default() };
    let level = mr_editor::boundary::pose(&g, &lib).unwrap();
    let drive = Drive { pose: Some(&level), chain: &chain, held: true, launch: Launch::TestThread, ..Drive::default() };
    // Started paused: the frame looked at is the first made, however late the look.
    let paused = Drive { paused: true, ..drive };
    let mut s = Session::start("chained", &g, &chosen(&g), &paused, Leaving::default());
    s.shown_at([64, 40]);
    let shown = &g.outputs[0].0;
    let bare = format!("{shown} bare");
    let value = |s: &Session, name: &str| s.outputs().iter().find(|o| o.name == name).map(|o| o.words.clone());
    until(&mut s, &paused, "the first frame, at rest", |s| value(s, shown).is_some() && !s.busy());
    assert_eq!(s.counts().1, 1, "paused, more than the first frame");
    assert!(value(&s, shown) == value(&s, &bare), "{effect}: the first frame is not the present picture");
    // Flown elsewhere, the last picture is blended with this one.
    let turned = Pose { yaw: level.yaw + 0.3, ..level };
    let first = value(&s, &bare);
    let flown = Drive { pose: Some(&turned), ..drive };
    until(&mut s, &flown, "a frame flown to", |s| value(s, &bare) != first);
    // Paused, the frame under way lands and no other is asked; then the jump alone asks the one
    // frame, and it is as a first one.
    let drive = Drive { paused: true, ..flown };
    until(&mut s, &drive, "the paused session at rest", |s| !s.busy());
    assert!(value(&s, shown) != value(&s, &bare), "{effect}: no history used");
    let n = s.counts().1;
    let set = Pose { yaw: turned.yaw + 0.3, ..turned };
    s.jump(Some(&set));
    let drive = Drive { pose: Some(&set), ..drive };
    until(&mut s, &drive, "the frame after the jump", |s| s.counts().1 > n);
    assert!(value(&s, shown) == value(&s, &bare), "{effect}: the history stayed after a jump");
    until(&mut s, &drive, "the paused session at rest again", |s| !s.busy());
    assert_eq!(s.counts().1, n + 1, "paused, frames still come");
}

/// A feature switched restarts the chain's histories in the frame it takes effect: the pictures
/// shown from then on are the present ones, nothing of the lighting switched off left in them.
#[test]
fn switching_a_feature_restarts_the_chains_histories() {
    let lib = mr_parts::library();
    let mut g = pipeline_fed("spine");
    let view = g.inputs.iter_mut().find(|i| i.name == "view").unwrap();
    view.fields.push((format!("{}lighting", mr_core::compile::SWITCHABLE), 1.0));
    let ty = mr_editor::chain::offered(&mr_editor::chain::carriers(&lib), &g, &lib).first().unwrap().1.clone();
    let effect = with_a_history(&lib, &ty);
    let chain = mr_editor::chain::Chain { effects: vec![mr_editor::chain::Effect::new(effect, &[])], ..Default::default() };
    let drive = Drive { chain: &chain, held: true, launch: Launch::TestThread, ..Drive::default() };
    let mut s = Session::start("chained", &g, &chosen(&g), &drive, Leaving::default());
    s.shown_at([64, 40]);
    let shown = &g.outputs[0].0;
    let value = |s: &Session, name: &str| s.outputs().iter().find(|o| o.name == name).map(|o| o.words.clone());
    let bare = format!("{shown} bare");
    until(&mut s, &drive, "the chain's output", |s| value(s, &bare).is_some());
    another(&mut s, &drive);
    for lighting in [0, 1] {
        let before = value(&s, &bare).unwrap();
        let mut g = g.clone();
        let view = g.inputs.iter_mut().find(|i| i.name == "view").unwrap();
        view.fields.iter_mut().filter(|f| f.0 == "lighting").for_each(|f| f.1 = f64::from(lighting));
        s.follow(&g, &drive);
        until(&mut s, &drive, "the lighting switched", |s| value(s, &bare).is_some_and(|b| b != before));
        assert!(value(&s, shown) == value(&s, &bare), "{effect}: lighting {lighting}, the last picture is left in the history");
    }
}

/// The outputs of a session, each with its words, once the world it holds rests.
fn at_rest(s: &mut Session, drive: &Drive) -> BTreeMap<String, Vec<u32>> {
    another(s, drive);
    s.outputs().iter().map(|o| (o.name.clone(), o.words.to_vec())).collect()
}

/// The spine, its edges carrying the world observed where `seen`, its lighting as said, in the
/// switchable set.
fn lit_spine(lighting: f64, seen: bool) -> BuiltPipeline {
    let mut g = pipeline_fed("spine");
    mr_testing::set_field(&mut g, "view", "lighting", Some(lighting));
    mr_testing::set_field(&mut g, "view", &format!("{}lighting", mr_core::compile::SWITCHABLE), Some(1.0));
    let world = mr_testing::world(&g).to_string();
    let of_world = g.edges.iter_mut().filter(|e| e.from.instance == world).take(usize::from(seen));
    of_world.for_each(|e| e.observe = Some("seen".into()));
    g
}

/// A member of the world the pipeline begins to hold while the session runs, as an edge begins to
/// be observed or a feature is switched on, is fed as in a session begun so: every output ends
/// the same.
#[test]
fn a_member_first_held_while_a_session_runs_is_fed() {
    let drive = Drive { held: true, launch: Launch::TestThread, ..Drive::default() };
    let begun = |g: &BuiltPipeline| {
        let mut s = Session::start("spine", g, &chosen(g), &drive, Leaving::default());
        s.shown_at([64, 40]);
        until(&mut s, &drive, "a frame", |s| !s.outputs().is_empty());
        s
    };
    let dark = lit_spine(0.0, false);
    for (what, later) in [("observed", lit_spine(0.0, true)), ("switched", lit_spine(1.0, false))] {
        let want = at_rest(&mut begun(&later), &drive);
        let mut s = begun(&dark);
        let before = at_rest(&mut s, &drive);
        assert_ne!(before, want, "{what}: it shows nothing");
        s.follow(&later, &drive);
        until(&mut s, &drive, what, |s| s.outputs().len() != before.len() || s.outputs().iter().any(|o| before[&o.name] != *o.words));
        let got = at_rest(&mut s, &drive);
        assert_eq!(got.keys().collect::<Vec<_>>(), want.keys().collect::<Vec<_>>(), "{what}");
        let differ: Vec<&String> = got.keys().filter(|k| got[*k] != want[*k]).collect();
        assert!(differ.is_empty(), "{what}: {differ:?} differ from a session begun so");
    }
}

/// Paused, a session shows what its view comes to want as it moves: the frame made for the view
/// moved says it, and what the world, held, gives for it is shown with no more asked for. The
/// frames go at the session's pace, and end with what was wanted.
#[test]
fn a_paused_session_shows_what_a_moving_view_comes_to_want() {
    let lib = about_the_eye::library();
    let mut g = mr_testing::built_in(&lib, about_the_eye::build);
    ["lighting", "media"].iter().for_each(|f| mr_testing::set_field(&mut g, "view", f, Some(0.0)));

    let at = |x: f64| Pose { eye: [x, 0.0, 0.0], yaw: 0.0, pitch: 0.0 };
    let (near, far) = (at(0.0), at(8.0));
    fn paused(pose: &Pose) -> Drive<'_> {
        Drive { pose: Some(pose), held: true, paused: true, cap: Some(20.0), launch: Launch::TestThread, ..Drive::default() }
    }
    let around = Around { world: Some("test_world".into()), ..chosen(&g) };
    let mut s = Session::with_library("looks", &g, lib, &around, &paused(&near), Leaving::default());
    s.shown_at([64, 40]);
    let shows = |s: &Session| s.outputs().first().map(|o| o.words.to_vec());
    // Within a deadline of its own: what never comes is what this test is to find.
    let comes = |s: &mut Session, pose: &Pose, what: &str| {
        let (began, x, mut say) = (Instant::now(), pose.eye[0] as u32, vec![]);
        while !shows(s).is_some_and(|w| w[0] == x && w[1] > 0) {
            assert!(began.elapsed() < Duration::from_secs(60), "{what}: {:?}, {} frames, {:?}, {say:?}", shows(s), s.counts().1, s.state());
            s.tick(&paused(pose), &mut say);
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    comes(&mut s, &near, "the first view");
    // The view moves: a frame of it is asked for, as where a reader could not open the last.
    s.tick(&paused(&far), &mut vec![]);
    s.again();
    let (before, began) = (s.counts().1, Instant::now());
    comes(&mut s, &far, "the view moved");
    let rest = |s: &mut Session| {
        std::thread::sleep(Duration::from_millis(300));
        s.tick(&paused(&far), &mut vec![]);
        s.counts().1
    };
    let mut frames = rest(&mut s);
    while { let now = rest(&mut s); std::mem::replace(&mut frames, now) != now } {}
    // At twenty a second, whatever is on its way meanwhile.
    assert!((frames - before) as f64 <= 3.0 + 20.0 * began.elapsed().as_secs_f64(), "{} frames in {:?}", frames - before, began.elapsed());
}

/// The plain pipeline with its picture gone into a history `trail`, shown as `image`, the picture
/// itself as `present`.
fn trailing_spine() -> BuiltPipeline {
    let mut g = pipeline_fed("plain prim=jittered_rays");
    let picture = g.outputs[0].1.clone();
    let mut trail = mr_testing::instance_of("trail", "temporal_accumulate");
    trail.knobs.push(("weight".into(), 0.01));
    g.instances.push(trail);
    let mut last = mr_testing::link("trail.colour", "trail.last");
    last.timing = mr_core::pipeline::Timing::Late;
    g.edges.extend([mr_testing::link(&picture.to_string(), "trail.colour"), mr_testing::link("view", "trail.view"), last]);
    g.outputs = vec![("image".into(), end("trail", "colour")), ("present".into(), picture)];
    g
}

/// A chain of one effect of `node` refining `image`.
fn chain_of(node: &str, knobs: &[(&str, f64)]) -> mr_editor::chain::Chain {
    mr_editor::chain::Chain { effects: vec![mr_editor::chain::Effect::new(node, knobs)], refines: Some("image".into()), ..Default::default() }
}

/// An effect added to what runs keeps the pipeline: no other is started, so the world is not fed
/// again, and the renderer's own history goes on; so it does when the effect goes, its bare value
/// shown no more. A jump starts over every history of the view, the renderer's own as the chain's, an
/// effect's knob nothing else.
#[test]
fn an_effect_added_keeps_what_the_renderer_holds() {
    let g = trailing_spine();
    let value = |s: &Session, name: &str| s.outputs().iter().find(|o| o.name == name).map(|o| o.words.clone());
    let none = mr_editor::chain::Chain::default();
    let paused = Drive { chain: &none, held: true, paused: true, launch: Launch::TestThread, ..Drive::default() };
    let mut s = Session::start("trailing", &g, &chosen(&g), &paused, Leaving::default());
    s.shown_at([64, 40]);
    until(&mut s, &paused, "the first frame, at rest", |s| value(s, "image").is_some() && !s.busy());
    assert!(value(&s, "image") == value(&s, "present"), "the first frame is not the present picture");
    let (prim, ..) = spine_ids();
    let near = edited(&g, &format!("knob {prim} grid 1"));
    s.follow(&near, &paused);
    until(&mut s, &paused, "the knob's frame", |s| !s.busy());
    let present = value(&s, "present");
    assert!(value(&s, "image") != present, "the renderer's history is not used");

    let chain = chain_of("temporal_accumulate", &[("weight", 0.01)]);
    let with = Drive { chain: &chain, ..paused };
    s.tick(&with, &mut vec![]);
    assert!(s.busy(), "the effect is taken though paused");
    until(&mut s, &with, "the effect", |s| value(s, "image bare").is_some() && !s.busy());
    assert_eq!(s.counts().0, 1, "another pipeline was started");
    assert!(value(&s, "present") == present, "the world was fed again");
    assert!(value(&s, "image bare") != present, "the renderer's history started over");
    // Another picture, so the two histories differ from it, and from each other.
    s.follow(&g, &with);
    until(&mut s, &with, "the knob's frame", |s| value(s, "present") != present && !s.busy());
    let present = value(&s, "present");
    assert!(value(&s, "image") != value(&s, "image bare"), "the chain's history is not used");
    let n = s.counts().1;
    let level = mr_editor::boundary::pose(&g, &mr_parts::library()).unwrap();
    let set = Pose { yaw: level.yaw + 0.3, ..level };
    let with = Drive { pose: Some(&set), ..with };
    let paused = Drive { pose: Some(&set), ..paused };
    s.jump(Some(&set));
    until(&mut s, &with, "the frame after the jump", |s| s.counts().1 > n && !s.busy());
    assert_eq!(s.counts().1, n + 1);
    assert!(value(&s, "present") != present, "the camera was not set");
    let present = value(&s, "present");
    assert!(value(&s, "image") == present, "the chain's history stayed after a jump");
    assert!(value(&s, "image bare") == present, "the renderer's history stayed after a jump");
    // Its knob, set live.
    let all_new = chain_of("temporal_accumulate", &[("weight", 1.0)]);
    let set = Drive { chain: &all_new, ..paused };
    s.follow(&near, &set);
    until(&mut s, &set, "the knobs' frame", |s| value(s, "present") != present && !s.busy());
    assert!(value(&s, "image") == value(&s, "image bare"), "the effect's knob is not set");
    until(&mut s, &paused, "the effect gone", |s| value(s, "image bare").is_none() && !s.busy());
    assert!(value(&s, "image") != value(&s, "present"), "the renderer's history started over");
    assert_eq!(s.counts().0, 1);
}

/// An effect runs on the unit it is given; given one the pipeline has not, or refining what it
/// does not give, the pipeline is shown without the chain, saying why once, and runs on.
#[test]
fn an_effect_runs_on_the_unit_given_or_the_chain_is_not_shown() {
    let mut g = pipeline_fed("spine");
    g.topology.units.push(mr_core::UnitSpec::on("cores", &["cpu"]));
    let on = |unit: &str| {
        let mut chain = chain_of("temporal_accumulate", &[]);
        chain.effects[0].place = Some(unit.into());
        chain
    };
    let (there, nowhere) = (on("cores"), on("nowhere"));
    let drive = Drive { chain: &there, launch: Launch::TestThread, ..Drive::default() };
    let mut s = Session::start("placed", &g, &chosen(&g), &drive, Leaving::default());
    s.shown_at([64, 40]);
    let bare = |s: &Session| s.outputs().iter().any(|o| o.name == "image bare");
    until(&mut s, &drive, "the effect", bare);
    let runs = |s: &Session| s.status().is_some_and(|s| s.placement.iter().any(|p| p.0 == "temporal_accumulate_1"));
    until(&mut s, &drive, "its placement", runs);
    let without = Drive { chain: &nowhere, ..drive };
    let mut said = until(&mut s, &without, "the pipeline without it", |s| !bare(s));
    another(&mut s, &without);
    s.tick(&without, &mut said);
    let why: Vec<_> = said.iter().filter(|w| w.text.contains("the chain of post effects")).map(|w| &w.text).collect();
    assert!(matches!(why[..], [w] if w.contains("unit `nowhere`")), "{why:?}");
    assert!(s.reasons().is_empty() && s.counts().0 == 1, "{:?}", s.reasons());
}

/// A pipeline making its picture for a view of half the size is shown at the view's, with no effect
/// in the chain, and still where the chain's effects are refused.
#[test]
fn a_picture_of_another_size_is_shown_at_the_views() {
    let (lib, g) = mr_testing::scaled::scaled(&pipeline_fed("spine"), 0.5);
    let none = mr_editor::chain::Chain::default();
    let drive = Drive { chain: &none, launch: Launch::TestThread, ..Drive::default() };
    let mut s = Session::with_library("halved", &g, lib, &chosen(&g), &drive, Leaving::default());
    s.shown_at([64, 40]);
    let extent = |s: &Session, name: &str| s.outputs().iter().find(|o| o.name == name).and_then(|o| o.extent);
    let whole = |s: &Session| extent(s, "image") == Some([64, 40]) && extent(s, "image bare") == Some([32, 20]);
    until(&mut s, &drive, "the picture at the view's size", whole);
    let mut nowhere = chain_of("temporal_accumulate", &[]);
    nowhere.effects[0].place = Some("no_such_unit".into());
    let refused = Drive { chain: &nowhere, ..drive };
    let n = s.counts().1;
    let said = until(&mut s, &refused, "two more frames", |s| s.counts().1 >= n + 2);
    assert!(said.iter().any(|w| w.text.contains("no_such_unit")), "{:?}", said.iter().map(|w| &w.text).collect::<Vec<_>>());
    assert!(whole(&s), "the step went with the effects refused");
}

/// The headroom the user sets on the running pipeline is the chain's too: a tone curve
/// bringing a dark colour to white gives colours above full white from then on.
#[test]
fn the_headroom_set_live_is_the_chains() {
    let g = pipeline_fed("spine");
    let curve = mr_editor::chain::Effect::new("tone_curve", &[("white", 0.1)]);
    let chain = mr_editor::chain::Chain { effects: vec![curve], ..Default::default() };
    let drive = Drive { chain: &chain, held: true, launch: Launch::TestThread, ..Drive::default() };
    let mut s = Session::start("brightened", &g, &chosen(&g), &drive, Leaving::default());
    s.shown_at([64, 40]);
    let shown = &g.outputs[0].0;
    let top = |s: &Session| {
        let o = s.outputs().iter().find(|o| o.name == *shown).map(|o| o.words.clone());
        o.map_or(0.0, |w| w.iter().map(|w| f32::from_bits(*w)).fold(0.0, f32::max))
    };
    until(&mut s, &drive, "the chain's output", |s| s.outputs().iter().any(|o| o.name == format!("{shown} bare")));
    another(&mut s, &drive);
    assert_eq!(top(&s), 1.0, "no headroom: clipped at full white");
    let mut more = g.clone();
    more.inputs.iter_mut().find(|i| i.name == "view").unwrap().fields.push(("headroom".into(), 2.0));
    s.follow(&more, &drive);
    until(&mut s, &drive, "colours above full white", |s| top(s) > 1.0);
}

#[test]
fn a_failure_is_kept_until_restart() {
    let g = pipeline_fed("plain");
    let near = mr_editor::boundary::pose(&g, &mr_parts::library()).unwrap();
    let drive = Drive { pose: Some(&near), launch: Launch::TestThread, ..Drive::default() };
    let mut s = Session::with_library("plain", &g, common::near_only(), &chosen(&g), &drive, Leaving::default());
    s.shown_at([64, 40]);
    until(&mut s, &drive, "a frame", |s| !s.outputs().is_empty());
    // The camera refuses an eye too far off.
    let far = common::far_off(near);
    let away = Drive { pose: Some(&far), launch: Launch::TestThread, ..Drive::default() };
    until(&mut s, &away, "the failure", |s| matches!(s.state(), State::Failed(_)));
    let State::Failed(why) = s.state() else { unreachable!() };
    assert!(why.reason.starts_with("refused"), "{why}");
    // Near again, and a knob set: still failed, nothing asked of it.
    let t = Instant::now();
    let n = s.counts();
    s.follow(&edited(&g, "knob cam reach 5000"), &drive);
    while t.elapsed() < Duration::from_millis(200) {
        s.tick(&drive, &mut vec![]);
    }
    assert_eq!((s.state(), s.counts()), (State::Failed(why), n));
    // Restarted, the knob is in it: it draws the view from far off.
    let runs = |s: &Session| matches!(s.state(), State::Runs { .. } | State::Building);
    s.restart();
    until(&mut s, &away, "the restart", runs);
    another(&mut s, &away);
    assert_eq!(s.counts().0, n.0, "restarted by another pipeline");
    // It runs again once its first run came, and that run is of what is so as it is restarted,
    // said before the restart or after: of what it failed by, it would fail again.
    s.follow(&edited(&g, "knob cam reach 1000"), &away);
    until(&mut s, &away, "the failure again", |s| matches!(s.state(), State::Failed(_)));
    let frames = s.counts().1;
    s.restart();
    std::thread::sleep(Duration::from_millis(100));
    s.follow(&edited(&g, "knob cam reach 5000"), &away);
    let said = until(&mut s, &away, "the restart with another knob", runs);
    assert!(s.counts().1 > frames, "said to run before its first run");
    s.follow(&edited(&g, "knob cam reach 1000"), &away);
    until(&mut s, &away, "the third failure", |s| matches!(s.state(), State::Failed(_)));
    let frames = s.counts().1;
    s.restart();
    std::thread::sleep(Duration::from_millis(100));
    let nearer = until(&mut s, &drive, "the restart near", runs);
    assert!(s.counts().1 > frames, "said to run before its first run");
    let said: Vec<_> = said.iter().chain(&nearer).filter(|l| matches!(l.kind, Kind::Failure | Kind::Restart)).map(|l| l.text.as_str()).collect();
    assert_eq!(said, ["restarted", "restarted"]);
    assert_eq!(s.counts().0, n.0, "restarted by another pipeline");
}

/// The commands the script's documentation shows.
fn documented() -> Vec<String> {
    let text = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/script.rs")).unwrap();
    let block = text.split("//! ```").nth(1).unwrap();
    block.lines().skip(1).filter_map(|l| l.strip_prefix("//! ")).map(str::to_string).collect()
}

#[test]
fn the_script_parses_every_command_it_documents() {
    let lines = documented();
    assert!(lines.len() > 60, "{lines:?}");
    for l in &lines {
        Step::parse(l).unwrap_or_else(|e| panic!("{e}"));
    }
    assert_eq!(script::parse(&lines.join("\n")).unwrap().len(), lines.len());
    assert_eq!(
        Step::parse(r#"insert let a = s.add(Tone::EdgeOutline);\nlet b = s.add(Tone::EdgeOutline);"#).unwrap(),
        Step::Command(Command::Edit(Which::Shown, Edit::Paste("let a = s.add(Tone::EdgeOutline);\nlet b = s.add(Tone::EdgeOutline);".into())))
    );
    for bad in ["nothing", "wait", "wait x", "wait -1 s", "timing a.o b.i soon", "open", "fly 1 2"] {
        assert!(Step::parse(bad).is_err(), "{bad}");
    }
    assert!(script::parse("undo\n# said\n\nnothing").unwrap_err().starts_with("line 4"));
    for e in fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/scripts")).unwrap() {
        script::parse(&fs::read_to_string(e.unwrap().path()).unwrap()).unwrap();
    }
}

/// Frames of `app` painted by `ctx`, given events, a sixtieth of a second apart: the texts each
/// paints, each with where it is painted.
fn frames(ctx: &egui::Context) -> impl FnMut(&mut App, Vec<egui::Event>) -> Vec<(String, egui::Rect)> + '_ {
    frames_of(egui::vec2(1200.0, 800.0), ctx)
}

/// The same in a window of `size`.
fn frames_of(size: egui::Vec2, ctx: &egui::Context) -> impl FnMut(&mut App, Vec<egui::Event>) -> Vec<(String, egui::Rect)> + '_ {
    let (t, mut time) = (Instant::now(), 0.0);
    move |app, events| {
        assert!(t.elapsed() < Duration::from_secs(900)); // a guard against never ending, not a statement of speed
        time += 1.0 / 60.0;
        std::thread::sleep(Duration::from_millis(1));
        common::painted_at(size, app, ctx, time, events)
    }
}

/// A frame of `app` drawn by `ctx`, given `events`; the texts it paints.
fn drawn(app: &mut App, ctx: &egui::Context, time: f64, events: Vec<egui::Event>) -> String {
    painted(app, ctx, time, events).into_iter().map(|t| t.0 + "\n").collect()
}

/// The same, each text with where it is painted.
fn painted(app: &mut App, ctx: &egui::Context, time: f64, events: Vec<egui::Event>) -> Vec<(String, egui::Rect)> {
    common::painted_at(egui::vec2(1200.0, 800.0), app, ctx, time, events)
}

#[test]
fn the_ui_draws_and_flies_without_a_window() {
    let ctx = egui::Context::default();
    let spine = source("spine");
    let named = std::path::Path::new(&spine).file_stem().unwrap().to_string_lossy().into_owned();
    let lines = format!("show text\nwait compiled\nadd-instance extra tone_curve\nwait compiled\nopen reference\nselect {named}");
    let mut app = App::new(&[spine], Some(Script::new(script::parse(&lines).unwrap())), Launch::TestThread);
    let t = Instant::now();
    let mut time = 0.0;
    let mut frame = |app: &mut App, events| {
        time += 1.0 / 60.0;
        std::thread::sleep(Duration::from_millis(1));
        drawn(app, &ctx, time, events)
    };
    // The spine runs as built, the edit shown and in its source (not saved, not built), the other
    // pipeline is beside it.
    loop {
        assert!(t.elapsed() < Duration::from_secs(900)); // a guard against never ending, not a statement of speed
        let texts = frame(&mut app, vec![]);
        if app.editor.graphs.len() == 2 && app.editor.compiled() && texts.contains("reference (copy) · ") {
            assert!(texts.contains(&format!("{named} · image")), "{texts}");
            let spine = &app.editor.graphs[0].doc;
            assert!(spine.graph().instances.iter().any(|n| n.id == "extra" && n.node == "tone_curve"));
            assert!(texts.contains("s.add(mr_parts::parts::Tone::ToneCurve).named(\"extra\")"), "{texts}");
            break;
        }
    }
    // A click gives a tile the keyboard, W moves the pose, Esc gives it back.
    let at = egui::pos2(1000.0, 250.0);
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    let key = |key, pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
    let eye = app.editor.pose.unwrap().eye;
    frame(&mut app, vec![key(egui::Key::W, true)]);
    frame(&mut app, vec![key(egui::Key::W, false)]);
    assert_eq!(app.editor.pose.unwrap().eye, eye, "no tile has the keyboard");
    frame(&mut app, vec![egui::Event::PointerMoved(at)]);
    frame(&mut app, vec![button(true)]);
    frame(&mut app, vec![button(false)]);
    let texts = frame(&mut app, vec![]);
    assert!(texts.contains("Esc gives the keyboard back"), "{texts}");
    frame(&mut app, vec![key(egui::Key::W, true)]);
    frame(&mut app, vec![]);
    frame(&mut app, vec![key(egui::Key::W, false)]);
    frame(&mut app, vec![]);
    let moved = app.editor.pose.unwrap().eye;
    assert_ne!(moved, eye);
    frame(&mut app, vec![key(egui::Key::Escape, true), key(egui::Key::Escape, false)]);
    frame(&mut app, vec![]);
    let texts = frame(&mut app, vec![]);
    assert!(!texts.contains("Esc gives the keyboard back"), "{texts}");
    frame(&mut app, vec![key(egui::Key::W, true)]);
    frame(&mut app, vec![]);
    assert_eq!(app.editor.pose.unwrap().eye, moved);
}

#[test]
fn reasons_land_on_the_nodes_and_edges_at_fault() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    let library = Described::new(&mr_parts::library());
    let lib = mr_parts::library();
    for path in shipped() {
        let g = Document::open(&path).unwrap().graph().clone();
        let (instance, kept) = (&g.instances[0].id, &g.edges[0]);
        let other = g.edges.iter().find(|e| library.edge_type(&g, e) != library.edge_type(&g, kept)).unwrap();
        let wrong = Edit::Rebind { edge: id(kept), to: EdgeId { from: other.from.clone(), to: kept.to.clone() } };
        let mut broken: Vec<(Edit, Item)> = vec![
            (wrong, Item::Edge(EdgeId { from: other.from.clone(), to: kept.to.clone() })),
            (Edit::SetUnit { id: instance.clone(), unit: Some("nowhere".into()) }, Item::NodeInstance(instance.clone())),
            (Edit::SetNode { id: instance.clone(), node: "some_node".into() }, Item::NodeInstance(instance.clone())),
            (Edit::SetKnob { id: instance.clone(), knob: "some_knob".into(), value: Some(1.0) }, Item::NodeInstance(instance.clone())),
            (
                Edit::Several(vec![
                    Edit::SetTiming { edge: id(kept), timing: Timing::Async },
                    Edit::SetEdgeKnob { edge: id(kept), knob: "some_knob".into(), value: Some(1.0) },
                ]),
                Item::Edge(id(kept)),
            ),
            (Edit::SetInputType { name: g.inputs[0].name.clone(), ty: "SomeType".into() }, Item::Input(g.inputs[0].name.clone())),
            (Edit::SetOutputFrom { name: g.outputs[0].0.clone(), from: end(instance, "nothing") }, Item::NodeInstance(instance.clone())),
        ];
        // The first edge whose input must be bound, taken out.
        let needed = g.edges.iter().find(|e| {
            let about = g.instances.iter().find(|n| n.id == e.to.instance).map(|n| library.instance(&g, n));
            let one = g.edges.iter().filter(|f| f.to == e.to).count() == 1;
            one && about.is_some_and(|a| a.inputs.iter().any(|p| p.name == e.to.port && p.need == Need::Always))
        });
        broken.extend(needed.map(|e| (Edit::Unbind(id(e)), Item::NodeInstance(e.to.instance.clone()))));
        for (edit, at) in broken {
            let broken = apply(&Content { header: String::new(), graph: g.clone() }, &edit).unwrap().graph;
            let Err(reasons) = CompiledPipeline::compile(&broken, &lib) else { panic!("{}: {edit:?} compiles", path.display()) };
            // Types are named as they are read, their paths and auto traits left out.
            assert!(!reasons.iter().any(|r| r.reason.contains("mismatched types") && (r.reason.contains("core::") || r.reason.contains("alloc::"))), "{reasons:?}");
            // Each has its place, and one is at the fault.
            let on = |r: &mr_core::Invalid| describe::places(&broken, &r.at);
            for r in &reasons {
                assert!(!on(r).is_empty(), "{}: {edit:?}: nowhere: {r}", path.display());
            }
            let here = reasons.iter().flat_map(on).any(|p| matches!(&p, describe::Place::Item(i, _) if *i == at));
            assert!(here, "{}: {edit:?}: {reasons:?}", path.display());
        }
    }
}

#[test]
fn a_type_has_one_colour_and_types_have_different_ones() {
    let library = Described::new(&mr_parts::library());
    let mut types: Vec<String> = vec![];
    for path in shipped() {
        let g = Document::open(&path).unwrap().graph().clone();
        types.extend(g.edges.iter().filter_map(|e| library.edge_type(&g, e)));
    }
    types.sort();
    types.dedup();
    let mut colours: Vec<_> = types.iter().map(|t| describe::colour(t)).collect();
    colours.sort();
    colours.dedup();
    assert_eq!(colours.len(), types.len());
}

/// The plain pipeline's rays and camera and its edges between them, found by the pipeline's shape:
/// the rays' id and node, the camera's edge into them (as `unbind` and `pick-also` give it)
/// and the rays' hits.
/// [`common::shipped_lines`] as a script.
fn world_lines(name: &str) -> String {
    common::shipped_lines(name).iter().map(|l| format!("{l}\n")).collect()
}

fn spine_ids() -> (String, String, String, String) {
    let g = pipeline_fed("plain");
    let prim = rays(&g);
    let wire = edge_between(&g, &unfed(&g).id, &prim.id);
    let hits = edge_between(&g, &prim.id, &shown(&g).id);
    (prim.id.clone(), prim.node.clone(), format!("{} {}", wire.from, wire.to), hits.from.to_string())
}

/// Clicks, typed text and keys as a window gives them.
fn click(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
}

#[test]
fn a_knob_typed_beside_its_line_is_set_live_and_a_refused_one_shown() {
    let ctx = egui::Context::default();
    // One whose picture shows it: how far the rays into the open go, asked for.
    let instance = "openness";
    let steps = script::parse(&format!("{}front status\npick instance {instance}\nwait compiled", world_lines("spine"))).unwrap();
    let text = common::pipeline_text("spine").replaced(".field(\"h\", 200)", ".field(\"h\", 200).field(\"occlusion\", 1)");
    let mut app = App::new(&[common::shared("spine-occluded-", &text)], Some(Script::new(steps)), Launch::TestThread);
    let t = Instant::now();
    let mut frame = frames(&ctx);
    // Where the knob's value is drawn, or what was typed there: left of its name.
    let place = |texts: &[(String, egui::Rect)]| {
        let name = texts.iter().find(|t| t.0 == "reach")?.1.center();
        let beside = |t: &&(String, egui::Rect)| (t.1.center().y - name.y).abs() < 4.0 && t.1.center().x < name.x;
        texts.iter().find(beside).map(|t| t.1.center())
    };
    loop {
        let shown = place(&frame(&mut app, vec![])).is_some();
        let session = &app.editor.shown().unwrap().session;
        if shown && app.editor.compiled() && !session.outputs().is_empty() && session.size().is_some() {
            break;
        }
    }
    let words = |app: &App| app.editor.shown().unwrap().session.outputs()[0].words.clone();
    let key = |key, pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
    let mut typed = |app: &mut App, text: &str, end: egui::Key| {
        // Once two frames draw it at one place: what a pipeline says of itself moves the lines.
        let mut was = None;
        let value = loop {
            let now = place(&frame(app, vec![]));
            if let Some(now) = now.filter(|_| now == was) {
                break now;
            }
            was = now;
        };
        frame(app, vec![egui::Event::PointerMoved(value)]);
        frame(app, vec![click(value, true)]);
        frame(app, vec![click(value, false)]);
        frame(app, vec![]);
        frame(app, vec![egui::Event::Text(text.into())]);
        frame(app, vec![key(end, true), key(end, false)]);
        frame(app, vec![]);
        frame(app, vec![])
    };
    let text = |app: &App| app.editor.shown().unwrap().doc.text();
    let before = words(&app);
    let was = text(&app);
    // Cancelled, nothing is set.
    typed(&mut app, "3", egui::Key::Escape);
    assert_eq!(text(&app), was);
    // No number: shown refused, nothing is set.
    let texts = typed(&mut app, "far", egui::Key::Enter);
    assert!(texts.iter().any(|t| t.0 == "`far` is not a number"), "{texts:?}");
    assert_eq!(text(&app), was);
    // Set: in the pipeline's text, in the running frame, by the same pipeline (the world chosen
    // after opening made one more).
    let pipelines = app.editor.shown().unwrap().session.counts().0;
    typed(&mut app, "1", egui::Key::Enter);
    assert!(text(&app).contains("\"reach\", 1"), "{}", text(&app));
    while words(&app) == before {
        app.logic(&ctx);
        std::thread::sleep(Duration::from_millis(1));
        assert!(t.elapsed() < Duration::from_secs(900)); // a guard against never ending, not a statement of speed
    }
    assert_eq!(app.editor.shown().unwrap().session.counts().0, pipelines);
    // One the pipeline refuses: the reason beside its line, the pipeline as typed.
    app.editor.push(Command::parse(&format!("knob {instance} some_knob 3")).unwrap());
    let texts = loop {
        app.logic(&ctx);
        if app.editor.compiled() && !app.editor.shown().unwrap().session.reasons().is_empty() {
            break typed(&mut app, "1", egui::Key::Escape);
        }
        std::thread::sleep(Duration::from_millis(1));
        assert!(t.elapsed() < Duration::from_secs(900)); // a guard against never ending, not a statement of speed
    };
    assert!(texts.iter().any(|t| t.0 == "`ambient_occlusion` has no knob `some_knob`"), "{texts:?}");
    assert!(text(&app).contains("\"some_knob\", 3"), "{}", text(&app));
}

#[test]
fn what_is_selected_is_renamed_and_removed() {
    let mut app = App::new(&[source("plain")], None, Launch::TestThread);
    let run = |app: &mut App, lines: &[String]| -> Vec<String> {
        lines.iter().for_each(|l| app.editor.push(Command::parse(l).unwrap()));
        app.editor.frame()
    };
    let lines = |lines: &[&str]| lines.iter().map(|l| l.to_string()).collect::<Vec<_>>();
    let (id, _, wire, _) = spine_ids();
    let walk = mr_testing::walk(&pipeline_fed("plain")).id.clone();
    assert!(run(&mut app, &lines(&[&format!("pick instance {id}"), &format!("pick-also edge {wire}"), &format!("pick-also instance {walk}"), &format!("pick-also instance {walk}")])).is_empty());
    let open = |app: &App| app.editor.shown().unwrap().selected.clone();
    assert_eq!(open(&app).len(), 2);
    // Renamed, it stays selected.
    assert!(run(&mut app, &lines(&[&format!("rename-instance {id} first")])).is_empty());
    let first = Item::NodeInstance("first".into());
    assert!(open(&app).contains(&first));
    assert!(run(&mut app, &lines(&["undo"])).is_empty());
    // Removed as one edit.
    let text = app.editor.shown().unwrap().doc.text();
    assert!(run(&mut app, &lines(&[&format!("pick instance {id}"), &format!("pick-also edge {wire}"), "delete"])).is_empty());
    let g = app.editor.shown().unwrap().doc.graph().clone();
    assert!(!g.instances.iter().any(|n| n.id == id) && !g.edges.iter().any(|e| e.to.instance == id));
    assert!(open(&app).is_empty());
    assert!(run(&mut app, &lines(&["undo"])).is_empty());
    assert_eq!(app.editor.shown().unwrap().doc.text(), text);
    // Refused: what the pipeline has not.
    assert_eq!(run(&mut app, &lines(&["pick instance nothing", "remove-instance nothing", "delete"])).len(), 3);
}

/// Makes the commands of `line`; every change it makes is undone by one step and made again.
fn step(app: &mut App, line: &str) {
    let text = |app: &App| app.editor.shown().map_or(String::new(), |o| o.doc.text());
    let before = text(app);
    let make = |app: &mut App, line: &str| {
        app.editor.push(Command::parse(line).unwrap());
        assert_eq!(app.editor.frame(), Vec::<String>::new(), "{line}");
    };
    make(app, line);
    let after = text(app);
    if after != before && app.editor.shown().is_some_and(|o| o.doc.can_undo()) {
        make(app, "undo");
        assert_eq!(text(app), before, "{line}, undone");
        make(app, "redo");
        assert_eq!(text(app), after, "{line}, made again");
    }
}

/// `g` with its parts in an order of their own.
fn sorted(g: &BuiltPipeline) -> BuiltPipeline {
    let mut g = g.clone();
    g.topology.units.sort();
    g.inputs.sort_by_key(|i| i.name.clone());
    g.instances.sort_by_key(|n| n.id.clone());
    g.edges.sort_by_key(|e| id(e).to_string());
    g.outputs.sort_by_key(|o| o.0.clone());
    g
}

/// Builds `g` from an empty graph by the commands of the menus.
fn built(g: &BuiltPipeline) -> BuiltPipeline {
    let mut app = App::new(&[], None, Launch::TestThread);
    let s = &mut |app: &mut App, line: String| step(app, &line);
    s(&mut app, "new".into());
    let now = |app: &App| app.editor.shown().unwrap().doc.graph().clone();
    for mr_core::UnitSpec { name: k, devices: on, .. } in &g.topology.units {
        s(&mut app, format!("ask new-unit {k}"));
        s(&mut app, format!("choose {}", on[0]));
        for d in &on[1..] {
            s(&mut app, format!("ask devices {k}"));
            s(&mut app, format!("choose {d}"));
        }
    }
    for i in &g.inputs {
        s(&mut app, "ask input".into());
        s(&mut app, format!("choose {}", i.ty));
        let made = now(&app).inputs.last().unwrap().name.clone();
        s(&mut app, format!("rename-input {made} {}", i.name));
        for (f, v) in &i.fields {
            s(&mut app, format!("input-field {} {f} {v}", i.name));
        }
    }
    // A node is made bound to what is there, where one of its edges is from there.
    let mut waiting: Vec<_> = g.instances.iter().collect();
    while !waiting.is_empty() {
        let has = |e: &End| now(&app).instances.iter().any(|n| n.id == e.instance) || now(&app).inputs.iter().any(|i| i.name == e.instance);
        let wired = |n: &&mr_core::pipeline::InstanceSpec| g.edges.iter().any(|e| e.to.instance == n.id && Timing::of(e) == Timing::InFrame && has(&e.from));
        let at = waiting.iter().position(wired).unwrap_or(0);
        let n = waiting.remove(at);
        let edge = g.edges.iter().find(|e| e.to.instance == n.id && Timing::of(e) == Timing::InFrame && has(&e.from));
        match edge {
            Some(e) => s(&mut app, format!("ask instance from {}", e.from)),
            None => s(&mut app, "ask instance".into()),
        }
        s(&mut app, format!("choose {}", n.node));
        let made = now(&app).instances.last().unwrap().id.clone();
        s(&mut app, format!("rename-instance {made} {}", n.id));
        if let Some(e) = edge {
            // Bound by the first port that fits: to the one meant, if that is another.
            let bound = id(now(&app).edges.last().unwrap());
            assert_eq!((&bound.from, &bound.to.instance), (&e.from, &n.id));
            if bound != id(e) {
                s(&mut app, format!("rewire {} {} {} {}", bound.from, bound.to, e.from, e.to));
            }
        }
        if let Some(k) = &n.unit {
            s(&mut app, format!("ask unit {}", n.id));
            s(&mut app, format!("choose {k}"));
        }
        for (k, v) in &n.knobs {
            s(&mut app, format!("knob {} {k} {v}", n.id));
        }
    }
    let mut edges: Vec<_> = g.edges.iter().collect();
    edges.sort_by_key(|e| Timing::of(e) == Timing::Iterated);
    for e in edges {
        if !now(&app).edges.iter().any(|f| id(f) == id(e)) {
            s(&mut app, format!("connect {} {}", e.from, e.to));
        }
        let ends = format!("{} {}", e.from, e.to);
        if Timing::of(e) != Timing::InFrame {
            s(&mut app, format!("timing {ends} {}", e.timing.word()));
        }
        for (k, gate) in e.gates.iter().enumerate() {
            s(&mut app, format!("add-gate {ends}"));
            for (name, v) in &gate.knobs {
                s(&mut app, format!("gate-knob {ends} {k} {name} {v}"));
            }
        }
    }
    for (name, from) in &g.outputs {
        s(&mut app, "ask output".into());
        s(&mut app, format!("choose {from}"));
        let made = now(&app).outputs.last().unwrap().0.clone();
        s(&mut app, format!("rename-output {made} {name}"));
    }
    // What the edits wrote into its source builds the pipeline shown, once.
    let open = app.editor.shown().unwrap();
    let (path, text) = (open.doc.path.clone().unwrap(), open.doc.code().unwrap().text.clone());
    app.editor.push(Command::Save);
    let t = Instant::now();
    while fs::read_to_string(&path).unwrap() != text {
        assert!(t.elapsed() < Duration::from_secs(600), "saved");
        app.editor.frame();
    }
    let host = mr_parts::host::build(&path).unwrap_or_else(|d| panic!("{text}\n{d:?}"));
    let mut reported = mr_parts::host::start(&host, &mr_core::Options::default()).pipeline().wait().unwrap().unwrap();
    // The fields of its inputs are the editor's, beside the source, laid over its pipeline.
    app.editor.shown().unwrap().doc.around().over(&mut reported.pipeline);
    assert_eq!(sorted(&reported.pipeline), sorted(&now(&app)), "{text}");
    now(&app)
}

#[test]
fn pipelines_are_built_anew_from_nothing() {
    let mut gated = pipeline_fed("discover");
    let edge = gated.edges.iter().position(|e| Timing::of(e) == Timing::InFrame).unwrap();
    gated.edges[edge].gates.push(mr_core::pipeline::GateSpec { knobs: vec![("latency".into(), 20.0)], ..Default::default() });
    assert!(gated.edges.iter().any(|e| Timing::of(e) == Timing::Iterated));
    let gpu = pipeline_fed("spine walk.place=gpu prim.place=gpu shade.place=gpu");
    assert!(!gpu.topology.units.is_empty());
    for g in [pipeline_fed("spine"), gpu, gated] {
        assert_eq!(sorted(&built(&g)).to_string(), sorted(&g).to_string());
    }
}

#[test]
fn the_picker_filters_and_lists_what_fits_first() {
    let library = Described::new(&mr_parts::library());
    let g = pipeline_fed("spine");
    let offer = Offer { library: &library, graph: &g, recent: &[], around: &Around::default(), asked: None, typed: "", heads: &Default::default(), open: &[], doc: None };
    let entries = |choice: &Choice| choose::groups(&offer, choice).into_iter().flat_map(|g| g.entries).collect::<Vec<_>>();
    // Every node once, under its node type.
    let all = entries(&Choice::NodeInstance { bound: None });
    assert_eq!(all.len(), library.nodes().len());
    assert!(all.iter().all(|e| e.no.is_none()));
    for g in choose::groups(&offer, &Choice::NodeInstance { bound: None }) {
        for e in &g.entries {
            assert_eq!(library.node(&e.key).unwrap().node_type.map_or("no node type declared", |t| t.0), g.name);
            assert!(!library.node(&e.key).unwrap().reference || !e.marks.is_empty());
        }
    }
    // From every output and into every input of the pipeline: those with a port of its type, then
    // the others with why.
    let ends = g.edges.iter().flat_map(|e| [Loose::From(e.from.clone()), Loose::Into(e.to.clone())]);
    for end in ends {
        let (ty, output) = match &end {
            Loose::From(e) => (library.carried(&g, e, true), true),
            Loose::Into(e) => (library.carried(&g, e, false), false),
        };
        let list = entries(&Choice::NodeInstance { bound: Some(end) });
        assert_eq!(list.len(), all.len());
        let first = list.iter().position(|e| e.no.is_some()).unwrap();
        assert!(first > 0 && list[first..].iter().all(|e| e.no.is_some()));
        for e in &list {
            let about = library.node(&e.key).unwrap();
            let ports = if output { &about.inputs } else { &about.outputs };
            assert_eq!(ports.iter().any(|p| p.ty == ty), e.no.is_none(), "{e:?}");
        }
    }
    // Words, each anywhere, in any case.
    let groups = choose::groups(&offer, &Choice::NodeInstance { bound: None });
    let count = |f: &str| choose::filtered(&groups, f).iter().map(|g| g.entries.len()).sum::<usize>();
    assert_eq!((count(""), count("no such words in any")), (all.len(), 0));
    for e in &mr_testing::drawn::drawn("the_picker_filters_and_lists_what_fits_first", &all, FILTERED) {
        let mut letters = e.text.chars();
        let part: String = letters.by_ref().skip(1).take(4).collect();
        let found = choose::filtered(&groups, &format!("{} {}", e.text.to_uppercase(), part));
        assert!(found.iter().any(|g| g.entries.iter().any(|f| f.key == e.key)), "{}", e.text);
        let doc = e.doc.split_whitespace().next_back().unwrap_or("");
        assert!((1..=all.len()).contains(&count(&format!("{} {doc}", e.text))), "{doc}");
    }
    // Of another node: those of its node type, the one there marked.
    for n in &g.instances {
        let of = library.node(&n.node).unwrap().node_type;
        let list = entries(&Choice::Node { id: n.id.clone() });
        assert!(list.iter().all(|e| e.no.is_none() == (library.node(&e.key).unwrap().node_type == of)));
        assert_eq!(list.iter().filter(|e| e.now).map(|e| e.key.as_str()).collect::<Vec<_>>(), [n.node.as_str()]);
    }
    // An id of one word, no one's yet.
    for (name, _) in library.nodes() {
        let new = gesture::new_id(&g, name);
        assert!(!g.instances.iter().any(|n| n.id == new) && !new.contains('_'), "{name}: {new}");
    }
}

/// How many entries of the picker are looked for, and how many nodes of other types stand
/// in for a node instance, drawn per run.
const FILTERED: usize = 8;
const OTHERS: usize = 8;

/// One node instance of each node type the shipped pipelines hold, given every node of its type and
/// [`OTHERS`] others drawn.
#[test]
fn a_node_changed_keeps_what_both_have() {
    let library = Described::new(&mr_parts::library());
    let mut met = std::collections::BTreeSet::new();
    let mut changed = 0;
    let mut dropped = 0;
    for path in shipped() {
        let mut g = Document::open(&path).unwrap().graph().clone();
        for k in 0..g.instances.len() {
            let about = library.node(&g.instances[k].node).unwrap().clone();
            let ty = |a: &describe::About| a.node_type.map(|t| t.0);
            if !met.insert(ty(&about)) {
                continue;
            }
            g.instances[k].knobs = about.knobs.iter().map(|d| (d.name.to_string(), d.default_value())).collect();
            let n = g.instances[k].clone();
            let (same, others): (Vec<_>, Vec<_>) = library.nodes().into_iter().partition(|(_, to)| ty(to) == ty(&about));
            for (other, to) in same.into_iter().chain(mr_testing::drawn::drawn(&format!("{:?} given others", ty(&about)), &others, OTHERS)) {
                let (edit, said) = gesture::change_node(&library, &g, &n.id, other);
                let content = Content { header: String::new(), graph: g.clone() };
                let now = apply(&content, &edit).unwrap().graph;
                let kept: Vec<_> = n.knobs.iter().filter(|k| to.knobs.iter().any(|d| d.name == k.0)).cloned().collect();
                let instance = now.instances.iter().find(|m| m.id == n.id).unwrap();
                assert_eq!((instance.node.as_str(), &instance.knobs, &instance.unit), (other, &kept, &n.unit));
                // By name (a list's member by the list's) and edge type.
                let has = |was: &[describe::PortAbout], is: &[describe::PortAbout], e: &End| {
                    let ty = |list: &[describe::PortAbout]| list.iter().find(|p| p.takes(&e.port)).map(|p| p.ty.clone());
                    e.instance != n.id || ty(is).is_some_and(|is| Some(is) == ty(was))
                };
                // One the node there left unread is read by a new one having that input.
                let waited = |e: &End| {
                    let was = library.unread(&n.node, &e.port).filter(|_| e.instance == n.id);
                    was.is_some_and(|was| to.inputs.iter().any(|p| p.takes(&e.port) && p.ty == was.ty))
                };
                // Into an optional input of its type the new one does without, it stands unread.
                let unread = |e: &End| e.instance == n.id && ty(to) == ty(&about) && library.unread(other, &e.port).is_some();
                // From an output one of its type lacks it stays, for the pipeline to be refused by.
                let lacked = |e: &End| e.instance == n.id && ty(to) == ty(&about) && !to.outputs.iter().any(|p| p.name == e.port);
                let edges: Vec<_> = g.edges.iter().filter(|e| (has(&about.inputs, &to.inputs, &e.to) || waited(&e.to) || unread(&e.to)) && (has(&about.outputs, &to.outputs, &e.from) || lacked(&e.from))).cloned().collect();
                assert_eq!((&now.edges, &now.outputs, &now.inputs), (&edges, &g.outputs, &g.inputs));
                // Each thing not kept is said, and nothing else.
                assert_eq!(said.len(), n.knobs.len() - kept.len() + g.edges.len() - edges.len());
                changed += 1;
                dropped += said.len();
            }
        }
    }
    println!("{changed} nodes changed, {dropped} things dropped");
    assert!(changed > 100 && dropped > 100);
    // By the picker, said in the log.
    let mut app = App::new(&[source("spine")], None, Launch::TestThread);
    app.editor.frame();
    let id = app.editor.shown().unwrap().doc.graph().instances[0].clone();
    let of = library.node(&id.node).unwrap().node_type;
    let gone = |app: &App, to: &str| gesture::change_node(&library, app.editor.shown().unwrap().doc.graph(), &id.id, to).1;
    let others: Vec<&str> = library.nodes().into_iter().filter(|(_, a)| a.node_type != of).map(|(n, _)| n).collect();
    let other = *others.iter().find(|n| !gone(&app, n).is_empty()).unwrap();
    let gone = gone(&app, other);
    step(&mut app, &format!("ask node {}", id.id));
    app.editor.push(Command::Choose(other.into()));
    app.editor.frame();
    for g in &gone {
        assert!(app.editor.log.iter().any(|l| l.text == *g), "{g}");
    }
    assert!(app.editor.asked.is_none());
}

#[test]
fn edges_give_way_or_become_the_start() {
    let g = pipeline_fed("discover");
    let iterated = g.edges.iter().find(|e| Timing::of(e) == Timing::Iterated).unwrap();
    let first = g.edges.iter().find(|e| e.to.instance == iterated.to.instance && e.to.port == "first").unwrap();
    let library = Described::new(&mr_parts::library());
    let applied = |graph: &BuiltPipeline, edit: &Edit| apply(&Content { header: String::new(), graph: graph.clone() }, edit).unwrap().graph;
    // The one closing a cycle: what was bound there is then what the input starts as.
    let plain = EdgeId { from: first.from.clone(), to: iterated.to.clone() };
    let without = applied(&g, &Edit::Several(vec![Edit::Unbind(id(iterated)), Edit::Rebind { edge: id(first), to: plain.clone() }]));
    let both = applied(&without, &gesture::connect(&library, &without, id(iterated)));
    let marked = applied(&both, &Edit::SetTiming { edge: id(iterated), timing: Timing::Iterated });
    assert_eq!(sorted(&marked), sorted(&g));
    // Any other takes its place, with the mark of one closing a cycle gone.
    let other = End { instance: g.inputs[0].name.clone(), port: mr_core::pipeline::INPUT_PORT.into() };
    let to = EdgeId { from: other.clone(), to: first.to.clone() };
    assert_eq!(gesture::connect(&library, &g, to.clone()), Edit::Rebind { edge: id(first), to });
    let given = applied(&g, &gesture::connect(&library, &g, EdgeId { from: other, to: iterated.to.clone() }));
    let there: Vec<_> = given.edges.iter().filter(|e| e.to == iterated.to).map(Timing::of).collect();
    assert_eq!(there, [Timing::InFrame]);
    // An edge moved to a bound input takes its place.
    let moved = gesture::rewire(&g, &id(iterated), EdgeId { from: iterated.from.clone(), to: g.edges[0].to.clone() });
    assert!(apply(&Content { header: String::new(), graph: g.clone() }, &moved).is_ok());
}

/// A list input stands as its members bound and the one an edge more enters; an edge brought to
/// that one is a member more, one brought to a member takes its place, and a node picked to read
/// a value reads it as its list's first member.
#[test]
fn a_list_stands_as_its_members_and_one_more() {
    let mut lib = mr_parts::library();
    let reader = lib.nodes().iter().map(|c| (c.0, c.1())).find(|(_, c)| c.inputs.len() == 1 && !c.inputs[0].has_members()).expect("a node instance reading one value");
    let list = reader.1.inputs[0].name;
    lib.nodes_mut().push(("planted", mr_core::node_maker(move || {
        let mut c = reader.1.clone();
        c.inputs[0] = c.inputs[0].clone().list();
        mr_core::Node { is: None, ..c }
    })));
    let library = Described::new(&lib);
    let mut g = mr_testing::built(|s| _ = s.add(Planted::Planted).named("n"));
    let ports = |g: &BuiltPipeline| -> Vec<(String, Need)> { library.instance(g, &g.instances[0]).inputs.into_iter().map(|p| (p.name, p.need)).collect() };
    let member = |k: usize| format!("{list}.{k}");
    assert_eq!(ports(&g), [(member(0), Need::Always)]);
    let edge = |from: &str, k: usize| EdgeId { from: End { instance: from.into(), port: "out".into() }, to: End { instance: "n".into(), port: member(k) } };
    for (from, k) in [("a", 0), ("b", 2)] {
        assert_eq!(gesture::connect(&library, &g, edge(from, k)), Edit::Bind(edge(from, k)));
        g.edges.push(mr_testing::link(&format!("{from}.out"), &format!("n.{}", member(k))));
    }
    assert_eq!(ports(&g), [0, 2, 3].map(|k| (member(k), Need::Optional)));
    assert_eq!(library.carried(&g, &edge("a", 2).to, false), library.node("planted").expect("described").inputs[0].ty);
    assert_eq!(gesture::connect(&library, &g, edge("c", 2)), Edit::Rebind { edge: edge("b", 2), to: edge("c", 2) });
}

#[test]
fn copied_nodes_are_their_source_lines() {
    // Of a shipped pipeline, what is copied is the lines of its source that made what is
    // selected.
    let mut e = Editor::launched(Launch::TestThread);
    make(&mut e, &["open spine"]);
    let g = e.shown().unwrap().doc.graph().clone();
    let inside = g.edges.iter().find(|e| g.instances.iter().any(|n| n.id == e.from.instance) && g.instances.iter().any(|n| n.id == e.to.instance)).unwrap();
    let instances = [&inside.from.instance, &inside.to.instance];
    make(&mut e, &[&format!("pick instance {}", instances[0]), &format!("pick-also instance {}", instances[1]), "copy"]);
    let source = mr_parts::pipeline("spine").unwrap().text;
    let made = |id: &str| g.instances.iter().find(|n| n.id == id).unwrap().places.made.unwrap().line as usize;
    let mut lines: Vec<usize> = instances.iter().map(|id| made(id)).collect();
    lines.sort_unstable();
    let want: Vec<&str> = lines.iter().map(|&l| source.lines().nth(l - 1).unwrap()).collect();
    assert_eq!(e.to_clipboard.take().unwrap(), want.join("\n"));
}

/// Every pane, as often as `d` has it.
fn counted(d: &Docks) -> Vec<usize> {
    let groups = Group::ALL.iter().flat_map(|g| d.tabs(g.0).panes.clone());
    let all: Vec<Pane> = groups.chain(d.centre).chain(d.windows.iter().map(|w| w.pane)).collect();
    Pane::all().map(|p| all.iter().filter(|q| **q == p).count()).collect()
}

/// Every pane once, every front one there, the text form read back.
fn sound(d: &Docks) {
    assert_eq!(counted(d), vec![1; Pane::all().count()], "{d:?}");
    for (g, _) in Group::ALL {
        let t = d.tabs(g);
        assert!(t.front < t.panes.len().max(1), "{d:?}");
    }
    assert!(Side::ALL.iter().all(|s| !d.is_empty(s.0) || !d.collapsed(s.0)), "{d:?}");
    assert_eq!(Docks::parse(&d.text()).as_ref(), Ok(d));
}

#[test]
fn every_pane_goes_everywhere_and_is_in_one_place() {
    sound(&Docks::default());
    assert_eq!(Docks::default().centre, Some(Pane::TEXT));
    let mut d = Docks::default();
    for p in Pane::all() {
        for to in Place::ALL {
            // Each from everywhere, and back to where it is.
            for from in Place::ALL {
                d.put(p, from);
                sound(&d);
                d.put(p, to);
                assert_eq!(d.place(p), to);
                sound(&d);
                d.put(p, to);
                sound(&d);
                d.show(p);
                assert!(d.visible(p));
            }
        }
        // Some collapsed, others not, as the next one goes round.
        d.collapse(Side::Left, true);
        d.resize(Side::Right, 0.3);
        d.swap();
        sound(&d);
    }
    // The pipeline and the view change places, and back.
    let mut d = Docks::default();
    d.swap();
    assert_eq!((d.centre, d.place(Pane::TEXT)), (Some(Pane::VIEW), Place::Group(Group::Right)));
    d.swap();
    assert_eq!(d, Docks::default());
    // A window's pane goes back to the group it was in; the tab in front stays in front.
    let keys = Pane::named("keys").unwrap();
    d.front(keys);
    d.put(Pane::named("inspector").unwrap(), Place::Window);
    assert!(d.visible(keys) && d.windows[0].back == Group::RightLower);
    // Tabs in another order, in their group and another; kept so by the text form.
    let mut d = Docks::default();
    let names = |d: &Docks, g| d.tabs(g).panes.iter().map(|p| p.name()).collect::<Vec<_>>();
    let was = names(&d, Group::RightLower);
    let last = Pane::named(was[was.len() - 1]).unwrap();
    d.put_at(last, Group::RightLower, 0);
    assert_eq!(names(&d, Group::RightLower)[0], last.name());
    d.put_at(last, Group::RightLower, was.len());
    assert_eq!(names(&d, Group::RightLower), was);
    d.put_at(last, Group::Left, 1);
    assert_eq!((names(&d, Group::Left)[1], d.place(last)), (last.name(), Place::Group(Group::Left)));
    sound(&d);
    assert_eq!(Docks::parse(&d.text()).unwrap(), d);
    // Read: what is not known left out, what is said twice or not at all where it is or starts.
    let d = Docks::parse("tabs left keys gone keys\nfront left keys\ncentre view\nwindow view left\ncollapsed bottom\n").unwrap();
    sound(&d);
    assert_eq!((d.centre, d.tabs(Group::Left).panes.len(), d.collapsed(Side::Bottom)), (Some(Pane::VIEW), 2, true));
    assert!(["nonsense", "tabs nowhere text", "size left wide", "size left NaN"].iter().all(|t| Docks::parse(t).is_err()));
}

/// A configuration directory of a test's own.
fn config(name: &str) -> Scratch {
    Scratch::new(&format!("editor-{name}")).file("config")
}

/// `app` killed: never told to leave. Its drafts' lock is free once the descriptor is closed,
/// but a child process forked by another thread of this process (a build's compiler) holds a
/// copy of it until it starts its pipeline: waits for that, as a killed process's lock is free.
fn killed(app: App, dir: &std::path::Path) {
    drop(app);
    let held = || {
        let locks = fs::read_dir(dir.join("drafts")).into_iter().flatten().flatten();
        locks.filter_map(|d| fs::File::open(d.path().join("lock")).ok()).any(|l| l.try_lock().is_err())
    };
    let began = Instant::now();
    while held() {
        assert!(began.elapsed() < Duration::from_secs(10), "a dropped editor's lock stays held");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Makes `lines` in a frame of `app`.
fn run(app: &mut App, ctx: &egui::Context, lines: &[&str]) {
    lines.iter().for_each(|l| app.editor.push(Command::parse(l).unwrap()));
    app.logic(ctx);
    app.editor.settle();
}

#[test]
fn what_is_kept_survives_and_what_does_not_read_is_ignored() {
    let ctx = egui::Context::default();
    let dir = config("kept");
    let spine = "spine".to_string();
    let mut app = App::kept(std::slice::from_ref(&spine), None, dir.to_path_buf(), Launch::TestThread);
    run(&mut app, &ctx, &["scale 1.5", "text-scale 1.2", "dock view centre", "dock keys window", "dock-size left 0.4", "collapse left on"]);
    run(&mut app, &ctx, &["cap 60", "want 30", "speed 7", "fly 1 2 3 0.5 0.1"]);
    app.editor.push(Command::Open { path: "reference".to_string(), beside: false });
    run(&mut app, &ctx, &["select spine (copy)"]);
    let (docks, pose) = (app.editor.docks.clone(), app.editor.pose);
    app.editor.push(Command::Quit);
    app.logic(&ctx);
    assert!(app.editor.leave);
    drop(app);
    let back = |paths: &[String]| App::kept(paths, None, dir.to_path_buf(), Launch::TestThread);
    let mut app = back(&[]);
    app.logic(&ctx);
    let e = &app.editor;
    assert_eq!((e.scales, &e.docks, e.pose), (Scales { interface: 1.5, text: 1.2 }, &docks, pose));
    assert_eq!((e.cap, e.want, e.speed), (Some(60.0), Some(30.0), 7.0));
    assert_eq!(e.graphs.iter().map(|o| o.doc.name()).collect::<Vec<_>>(), ["spine (copy)", "reference (copy)"]);
    assert_eq!(e.shown().unwrap().doc.name(), "spine (copy)");
    assert_eq!(e.recent.len(), 2);
    assert!(e.notice.is_none() && !e.graphs.iter().any(|o| o.doc.dirty()));
    drop(app);
    // Pipelines named are those opened.
    let app = back(&[spine]);
    assert_eq!(app.editor.graphs.len(), 1);
    drop(app);
    // Files that do not read: a line each, all else as at a first start.
    for (file, text) in [("scales", &b"interface big"[..]), ("docks", b"tabs nowhere"), ("session", b"graph a\nnonsense"), ("recent", &[0xff, 0xfe][..])] {
        fs::write(dir.join(file), text).unwrap();
    }
    fs::create_dir_all(dir.join("drafts/old")).unwrap();
    fs::write(dir.join("drafts/old/lock"), "").unwrap();
    fs::write(dir.join("drafts/old/1.draft"), "not a draft").unwrap();
    let app = back(&[]);
    let said: Vec<&str> = app.editor.log.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(said.iter().filter(|l| l.ends_with("; ignored")).count(), 5, "{said:?}");
    assert_eq!((app.editor.scales, &app.editor.docks, app.editor.graphs.len()), (Scales::default(), &Docks::default(), 0));
    // A draft that does not read is not thrown away.
    assert!(dir.join("drafts/old/1.draft").exists());
    drop(app);
    // The forms read back.
    let mut around = Around::default();
    let changes = [
        "lock i x", "world some_world", "setting some_world size 0.1", "goes o file /some where/o.ppm", "goes-also o view", "goes-also o file /some where/o", "goes p nowhere", "goes q view",
        "option fuse 0", "option kept_paths 3",
    ];
    for c in changes {
        let Command::Around(_, c) = Command::parse(c).unwrap() else { panic!("{c}") };
        around.take(&c);
    }
    assert_eq!(around.lines(), changes);
    let was = Was {
        path: Some("/some where/a.rs".into()),
        copy: true,
        settings: Settings::parse(["n=c", "n.place=gpu", "i.w=2.5"]).unwrap(),
        shown: true,
        around: around.clone(),
        text: Some("# A.\n\ntext\nnode n = c\n".into()),
    };
    assert_eq!(Was::parse_draft(&was.draft()).as_ref(), Ok(&was));
    let kept = Kept { graphs: vec![Was { text: None, ..was }], pose: Some(Pose { eye: [0.1, 1e30, -5.0], yaw: 1.0 / 3.0, pitch: 0.0 }), speed: Some(2.5), cap: None, want: Some(1.0), list: true, sort: mr_editor::choose::Sort { by: mr_editor::choose::By::Nodes, down: true }, hints_off: true, chain: mr_editor::chain::Chain { effects: vec![mr_editor::chain::Effect::new("some", &[("k", 0.5), ("j", -2.0)]), mr_editor::chain::Effect::new("other", &[])], refines: Some("lit".into()), ..Default::default() } };
    assert_eq!(Kept::parse(&kept.text()).as_ref(), Ok(&kept));
    // The directory is where the variable says.
    let only = |name: &'static str| move |v: &str| (v == name).then(|| "/there".into());
    assert_eq!(prefs::dir_of(only(prefs::CONFIG)), Some("/there".into()));
    fs::remove_dir_all(dir).unwrap();
}

/// The window closes though a pipeline listed is still being read (its host built, say), which may
/// take as long as it likes; what the editor keeps is written all the same.
#[test]
fn leaving_waits_for_nothing_only_read() {
    let ctx = egui::Context::default();
    let dir = config("leaving");
    let mut app = App::kept(&[], None, dir.to_path_buf(), Launch::TestThread);
    app.logic(&ctx);
    let (end, ends) = std::sync::mpsc::channel::<()>();
    let ended = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let says = ended.clone();
    app.editor.files.put(&dir.join("read.rs"), mr_editor::files::Way::Aside, move || {
        let _ = ends.recv_timeout(Duration::from_secs(5));
        says.store(true, std::sync::atomic::Ordering::Release);
        Box::new(|_: &mut mr_editor::editor::Editor| Ok(()))
    });
    app.editor.push(Command::parse("scale 1.5").unwrap());
    app.editor.push(Command::Quit);
    app.logic(&ctx);
    assert!(app.editor.leave && !ended.load(std::sync::atomic::Ordering::Acquire), "leaving waited for what is only read");
    let scales = fs::read_to_string(dir.join("scales")).unwrap();
    assert!(scales.contains("1.5"), "{scales}");
    end.send(()).unwrap();
    drop(app);
    fs::remove_dir_all(dir).unwrap();
}

/// What was kept while a pipeline was drawn as a graph reads without a word: where its boxes were,
/// that pipelines open as text, the pane of the drawing, in the centre or in a dock.
#[test]
fn what_was_kept_of_the_graph_drawn_is_read() {
    let kept = |more: &str| Kept::parse(&format!("graph spine\ncopy\n{more}shown\n"));
    assert_eq!(kept("at instance prim 10.5 -20\nfolded instance prim\nopened input view\n"), kept(""));
    assert_eq!(kept("").unwrap().graphs.len(), 1);
    assert_eq!(Kept::parse("speed 7\nopen-as-text on\n"), Kept::parse("speed 7\n"));
    // As they started then: the drawing in the centre, the text a tab.
    let d = Docks::parse("centre graph\ntabs right view text\nfront right view\n").unwrap();
    sound(&d);
    assert_eq!((d.centre, d.place(Pane::VIEW)), (Some(Pane::TEXT), Place::Group(Group::Right)));
    let d = Docks::parse("centre view\ntabs left graph text\nfront left graph\nwindow graph left\n").unwrap();
    sound(&d);
    assert_eq!((d.centre, d.place(Pane::TEXT)), (Some(Pane::VIEW), Place::Group(Group::Left)));
}

#[test]
fn drafts_are_offered_after_an_improper_end_alone() {
    let ctx = egui::Context::default();
    let dir = config("drafts");
    let file = dir.join("mine.rs");
    fs::create_dir_all(&dir).unwrap();
    fs::write(&file, common::keyed(common::pipeline_text("plain").into())).unwrap();
    let was = fs::read_to_string(&file).unwrap();
    let start = |paths: &[String]| {
        let mut app = App::kept(paths, None, dir.to_path_buf(), Launch::TestThread);
        app.logic(&ctx);
        app
    };
    let drafts = || fs::read_dir(dir.join("drafts")).map_or(0, |d| d.count());
    let mut app = start(&[file.to_string_lossy().into_owned()]);
    assert_eq!(drafts(), 0);
    let prim = spine_ids().0;
    run(&mut app, &ctx, &[format!("knob {prim} seed 3").as_str(), "new", "add-instance only tone_curve"]);
    // A pipeline's source is its text.
    let texts = |app: &App| app.editor.graphs.iter().map(|o| o.doc.code().map_or(o.doc.text(), |c| c.text.clone())).collect::<Vec<_>>();
    let edited = texts(&app);
    // While it runs, its drafts are nobody else's.
    let other = start(&[]);
    assert!(other.editor.notice.is_none() && !texts(&other).contains(&edited[0]));
    drop(other);
    // Killed: never told to leave.
    killed(app, &dir);
    let mut app = start(&[]);
    assert!(app.editor.notice.is_some() && app.editor.log.iter().any(|l| Some(&l.text) == app.editor.notice.as_ref()));
    assert_eq!(texts(&app), edited);
    assert!(app.editor.graphs.iter().all(|o| o.doc.dirty()));
    assert_eq!(app.editor.graphs[0].doc.path.as_ref().unwrap(), &file);
    assert_eq!(fs::read_to_string(&file).unwrap(), was);
    // An edit of the file, undone to it.
    run(&mut app, &ctx, &["select mine", "undo"]);
    assert!(!app.editor.graphs[0].doc.dirty());
    run(&mut app, &ctx, &["redo"]);
    // And killed again: what was taken over is this one's.
    killed(app, &dir);
    let mut app = start(&[]);
    assert_eq!(texts(&app), edited);
    assert_eq!(drafts(), 1);
    // Leaving asks, as closing a pipeline does; what is asked is answered.
    app.editor.push(Command::Quit);
    app.logic(&ctx);
    assert_eq!((app.editor.asking, app.editor.leave), (Some(Asking::Quit), false));
    run(&mut app, &ctx, &["select mine", "close"]);
    assert!(matches!(app.editor.asking, Some(Asking::Close(_))));
    let mut time = 0.0;
    let mut frame = |app: &mut App, events| {
        time += 0.1;
        painted(app, &ctx, time, events)
    };
    (0..4).for_each(|_| drop(frame(&mut app, vec![])));
    let texts = frame(&mut app, vec![]);
    assert!(["Save", "Discard", "Cancel"].iter().all(|b| texts.iter().any(|t| t.0 == *b)), "{texts:?}");
    let at = texts.iter().rfind(|t| t.0 == "Save").unwrap().1.center();
    for e in [egui::Event::PointerMoved(at), click(at, true), click(at, false)] {
        frame(&mut app, vec![e]);
    }
    frame(&mut app, vec![]);
    assert!(fs::read_to_string(&file).unwrap().contains("\"seed\", 3"));
    assert_eq!((app.editor.graphs.len(), app.editor.asking), (1, None));
    // A proper end, what is unsaved dropped: nothing is offered.
    app.editor.push(Command::Quit);
    app.logic(&ctx);
    assert_eq!(app.editor.asking, Some(Asking::Quit));
    app.editor.push(Command::Leave);
    app.logic(&ctx);
    app.logic(&ctx);
    drop(app);
    assert_eq!(drafts(), 0);
    // The new pipeline is a file of its own, opened again as it was saved.
    let app = start(&[]);
    assert!(app.editor.notice.is_none() && app.editor.graphs.iter().all(|o| !o.doc.dirty()));
    drop(app);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn tabs_are_dragged_and_every_gesture_is_listed() {
    let ctx = egui::Context::default();
    let mut app = App::new(&[], None, Launch::TestThread);
    let mut time = 0.0;
    let mut frame = |app: &mut App, events| {
        time += 0.1;
        painted(app, &ctx, time, events)
    };
    app.editor.push(Command::parse("front keys").unwrap());
    frame(&mut app, vec![]);
    let texts = frame(&mut app, vec![]);
    // Those in view; the rest is scrolled to.
    assert!(texts.iter().any(|t| t.0 == keys::SAVE.doc) && texts.iter().any(|t| t.0 == keys::SAVE.names()), "{texts:?}");
    for g in keys::ALL {
        assert!(!g.by.is_empty() && !g.doc.is_empty() && !g.names().is_empty());
    }
    // A strip rested on shows its dock until the pointer leaves.
    let shows = |texts: &[(String, egui::Rect)]| texts.iter().any(|t| t.0.starts_with("nodes (") && t.1.max.x < 400.0);
    assert!(!shows(&texts));
    frame(&mut app, vec![egui::Event::PointerMoved(egui::pos2(3.0, 300.0))]);
    let texts = (0..8).map(|_| frame(&mut app, vec![])).last().unwrap();
    assert!(shows(&texts) && app.editor.docks.collapsed(Side::Left), "{texts:?}");
    frame(&mut app, vec![egui::Event::PointerMoved(egui::pos2(500.0, 300.0))]);
    let texts = (0..3).map(|_| frame(&mut app, vec![])).last().unwrap();
    assert!(!shows(&texts));
    let keys = Pane::named("keys").unwrap();
    let mut drag = |app: &mut App, to: egui::Pos2| {
        let texts = frame(app, vec![]);
        let from = texts.iter().find(|t| t.0 == keys.label()).unwrap().1.center();
        frame(app, vec![egui::Event::PointerMoved(from)]);
        frame(app, vec![click(from, true)]);
        (1..=6).for_each(|k| drop(frame(app, vec![egui::Event::PointerMoved(from.lerp(to, k as f32 / 6.0))])));
        frame(app, vec![]);
        frame(app, vec![click(to, false)]);
        (0..3).for_each(|_| drop(frame(app, vec![])));
        app.editor.docks.place(keys)
    };
    // To the left dock's strip, the bottom's, up in the right dock, over the centre.
    assert_eq!(drag(&mut app, egui::pos2(3.0, 300.0)), Place::Group(Group::Left));
    assert_eq!(drag(&mut app, egui::pos2(500.0, 796.0)), Place::Group(Group::Bottom));
    assert_eq!(drag(&mut app, egui::pos2(1000.0, 200.0)), Place::Group(Group::Right));
    assert_eq!(drag(&mut app, egui::pos2(500.0, 300.0)), Place::Window);
    sound(&app.editor.docks);
    // Keys of the table.
    let key = |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    for (k, scale) in [(egui::Key::Plus, 1.1), (egui::Key::Minus, 1.0), (egui::Key::Minus, 0.9), (egui::Key::Num0, 1.0)] {
        frame(&mut app, vec![key(k, egui::Modifiers::COMMAND)]);
        app.logic(&ctx);
        assert_eq!(app.editor.scales.interface, scale);
    }
    frame(&mut app, vec![key(egui::Key::F11, egui::Modifiers::NONE)]);
    frame(&mut app, vec![]);
    let texts = frame(&mut app, vec![]);
    assert!(app.editor.view.fullscreen && !texts.iter().any(|t| t.0 == "cap fps"), "{texts:?}");
}

#[test]
fn a_click_on_a_mark_switches_who_sets_a_field() {
    let ctx = egui::Context::default();
    let steps = script::parse("front status\nwait compiled\npick input view").unwrap();
    let mut app = App::new(&[source("spine")], Some(Script::new(steps)), Launch::TestThread);
    let mut frame = frames(&ctx);
    let marks = |texts: &[(String, egui::Rect)], mark: &str| texts.iter().filter(|t| t.0 == mark).map(|t| t.1.center()).collect::<Vec<_>>();
    let began = Instant::now();
    let flown = loop {
        let texts = frame(&mut app, vec![]);
        let flown = marks(&texts, "✈");
        // Its code built: what is then said above the pipeline's text, the features left out, takes
        // more lines than what was said before, and moves the marks down.
        let built = texts.iter().any(|t| t.0.starts_with("runs; left out: "));
        if built && flown.len() == 6 && app.editor.compiled() && !app.editor.shown().unwrap().session.outputs().is_empty() {
            break flown;
        }
        assert!(began.elapsed() < Duration::from_secs(300), "{texts:?}");
    };
    let mut clicked = |app: &mut App, at: egui::Pos2| {
        for e in [egui::Event::PointerMoved(at), click(at, true), click(at, false)] {
            frame(app, vec![e]);
        }
        (0..3).map(|_| frame(app, vec![])).last().unwrap()
    };
    // The third, z's.
    let z = app.editor.pose.unwrap().eye[2];
    let texts = clicked(&mut app, flown[2]);
    assert_eq!((marks(&texts, "✈").len(), marks(&texts, "⛶").len()), (5, 2));
    let open = app.editor.shown().unwrap();
    let kept = open.doc.around().fields.iter().any(|f| (f.0.as_str(), f.1.as_str(), f.2) == ("view", "z", z));
    assert!(kept && !open.doc.dirty() && open.doc.around().typed == [("view".to_string(), "z".to_string())], "{:?}", open.doc.around());
    let texts = clicked(&mut app, flown[2]);
    assert_eq!(marks(&texts, "✈").len(), 6);
    assert!(app.editor.shown().unwrap().doc.around().typed.is_empty());
}

/// The document of the editor: the files of its folder, one after the other.
fn reference() -> String {
    let folder = fs::read_dir(format!("{ROOT}/docs/editor")).unwrap();
    let mut files: Vec<_> = folder.map(|f| f.unwrap().path()).collect();
    files.sort();
    files.iter().map(|f| fs::read_to_string(f).unwrap()).collect()
}

#[test]
fn the_document_names_every_pane_key_and_command() {
    let text = reference();
    let lines: Vec<&str> = text.lines().collect();
    let has = |line: String| assert!(lines.contains(&line.as_str()), "docs/editor/ lacks: {line}");
    for p in Pane::all() {
        let about = p.about();
        assert!(lines.iter().any(|l| l.starts_with(&format!("| {} | ", about.title))), "no row of pane {}", about.title);
        assert!(text.contains(about.doc), "pane {}: {}", about.title, about.doc);
    }
    for g in keys::ALL {
        let runs = g.runs.iter().map(|r| format!("`{r}`")).collect::<Vec<_>>().join(", ");
        has(format!("| {} | {} | {runs} |", g.names(), g.doc));
        g.runs.iter().for_each(|r| assert!(script::COMMANDS.iter().any(|c| c.0 == *r), "{}: no command {r}", g.doc));
    }
    // The table of marks is the generated one, whole: same rows, same order, no other.
    let generated = mr_editor::explain::table();
    let at = lines.iter().position(|l| *l == "| Mark | Means |").expect("docs/editor/ has no table of marks");
    let held = lines[at..].iter().take_while(|l| l.starts_with('|')).copied().collect::<Vec<_>>().join("\n");
    assert_eq!(held, generated, "docs/editor/'s table of marks is not the generated one; paste:\n{generated}\n");
    // Every command the text form shows is in the table, and the table has no other.
    let shown: std::collections::BTreeSet<&str> = documented().iter().map(|l| l.split(' ').next().unwrap().to_string()).map(|s| &*Box::leak(s.into_boxed_str())).collect();
    let table: std::collections::BTreeSet<&str> = script::COMMANDS.iter().map(|c| c.0).collect();
    assert_eq!(shown, table);
    for (name, args, does) in script::COMMANDS {
        let args = if args.is_empty() { String::new() } else { format!("`{args}`") };
        has(format!("| `{name}` | {args} | {does} |"));
    }
}

/// A knob with named modes takes a mode's name wherever a value is read: the script's `knob`
/// command; one that is none of its modes is refused naming them.
#[test]
fn a_knob_takes_the_name_of_a_mode_as_well_as_its_number() {
    let g = mr_testing::pipeline_fed("faces.rs");
    let by_number = edited(&g, "knob exposed update 0");
    assert_eq!(edited(&g, "knob exposed update rebuild"), by_number);
    let pipeline_code = by_number.to_string();
    assert!(pipeline_code.contains(r#"s.instance("exposed_faces").named("exposed").knob("update", 0)"#), "{pipeline_code}");
    let Command::Edit(_, e) = Command::parse("knob exposed update bogus").unwrap() else { panic!() };
    let said = apply(&Content { header: String::new(), graph: g }, &e).unwrap_err();
    assert!(said.contains("`bogus`") && said.contains("patch = 1") && said.contains("rebuild = 0"), "{said}");
}

/// The chooser lists the shipped pipelines wherever the editor runs (here: in its crate).
#[test]
fn the_shipped_pipelines_are_chosen_from_another_directory() {
    let e = App::new(&[], None, Launch::TestThread).editor;
    let groups = choose::groups(&e.offer(""), &Choice::File { beside: false });
    let listed: Vec<String> = groups.into_iter().find(|g| g.name == "shipped").unwrap().entries.into_iter().map(|e| e.key).collect();
    let listed: Vec<&str> = listed.iter().map(|k| k.strip_prefix(choose::COPY).unwrap()).collect();
    assert_eq!(listed.len(), shipped().len());
    for path in &listed {
        mr_editor::doc::Document::open(path).unwrap();
    }
}

/// Of nodes placed as Rust values: added, bound, marked, unbound, changed and removed.
#[test]
fn a_node_placed_as_a_rust_value_is_edited_as_one() {
    use mr_core::source::Call as Api;
    use mr_editor::splice::{Refused, Source, Splice, Value, made};
    const TYPED: &str = r#"impl Build for Renderer {
    fn build(&self, s: &Pipeline) {
        let view = s.input("sight").named("view");
        let cam = s.own_instance("eye_maker", eye).named("cam");
        let prim = s.add(QueryHits::Primary).named("prim").view(view);
        let shade = s.add(Shading::FaceShade).named("shade")
            .hits(prim.hits.late())
            .view(view);
        prim.camera(cam.out(Out::lens)).query(cam.out(Out::walk));
        cam.read(In::at, view);
    }
}
"#;
    let at = |text: &str, what: &str, skip: usize| text.find(what).unwrap_or_else(|| panic!("no {what}")) + skip;
    let s = Source::read(TYPED).unwrap();
    let after = |splices: Result<Vec<Splice>, Refused>| {
        let text = made(TYPED, splices.unwrap()).0;
        Source::read(&text).unwrap();
        text
    };
    let last = |line: &str| TYPED.replaced("    }\n}\n", &format!("        {line}\n    }}\n}}\n"));
    let change = |a: &str, b: &str| TYPED.replaced(a, b);
    let [view, cam, prim, shade] = ["input(", "own_instance(", "add(QueryHits::Primary", "add(Shading::FaceShade"].map(|n| at(TYPED, n, 0));
    let [hits, camera, query] = ["hits(prim", "camera(", "query("].map(|n| at(TYPED, n, 0));
    // Added as a value; where its node is none, refused.
    assert_eq!(after(s.add_instance("primary", None, "more")), last("let more = s.add(mr_parts::parts::QueryHits::Primary).named(\"more\");"));
    assert!(s.add_instance("tint_maker", None, "more").unwrap_err().1.contains("`tint_maker` is no node instance of the library"));
    // Bound: each end as its node was placed.
    assert_eq!(after(s.bind(shade, "materials", view, None)), last("shade.materials(view);"));
    assert_eq!(after(s.bind(shade, "hits", prim, Some("hits"))), last("shade.hits(prim.hits);"));
    // An input its type does not name: refused. One of the pipeline's own node: by its role.
    assert!(s.bind(shade, "own", prim, Some("hits")).unwrap_err().1.contains("names no `own`"));
    assert_eq!(after(s.bind(cam, "at", prim, Some("hits"))), last("cam.read(In::at, prim.hits);"));
    assert_eq!(after(s.add_output(prim, Some("hits"), "o")), last("s.output(prim.hits).named(\"o\");"));
    // Marked, on the value read: added, there already, taken out.
    assert_eq!(after(s.set(query, None, Api::Late, None, Some(&Value::Nothing))), change("out(Out::walk)", "out(Out::walk).late()"));
    assert_eq!(s.set(hits, None, Api::Late, None, Some(&Value::Nothing)).unwrap(), vec![]);
    assert_eq!(after(s.set(hits, None, Api::Late, None, None)), change(".late()", ""));
    assert_eq!(after(s.set(hits, None, Api::Observe, None, Some(&Value::Word("o".into())))), change(".late()", ".late().observe(\"o\")"));
    assert_eq!(after(s.add_gate(hits)), change(".late()", ".late().gate(mr_core::pipeline::Gate::default())"));
    // Unbound: the call alone, or the statement holding nothing else.
    assert_eq!(after(s.unbind(hits)), change("\n            .hits(prim.hits.late())", ""));
    assert_eq!(after(s.unbind(camera)), change(".camera(cam.out(Out::lens))", ""));
    let text = after(s.unbind(camera));
    let left = Source::read(&text).unwrap();
    let text = made(&text, left.unbind(at(&text, "query(", 0)).unwrap()).0;
    assert_eq!(text, change("        prim.camera(cam.out(Out::lens)).query(cam.out(Out::walk));\n", ""));
    // Its node changed to another that is a value; to none, refused at its line.
    assert_eq!(after(s.argument(prim, "pixel_rays")), change("add(QueryHits::Primary)", "add(mr_parts::parts::QueryHits::PixelRays)"));
    // To one of another node type: refused where it reads or gives what that has not, or is
    // handed on itself; done where all it does the other has too.
    assert_eq!(s.argument(prim, "face_shade").map_err(|r| (r.0, r.1.contains("`hits`"))), Err((7, true)));
    assert_eq!(s.argument(shade, "primary").map_err(|r| (r.0, r.1.contains("`hits`"))), Err((7, true)));
    let few = |rest: &str| format!("fn f(s: &Pipeline) {{\n    let view = s.input(\"sight\");\n    let a = s.add(QueryHits::Primary).view(view);\n    {rest}\n}}\n");
    let to = |text: &str| Source::read(text).unwrap().argument(at(text, "add(", 0), "face_shade");
    let plain = few("a.knob(\"some_knob\", 5);");
    assert_eq!(made(&plain, to(&plain).unwrap()).0, plain.replaced("add(QueryHits::Primary)", "add(mr_parts::parts::Shading::FaceShade)"));
    for handed in ["other(a);", "let b = a;", "a.view(view)", "let b = a.view(view);"] {
        assert_eq!(to(&few(handed)).unwrap_err().0, 4, "{handed}");
    }
    let (line, why) = s.argument(prim, "tint_maker").unwrap_err();
    assert!(line == 5 && why.contains("`tint_maker` is no node instance of the library"), "{line}: {why}");
    // A knob on the node, not on what it reads.
    assert_eq!(after(s.set(prim, None, Api::Knob, Some("some_knob"), Some(&Value::Number(5.0)))), change(".view(view);", ".view(view).knob(\"some_knob\", 5);"));
    // Removed with its edges: its own statement, the statement of its reads, the call reading it.
    let own = at(TYPED, "view(view);", 0);
    let gone = change("        let prim = s.add(QueryHits::Primary).named(\"prim\").view(view);\n", "");
    let gone = gone.replaced("\n            .hits(prim.hits.late())", "").replaced("        prim.camera(cam.out(Out::lens)).query(cam.out(Out::walk));\n", "");
    assert_eq!(after(s.remove(prim, &[own, hits, camera, query])), gone);
}

/// A pipeline's code placing node instances as Rust values, edited by commands (a node instance
/// added, its node changed, bound, an edge marked late, one unbound), builds the pipeline shown.
#[test]
fn a_pipeline_of_typed_nodes_edited_builds_what_was_shown() {
    let dir = config("typed");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("typed.rs");
    fs::write(&file, common::pipeline_text("plain")).unwrap();
    let mut doc = Document::open(&file).unwrap();
    assert_eq!(doc.graph(), &mr_testing::handed(mr_testing::unasked("plain")));
    let edge = |from: End, to: End| EdgeId { from, to };
    let world = |port: &str| edge(end("world", mr_core::pipeline::INPUT_PORT), end("more", port));
    let hits = edge(end("prim", "hits"), end("more", "hits"));
    let view = |instance: &str| edge(end("view", mr_core::pipeline::INPUT_PORT), end(instance, "view"));
    for e in [
        Edit::AddInstance { id: "more".into(), node: "primary".into() },
        Edit::SetNode { id: "more".into(), node: "face_shade".into() },
        Edit::Bind(hits.clone()),
        Edit::Bind(world("materials")),
        Edit::Bind(world("lights")),
        Edit::Bind(world("sky")),
        Edit::Bind(view("more")),
        Edit::SetTiming { edge: hits, timing: Timing::Late },
        Edit::Unbind(view("shade")),
        Edit::Unbind(edge(end("world", mr_core::pipeline::INPUT_PORT), end("shade", "materials"))),
    ] {
        doc.edit(&e).unwrap_or_else(|why| panic!("{e:?}: {why}"));
    }
    let text = doc.text();
    for line in ["let more = s.add(mr_parts::parts::Shading::FaceShade).named(\"more\");", "more.hits(prim.hits.late());", "shade.hits(prim.hits);", "shade.sky(world);"] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert!(!text.contains("shade.materials("), "{text}");
    let of = |g: &BuiltPipeline| {
        let mut instances: Vec<_> = g.instances.iter().map(|n| (n.id.clone(), n.node.clone())).collect();
        let mut edges: Vec<_> = g.edges.iter().map(|e| (e.to.to_string(), e.from.to_string(), Timing::of(e) == Timing::Late)).collect();
        instances.sort();
        edges.sort();
        (instances, edges)
    };
    let shown = of(doc.graph());
    fs::write(&file, &text).unwrap();
    let built = Document::open(&file).unwrap();
    assert_eq!(of(built.graph()), shown, "{text}");
}

/// In a pipeline placing node instances as Rust values, a node instance's node changed to one of
/// another node type, by its command, keeps the calls of the inputs and outputs both types have, by
/// name and edge type, and takes out the rest, each said in the log: the source made builds the
/// pipeline the document shows. One that would not build is refused with the reason, the source as
/// it was. Undone, the text is the one before.
#[test]
fn a_node_of_another_node_type_leaves_a_source_that_builds() {
    let dir = config("other-type");
    fs::create_dir_all(&dir).unwrap();
    let text = common::pipeline_text("spine");
    let image = "        s.output(shade.colour).named(\"image\");\n";
    let more = [
        "        let dim = s.add(mr_parts::parts::Tone::Vignette).named(\"dim\").knob(\"strength\", 0.5);",
        "        let last = s.add(mr_parts::parts::Tone::Vignette).named(\"last\")",
        "            .colour(dim.colour)",
        "            .view(view);",
        "        dim.view(view).colour(shade.colour.late());",
        "        s.output(dim.colour).named(\"image\");",
        "        s.output(last.colour).named(\"last\");",
        "        s.output(prim.hits).named(\"hits\");",
    ];
    assert!(text.contains(image) && text.contains("s.add(VolumeQuery::Dda)"));
    let text = text.replaced(image, &(more.join("\n") + "\n"));
    let file = dir.join("other.rs");
    fs::write(&file, &text).unwrap();
    let mut app = App::new(&[file.display().to_string()], None, Launch::TestThread);
    app.editor.settle();
    let shown = |app: &App| app.editor.shown().unwrap().doc.graph().clone();
    let texts = |app: &App| app.editor.shown().unwrap().doc.text();
    assert_eq!(texts(&app), text);
    let line = |what: &str| text.lines().position(|l| l.contains(what)).unwrap() + 1;

    // Shown by an output: nothing carries `hits`, and an output is not taken out unasked.
    let before = shown(&app);
    app.editor.push(Command::parse("node prim face_shade").unwrap());
    let refused = app.editor.frame().join("\n");
    assert!(refused.contains(&format!("other.rs:{}: ", line("s.output(prim.hits)"))) && refused.contains("`hits`"), "{refused}");
    assert_eq!((texts(&app), shown(&app)), (text.clone(), before));

    // An output of the same name and another edge type: what reads it as the one it was is taken
    // out of its chain, what takes any stays. An input gone: its statement.
    step(&mut app, "node dim dither");
    step(&mut app, "node walk cell_walk");
    let now = texts(&app);
    let made = text
        .replaced("s.add(mr_parts::parts::Tone::Vignette).named(\"dim\").knob(\"strength\", 0.5)", "s.add(mr_parts::parts::Quantised::Dither).named(\"dim\")")
        .replaced("\n            .colour(dim.colour)", "")
        .replaced("s.add(VolumeQuery::Dda)", "s.add(mr_parts::parts::ChangesQuery::CellWalk)")
        .replaced("        walk.volume(store.volume);\n", "");
    assert_eq!(now, made);
    for gone in ["`dim.colour -> last.colour`", "`strength=0.5`", "`store.volume -> walk.volume`"] {
        assert!(app.editor.log.iter().any(|l| l.text.contains(gone) && l.text.contains("was not kept")), "{gone}");
    }
    fs::write(&file, &now).unwrap();
    let built = Document::open(&file).unwrap_or_else(|why| panic!("{why}\n{now}"));
    let of = |g: &BuiltPipeline| {
        let g = sorted(g);
        let instances: Vec<_> = g.instances.iter().map(|n| (n.id.clone(), n.node.clone(), n.knobs.clone())).collect();
        let edges: Vec<_> = g.edges.iter().map(|e| (id(e).to_string(), Timing::of(e) == Timing::Late)).collect();
        (instances, edges, g.outputs)
    };
    assert_eq!(of(built.graph()), of(&shown(&app)), "{now}");
}

/// A node without an optional input its pipeline's code connects, put there live by its command,
/// leaves the edge in the pipeline and the source, whose text changes in the node's name alone, and
/// builds; the edge is said to stand unread, as no fault, and what only it reads does not run. The
/// node put back reads it again, its source the first byte for byte.
#[test]
fn an_edge_waits_unread_for_a_node_having_its_input() {
    let dir = config("unread");
    fs::create_dir_all(&dir).unwrap();
    let text = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../graphs/mesh-copies.rs")).unwrap();
    let text = text.replaced("s.add(TrianglesQuery::TriangleBvh)", "s.add(mr_parts::parts::TrianglesQuery::TriangleBvh)").replaced(" TrianglesQuery,", "");
    assert!(text.contains("s.add(mr_parts::parts::TrianglesQuery::TriangleBvh)"));
    let file = dir.join("unread.rs");
    fs::write(&file, &text).unwrap();
    let mut app = App::new(&[file.display().to_string()], None, Launch::TestThread);
    app.editor.settle();
    let edge = EdgeId { from: end("copies", "value"), to: end("tris", "instances") };
    let first = app.editor.shown().unwrap().doc.graph().clone();
    let look = |app: &App| {
        let open = app.editor.shown().unwrap();
        assert!(open.session.reasons().is_empty(), "{:?}", open.session.reasons());
        assert_eq!(open.doc.graph().edges, first.edges);
        let status = open.session.status().expect("it runs");
        let said = mr_editor::explain::item(&app.editor, open, &Item::Edge(edge.clone())).join("\n");
        (open.doc.text(), status.edge_shown(&edge.to_string()).is_some(), said.contains("stands unread"))
    };
    let runs = |e: &Editor| {
        let open = e.shown().unwrap();
        assert!(!matches!(open.running(), Some(Running::Broken(_) | Running::Unbuilt(_))), "{:?}", open.session.reasons());
        open.running() == Some(Running::AsShown) && open.session.status().is_some()
    };
    let run = |app: &mut App| until_shown(&mut app.editor, [64, 40], "it runs", runs);
    run(&mut app);
    assert_eq!(look(&app), (text.clone(), true, false));

    step(&mut app, "node tris triangle_query");
    step(&mut app, "save");
    run(&mut app);
    let (now, read, unread) = look(&app);
    assert_eq!(now, text.replaced("TriangleBvh", "TriangleQuery"));
    assert_eq!((read, unread), (false, true));
    assert!(!app.editor.log.iter().any(|l| l.text.contains("was not kept")));
    let open = app.editor.shown().unwrap();
    let instance = open.doc.graph().instances.iter().find(|n| n.id == "tris").unwrap();
    let about = app.editor.library.instance(open.doc.graph(), instance);
    assert!(about.inputs.iter().any(|p| p.name == "instances" && p.declared), "no fault of the port");
    assert_eq!(fs::read_to_string(&file).unwrap(), now);

    step(&mut app, "node tris triangle_bvh");
    step(&mut app, "save");
    run(&mut app);
    assert_eq!(look(&app), (text.clone(), true, false));
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
}

/// A shipped renderer, a Rust program, is listed by its name and opens, by its name and by its
/// pipeline's file, as a copy of the pipeline it builds, its text the pipeline's: saving never
/// writes it nor any Rust program, and asks for a file. One the editor was not built with
/// opens through its host as the pipeline it builds.
#[test]
fn a_rust_pipeline_opens_as_the_pipeline_it_builds() {
    let ctx = egui::Context::default();
    let mut app = App::new(&[], None, Launch::TestThread);
    let choice = Choice::File { beside: false };
    let groups = choose::groups(&app.editor.offer(""), &choice);
    let listed = groups.into_iter().find(|g| g.name == "shipped").unwrap().entries;
    assert_eq!(listed.len(), mr_parts::pipelines().len());
    let entry = listed.iter().find(|e| e.text == "spine").unwrap();
    let picked = choose::pick(&app.editor.offer(""), &choice, &entry.key).unwrap();
    assert!(matches!(&picked.commands[..], [Command::OpenCopy(at)] if at == "spine"), "{}", entry.key);
    let file = format!("{ROOT}/crates/mr-parts/pipelines/spine.rs");
    let before = fs::read_to_string(&file).unwrap();
    for (how, at) in [("open", "spine"), ("open-copy", "spine"), ("open", &file), ("open-copy", &file)] {
        run(&mut app, &ctx, &[&format!("{how} {at}")]);
        let doc = &app.editor.shown().unwrap().doc;
        assert_eq!((doc.graph(), doc.path.as_ref(), doc.dirty()), (&mr_testing::unasked("spine"), None, false), "{how} {at}");
        assert_eq!((doc.from.as_deref(), doc.name().as_str()), (Some(std::path::Path::new(at)), "spine (copy)"));
        assert_eq!(doc.text(), mr_testing::pipeline_code("spine").text);
        assert!(doc.content().description().starts_with("The spine: "));
        run(&mut app, &ctx, &["save"]);
        assert!(app.editor.refused.is_some());
        for to in ["spine", &file] {
            run(&mut app, &ctx, &[&format!("save-as {to}")]);
            assert!(app.editor.refused.as_ref().is_some_and(|r| r.contains("never")), "{:?}", app.editor.refused);
        }
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    assert!(!std::path::Path::new("spine").exists());
    let dir = config("pipeline");
    fs::create_dir_all(&dir).unwrap();
    let other = dir.join("other.rs");
    fs::write(&other, before + "// changed\n").unwrap();
    let opened = Document::open(&other).unwrap();
    assert_eq!(opened.graph(), &mr_testing::unasked("spine"), "a source not built in opens through its host");
}

/// A shipped renderer opened is there again the next time, still a copy of it, and is saved as
/// no file but a pipeline's source (what an edit of it makes: the hosted tests).
#[test]
fn a_shipped_renderer_opened_is_kept_as_a_copy() {
    let ctx = egui::Context::default();
    let dir = config("shipped-kept");
    let mut app = App::kept(&["spine".into(), "faces".into()], None, dir.to_path_buf(), Launch::TestThread);
    run(&mut app, &ctx, &["select spine (copy)"]);
    assert_eq!(app.editor.shown().unwrap().doc.graph(), &mr_testing::unasked("spine"));
    killed(app, &dir);
    let mut app = App::kept(&[], None, dir.to_path_buf(), Launch::TestThread);
    run(&mut app, &ctx, &[]);
    let found: Vec<_> = app.editor.graphs.iter().map(|o| (o.doc.from.clone(), o.doc.path.clone(), o.doc.graph().clone())).collect();
    assert_eq!(found, [(Some("spine".into()), None, mr_testing::unasked("spine")), (Some("faces".into()), None, mr_testing::unasked("faces"))]);
    assert!(app.editor.recent.contains(&PathBuf::from("spine")), "{:?}", app.editor.recent);
    let mine = dir.join("mine.txt");
    run(&mut app, &ctx, &["select spine (copy)", &format!("save-as {}", mine.display())]);
    assert!(app.editor.refused.as_ref().is_some_and(|r| r.contains(".rs")), "{:?}", app.editor.refused);
    assert!(!mine.exists());
}

/// A pipeline opened as a copy has no file: `save` is refused, `save-as` onto the file read too
/// (the file stays as it was), another place is written and is its file from then on. In the
/// chooser the shipped pipelines open as copies, every one listed; 📄 Copy opens any as one.
#[test]
fn a_copy_never_writes_the_file_it_was_read_from() {
    let ctx = egui::Context::default();
    let dir = config("copy");
    fs::create_dir_all(&dir).unwrap();
    let file = PathBuf::from(source("spine"));
    let before = fs::read_to_string(&file).unwrap();
    let mut app = App::kept(&[], None, dir.join("config"), Launch::TestThread);
    run(&mut app, &ctx, &[&format!("open-copy {}", file.display())]);
    let doc = &app.editor.shown().unwrap().doc;
    let name = format!("{} (copy)", file.file_stem().unwrap().to_string_lossy());
    assert_eq!((doc.path.as_ref(), doc.name()), (None, name));
    run(&mut app, &ctx, &["add-instance only tone_curve"]);
    run(&mut app, &ctx, &["save"]);
    assert!(app.editor.refused.is_some());
    run(&mut app, &ctx, &[&format!("save-as {}", file.display())]);
    assert!(app.editor.refused.as_ref().is_some_and(|r| r.contains("never writes")), "{:?}", app.editor.refused);
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    let elsewhere = dir.join("elsewhere.rs");
    run(&mut app, &ctx, &[&format!("save-as {}", elsewhere.display())]);
    let doc = &app.editor.shown().unwrap().doc;
    assert_eq!((doc.path.as_ref(), doc.from.as_ref(), doc.name().as_str()), (Some(&elsewhere), None, "elsewhere"));
    assert!(elsewhere.exists() && !doc.dirty());
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    let e = &app.editor;
    let groups = choose::groups(&e.offer(""), &Choice::File { beside: false });
    let basic = groups.into_iter().find(|g| g.name == "shipped").unwrap().entries;
    assert_eq!(basic.len(), shipped().len());
    for entry in &basic {
        let picked = choose::pick(&e.offer(""), &Choice::File { beside: false }, &entry.key).unwrap();
        assert!(matches!(&picked.commands[..], [Command::OpenCopy(p)] if Document::open(p).is_ok()), "{}", entry.key);
    }
    let copies = choose::groups(&e.offer(""), &Choice::Copy);
    let key = &copies.iter().find(|g| g.name == "shipped").unwrap().entries[0].key;
    let picked = choose::pick(&e.offer(""), &Choice::Copy, key).unwrap();
    assert!(matches!(&picked.commands[..], [Command::OpenCopy(p)] if p == key));
}

/// A copy of a source file of the user's own is a copy the next time too: of no file, with the
/// text typed into it, and saving never writes the file read.
#[test]
fn a_copy_of_ones_own_source_is_kept_as_a_copy() {
    let ctx = egui::Context::default();
    let dir = config("own-copy");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("mine.rs");
    fs::write(&file, common::pipeline_text("spine")).unwrap();
    let before = fs::read_to_string(&file).unwrap();
    let start = || {
        let mut app = App::kept(&[], None, dir.join("config"), Launch::TestThread);
        run(&mut app, &ctx, &[]);
        app
    };
    let found = |app: &App| {
        let doc = &app.editor.shown().unwrap().doc;
        (doc.path.clone(), doc.from.clone(), doc.text())
    };
    let mut app = start();
    run(&mut app, &ctx, &[&format!("open-copy {}", file.display())]);
    app.editor.push(Command::Quit);
    app.logic(&ctx);
    drop(app);
    let mut app = start();
    assert_eq!(found(&app), (None, Some(file.clone()), before.clone()));
    let typed = format!("{before}// typed\n");
    app.editor.push(Command::Code(Which::Shown, mr_editor::doc::Typing::Text(typed.clone())));
    run(&mut app, &ctx, &[]);
    killed(app, &dir.join("config"));
    let mut app = start();
    assert_eq!(found(&app), (None, Some(file.clone()), typed));
    run(&mut app, &ctx, &["save"]);
    assert!(app.editor.refused.is_some());
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    drop(app);
    fs::remove_dir_all(dir).unwrap();
}

/// The scores recorded are read wherever the editor runs (here: in its crate, where no
/// `records/` lies).
#[test]
fn the_scores_recorded_are_read_from_another_directory() {
    assert!(!std::path::Path::new("records").exists());
    let at = Instant::now();
    let scores = mr_editor::catalogue::Scores::load();
    println!("scores read in {:?}", at.elapsed());
    let any = fs::read_dir(format!("{ROOT}/records/node-scores")).unwrap().flatten().find_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().into_owned()));
    let node = any.expect("a node scored");
    assert!(scores.of(&node).is_ok_and(|s| !s.is_empty()), "{node}");
}

#[test]
fn a_node_the_library_refuses_says_why_in_the_chooser_and_at_its_node_instance() {
    // Another node of the node type of the spine's walk, its metadata fitting no form; not the
    // walk's reference, without which the walk is refused too.
    let g = pipeline_fed("spine");
    let walk = mr_testing::walk(&g).clone();
    let mut lib = mr_parts::library();
    let of = |c: &str| mr_core::meta::type_of(&lib, &lib.node(c).unwrap()).map(|t| t.0);
    let reference = lib.node(&walk.node).unwrap().tested;
    let at = lib.nodes().iter().position(|c| c.0 != walk.node && Some(c.0) != reference && of(c.0).is_some() && of(c.0) == of(&walk.node)).unwrap();
    let (misfit, make) = lib.nodes()[at].clone();
    lib.nodes_mut()[at].1 = mr_core::node_maker(move || mr_core::Node { meta: &[("no_such_field", "x")], ..make() });
    let why = mr_core::meta::refusal(&lib, misfit, &lib.node(misfit).unwrap()).unwrap();
    let described = Described::new(&lib);
    assert_eq!(described.node(misfit).unwrap().refused.as_ref(), Some(&why));
    assert_eq!(described.node(&walk.node).unwrap().refused, None);
    let entries: Vec<_> = choose::nodes(&described, None, &|_| None).into_iter().flat_map(|g| g.entries).collect();
    assert_eq!(entries.iter().find(|e| e.key == misfit).unwrap().no.as_ref(), Some(&why));
    assert!(entries.iter().find(|e| e.key == walk.node).unwrap().no.is_none());
    // A node of it: the reason is at the node, and at no other.
    let mut e = Editor::launched(Launch::TestThread);
    e.library = described;
    common::make(&mut e, &["new", &format!("add-instance odd {misfit}"), &format!("add-instance plain {}", walk.node)]);
    let at = |id: &str| mr_editor::explain::reasons(&e.library, e.shown().unwrap(), &Item::NodeInstance(id.into()));
    assert!(at("odd").contains(&why), "{:?}", at("odd"));
    assert!(!at("plain").contains(&why));
}

#[test]
fn the_window_opens_at_a_share_of_its_screen_unless_a_size_is_kept() {
    use mr_editor::{SCREEN_SHARE, starting_size};
    for m in [egui::vec2(1920.0, 1080.0), egui::vec2(1280.0, 720.0), egui::vec2(3840.0, 2160.0), egui::vec2(801.5, 600.0)] {
        let s = starting_size(m);
        assert!(s.x <= m.x && s.y <= m.y && (m * SCREEN_SHARE - s).max_elem() < 1.0, "{m:?} {s:?}");
    }
    assert_eq!(starting_size(egui::vec2(1920.0, 1080.0)), egui::vec2(1536.0, 864.0));
    // Told once the screen's size is known; never when a size is kept.
    let sized = |from_screen: bool| {
        let ctx = egui::Context::default();
        let mut app = App::new(&[], None, Launch::TestThread);
        app.sized_from_screen = from_screen;
        let mut told = vec![];
        for monitor in [None, Some(egui::vec2(2000.0, 1000.0)), Some(egui::vec2(2000.0, 1000.0))] {
            let mut input = egui::RawInput::default();
            input.viewports.entry(egui::ViewportId::ROOT).or_default().monitor_size = monitor;
            ctx.begin_pass(input);
            app.logic(&ctx);
            let out = ctx.end_pass();
            let commands = out.viewport_output.get(&egui::ViewportId::ROOT).map_or(vec![], |v| v.commands.clone());
            told.extend(commands.into_iter().filter_map(|c| match c {
                egui::ViewportCommand::InnerSize(s) => Some(s),
                _ => None,
            }));
            out.drop_without_applying_deltas();
        }
        told
    };
    assert_eq!(sized(true), vec![egui::vec2(1600.0, 800.0)]);
    assert_eq!(sized(false), vec![]);
}

/// A pipeline's source that does not build: its head comment read, no host made.
#[cfg(unix)]
const HELD: &str = "//! Held.\nnot a pipeline\n";

/// Not text: a file that does not read.
#[cfg(unix)]
const UNREAD: &[u8] = &[0xff, 0xfe, 0xfd];

/// Set where this test binary was started again as another run of the tests.
#[cfg(unix)]
const SECOND_RUN: &str = "MR_PIPE_SECOND_RUN";

/// Two runs of one test in one tree have pipes of their own: one begun while the other's reader
/// stands waiting takes nothing from it, and what is served then reaches that reader.
#[cfg(unix)]
#[test]
fn a_second_run_of_a_test_leaves_the_pipes_of_the_first_alone() {
    let held = Pipe::new("held.rs");
    if std::env::var(SECOND_RUN).is_ok() {
        return;
    }
    // Which pipe it is: one made anew at its path is another, made later.
    let which = || fs::metadata(held.path()).map(|m| { use std::os::unix::fs::MetadataExt; (m.ino(), m.ctime(), m.ctime_nsec()) }).ok();
    let (path, before) = (held.path().to_path_buf(), which());
    let reader = std::thread::spawn(move || fs::read_to_string(path));
    let name = mr_testing::test_name(module_path!(), "a_second_run_of_a_test_leaves_the_pipes_of_the_first_alone");
    let second = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", &name]).env(SECOND_RUN, "1").output().unwrap();
    assert!(second.status.success() && String::from_utf8_lossy(&second.stdout).contains("1 passed"), "{second:?}");
    assert!(before.is_some() && which() == before, "the pipe its reader waits at is gone, or another");
    held.serve(HELD);
    assert_eq!(reader.join().unwrap().unwrap(), HELD);
}

/// A reader is given the text once, however long it takes to come to the end: here longer than
/// any pause the pipe's writer could make.
#[cfg(unix)]
#[test]
fn a_slow_reader_of_a_served_pipe_reads_the_text_once() {
    let held = Pipe::new("slow");
    held.serve(HELD);
    let mut reader = fs::File::open(held.path()).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let mut read = String::new();
    std::io::Read::read_to_string(&mut reader, &mut read).unwrap();
    assert_eq!(read, HELD);
}

/// An end of a pipe whose other never comes stands no longer than the pipe allows, and the test
/// is told what it waited for: one who reads what nobody writes, who writes what nobody reads,
/// and the test that never comes with its own end.
#[cfg(unix)]
#[test]
fn an_end_of_a_pipe_left_alone_fails_its_test_by_what_it_waited_for() {
    let dir = own_dir();
    let short = |name: &str| Pipe::watched(Pipe::made(dir.join(name)), Duration::from_millis(500));
    let said = |what: Box<dyn FnOnce() + '_>| *std::panic::catch_unwind(std::panic::AssertUnwindSafe(what)).unwrap_err().downcast::<String>().unwrap();
    let unwritten = short("unwritten");
    let why = said(Box::new(|| _ = unwritten.read()));
    assert!(why.contains("unwritten: waited in vain for a writer"), "{why}");
    said(Box::new(|| drop(unwritten)));
    let unread = short("unread");
    unread.serve(HELD);
    let why = said(Box::new(|| drop(unread)));
    assert!(why.contains("unread: waited in vain for a reader"), "{why}");
    let left = short("left");
    let path = left.path().to_path_buf();
    // Read by the code under test, which the test waits for and never serves.
    let read = std::thread::spawn(move || fs::read(path)).join().unwrap();
    assert!(read.is_err() || read.is_ok_and(|r| r.is_empty()));
    let why = said(Box::new(|| drop(left)));
    assert!(why.contains("left: waited in vain for the test to come with its end"), "{why}");
}

#[cfg(unix)]
#[test]
fn a_pipeline_is_read_off_the_ui_thread_and_what_follows_waits_for_it() {
    let held = Pipe::new("held.rs");
    let mut e = Editor::launched(Launch::TestThread);
    for line in [format!("open {}", held.path().display()), "new".into()] {
        e.push(Command::parse(&line).unwrap());
    }
    // Frames go on while nobody writes the file; the command after the open waits for it.
    let refused: Vec<String> = (0..20).flat_map(|_| e.frame()).collect();
    let (opened, words) = (e.graphs.len(), e.files.words());
    // Written before any assertion: one that fails with the read held ends only as the pipe gives up.
    held.serve(HELD);
    assert!(refused.is_empty() && opened == 0, "{refused:?}");
    assert_eq!(words, ["reading held.rs"]);
    assert!(e.settle().is_empty());
    assert_eq!(e.graphs.iter().map(|o| o.doc.name()).collect::<Vec<_>>(), ["held", "new"]);
    assert!(e.files.words().is_empty() && e.files.given == 1);
    // A file that does not read is refused once read, as a command is.
    let bad = Pipe::new("bad.rs");
    e.push(Command::parse(&format!("open {}", bad.path().display())).unwrap());
    let first = e.frame();
    bad.serve(UNREAD);
    assert!(first.is_empty());
    let refused = e.settle();
    assert!(refused.len() == 1 && refused[0].contains("bad.rs"), "{refused:?}");
    assert_eq!(e.refused.as_ref(), Some(&refused[0]));
    assert_eq!(e.graphs.len(), 2);
}

#[cfg(unix)]
#[test]
fn a_save_writes_the_pipeline_as_asked_off_the_ui_thread_and_an_edit_meanwhile_stays_unsaved() {
    let file = own_dir().file("saved.rs");
    let mut e = Editor::launched(Launch::TestThread);
    e.push(Command::parse(&format!("new {}", file.display())).unwrap());
    assert!(e.settle().is_empty());
    // Its build ended: one still reading the file would read the pipe in the test's place, and
    // both would then wait for a writer, the build holding every other build's lock.
    while !e.compiled() {
        assert!(e.frame().is_empty());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let asked = e.graphs[0].doc.text();
    // The file becomes a pipe: the save is held until the test reads it. The pipe takes the
    // file's time and its place in one step: the pipeline's watch, which goes by the time, would
    // else read the pipe and build from it, taking what the save writes in the test's place.
    let held = Pipe::over(&file);
    for line in ["add-instance a tone_curve", "save"] {
        e.push(Command::parse(line).unwrap());
    }
    let first = e.frame();
    let saved_at = e.graphs[0].doc.text();
    // An edit while it is written is made at once; closing, which asks whether it is saved, waits.
    for line in ["add-instance b tone_curve", "close"] {
        e.push(Command::parse(line).unwrap());
    }
    let later: Vec<String> = (0..20).flat_map(|_| e.frame()).collect();
    let (edited, closed, words) = (e.graphs[0].doc.text(), e.asking.is_some() || e.graphs.len() != 1, e.files.words());
    // The text written: the pipeline as it was when the save was made, whole. Read before any
    // assertion: one that fails with the save held ends only as the pipe gives up.
    let written = String::from_utf8(held.read()).unwrap();
    // The source saved is built: each read of it after is given what was written.
    held.serve(&written);
    assert!(first.is_empty() && later.is_empty(), "{first:?} {later:?}");
    assert!(edited != saved_at && saved_at != asked && !closed);
    assert_eq!(words, ["writing saved.rs"]);
    assert_eq!(written, saved_at);
    assert!(e.settle().is_empty());
    let doc = &e.graphs[0].doc;
    assert!(doc.text() == edited && doc.dirty(), "the edit made while saving is kept and unsaved");
    assert!(matches!(e.asking, Some(Asking::Close(_))), "closing asks: the pipeline has unsaved edits");
    assert!(e.log.iter().any(|l| l.text == format!("saved {}", file.display())));
    // A save that fails is refused once it failed.
    e.asking = None;
    e.push(Command::parse("save-as /nonexistent-dir/x.rs").unwrap());
    let refused = e.settle();
    assert!(refused.len() == 1 && refused[0].contains("/nonexistent-dir/x.rs"), "{refused:?}");
    assert_eq!(e.graphs[0].doc.name(), "saved");
}

#[cfg(unix)]
#[test]
fn the_chooser_lists_its_files_at_once_and_what_each_says_as_it_is_read() {
    let (held, bad) = (Pipe::new("held.rs"), Pipe::new("bad.rs"));
    let mut e = Editor::launched(Launch::TestThread);
    e.recent = vec![held.path().into(), bad.path().into()];
    let ask = Ask { asked: Asked::Pick(Choice::File { beside: false }), filter: String::new() };
    e.push(Command::Ask(ask));
    let entry = |e: &Editor, pipe: &Pipe| {
        let groups = choose::groups(&e.offer(""), &Choice::File { beside: false });
        // Those that do not fit (that do not read) come last, in a group of their own.
        let mut recent = groups.into_iter().filter(|g| g.name == "recent").flat_map(|g| g.entries);
        let found = recent.find(|n| n.key == pipe.path().to_string_lossy()).unwrap();
        (found.doc, found.no)
    };
    // Frames go on while nobody writes the files; they are listed, with nothing read of them.
    let refused: Vec<String> = (0..20).flat_map(|_| e.frame()).collect();
    let (shown, words, given) = ((entry(&e, &held), entry(&e, &bad)), e.files.words(), e.files.given);
    // Written before any assertion: one that fails with the reads held ends only as the pipe gives up.
    held.serve(HELD);
    bad.serve(UNREAD);
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(shown, ((String::new(), None), (String::new(), None)));
    assert!(words.is_empty(), "the chooser's reads are not said: {words:?}");
    assert_eq!(given as usize, 2 + shipped().len() + mr_editor::graphs::set().graphs().len(), "every file listed is read once");
    assert!(e.settle().is_empty());
    let description = "Held.";
    let (doc, no) = entry(&e, &held);
    assert!(doc.starts_with(description) && no.is_none(), "{doc}");
    assert!(entry(&e, &bad).1.is_some(), "a file that does not read is listed with why");
    // Read once per chooser opened.
    for _ in 0..3 {
        e.frame();
    }
    assert_eq!(e.files.given as usize, 2 + shipped().len() + mr_editor::graphs::set().graphs().len());
}

#[cfg(unix)]
#[test]
fn what_is_kept_is_written_off_the_ui_thread_and_whole_before_the_end() {
    let ctx = egui::Context::default();
    let dir = config("kept-held");
    let mut app = App::kept(&[], None, dir.to_path_buf(), Launch::TestThread);
    fs::create_dir_all(&dir).unwrap();
    // A file is written whole or not at all: beside it first, then put in its place.
    let (beside, scales) = (dir.join("scales.new"), dir.join("scales"));
    let held_open = Pipe::at(beside.clone());
    app.editor.push(Command::parse("scale 1.5").unwrap());
    // Frames go on while nobody reads the file.
    for _ in 0..20 {
        app.logic(&ctx);
    }
    let (held, refused, words) = (beside.exists() && !scales.exists(), app.editor.refused.clone(), app.editor.files.words());
    // Read before any assertion: one that fails with the write held ends only as the pipe gives up.
    let written = String::from_utf8(held_open.read()).unwrap();
    assert!(held && refused.is_none(), "{refused:?}");
    assert!(words.is_empty(), "what is kept is not said: {words:?}");
    assert!(written.contains("1.5"), "{written}");
    assert!(app.editor.settle().is_empty());
    assert!(!beside.exists() && scales.exists());
    // Ending, the editor waits until what is kept is written.
    fs::remove_file(&scales).unwrap();
    let held_open = Pipe::at(beside.clone());
    let reader = std::thread::spawn(move || (held_open.read(), held_open));
    app.editor.push(Command::parse("scale 1.25").unwrap());
    app.editor.push(Command::Leave);
    app.logic(&ctx);
    let ended = (!beside.exists(), scales.exists());
    let (written, _held_open) = reader.join().unwrap();
    assert!(String::from_utf8(written).unwrap().contains("1.25"));
    assert_eq!(ended, (true, true), "written and put in its place before the end returned");
    // One that cannot be written is refused once it failed (the pipe put in place is taken
    // out first: the next editor reads what is kept).
    fs::remove_file(&scales).unwrap();
    let mut app = App::kept(&[], None, dir.to_path_buf(), Launch::TestThread);
    fs::create_dir_all(dir.join("docks.new")).unwrap();
    app.editor.push(Command::parse("dock keys window").unwrap());
    app.logic(&ctx);
    let refused = app.editor.settle();
    assert!(refused.len() == 1 && refused[0].contains("docks: "), "{refused:?}");
}

#[cfg(unix)]
#[test]
fn a_picture_is_encoded_and_written_off_the_ui_thread() {
    let held = Pipe::new("shot.png");
    let file = held.path().to_path_buf();
    let mut e = Editor::launched(Launch::TestThread);
    let image = egui::ColorImage::new([4, 3], vec![egui::Color32::from_rgb(10, 20, 30); 12]);
    mr_editor::save_picture(&mut e, "", file.clone(), image);
    // Frames go on while nobody reads the file.
    let refused: Vec<String> = (0..20).flat_map(|_| e.frame()).collect();
    let words = e.files.words();
    // Read before any assertion: one that fails with the write held ends only as the pipe gives up.
    let bytes = held.read();
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(words, ["writing shot.png"]);
    assert_eq!(&bytes[1..4], b"PNG");
    assert!(e.settle().is_empty());
    assert!(e.log.iter().any(|l| l.text == format!("saved {}", file.display())));
    // One that cannot be written is refused once it failed.
    mr_editor::save_picture(&mut e, "", PathBuf::from("/proc/no/shot.png"), egui::ColorImage::new([1, 1], vec![egui::Color32::BLACK]));
    let refused = e.settle();
    assert!(refused.len() == 1 && refused[0].contains("/proc/no/shot.png"), "{refused:?}");
}

/// The open picker says of each pipeline what it is: its leading comment, else what it is made
/// of (node types, nodes, inputs), read from the file; typed words narrow the list over
/// its path, what it says and what it is made of.
#[test]
fn the_open_picker_says_what_each_pipeline_is_made_of() {
    let library = Described::new(&mr_parts::library());
    let dir = config("library");
    fs::create_dir_all(&dir).unwrap();
    let text = common::pipeline_text("spine");
    let body: String = text.lines().skip_while(|l| l.trim().is_empty() || l.starts_with("//!")).map(|l| format!("{l}\n")).collect();
    let bare = PathBuf::from(common::shared("bare-", &body));
    let bare_name = bare.file_name().unwrap().to_string_lossy().into_owned();
    let recent = [bare.clone()];
    let g = pipeline_fed("spine");
    let none = Default::default();
    let unread = Offer { library: &library, graph: &g, recent: &recent, around: &Around::default(), asked: None, typed: "", heads: &none, open: &[], doc: None };
    let listed = choose::listed(&unread, &Choice::File { beside: false });
    let heads: choose::Heads = listed.into_iter().map(|p| (p.clone(), choose::head(&p))).collect();
    let offer = Offer { library: &library, graph: &g, recent: &recent, around: &Around::default(), asked: None, typed: "", heads: &heads, open: &[], doc: None };
    let groups = choose::groups(&offer, &Choice::File { beside: false });
    let entries: Vec<&choose::Entry> = groups.iter().flat_map(|g| &g.entries).filter(|e| e.key != "New").collect();
    let graphs = mr_editor::graphs::set().graphs();
    assert_eq!(entries.len(), shipped().len() + graphs.len() + 1);
    let of = |key: &str| entries.iter().find(|e| e.key.ends_with(key)).unwrap();
    // No comment: what it is made of comes first, each node and node type named.
    let doc = &of(&bare_name).doc;
    assert!(doc.starts_with("node types: "), "{doc}");
    for n in &g.instances {
        let ty = library.node(&n.node).unwrap().node_type.unwrap().0;
        assert!(doc.contains(&n.node) && doc.contains(ty), "{doc}");
    }
    // A comment comes first, what it is made of after.
    for e in entries.iter().filter(|e| !e.key.ends_with(&bare_name)) {
        let head = heads[std::path::Path::new(e.key.strip_prefix(choose::COPY).unwrap())].as_ref().unwrap();
        assert!(!head.description.is_empty() && e.doc.starts_with(&head.description), "{}", e.key);
        assert!(e.doc.ends_with(&head.made(&library).said()), "{}", e.key);
        // A pipeline's description is its source's head comment.
        let key = e.key.strip_prefix(choose::COPY).unwrap();
        let said = mr_parts::pipeline(key).map_or_else(|| mr_parts::head_comment(&fs::read_to_string(key).unwrap()), |p| p.description());
        let said: Vec<&str> = said.lines().map(str::trim).collect();
        assert_eq!(head.description, said.join("\n").trim(), "{}", e.key);
    }
    // A node type narrows the list to the files with a node of it (or saying it).
    let count = |f: &str| choose::filtered(&groups, f).iter().flat_map(|g| &g.entries).count();
    for (path, head) in heads.iter().filter_map(|(p, h)| Some((p, h.as_ref().ok()?))) {
        let made = head.made(&library);
        for ty in made.facets.iter().filter(|f| f.0 == "node types").flat_map(|f| &f.1) {
            let kept = choose::filtered(&groups, ty);
            assert!(kept.iter().flat_map(|g| &g.entries).any(|e| e.key.ends_with(&*path.to_string_lossy())), "{ty} {path:?}");
        }
    }
    assert_eq!(count("no such words in any pipeline"), 0);
    assert_eq!(count(&bare_name), 1);
}

/// The groups of the open picker over the pipelines shipped, every file read.
fn open_picker(library: &Described, g: &BuiltPipeline) -> (choose::Heads, Vec<choose::Group>) {
    let none = Default::default();
    let choice = Choice::File { beside: false };
    let unread = Offer { library, graph: g, recent: &[], around: &Around::default(), asked: None, typed: "", heads: &none, open: &[], doc: None };
    let heads: choose::Heads = choose::listed(&unread, &choice).into_iter().map(|p| (p.clone(), choose::head(&p))).collect();
    let groups = choose::groups(&Offer { heads: &heads, ..unread }, &choice);
    (heads, groups)
}

#[test]
fn the_open_pickers_chips_are_the_facts_values_counted_and_filter() {
    let library = Described::new(&mr_parts::library());
    let g = pipeline_fed("spine");
    let (heads, groups) = open_picker(&library, &g);
    let read: Vec<&choose::Head> = heads.values().filter_map(|h| h.as_ref().ok()).collect();
    let chips = choose::chips(&groups, &groups);
    // Exactly the values the facts give, each counted over the files having it.
    let mut wanted: Vec<(String, String)> = read.iter().flat_map(|h| h.made(&library).facets).flat_map(|(f, vs)| vs.into_iter().map(move |v| (f.clone(), v))).collect();
    wanted.sort();
    wanted.dedup();
    let mut got: Vec<(String, String)> = chips.iter().map(|c| (c.facet.clone(), c.value.clone())).collect();
    got.sort();
    assert_eq!(got, wanted);
    for c in &chips {
        let having = read.iter().filter(|h| h.made(&library).facets.iter().any(|(f, vs)| *f == c.facet && vs.contains(&c.value))).count();
        assert_eq!(c.count, having, "{c:?}");
    }
    let entries = |gs: &[choose::Group]| gs.iter().flat_map(|g| &g.entries).map(|e| e.key.clone()).collect::<Vec<_>>();
    // A chip keeps the files having its value; two keep those having both.
    let one = (chips[0].facet.clone(), chips[0].value.clone());
    let kept = choose::having(&groups, std::slice::from_ref(&one));
    assert_eq!(entries(&kept).len(), chips[0].count);
    let other = chips.iter().find(|c| c.facet != one.0 && c.count < read.len()).unwrap();
    let both = [one.clone(), (other.facet.clone(), other.value.clone())];
    let kept = choose::having(&groups, &both);
    for e in kept.iter().flat_map(|g| &g.entries) {
        assert!(both.iter().all(|b| e.facts.contains(b)), "{}", e.key);
    }
    let all_have = groups.iter().flat_map(|g| &g.entries).filter(|e| both.iter().all(|b| e.facts.contains(b))).count();
    assert_eq!(entries(&kept).len(), all_have);
    // Counted over what is left: a chip of no file left counts none (and is dimmed); the
    // text typed narrows them too.
    let left = choose::chips(&groups, &kept);
    assert_eq!(left.len(), chips.len());
    for c in &left {
        let n = kept.iter().flat_map(|g| &g.entries).filter(|e| e.facts.contains(&(c.facet.clone(), c.value.clone()))).count();
        assert_eq!(c.count, n);
    }
    assert!(left.iter().any(|c| c.count == 0));
    let typed = choose::having(&choose::filtered(&groups, "no such words in any pipeline"), &[one]);
    assert!(choose::chips(&groups, &typed).iter().all(|c| c.count == 0));
    // A file of no fact (New) has no chip and is kept by none.
    assert!(!entries(&kept).contains(&"New".to_string()));
}

#[test]
fn hovering_a_pipeline_shows_a_card_of_its_description_and_facts() {
    let library = Described::new(&mr_parts::library());
    let g = pipeline_fed("spine");
    let (heads, groups) = open_picker(&library, &g);
    let mut described = 0;
    for e in groups.iter().flat_map(|g| &g.entries) {
        let Some(card) = choose::Card::of(e) else { continue };
        let head = heads[std::path::Path::new(e.key.strip_prefix(choose::COPY).unwrap())].as_ref().unwrap();
        // The whole description, every fact by facet.
        assert_eq!(card.description, head.description);
        described += !card.description.is_empty() as usize;
        let facts: Vec<(String, String)> = card.facets.iter().flat_map(|(f, vs)| vs.iter().map(move |v| (f.clone(), v.clone()))).collect();
        assert_eq!(facts, e.facts, "{}", e.key);
        let wanted: Vec<(String, Vec<String>)> = head.made(&library).facets;
        assert_eq!(card.facets, wanted, "{}", e.key);
    }
    assert!(described > 0, "some shipped pipeline has a leading comment");
}

#[test]
fn the_open_picker_keeps_what_it_read_and_reads_again_only_a_changed_file() {
    let dir = Scratch::new("picker-kept");
    let spine = mr_editor::doc::NEW;
    let (kept, changed) = (dir.join("kept.rs"), dir.join("changed.rs"));
    fs::write(&kept, spine).unwrap();
    fs::write(&changed, spine).unwrap();
    let mut e = Editor::launched(Launch::TestThread);
    e.recent = vec![kept.clone(), changed.clone()];
    let open = |e: &mut Editor| {
        let start = std::time::Instant::now();
        let ask = Ask { asked: Asked::Pick(Choice::File { beside: false }), filter: String::new() };
        e.push(Command::Ask(ask));
        assert!(e.settle().is_empty());
        let took = start.elapsed();
        e.push(Command::Dismiss);
        assert!(e.settle().is_empty());
        took
    };
    let first = open(&mut e);
    let read = e.files.given;
    assert_eq!(read as usize, 2 + shipped().len() + mr_editor::graphs::set().graphs().len(), "every file listed is read once");
    assert_eq!(e.heads[&changed].as_ref().unwrap().description, "A new pipeline.");
    // Opened again: no file unchanged is read again, what was read is still there.
    let second = open(&mut e);
    assert_eq!(e.files.given, read);
    assert_eq!(e.heads.len(), 2 + shipped().len() + mr_editor::graphs::set().graphs().len());
    eprintln!("opening the picker over the shipped pipelines: {first:?} first, {second:?} again");
    // A file changed (here its size) is read again, alone.
    fs::write(&changed, format!("//! Changed since.\n{spine}")).unwrap();
    open(&mut e);
    assert_eq!(e.files.given, read + 1);
    assert!(e.heads[&changed].as_ref().unwrap().description.starts_with("Changed since.\n"));
    assert_eq!(e.heads[&kept].as_ref().unwrap().description, "A new pipeline.");
}

#[test]
fn the_open_pickers_chips_put_the_telling_facets_first_and_fold_a_long_one() {
    let library = Described::new(&mr_parts::library());
    let g = pipeline_fed("spine");
    let (_, groups) = open_picker(&library, &g);
    let chips = choose::chips(&groups, &groups);
    let n = groups.iter().flat_map(|g| &g.entries).filter(|e| !e.facts.is_empty()).count();
    let off = |c: &choose::Chip| (2 * c.all).abs_diff(n);
    // Facets together, by the mean of how unevenly their values split the files; in a facet,
    // its values by the same, then by name.
    let mut facets: Vec<(&String, Vec<&choose::Chip>)> = vec![];
    for c in &chips {
        match facets.last_mut() {
            Some(f) if *f.0 == c.facet => f.1.push(c),
            _ => {
                assert!(facets.iter().all(|f| *f.0 != c.facet), "{} apart", c.facet);
                facets.push((&c.facet, vec![c]));
            }
        }
        assert_eq!(c.all, c.count, "left is all");
    }
    let mean = |cs: &[&choose::Chip]| cs.iter().map(|c| off(c)).sum::<usize>() as f32 / cs.len() as f32;
    for w in facets.windows(2) {
        assert!(mean(&w[0].1) <= mean(&w[1].1), "{} before {}", w[0].0, w[1].0);
    }
    for (_, cs) in &facets {
        for w in cs.windows(2) {
            assert!((off(w[0]), &w[0].value) < (off(w[1]), &w[1].value), "{:?} {:?}", w[0], w[1]);
        }
    }
    // A facet of more values than shown folded shows its first ones and a chip of how many
    // more; a chosen value stays shown; opened, it shows every value and a chip to fold it.
    let (long, cs) = facets.iter().find(|f| f.1.len() > choose::FOLDED).expect("a facet of many values");
    fn of<'a>(s: &[choose::Shown<'a>], facet: &str) -> Vec<choose::Shown<'a>> {
        let mine = |s: &&choose::Shown| match s {
            choose::Shown::Chip(c) => c.facet == facet,
            choose::Shown::More(f, _) | choose::Shown::Fold(f) => f == facet,
        };
        s.iter().filter(mine).cloned().collect()
    }
    let folded = of(&choose::shown(&chips, &[], &[]), long);
    let mut wanted: Vec<choose::Shown> = cs[..choose::FOLDED].iter().map(|c| choose::Shown::Chip(c)).collect();
    wanted.push(choose::Shown::More(long.to_string(), cs.len() - choose::FOLDED));
    assert_eq!(folded, wanted);
    let last = cs.last().unwrap();
    let chosen = [(last.facet.clone(), last.value.clone())];
    let with = of(&choose::shown(&chips, &[], &chosen), long);
    assert_eq!(with.len(), choose::FOLDED + 2);
    assert_eq!(with[choose::FOLDED], choose::Shown::Chip(last));
    assert_eq!(with[choose::FOLDED + 1], choose::Shown::More(long.to_string(), cs.len() - choose::FOLDED - 1));
    let opened = of(&choose::shown(&chips, &[long.to_string()], &[]), long);
    let mut wanted: Vec<choose::Shown> = cs.iter().map(|c| choose::Shown::Chip(c)).collect();
    wanted.push(choose::Shown::Fold(long.to_string()));
    assert_eq!(opened, wanted);
    // A short facet is never folded.
    for (f, cs) in facets.iter().filter(|f| f.1.len() <= choose::FOLDED) {
        assert_eq!(of(&choose::shown(&chips, &[], &[]), f).len(), cs.len());
    }
}

#[test]
fn the_open_pickers_card_follows_the_keys_once_they_move_else_the_pointer() {
    // The pointer still: the card is of the entry hovered, or none.
    assert_eq!(choose::carded(Some(3), 0, false), Some(3));
    assert_eq!(choose::carded(None, 0, false), None);
    // The keys moved: the card is of the entry they are at, whatever the pointer rests on.
    assert_eq!(choose::carded(Some(3), 5, true), Some(5));
    assert_eq!(choose::carded(None, 2, true), Some(2));
}

#[test]
fn the_world_picker_lists_each_world_with_its_doc_and_card_and_picking_one_feeds_its_inputs() {
    let mut app = App::new(&[source("spine")], None, Launch::TestThread);
    app.editor.frame();
    step(&mut app, "ask feeds world");
    let feeds = Choice::Feeds { input: "world".into() };
    assert!(matches!(&app.editor.asked, Some((_, Ask { asked: Asked::Pick(c), .. })) if *c == feeds));
    let groups = choose::groups(&app.editor.offer(""), &feeds);
    let graph = app.editor.shown().unwrap().doc.graph().clone();
    let feeders = mr_editor::boundary::feeders(&graph, &app.editor.library);
    let entries: Vec<&choose::Entry> = groups.iter().flat_map(|g| &g.entries).collect();
    assert_eq!(entries.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(), feeders.iter().map(|f| f.0.name).collect::<Vec<_>>());
    assert!(entries.len() > 2);
    for (e, (w, inputs)) in entries.iter().zip(&feeders) {
        assert_eq!(e.doc, w.doc);
        // Pictured where a type it feeds is one an edge type shows.
        assert_eq!(e.picture.is_some(), w.feeds.iter().any(|t| app.editor.library.shows(t)), "{}", w.name);
        let card = choose::Card::of(e).unwrap();
        assert_eq!(card.facets, vec![("feeds".to_string(), inputs.clone())]);
        for k in w.settings {
            assert!(card.description.contains(&format!("{} = {}", k.name, k.default_value())), "{}: {}", w.name, k.name);
        }
    }
    // Typing narrows it.
    let (w, inputs) = feeders.iter().rev().find(|(w, _)| w.name != mr_testing::tests_world()).unwrap();
    let (w, inputs) = (w.name, inputs.clone());
    let left = choose::filtered(&groups, w);
    assert!(left.iter().flat_map(|g| &g.entries).any(|e| e.key == w));
    assert!(left.iter().map(|g| g.entries.len()).sum::<usize>() < entries.len());
    // Enter feeds every input that world offers.
    app.editor.push(Command::Choose(w.into()));
    app.editor.frame();
    assert!(app.editor.asked.is_none());
    let open = app.editor.shown().unwrap();
    assert_eq!(open.doc.around().world.as_deref(), Some(w));
    for i in &inputs {
        let spec = open.doc.graph().inputs.iter().find(|s| s.name == *i).unwrap();
        assert_eq!(open.doc.around().world(&app.editor.library, spec).map(|f| f.name), Some(w), "{i}");
    }
}

/// Of two renderers running, each has the world chosen at its own input: picked beside the line of
/// one, by the pointer, or by the key at the tile that has the keyboard, the other keeps its own
/// and gives the frame it gave. The toolbar names no world.
#[test]
fn a_world_is_chosen_at_the_input_of_one_renderer_and_the_other_keeps_its_own() {
    // It does without what the worlds chosen have beyond its shading.
    let without = |text: String| text.replaced(".field(\"h\", 200)", ".field(\"h\", 200).field(\"textures\", 0).field(\"transparency\", 0)");
    let mut h = Hand::changed("plain", without, "");
    h.run(&format!("open-beside {}", h.file.display()));
    h.settle();
    let ids: Vec<u64> = h.app.editor.graphs.iter().map(|o| o.id).collect();
    assert_eq!(ids.len(), 2);
    let worlds = |h: &Hand| h.app.editor.graphs.iter().map(|o| o.doc.around().world.clone()).collect::<Vec<_>>();
    // Its frame of its tile's size, which follows the tile a moment after it was resized.
    let image = |h: &mut Hand, k: usize| loop {
        let session = &h.app.editor.graphs[k].session;
        let pixels = session.size().map_or(0, |[x, y]| (x * y) as usize);
        match session.outputs().first().filter(|o| pixels > 0 && o.words.len() == 3 * pixels) {
            Some(o) => break o.words.clone(),
            None => h.frames(1),
        }
    };
    let feeds = Asked::Pick(Choice::Feeds { input: "world".into() });
    let forest = Some("forest".to_string());
    assert_eq!(worlds(&h), [forest.clone(), None]);
    assert!(!h.texts.iter().any(|t| t.0.contains('🌍')), "{:?}", h.texts);
    let first = image(&mut h, 0);
    // The second, shown: its input's row says that none is chosen, and a click lists them.
    let line = h.app.editor.shown().unwrap().doc.line_of(&Made::Item(Item::Input("world".into()))).unwrap();
    let at = h.beside(line, "world: none chosen ⏷").center();
    h.click(at);
    assert_eq!(h.asked(), Some(&feeds));
    h.write("glass_shell");
    h.frames(2);
    h.click(h.top("glass_shell"));
    h.settle();
    assert_eq!(worlds(&h), [forest.clone(), Some("glass_shell".into())]);
    h.beside(line, "world: glass_shell ⏷");
    assert_eq!(image(&mut h, 0), first);
    let second = image(&mut h, 1);
    assert_ne!(second, first);
    // The first's tile has the keyboard, the second is shown: the key asks of the first.
    let name = h.app.editor.graphs[0].name(&h.app.editor.graphs);
    let tile = h.texts.iter().find(|t| t.0.starts_with(&format!("{name} · "))).expect("its tile").1;
    h.click(tile.center() + egui::vec2(0.0, 60.0));
    assert_eq!(h.app.editor.shown().unwrap().id, ids[1]);
    h.ctrl(egui::Key::E);
    h.frames(2);
    assert_eq!((h.app.editor.shown().unwrap().id, h.asked()), (ids[0], Some(&feeds)));
    h.write("textured");
    h.frames(2);
    h.click(h.top("textured"));
    h.settle();
    assert_eq!(worlds(&h), [Some("textured".into()), Some("glass_shell".into())]);
    assert_eq!(image(&mut h, 1), second);
    assert_ne!(image(&mut h, 0), first);
    // No tile has it: the key asks of the pipeline shown.
    h.run(&format!("select {}", h.app.editor.graphs[1].name(&h.app.editor.graphs)));
    h.frames(2);
    h.ctrl(egui::Key::E);
    h.frames(2);
    assert_eq!((h.app.editor.shown().unwrap().id, h.asked()), (ids[1], Some(&feeds)));
}

#[test]
fn the_pipelines_shipped_classify_into_a_tree_of_kinds_no_branch_holding_all_and_search_narrows_it() {
    let library = Described::new(&mr_parts::library());
    let g = pipeline_fed("spine");
    let (_, groups) = open_picker(&library, &g);
    let files: Vec<&choose::Entry> = groups.iter().flat_map(|g| &g.entries).filter(|e| e.key != "New").collect();
    assert_eq!(files.len(), shipped().len() + mr_editor::graphs::set().graphs().len());
    for e in &files {
        assert_eq!(e.kinds.len(), choose::RANKS.len(), "{} is unclassified", e.key);
        assert!(e.kinds.iter().all(|k| !k.is_empty()), "{}: {:?}", e.key, e.kinds);
    }
    let all: Vec<String> = groups.iter().map(|g| g.name.clone()).collect();
    let opened: Vec<String> = vec![];
    let twigs = choose::tree(&groups, &opened, true);
    let short = choose::tree_text(&twigs);
    println!("{short}");
    // The first rank parts the files: no branch at it holds them all; every file is a leaf.
    let top: Vec<usize> = twigs.iter().filter_map(|t| match t {
        choose::Twig::Branch { depth: 0, count, .. } => Some(*count),
        _ => None,
    }).collect();
    assert!(top.len() > 1 && top.iter().all(|c| *c < files.len()), "{top:?} over {all:?}");
    assert_eq!(top.iter().sum::<usize>(), files.len());
    let leaves = twigs.iter().filter(|t| matches!(t, choose::Twig::Leaf { entry, .. } if entry.key != "New")).count();
    assert_eq!(leaves, files.len());
    // The same files give the same tree, read again; folded, only the first rank shows.
    let (_, again) = open_picker(&library, &g);
    assert_eq!(choose::tree(&again, &opened, true), twigs);
    let folded = choose::tree(&groups, &opened, false);
    assert!(folded.iter().all(|t| matches!(t, choose::Twig::Branch { depth: 0, open: false, .. }) || matches!(t, choose::Twig::Leaf { depth: 0, .. })));
    // Typed words narrow it: branches of no match are gone, those of a match open.
    let narrowed = choose::filtered(&groups, "discover shipped");
    let some = choose::tree(&narrowed, &opened, true);
    let shown: Vec<&choose::Entry> = some.iter().filter_map(|t| match t {
        choose::Twig::Leaf { entry, .. } => Some(*entry),
        _ => None,
    }).collect();
    assert!(!shown.is_empty() && shown.len() < files.len());
    assert!(shown.iter().all(|e| e.key.contains("discover")), "{:?}", shown.iter().map(|e| &e.key).collect::<Vec<_>>());
    assert!(some.iter().all(|t| !matches!(t, choose::Twig::Branch { open: false, .. })));
}

/// A pipeline is filed as what it is, its world made inside it or handed in from outside.
#[test]
fn a_pipeline_is_filed_alike_with_its_world_inside_and_handed_in() {
    let library = Described::new(&mr_parts::library());
    for (name, g) in mr_testing::shipped() {
        let handed = mr_testing::handed(g.clone());
        assert_ne!(handed, g, "{name} holds no world");
        assert_eq!(choose::kinds(&library, &g), choose::kinds(&library, &handed), "{name}");
    }
}

/// What the inspector says of a node's correctness names each corner case of its type that it
/// is not tested at, here of rays not saying what they give there; of one fully tested, nothing.
#[test]
fn a_nodes_correctness_names_the_corner_cases_it_is_not_tested_at() {
    let mut lib = mr_parts::library();
    let unsaid = mr_core::Node { cases: Default::default(), ..lib.node("primary").unwrap() };
    lib.nodes_mut().push(("unsaid_rays", mr_core::node_maker(move || unsaid.clone())));
    let known = Described::new(&lib);
    let said = known.node("unsaid_rays").unwrap().correctness();
    assert_eq!(said.as_deref(), Some("not fully tested: case ray_through_cell_edge (it states no answer)"));
    assert_eq!(known.node("primary").unwrap().correctness(), None);
    for (name, about) in known.nodes() {
        let mark = mr_core::scoring::not_fully_tested(&mr_core::scoring::untested(&lib, name, &lib.node(name).unwrap()));
        assert_eq!(about.correctness(), if about.unchecked { Some("unchecked".into()) } else { mark }, "{name}");
    }
}

#[test]
fn the_inputs_pane_lists_the_inputs_and_sets_a_field_as_the_inspector_does() {
    let ctx = egui::Context::default();
    // A world the pipeline lacks nothing of, and a window as tall as every line needs, however many
    // features a view may be asked for.
    let steps = script::parse("world forest\ndock inputs centre\nwait compiled").unwrap();
    let mut app = App::new(&[source("spine")], Some(Script::new(steps)), Launch::TestThread);
    let mut frame = frames_of(egui::vec2(1200.0, 2000.0), &ctx);
    let find = |texts: &[(String, egui::Rect)], text: &str| texts.iter().find(|t| t.0 == text).map(|t| t.1);
    // The value left of a row's name, on its line.
    let field = |texts: &[(String, egui::Rect)], name: &str| {
        let at = find(texts, name).expect("the row drawn");
        let left = texts.iter().filter(|t| (t.1.center().y - at.center().y).abs() < 2.0 && t.1.max.x < at.min.x);
        left.max_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x)).expect("its value").1.center()
    };
    let texts = loop {
        let texts = frame(&mut app, vec![]);
        if app.editor.compiled() && find(&texts, "fov").is_some() {
            break texts;
        }

    };
    // A heading per input, in the pane (left of the docks, under its filter).
    let top = find(&texts, "filter: input, type, world or field").unwrap();
    let docks = find(&texts, "👁 View").unwrap().min.x;
    let pane: Vec<&str> = texts.iter().filter(|t| t.1.min.x < docks && t.1.min.y > top.max.y).map(|t| t.0.as_str()).collect();
    // (`world` twice: the input and its type; `lighting` once: the view's knob requesting the
    // feature, the world's lighting a part of the one world input.)
    for (name, rows) in [("view", 1), ("world", 2), ("colours", 0), ("lighting", 1)] {
        assert_eq!(pane.iter().filter(|t| **t == name).count(), rows, "{name}: {pane:?}");
    }
    let key = |key, pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
    let mut typed = |app: &mut App, text: &str| {
        let texts = frame(app, vec![]);
        let value = field(&texts, "fov");
        frame(app, vec![egui::Event::PointerMoved(value)]);
        frame(app, vec![click(value, true)]);
        frame(app, vec![click(value, false)]);
        frame(app, vec![]);
        frame(app, vec![egui::Event::Text(text.into())]);
        frame(app, vec![key(egui::Key::Enter, true), key(egui::Key::Enter, false)]);
        frame(app, vec![]);
    };
    // The source, what the editor sets, the value shown.
    let fov = |app: &App| {
        let o = app.editor.shown().unwrap();
        let shown = o.doc.graph().inputs.iter().find(|i| i.name == "view").and_then(|i| i.fields.iter().rev().find(|f| f.0 == "fov")).map(|f| f.1);
        (o.doc.text(), o.doc.around().fields.clone(), shown)
    };
    let was = fov(&app);
    typed(&mut app, "45");
    let by_pane = fov(&app);
    assert_eq!((&by_pane.0, by_pane.2), (&was.0, Some(45.0)), "the editor's: the source as it was");
    // Taken back: the pipeline's value again.
    app.editor.push(Command::parse("input-field view fov -").unwrap());
    app.editor.settle();
    assert_eq!(fov(&app), was);
    // The same through the inspector: the same.
    app.editor.push(Command::parse("pick input view").unwrap());
    app.editor.push(Command::parse("dock inspector centre").unwrap());
    app.editor.settle();
    typed(&mut app, "45");
    assert_eq!(fov(&app), by_pane);
}

/// The listed pipelines are ordered by name, last change or number of nodes, up or down, as the
/// script says it; what is not read goes last either way (an entry of no fact).
#[test]
fn the_open_pickers_list_is_ordered_by_name_change_or_nodes_up_or_down() {
    let dir = Scratch::new("picker-sorted");
    // Three files of different sizes, named against their order of change and of size.
    let mut by_instances: Vec<(usize, String)> = shipped().iter().filter_map(|p| Some((Document::open(p).ok()?.graph().instances.len(), common::pipeline_text(p.to_str()?).to_string()))).collect();
    by_instances.sort();
    by_instances.dedup_by_key(|b| b.0);
    assert!(by_instances.len() >= 3);
    let picked = [&by_instances[by_instances.len() - 1], &by_instances[0], &by_instances[by_instances.len() / 2]];
    let names = ["b.rs", "c.rs", "a.rs"];
    let epoch = std::time::SystemTime::UNIX_EPOCH;
    let mut paths = vec![];
    for (i, (n, name)) in picked.iter().zip(names).enumerate() {
        let path = dir.join(name);
        fs::write(&path, &n.1).unwrap();
        fs::File::options().write(true).open(&path).unwrap().set_modified(epoch + std::time::Duration::from_secs(1000 * [2, 3, 1][i])).unwrap();
        paths.push(path);
    }
    let mut e = Editor::launched(Launch::TestThread);
    e.recent = paths.clone();
    e.push(Command::Ask(Ask { asked: Asked::Pick(Choice::File { beside: false }), filter: String::new() }));
    assert!(e.settle().is_empty());
    let Some((_, Ask { asked: Asked::Pick(choice), .. })) = e.asked.clone() else { panic!("no picker") };
    let groups = e.groups("", &choice);
    let sort = |e: &mut Editor, line: &str| {
        e.push(Command::parse(line).unwrap());
        assert!(e.settle().is_empty());
        let recent = choose::sorted(&groups, e.picker_sort).into_iter().find(|g| g.name == "recent").unwrap();
        recent.entries.iter().map(|x| std::path::Path::new(&x.text).file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>()
    };
    assert_eq!(sort(&mut e, "picker-sort name up"), ["a.rs", "b.rs", "c.rs"]);
    assert_eq!(sort(&mut e, "picker-sort name down"), ["c.rs", "b.rs", "a.rs"]);
    // By change: a (1000 s), b (2000 s), c (3000 s).
    assert_eq!(sort(&mut e, "picker-sort changed up"), ["a.rs", "b.rs", "c.rs"]);
    assert_eq!(sort(&mut e, "picker-sort changed down"), ["c.rs", "b.rs", "a.rs"]);
    // By nodes: c has the fewest, b the most.
    assert_eq!(sort(&mut e, "picker-sort node-instances up"), ["c.rs", "a.rs", "b.rs"]);
    assert_eq!(sort(&mut e, "picker-sort node-instances down"), ["b.rs", "a.rs", "c.rs"]);
    // An entry without the fact (a file not read) is last whichever way, ties by name.
    let entry = |text: &str, instances| choose::Entry { text: text.into(), instances, ..Default::default() };
    let one = [choose::Group { entries: vec![entry("n", None), entry("b", Some(2)), entry("a", Some(2)), entry("c", Some(1))], ..Default::default() }];
    for (down, want) in [(false, ["c", "a", "b", "n"]), (true, ["a", "b", "c", "n"])] {
        let got = choose::sorted(&one, choose::Sort { by: choose::By::Nodes, down });
        assert_eq!(got[0].entries.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(), want);
    }
    assert!(Command::parse("picker-sort size up").is_err() && Command::parse("picker-sort node-instances sideways").is_err());
    // A click on a header: the order, then its reverse; another header starts ascending.
    use choose::{By, Sort};
    let start = Sort::default();
    assert_eq!(start.clicked(By::Nodes), Sort { by: By::Nodes, down: false });
    assert_eq!(start.clicked(By::Nodes).clicked(By::Nodes), Sort { by: By::Nodes, down: true });
    assert_eq!(start.clicked(By::Name), Sort { by: By::Name, down: true });
}

/// A pipeline with a gate on an edge is filed under the variant `gated`, found by the edge's gates
/// alone; the same pipeline without it is not.
#[test]
fn a_pipeline_holding_a_gate_is_filed_under_the_variant_gated() {
    let library = Described::new(&mr_parts::library());
    let spine = Content { header: String::new(), graph: pipeline_fed("spine") };
    let variant = |c: &Content| choose::kinds(&library, &c.graph).pop().unwrap();
    assert!(!variant(&spine).contains("gated"), "{}", variant(&spine));
    let edge = EdgeId::of(spine.graph.edges.iter().find(|e| e.gates.is_empty() && e.observe.is_none()).unwrap());
    let gate = Edit::Several(vec![
        Edit::AddGate { edge: edge.clone() },
        Edit::SetGateKnob { edge, gate: 0, knob: "latency".into(), value: Some(5.0) },
    ]);
    let gated = apply(&spine, &gate).unwrap();
    assert!(variant(&gated).contains("gated"), "{}", variant(&gated));
}

/// Every tip of the editor goes through `ui/tip.rs`, which lays it out beside what it describes:
/// no other source shows one by egui's own calls.
#[test]
fn every_tip_goes_through_one_place() {
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let mut files = vec![std::path::PathBuf::from(src)];
    let mut said = vec![];
    while let Some(f) = files.pop() {
        if f.is_dir() {
            files.extend(std::fs::read_dir(&f).unwrap().map(|e| e.unwrap().path()));
        } else if f.extension().is_some_and(|x| x == "rs") && !f.ends_with("ui/tip.rs") {
            let text = std::fs::read_to_string(&f).unwrap();
            for word in ["on_hover_text", "on_hover_ui", "on_disabled_hover", "Tooltip::"] {
                if text.contains(word) {
                    said.push(format!("{}: {word}", f.display()));
                }
            }
        }
    }
    assert!(said.is_empty(), "{said:#?}");
}

/// The view input lists the knobs its type states besides its fields, each its default where
/// unsaid, with the type's one sentence as its hint (`headroom` among them), and the knobs of the
/// system itself; a field that is neither has no hint.
#[test]
fn the_view_input_lists_its_knobs_with_their_hints() {
    let library = Described::new(&mr_parts::library());
    let g = pipeline_fed("plain");
    let view = g.inputs.iter().find(|i| i.name == "view").unwrap();
    let fields = library.fields(view);
    let headroom = fields.iter().find(|f| f.name == "headroom").expect("the knob `headroom`");
    assert_eq!((headroom.value, headroom.decl.map(|d| d.default_value())), (0.0, Some(0.0)));
    let knobs = ["headroom", "precision", "anisotropy", "motion_terms"];
    for f in &fields {
        let doc = f.decl.expect("declared").doc;
        if knobs.contains(&f.name.as_str()) {
            assert!(doc.ends_with('.') && doc.matches(". ").count() == 0, "{}: {doc}", f.name);
        } else {
            // A knob of the system itself is said by what the system says of it.
            let said = mr_core::of_system::OF_SYSTEM.iter().find(|s| s.name == f.name).map_or("", |s| s.doc);
            assert_eq!(doc, said, "{}", f.name);
        }
    }
    assert!(knobs.iter().all(|k| fields.iter().any(|f| f.name == *k)));
}

/// The library as shipped is opened without a warning; what is warned of one is a line of the
/// log, said once.
#[test]
fn a_knob_stating_no_default_is_warned_of_in_the_log_once() {
    let mut editor = Editor::launched(Launch::TestThread);
    let lines = |e: &Editor| e.log.iter().map(|l| l.text.clone()).filter(|t| t.starts_with("warning")).collect::<Vec<_>>();
    assert_eq!(lines(&editor), Vec::<String>::new());
    let mut lib = mr_parts::library();
    let mut c = lib.node("pinhole_camera").expect("a camera");
    c.knobs.push(mr_core::KnobDecl { name: "k", doc: "planted", ..Default::default() });
    lib.nodes_mut().push(("planted", mr_core::node_maker(move || c.clone())));
    (0..2).for_each(|_| editor.warn(mr_parts::warned(&lib, &[])));
    assert_eq!(lines(&editor), ["warning: node `planted`: its knob `k` states no default, so it is 0"]);
}

/// The world input lists the day as its knobs (`hour`, `latitude`, `day`), each its default
/// where unsaid, with the knob's own sentence as its hint.
#[test]
fn the_world_input_lists_the_day_as_its_knobs_with_their_hints() {
    let library = Described::new(&mr_parts::library());
    let g = pipeline_fed("spine-lit-medium");
    let world = g.inputs.iter().find(|i| i.ty == "world").unwrap();
    let fields = library.fields(world);
    let port = mr_core::Port { name: "world", ..(mr_parts::worlds()[0].1.port)(mr_core::PortRole::UNNAMED) };
    let declared: Vec<_> = mr_core::input::declared(&port).collect();
    assert_eq!(declared.iter().map(|k| k.knob.name).collect::<Vec<_>>(), ["hour", "latitude", "day"]);
    for k in declared.iter().map(|k| k.knob) {
        let f = fields.iter().find(|f| f.name == k.name).unwrap_or_else(|| panic!("no knob {}", k.name));
        assert!(!k.doc.is_empty(), "{}: no hint", k.name);
        assert_eq!((f.value, f.decl), (k.default_value(), Some(k)), "{}", k.name);
    }
}

#[test]
fn the_chain_is_the_editors_setting_changed_by_commands() {
    let mut app = App::new(&["spine".to_string()], None, Launch::TestThread);
    let lib = mr_parts::library();
    let all = mr_editor::chain::carriers(&lib);
    let offered = mr_editor::chain::offered(&all, app.editor.shown().unwrap().doc.graph(), &lib);
    // Some effect with a knob, and another.
    let knobbed = offered.iter().find(|(n, _)| lib.node(n).is_some_and(|c| !c.knobs.is_empty())).expect("an effect with knobs").0;
    let other = offered.iter().find(|(n, _)| *n != knobbed).expect("a second effect").0;
    let knob = lib.node(knobbed).unwrap().knobs[0].name;
    let graph = app.editor.shown().unwrap().doc.text();
    let run = |app: &mut App, lines: &[String]| -> Vec<String> {
        lines.iter().for_each(|l| app.editor.push(Command::parse(l).unwrap()));
        app.editor.frame()
    };
    run(&mut app, &[format!("chain-add {knobbed}"), format!("chain-add {other}"), format!("chain-knob 0 {knob} 0.25"), "chain-move 0 1".into()]);
    let effects = |app: &App| app.editor.chain.effects.iter().map(|e| (e.node.clone(), e.knobs.clone())).collect::<Vec<_>>();
    assert_eq!(effects(&app), [(other.to_string(), vec![]), (knobbed.to_string(), vec![(knob.to_string(), 0.25)])]);
    // Refused changes leave it as it was; no pipeline holds it.
    run(&mut app, &["chain-remove 2".into(), "chain-move 0 5".into(), "chain-add no_such_node".into()]);
    assert_eq!(effects(&app).len(), 2);
    assert_eq!(app.editor.shown().unwrap().doc.text(), graph);
    run(&mut app, &[format!("chain-knob 1 {knob} -"), "chain-remove 0".into()]);
    assert_eq!(effects(&app), [(knobbed.to_string(), vec![])]);
    assert!(Command::parse("chain-knob 0 k nan").is_err() && Command::parse("chain-move x 0").is_err());
    // The unit it runs on is named, kept with it, and named no more.
    run(&mut app, &["chain-place 0 some_unit".into(), "chain-place 3 some_unit".into()]);
    let place = |app: &App| app.editor.chain.effects[0].place.clone();
    assert_eq!(place(&app).as_deref(), Some("some_unit"));
    let kept = Kept { chain: app.editor.chain.clone(), ..Kept::default() };
    assert_eq!(Kept::parse(&kept.text()).unwrap().chain, app.editor.chain);
    run(&mut app, &["chain-place 0 -".into()]);
    assert_eq!(place(&app), None);
    // The step closing it stands after its effects: chosen, given a unit, kept, never moved,
    // removed or added among them.
    let closes = mr_editor::chain::closing(&lib)[0];
    assert!(offered.iter().all(|(n, _)| *n != closes));
    run(&mut app, &["chain-place 1 its_unit".into(), "chain-remove 1".into(), "chain-move 1 0".into(), format!("chain-add {closes}"), format!("chain-closing {other}")]);
    let step = mr_editor::chain::Effect { place: Some("its_unit".into()), ..mr_editor::chain::Effect::new(closes, &[]) };
    assert_eq!((app.editor.chain.closing.as_ref(), app.editor.chain.effects.len()), (Some(&step), 1));
    let kept = Kept { chain: app.editor.chain.clone(), ..Kept::default() };
    assert_eq!(Kept::parse(&kept.text()).unwrap().chain, app.editor.chain);
    run(&mut app, &[format!("chain-closing {closes}")]);
    assert_eq!(app.editor.chain.closing, Some(mr_editor::chain::Effect::new(closes, &[])));
    run(&mut app, &["chain-closing -".into()]);
    assert_eq!(app.editor.chain.closing, None);
    // The output it refines is named, and named no more.
    run(&mut app, &["chain-refines lit".into()]);
    assert_eq!(app.editor.chain.refines.as_deref(), Some("lit"));
    run(&mut app, &["chain-refines -".into()]);
    assert_eq!(app.editor.chain.refines, None);
    assert_eq!(app.editor.shown().unwrap().doc.text(), graph);
}

/// A group ([`mr_core::groups`]) is kept by every edit and across copying: what gives a member
/// renamed or taken out, the group follows; beside the lines what reads it reads
/// what gives each of its members; the report names the part joining them.
#[test]
fn a_group_stands_in_the_pipeline_and_the_report() {
    let g = mr_testing::built(|s| {
        let a = s.input("world materials").named("a");
        let b = s.input("world lighting").named("b");
        let r = s.add(Shading::FaceShade).named("r");
        let g = s.group("world").named("g").member("materials", a).member("lighting", b);
        r.sky(g);
        r.lights(g);
        r.materials(g.out("materials"));
        s.output(g).named("whole");
    });
    let pipeline_code = |e: Edit| apply(&Content { header: String::new(), graph: g.clone() }, &e).map(|c| c.graph.to_string());
    let renamed = pipeline_code(Edit::RenameInput { name: "a".into(), to: "c".into() }).unwrap();
    assert!(renamed.contains(r#"s.group("world").named("g").member("materials", c).member("lighting", b);"#), "{renamed}");
    let removed = pipeline_code(Edit::RemoveInput { name: "a".into() }).unwrap();
    assert!(removed.contains(r#"s.group("world").named("g").member("lighting", b);"#), "{removed}");
    assert!(pipeline_code(Edit::AddInput { name: "g".into(), ty: "world".into() }).unwrap_err().contains("the name of a group"));
    let items = [Item::Input("a".into()), Item::Input("b".into()), Item::NodeInstance("r".into())];
    let copied = gesture::fragment(&g, &items);
    assert_eq!((&copied.groups, copied.edges.len()), (&g.groups, 3));
    assert!(gesture::fragment(&g, &items[1..]).groups.is_empty());
    let (pasted, _) = gesture::paste(&g, &copied);
    let twice = pipeline_code(pasted).unwrap();
    assert!(twice.contains(r#"s.group("world").named("g2").member("materials", a2).member("lighting", b2);"#), "{twice}");
    assert!(twice.contains(r#"r2.read("sky", g2);"#), "{twice}");

    let library = Described::new(&mr_parts::library());
    assert_eq!(library.edge_type(&g, &g.edges[0]).as_deref(), Some("world"));
    assert_eq!(library.edge_type(&g, &g.edges[2]).as_deref(), Some("world materials"));

    // Shown running: its two makers joined for the caller, who reads the output whole.
    let build = "        let a = s.input(\"world materials\").named(\"a\");\n\
                 let b = s.input(\"world lighting\").named(\"b\");\n\
                 let g = s.group(\"world\").named(\"g\").member(\"materials\", a).member(\"lighting\", b);\n\
                 s.output(g).named(\"whole\");\n";
    let text = mr_editor::doc::NEW.replaced("Pipeline) {\n", &format!("Pipeline) {{\n{build}"));
    let file = common::shared("group-", &text);
    let mut app = App::new(&[file], None, Launch::TestThread);
    let start = Instant::now();
    while app.editor.shown().unwrap().session.status().is_none_or(|s| !s.made) {
        app.editor.graphs.iter_mut().for_each(|o| o.session.shown_at([64, 40]));
        app.editor.frame();
        let reasons = app.editor.shown().unwrap().session.reasons();
        assert!(reasons.is_empty() && start.elapsed() < Duration::from_secs(600), "{reasons:?}");
        std::thread::sleep(Duration::from_millis(1));
    }
    let e = &app.editor;
    let joins = mr_editor::report::groups(e.shown().unwrap(), &e.library, None).into_iter().find(|g| g.key == "joins").unwrap();
    let row: Vec<&str> = joins.rows[0].iter().map(|c| c.text.as_str()).collect();
    assert_eq!((joins.rows.len(), row), (1, vec!["join of g", "world", "materials from a.value, lighting from b.value", "whole"]));
}

/// A unit added by a command is written before the nodes that are then put on it: the saved
/// source builds what was shown.
#[test]
fn a_unit_added_is_written_before_what_uses_it() {
    let dir = config("unit-first");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("unit.rs");
    fs::write(&file, common::pipeline_text("plain")).unwrap();
    let mut doc = Document::open(&file).unwrap();
    for e in [Edit::AddUnit { name: "kk".into(), devices: vec!["gpu".into()] }, Edit::SetUnit { id: "shade".into(), unit: Some("kk".into()) }] {
        doc.edit(&e).unwrap_or_else(|why| panic!("{e:?}: {why}"));
    }
    let text = doc.text();
    fs::write(&file, &text).unwrap();
    let built = Document::open(&file).unwrap();
    let unit = |g: &BuiltPipeline| g.instances.iter().find(|n| n.id == "shade").and_then(|n| n.unit.clone());
    assert_eq!(unit(built.graph()).as_deref(), Some("kk"), "{text}");
}

/// A feature of a pipeline the view does not request is said in the log.
#[test]
fn a_feature_no_view_requests_is_said_in_the_log() {
    let drive = Drive { launch: Launch::TestThread, ..Drive::default() };
    let g = pipeline_fed("spine");
    let mut s = Session::start("unrequested", &g, &chosen(&g), &drive, Leaving::default());
    s.shown_at([32, 20]);
    let said = until(&mut s, &drive, "a frame", |s| !s.outputs().is_empty());
    let texts: Vec<&str> = said.iter().map(|w| w.text.as_str()).collect();
    let told = |t: &&str| t.contains("`extent`") && t.contains("`view`");
    assert_eq!(texts.iter().filter(|t| told(t)).count(), 1, "{texts:#?}");
}

/// The line over a pipeline's text says its state in one row, whatever it is: a list of features
/// left out longer than its room moves nothing under it when the builds end, and is there whole on
/// hover.
#[test]
fn the_line_over_a_pipelines_text_is_one_row_whatever_it_says() {
    let ctx = egui::Context::default();
    let steps = script::parse(&world_lines("spine-lit-medium")).unwrap();
    let mut app = App::new(&[source("spine-lit-medium")], Some(Script::new(steps)), Launch::TestThread);
    let mut frame = frames_of(egui::vec2(900.0, 800.0), &ctx);
    let began = Instant::now();
    let mut stood: Vec<(String, f32)> = vec![];
    let (state, line) = loop {
        let texts = frame(&mut app, vec![]);
        assert!(began.elapsed() < Duration::from_secs(300), "{stood:?}");
        let Some(open) = app.editor.shown() else { continue };
        let (Some(code), state) = (open.doc.code(), open.session.state().to_string()) else { continue };
        let Some(top) = texts.iter().find(|t| t.0 == code.text).map(|t| t.1.top()) else { continue };
        // Not the frame that began before the state changed.
        let Some(line) = texts.iter().find(|t| t.0 == state).map(|t| t.1) else { continue };
        if stood.last().is_none_or(|s| s.0 != state) {
            stood.push((state.clone(), top));
        }
        if state.starts_with("runs; left out: ") {
            break (state, line);
        }
    };
    assert!(stood.len() > 1 && stood.iter().all(|s| s.1 == stood[0].1), "{stood:?}");
    let said = |texts: &[(String, egui::Rect)]| texts.iter().filter(|t| t.0 == state).count();
    let texts = frame(&mut app, vec![egui::Event::PointerMoved(line.center())]);
    let before = said(&texts);
    let texts = (0..90).map(|_| frame(&mut app, vec![])).last().unwrap();
    assert_eq!(said(&texts), before + 1, "its tip: {texts:?}");
}

/// The cells of the grid its input states, each 1.
struct Cells;

impl mr_core::DynInstance for Cells {
    fn call(&mut self, _: usize, io: &mut mr_core::Io) {
        let cells: Vec<u32> = io.indices().map(|_| 1).collect();
        io.write(Out::cells, cells);
    }
}

/// An input no size was ever given, whose output is empty for it, is warned of in the log once, at
/// that input, also when another pipeline is made of the same. The input is of a type the editor
/// sets no size of: a list, as many cells as it has words.
#[test]
fn an_input_never_given_a_size_is_warned_of_in_the_log_once() {
    use mr_core::{Node, Domain, FnDecl, InputRole, OutputRole, Port, Shape, Stored, Value};
    const EACH: Shape = Shape::new("each", |words| [words.len() as u32, 1]);
    let list = |name| {
        let upload = |v: &Value| v.downcast_ref::<Vec<u32>>().expect("a list").clone();
        let download = |w: &[u32], _: Option<Value>, _: u32| -> Value { Box::new(w.to_vec()) };
        Port::of::<Vec<u32>>(name).stored(Stored::new(1, upload, download))
    };
    let mut lib = mr_parts::library();
    let cells = Node {
        inputs: vec![list("size")],
        outputs: vec![list("cells")],
        functions: vec![FnDecl {
            writes: vec![Out::cells.write(mr_core::Out::One)],
            apis: vec!["scalar"],
            ..FnDecl::new("fill", Domain::Grid(In::size.extent(&EACH)))
        }],
        doc: "As many cells as its input has words.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Cells)))
    };
    lib.nodes_mut().push(("cells", mr_core::node_maker(move || cells.clone())));
    let g = mr_testing::built(|s: &mr_core::pipeline::Pipeline| {
        let made = s.add(Planted::Cells).named("made");
        made.read(In::size, s.input(&list("size").category_name()).named("many"));
        s.output(made.out(Out::cells)).named("out");
    });
    let drive = Drive { launch: Launch::TestThread, ..Drive::default() };
    let mut s = Session::with_library("sizeless", &g, lib, &Around::default(), &drive, Leaving::default());
    s.shown_at([32, 20]);
    let mut said = until(&mut s, &drive, "a frame", |s| !s.outputs().is_empty());
    let (started, first) = s.counts();
    s.restart();
    said.extend(until(&mut s, &drive, "a run after the restart", |s| s.counts().1 > first && matches!(s.state(), State::Runs { .. })));
    assert_eq!(s.counts().0, started, "restarted by another pipeline");
    let warned: Vec<_> = said.iter().filter(|w| w.text.starts_with("warning: ")).collect();
    assert!(warned.len() == 1 && warned[0].at == "many" && warned[0].text.contains("never given a size"), "{said:#?}");
}

/// A node put where another of its type gave an output it lacks keeps the edge from it, so the
/// pipeline is refused by the output and its reader, and the one put back is read again.
#[test]
fn an_edge_from_an_output_a_node_lacks_stays() {
    let mut lib = mr_parts::library();
    let giver = lib.nodes().iter().map(|c| c.1()).find(|c| c.inputs.is_empty() && c.outputs.len() == 1).expect("a source of one output");
    let kept = giver.outputs[0].name;
    for (name, more) in [("planted", true), ("planted_one", false)] {
        let made = giver.clone();
        lib.nodes_mut().push((name, mr_core::node_maker(move || {
            let mut c = made.clone();
            c.outputs.extend(more.then(|| mr_core::Port { name: "more", ..made.outputs[0].clone() }));
            c
        })));
    }
    let library = Described::new(&lib);
    let mut g = mr_testing::built(|s| _ = s.add(Planted::Planted).named("n"));
    g.edges.extend([kept, "more"].map(|port| mr_testing::link(&format!("n.{port}"), &format!("reader.{port}"))));
    let (edit, said) = gesture::change_node(&library, &g, "n", "planted_one");
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(edit, Edit::Several(vec![Edit::SetNode { id: "n".into(), node: "planted_one".into() }]));
}

/// A node instance taking one value of a role, put where a list of it stood: of the members bound
/// one is read and the others stand unread, each said so, and the change of node keeps every edge.
#[test]
fn members_stay_bound_at_a_node_taking_one_value() {
    let mut lib = mr_parts::library();
    let reader = lib.nodes().iter().map(|c| c.1()).find(|c| c.inputs.len() == 1 && !c.inputs[0].has_members()).expect("a node instance reading one value");
    let role = reader.inputs[0].name;
    for (name, list) in [("planted", true), ("planted_one", false)] {
        let made = reader.clone();
        lib.nodes_mut().push((name, mr_core::node_maker(move || {
            let mut c = made.clone();
            if list {
                c.inputs[0] = c.inputs[0].clone().list();
            }
            c
        })));
    }
    let library = Described::new(&lib);
    let mut g = mr_testing::built(|s| _ = s.add(Planted::Planted).named("n"));
    g.edges.extend([0, 2].map(|k| mr_testing::link(&format!("{}.out", ["a", "b", "c"][k]), &format!("n.{role}.{k}"))));
    assert_eq!(g.edges.iter().filter(|e| library.stands_unread(&g, e)).count(), 0);
    let (_, said) = gesture::change_node(&library, &g, "n", "planted_one");
    assert!(said.is_empty(), "{said:?}");
    g.instances[0].node = "planted_one".into();
    assert_eq!(g.edges.iter().filter(|e| library.stands_unread(&g, e)).count(), 1);
    let about = library.instance(&g, &g.instances[0]).inputs;
    assert!(about.len() == 3 && about.iter().all(|p| p.declared && p.need == Need::Optional), "{:?}", about.iter().map(|p| (&p.name, p.need)).collect::<Vec<_>>());
    assert_eq!(about.iter().filter(|p| p.notes == [mr_editor::describe::UNREAD]).count(), 1);
}
