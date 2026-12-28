//! The status, the library and the log without a window: what their models list of running
//! pipelines and of the whole library, and their groups, filters and names by commands.
use crate::common;

use common::{Hand, LEFT, make, until_shown};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    fs,
    time::{Duration, Instant},
};

use mr_editor::{
    App,
    catalogue::{self, NODES, Scores, WORLDS},
    command::Command,
    doc::Item,
    editor::{Editor, Open},
    prefs,
    report::{self, Cell, Group},
    docks::{self, Place},
    said::Kind,
    ui::panes::Pane,
    boundary, cost,
    session::State,
};
use mr_editor::session::Launch;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const SIZE: [u32; 2] = [64, 40];

fn refused(e: &mut Editor, line: &str) -> String {
    e.push(Command::parse(line).unwrap());
    e.settle().join("")
}

fn open(e: &Editor) -> &Open {
    e.shown().unwrap()
}

fn editor(name: &str, more: &[&str]) -> Editor {
    editor_of(&common::source(name), name, more)
}

/// [`editor`] of the source `file`, made of the shipped pipeline `name`.
fn editor_of(file: &str, name: &str, more: &[&str]) -> Editor {
    let mut e = Editor::launched(Launch::TestThread);
    let path = format!("open {file}");
    make(&mut e, &["pause", &path]);
    let worlds = common::shipped_lines(name);
    make(&mut e, &worlds.iter().map(String::as_str).collect::<Vec<_>>());
    make(&mut e, more);
    make(&mut e, &["run"]);
    e
}

fn group(e: &Editor, key: &str) -> Option<Group> {
    report::groups(open(e), &e.library, e.disk.now()).into_iter().find(|g| g.key == key)
}

fn rows(e: &Editor, key: &str) -> Vec<Vec<Cell>> {
    group(e, key).map_or(vec![], |g| g.rows)
}

/// The lines of the log of `kind`.
fn said(e: &Editor, kind: Kind) -> Vec<String> {
    e.log.iter().filter(|l| l.kind == kind).map(|l| l.text.clone()).collect()
}

#[test]
fn the_status_lists_what_the_pipeline_reports() {
    for name in ["plain"] {
        let mut e = editor(name, &[]);
        until_shown(&mut e, SIZE, "frames", |e| e.compiled() && open(e).session.status().is_some() && open(e).session.over(Duration::from_secs(1)).is_some());
        let (g, status) = (open(&e).doc.graph().clone(), open(&e).session.status().unwrap().clone());
        let placed = rows(&e, "placement");
        for n in &g.instances {
            let mine: Vec<_> = placed.iter().filter(|r| r[0].item == Some(Item::NodeInstance(n.id.clone()))).collect();
            let engines = status.placement.iter().find(|p| p.0 == n.id).unwrap().1.join(", ");
            assert!(mine.len() == 1 && mine[0][1].text == n.node && mine[0][3].text == engines, "{}: {mine:?}", n.id);
        }
        let edges = rows(&e, "edges");
        for x in &g.edges {
            let id = mr_editor::doc::EdgeId::of(x);
            assert_eq!(edges.iter().filter(|r| r[0].item == Some(Item::Edge(id.clone()))).count(), 1, "{id}");
        }
        assert_eq!(edges.len(), status.edges.len());
        assert_eq!(rows(&e, "async").len(), status.arrived.iter().chain(&status.replaced).map(|s| &s.0).collect::<BTreeSet<_>>().len());
        assert_eq!(rows(&e, "features").len(), g.outputs.len());
        // Every row has a cell per column.
        for g in report::groups(open(&e), &e.library, None) {
            g.rows.iter().for_each(|r| assert_eq!(r.len(), g.columns.len(), "{}", g.key));
        }
        // Judged once a rate is wanted.
        assert!(rows(&e, "judged").is_empty());
        make(&mut e, &["want 5"]);
        until_shown(&mut e, SIZE, "a judgement", |e| !rows(e, "judged").is_empty());
        assert!(rows(&e, "judged")[0][0].text.contains("64x40"));
    }
}

/// A node given two storages of one world is told of for information: in the status, in the log
/// once, however many pipelines are made of it, and in the words of the node, naming both inputs
/// and storages; no reason names it, and no other node is told of.
#[test]
fn a_node_given_two_storages_is_told_of_and_nothing_is_wrong() {
    let text = common::two_storages(common::pipeline_text("discover").into());
    let mut e = editor_of(&common::shared("discover-two-storages-", &text), "discover", &[]);
    until_shown(&mut e, SIZE, "frames", |e| e.compiled() && open(e).session.status().is_some_and(|s| !s.ran.is_empty()));
    let apart = open(&e).session.status().unwrap().apart.clone();
    let [a] = &apart[..] else { panic!("one node instance: {apart:?}") };
    let rows = rows(&e, "apart");
    assert!(rows.len() == 1 && rows[0][0].item == Some(Item::NodeInstance(a.instance.clone())) && rows[0][1].text == a.to_string(), "{rows:?}");
    assert_eq!(said(&e, Kind::Other).iter().filter(|l| **l == a.to_string()).count(), 1);
    let g = open(&e).doc.graph().clone();
    for n in &g.instances {
        let lines = mr_editor::explain::item(&e, open(&e), &Item::NodeInstance(n.id.clone()));
        let told = lines.iter().filter(|l| l.starts_with("For information: ")).count();
        assert_eq!(told, usize::from(n.id == a.instance), "{}: {lines:?}", n.id);
    }
    assert!(open(&e).session.reasons().is_empty());
    // Neither the pipeline restarted nor another compiled of the same has anything new to say of it.
    for (line, kind) in [("restart", Kind::Restart), ("option fuse 0", Kind::Compiled)] {
        let done = |e: &Editor| said(e, kind).iter().filter(|l| *l == "restarted" || *l == "compiled").count();
        let before = done(&e);
        make(&mut e, &[line]);
        until_shown(&mut e, SIZE, line, |e| done(e) > before && e.compiled() && open(e).session.status().is_some_and(|s| !s.ran.is_empty()));
        assert_eq!(open(&e).session.status().unwrap().apart, apart, "{line}");
        assert_eq!(said(&e, Kind::Other).iter().filter(|l| **l == a.to_string()).count(), 1, "{line}");
    }
}

#[test]
fn builds_appear_once_made() {
    let mut e = editor("spine", &[]);
    until_shown(&mut e, SIZE, "a build", |e| {
        open(e).session.status().is_some_and(|s| !s.builds.is_empty()) && !said(e, Kind::Build).is_empty()
    });
    let status = open(&e).session.status().unwrap().clone();
    assert_eq!(rows(&e, "builds").len(), status.builds.len());
    assert!(rows(&e, "builds").iter().all(|r| r[0].item.is_some()));
    // Each is said once, with where it is.
    assert_eq!(said(&e, Kind::Build).len(), status.builds.len(), "{:?}", said(&e, Kind::Build));
    let built = e.log.iter().find(|l| l.kind == Kind::Build).unwrap();
    assert_eq!(built.place, status.builds[0].function);
}

/// A knob whose value code holds is built beside the picture running: while it is, that is said over
/// the picture and every frame is the one before the change; built, the picture is the changed one. One
/// whose code does not build is said, with why, over the picture of before, which goes on.
#[test]
fn a_change_is_built_beside_the_picture_and_refused_over_it() {
    if !common::holding_opens() {
        return;
    }
    let line = common::HELD_KNOB;
    let sources = mr_testing::recorded::Sources::default();
    let source = common::own_dir().file("holding.rs");
    fs::write(&source, common::holding(common::pipeline_text("spine").into())).unwrap();
    let mut e = editor_of(&source.to_string_lossy(), "spine", &[]);
    common::run_of(&mut e, mr_testing::recorded::library(&sources));
    // Its values once it stands: frames give no other however many are made.
    let settled = |e: &mut Editor| {
        let last = RefCell::new(None);
        until_shown(e, SIZE, "a picture that stands", |e| {
            let s = &open(e).session;
            let now = matches!(s.state(), State::Runs { .. } | State::NotAsShown(_)).then(|| (s.counts().1, s.outputs().first().map(|o| o.words.clone())));
            let mut last = last.borrow_mut();
            match (&*last, now) {
                (Some((n, was)), Some((k, is))) if *was == is => is.is_some() && k > n + 5,
                (_, now) => {
                    *last = now;
                    false
                }
            }
        });
        open(e).session.outputs()[0].words.to_vec()
    };
    let over = |e: &Editor| mr_editor::ui::mark(&open(e).session.state(), false).map_or(String::new(), |m| m.label);
    let was = settled(&mut e);
    let held = sources.lock().unwrap();
    make(&mut e, &[line]);
    until_shown(&mut e, SIZE, "the build under way", |e| open(e).session.state() == State::Building);
    let frames = open(&e).session.counts().1;
    until_shown(&mut e, SIZE, "frames meanwhile", |e| {
        assert!(open(e).session.outputs()[0].words[..] == was[..], "another picture before its code is built");
        open(e).session.counts().1 > frames + 5
    });
    assert!(over(&e).starts_with("building"), "{}", over(&e));
    drop(held);
    until_shown(&mut e, SIZE, "the change", |e| matches!(open(e).session.state(), State::Runs { .. }) && open(e).session.outputs()[0].words[..] != was[..]);
    let now = settled(&mut e);
    // No build from here on is made: recording its source panics.
    let poisoning = sources.clone();
    assert!(std::thread::spawn(move || { let _held = poisoning.lock(); panic!("planted") }).join().is_err());
    make(&mut e, &[&line.replace(" 8", " 3")]);
    until_shown(&mut e, SIZE, "the refusal", |e| !said(e, Kind::Refused).is_empty() && matches!(open(e).session.state(), State::NotAsShown(_)));
    assert!(said(&e, Kind::Refused).iter().any(|l| l.contains("its build panicked")), "{:?}", said(&e, Kind::Refused));
    assert!(over(&e).contains("does not compile"), "{}", over(&e));
    assert!(settled(&mut e) == now, "another picture than before the change refused");
}

#[test]
fn a_failure_appears_and_clears_on_restart() {
    let mut e = editor("plain", &[]);
    common::run_near_only(&mut e);
    until_shown(&mut e, SIZE, "a frame", |e| !open(e).session.outputs().is_empty());
    assert!(group(&e, "reasons").is_none());
    let near = e.pose.unwrap();
    e.pose = Some(common::far_off(near));
    until_shown(&mut e, SIZE, "the failure", |e| matches!(open(e).session.state(), State::Failed(_)));
    let why = rows(&e, "reasons");
    assert!(why.len() == 1 && why[0][0].item.is_some() && why[0][1].text.starts_with("refused"), "{why:?}");
    assert_eq!(said(&e, Kind::Failure).len(), 1);
    e.pose = Some(near);
    make(&mut e, &["restart"]);
    until_shown(&mut e, SIZE, "the restart", |e| e.compiled() && matches!(open(e).session.state(), State::Runs { .. } | State::Building));
    assert!(group(&e, "reasons").is_none());
    // Asked for, then done; it did not fail again on the way.
    assert_eq!(said(&e, Kind::Restart), ["restarting", "restarted"]);
    assert_eq!(said(&e, Kind::Failure).len(), 1);
}

#[test]
fn the_library_lists_everything_once() {
    let e = Editor::launched(Launch::TestThread);
    let lib = mr_parts::library();
    let of = |filter: &str, section: &str| catalogue::sections(&e.library, filter).into_iter().find(|s| s.0 == section).unwrap().1;
    let mut names: Vec<String> = of("", NODES).iter().flat_map(|g| g.entries.iter().map(|e| e.key.clone())).collect();
    names.sort();
    let mut declared: Vec<String> = lib.nodes().iter().map(|c| c.0.to_string()).collect();
    declared.sort();
    assert_eq!(names, declared);
    for g in of("", NODES) {
        assert!(e.library.node_types.iter().any(|t| t.name == g.name), "{}", g.name);
    }
    let worlds: Vec<String> = of("", WORLDS).iter().flat_map(|g| g.entries.iter().map(|e| e.key.clone())).collect();
    assert_eq!(worlds, mr_parts::worlds().iter().map(|w| w.0.to_string()).collect::<Vec<_>>());
    assert_eq!(e.library.api_facts.len(), lib.apis().len());
    // Every port's type is listed with the port.
    for (name, make) in lib.nodes() {
        for p in &make().inputs {
            let port = format!("{name}.{}", p.name);
            assert_eq!(e.library.edge_types.iter().filter(|t| t.taken.contains(&port)).count(), 1, "{port}");
        }
    }
    // Filtered by words anywhere.
    let one = declared[0].as_str();
    assert!(of(one, NODES).iter().any(|g| g.entries.iter().any(|e| e.key == one)));
    assert!(of("no such words anywhere at all", NODES).is_empty());
    // A score is its node's alone.
    let scores = Scores::parse("a vs b (x)\tout\t3/4\tk=1\nab vs b (x)\tout\t4/4\n");
    let mine = scores.of("a").unwrap();
    assert_eq!((mine.len(), mine[0].0, mine[0].1.len()), (1, "a vs b (x)", 1));
    assert!(Scores::parse("broken").of("a").is_err());
    let files = fs::read_dir(format!("{ROOT}/{}", mr_core::guard::NODE_SCORES)).unwrap();
    let recorded = Scores::parse(&files.map(|f| fs::read_to_string(f.unwrap().path()).unwrap()).collect::<String>());
    assert!(declared.iter().any(|c| !recorded.of(c).unwrap().is_empty()));
}

#[test]
fn the_log_is_filtered_and_copied() {
    let mut e = editor("spine", &[]);
    // A feature the world's lines set may reach a pipeline running without it, which refuses it and
    // is compiled anew: the log is read once nothing is under way.
    until_shown(&mut e, SIZE, "a frame", |e| e.compiled() && !open(e).session.outputs().is_empty());
    let instance = open(&e).doc.graph().instances[0].id.clone();
    assert!(!refused(&mut e, "redo").is_empty());
    let lines = |e: &Editor, k: Kind| e.lines().filter(|l| l.kind == k).count();
    let compiled = lines(&e, Kind::Compiled);
    assert!(compiled > 0);
    assert_eq!(lines(&e, Kind::Command), 1);
    make(&mut e, &["log-kind commands off"]);
    assert_eq!((lines(&e, Kind::Compiled), lines(&e, Kind::Command)), (compiled, 0));
    make(&mut e, &["copy-log"]);
    let copied = e.to_clipboard.take().unwrap();
    assert!(copied.contains("compiled") && !copied.contains("commands"), "{copied}");
    assert_eq!(copied.lines().count(), e.lines().map(|l| l.text.lines().count()).sum::<usize>());
    make(&mut e, &["log-kind commands on"]);
    assert_eq!(lines(&e, Kind::Command), 1);
    assert!(Command::parse("log-kind some off").is_err());
    // A knob refused is said with its node, whatever else was refused before.
    let on_its_instance = |e: &Editor| e.log.iter().any(|l| matches!(l.kind, Kind::Refused | Kind::Reason) && l.place.starts_with(&instance));
    assert!(!on_its_instance(&e));
    let k = format!("knob {instance} nothing 1");
    make(&mut e, &[&k]);
    until_shown(&mut e, SIZE, "the refusal on its node instance", on_its_instance);
    // An item of a pipeline named is selected, its pipeline shown.
    let name = open(&e).doc.name();
    make(&mut e, &["new", &format!("pick instance {instance} of {name}")]);
    assert_eq!((open(&e).doc.name(), open(&e).selected.clone()), (name.clone(), vec![Item::NodeInstance(instance)]));
    assert!(refused(&mut e, &format!("pick instance nothing_there of {name}")).contains("has no"));
}

#[test]
fn groups_are_remembered_and_a_node_added_is_selected() {
    let mut e = editor("spine", &["section status/builds off", "section library/type a b on", "filter some words"]);
    assert!(!e.section("status/builds", true) && e.section("library/type a b", false) && e.section("status/edges", true));
    assert_eq!(e.filter, "some words");
    assert_eq!(prefs::read_sections(&prefs::sections(&e.sections)).unwrap(), e.sections);
    assert!(prefs::read_sections("maybe x").is_err());
    let (node, n) = (e.library.nodes()[0].0, open(&e).doc.graph().instances.len());
    make(&mut e, &["ask instance", &format!("choose {node}")]);
    let instances = &open(&e).doc.graph().instances;
    assert_eq!((instances.len(), instances[n].node.as_str()), (n + 1, node));
    assert_eq!(open(&e).selected, vec![Item::NodeInstance(instances[n].id.clone())]);
    make(&mut e, &["ask instance"]);
    assert!(refused(&mut e, "choose nothing_there").contains("nothing_there"));
}

/// The texts `app` paints, every pane in view.
fn painted(app: &mut App, ctx: &egui::Context, time: f64, events: Vec<egui::Event>) -> Vec<(String, egui::Rect)> {
    common::painted_at(egui::vec2(1600.0, 1600.0), app, ctx, time, events)
}

#[test]
fn a_name_clicked_in_the_status_is_selected() {
    let ctx = egui::Context::default();
    let mut app = App::new(&[common::source("spine")], None, Launch::TestThread);
    let mut lines = vec!["dock status centre", "dock text bottom", "show library", "show log"];
    lines.extend(["section status/frames off", "section status/counts off", "section status/builds off"]);
    app.logic(&ctx);
    lines.iter().for_each(|l| app.editor.push(Command::parse(l).unwrap()));
    let (t, mut time) = (Instant::now(), 0.0);
    let mut frame = |app: &mut App, events| {
        time += 1.0 / 60.0;
        std::thread::sleep(Duration::from_millis(2));
        painted(app, &ctx, time, events)
    };
    while !app.editor.shown().is_some_and(|o| o.session.status().is_some_and(|s| !s.placement.is_empty())) {
        assert!(t.elapsed() < Duration::from_secs(600));
        frame(&mut app, vec![]);
    }
    for _ in 0..60 {
        frame(&mut app, vec![]);
    }
    let texts = frame(&mut app, vec![]);
    let instance = app.editor.shown().unwrap().doc.graph().instances[0].id.clone();
    // The placement's row: the node instance's id in the status pane, beside its node.
    let node = app.editor.shown().unwrap().doc.graph().instances[0].node.clone();
    let row = texts.iter().find(|a| a.0 == instance && texts.iter().any(|b| b.0 == node && (b.1.center().y - a.1.center().y).abs() < 6.0 && b.1.left() > a.1.right()));
    let at = row.unwrap_or_else(|| panic!("no row of {instance}: {:?}", texts.iter().map(|t| &t.0).collect::<Vec<_>>())).1.center();
    let click = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(&mut app, vec![egui::Event::PointerMoved(at)]);
    frame(&mut app, vec![click(true)]);
    frame(&mut app, vec![click(false)]);
    frame(&mut app, vec![]);
    assert_eq!(app.editor.shown().unwrap().selected, vec![Item::NodeInstance(instance)]);
}

/// What the last frame ran, as it is marked beside the lines: each node the pipeline places
/// (all but the two finding light no view asks for) is listed with the most times one of its functions ran, as the status's functions give it;
/// once nothing the spine reads changes, a frame runs some node not at all (listed with 0,
/// marked as unchanged). The marks are of the pipeline shown: the one made as the file was opened,
/// before a world was chosen, asks for no feature and places no node of one, and it is shown until
/// the pipeline of what was chosen gives a frame.
#[test]
fn the_lines_are_marked_with_what_the_last_frame_ran() {
    let mut e = Editor::launched(Launch::TestThread);
    let listed = |e: &Editor| open(e).session.status().map(|s| (cost::ran(open(e).doc.graph(), s), s.ran.clone()));
    let ran_some = |e: &Editor| e.compiled() && listed(e).is_some_and(|(_, ran)| !ran.is_empty());
    // Paused, a pipeline gives its first frame and stays at it.
    make(&mut e, &["pause", &format!("open {}", common::source("spine"))]);
    until_shown(&mut e, SIZE, "the first frame as opened", ran_some);
    make(&mut e, &common::shipped_lines("spine").iter().map(String::as_str).collect::<Vec<_>>());
    let (instances, ran) = listed(&e).unwrap();
    let of_features = ["arriving", "openness", "share"];
    assert!(!ran.is_empty() && instances.iter().all(|n| !of_features.contains(&n.0.as_str())), "{instances:?}");
    // Running, it follows what was chosen; made anew while paused, it stays at its first frame.
    make(&mut e, &["run"]);
    until_shown(&mut e, SIZE, "the pipeline of the world chosen", |e| e.compiled());
    make(&mut e, &["pause", "restart"]);
    until_shown(&mut e, SIZE, "its first frame", ran_some);
    let (instances, ran) = listed(&e).unwrap();
    // Read for the features bounces and occlusion alone: not there while neither is requested.
    let unasked = ["arriving", "openness"];
    let mut ids: BTreeSet<_> = open(&e).doc.graph().instances.iter().map(|n| n.id.clone()).collect();
    assert!(unasked.iter().all(|n| ids.remove(*n)), "{ids:?}");
    assert_eq!(instances.iter().map(|n| n.0.clone()).collect::<BTreeSet<_>>(), ids, "every node instance is placed");
    for (id, most) in &instances {
        let theirs = ran.iter().filter(|r| r.rsplit_once('.').unwrap().0 == id).count();
        assert!(*most <= theirs && (*most > 0) == (theirs > 0), "{id}: {most} of {ran:?}");
    }
    make(&mut e, &["run"]);
    until_shown(&mut e, SIZE, "a node instance unchanged", |e| listed(e).is_some_and(|(instances, _)| instances.iter().any(|n| n.1 == 0)));
}

/// The times beside the lines from those the run measured: per node (input, output), its
/// functions' time summed (a node of several functions shows their sum), averaged over the frames
/// kept of it (a status seen again is not another frame), its share of all; a node run on a device is
/// not measured, neither shown as costing nothing nor shared in; a frame that ran nothing changes nothing,
/// one that ran some nodes nothing of the others.
#[test]
fn the_heat_map_shows_each_nodes_share_of_the_frames_measured_time() {
    let ms = |m: u64| Some(Duration::from_millis(m));
    let frame = |h: u64| {
        let mut s = mr_core::Status::unmade(None, vec![]);
        s.times = [("h.f", ms(h)), ("l.f", ms(1)), ("d.f", None), ("m.a", ms(2)), ("m.b", ms(3))].map(|(f, t)| (f.to_string(), t)).to_vec();
        s
    };
    let mut heat = cost::Heat::default();
    heat.feed(&frame(30));
    heat.feed(&frame(30));
    heat.feed(&frame(50));
    let costs = heat.costs();
    let cost = |id: &str| costs.iter().find(|c| c.0 == id).unwrap().1;
    assert_eq!(cost("h").took, Duration::from_millis(40), "the mean of two frames: {costs:?}");
    assert_eq!(cost("m").took, Duration::from_millis(5), "the sum of its functions: {costs:?}");
    assert!(cost("h").share > cost("m").share && cost("m").share > cost("l").share, "{costs:?}");
    assert_eq!((cost("d").took, cost("d").share, cost("d").unmeasured), (Duration::ZERO, 0.0, 1), "not measured");
    assert_eq!(cost("d").said(), "not measured (1 on a device)");
    assert_eq!(cost("h").said(), "40.00 ms · 87 %");
    // Several of one call: together.
    let both = cost::InstanceCost::sum([cost("h"), cost("l"), cost("d")].into_iter()).unwrap();
    assert_eq!((both.took, both.unmeasured), (Duration::from_millis(41), 1));
    assert!((both.share - 41.0 / 46.0).abs() < 1e-5 && cost::InstanceCost::sum(std::iter::empty()).is_none());
    let shares: f32 = costs.iter().map(|c| c.1.share).sum();
    let took: Duration = costs.iter().map(|c| c.1.took).sum();
    assert!((shares - 1.0).abs() < 1e-5 && took == Duration::from_millis(46), "{costs:?}");
    for _ in 0..cost::WINDOW {
        heat.feed(&frame(10));
        heat.feed(&frame(12));
    }
    assert_eq!(heat.costs().iter().find(|c| c.0 == "h").unwrap().1.took, Duration::from_millis(11), "the last frames only");
    let kept = heat.costs();
    heat.feed(&mr_core::Status::unmade(None, vec![]));
    assert_eq!(heat.costs(), kept, "a frame that ran nothing measured nothing");
    // Frames that ran one node alone, as a still scene's are, take no other's time away.
    let alone = |m: u64, placed: &[&str]| {
        let mut s = mr_core::Status::unmade(None, vec![]);
        s.times = vec![("a.f".into(), ms(m))];
        s.placement = placed.iter().map(|n| (n.to_string(), vec![])).collect();
        s
    };
    (0..2 * cost::WINDOW as u64).for_each(|k| heat.feed(&alone(1 + k % 2, &["h", "l", "d", "m", "a"])));
    let costs = heat.costs();
    for (id, was) in &kept {
        let now = costs.iter().find(|c| c.0 == *id).unwrap_or_else(|| panic!("{id} in {costs:?}")).1;
        assert_eq!((now.took, now.unmeasured), (was.took, was.unmeasured), "{id}");
    }
    // One the pipeline holds no more goes.
    heat.feed(&alone(3, &["l", "a"]));
    assert_eq!(heat.costs().iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["a", "l"]);
}

/// The heat map's toggle: off, as by default, the run is not asked to measure and gives no
/// times; on, it measures every function a frame runs and each node of the pipeline gets its time,
/// their shares summing to the whole and their times to at most the frame's measured time; off
/// again, the times stop.
#[test]
fn the_heat_map_asks_the_run_for_times_only_while_on() {
    let mut e = editor("spine", &[]);
    let times = |e: &Editor| open(e).session.status().map(|s| s.times.clone());
    until_shown(&mut e, SIZE, "a frame ran", |e| open(e).session.status().is_some_and(|s| !s.ran.is_empty()));
    assert!(!open(&e).doc.around().options.time_functions && times(&e).unwrap().is_empty(), "off by default");
    e.push(boundary::timed(true));
    until_shown(&mut e, SIZE, "times measured", |e| times(e).is_some_and(|t| !t.is_empty()));
    let status = open(&e).session.status().unwrap().clone();
    let mut heat = cost::Heat::default();
    heat.feed(&status);
    let costs = heat.costs();
    let measured: Duration = status.times.iter().filter_map(|t| t.1).sum();
    let ids: BTreeSet<_> = status.instance_times().into_iter().map(|n| n.0).collect();
    assert_eq!(costs.iter().map(|c| c.0.clone()).collect::<BTreeSet<_>>(), ids, "every node instance timed");
    assert!(costs.iter().map(|c| c.1.took).sum::<Duration>() <= measured, "{costs:?}");
    let shares: f32 = costs.iter().map(|c| c.1.share).sum();
    assert!(measured.is_zero() || (shares - 1.0).abs() < 1e-4, "{costs:?}");
    e.push(boundary::timed(false));
    until_shown(&mut e, SIZE, "times no longer measured", |e| times(e).is_some_and(|t| t.is_empty()));
}

/// The Cost pane: shown, the shown pipeline's frames are measured and the last one comes as rows,
/// one per function it ran (each run counted), each part outside them, and `unaccounted`, their
/// times summing to the frame's; hidden again, the measuring it turned on stops.
#[test]
fn the_cost_pane_accounts_for_the_whole_frame_while_shown() {
    let mut e = editor("spine", &[]);
    let times = |e: &Editor| open(e).session.status().map(|s| s.times.clone());
    until_shown(&mut e, SIZE, "a frame ran", |e| open(e).session.status().is_some_and(|s| !s.ran.is_empty()));
    assert!(open(&e).session.cost().is_none() && times(&e).unwrap().is_empty(), "off by default");
    make(&mut e, &["show cost"]);
    until_shown(&mut e, SIZE, "a frame measured", |e| open(e).session.cost().is_some_and(|c| !c.status.ran.is_empty()));
    let c = open(&e).session.cost().unwrap().clone();
    let rows = cost::rows(&c);
    for f in &c.status.ran {
        let row = rows.iter().find(|r| r.what == *f).unwrap_or_else(|| panic!("{f}: {rows:?}"));
        assert_eq!(row.runs, Some(c.status.ran.iter().filter(|r| *r == f).count()), "{f}");
    }
    let parts = ["set knobs and inputs", "inputs: the worlds' and the driven values", "ask the renderer's status"];
    assert!(parts.iter().all(|p| rows.iter().any(|r| r.what == *p)), "{rows:?}");
    assert!(rows.iter().any(|r| r.what == cost::UNACCOUNTED), "never hidden");
    let sum: Duration = rows.iter().filter_map(|r| r.took).sum();
    assert_eq!(sum, c.whole, "{rows:?}");
    assert!(rows.windows(2).all(|w| w[0].took >= w[1].took), "largest first");
    let cells = cost::cells(&c, open(&e).doc.graph());
    assert!(cells.iter().any(|r| matches!(r[0].item, Some(Item::NodeInstance(_)))), "a function's row names its node instance: {:?}", c.status.times);
    make(&mut e, &["show status"]);
    // A frame measured that ran no function holds no times either: the measuring is off once
    // the option is, and the cost goes with it.
    let off = |e: &Editor| !open(e).doc.around().options.time_functions && open(e).session.cost().is_none();
    until_shown(&mut e, SIZE, "no longer measured", |e| off(e) && times(e).is_some_and(|t| t.is_empty()));
}

/// The Explain pane: nothing selected, the legend (every mark of the one table); a node instance
/// selected, its node's documentation and its ports with their types and feeders; an edge,
/// its two ends and its type.
#[test]
fn the_explain_pane_gives_the_legend_or_the_selection_in_sentences() {
    use mr_editor::explain::{self, Explained, MARKS};
    let mut e = editor("spine", &[]);
    make(&mut e, &["show explain"]);
    assert_eq!(explain::of(&e), Explained::Legend);
    assert!(!MARKS.is_empty() && MARKS.iter().all(|m| !m.mark.is_empty() && !m.means.is_empty()));
    let said = |e: &Editor| match explain::of(e) {
        Explained::Said(l) => l,
        Explained::Legend => panic!("the legend, not the selection"),
    };
    let g = open(&e).doc.graph().clone();
    let instance = g.edges.iter().find_map(|x| g.instances.iter().find(|n| n.id == x.to.instance)).unwrap();
    make(&mut e, &[&format!("pick instance {}", instance.id)]);
    let lines = said(&e);
    let doc = e.library.node(&instance.node).unwrap().doc.trim();
    assert!(lines[0].contains(&instance.node) && lines[0].contains(doc), "{lines:?}");
    for x in g.edges.iter().filter(|x| x.to.instance == instance.id) {
        let ty = e.library.edge_type(&g, x).unwrap();
        let line = format!("Input `{}` takes `{ty}`, fed by", x.to.port);
        assert!(lines.iter().any(|l| l.starts_with(&line) && l.contains(&x.from.to_string())), "{line}: {lines:?}");
    }
    let x = &g.edges[0];
    make(&mut e, &[&format!("pick edge {} {}", x.from, x.to)]);
    let lines = said(&e);
    let ty = e.library.edge_type(&g, x).unwrap();
    assert_eq!(lines[0], format!("The edge from `{}` to `{}` carries `{ty}`.", x.from, x.to));
    make(&mut e, &["pick -"]);
    assert_eq!(explain::of(&e), Explained::Legend);
}

/// A mark is drawn by its key and reads its look from the key's row: every key has its
/// row, in the order of the keys, so a mark drawn outside the table cannot exist.
#[test]
fn every_mark_drawn_is_a_row_of_the_table() {
    use mr_editor::explain::{Key, MARKS};
    assert_eq!(MARKS.len(), Key::COUNT);
    for (i, m) in MARKS.iter().enumerate() {
        assert_eq!(m.key as usize, i, "{}: out of the keys' order", m.mark);
    }
}

/// A glyph or text of a mark stands once (lib.rs's `glyph!`): no source that draws marks writes
/// it as a literal.
#[test]
fn no_glyph_of_a_mark_is_written_where_the_marks_are_drawn() {
    let drawn = ["ui/beside.rs", "ui/knobs.rs", "ui/explain.rs", "ui/hint.rs", "ui/inspector.rs", "ui/lines.rs", "ui/text.rs", "cost.rs", "explain.rs"];
    for file in drawn {
        let text = std::fs::read_to_string(format!("{}/src/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        for line in text.lines().filter(|l| !l.trim_start().starts_with("//") && !l.contains("pub const")) {
            for g in mr_editor::explain::GLYPHS {
                assert!(!line.contains(g), "{file} writes {g:?}: {line}");
            }
        }
    }
}

/// The command observing the plain pipeline's hits under the name `hits`.
fn observing() -> String {
    let g = mr_testing::pipeline_fed("plain");
    let edge = mr_testing::edge_between(&g, &mr_testing::rays(&g).id, &mr_testing::shown(&g).id);
    format!("observe {} {} hits", edge.from, edge.to)
}

/// The tiles of value `value`, each its rectangle.
fn tiles(h: &Hand, value: &str) -> Vec<egui::Rect> {
    h.clipped.iter().filter(|t| t.0.contains(&format!(" · {value} shows "))).map(|t| t.2).collect()
}

/// A value taken out of the View has a pane of its own: its tile is drawn there once and not among
/// the View's, with its menu and legend, dragged, torn out and docked back as every pane, and
/// taken back by its menu; the pipeline's frames have the size of its first value's tile whichever
/// pane is drawn first; the pipeline closed, the pane is gone.
#[test]
fn a_value_is_taken_out_of_the_view_into_a_pane_of_its_own() {
    let mut h = Hand::new("plain", "wait compiled");
    h.run(&observing());
    h.settle();
    let place = |h: &Hand| h.app.editor.docks.taken().first().map(|p| h.app.editor.docks.place(*p));
    let kept = |h: &Hand| h.app.editor.shown().unwrap().doc.around().apart("hits");
    assert_eq!((tiles(&h, "hits").len(), tiles(&h, "image").len(), place(&h)), (1, 1, None));
    let tab = "👁 hits";
    h.run("view-pane hits left");
    h.settle();
    assert_eq!((place(&h), kept(&h)), (Some(Place::Group(docks::Group::Left)), Some(Place::Group(docks::Group::Left))));
    let (own, view) = (tiles(&h, "hits"), tiles(&h, "image"));
    assert!(own.len() == 1 && view.len() == 1 && own[0].max.x < 500.0 && view[0].min.x > 500.0, "{own:?} {view:?}");
    assert!(own[0].contains_rect(egui::Rect::from_center_size(own[0].center(), egui::vec2(50.0, 50.0))) && h.seen(tab).is_some());
    // The size is of `image`'s tile, though the pane of `hits` is drawn before it.
    std::thread::sleep(Duration::from_millis(200));
    h.settle();
    let size = h.app.editor.shown().unwrap().session.size().unwrap();
    assert_eq!(size, [view[0].width().round() as u32, view[0].height().round() as u32]);
    // The View behind another tab, the pipeline is asked for the value in the pane alone.
    h.run("tab keys right 0");
    let asked = |h: &Hand| h.app.editor.shown().unwrap().session.status().and_then(|s| s.asking.asked.clone());
    for _ in 0..500 {
        if asked(&h).is_some_and(|a| a == ["hits"]) {
            break;
        }
        h.frames(1);
    }
    assert_eq!(asked(&h), Some(vec!["hits".to_string()]));
    h.run("tab view right 0");
    h.settle();
    // Dragged to the bottom dock's strip.
    let from = h.find(tab).center();
    h.drag(from, egui::pos2(500.0, h.size.y - 4.0), LEFT);
    h.settle();
    assert_eq!((place(&h), kept(&h)), (Some(Place::Group(docks::Group::Bottom)), Some(Place::Group(docks::Group::Bottom))));
    assert!(tiles(&h, "hits").len() == 1 && tiles(&h, "hits")[0].min.y > 300.0);
    // As a field, its legend and its menu are in its pane.
    h.run("show-as hits by t");
    let legend = "max: 99th percentile";
    for _ in 0..500 {
        if h.seen(legend).is_some() {
            break;
        }
        h.frames(1);
    }
    let own = tiles(&h, "hits")[0];
    assert!(own.contains_rect(h.find(legend)) && own.contains_rect(h.find("t ⏷")), "{own:?}");
    // Torn out by its tab's menu; its window closed, it is back in the dock.
    let at = h.find(tab).center();
    h.menu(at);
    h.press("↗ Open in a window of its own");
    h.settle();
    assert_eq!((place(&h), tiles(&h, "hits").len()), (Some(Place::Window), 1));
    h.press("↙");
    h.settle();
    assert_eq!((place(&h), kept(&h)), (Some(Place::Group(docks::Group::Bottom)), Some(Place::Group(docks::Group::Bottom))));
    // Sent nowhere it has no pane, shown again it is where it was.
    h.run("goes hits nowhere");
    assert_eq!(place(&h), None);
    h.run("goes hits view");
    assert_eq!(place(&h), Some(Place::Group(docks::Group::Bottom)));
    h.run("view-pane hits bottom");
    // Back by the tile's menu, and out again.
    h.settle();
    h.press("t ⏷");
    h.press("↩ Back into the View");
    h.settle();
    assert_eq!((place(&h), kept(&h), tiles(&h, "hits").len()), (None, None, 1));
    assert!(tiles(&h, "hits")[0].min.x > 500.0, "{:?}", tiles(&h, "hits"));
    h.press("t ⏷");
    h.press("take out into a pane of its own");
    h.settle();
    assert_eq!((place(&h), tiles(&h, "hits").len()), (Some(Place::Group(docks::Group::RightLower)), 1));
    h.run("discard");
    h.frames(3);
    assert!(h.app.editor.docks.taken().is_empty() && h.seen(tab).is_none());
}

/// Where a value taken out is, is kept with its pipeline: the editor started again has the pane
/// there, the other panes as they were.
#[test]
fn a_value_taken_out_is_where_it_was_after_a_restart() {
    let dir = mr_testing::Scratch::new("editor-taken").file("config");
    let ctx = egui::Context::default();
    let mut app = App::kept(&[common::source("plain")], None, dir.to_path_buf(), Launch::TestThread);
    for l in ["pause", &observing(), "view-pane hits left", "tab keys left 0", "collapse left on", "view-pane image window"] {
        app.editor.push(Command::parse(l).unwrap());
    }
    app.logic(&ctx);
    app.editor.settle();
    let places = |app: &App| app.editor.docks.taken().iter().map(|p| (app.editor.taken(*p).unwrap().1.to_string(), app.editor.docks.place(*p))).collect::<Vec<_>>();
    let was = places(&app);
    assert_eq!(was, [("hits".to_string(), Place::Group(docks::Group::Left)), ("image".to_string(), Place::Window)]);
    let text = app.editor.docks.text();
    app.editor.push(Command::Quit);
    app.logic(&ctx);
    assert!(app.editor.leave);
    drop(app);
    let mut app = App::kept(&[], None, dir.to_path_buf(), Launch::TestThread);
    app.logic(&ctx);
    assert_eq!((places(&app), app.editor.docks.text()), (was, text));
    assert!(app.editor.docks.visible(Pane::TEXT));
    drop(app);
    let _ = fs::remove_dir_all(&dir);
}

/// The values taken out of the View are panes as those of the table are: each in one place,
/// wherever it goes and whatever the other does; taken back, the panes of the table are as sound
/// as without them.
#[test]
fn every_value_taken_out_goes_everywhere_and_is_in_one_place() {
    use docks::Docks;
    let [a, b] = [Pane::View(0), Pane::View(1)];
    let all = |d: &Docks| {
        let groups = docks::Group::ALL.iter().flat_map(|g| d.tabs(g.0).panes.clone());
        groups.chain(d.centre).chain(d.windows.iter().map(|w| w.pane)).collect::<Vec<_>>()
    };
    let once = |d: &Docks, with: &[Pane]| {
        let held = all(d);
        assert_eq!(held.len(), Pane::all().count() + with.len(), "{d:?}");
        assert!(Pane::all().chain(with.iter().copied()).all(|p| held.contains(&p) && d.holds(p)), "{d:?}");
        assert!(docks::Group::ALL.iter().all(|g| d.tabs(g.0).front < d.tabs(g.0).panes.len().max(1)), "{d:?}");
    };
    for from in Place::ALL {
        for to in Place::ALL {
            let mut d = Docks::default();
            d.take_out(&[(a, from), (b, to)]);
            once(&d, &[a, b]);
            assert_eq!(d.place(b), to);
            d.put(a, to);
            assert_eq!(d.place(a), to);
            once(&d, &[a, b]);
            d.show(a);
            assert!(d.visible(a));
            // Its text form says the panes of the table alone.
            once(&Docks::parse(&d.text()).unwrap(), &[]);
            d.take_out(&[(a, to)]);
            once(&d, &[a]);
            assert!(!d.holds(b));
            d.take_out(&[]);
            once(&d, &[]);
            assert_eq!(Docks::parse(&d.text()).unwrap(), d);
        }
    }
}

/// The data nodes keep on disk stands beside the builds, each with its own size and limit.
#[test]
fn the_data_kept_on_disk_is_listed_beside_the_builds() {
    use mr_editor::kept::{Disk, Keeps};
    let e = editor("spine", &[]);
    let files = |files, bytes, at: &str| Keeps::Files { files, bytes, at: at.into() };
    let disk = Disk {
        limit: Ok(4_000_000_000),
        apis: vec![("one", files(2, 3_000, "/builds")), ("other", Keeps::None("a reason"))],
        data_limit: Ok(5_000_000),
        data: files(7, 2_000_000, "/data"),
    };
    let groups = report::groups(open(&e), &e.library, Some(&disk));
    let of = |key: &str| groups.iter().find(|g| g.key == key).unwrap();
    let texts = |key: &str| of(key).rows.iter().map(|r| r.iter().map(|c| c.text.clone()).collect::<Vec<_>>()).collect::<Vec<_>>();
    assert_eq!((of("kept").summary.as_str(), of("data").summary.as_str()), ("3.0 kB of at most 4.0 GB", "2.0 MB of at most 5.0 MB"));
    assert_eq!(texts("kept")[0], ["one", "2", "3.0 kB", "/builds"]);
    assert_eq!(texts("data"), [["node instances", "7", "2.0 MB", "/data"]]);
    assert!(matches!(Command::parse("clear-data"), Ok(Command::ClearData)));
}
