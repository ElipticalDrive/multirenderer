//! What the editor's test binaries share: a window's user (`Hand`), who drives the app by a
//! pointer and keys without a window, and the shapes and texts seen.
#![allow(dead_code)]
#[cfg(unix)]
pub mod pipe;

use mr_testing::Scratch;
use std::{fs, path::PathBuf, time::Instant};

use egui::{Color32, Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use mr_editor::{
    App,
    command::{Asked, Command},
    doc::{Item, Made},
    script::{self, Script},
    said::Said,
    session::{Drive, Launch, Session, State},
};
use std::time::Duration;

use mr_core::BuiltPipeline;

pub const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
pub const LEFT: PointerButton = PointerButton::Primary;
pub const RIGHT: PointerButton = PointerButton::Secondary;
pub const MIDDLE: PointerButton = PointerButton::Middle;
pub const CTRL: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };


/// A shape of a frame's draw list, whatever its kind: the colour it is filled with, the colour
/// and width of its stroke, and, of a text, its words and the colours its sections are given.
#[derive(Clone, Debug)]
pub struct Painted {
    pub bounds: Rect,
    pub fill: Option<Color32>,
    pub stroke: Option<(Color32, f32)>,
    pub text: Option<(String, Vec<Color32>)>,
}

impl Painted {
    /// Every shape of `shapes`, a list's own shapes flattened.
    pub fn gather(s: &egui::Shape, to: &mut Vec<Painted>) {
        use egui::{Shape, epaint::ColorMode};
        let solid = |c: &ColorMode| match c {
            ColorMode::Solid(c) => *c,
            ColorMode::UV(_) => Color32::TRANSPARENT,
        };
        let some = |c: Color32| (c != Color32::TRANSPARENT).then_some(c);
        let line = |s: &egui::Stroke| (s.width > 0.0 && s.color != Color32::TRANSPARENT).then_some((s.color, s.width));
        let path = |s: &egui::epaint::PathStroke| (s.width > 0.0).then_some((solid(&s.color), s.width)).filter(|s| s.0 != Color32::TRANSPARENT);
        let mut shape = |bounds: Rect, fill: Color32, stroke: Option<(Color32, f32)>| to.push(Painted { bounds, fill: some(fill), stroke, text: None });
        match s {
            Shape::Vec(v) => v.iter().for_each(|s| Painted::gather(s, to)),
            Shape::Rect(r) => shape(r.rect, r.fill, line(&r.stroke)),
            Shape::Circle(c) => shape(Rect::from_center_size(c.center, Vec2::splat(2.0 * c.radius)), c.fill, line(&c.stroke)),
            Shape::LineSegment { points, stroke } => shape(Rect::from_two_pos(points[0], points[1]), Color32::TRANSPARENT, line(stroke)),
            Shape::Path(p) => shape(Rect::from_points(&p.points), p.fill, path(&p.stroke)),
            Shape::CubicBezier(b) => shape(b.visual_bounding_rect(), b.fill, path(&b.stroke)),
            Shape::QuadraticBezier(b) => shape(b.visual_bounding_rect(), b.fill, path(&b.stroke)),
            Shape::Text(t) => {
                let mut colours: Vec<Color32> = t.galley.job.sections.iter().map(|s| s.format.color).collect();
                colours.iter_mut().for_each(|c| *c = if *c == Color32::PLACEHOLDER { t.fallback_color } else { *c });
                colours.extend(t.override_text_color);
                to.push(Painted { bounds: t.visual_bounding_rect(), fill: None, stroke: None, text: Some((t.galley.text().to_string(), colours)) });
            }
            _ => {}
        }
    }

    /// What of `look` the draw list `shapes` does not show, each part named: the words' colour (a
    /// text), the fill (a shape filled with it). Whatever the look leaves unstated is not asked
    /// for. Only the shapes meeting `on`, the rectangle of the marked thing, count.
    pub fn lacks(shapes: &[Painted], look: &mr_editor::explain::Look, on: Rect) -> Vec<String> {
        let shapes: Vec<&Painted> = shapes.iter().filter(|p| p.bounds.intersects(on)).collect();
        let clear = Color32::TRANSPARENT;
        let mut lacking = vec![];
        if look.words != clear && !shapes.iter().any(|p| p.text.as_ref().is_some_and(|t| t.1.contains(&look.words))) {
            lacking.push(format!("words {:?}", look.words));
        }
        if look.fill != clear && !shapes.iter().any(|p| p.fill == Some(look.fill)) {
            lacking.push(format!("a fill {:?}", look.fill));
        }
        lacking
    }
}

/// A window's user: a pointer, keys, and the texts seen.
pub struct Hand {
    pub app: App,
    pub ctx: egui::Context,
    pub time: f64,
    pub start: Instant,
    pub mods: Modifiers,
    pub texts: Vec<(String, Rect)>,
    /// The texts seen with the rectangle each is clipped to.
    pub clipped: Vec<(String, Rect, Rect)>,
    /// Every shape of the last frame's draw list.
    pub shapes: Vec<Painted>,
    /// The textures drawn but the fonts', each where.
    pub pictures: Vec<(egui::TextureId, Rect)>,
    pub size: Vec2,
    pub cursor: egui::CursorIcon,
    /// The pipeline's file (shared, or the test's own: written anew at its start).
    pub file: PathBuf,
    /// The directory of a file of the test's own, held as long as the pipeline: the last field, so
    /// dropped after it.
    pub own: Option<Scratch>,
}

impl Hand {
    /// With the source of a shipped pipeline open (shared: [`source`]), after `script`'s
    /// commands.
    pub fn new(graph: &str, script: &str) -> Hand {
        Hand::of(source(graph).into(), script)
    }

    /// [`Hand::new`], the source changed first (shared too: [`shared`]).
    pub fn changed(graph: &str, change: impl Fn(String) -> String, script: &str) -> Hand {
        let file = shared(&format!("{graph}-changed-"), &change(pipeline_text(graph).into()));
        Hand::of(file.into(), script)
    }

    /// [`Hand::changed`], in a file of the test's own ([`own_dir`]).
    pub fn own_changed(graph: &str, change: impl Fn(String) -> String, script: &str) -> Hand {
        let file = own_dir().file(&format!("{graph}.rs"));
        fs::write(&file, change(pipeline_text(graph).into())).unwrap();
        let mut h = Hand::of(file.to_path_buf(), script);
        h.own = Some(file);
        h
    }

    fn of(file: PathBuf, script: &str) -> Hand {
        let steps = script::parse(script).unwrap();
        let app = App::new(&[file.to_string_lossy().into_owned()], Some(Script::new(steps)), Launch::TestThread);
        let mut h = Hand { app, ctx: egui::Context::default(), time: 0.0, start: Instant::now(), mods: Modifiers::NONE, texts: vec![], clipped: vec![], shapes: vec![], pictures: vec![], size: vec2(1200.0, 800.0), cursor: egui::CursorIcon::Default, file, own: None };
        h.frames(4);
        h
    }

    pub fn frame(&mut self, events: Vec<Event>) {
        assert!(self.start.elapsed() < Duration::from_secs(240));
        self.time += 1.0 / 60.0;
        std::thread::sleep(Duration::from_millis(1));
        let events = std::iter::once(Event::ModifiersChanged(self.mods)).chain(events).collect();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            focused: true,
            max_texture_side: Some(16384),
            ..Default::default()
        };
        self.app.logic(&self.ctx);
        // What a frame asked of a file is there by the next.
        if self.app.editor.files.busy() {
            self.app.editor.settle();
        }
        let app = &mut self.app;
        let out = self.ctx.run_ui(input, |ui| app.draw(ui));
        self.cursor = out.platform_output.cursor_icon;
        self.shapes.clear();
        out.shapes.iter().for_each(|s| Painted::gather(&s.shape, &mut self.shapes));
        let textured = out.shapes.iter().map(|s| (s.shape.texture_id(), s.shape.visual_bounding_rect()));
        self.pictures = textured.filter(|t| t.0 != egui::TextureId::default()).collect();
        self.clipped.clear();
        for s in &out.shapes {
            let mut one = vec![];
            Painted::gather(&s.shape, &mut one);
            self.clipped.extend(one.into_iter().filter_map(|p| p.text.map(|t| (t.0, p.bounds, s.clip_rect))));
        }
        self.texts = self.shapes.iter().filter_map(|p| p.text.as_ref().map(|t| (t.0.clone(), p.bounds))).collect();
        out.drop_without_applying_deltas();
    }

    /// `n` frames, then more until every pipeline is made and nothing is built: what stands
    /// beside the lines changes when a pipeline lands, so a place read before it is not where the
    /// pointer finds the thing after.
    pub fn frames(&mut self, n: usize) {
        (0..n).for_each(|_| self.frame(vec![]));
        let mut waited = false;
        while !self.at_rest() {
            waited = true;
            self.frame(vec![]);
        }
        if waited {
            (0..3).for_each(|_| self.frame(vec![]));
        }
    }

    /// Every pipeline is made, nothing is built, and each has its tile's size.
    pub fn at_rest(&self) -> bool {
        let graphs = &self.app.editor.graphs;
        let states = graphs.iter().map(|o| o.session.state());
        self.app.editor.compiled() && !graphs.iter().any(|o| o.session.resizing()) && !states.into_iter().any(|s| matches!(s, State::Building | State::Compiling { .. }))
    }

    /// Until every pipeline is made and nothing is built.
    pub fn settle(&mut self) {
        self.frames(3);
        self.frames(8);
    }

    /// Where a text is painted first.
    pub fn seen(&self, text: &str) -> Option<Rect> {
        self.texts.iter().find(|t| t.0 == text).map(|t| t.1)
    }

    pub fn find(&self, text: &str) -> Rect {
        self.seen(text).unwrap_or_else(|| panic!("no `{text}` in {:?}", self.texts.iter().map(|t| &t.0).collect::<Vec<_>>()))
    }

    /// Where a text is painted last: in what is above the rest.
    pub fn top(&self, text: &str) -> Pos2 {
        self.texts.iter().rfind(|t| t.0 == text).unwrap_or_else(|| panic!("no `{text}` in {:?}", self.texts.iter().map(|t| &t.0).collect::<Vec<_>>())).1.center()
    }

    /// The top and height of line `line` of the source shown.
    pub fn band(&self, line: u32) -> egui::Rangef {
        let text = &self.app.editor.shown().unwrap().doc.code().unwrap().text;
        let code = self.texts.iter().find(|t| t.0 == *text).expect("the source is shown").1;
        let high = code.height() / text.lines().count() as f32;
        let top = code.top() + (line - 1) as f32 * high;
        egui::Rangef::new(top, top + high)
    }

    /// Where `words` stand beside the source, first at or below `line`.
    pub fn beside(&self, line: u32, words: &str) -> Rect {
        let from = self.band(line).min;
        let there = self.clipped.iter().filter(|t| t.0 == words && t.2.contains(t.1.left_center()) && t.1.center().y > from);
        there.map(|t| t.1).min_by(|a, b| a.top().total_cmp(&b.top())).unwrap_or_else(|| panic!("no `{words}` beside line {line}: {:?}", self.clipped.iter().map(|t| &t.0).collect::<Vec<_>>()))
    }

    /// The name of `item` (a node, an input, an output) beside the line that makes it.
    pub fn named(&self, item: &Item) -> Rect {
        let (Item::NodeInstance(name) | Item::Input(name) | Item::Output(name)) = item else { panic!("{item:?} has no name") };
        let line = self.app.editor.shown().unwrap().doc.line_of(&Made::Item(item.clone())).unwrap_or_else(|| panic!("no line makes {item:?}; said: {:?}", self.app.editor.log.iter().map(|l| &l.text).collect::<Vec<_>>()));
        let from = self.band(line).min;
        // The row's first words, or after a mark: left of any other row's readers of that name.
        let there = self.clipped.iter().filter(|t| t.0 == *name && t.2.contains(t.1.left_center()) && t.1.center().y > from);
        there.map(|t| t.1).min_by(|a, b| a.left().total_cmp(&b.left())).unwrap_or_else(|| panic!("no name of {item:?} beside line {line}"))
    }

    /// The name of `instance` beside its line.
    pub fn instance(&self, instance: &str) -> Pos2 {
        self.named(&Item::NodeInstance(instance.into())).center()
    }

    /// `words` in what is shown under the row of `instance`, the one selected.
    pub fn under(&self, instance: &str, words: &str) -> Rect {
        let row = self.named(&Item::NodeInstance(instance.into()));
        let below = self.clipped.iter().filter(|t| t.0 == words && t.1.top() >= row.bottom() - 2.0 && t.1.left() >= row.left() && t.2.contains(t.1.left_center()));
        below.map(|t| t.1).min_by(|a, b| a.top().total_cmp(&b.top())).unwrap_or_else(|| panic!("no `{words}` under {instance}: {:?}", self.texts.iter().map(|t| &t.0).collect::<Vec<_>>()))
    }

    /// The row of `item` beside its line, as far as the window goes to the right, a mark before its
    /// name with it.
    pub fn row_box(&self, item: &Item) -> Rect {
        let name = self.named(item);
        Rect::from_min_max(name.min - vec2(30.0, 0.0), pos2(self.size.x, name.max.y))
    }

    pub fn button(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        let modifiers = self.mods;
        self.frame(vec![Event::PointerButton { pos, button, pressed, modifiers }]);
    }

    pub fn at(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p)]);
    }

    pub fn click_by(&mut self, p: Pos2, by: PointerButton) {
        // Not a double click of the last.
        self.time += 1.0;
        self.at(p);
        self.button(p, by, true);
        self.button(p, by, false);
        self.frames(5);
    }

    pub fn click(&mut self, p: Pos2) {
        self.click_by(p, LEFT);
    }

    /// Clicks the text painted last.
    pub fn press(&mut self, text: &str) {
        let p = self.top(text);
        self.click(p);
    }

    pub fn menu(&mut self, p: Pos2) {
        self.click_by(p, RIGHT);
    }

    pub fn double(&mut self, p: Pos2) {
        self.time += 1.0;
        self.at(p);
        for pressed in [true, false, true, false] {
            self.button(p, LEFT, pressed);
        }
        self.frames(5);
    }

    pub fn drag(&mut self, from: Pos2, to: Pos2, by: PointerButton) {
        self.time += 1.0;
        self.at(from);
        self.button(from, by, true);
        (1..=6).for_each(|k| self.at(from.lerp(to, k as f32 / 6.0)));
        self.frames(1);
        self.button(to, by, false);
        self.frames(5);
    }

    pub fn wheel(&mut self, p: Pos2, by: f32) {
        self.at(p);
        let modifiers = self.mods;
        self.frame(vec![Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, by), phase: egui::TouchPhase::Move, modifiers }]);
        self.frames(40);
    }

    /// Pressed, held for `frames` frames and let go.
    pub fn hold(&mut self, key: Key, frames: usize) {
        let modifiers = self.mods;
        self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
        self.frames(frames);
        self.frame(vec![Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers }]);
        self.frames(3);
    }

    pub fn key(&mut self, key: Key) {
        self.hold(key, 0);
    }

    pub fn ctrl(&mut self, key: Key) {
        self.mods = CTRL;
        self.key(key);
        self.mods = Modifiers::NONE;
        self.frames(1);
    }

    pub fn write(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())]);
        self.frames(2);
    }

    pub fn run(&mut self, line: &str) {
        self.app.editor.push(Command::parse(line).unwrap());
        self.frames(6);
    }

    pub fn text(&self) -> String {
        self.app.editor.shown().unwrap().doc.text()
    }

    pub fn graph(&self) -> mr_core::BuiltPipeline {
        self.app.editor.shown().unwrap().doc.graph().clone()
    }

    /// The node of `instance`.
    pub fn node(&self, instance: &str) -> String {
        self.graph().instances.iter().find(|n| n.id == instance).unwrap().node.clone()
    }

    /// The first edge from `from`.
    pub fn edge_from(&self, from: &str) -> mr_core::pipeline::EdgeSpec {
        self.graph().edges.iter().find(|e| e.from.instance == from).unwrap().clone()
    }

    pub fn selected(&self) -> Vec<Item> {
        self.app.editor.shown().unwrap().selected.clone()
    }

    pub fn asked(&self) -> Option<&Asked> {
        self.app.editor.asked.as_ref().map(|a| &a.1.asked)
    }
}

/// The source of the pipeline `name` ([`pipeline_text`]) in a file every test shares (written
/// where it differs): a document edited as it is, no copy made first; its host is built once for all. A test that saves takes a file of its own ([`own_source`]).
pub fn source(name: &str) -> String {
    shared(&format!("{name}-"), pipeline_text(name))
}

/// A directory of the test's own (numbered by its thread's name, the test's): the same test run
/// beside it by another process writes over no file saved here before it is built.
pub fn own_dir() -> Scratch {
    let test: String = std::thread::current().name().unwrap_or("test").chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    Scratch::new(&test)
}

/// The source `text` with its rays cast by `jittered_rays` instead: rays with knobs to set, among them
/// `seed`, 1 by default, of no range.
pub fn keyed(text: String) -> String {
    assert!(text.contains("Primary"), "no `Primary` in:\n{text}");
    text.replace("Primary", "JitteredRays")
}

/// A source with a part of it changed.
pub trait Replaced {
    /// It with the first `from` in it replaced by `to`; a test whose `from` is nowhere in it fails.
    fn replaced(&self, from: &str, to: &str) -> String;
}

impl Replaced for str {
    #[track_caller]
    fn replaced(&self, from: &str, to: &str) -> String {
        assert!(self.contains(from), "no `{from}` to replace in:\n{self}");
        self.replacen(from, to, 1)
    }
}

/// Whether the devices the shipped pipeline `name` asks for open here; said where they do not.
pub fn opens(name: &str) -> bool {
    let made = mr_testing::compiled(&mr_testing::pipeline(name), &mr_parts::library(), mr_core::Options::default());
    if made.is_none() {
        eprintln!("SKIPPED: {name}: its devices cannot be opened here");
    }
    made.is_some()
}

/// The text of the pipeline `name`, a shipped one's or the tests' own.
pub fn pipeline_text(name: &str) -> &'static str {
    mr_testing::pipeline_code(name).text
}

/// [`source_of`], in a file of the test's own ([`own_dir`]): one it may save into.
pub fn own_source_of(g: &BuiltPipeline) -> Scratch {
    let file = own_dir().file("made.rs");
    fs::write(&file, made_text(g)).unwrap();
    file
}

/// A pipeline's source building `g`, written by the editor's own edits into a new pipeline's
/// (no host built for it), in a file every test shares.
pub fn source_of(g: &BuiltPipeline) -> String {
    shared("made-", &made_text(g))
}

/// The text of a pipeline building `g`, made by the editor's edits ([`source_of`]).
pub fn made_text(g: &BuiltPipeline) -> String {
    made(g).text()
}

/// A new pipeline's source (no host built for it) into which the editor's own edits put `g`, in
/// a file of its own.
pub fn made(g: &BuiltPipeline) -> mr_editor::doc::Document {
    // Read whole as it is opened; the edits after are made in memory.
    let file = Scratch::new("making").file("made.rs");
    fs::write(&file, mr_editor::doc::NEW).unwrap();
    let mut doc = mr_editor::doc::Document::unbuilt(&file).unwrap();
    doc.edit(&mr_editor::doc::Edit::Insert(Box::new(g.clone()))).unwrap_or_else(|e| panic!("{e}\n{g}"));
    doc
}

/// `text` in a file every test shares, named by what it holds (written where it differs).
pub fn shared(stem: &str, text: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    let dir = mr_testing::shared_dir("sources");
    let file = dir.join(format!("{stem}{:016x}.rs", h.finish()));
    if fs::read_to_string(&file).ok().as_deref() != Some(text) {
        // Written beside, then moved: a reader never sees half of it; the name is this call's own,
        // as tests of one process write the same text at once.
        static PARTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = PARTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let part = dir.join(format!("{}.{}.{n}.part", file.file_name().unwrap().to_string_lossy(), std::process::id()));
        fs::write(&part, text).unwrap();
        fs::rename(&part, &file).unwrap();
    }
    file.to_string_lossy().into_owned()
}

/// The shipped renderers, by name.
pub fn shipped() -> Vec<PathBuf> {
    let all: Vec<PathBuf> = mr_parts::pipelines().iter().map(|p| p.name.into()).collect();
    assert!(!all.is_empty());
    all
}


/// The editor's lines for the shipped pipeline `name`: what the tests' world uses and the pipeline
/// lacks said not to be asked for.
pub fn shipped_lines(name: &str) -> Vec<String> {
    let g = mr_testing::pipeline(name);
    let uses = mr_testing::world_uses();
    let off = g.inputs.iter().flat_map(|i| i.fields.iter().map(move |f| (&i.name, f)));
    let off = off.filter(|(_, f)| f.1 == 0.0 && uses.contains(f.0.as_str())).map(|(i, f)| format!("input-field {i} {} 0", f.0));
    off.collect()
}

/// Makes the commands; none is refused.
pub fn make(e: &mut mr_editor::editor::Editor, lines: &[&str]) {
    for l in lines {
        e.push(Command::parse(l).unwrap());
        assert_eq!(e.settle(), Vec::<String>::new(), "{l}");
    }
}

/// The texts of the frame `app` paints in a window of `size`, each with where it is painted.
pub fn painted_at(size: Vec2, app: &mut App, ctx: &egui::Context, time: f64, events: Vec<Event>) -> Vec<(String, Rect)> {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        time: Some(time),
        events,
        focused: true,
        ..Default::default()
    };
    app.logic(ctx);
    // What a frame asked of a file is there by the next.
    if app.editor.files.busy() {
        app.editor.settle();
    }
    let out = ctx.run_ui(input, |ui| app.draw(ui));
    let mut texts = vec![];
    fn gather(s: &egui::Shape, to: &mut Vec<(String, Rect)>) {
        match s {
            egui::Shape::Text(t) => to.push((t.galley.text().to_string(), t.visual_bounding_rect())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| gather(s, to)),
            _ => {}
        }
    }
    out.shapes.iter().for_each(|s| gather(&s.shape, &mut texts));
    out.drop_without_applying_deltas();
    texts
}

/// Ticks `s` until `done`; what it said meanwhile. A test waiting over 400 s fails saying what it
/// waited for, the session's state and what was said.
pub fn until(s: &mut Session, drive: &Drive, what: &str, done: impl Fn(&Session) -> bool) -> Vec<Said> {
    let t = Instant::now();
    let mut said = vec![];
    // Ticked before the first asking: `drive` reaches the session first (a session not yet told
    // it is paused rests between two frames, and the next comes after `done` said yes).
    s.tick(drive, &mut said);
    while !done(s) {
        assert!(t.elapsed() < Duration::from_secs(400), "{what}: {}: {said:?}", s.state());
        std::thread::sleep(Duration::from_millis(1));
        s.tick(drive, &mut said);
    }
    said
}

/// Goes on, the frames of every open pipeline shown in a tile of `size`, until `done`; a test
/// waiting over ten minutes fails saying what it waited for, the shown session's state and the
/// log.
pub fn until_shown(e: &mut mr_editor::editor::Editor, size: [u32; 2], what: &str, done: impl Fn(&mr_editor::editor::Editor) -> bool) {
    let t = Instant::now();
    loop {
        e.graphs.iter_mut().for_each(|o| o.session.shown_at(size));
        e.frame();
        if done(e) {
            return;
        }
        let log: Vec<&str> = e.log.iter().map(|l| l.text.as_str()).collect();
        let state = e.shown().map_or("nothing shown".to_string(), |o| o.session.state().to_string());
        assert!(t.elapsed() < Duration::from_secs(600), "{what}: {state}: {log:?}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Whether `s`, which gave `before` frames when what was asked of it had reached it, gave one asked
/// for since: paused, whether it asks for none any more.
fn went_on(s: &Session, before: u64, paused: bool) -> bool {
    if paused { !s.busy() } else { s.counts().1 >= before + 2 }
}

/// What `s` was told last of what runs, told apart from any other.
fn told(s: &Session) -> Option<*const mr_core::Status> {
    s.status().map(std::ptr::from_ref)
}

/// Whether `s` was told since `before` that what it runs is made of all it was given and has nothing
/// more to show ([`mr_core::Status`]). A world made inside a pipeline comes some runs after the
/// first, so a frame not waited for may be one without it.
fn rests(s: &Session, before: Option<*const mr_core::Status>) -> bool {
    told(s) != before && whole(s)
}

/// Whether what `s` runs is, as told last, made of all it was given with nothing more to show.
pub fn whole(s: &Session) -> bool {
    s.status().is_some_and(|s| s.settled && s.holds_all)
}

/// `words`, a picture of `size` come to rest; one of one colour, as one without its world is, is
/// refused.
#[track_caller]
fn picture(words: std::sync::Arc<[u32]>, size: [u32; 2]) -> std::sync::Arc<[u32]> {
    let pixels = (size[0] * size[1]) as usize;
    let of_one = words.chunks((words.len() / pixels).max(1)).all(|p| p == &words[..p.len()]);
    assert!(!of_one, "a picture of one colour: {:?}", words.first().copied().map(f32::from_bits));
    words
}

/// The picture `e`, its pipeline's first output shown at `size`, comes to rest at: of the newest
/// pipeline, told of ([`rests`]) after a frame asked for from now on, so that the picture is of no
/// run before the one that was told of.
#[track_caller]
pub fn settled(e: &mut mr_editor::editor::Editor, size: [u32; 2]) -> std::sync::Arc<[u32]> {
    let shown = |e: &mr_editor::editor::Editor, is: &dyn Fn(&Session) -> bool| e.shown().is_some_and(|o| is(&o.session));
    until_shown(e, size, "compiled", |e| e.compiled() && shown(e, &|s| !s.outputs().is_empty()));
    let n = e.shown().unwrap().session.counts().1;
    until_shown(e, size, "a frame asked for since", |e| shown(e, &|s| went_on(s, n, e.paused)));
    let before = told(&e.shown().unwrap().session);
    until_shown(e, size, "all shown", |e| shown(e, &|s| rests(s, before)));
    picture(e.shown().unwrap().session.outputs()[0].words.clone(), size)
}

/// [`settled`] of a session by itself, its first output of `size`; with it, what it said meanwhile.
#[track_caller]
pub fn rested(s: &mut Session, drive: &Drive, size: [u32; 2]) -> (std::sync::Arc<[u32]>, Vec<Said>) {
    let mut said = until(s, drive, "a frame", |s| !s.outputs().is_empty());
    let n = s.counts().1;
    said.extend(until(s, drive, "a frame asked for since", |s| went_on(s, n, drive.paused)));
    let before = told(s);
    said.extend(until(s, drive, "all shown", |s| rests(s, before)));
    // Paused, the frame told of may be under way here still.
    said.extend(until(s, drive, "its frame", |s| !drive.paused || !s.busy()));
    (picture(s.outputs()[0].words.clone(), size), said)
}

/// The library, its pinhole camera refusing an eye farther along x than its knob `reach` says.
pub fn near_only() -> mr_core::Library {
    let mut lib = mr_parts::library();
    let mut c = lib.node("pinhole_camera").expect("a camera");
    c.knobs.push(mr_core::KnobDecl { name: "reach", default: Some(1000.0), doc: "planted", ..mr_core::KnobDecl::NONE });
    c.functions.iter_mut().for_each(|f| f.apis = vec!["scalar"]);
    c.code = vec![];
    let (new, from, view) = (c.new.clone(), c.inputs[0].role(), c.inputs[0].stored.expect("a view is stored"));
    let x = view.fields.iter().find(|f| f.name == "x").expect("where the eye is").word;
    c.new = mr_core::instance_maker(move |k| {
        let reach = k.get("reach");
        mr_testing::around::around(new(k), move |inner, function, io| {
            if f64::from(f32::from_bits((view.upload)(io.read_value(from).expect("a view"))[x])) > reach {
                mr_core::refuse("an eye too far off");
            }
            inner.call(function, io);
        })
    });
    mr_testing::remade(&mut lib, "pinhole_camera", mr_core::node_maker(move || c.clone()));
    lib
}

/// The pipeline shown by `e` run of the library [`near_only`].
pub fn run_near_only(e: &mut mr_editor::editor::Editor) {
    run_of(e, near_only());
}

/// The nodes of the spine placed on the GPU by [`holding`].
const ON_THE_GPU: [&str; 7] = ["cam", "store", "walk", "prim", "share", "openness", "shade"];

/// The source of the spine, `text`, asking how open the sky is, on the GPU: code that holds the value
/// of a knob, which the line [`HELD_KNOB`] changes.
pub fn holding(text: String) -> String {
    let gpu = "        let gpu = s.unit(&[\"gpu\"]).named(\"gpu\");\n        let view = ";
    let changed = text.replaced("        let view = ", gpu).replaced(".field(\"h\", 200)", ".field(\"h\", 200).field(\"occlusion\", 1)");
    let on = |text: String, instance: &&str| text.replaced(&format!(".named(\"{instance}\")"), &format!(".named(\"{instance}\").within(gpu)"));
    ON_THE_GPU.iter().fold(changed, on)
}

/// The line changing the knob of [`holding`].
pub const HELD_KNOB: &str = "knob openness reach 8";

/// Whether the pipeline of [`holding`] opens here.
pub fn holding_opens() -> bool {
    opens(&format!("spine view.occlusion=1 {}", ON_THE_GPU.map(|n| format!("{n}.place=gpu")).join(" ")))
}

/// The pipeline shown by `e` run of the library `lib`.
pub fn run_of(e: &mut mr_editor::editor::Editor, lib: mr_core::Library) {
    let (pose, id) = (e.pose, e.shown().expect("a pipeline shown").id);
    let open = e.graphs.iter_mut().find(|o| o.id == id).expect("it is open");
    let drive = mr_editor::session::Drive { pose: pose.as_ref(), launch: mr_editor::session::Launch::TestThread, ..Default::default() };
    open.session = mr_editor::session::Session::with_library("near", open.doc.graph(), lib, open.doc.around(), &drive, e.leaving.clone());
}

/// `pose`, its eye farther off than the camera of [`near_only`] takes.
pub fn far_off(pose: mr_parts::flown::Pose) -> mr_parts::flown::Pose {
    mr_parts::flown::Pose { eye: [2000.0, pose.eye[1], pose.eye[2]], ..pose }
}

/// The text of the pipeline `discover`, its discoverer given the volume of a second storage beside
/// the walk of the first.
pub fn two_storages(text: String) -> String {
    text
        .replaced("        let walk = ", "        let other = s.add(ChangesVolume::DenseGrid).named(\"other\");\n        let walk = ")
        .replaced("        disc.volume(store.volume);\n", "        other.changes(world.cells);\n        disc.volume(other.volume);\n")
}
