//! A pipeline's Rust source not built in, opened, runs in the worker of its host: what it shows
//! is what the same pipeline shows run here, its own node known to the editor. Its source
//! edited, the host is built anew and its worker swapped in once it gave a frame, the old one
//! giving frames until then, the knobs set live set again (said where its node instances no longer
//! take them); a source that does not build keeps the old one running, cargo's diagnostic its
//! reason. A structural edit of its document is refused, naming the line that made the node
//! instance. The document is the source's text: typed, saved (which builds it), drafted, copied,
//! its file's changes on disk under the text typed held apart; a source that does not build opens
//! all the same, nothing running until it builds; the first edit of a shipped pipeline is made in
//! the user's own copy of it.
use mr_testing::Scratch;
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

use mr_core::{BuiltPipeline, pipeline::Build};
use mr_editor::{
    App,
    boundary::Around,
    command::{Asked, Command, Of, Which},
    choose::Choice,
    doc::{Document, Edit, EdgeId, Item, Made, Typing},
    editor::{Open, Running},
    session::{Drive, Launch, Leaving, Session, State},
};

#[path = "../../mr-parts/tests/sources/own.rs"]
mod own;
use crate::common;
use common::{Hand, Replaced, rested, until};

const SIZE: [u32; 2] = [48, 30];

/// A copy of the test source with a node of its own, named `name`, in a directory of its
/// own.
fn scratch(name: &str) -> Scratch {
    scratch_of("own", name)
}

/// [`scratch`], of the test source `source`.
fn scratch_of(source: &str, name: &str) -> Scratch {
    // A numbering per name: the path, and so the host built of it, is the run before's.
    let file = Scratch::new(&format!("hosted-{name}")).file(&format!("{name}.rs"));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../mr-parts/tests/sources/{source}.rs"));
    fs::copy(source, &file).unwrap();
    file
}

/// The words of output `name` of what `s` shows.
fn words(s: &Session, name: &str) -> Vec<u32> {
    s.outputs().iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no output `{name}`")).words.to_vec()
}

/// `toned` is `image` taken along the curve of the source's own code that brings `white` to 1, and
/// `image` is not black all over, as it is before its world arrives.
fn toned(s: &Session, white: f64) -> bool {
    let black = words(s, "image").iter().all(|w| *w == 0);
    let want: Vec<u32> = words(s, "image").iter().map(|w| own::curved(f32::from_bits(*w), white).to_bits()).collect();
    !black && words(s, "toned") == want
}

/// Writes `file` anew, `from` replaced by `to` in it; its time of change is later than before.
fn edit(file: &Path, from: &str, to: &str) {
    let text = fs::read_to_string(file).unwrap();
    std::thread::sleep(Duration::from_millis(20));
    fs::write(file, text.replaced(from, to)).unwrap();
}

/// The node knob `knob` of node instance `instance` of `g`.
fn knob(g: &BuiltPipeline, instance: &str, knob: &str) -> Option<f64> {
    g.instances.iter().find(|n| n.id == instance)?.knobs.iter().find(|k| k.0 == knob).map(|k| k.1)
}

#[test]
fn the_node_instance_defining_a_node_is_kept_while_another_node_instance_has_it() {
    // By `own_instance`, and by `add` of a value of the pipeline's own.
    let cases = [("kept-own", "own", "toned", "s.own_instance("), ("kept-added", "own_conversion", "bright", "s.add(Brighten { by: 2.0 })")];
    for (name, source, output, defining) in cases {
        let file = scratch_of(source, name);
        let mut doc = Document::open(&file).unwrap();
        // The node the output shows.
        let instance = doc.graph().outputs.iter().find(|o| o.0 == output).unwrap().1.instance.clone();
        let instance = instance.as_str();
        let node = doc.graph().instances.iter().find(|n| n.id == instance).unwrap().node.clone();
        doc.edit(&Edit::RemoveOutput { name: output.into() }).unwrap();
        let alone = doc.text().to_string();
        doc.edit(&Edit::AddInstance { id: "again".into(), node: node.clone() }).unwrap();
        let text = doc.text().to_string();
        let at = format!("{name}.rs:{}: `again` is a node instance of `{node}`, which is defined there", line(&text, defining));
        for edit in [Edit::RemoveInstance { id: instance.into() }, Edit::SetNode { id: instance.into(), node: "vignette".into() }] {
            let refused = doc.edit(&edit).unwrap_err();
            assert!(refused.contains(&at), "{refused}");
            assert_eq!(doc.text(), text);
        }
        // Both taken out at once, nothing has it left.
        doc.edit(&Edit::Several(vec![Edit::RemoveInstance { id: instance.into() }, Edit::RemoveInstance { id: "again".into() }])).unwrap();
        assert!(!doc.text().contains(defining), "{}", doc.text());
        assert!(doc.undo());
        // With no other node instance of it: taken out; a change of its node is refused as before,
        // for what the call itself says.
        assert!(doc.undo());
        assert_eq!(doc.text(), alone);
        let changed = doc.edit(&Edit::SetNode { id: instance.into(), node: "vignette".into() }).unwrap_err();
        assert!(!changed.contains("defined there"), "{changed}");
        doc.edit(&Edit::RemoveInstance { id: instance.into() }).unwrap();
        assert!(!doc.text().contains(defining), "{}", doc.text());
    }
}

#[test]
fn a_source_runs_in_its_host_and_is_swapped_anew_when_edited() {
    let file = scratch("toned");
    let mut doc = Document::open(&file).unwrap();
    assert_eq!(doc.hosted(), Some(file.canonicalize().unwrap().as_path()));
    let here = mr_parts::assembled(|s| own::Renderer.build(s)).unwrap();
    assert_eq!(*doc.graph(), here.pipeline);
    let around = Around::default();

    // A structural edit the source cannot take plainly is refused at its line; a knob is taken.
    let text = fs::read_to_string(&file).unwrap();
    let line = text.lines().position(|l| l.contains("s.own_instance(")).unwrap() + 1;
    let refused = doc.edit(&Edit::SetNode { id: "curve".into(), node: "face_shade".into() }).unwrap_err();
    assert!(refused.contains(&format!("toned.rs:{line}:")), "{refused}");
    let used = text.lines().position(|l| l.contains("s.output(curve")).unwrap() + 1;
    let refused = doc.edit(&Edit::RemoveInstance { id: "curve".into() }).unwrap_err();
    assert!(refused.contains(&format!("toned.rs:{used}: `curve` is used there")), "{refused}");
    // The description is the source's head comment.
    doc.edit(&Edit::Describe("Another.\n\nAnd more.".into())).unwrap();
    let after: String = text.split_inclusive('\n').skip_while(|l| l.starts_with("//!")).collect();
    assert_eq!(doc.text(), format!("//! Another.\n//!\n//! And more.\n{after}"));
    assert!(doc.undo());
    assert_eq!(doc.text(), text);

    // Run in its host's worker, it shows what the same pipeline shows run here.
    // Paused, each comes to rest at a frame made of all its world, of the size shown: the same.
    let drive = Drive { launch: Launch::TestThread, ..Drive::default() };
    let paused = Drive { paused: true, ..drive };
    let leaving = Leaving::default();
    let source = doc.take_source().expect("run by its host");
    let mut s = Session::hosted("toned", source, &around, &paused, leaving.clone());
    let mut direct = Session::with_library("here", &here.pipeline, here.library.clone(), &around, &paused, leaving.clone());
    for s in [&mut s, &mut direct] {
        s.shown_at(SIZE);
        until(s, &paused, "a frame", |s| s.counts().1 > 0);
        // Paused, one of the size shown is given when asked for.
        s.jump(None);
        until(s, &paused, "a frame of its size", |s| s.outputs()[0].extent == Some(SIZE));
        rested(s, &paused, SIZE);
        assert_eq!(s.outputs()[0].extent, Some(SIZE));
    }
    assert_eq!((words(&s, "image"), words(&s, "toned")), (words(&direct, "image"), words(&direct, "toned")));
    assert!(toned(&s, own::WHITE));
    drop(direct);
    // Its own node is known by its declaration.
    let held = s.library().node("own_curve").expect("declared");
    assert_eq!(held.knobs[0].name, "white");

    // A knob set live: the same pipeline.
    let mut set = doc.graph().clone();
    set.instances.iter_mut().find(|n| n.id == "curve").unwrap().knobs = vec![("white".into(), 3.0)];
    s.follow(&set, &drive);
    until(&mut s, &drive, "the knob's frame", |s| toned(s, 3.0));
    assert_eq!(s.counts().0, 1);

    // Its source edited: built anew, the old one giving frames meanwhile, then swapped in with
    // the knob set again.
    edit(&file, ".field(\"lighting\", 1)", ".field(\"lighting\", 0)");
    until(&mut s, &drive, "the build", |s| matches!(s.state(), State::Compiling { runs: true }));
    let frames = s.counts().1;
    until(&mut s, &drive, "frames of the old one", |s| s.counts().1 > frames + 1 || s.counts().0 == 2);
    assert!(s.counts().1 > frames + 1, "no frame while built anew");
    until(&mut s, &drive, "the swap", |s| s.counts().0 == 2 && !matches!(s.state(), State::Compiling { .. }));
    let rebuilt = s.rebuilt().expect("its pipeline, built anew");
    let lighting = rebuilt.graph.inputs.iter().find(|i| i.name == "view").unwrap().fields.iter().find(|f| f.0 == "lighting").unwrap().1;
    assert_eq!((lighting, knob(&rebuilt.graph, "curve", "white")), (0.0, Some(3.0)));
    until(&mut s, &drive, "a frame of the new one", |s| toned(s, 3.0));
    doc.rebuilt(rebuilt);
    assert_eq!(knob(doc.graph(), "curve", "white"), Some(3.0));

    // A source that does not build: the pipeline running stays, the diagnostic its reason.
    edit(&file, "let curve = s.own_instance(", "let curve = s.own_instance(42, ");
    until(&mut s, &drive, "the diagnostic", |s| !s.reasons().is_empty());
    assert!(s.reasons().iter().any(|r| r.at.contains("toned.rs:")), "{:?}", s.reasons());
    assert_eq!(s.state(), State::NotAsShown(s.reasons().len()));
    let frames = s.counts().1;
    until(&mut s, &drive, "frames of the old one", |s| s.counts().1 > frames + 1);

    // Built again, its node renamed: the knob set live is said not set again.
    // (The pipeline may have been started anew meanwhile: the swap is the next start.)
    let started = s.counts().0;
    edit(&file, "s.own_instance(42, \"own_curve\", node).named(\"curve\")", "s.own_instance(\"own_curve\", node).named(\"steps\")");
    let said = until(&mut s, &drive, "the swap", |s| s.counts().0 == started + 1 && !matches!(s.state(), State::Compiling { .. }));
    assert!(said.iter().any(|l| l.text.contains("knob white of node instance curve")), "{said:?}");
    assert!(s.reasons().is_empty());
    let rebuilt = s.rebuilt().expect("built anew");
    assert_eq!(knob(&rebuilt.graph, "steps", "white"), Some(own::WHITE));
    drop(s);
    leaving.wait();
}

#[test]
fn a_source_opened_with_settings_keeps_them_in_every_worker_started_for_it() {
    // `open PATH SETTING...`: its knob set by the settings, not its own.
    let file = scratch("settled");
    let (path, settings) = mr_editor::doc::opened(&format!("{} curve.white=6", file.display())).unwrap();
    let mut doc = Document::open_with(&path, &settings).unwrap();
    assert_eq!(knob(doc.graph(), "curve", "white"), Some(6.0));
    let around = Around::default();
    let drive = Drive { launch: Launch::TestThread, ..Drive::default() };
    let leaving = Leaving::default();
    let mut s = Session::hosted("settled", doc.take_source().expect("run by its host"), &around, &drive, leaving.clone());
    s.shown_at(SIZE);
    until(&mut s, &drive, "a frame", |s| s.counts().1 > 0);
    until(&mut s, &drive, "a frame of the colour 6", |s| toned(s, 6.0));

    // Restarted, it starts over in its worker: the settings stay.
    let frames = s.counts().1;
    s.restart();
    until(&mut s, &drive, "the restart", |s| s.counts().1 > frames && !matches!(s.state(), State::Compiling { .. }));
    assert_eq!(s.counts().0, 1, "restarted by another pipeline");
    until(&mut s, &drive, "a frame of the restarted one", |s| toned(s, 6.0));

    // Its source edited: the worker of the host built anew is given them too.
    edit(&file, ".field(\"lighting\", 1)", ".field(\"lighting\", 0)");
    until(&mut s, &drive, "the swap", |s| s.counts().0 == 2 && !matches!(s.state(), State::Compiling { .. }));
    let rebuilt = s.rebuilt().expect("its pipeline, built anew");
    assert_eq!(knob(&rebuilt.graph, "curve", "white"), Some(6.0));
    until(&mut s, &drive, "a frame of the new one", |s| toned(s, 6.0));
    drop(s);
    leaving.wait();
}

/// A source fed a world using what it lacks: refused where its view asks, though the pipeline its
/// host built says nothing of it; said not to be asked for it runs, and no more once back at the
/// default.
#[test]
fn a_source_is_asked_for_what_its_world_uses() {
    let ctx = egui::Context::default();
    let file = scratch("asked");
    let dir = Scratch::new("hosted-asked").file("config");
    let mut app = App::kept(&[file.display().to_string()], None, dir.to_path_buf(), Launch::TestThread);
    settle(&mut app, &ctx, "opened", |a| a.editor.graphs.len() == 1);
    let say = |app: &mut App, line: &str| app.editor.push(Command::parse(line).unwrap());
    let refused = |a: &App, feature: &str| {
        let named = format!("`{feature}`");
        of(a, &file).session.reasons().iter().any(|r| r.at.split(", ").any(|p| p == "view") && r.reason.contains(&named))
    };
    say(&mut app, "node world glass_shell");
    say(&mut app, "save");
    settle(&mut app, &ctx, "refused", |a| refused(a, "transparency") && refused(a, "textures"));
    say(&mut app, "input-field view textures 0");
    say(&mut app, "input-field view transparency 0");
    settle(&mut app, &ctx, "running", |a| of(a, &file).session.reasons().is_empty() && of(a, &file).session.counts().1 > 0);
    assert!(!of(&app, &file).doc.dirty());
    say(&mut app, "input-field view transparency -");
    settle(&mut app, &ctx, "refused again", |a| refused(a, "transparency") && !refused(a, "textures"));
}

/// A pipeline opened with settings is there again the next time with them.
#[test]
fn what_is_kept_of_a_pipeline_holds_its_settings() {
    let ctx = egui::Context::default();
    let dir = Scratch::new("hosted-kept").file("config");
    let start = || App::kept(&[], None, dir.to_path_buf(), Launch::TestThread);
    let mut app = start();
    common::make(&mut app.editor, &["open spine walk=brute_walk"]);
    let was = app.editor.shown().unwrap().doc.graph().clone();
    assert!(was.instances.iter().any(|n| n.node == "brute_walk"));
    app.editor.push(Command::Quit);
    app.logic(&ctx);
    drop(app);
    assert_eq!(*start().editor.shown().unwrap().doc.graph(), was);
}

/// The line (from 1) of `text` holding `what`.
fn line(text: &str, what: &str) -> u32 {
    text.lines().position(|l| l.contains(what)).unwrap_or_else(|| panic!("no line holds {what}")) as u32 + 1
}

/// A frame of `app` drawn in a window: the texts it shows.
fn frame(app: &mut App, ctx: &egui::Context) -> Vec<String> {
    let time = ctx.input(|i| i.time) + 1.0 / 60.0;
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))), time: Some(time), focused: true, max_texture_side: Some(16384), ..Default::default() };
    app.logic(ctx);
    app.editor.settle();
    let out = ctx.run_ui(input, |ui| app.draw(ui));
    let mut shapes = vec![];
    out.shapes.iter().for_each(|s| common::Painted::gather(&s.shape, &mut shapes));
    out.drop_without_applying_deltas();
    shapes.into_iter().filter_map(|p| p.text.map(|t| t.0)).collect()
}

/// Lets `app` go on, drawn, until `done`.
fn settle(app: &mut App, ctx: &egui::Context, what: &str, done: impl Fn(&App) -> bool) {
    let t = Instant::now();
    while !done(app) {
        let state = app.editor.shown().map(|o| o.session.state().to_string());
        let log: Vec<&str> = app.editor.log.iter().rev().take(12).map(|l| l.text.as_str()).collect();
        assert!(t.elapsed() < Duration::from_secs(400), "{what}: {state:?}, refused {:?}, log {log:?}", app.editor.refused);
        frame(app, ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The pipeline open of the file `file`.
fn of<'a>(app: &'a App, file: &Path) -> &'a Open {
    app.editor.graphs.iter().find(|o| o.doc.path.as_ref().is_some_and(|p| p.canonicalize().ok() == file.canonicalize().ok())).expect("open")
}

/// `app` killed: never told to leave; waits until its drafts' lock is free.
fn killed(app: App, dir: &Path) {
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

/// The lighting of input `view` of `g`.
fn lighting(g: &BuiltPipeline) -> f64 {
    g.inputs.iter().find(|i| i.name == "view").unwrap().fields.iter().find(|f| f.0 == "lighting").unwrap().1
}

#[test]
fn a_source_is_the_document_typed_saved_drafted_and_its_lines_are_its_nodes() {
    let ctx = egui::Context::default();
    let file = scratch("typed");
    let first = fs::read_to_string(&file).unwrap();
    let dir = Scratch::new("hosted-config").file("config");
    let mut app = App::kept(&[file.display().to_string()], None, dir.to_path_buf(), Launch::TestThread);
    settle(&mut app, &ctx, "opened", |a| a.editor.graphs.len() == 1);
    let open = of(&app, &file);
    let code = open.doc.code().expect("a pipeline's source");
    assert_eq!((code.text.as_str(), code.shipped, open.doc.dirty()), (first.as_str(), false, false));
    settle(&mut app, &ctx, "running", |a| of(a, &file).running() == Some(Running::AsShown));

    // A node to the line that made it, and the line to its node; a line of an edge to it.
    let made = line(&first, "s.own_instance(");
    let open = of(&app, &file);
    assert_eq!(open.doc.lines_of(&[Item::NodeInstance("curve".into())]), [made]);
    assert_eq!(open.doc.made_on(made), [Item::NodeInstance("curve".into())]);
    let read = line(&first, "curve.read(In::colour");
    assert!(matches!(&open.doc.made_on(read)[..], [Item::Edge(e)] if e.to.instance == "curve"), "{:?}", open.doc.made_on(read));
    // Copied, what is selected is the source's lines that made it.
    app.editor.push(Command::Pick { items: vec![Item::NodeInstance("curve".into())], add: false });
    app.editor.push(Command::Copy);
    // Made, not yet drawn (drawn, it is the window's).
    app.logic(&ctx);
    assert_eq!(app.editor.to_clipboard.as_deref(), first.lines().nth(made as usize - 1));

    // Typed, not saved: a draft, what runs is the file's; the editor killed, it is there again.
    // Shown as its text: the pane says what runs.
    assert!(frame(&mut app, &ctx).iter().any(|t| t == "runs as shown"));
    let lit = first.replaced(".field(\"lighting\", 1)", ".field(\"lighting\", 0)");
    app.editor.push(Command::Code(Which::Shown, Typing::Text(lit.clone())));
    settle(&mut app, &ctx, "typed", |a| of(a, &file).doc.dirty());
    assert_eq!(of(&app, &file).running(), Some(Running::Unsaved));
    app.logic(&ctx);
    killed(app, &dir);
    let mut app = App::kept(&[], None, dir.to_path_buf(), Launch::TestThread);
    settle(&mut app, &ctx, "opened again", |a| a.editor.graphs.len() == 1);
    let open = of(&app, &file);
    assert_eq!((open.doc.code().unwrap().text.as_str(), open.doc.dirty()), (lit.as_str(), true));
    assert_eq!(fs::read_to_string(&file).unwrap(), first);

    // Saved: built and swapped in, the new pipeline shown, what runs is what is shown.
    app.editor.push(Command::Save);
    settle(&mut app, &ctx, "the swap", |a| lighting(of(a, &file).doc.graph()) == 0.0);
    assert_eq!(fs::read_to_string(&file).unwrap(), lit);
    settle(&mut app, &ctx, "as shown", |a| of(a, &file).running() == Some(Running::AsShown));

    // A text that does not build, saved: the old pipeline runs, the diagnostic at its line.
    let broken = lit.replaced("let curve = s.own_instance(", "let curve = s.own_instance(42, ");
    app.editor.push(Command::Code(Which::Shown, Typing::Text(broken)));
    app.editor.push(Command::Save);
    settle(&mut app, &ctx, "the diagnostic", |a| matches!(of(a, &file).running(), Some(Running::Broken(_))));
    let open = of(&app, &file);
    let said = open.doc.diagnosed(open.session.reasons());
    assert!(said.iter().any(|d| d.0 == made), "{said:?} not at line {made}");
    assert_eq!(lighting(open.doc.graph()), 0.0);
    let frames = open.session.counts().1;
    settle(&mut app, &ctx, "frames of the old one", |a| of(a, &file).session.counts().1 > frames + 1);
    let shown = frame(&mut app, &ctx);
    assert!(shown.iter().any(|t| t.starts_with(&format!("line {made}: "))), "{shown:?}");

    // Its file changed on disk under unsaved text: said, neither side lost, saving refused until
    // the user chose; the file's taken, or the text typed kept and saved over it.
    let mine = lit.replaced(".field(\"w\", 320)", ".field(\"w\", 321)");
    app.editor.push(Command::Code(Which::Shown, Typing::Text(mine.clone())));
    settle(&mut app, &ctx, "typed", |a| of(a, &file).doc.code().unwrap().text == mine);
    std::thread::sleep(Duration::from_millis(20));
    let theirs = lit.replaced(".field(\"w\", 320)", ".field(\"w\", 322)");
    fs::write(&file, &theirs).unwrap();
    settle(&mut app, &ctx, "the change seen", |a| of(a, &file).doc.code().unwrap().changed.is_some());
    let code = of(&app, &file).doc.code().unwrap();
    assert_eq!((code.text.as_str(), code.changed.as_deref()), (mine.as_str(), Some(theirs.as_str())));
    assert!(app.editor.log.iter().any(|l| l.text.contains("changed on disk")));
    app.editor.refused = None;
    app.editor.push(Command::Save);
    settle(&mut app, &ctx, "refused", |a| a.editor.refused.is_some());
    assert!(app.editor.refused.as_ref().unwrap().contains("changed on disk"), "{:?}", app.editor.refused);
    assert_eq!(fs::read_to_string(&file).unwrap(), theirs);
    app.editor.push(Command::Code(Which::Shown, Typing::Mine));
    app.editor.push(Command::Save);
    settle(&mut app, &ctx, "mine saved", |a| fs::read_to_string(&file).unwrap() == mine && !of(a, &file).doc.dirty());
    app.editor.push(Command::Code(Which::Shown, Typing::Text(lit.clone())));
    settle(&mut app, &ctx, "typed", |a| of(a, &file).doc.dirty());
    std::thread::sleep(Duration::from_millis(20));
    fs::write(&file, &theirs).unwrap();
    settle(&mut app, &ctx, "the change seen", |a| of(a, &file).doc.code().unwrap().changed.is_some());
    app.editor.push(Command::Code(Which::Shown, Typing::File));
    settle(&mut app, &ctx, "the file's taken", |a| !of(a, &file).doc.dirty());
    assert_eq!(of(&app, &file).doc.code().unwrap().text, theirs);

    // A shipped pipeline's source, written to a file of the user's, that is opened, is their own;
    // never saved as any file but a pipeline's.
    app.editor.push(Command::Open { path: "spine".into(), beside: false });
    settle(&mut app, &ctx, "spine", |a| a.editor.graphs.len() == 2);
    let shipped = app.editor.shown().unwrap().doc.code().expect("its source").clone();
    assert!(shipped.shipped);
    assert_eq!(shipped.text, mr_parts::pipeline("spine").unwrap().text);
    app.editor.refused = None;
    app.editor.push(Command::SaveAs(file.with_file_name("spine-mine.txt").display().to_string()));
    settle(&mut app, &ctx, "refused", |a| a.editor.refused.as_ref().is_some_and(|r| r.contains(".rs")));
    assert!(!file.with_file_name("spine-mine.txt").exists());
    let copy = file.with_file_name("spine-mine.rs");
    let _ = fs::remove_file(&copy);
    app.editor.push(Command::SaveAs(copy.display().to_string()));
    settle(&mut app, &ctx, "the copy opened", |a| a.editor.graphs.len() == 3);
    assert_eq!(fs::read_to_string(&copy).unwrap(), shipped.text);
    let own = of(&app, &copy);
    assert_eq!((own.doc.code().map(|c| c.shipped), own.doc.hosted().is_some()), (Some(false), true));
    assert_eq!(own.doc.graph().instances.len(), mr_testing::pipeline("spine").instances.len());
}

/// The first edit of a shipped pipeline, by a command or typed, makes the user's own copy: its
/// source in a new file where their pipelines are, no file there written over, opened in its
/// place with how it was fed and shown, and the edit made there, unsaved, said once. A second
/// edit is of that copy. An edit that cannot be made of the pipeline makes none.
#[test]
fn the_first_edit_of_a_shipped_pipeline_makes_the_users_own_copy() {
    let ctx = egui::Context::default();
    let dir = Scratch::new("hosted-first-edit").file("config");
    let mut app = App::kept(&["spine".into()], None, dir.to_path_buf(), Launch::TestThread);
    let pipelines = app.editor.pipelines.clone();
    settle(&mut app, &ctx, "opened", |a| a.editor.graphs.len() == 1);
    // A file of the user's of that name, which stays theirs.
    fs::write(pipelines.join("spine.rs"), "// Not to be written.\n").unwrap();
    let files = || fs::read_dir(&pipelines).unwrap().count();
    let text = mr_parts::pipeline("spine").unwrap().text;
    let id = app.editor.shown().unwrap().id;
    let parse = |line: &str| Command::parse(line).unwrap();

    app.editor.push(parse("rename-instance nobody mine"));
    settle(&mut app, &ctx, "refused", |a| a.editor.refused.is_some());
    assert!(app.editor.refused.as_ref().unwrap().contains("nobody"), "{:?}", app.editor.refused);
    assert_eq!((files(), app.editor.shown().unwrap().doc.shipped()), (1, Some("spine")));

    let instance = app.editor.shown().unwrap().doc.graph().instances[0].id.clone();
    app.editor.push(parse("goes image nowhere"));
    let around = {
        frame(&mut app, &ctx);
        app.editor.shown().unwrap().doc.around().clone()
    };
    // Two at once: the second waits, and is of the same copy.
    app.editor.push(parse(&format!("rename-instance {instance} mine")));
    app.editor.push(parse("rename-output image picture"));
    let own = pipelines.join("spine2.rs");
    settle(&mut app, &ctx, "both made", |a| a.editor.shown().unwrap().doc.graph().outputs.iter().any(|o| o.0 == "picture"));
    let open = app.editor.shown().unwrap();
    assert_eq!((open.id, app.editor.graphs.len(), files()), (id, 1, 2));
    assert_eq!(open.doc.path.as_deref(), Some(own.as_path()));
    assert!(open.doc.graph().instances.iter().any(|n| n.id == "mine") && open.doc.dirty());
    assert!(!around.sinks.is_empty() && around.sinks.iter().all(|s| open.doc.around().sinks.contains(s)));
    assert_eq!(app.editor.refused, None);
    let code = open.doc.code().unwrap();
    assert!(code.text.contains(".named(\"mine\")") && code.text.contains(".named(\"picture\")"), "{}", code.text);
    assert_eq!(fs::read_to_string(&own).unwrap(), text, "the edits are unsaved");
    assert_eq!(fs::read_to_string(pipelines.join("spine.rs")).unwrap(), "// Not to be written.\n");
    let said = |app: &App| app.editor.log.iter().filter(|l| l.text.contains("your own copy")).count();
    assert_eq!(said(&app), 1);
    // Undone, the copy is the pipeline as it was shipped.
    app.editor.push(Command::Undo);
    app.editor.push(Command::Undo);
    settle(&mut app, &ctx, "undone", |a| !a.editor.shown().unwrap().doc.dirty());

    // Typed: the same.
    app.editor.push(Command::Open { path: "spine".into(), beside: true });
    settle(&mut app, &ctx, "another", |a| a.editor.graphs.len() == 2);
    let id = app.editor.shown().unwrap().id;
    let typed = format!("{text}// Mine.\n");
    app.editor.push(Command::Code(Which::Id(id), Typing::Text(format!("{text}// M"))));
    app.editor.push(Command::Code(Which::Id(id), Typing::Text(typed.clone())));
    settle(&mut app, &ctx, "typed", |a| a.editor.shown().unwrap().doc.code().unwrap().text == typed);
    let open = app.editor.shown().unwrap();
    assert_eq!((open.id, open.doc.path.clone(), files()), (id, Some(pipelines.join("spine3.rs")), 3));
    assert_eq!((said(&app), app.editor.refused.clone()), (2, None));
}

#[test]
fn a_source_that_does_not_build_opens_all_the_same() {
    let ctx = egui::Context::default();
    let file = scratch("broken");
    let good = fs::read_to_string(&file).unwrap();
    let made = line(&good, "s.own_instance(");
    let broken = good.replaced("let curve = s.own_instance(", "let curve = s.own_instance(42, ");
    fs::write(&file, &broken).unwrap();
    let dir = Scratch::new("hosted-broken").file("config");
    let mut app = App::kept(&[file.display().to_string()], None, dir.to_path_buf(), Launch::TestThread);
    settle(&mut app, &ctx, "opened", |a| a.editor.graphs.len() == 1);

    // Its text, its reasons at their lines and in the log; no node, nothing runs.
    let open = of(&app, &file);
    assert_eq!((open.doc.code().unwrap().text.as_str(), open.doc.dirty()), (broken.as_str(), false));
    assert_eq!(open.doc.graph(), &BuiltPipeline::default());
    assert!(matches!(open.running(), Some(Running::Unbuilt(_))), "{:?}", open.running());
    assert!(matches!(open.session.state(), State::NothingRuns(n) if n > 0), "{}", open.session.state());
    let said = open.doc.diagnosed(open.session.reasons());
    assert!(said.iter().any(|d| d.0 == made), "{said:?} not at line {made}");
    assert!(app.editor.log.iter().any(|l| l.text.starts_with("does not build: ")));
    let shown = frame(&mut app, &ctx);
    assert!(shown.iter().any(|t| t.starts_with(&format!("line {made}: "))), "{shown:?}");
    assert!(shown.iter().any(|t| t.ends_with("nothing runs until it builds")), "{shown:?}");
    assert_eq!(of(&app, &file).session.counts().0, 0);

    // Typed, not saved: its draft; the editor killed, it is there again over the file that does
    // not build.
    app.editor.push(Command::Code(Which::Shown, Typing::Text(good.clone())));
    settle(&mut app, &ctx, "typed", |a| of(a, &file).doc.dirty());
    assert_eq!(of(&app, &file).running(), Some(Running::Unsaved));
    app.logic(&ctx);
    killed(app, &dir);
    let mut app = App::kept(&[], None, dir.to_path_buf(), Launch::TestThread);
    settle(&mut app, &ctx, "opened again", |a| a.editor.graphs.len() == 1);
    let open = of(&app, &file);
    assert_eq!((open.doc.code().unwrap().text.as_str(), open.doc.dirty()), (good.as_str(), true));
    assert!(open.doc.graph().instances.is_empty());

    // Saved, it builds: its pipeline's code runs, its pipeline the document's.
    app.editor.push(Command::Save);
    settle(&mut app, &ctx, "built", |a| of(a, &file).running() == Some(Running::AsShown));
    let open = of(&app, &file);
    assert!(open.doc.graph().instances.iter().any(|n| n.id == "curve"));
    assert!(open.session.reasons().is_empty());
    settle(&mut app, &ctx, "its frames", |a| of(a, &file).session.counts().1 > 0);
}

/// The value of knob `knob` of node instance `instance` of what `app` shows.
fn shown_knob(app: &App, file: &Path, instance: &str, name: &str) -> Option<f64> {
    knob(of(app, file).doc.graph(), instance, name)
}

#[test]
fn an_edit_of_the_pipeline_is_an_edit_of_the_source() {
    let ctx = egui::Context::default();
    let file = scratch("edited");
    let first = fs::read_to_string(&file).unwrap();
    let dir = Scratch::new("hosted-edits").file("config");
    let mut app = App::kept(&[file.display().to_string()], None, dir.to_path_buf(), Launch::TestThread);
    settle(&mut app, &ctx, "opened", |a| a.editor.graphs.len() == 1);
    settle(&mut app, &ctx, "running", |a| of(a, &file).running() == Some(Running::AsShown));
    let text = |app: &App| of(app, &file).doc.code().unwrap().text.clone();
    let edit = |app: &mut App, e: Edit| {
        app.editor.refused = None;
        app.editor.push(Command::Edit(Which::Shown, e));
        app.logic(&ctx);
    };
    let set = |instance: &str, knob: &str, value: f64| Edit::SetKnob { id: instance.into(), knob: knob.into(), value: Some(value) };

    // A knob no call states: set live, and a call added after those naming its node.
    edit(&mut app, set("outline", "strength", 0.625));
    let outline = "s.add(parts::Tone::EdgeOutline).named(\"outline\")";
    let added = first.replaced(outline, &format!("{outline}.knob(\"strength\", 0.625)"));
    assert_eq!((text(&app), shown_knob(&app, &file, "outline", "strength")), (added, Some(0.625)), "{:?}", app.editor.refused);
    assert_eq!(of(&app, &file).running(), Some(Running::Live));
    assert!(frame(&mut app, &ctx).iter().any(|t| t == "runs as shown, the knobs set live; not saved"));
    // Its literal replaced; a mode by its name.
    edit(&mut app, set("outline", "strength", 0.375));
    let exposed = "s.add(ChangesFaces::ExposedFaces).named(\"exposed\")";
    edit(&mut app, Edit::SetKnobMode { id: "exposed".into(), knob: "update".into(), mode: "rebuild".into() });
    let written = first.replaced(outline, &format!("{outline}.knob(\"strength\", 0.375)")).replaced(exposed, &format!("{exposed}.knob(\"update\", \"rebuild\")"));
    assert_eq!(text(&app), written);
    assert_eq!(shown_knob(&app, &file, "exposed", "update"), Some(0.0));
    // Taken back: the text and the value.
    app.editor.push(Command::Undo);
    app.logic(&ctx);
    assert_eq!(text(&app), first.replaced(outline, &format!("{outline}.knob(\"strength\", 0.375)")));
    assert_eq!(shown_knob(&app, &file, "exposed", "update"), None);
    app.editor.push(Command::Redo);
    app.logic(&ctx);
    assert_eq!(text(&app), written);

    // A knob whose value is computed: set live, not written, the line computing it said.
    edit(&mut app, set("curve", "white", 3.0));
    let made = line(&first, "s.own_instance(");
    let code = of(&app, &file).doc.code().unwrap();
    assert_eq!(code.text, written);
    let said = code.said.clone().expect("said where it is computed");
    assert!(said.contains(&format!("line {made}: ")), "{said}");
    assert!(frame(&mut app, &ctx).contains(&said));
    assert_eq!(shown_knob(&app, &file, "curve", "white"), Some(3.0));

    // Saved and built, opened again: the values written.
    app.editor.push(Command::Save);
    settle(&mut app, &ctx, "built anew", |a| of(a, &file).running() == Some(Running::AsShown) && of(a, &file).session.counts().0 == 2);
    assert_eq!(fs::read_to_string(&file).unwrap(), written);
    app.logic(&ctx);
    killed(app, &dir);
    let mut app = App::kept(&[], None, dir.to_path_buf(), Launch::TestThread);
    settle(&mut app, &ctx, "opened again", |a| a.editor.graphs.len() == 1);
    let values = [("outline", "strength"), ("exposed", "update"), ("curve", "white")].map(|(n, k)| shown_knob(&app, &file, n, k));
    assert_eq!(values, [Some(0.375), Some(0.0), Some(own::WHITE)]);

    // A node added, bound, renamed; an edge rebound, taken out and bound again: each statement
    // added at the end of the function building the pipeline, as a paste puts it.
    let toned = "        s.output(curve.out(Out::colour)).named(\"toned\");\n";
    let last = |t: &str, line: &str| {
        let close = t.find(toned).unwrap() + toned.len();
        let close = close + t[close..].find("    }\n").unwrap();
        format!("{}        {line}\n{}", &t[..close], &t[close..])
    };
    edit(&mut app, Edit::AddInstance { id: "more".into(), node: "face_shade".into() });
    let more = "let more = s.add(mr_parts::parts::Shading::FaceShade).named(\"more\");";
    let added = last(&written, more);
    assert_eq!(text(&app), added, "{:?}", app.editor.refused);
    assert!(of(&app, &file).doc.graph().instances.iter().any(|n| n.id == "more"), "shown at once");
    assert_eq!(of(&app, &file).running(), Some(Running::Unsaved));
    let end = |instance: &str, port: &str| mr_core::pipeline::End { instance: instance.into(), port: port.into() };
    let input = |name: &str| end(name, mr_core::pipeline::INPUT_PORT);
    let into = [(end("raster", "hits"), "hits"), (end("world", "colours"), "materials"), (end("day", "lights"), "lights"), (end("world", "sky"), "sky"), (input("view"), "view"), (end("faintest", "faintest"), "faintest")];
    for (from, port) in &into {
        edit(&mut app, Edit::Bind(EdgeId { from: from.clone(), to: end("more", port) }));
    }
    let reads = ["more.hits(raster.hits);", "more.materials(world.colours);", "more.lights(day.lights);", "more.sky(world.sky);", "more.view(view);", "more.faintest(faintest.faintest);"];
    let bound = reads.iter().fold(added.clone(), |t, r| last(&t, r));
    assert_eq!(text(&app), bound, "{:?}", app.editor.refused);
    edit(&mut app, Edit::RenameInstance { id: "cam".into(), to: "eye".into() });
    let renamed = bound.replaced(".named(\"cam\")", ".named(\"eye\")");
    assert_eq!(text(&app), renamed);
    // Rebound: taken out where it was, bound at the end; taken back.
    let view = EdgeId { from: input("view"), to: end("curve", "view") };
    let colour = EdgeId { from: end("outline", "colour"), to: end("curve", "colour") };
    edit(&mut app, Edit::Rebind { edge: colour.clone(), to: EdgeId { from: end("raster", "hits"), to: end("curve", "colour") } });
    let rebound = last(&renamed.replaced("        curve.read(In::colour, outline.colour);\n", ""), "curve.read(In::colour, raster.hits);");
    assert_eq!(text(&app), rebound, "{:?}", app.editor.refused);
    app.editor.push(Command::Undo);
    app.logic(&ctx);
    assert_eq!(text(&app), renamed);
    let unbound = |t: &str| t.replaced("        curve.read(In::view, view);\n", "");
    edit(&mut app, Edit::Unbind(view.clone()));
    assert_eq!(text(&app), unbound(&renamed));
    edit(&mut app, Edit::Bind(view));
    assert_eq!(text(&app), last(&unbound(&renamed), "curve.read(In::view, view);"), "{:?}", app.editor.refused);

    // Saved and built: the node added is there; removed, its edges with it, the text is as
    // before it was added.
    app.editor.push(Command::Save);
    settle(&mut app, &ctx, "built anew", |a| of(a, &file).running() == Some(Running::AsShown) && of(a, &file).doc.graph().instances.iter().any(|n| n.id == "more"));
    assert!(of(&app, &file).doc.graph().instances.iter().any(|n| n.id == "eye"));
    edit(&mut app, Edit::RemoveInstance { id: "more".into() });
    let removed = last(&unbound(&written).replaced(".named(\"cam\")", ".named(\"eye\")"), "curve.read(In::view, view);");
    assert_eq!(text(&app), removed, "{:?}", app.editor.refused);

    // Source lines pasted at the end of the function building the pipeline, on its
    // pipeline, a name bound and a name given there already made free; taken back; a line
    // using a name bound nowhere refused at its line.
    edit(&mut app, Edit::Paste("let cam = t.add(ViewCamera::PinholeCamera).named(\"eye\");\ncam.view(view);".into()));
    let put = last(&last(&removed, "let cam2 = s.add(ViewCamera::PinholeCamera).named(\"eye2\");"), "cam2.view(view);");
    assert_eq!(text(&app), put, "{:?}", app.editor.refused);
    app.editor.push(Command::Undo);
    app.logic(&ctx);
    assert_eq!(text(&app), removed);
    edit(&mut app, Edit::Paste("let more = s.add(Shading::FaceShade);\nmore.hits(nowhere.hits);".into()));
    assert!(app.editor.refused.as_ref().is_some_and(|r| r.starts_with("line 2 of what is pasted: `nowhere`")), "{:?}", app.editor.refused);
    assert_eq!(text(&app), removed);

    // A node instance duplicated: added with its knobs; one of the pipeline's own node refused at
    // the line making it.
    let undone = |app: &mut App, to: &str| {
        while text(app) != to {
            app.editor.push(Command::Undo);
            app.logic(&ctx);
        }
    };
    edit(&mut app, Edit::DuplicateInstance { id: "outline".into(), to: "outline2".into() });
    let copy = "let outline2 = s.add(mr_parts::parts::Tone::EdgeOutline).named(\"outline2\").knob(\"strength\", 0.375);";
    assert_eq!(text(&app), last(&removed, copy), "{:?}", app.editor.refused);
    undone(&mut app, &removed);
    edit(&mut app, Edit::DuplicateInstance { id: "curve".into(), to: "curve2".into() });
    let own_at = format!(":{}: ", line(&removed, "s.own_instance("));
    assert!(app.editor.refused.as_ref().is_some_and(|r| r.contains(&own_at)), "{:?}", app.editor.refused);
    assert_eq!(text(&app), removed);

    // A unit renamed, also one added since it was built: its `named`, the nodes' text as it
    // is. Removed while used: refused at the line using it.
    edit(&mut app, Edit::AddUnit { name: "gpu".into(), devices: vec!["gpu".into()] });
    edit(&mut app, Edit::SetUnit { id: "raster".into(), unit: Some("gpu".into()) });
    let put_on = text(&app);
    edit(&mut app, Edit::RenameUnit { name: "gpu".into(), to: "card".into() });
    let renamed_unit = put_on.replaced(".named(\"gpu\")", ".named(\"card\")");
    assert_eq!(text(&app), renamed_unit, "{:?}", app.editor.refused);
    edit(&mut app, Edit::RemoveUnit { name: "card".into() });
    let used_at = format!(":{}: `gpu` is used there", line(&renamed_unit, ".within(gpu)"));
    assert!(app.editor.refused.as_ref().is_some_and(|r| r.contains(&used_at)), "{:?}", app.editor.refused);
    edit(&mut app, Edit::SetUnit { id: "raster".into(), unit: None });
    edit(&mut app, Edit::RemoveUnit { name: "card".into() });
    assert_eq!(text(&app), removed, "{:?}", app.editor.refused);

    // A gate taken off its edge, the others kept.
    let gated = EdgeId { from: input("view"), to: end("shade", "view") };
    edit(&mut app, Edit::AddGate { edge: gated.clone() });
    let one = text(&app);
    edit(&mut app, Edit::AddGate { edge: gated.clone() });
    edit(&mut app, Edit::RemoveGate { edge: gated.clone(), gate: 1 });
    assert_eq!(text(&app), one, "{:?}", app.editor.refused);
    edit(&mut app, Edit::RemoveGate { edge: gated, gate: 0 });
    assert_eq!(text(&app), removed, "{:?}", app.editor.refused);

    // What an output shows: its argument; of a node bound after it, refused at its line.
    edit(&mut app, Edit::SetOutputFrom { name: "image".into(), from: end("raster", "hits") });
    let shown = removed.replaced("s.output(outline.colour).named(\"image\")", "s.output(raster.hits).named(\"image\")");
    assert_eq!(text(&app), shown, "{:?}", app.editor.refused);
    undone(&mut app, &removed);
    edit(&mut app, Edit::AddInstance { id: "late".into(), node: "face_shade".into() });
    let added = text(&app);
    edit(&mut app, Edit::SetOutputFrom { name: "image".into(), from: end("late", "colour") });
    let at_output = format!(":{}: `late` is not bound before", line(&added, ".named(\"image\")"));
    assert!(app.editor.refused.as_ref().is_some_and(|r| r.contains(&at_output)), "{:?}", app.editor.refused);
    assert_eq!(text(&app), added);
    undone(&mut app, &removed);

    // Typing and edits by commands on one history, undone and made again in the order made.
    let typed = removed.replaced(".field(\"w\", 320)", ".field(\"w\", 321)");
    app.editor.push(Command::Code(Which::Shown, Typing::Text(typed.clone())));
    edit(&mut app, set("outline", "strength", 0.75));
    let knobbed = typed.replaced("0.375", "0.75");
    assert_eq!(text(&app), knobbed, "{:?}", app.editor.refused);
    for want in [&typed, &removed] {
        app.editor.push(Command::Undo);
        app.logic(&ctx);
        assert_eq!(text(&app), *want);
    }
    assert_eq!(shown_knob(&app, &file, "outline", "strength"), Some(0.375));
    for want in [&typed, &knobbed] {
        app.editor.push(Command::Redo);
        app.logic(&ctx);
        assert_eq!(text(&app), *want);
    }

    // The same by the window's keys: a letter typed in the source pane, then Ctrl+Z there twice
    // undoes the typing and the edit by a command before it, the document's steps, not the text
    // field's own; Ctrl+Shift+Z makes both again.
    let time = ctx.input(|i| i.time) + 1.0;
    let (texts, clipped, shapes) = (vec![], vec![], vec![]);
    let mods = egui::Modifiers::NONE;
    let size = egui::vec2(1200.0, 800.0);
    // Its directory is removed with it: this test's own, never the sources' (every test's).
    let mut hand = common::Hand { app, ctx, time, start: Instant::now(), mods, texts, clipped, shapes, pictures: vec![], size, cursor: egui::CursorIcon::Default, file: dir.join("hand"), own: None };
    hand.frames(2);
    let field = hand.find(&knobbed);
    hand.click(field.min + egui::vec2(30.0, 6.0));
    hand.frame(vec![egui::Event::Text("x".into())]);
    hand.frames(2);
    let lettered = text(&hand.app);
    assert_eq!(lettered.len(), knobbed.len() + 1, "{lettered}");
    hand.mods = egui::Modifiers::COMMAND;
    for want in [&knobbed, &typed] {
        hand.hold(egui::Key::Z, 1);
        assert_eq!(text(&hand.app), *want);
    }
    assert_eq!(shown_knob(&hand.app, &file, "outline", "strength"), Some(0.375));
    hand.mods = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
    for want in [&knobbed, &lettered] {
        hand.hold(egui::Key::Z, 1);
        assert_eq!(text(&hand.app), *want);
    }
}

/// A node of a conversion the pipeline defines is shown unchecked, of the type the pipeline
/// defines, refused by nothing; a node the library's checks compare is not.
#[test]
fn a_conversion_of_the_pipeline_is_shown_unchecked() {
    let ctx = egui::Context::default();
    let file = scratch_of("own_conversion", "converted");
    let dir = Scratch::new("hosted-converted").file("config");
    let mut app = App::kept(&[file.display().to_string()], None, dir.to_path_buf(), Launch::TestThread);
    settle(&mut app, &ctx, "running", |a| a.editor.shown().is_some_and(|o| o.running() == Some(Running::AsShown)));
    let mut shown = |instance: &str| {
        app.editor.push(Command::Pick { items: vec![Item::NodeInstance(instance.into())], add: false });
        frame(&mut app, &ctx);
        frame(&mut app, &ctx)
    };
    for instance in ["brighten", "brighten2"] {
        let texts = shown(instance);
        assert!(texts.iter().any(|t| t == "unchecked") && texts.iter().any(|t| t == "Brightened"), "{texts:?}");
        assert!(!texts.iter().any(|t| t.contains("states no node type")), "{texts:?}");
    }
    let texts = shown("shade");
    assert!(!texts.iter().any(|t| t == "unchecked") && texts.iter().any(|t| t == "tested by"), "{texts:?}");
}

/// A source's pipeline that can be handed the chain's nodes shows its first frame with them; one
/// whose pipeline cannot be handed (it holds what only the system sets) is shown without, saying
/// so, and runs on.
#[test]
fn a_sources_pipeline_shows_the_chain_or_says_it_does_not() {
    let file = scratch("chained");
    let effect = mr_editor::chain::Effect::new("temporal_accumulate", &[]);
    let chain = mr_editor::chain::Chain { effects: vec![effect], refines: Some("image".into()), ..Default::default() };
    let drive = Drive { chain: &chain, launch: Launch::TestThread, ..Drive::default() };
    for handed in [true, false] {
        let mut doc = Document::open(&file).unwrap();
        let mut source = doc.take_source().expect("run by its host");
        source.reported.pipeline.checked = !handed;
        let around = Around::default();
        let mut s = Session::hosted("chained", source, &around, &drive, Leaving::default());
        s.shown_at(SIZE);
        let said = until(&mut s, &drive, "a frame, at rest", |s| !s.outputs().is_empty() && matches!(s.state(), State::Runs { .. } | State::Building));
        let bare = s.outputs().iter().any(|o| o.name == "image bare");
        let not: Vec<_> = said.iter().filter(|w| w.text.contains("the chain of post effects is not shown")).collect();
        assert_eq!((bare, not.len()), (handed, usize::from(!handed)), "{said:?}");
        let frames = s.counts().1;
        until(&mut s, &drive, "more frames", |s| s.counts().1 > frames + 1);
    }
}

/// Beside each line that makes a node instance stand its node, swapped at a click, its knobs, its
/// time and errors, what it reads and who reads it, each a way to the line of that; an edge is
/// observed there. What a loop makes stands side by side at its line; it, and what another file
/// makes, shows its place and is not changed there.
#[test]
fn beside_each_line_stands_what_it_makes() {
    let extra = common::shared("extra-", "use mr_core::pipeline::{Input, Pipeline};\nuse mr_parts::parts::ViewCamera;\n\n/// Another camera.\npub fn extra(s: &Pipeline, view: Input) {\n    s.add(ViewCamera::PinholeCamera).named(\"far\").view(view);\n}\n");
    let change = |text: String| {
        let text = text.replaced("/// The renderer.", &format!("#[path = {extra:?}]\nmod extra;\n\n/// The renderer."));
        let more = "        for name in [\"one\", \"two\"] {\n            s.add(ViewCamera::PinholeCamera).named(name).view(view);\n        }\n        extra::extra(s, view);\n";
        common::keyed(text.replaced("        s.output(", &format!("{more}        s.output(")))
    };
    let mut h = Hand::changed("plain", change, "collapse left on\ncollapse right on\ncollapse bottom on");
    h.size = egui::vec2(2000.0, 900.0);
    h.settle();
    let text = h.app.editor.shown().unwrap().doc.code().unwrap().text.clone();
    let lines = |of: &str| line(&text, of);

    // Each plain node instance at its line, with its node.
    let instances = h.graph().instances;
    let more = ["one", "two", "far"];
    let plain: Vec<_> = instances.iter().filter(|n| !more.contains(&n.id.as_str())).collect();
    let own = mr_testing::pipeline("plain").instances.len();
    assert_eq!((plain.len(), instances.len()), (own, own + more.len()));
    for n in &plain {
        let at = lines(&format!(".named(\"{}\")", n.id));
        for words in [n.id.clone(), format!("{} ⏷", n.node)] {
            let stands = h.beside(at, &words);
            assert!(h.band(at).contains(stands.center().y), "{words} at {stands:?}, not in {:?} of line {at}", h.band(at));
        }
    }
    // Both of the loop's side by side at its line, the third with its place.
    let made = lines("named(name)");
    assert!(h.beside(made, "one").right() < h.beside(made, "two").left());
    assert!(h.texts.iter().any(|t| t.0.starts_with("extra-") && t.0.ends_with(".rs:6")), "{:?}", h.texts);
    let hand = h.app.editor.shown().unwrap().doc.by_hand(&Made::Item(Item::NodeInstance("two".into())));
    assert!(hand.unwrap().contains(&format!(":{made}: one call there makes several")));
    h.click(h.beside(made, "pinhole_camera ⏷").center());
    assert!(h.asked().is_none(), "{:?}", h.asked());

    // A node swapped: its picker, opened there, writes it into its line.
    let walk = lines(".named(\"walk\")");
    let was = h.node("walk");
    let at = h.beside(walk, &format!("{was} ⏷")).center();
    h.click(at);
    assert_eq!(h.asked(), Some(&Asked::Pick(Choice::Node { id: "walk".into() })));
    h.frames(2);
    let library = &h.app.editor.library;
    let ty = library.node(&was).unwrap().node_type.map(|t| t.0);
    let other = library.nodes().into_iter().find(|(n, c)| **n != was && c.node_type.map(|t| t.0) == ty).unwrap().0.to_string();
    h.run(&format!("choose {other}"));
    assert_eq!(h.node("walk"), other);
    let now = h.app.editor.shown().unwrap().doc.code().unwrap().text.clone();
    let changed: Vec<usize> = text.lines().zip(now.lines()).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i + 1).collect();
    assert_eq!(changed, [walk as usize]);
    h.run("undo");

    // What reads it: a click goes there, and that alone is selected, in full.
    let prim = lines(".named(\"prim\")");
    h.click(h.beside(walk, "prim").center());
    h.frames(4);
    assert_eq!(h.selected(), [Item::NodeInstance("prim".into())]);

    // An edge observed from a node at its end, and no more at another click; one whose value has
    // no stored form says so.
    let edge = h.graph().edges.into_iter().find(|e| e.from.instance == "prim" && e.to.instance == "shade").unwrap();
    let after = |h: &Hand, words: &str| {
        let to = h.beside(prim, &edge.to.to_string());
        let there = h.clipped.iter().find(|t| t.0 == words && (t.1.center().y - to.center().y).abs() < 6.0 && t.1.left() > to.right());
        there.unwrap_or_else(|| panic!("no {words} beside the edge at {to:?}: {:?}", h.clipped)).1.center()
    };
    let observed = |h: &Hand| h.graph().edges.into_iter().find(|e| EdgeId::of(e) == EdgeId::of(&edge)).unwrap().observe;
    assert!(h.texts.iter().any(|t| t.0 == "not 👁"));
    let at = after(&h, "👁");
    h.click(at);
    h.settle();
    let name = observed(&h).expect("observed");
    let at = after(&h, &format!("👁 {name}"));
    h.click(at);
    h.settle();
    assert_eq!(observed(&h), None);

    // A knob set in its row is written into the line.
    let knob = h.graph().instances.iter().find(|n| n.id == "prim").map(|n| n.node.clone()).unwrap();
    assert!(h.app.editor.library.node(&knob).unwrap().knobs.iter().any(|k| k.name == "seed"));
    h.click(h.beside(prim, "1").center());
    h.ctrl(egui::Key::A);
    h.write("7");
    h.key(egui::Key::Enter);
    h.settle();
    let now = h.app.editor.shown().unwrap().doc.code().unwrap().text.clone();
    assert!(now.lines().nth(prim as usize - 1).unwrap().contains(".knob(\"seed\", 7"), "{now}");

    // Named anew from its menu, in place.
    h.menu(h.beside(prim, "prim").center());
    assert_eq!(h.asked(), Some(&Asked::Menu(Of::Item(Item::NodeInstance("prim".into())))));
    h.press("rename");
    h.ctrl(egui::Key::A);
    h.write("first");
    h.key(egui::Key::Enter);
    h.settle();
    let now = h.app.editor.shown().unwrap().doc.code().unwrap().text.clone();
    assert!(now.lines().nth(prim as usize - 1).unwrap().contains(".named(\"first\")"), "{now}");

    // Its time, once measured.
    h.press("🔥 cost");
    let t = Instant::now();
    while !h.texts.iter().any(|t| t.0.contains(" ms") && t.0.ends_with('%') && h.band(prim).contains(t.1.center().y)) {
        assert!(t.elapsed() < Duration::from_secs(120), "no time beside: {:?}", h.texts);
        h.frame(vec![]);
    }
}

/// A pipeline that does not compile: what the compile says of a node stands at the line that makes
/// the node, marked beside it, and goes with the line as text is typed over it.
#[test]
fn a_fault_stands_at_the_line_of_what_it_names() {
    let mut h = Hand::changed("spine", |text| text.replaced("        store.changes(world.cells);\n", ""), "collapse left on");
    h.settle();
    let open = h.app.editor.shown().unwrap();
    let store = Made::Item(Item::NodeInstance("store".into()));
    let made = open.doc.line_of(&store).unwrap();
    assert_eq!(made, line(&open.doc.code().unwrap().text, ".named(\"store\")"));
    let said = open.doc.diagnosed(open.session.reasons());
    assert!(!said.is_empty() && said.iter().all(|d| d.0 == made), "{said:?} not at line {made}: {:?}", open.session.reasons());
    assert!(h.band(made).contains(h.beside(made, "⚠").center().y));
    assert!(h.texts.iter().any(|t| t.0 == format!("line {made}: {}", said[0].1)), "{:?}", h.texts);

    let typed = format!("// More.\n{}", open.doc.code().unwrap().text);
    h.app.editor.push(Command::Code(Which::Shown, Typing::Text(typed)));
    h.frames(3);
    let doc = &h.app.editor.shown().unwrap().doc;
    assert_eq!((doc.line_of(&store), doc.made_on(made + 1)), (Some(made + 1), vec![Item::NodeInstance("store".into())]));
    assert!(h.band(made + 1).contains(h.beside(made + 1, "⚠").center().y));
}

/// The spine's source, its image darkened by `count` vignettes one after another, each made by the
/// one call of a loop; `more` said of each in the loop.
fn darkened(count: usize, more: &str) -> impl Fn(String) -> String {
    let looped = format!("        let mut last = shade.colour;\n        for k in 0..{count} {{\n            let dark = s.add(Tone::Vignette).named(&format!(\"dark_{{k}}\"));\n            dark.colour(last);\n            {more}\n            last = dark.colour;\n        }}\n");
    move |text| {
        let text = text.replaced("ViewCamera", "Tone, ViewCamera");
        text.replaced("        s.output(shade.colour)", &format!("{looped}        s.output(last)"))
    }
}

/// A pipeline of [`darkened`] in a file of the test's own, in a window wide enough, and the line of
/// its call.
fn looped(count: usize, more: &str) -> (Hand, u32) {
    let mut h = Hand::own_changed("plain", darkened(count, more), "collapse left on\ncollapse right on\ncollapse bottom on");
    // High enough for the rows of what the loop makes: what is scrolled out is not painted.
    h.size = egui::vec2(2000.0, 2400.0);
    h.settle();
    let made = line(&h.app.editor.shown().unwrap().doc.text(), "s.add(Tone::Vignette)");
    (h, made)
}

/// The knob `strength` of each vignette, in the order made.
fn strengths(h: &Hand) -> Vec<Option<f64>> {
    let g = h.graph();
    let dark = g.instances.iter().filter(|n| n.node == "vignette");
    dark.map(|n| knob(&g, &n.id, "strength")).collect()
}

/// Types `value` into the row of the knob `strength` standing at or below line `made`.
fn strengthen(h: &mut Hand, made: u32, value: &str) {
    let name = h.beside(made, "strength");
    h.click(egui::pos2(name.min.x - 100.0, name.center().y));
    h.ctrl(egui::Key::A);
    h.write(value);
    h.key(egui::Key::Enter);
    h.settle();
}

/// The milliseconds the words of a time beside a line say.
fn ms(words: &str) -> Option<f64> {
    words.split_once(" ms · ").filter(|w| w.1.ends_with('%'))?.0.parse().ok()
}

/// What the call of a loop makes stands side by side at its line, in the order made, each with its
/// knobs and time: a knob set on one is that one's, set on all of them (the count clicked) all's,
/// each set live, the source kept and the line where it is written said.
#[test]
fn what_a_loop_makes_stands_side_by_side_at_its_line() {
    let (mut h, made) = looped(3, "dark.view(view);");
    let open = h.app.editor.shown().unwrap();
    let was = (open.doc.text(), open.session.counts().0);
    let cells: Vec<egui::Rect> = (0..3).map(|k| h.beside(made, &format!("dark_{k}"))).collect();
    assert!(h.band(made).contains(h.beside(made, "3 ×").center().y));
    for two in cells.windows(2) {
        assert!((two[0].center().y - two[1].center().y).abs() < 1.0 && two[0].right() < two[1].left(), "{cells:?}");
    }
    let knobs = h.texts.iter().filter(|t| t.0.starts_with("strength ") && cells.iter().any(|c| t.1.left() >= c.left())).count();
    assert_eq!(knobs, 3);

    // One of them selected: its knob is its own.
    h.click(cells[1].center());
    assert_eq!(h.selected(), [Item::NodeInstance("dark_1".into())]);
    strengthen(&mut h, made, "0.25");
    assert_eq!(strengths(&h), [None, Some(0.25), None]);
    // All of them, by the count: where they differ the row says so; set, it is every one's.
    h.click(h.beside(made, "3 ×").center());
    assert_eq!(h.selected(), [0, 1, 2].map(|k| Item::NodeInstance(format!("dark_{k}"))));
    h.beside(made, "≠");
    strengthen(&mut h, made, "0.5");
    assert_eq!(strengths(&h), [Some(0.5); 3]);
    assert!(!h.texts.iter().any(|t| t.0 == "≠"));
    // Live, no pipeline made for it; the source says nothing of it: which line would, said.
    let open = h.app.editor.shown().unwrap();
    assert_eq!((open.doc.text(), open.session.counts().0), was);
    let said = open.doc.code().unwrap().said.clone().expect("not written");
    assert!(said.contains("strength of 3 node instances (dark_0 to dark_2)") && said.contains(&format!("line {made}: ")), "{said}");
    // A click on it leads there, and so does the mark of what is edited by hand.
    for words in [said.as_str(), "by hand"] {
        h.run("pick instance cam");
        h.click(h.find(words).center());
        assert_eq!(h.app.editor.refused, None);
        let field = h.ctx.memory(|m| m.focused()).unwrap_or_else(|| panic!("no caret after a click on {words}"));
        let at = egui::TextEdit::load_state(&h.ctx, field).unwrap().cursor.char_range().unwrap().primary.index.0;
        let text = h.app.editor.shown().unwrap().doc.text();
        assert_eq!(text.chars().take(at).filter(|c| *c == '\n').count() as u32 + 1, made, "{words}");
    }
    // One step of the history.
    h.run("undo");
    assert_eq!(strengths(&h), [None, Some(0.25), None]);
}

/// The count of a loop changed in the source, saved: what it makes now stands there, the editor and
/// the knobs set live kept. More than a few are one group: their count, their time summed, a knob
/// set on it all's, opened and folded by a click.
#[test]
fn many_made_by_one_line_are_a_group_opened_by_a_click() {
    let (mut h, made) = looped(3, "dark.view(view);");
    h.click(h.beside(made, "dark_1").center());
    strengthen(&mut h, made, "0.25");
    let text = h.app.editor.shown().unwrap().doc.text();
    h.app.editor.push(Command::Code(Which::Shown, Typing::Text(text.replaced("0..3", "0..50"))));
    h.app.editor.push(Command::Save);
    while h.graph().instances.len() < 50 {
        h.frame(vec![]);
    }
    h.settle();
    let mut kept = vec![None; 50];
    kept[1] = Some(0.25);
    assert_eq!(strengths(&h), kept);

    // Folded, but for the one selected.
    h.run("pick instance cam");
    h.settle();
    let head = h.beside(made, "50 ×");
    assert!(h.band(made).contains(head.center().y));
    assert_eq!(cells(&h), [""; 0]);
    h.run("pick instance dark_30");
    h.settle();
    strengthen(&mut h, made, "0.75");
    kept[30] = Some(0.75);
    assert_eq!(strengths(&h), kept);
    h.click(h.beside(made, "50 ×").center());
    strengthen(&mut h, made, "0.125");
    assert_eq!(strengths(&h), [Some(0.125); 50]);

    // Nothing changing, no frame runs any of them.
    let t = Instant::now();
    while !h.texts.iter().any(|t| t.0 == "◌ unchanged" && (t.1.center().y - h.beside(made, "50 ×").center().y).abs() < 2.0) {
        assert!(t.elapsed() < Duration::from_secs(60), "not said unchanged: {:?}", h.texts);
        h.frame(vec![]);
    }
    // Their time together, while the first of them is changed at each frame.
    h.press("🔥 cost");
    let time = |h: &Hand| {
        let at = h.beside(made, "50 ×").center().y;
        h.texts.iter().filter(|t| (t.1.center().y - at).abs() < 2.0).find_map(|t| ms(&t.0))
    };
    let t = Instant::now();
    while time(&h).is_none() {
        assert!(t.elapsed() < Duration::from_secs(120), "no time beside: {:?}", h.texts);
        let value = Some(if strengths(&h)[0] == Some(0.125) { 0.25 } else { 0.125 });
        h.app.editor.push(Command::Edit(Which::Shown, Edit::SetKnob { id: "dark_0".into(), knob: "strength".into(), value }));
        h.frame(vec![]);
    }

    // Opened: every one of them in the order made, rows of them under each other; folded again.
    h.click(h.beside(made, "⏵").center());
    h.size.y = 6000.0;
    h.frames(4);
    assert_eq!(cells(&h), (0..50).map(|k| format!("dark_{k}")).collect::<Vec<_>>());
    h.click(h.beside(made, "▼").center());
    h.beside(made, "⏵");
    assert_eq!(cells(&h), [""; 0]);
}

/// The time beside a line stands from the first frame measured on, however rarely the window looks
/// and whatever ran since: between two looks the pipeline goes on, and a frame that ran nothing
/// takes no time measured away.
#[test]
fn a_time_beside_a_line_stands_however_rarely_it_is_looked_at() {
    let (mut h, made) = looped(3, "dark.view(view);");
    h.press("🔥 cost");
    h.settle();
    for look in 0..6 {
        let value = Some(if look % 2 == 0 { 0.25 } else { 0.125 });
        h.app.editor.push(Command::Edit(Which::Shown, Edit::SetKnob { id: "dark_0".into(), knob: "strength".into(), value }));
        h.frame(vec![]);
        // Longer than the pipeline is asked what it ran: a frame of nothing new is told of too.
        std::thread::sleep(Duration::from_millis(700));
        h.frame(vec![]);
        let at = h.beside(made, "3 ×").center().y;
        let time = h.texts.iter().filter(|t| (t.1.center().y - at).abs() < 2.0).find_map(|t| ms(&t.0));
        assert!(time.is_some(), "no time beside at look {look}: {:?}", h.texts);
    }
}

/// The vignettes that stand beside the lines each by itself (its name, its node after it), as
/// read: rows from the top, each from the left.
fn cells(h: &Hand) -> Vec<String> {
    let mut own: Vec<(i32, f32, String)> = vec![];
    for (name, at) in h.texts.iter().filter(|t| t.0.starts_with("dark_")) {
        let after = h.texts.iter().filter(|t| (t.1.center().y - at.center().y).abs() < 2.0 && t.1.left() > at.left());
        if after.min_by(|a, b| a.1.left().total_cmp(&b.1.left())).is_some_and(|t| t.0 == "vignette ⏷") {
            own.push((at.center().y.round() as i32, at.left(), name.clone()));
        }
    }
    own.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    own.into_iter().map(|c| c.2).collect()
}

/// A pipeline states how many a loop makes as a knob of its own: the editor sets it at the group
/// and beside the line that states it, in the process running, and shows what it makes; one step of
/// the history, in no source.
#[test]
fn a_count_that_is_a_knob_of_the_pipeline_is_set_at_its_group() {
    let knob = "mr_core::KnobDecl { name: \"layers\", default: Some(3.0), doc: \"how many\", range: Some((1.0, 8.0)), step: 1.0, ..mr_core::KnobDecl::NONE }";
    let change = darkened(3, "dark.view(view);");
    let mut h = Hand::own_changed("plain", |text| change(text).replaced("        for k in 0..3 {", &format!("        let layers = {knob};\n        for k in s.times(layers) {{")), "collapse left on\ncollapse right on\ncollapse bottom on");
    h.size = egui::vec2(2000.0, 2400.0); // as in `looped`
    h.settle();
    let text = h.app.editor.shown().unwrap().doc.text();
    let (stated, made) = (line(&text, "s.times(layers)"), line(&text, "s.add(Tone::Vignette)"));
    let was = (text, h.app.editor.shown().unwrap().session.counts().0);
    let own = |h: &Hand| h.texts.iter().filter(|t| t.0 == "layers").map(|t| t.1).collect::<Vec<_>>();
    assert_eq!(own(&h).len(), 1);
    assert!(h.band(stated).contains(own(&h)[0].center().y));
    h.click(h.beside(made, "dark_1").center());
    strengthen(&mut h, made, "0.25");

    // At the group: its count clicked, the knob stands there too.
    h.click(h.beside(made, "3 ×").center());
    let there = *own(&h).iter().max_by(|a, b| a.top().total_cmp(&b.top())).unwrap();
    assert_eq!(own(&h).len(), 2);
    let set = |h: &mut Hand, at: egui::Rect, value: &str| {
        h.click(egui::pos2(at.min.x - 100.0, at.center().y));
        h.ctrl(egui::Key::A);
        h.write(value);
        h.key(egui::Key::Enter);
        h.settle();
    };
    set(&mut h, there, "5");
    assert_eq!(h.app.editor.refused, None);
    assert_eq!(strengths(&h), [None, Some(0.25), None, None, None]);
    h.beside(made, "5 ×");
    let open = h.app.editor.shown().unwrap();
    assert_eq!((open.doc.code().unwrap().built.clone(), open.session.counts().0), (was.0.clone(), was.1), "no build, no other process");
    assert!(matches!(open.session.state(), State::Runs { .. }), "{}", open.session.state());
    let runs = |h: &Hand| h.app.editor.shown().unwrap().session.status().is_some_and(|s| s.placement.iter().any(|p| p.0 == "dark_4"));
    let t = Instant::now();
    while !runs(&h) {
        assert!(t.elapsed() < Duration::from_secs(120), "it does not run");
        h.frame(vec![]);
    }

    // Beside its line; outside its range it is refused by name, and nothing changes.
    let at = own(&h)[0];
    set(&mut h, at, "9");
    let why = h.app.editor.refused.clone().expect("refused");
    assert!(why.contains("knob `layers`: 9 is outside its range, 1 to 8"), "{why}");
    assert_eq!(strengths(&h).len(), 5);
    h.run("own-knob layers 2");
    h.settle();
    assert_eq!(strengths(&h), [None, Some(0.25)]);
    h.run("undo");
    h.settle();
    assert_eq!(strengths(&h).len(), 5);
    h.run("own-knob layers -");
    h.settle();
    assert_eq!((strengths(&h).len(), h.app.editor.shown().unwrap().session.counts().0), (3, was.1));
}

/// What is wrong with one of many is shown on their group, and opened on that one alone.
#[test]
fn a_fault_of_one_of_many_is_shown_on_their_group() {
    let (mut h, made) = looped(12, "if k != 7 { dark.view(view); }");
    let open = h.app.editor.shown().unwrap();
    assert!(open.session.reasons().iter().any(|r| r.at.contains("dark_7")), "{:?}", open.session.reasons());
    assert_eq!(open.doc.diagnosed(open.session.reasons()).iter().filter(|d| d.0 != made).count(), 0);
    let marks = |h: &Hand| h.texts.iter().filter(|t| t.0 == "⚠" && t.1.left() > h.size.x * 0.5).map(|t| t.1).collect::<Vec<_>>();
    let head = h.beside(made, "12 ×");
    let folded = marks(&h);
    assert_eq!(folded.len(), 1, "{folded:?}");
    assert!((folded[0].center().y - head.center().y).abs() < 2.0);
    h.click(h.beside(made, "⏵").center());
    let name = h.beside(made, "dark_7");
    let opened = marks(&h);
    assert_eq!(opened.len(), 2, "{opened:?}");
    assert!(opened.iter().any(|m| (m.center().y - name.center().y).abs() < 2.0 && m.right() <= name.left()), "{opened:?}, {name:?}");
}

/// A generic node instance's node is made for what is bound to it: the panel lists its knobs as any
/// other's, and one set there is written into the source.
#[test]
fn a_generic_nodes_way_and_its_knobs_are_listed_and_written_into_the_source() {
    let write = "        let edits = s.input(\"world changes\").named(\"edits\");\n        s.add(mr_core::pipeline::generic::Write).named(\"written\").value(edits);\n";
    let changed = move |text: String| text.replaced("        s.output(shade.colour)", &format!("{write}        s.output(shade.colour)"));
    let mut h = Hand::own_changed("spine", changed, "collapse left on\ncollapse bottom on\npick instance written");
    h.size = egui::vec2(2000.0, 900.0);
    h.settle();
    let listed = |h: &Hand, name: &str| h.texts.iter().any(|t| t.0 == name);
    assert!(listed(&h, "way") && listed(&h, "axis"), "{:?}", h.texts.iter().map(|t| &t.0).collect::<Vec<_>>());
    let source = |h: &Hand| h.app.editor.shown().unwrap().doc.text();
    let made = h.app.editor.shown().unwrap().session.counts().0;
    h.press("stored");
    h.press("runs");
    h.settle();
    let written = |h: &Hand, call: &str| assert!(source(h).contains(call), "{:?}\n{}", h.app.editor.refused, source(h));
    written(&h, ".value(edits).knob(\"way\", 1)");
    h.press("z");
    h.press("x");
    h.settle();
    written(&h, ".knob(\"axis\", 0)");
    // Set in the running pipeline, none made anew.
    let open = h.app.editor.shown().unwrap();
    assert_eq!((open.running(), open.session.counts().0), (Some(Running::Live), made));
}

/// Two pipelines open, each defining the way `mine` and the node `own_turned` with knobs of its
/// own: of each the panel lists its own knobs, whichever was opened last, and also once the other
/// is closed.
#[test]
fn a_definition_is_the_pipelines_that_states_it_whatever_others_are_open() {
    let ctx = egui::Context::default();
    let files = ["own-way-one", "own-way-two"].map(|name| scratch_of("own_way", name));
    edit(&files[1], "\"way_turns\"", "\"way_shift\"");
    edit(&files[1], "\"own_turns\"", "\"own_shift\"");
    let dir = Scratch::new("hosted-own-way").file("config");
    let mut app = App::kept(&files.each_ref().map(|f| f.display().to_string()), None, dir.to_path_buf(), Launch::TestThread);
    for f in &files {
        settle(&mut app, &ctx, "running", |a| a.editor.graphs.len() == 2 && of(a, f).running() == Some(Running::AsShown));
    }
    let listed = |app: &mut App, file: &Path| {
        app.editor.push(Command::Open { path: file.display().to_string(), beside: false });
        let found = ["written", "kept"].map(|instance| {
            app.editor.push(Command::Pick { items: vec![Item::NodeInstance(instance.into())], add: false });
            frame(app, &ctx);
            let texts = frame(app, &ctx);
            let all = ["way_turns", "way_shift", "own_turns", "own_shift"];
            all.into_iter().filter(|k| texts.iter().any(|t| t == k)).collect::<Vec<_>>()
        });
        assert_eq!(app.editor.shown().unwrap().doc.path, of(app, file).doc.path);
        found.concat()
    };
    for (file, own) in [(0, ["way_turns", "own_turns"]), (1, ["way_shift", "own_shift"]), (0, ["way_turns", "own_turns"])] {
        assert_eq!(listed(&mut app, &files[file]), own, "{}", files[file].display());
    }
    app.editor.push(Command::Close(Which::Shown));
    assert_eq!(listed(&mut app, &files[1]), ["way_shift", "own_shift"]);
    assert_eq!(app.editor.graphs.len(), 1);
}

/// A mode is set by its name on a node instance of the pipeline's own node, and on one given a way
/// of the pipeline's own: found in what the pipeline defines, written into its source.
#[test]
fn a_mode_of_a_pipelines_own_definition_is_set_by_name() {
    let file = scratch_of("own_way", "own-way-mode");
    let mut doc = Document::open(&file).unwrap();
    for (instance, name, mode, value) in [("kept", "end", "far", 1.0), ("written", "way", "mine", 1.0)] {
        let set = Edit::SetKnobMode { id: instance.into(), knob: name.into(), mode: mode.into() };
        assert_eq!(doc.edit(&set), Ok(()), "{instance}");
        assert_eq!(knob(doc.graph(), instance, name), Some(value), "{instance}");
        assert!(doc.text().contains(&format!(".knob({name:?}, {mode:?})")), "{}", doc.text());
        let none = Edit::SetKnobMode { id: instance.into(), knob: name.into(), mode: "no such mode".into() };
        assert!(doc.edit(&none).unwrap_err().contains("no such mode"));
    }
}
