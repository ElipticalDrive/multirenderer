//! Features switched while a pipeline runs (`mr_core::compile::Switching`): a view's knobs
//! `switchable.FEATURE` state the set; the feature's own knob then switches it with no
//! recompilation, also one bringing a node no input of its own. With the library: the spine,
//! lighting in the set, switched off and on while it runs, gives word for word the runs of the
//! spine compiled for each request, at once at each switch, and the combination compiled again
//! finds every build of its code already loaded.
//! With planted parts and the planted view's three features: 1 + k pipelines compiled for k = 3,
//! never 2^k, each run giving what its combination compiled alone gives; a switch to a
//! combination not ready waits, the present one running, and is made once it is; what is kept
//! stays within the cap; a member the pipeline cannot be switched to, a feature the type does not
//! state and a value other than 0 or 1 are refused by name; no set prepares nothing. A switch
//! takes over a running asynchronous producer with its state, as a pipeline compiled anew does,
//! and the values of a type of changes waiting for the caller's section, switched: every one
//! arrives after it; so it does with other nodes of its own, one section become two or two one, its
//! nodes those of the caller's section before or after: state goes with its node, and what waited
//! still arrives, but for what was made of what the switch changed, also where the sections made
//! one hold other changes of one input, or were not all reached by an earlier switch; an input node
//! made a section of its own as the pipeline runs gives the value its text states, once; what the
//! caller counts (a gate's bytes, calls through open values) goes on being counted. A view's
//! knob of the system itself (`mr_core::of_system`) is switched in no set, every part of the
//! pipeline following, and stays as set over a switch and an observation.
use mr_core::EdgeFn;
use mr_core::{
    Access, Category, Node, Domain, DynInstance, Feature, FnDecl, BuiltPipeline,
    InputRole, Io, Isolated, InformationKind, Library, Merge, Options, OutputRole, Parts, Port, CompiledPipeline, Read,
    Stored, TypePart, Value, Write, Why, Invalid,
};
use mr_core::pipeline::{Gate, NodeInstance, Output, Part as _, Pipeline, Timing};
use mr_parts::passed;
use mr_testing::planted;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use mr_testing::{built, set_field};

mr_core::roles! { in { glow, x, y, p, z, last, c, of, wanted, told, r#in, d, size, unread, view } out { out, wish, tells, f, size } }

mr_core::parts! {
    Planted {
        Counts = "counts", One = "one", AddsBy = "adds_by", Relays = "relays",
        CountsStored = "counts_stored", AsksBeside = "asks_beside", Shines = "shines",
        Stores = "stores", Counting = "counting", AsksLater = "asks_later", Ten = "ten",
        HandsLater = "hands_later", Size = "size", Bagging = "bagging", Flags = "flags",
        FiveMore = "five_more", Peeks = "peeks", ShinesLater = "shines_later",
        StepsLater = "steps_later", Stepping = "stepping", Striding = "striding",
        Gleams = "gleams", Hundred = "hundred", Sums = "sums", Looks = "looks",
        RelaysShown = "relays_shown", Passes = "passes", RelaysGlowing = "relays_glowing",
        Trails = "trails", TalliesLater = "tallies_later", Glints = "glints",
        Thousand = "thousand", Rings = "rings", RelaysMore = "relays_more", Tallies = "tallies",
        Adapts = "adapts",
    }
}

const SIZE: [u32; 2] = [64, 40];

fn options() -> Options {
    Options::default()
}

fn compiled(g: &BuiltPipeline, lib: &Library) -> Result<CompiledPipeline, String> {
    CompiledPipeline::compile_with(g, lib, options()).map_err(|e| mr_core::compile::said(&e))
}

fn refused(g: &BuiltPipeline, lib: &Library) -> Vec<Invalid> {
    CompiledPipeline::compile_with(g, lib, options()).err().expect("refused")
}

/// Whether `e` holds a refusal of kind `why` at `at` naming `named`.
fn holds(e: &[Invalid], why: Why, at: &str, named: &str) -> bool {
    e.iter().any(|e| *e == (why, at) && e.reason.contains(named))
}

// ---- Lighting, with the library.

/// The spine, lighting requested as `lighting` says, in the switchable set where `switchable`.
fn spine(lighting: f64, switchable: bool) -> BuiltPipeline {
    let mut g = mr_testing::by_parts(&mr_testing::pipeline("spine"));
    set_field(&mut g, "view", "lighting", Some(lighting));
    set_field(&mut g, "view", "switchable.lighting", switchable.then_some(1.0));
    g
}

/// A fed pipeline of `g` at the tests' size.
fn fed(g: &BuiltPipeline, lib: &Library) -> mr_testing::Running {
    let mut fed = mr_testing::Running::by_parts(compiled(g, lib).unwrap(), 0.0);
    mr_parts::set_size(&mut fed.compiled, SIZE).unwrap();
    fed
}

/// The first output's words of each of `n` runs.
fn all_runs(fed: &mut mr_testing::Running, n: usize) -> Vec<Vec<u32>> {
    (0..n).map(|_| fed.run_once().unwrap().remove(0).words.to_vec()).collect()
}

#[test]
fn the_spine_switches_lighting_off_and_on_as_compiled_for_each() {
    let lib = mr_parts::library();
    let (mut lit, mut unlit) = (fed(&spine(1.0, false), &lib), fed(&spine(0.0, false), &lib));
    let (lit_runs, unlit_runs) = (all_runs(&mut lit, 6), all_runs(&mut unlit, 6));
    assert_ne!(lit_runs[5], unlit_runs[5], "lit and unlit give the same image");
    let mut switched = fed(&spine(1.0, true), &lib);
    switched.compiled.finish_preparing().unwrap();
    let s = switched.compiled.switching().expect("a set");
    assert_eq!((s.present.clone(), s.prepared.clone(), s.compiled), (vec![true], vec![vec![false]], 2));
    let mut got = all_runs(&mut switched, 2);
    switched.compiled.set_knob("view", "lighting", 0.0).unwrap();
    // At once: the pipeline compiled before runs from the next run on.
    let s = switched.compiled.switching().unwrap();
    assert_eq!((s.present, s.waiting), (vec![false], None));
    assert!(switched.compiled.inputs().iter().all(|(n, _)| !["world_sky", "world_lights"].contains(&n.as_str())), "{:?}", switched.compiled.inputs());
    got.extend(all_runs(&mut switched, 2));
    switched.compiled.finish_preparing().unwrap();
    let before = switched.compiled.builds().len();
    switched.compiled.set_knob("view", "lighting", 1.0).unwrap();
    assert_eq!(switched.compiled.switching().unwrap().waiting, None);
    got.extend(all_runs(&mut switched, 2));
    let expected: Vec<Vec<u32>> = [&lit_runs[..2], &unlit_runs[2..4], &lit_runs[4..]].concat();
    assert!(got == expected, "the runs switched differ from those compiled for each request");
    // Compiled again, the lit combination built nothing: every build was loaded before.
    let again = &switched.compiled.builds()[before..];
    assert!(!again.is_empty(), "the lit pipeline builds code");
    assert!(again.iter().all(|b| b.how.as_deref().is_ok_and(|h| h.contains("already loaded"))), "{again:?}");
    assert_eq!(switched.compiled.switching().unwrap().refused, vec![]);
}

/// Holds back, in `lib`, every thread preparing a combination with node `node` where the
/// node's instance is made, once told so (`true`): none is ready meanwhile. Told to let go
/// (`false`), waits until one was held and each held has ended: what it made is ready, though
/// nobody looked yet.
fn held_back(lib: &mut Library, node: &str) -> impl Fn(bool) + use<> {
    /// Whether threads are held; how many were, and how many of them have not ended.
    type Held = std::sync::Arc<(std::sync::Mutex<(bool, u32, u32)>, std::sync::Condvar)>;
    /// Tells of its thread's end when dropped, with what the thread keeps.
    struct Ends(Held);
    impl Drop for Ends {
        fn drop(&mut self) {
            self.0.0.lock().unwrap().2 -= 1;
            self.0.1.notify_all();
        }
    }
    thread_local!(static ENDS: std::cell::RefCell<Option<Ends>> = const { std::cell::RefCell::new(None) });
    let held = Held::default();
    let makes = held.clone();
    let listed = lib.nodes_mut().iter_mut().find(|c| c.0 == node).expect("of the library");
    let made = listed.1.clone();
    listed.1 = mr_core::node_maker(move || {
        let (mut c, held) = (made(), makes.clone());
        let new = c.new.clone();
        // Where a combination is prepared beside the pipeline, and nowhere else.
        c.new = mr_core::instance_maker(move |k| {
            let mut state = held.0.lock().unwrap();
            if state.0 && std::thread::current().name() == Some("a switch prepared") {
                if ENDS.with_borrow(Option::is_none) {
                    ENDS.set(Some(Ends(held.clone())));
                    (state.1, state.2) = (state.1 + 1, state.2 + 1);
                    held.1.notify_all();
                }
                state = held.1.wait_while(state, |s| s.0).unwrap();
            }
            drop(state);
            new(k)
        });
        c
    });
    move |on| {
        let mut state = held.0.lock().unwrap();
        if !on {
            state = held.1.wait_while(state, |s| s.1 == 0).unwrap();
        }
        (state.0, state.1) = (on, 0);
        held.1.notify_all();
        if !on {
            drop(held.1.wait_while(state, |s| s.2 > 0).unwrap());
        }
    }
}

/// A feature switched on before the pipeline with it is compiled is shown from the run that
/// pipeline first runs, whole: the member of the world it alone reads, held by nobody before, is
/// fed to that very run. Ready between two runs, that is the next; ready once a run was fed,
/// that run is still the present pipeline's and the one after it the first switched. So each run
/// is the one of the two requests' it is of, as that gives it alone.
#[test]
fn a_feature_switched_on_before_it_is_compiled_shows_no_run_without_its_member() {
    let mut lib = mr_parts::library();
    let hold = held_back(&mut lib, &mr_testing::instance_mut(&mut spine(1.0, false), "shade").node);
    let (mut lit, mut unlit) = (fed(&spine(1.0, false), &lib), fed(&spine(0.0, false), &lib));
    let (lit_runs, unlit_runs) = (all_runs(&mut lit, 6), all_runs(&mut unlit, 6));
    for once_fed in [false, true] {
        hold(true);
        let mut switched = fed(&spine(0.0, true), &lib);
        assert!(all_runs(&mut switched, 2) == unlit_runs[..2]);
        switched.compiled.set_knob("view", "lighting", 1.0).unwrap();
        assert_eq!(switched.compiled.switching().unwrap().waiting, Some(vec![true]));
        let mut got = all_runs(&mut switched, 1);
        if once_fed {
            switched.hand();
        }
        hold(false);
        if once_fed {
            got.push(switched.compiled.next_values().unwrap().remove(0).words.to_vec());
        }
        got.extend(all_runs(&mut switched, 6 - 2 - got.len()));
        assert_eq!(switched.compiled.switching().unwrap().present, [true]);
        // Of each run, whether it is the lit one, whether the unlit one.
        let of: Vec<_> = (2..6).map(|k| (got[k - 2] == lit_runs[k], got[k - 2] == unlit_runs[k])).collect();
        let expected: Vec<_> = (2..6).map(|k| (k > 2 + usize::from(once_fed), k <= 2 + usize::from(once_fed))).collect();
        assert_eq!(of, expected, "ready once a run was fed {once_fed}: (lit, unlit) per run");
        // None of its threads is left to be held with the next one's.
        switched.compiled.finish_preparing().unwrap();
    }
}

/// The same of values made for a pipeline held elsewhere, as a window makes them for its renderer:
/// ready once a run's values were made, before the renderer has them, the pipeline switched to runs
/// the run after, and what that is to be given anew is named by the run before it. And of a
/// shot of a pipeline held here, as its reading back is measured.
#[test]
fn a_run_is_run_by_the_pipeline_its_values_were_made_for_whoever_makes_them() {
    let mut lib = mr_parts::library();
    let hold = held_back(&mut lib, &mr_testing::instance_mut(&mut spine(1.0, false), "shade").node);
    let (mut lit, mut unlit) = (fed(&spine(1.0, false), &lib), fed(&spine(0.0, false), &lib));
    let (lit_runs, unlit_runs) = (all_runs(&mut lit, 6), all_runs(&mut unlit, 6));
    // Of run `k` and those after it: whether it is the lit one, whether the unlit one.
    let of = |got: &[Vec<u32>], k: usize| -> Vec<(bool, bool)> { got.iter().zip(k..).map(|(g, k)| (*g == lit_runs[k], *g == unlit_runs[k])).collect() };
    let (shown_lit, shown_unlit) = ((true, false), (false, true));
    let g = spine(0.0, true);

    hold(true);
    let (made, with) = (g.clone(), lib.clone());
    let r = mr_core::RendererThread::start("held elsewhere", move || CompiledPipeline::compile_with(&made, &with, options()));
    // The world stands still, what the lit read of it: given once, and again where what held it started over.
    let parts: Vec<(String, String)> = lit.compiled.inputs().into_iter().filter(|i| i.0.starts_with("world_")).collect();
    let mut given = false;
    let mut values = |restarted: &[String]| -> Vec<mr_core::InputValue> {
        let asked = parts.iter().filter(|(name, _)| !given || restarted.contains(name));
        let world: Vec<_> = asked.map(|(name, ty)| (name.clone(), mr_core::InputElement::of(ty, &[]), mr_testing::values_of(name, 0.0)())).collect();
        given = true;
        mr_parts::sized(&g, SIZE).unwrap().into_iter().chain(world).collect()
    };
    let mut restarted = vec![];
    let mut got = vec![];
    for k in 0..6 {
        if k == 2 {
            let shot = r.shoot(vec![("view".into(), "lighting".into(), 1.0)], false).wait().unwrap();
            assert_eq!(shot.refused, Vec::<String>::new());
            restarted.extend(shot.restarted);
        }
        let given = values(&restarted);
        if k == 2 {
            hold(false);
        }
        let shot = r.shoot_with(vec![], given, true).wait().unwrap();
        assert_eq!((shot.refused, shot.switched), (vec![], k == 3), "run {k}");
        restarted = shot.restarted;
        got.push(shot.outputs.unwrap().remove(0).words.to_vec());
    }
    assert_eq!(of(&got, 0), [shown_unlit, shown_unlit, shown_unlit, shown_lit, shown_lit, shown_lit], "elsewhere: (lit, unlit) per run");
    r.ask(|p| p.finish_preparing()).wait().unwrap().unwrap();

    hold(true);
    let mut here = fed(&g, &lib);
    let shot = |here: &mut mr_testing::Running| {
        here.hand();
        mr_core::renderer::shoot(&mut here.compiled, vec![], vec![], true).outputs.unwrap().remove(0).words.to_vec()
    };
    let mut got = vec![shot(&mut here), shot(&mut here)];
    here.compiled.set_knob("view", "lighting", 1.0).unwrap();
    got.push(shot(&mut here));
    hold(false);
    got.extend((3..6).map(|_| shot(&mut here)));
    // Looked at last as the run before ended: made after the one under way.
    assert_eq!(of(&got, 0), [shown_unlit, shown_unlit, shown_unlit, shown_unlit, shown_lit, shown_lit], "a shot: (lit, unlit) per run");
    here.compiled.finish_preparing().unwrap();
}

#[test]
fn a_feature_the_pipeline_does_not_support_is_refused_in_the_set() {
    let lib = mr_parts::library();
    let mut g = spine(1.0, true);
    set_field(&mut g, "view", "switchable.textures", Some(1.0));
    let e = refused(&g, &lib);
    assert!(holds(&e, Why::Unsupported, "view", "`textures` of the switchable set cannot be switched on"), "{e:?}");
    assert!(!e.iter().any(|e| e.reason.starts_with("`lighting`")), "{e:?}");
}

/// `g` with a history of its picture, shown before the picture itself.
fn with_history(mut g: BuiltPipeline) -> BuiltPipeline {
    let (name, from) = g.outputs[0].clone();
    let mut history = mr_testing::instance_of("history", "temporal_accumulate");
    history.knobs.push(("weight".into(), 0.25));
    g.instances.push(history);
    let mut last = mr_testing::link("history.colour", "history.last");
    last.timing = Timing::Late;
    g.edges.extend([mr_testing::link(&from.to_string(), "history.colour"), mr_testing::link("view", "history.view"), last]);
    g.outputs = vec![(name, mr_testing::end("history.colour")), ("bare".into(), from)];
    g
}

/// A history of the spine's picture begins anew as lighting is switched: the first run after is
/// the picture as it is now, nothing of the lit one left in it; the world it is made of stays.
#[test]
fn a_history_shows_nothing_of_the_lighting_switched_off() {
    let lib = mr_parts::library();
    let g = with_history(spine(1.0, true));
    let mut p = fed(&g, &lib);
    p.compiled.finish_preparing().unwrap();
    let mut before = None;
    for lighting in [1.0, 0.0, 1.0] {
        p.compiled.set_knob("view", "lighting", lighting).unwrap();
        assert_eq!(p.compiled.switching().unwrap().waiting, None);
        // The history reads the view too.
        let of_world = |n: &String| !["world_sky", "world_lights"].contains(&n.as_str()) && n != "view";
        assert!(!p.compiled.restarted().iter().any(of_world), "lighting {lighting}: the world is given again");
        for k in 0..2 {
            let out = p.run_once().unwrap();
            assert!(out[0].words == out[1].words, "lighting {lighting}, run {k}: not the picture as it is now");
            assert_ne!(before.replace(out[1].words.clone()).filter(|_| k == 0).as_ref(), Some(&out[1].words), "lighting {lighting} changes nothing");
        }
        p.compiled.finish_preparing().unwrap();
    }
}

// ---- Three planted features: `shine`, `gleam` and `glint` of the planted view.

const LOOK: InformationKind = InformationKind { name: "look", doc: "planted" };
const FEATURES: [Feature; 3] = [
    Feature { name: "shine", doc: "planted", concerns: &[LOOK] },
    Feature { name: "gleam", doc: "planted", concerns: &[LOOK] },
    Feature { name: "glint", doc: "planted", concerns: &[LOOK] },
];

/// A planted value: a list of words.
struct Words(Vec<u32>);

fn words(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Words>().expect("words").0.clone();
    let download = |w: &[u32], _: Option<Value>, _: mr_core::PartBits| -> Value { Box::new(Words(w.to_vec())) };
    let category = Category::new("Words", "A planted list of words.").carrying(&[LOOK]);
    Port::of::<Words>(name).stored(Stored::new(1, upload, download)).category(category)
}

/// The native API and one holding words, of the library.
fn apis() -> (&'static str, &'static str) {
    mr_testing::planted::apis(&mr_parts::library())
}

fn first(io: &Io, input: In) -> u32 {
    io.read::<Words>(input).0.first().copied().unwrap_or(0)
}

fn once(name: &'static str, reads: &[usize]) -> FnDecl {
    FnDecl {
        reads: reads.iter().map(|&input| Read::Input { input, how: Access::AtAny }).collect(),
        writes: vec![Write::Output { port: 0, how: mr_core::Out::One }],
        apis: vec![apis().0],
        ..FnDecl::new(name, Domain::Once)
    }
}

/// Gives `[n]`.
struct Constant(u32);
impl DynInstance for Constant {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Words(vec![self.0]));
    }
}

/// Its input `x`, plus its input `glow` when made with its feature.
struct Glowing(bool);
impl DynInstance for Glowing {
    fn call(&mut self, _: usize, io: &mut Io) {
        let glow = if self.0 { first(io, In::glow) } else { 0 };
        io.write(Out::out, Words(vec![first(io, In::x) + glow]));
    }
}

fn constant(n: u32) -> Node {
    let f = once("make", &[]);
    Node { outputs: vec![words("out")], functions: vec![f], doc: "A planted part.", ..Node::new(mr_core::instance_maker(move |_| Box::new(Constant(n)))) }
}

/// Adds `glow` to `x` with feature `f`, read from its view.
fn glowing(f: Feature) -> Node {
    let view = planted::sight::sight("view", apis().0, apis().1);
    let inputs = vec![words("x"), words("glow").only_with(f), view.reads(f.name)];
    let new = mr_core::instance_maker(move |k| Box::new(Glowing(k.with(f.name))));
    Node { inputs, outputs: vec![words("out").carries(In::x)], functions: vec![once("paint", &[0, 1])], doc: "A planted part.", ..Node::new(new) }
}

/// Gives `[n]` at its nth run: its state. Counts as a call of an open value too.
#[derive(Default)]
struct Counting(u32);
impl DynInstance for Counting {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.open_calls().tick();
        self.0 += 1;
        io.write(Out::out, Words(vec![self.0]));
    }
}

/// A planted list of changes, each a step of one.
struct Steps(Vec<u32>);

fn steps(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Steps>().expect("steps").0.clone();
    let download = |w: &[u32], _: Option<Value>, _: mr_core::PartBits| -> Value { Box::new(Steps(w.to_vec())) };
    const STEP: &[mr_core::Field] = &[mr_core::Field { name: "step", word: 0, number: mr_core::Number::U32 }];
    Port::of::<Steps>(name).stored(Stored { fields: STEP, ..Stored::new(1, upload, download) }).changes(mr_core::end_to_end)
}

/// How many runs of `stepping` began.
static STEPPED: AtomicU64 = AtomicU64::new(0);

/// Gives one step a run.
struct Stepping;
impl DynInstance for Stepping {
    fn call(&mut self, _: usize, io: &mut Io) {
        STEPPED.fetch_add(1, Ordering::SeqCst);
        io.write(Out::out, Steps(vec![1]));
    }
}

fn stepping() -> Node {
    let f = FnDecl { pure: false, ..once("step", &[]) };
    Node { outputs: vec![steps("out")], functions: vec![f], doc: "A planted part.", ..Node::new(mr_core::instance_maker(|_| Box::new(Stepping))) }
}

/// The steps its run took, plus its input `glow` when made with its feature.
struct Counted(bool);
impl DynInstance for Counted {
    fn call(&mut self, _: usize, io: &mut Io) {
        let glow = if self.0 { first(io, In::glow) } else { 0 };
        io.write(Out::out, Words(vec![io.read::<Steps>(In::x).0.len() as u32 + glow]));
    }
}

/// [`Counted`] of `shine`, reading its steps asynchronously.
fn steps_later() -> Node {
    let f = FEATURES[0];
    let view = planted::sight::sight("view", apis().0, apis().1);
    let inputs = vec![steps("x"), words("glow").only_with(f), view.reads(f.name)];
    let new = mr_core::instance_maker(move |k| Box::new(Counted(k.with(f.name))));
    Node { inputs, outputs: vec![words("out")], functions: vec![once("count", &[0, 1])], doc: "A planted part.", ..Node::new(new) }
}

thread_local! {
    /// How many steps a run of `striding` gives: of the caller's section, so on its test's thread.
    static STRIDES: std::cell::Cell<u32> = const { std::cell::Cell::new(1) };
}

/// Gives [`STRIDES`] steps a run.
struct Striding;
impl DynInstance for Striding {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Steps(vec![1; STRIDES.get() as usize]));
    }
}

fn striding() -> Node {
    let f = FnDecl { pure: false, ..once("step", &[]) };
    Node { outputs: vec![steps("out")], functions: vec![f], doc: "A planted part.", ..Node::new(mr_core::instance_maker(|_| Box::new(Striding))) }
}

/// The steps its run took, as many 1s as of its input `x` and 2s as of its input `y`, where made
/// with them; slower than what gives them, so some wait.
struct Relaying([Option<In>; 2]);
impl DynInstance for Relaying {
    fn call(&mut self, _: usize, io: &mut Io) {
        std::thread::sleep(Duration::from_millis(5));
        let of = |(input, k): (&Option<In>, u32)| vec![k; input.map_or(0, |input| io.read::<Steps>(input).0.len())];
        let all = self.0.iter().zip(1..).flat_map(of).collect();
        io.write(Out::out, Steps(all));
    }
}

/// [`Relaying`], reading asynchronously: `x` where `always`, and `y` with `shine` where `shown`.
fn relaying(always: bool, shown: bool) -> Node {
    let f = FEATURES[0];
    let mut inputs = vec![];
    if always {
        inputs.push(steps("x"));
    }
    if shown {
        inputs.extend([steps("y").only_with(f), planted::sight::sight("view", apis().0, apis().1).reads(f.name)]);
    }
    let reads: Vec<usize> = (0..usize::from(always) + usize::from(shown)).collect();
    let new = mr_core::instance_maker(move |k| Box::new(Relaying([always.then_some(In::x), (shown && k.with(f.name)).then_some(In::y)])));
    let run = FnDecl { pure: false, ..once("relay", &reads) };
    Node { inputs, outputs: vec![steps("out")], functions: vec![run], doc: "A planted part.", ..Node::new(new) }
}

/// [`relaying`] its `x`, joined to what makes its input `glow` with `shine`.
fn relaying_glowing() -> Node {
    let f = FEATURES[0];
    let mut c = relaying(true, false);
    c.inputs.extend([words("glow").only_with(f), planted::sight::sight("view", apis().0, apis().1).reads(f.name)]);
    c.functions[0].reads.push(Read::Input { input: 1, how: Access::AtAny });
    c
}

/// A planted number, carrying no kind of information: no feature is asked of it.
struct Count(u32);

fn count(name: &'static str) -> Port {
    let upload = |v: &Value| vec![v.downcast_ref::<Count>().expect("a count").0];
    let download = |w: &[u32], _: Option<Value>, _: mr_core::PartBits| -> Value { Box::new(Count(w[0])) };
    Port::of::<Count>(name).stored(Stored::new(1, upload, download))
}

/// The first word of its input `x`, as a number.
struct Counts;
impl DynInstance for Counts {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Count(first(io, In::x)));
    }
}

fn counts() -> Node {
    let new = mr_core::instance_maker(|_| Box::new(Counts));
    Node { inputs: vec![words("x")], outputs: vec![count("out").carries(In::x)], functions: vec![once("number", &[0])], doc: "A planted part.", ..Node::new(new) }
}

/// `sums` reading as its `z` the word of `from`, as a number.
fn numbered<'s>(s: &'s Pipeline, sums: NodeInstance<'s>, from: Output<'s>) {
    let n = s.add(Planted::Counts);
    n.read(In::x, from);
    sums.read(In::z, n.out(Out::out));
}

/// The 1s and the 2s that arrived at `p` since the start, its state, then the number `z`; `c`
/// and `d` are read, so what makes them is of its part.
#[derive(Default)]
struct Summing([u32; 2]);
impl DynInstance for Summing {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.read::<Steps>(In::p).0.iter().for_each(|&k| self.0[k as usize - 1] += 1);
        io.write(Out::out, Words(vec![self.0[0], self.0[1], io.read::<Count>(In::z).0]));
    }
}

fn summing() -> Node {
    let f = FnDecl { pure: false, ..once("sum", &[0, 1, 2, 3]) };
    let inputs = vec![steps("c"), steps("d"), steps("p"), count("z")];
    Node { inputs, outputs: vec![words("out").carries(In::p).carries(In::z)], functions: vec![f], doc: "A planted part.", ..Node::new(mr_core::instance_maker(|_| Box::new(Summing::default()))) }
}

/// How many steps arrived at its input `x`, which it has with `shine`.
struct Looking(bool);
impl DynInstance for Looking {
    fn call(&mut self, _: usize, io: &mut Io) {
        let steps = if self.0 { io.read::<Steps>(In::x).0.len() } else { 0 };
        io.write(Out::out, Words(vec![steps as u32]));
    }
}

fn looking() -> Node {
    let f = FEATURES[0];
    let inputs = vec![steps("x").only_with(f), planted::sight::sight("view", apis().0, apis().1).reads(f.name)];
    let new = mr_core::instance_maker(move |k| Box::new(Looking(k.with(f.name))));
    Node { inputs, outputs: vec![words("out")], functions: vec![once("look", &[0])], doc: "A planted part.", ..Node::new(new) }
}

/// The steps of its input `x`, read in its own part.
struct Passing;
impl DynInstance for Passing {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Steps(io.read::<Steps>(In::x).0.clone()));
    }
}

fn passing() -> Node {
    let new = mr_core::instance_maker(|_| Box::new(Passing));
    Node { inputs: vec![steps("x")], outputs: vec![steps("out")], functions: vec![once("pass", &[0])], doc: "A planted part.", ..Node::new(new) }
}

/// The steps of its input `x`, then those of its input `y`.
struct Merging;
impl DynInstance for Merging {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Steps([In::x, In::y].map(|input| io.read::<Steps>(input).0.clone()).concat()));
    }
}

fn merging() -> Node {
    let new = mr_core::instance_maker(|_| Box::new(Merging));
    let inputs = vec![steps("x"), steps("y")];
    Node { inputs, outputs: vec![steps("out")], functions: vec![once("merge", &[0, 1])], doc: "A planted part.", ..Node::new(new) }
}

/// Hands on the words of its input `x`.
struct Handing;
impl DynInstance for Handing {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Words(io.read::<Words>(In::x).0.clone()));
    }
}

/// Its input `x` plus its input `last`: a history, where `last` is its own output, late.
struct Trailing;
impl DynInstance for Trailing {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Words(vec![first(io, In::x) + first(io, In::last)]));
    }
}

/// Refuses in its first run.
struct Refusing;
impl DynInstance for Refusing {
    fn call(&mut self, _: usize, _: &mut Io) {
        mr_core::refuse("planted refusal");
    }
}

/// Planted open functions giving a number, 0 where none is there.
type Opened = std::sync::Arc<dyn Fn() -> u32 + Send + Sync>;

fn opened(name: &'static str) -> Port {
    let native = || Box::new(std::sync::Arc::new(|| 0u32) as Opened) as Value;
    Port::of::<Opened>(name).empty(mr_core::Empty { native, code: &[], offers: &[] }).category(Category::new("Opened", "A planted function.").carrying(&[LOOK]))
}

/// The first word of its input `x`: its state, which its open functions give.
#[derive(Default)]
struct Storing(u32);
impl DynInstance for Storing {
    fn call(&mut self, f: usize, io: &mut Io) {
        let held = self.0;
        match f {
            0 => self.0 = first(io, In::x),
            _ => io.write::<Opened>(Out::out, std::sync::Arc::new(move || held)),
        }
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0]]
    }
    fn words_version(&self) -> u64 {
        self.0.into()
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        self.0 = words[0][0];
    }
}

fn storing() -> Node {
    let store = FnDecl { writes: vec![Write::State], ..once("store", &[0]) };
    let give = FnDecl {
        reads: vec![Read::State],
        writes: vec![Out::out.write(mr_core::Out::Callable)],
        apis: vec![apis().0],
        ..FnDecl::new("give", Domain::Open)
    };
    let new = mr_core::instance_maker(|_| Box::<Storing>::default());
    Node { inputs: vec![words("x")], outputs: vec![opened("out")], functions: vec![store, give], doc: "A planted part.", ..Node::new(new) }
}

/// Its input `x`, plus what the open functions `glow` give.
struct Asking;
impl DynInstance for Asking {
    fn call(&mut self, _: usize, io: &mut Io) {
        let glow = io.read::<Opened>(In::glow)();
        io.write(Out::out, Words(vec![first(io, In::x) + glow]));
    }
}

/// How many times `counts_stored` took a value in.
static STORED: AtomicU64 = AtomicU64::new(0);

/// How many steps its input `c` gave so far: its state, which its open functions give; each time it
/// takes them in is counted.
fn counting_stored() -> Node {
    struct Counted(u32);
    impl DynInstance for Counted {
        fn call(&mut self, f: usize, io: &mut Io) {
            let held = self.0;
            match f {
                0 => {
                    STORED.fetch_add(1, Ordering::SeqCst);
                    self.0 += io.read::<Steps>(In::c).0.len() as u32;
                }
                _ => io.write::<Opened>(Out::out, std::sync::Arc::new(move || held)),
            }
        }
    }
    let mut c = storing();
    c.functions[0].reads.push(Read::State);
    Node { inputs: vec![steps("c")], new: mr_core::instance_maker(|_| Box::new(Counted(0))), ..c }
}

/// The open functions it reads, given on in another form: 1 more. With an input `last` where
/// `late`, the larger of what they give and that: what it gave the run before, in a ring.
fn adapting(late: bool) -> Node {
    struct Adapting(bool);
    impl DynInstance for Adapting {
        fn call(&mut self, _: usize, io: &mut Io) {
            let of = io.read::<Opened>(In::of).clone();
            match self.0 {
                false => io.write::<Opened>(Out::out, std::sync::Arc::new(move || of() + 1)),
                true => io.write(Out::out, Words(vec![of().max(first(io, In::last))])),
            }
        }
    }
    let calls = Read::Input { input: 0, how: Access::Calls };
    let give = Write::Output { port: 0, how: mr_core::Out::Callable };
    let mut c = Node { doc: "A planted part.", ..Node::new(mr_core::instance_maker(move |_| Box::new(Adapting(late)))) };
    c.inputs = vec![opened("of")];
    if late {
        let mut run = once("ring", &[1]);
        run.reads.push(calls);
        c.inputs.push(words("last"));
        (c.outputs, c.functions) = (vec![words("out")], vec![run]);
    } else {
        c.outputs = vec![opened("out")];
        c.functions = vec![FnDecl { reads: vec![calls], writes: vec![give], apis: vec![apis().0], ..FnDecl::new("adapt", Domain::Open) }];
    }
    c
}

/// [`Asking`].
fn asking() -> Node {
    let glow = opened("glow");
    let mut run = once("ask", &[0]);
    run.reads.push(In::glow.read(Access::Calls));
    let new = mr_core::instance_maker(|_| Box::new(Asking));
    Node { inputs: vec![words("x"), glow], outputs: vec![words("out")], functions: vec![run], doc: "A planted part.", ..Node::new(new) }
}

/// `new` of the inputs `inputs`, the features of the first carried.
fn handing(inputs: &[&'static str], new: fn() -> Box<dyn DynInstance>) -> Node {
    let reads: Vec<usize> = (0..inputs.len()).collect();
    let inputs = inputs.iter().map(|n| words(n)).collect();
    Node { inputs, outputs: vec![words("out").carries(In::x)], functions: vec![once("hand", &reads)], doc: "A planted part.", ..Node::new(mr_core::instance_maker(move |_| new())) }
}

/// How many steps its input `c` gave so far: its state, which it declares; given as words where
/// it reads some beside, else as a number.
struct Adding {
    sum: u32,
    beside: bool,
}
impl DynInstance for Adding {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.sum += io.read::<Steps>(In::c).0.len() as u32;
        match self.beside {
            false => io.write(Out::out, Count(self.sum)),
            true => io.write(Out::out, Words(vec![self.sum])),
        }
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.sum]]
    }
}

/// The number `z` and the first word of `x`: two values given by one node, so of one part.
struct Pairing;
impl DynInstance for Pairing {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Words(vec![io.read::<Count>(In::z).0, first(io, In::x)]));
    }
}

fn pairing() -> Node {
    let inputs = vec![words("x"), count("z")];
    let new = mr_core::instance_maker(|_| Box::new(Pairing));
    Node { inputs, outputs: vec![words("out").carries(In::x)], functions: vec![once("pair", &[0, 1])], doc: "A planted part.", ..Node::new(new) }
}

/// [`Adding`], reading words `x` too where `beside`.
fn adding(beside: bool) -> Node {
    let mut run = once("add", if beside { &[0, 1] } else { &[0] });
    run.reads.push(Read::State);
    run.writes.push(Write::State);
    let (inputs, output) = match beside {
        true => (vec![steps("c"), words("x")], words("out").carries(In::x)),
        false => (vec![steps("c")], count("out")),
    };
    Node { inputs, outputs: vec![output], functions: vec![run], doc: "A planted part.", ..Node::new(mr_core::instance_maker(move |_| Box::new(Adding { sum: 0, beside }))) }
}

/// How many times `keeps` took its steps in.
static KEPT: AtomicU64 = AtomicU64::new(0);

/// How many steps its input `c` gave so far, as words: its state, which it declares; each time it
/// takes them in is counted.
fn keeping() -> Node {
    struct Keeping(u32);
    impl DynInstance for Keeping {
        fn call(&mut self, _: usize, io: &mut Io) {
            KEPT.fetch_add(1, Ordering::SeqCst);
            self.0 += io.read::<Steps>(In::c).0.len() as u32;
            io.write(Out::out, Words(vec![self.0]));
        }
        fn words(&self) -> Vec<Vec<u32>> {
            vec![vec![self.0]]
        }
    }
    let mut run = once("keep", &[0]);
    run.reads.push(Read::State);
    run.writes.push(Write::State);
    Node { inputs: vec![steps("c")], outputs: vec![words("out")], functions: vec![run], doc: "A planted part.", ..Node::new(mr_core::instance_maker(|_| Box::new(Keeping(0)))) }
}

/// Per number `tag` of a planted tally, its calls so far.
static CALLS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

/// Hands on what it reads, each call counted under its knob `tag`.
fn tallying() -> Node {
    struct Tallying(usize);
    impl DynInstance for Tallying {
        fn call(&mut self, _: usize, io: &mut Io) {
            CALLS[self.0].fetch_add(1, Ordering::SeqCst);
            io.write(Out::out, Words(io.read::<Words>(In::x).0.clone()));
        }
    }
    let x = words("x");
    let knobs = vec![mr_core::KnobDecl { name: "tag", doc: "which count", ..mr_core::KnobDecl::NONE }];
    let new = mr_core::instance_maker(|k| Box::new(Tallying(k.get("tag") as usize)));
    Node { inputs: vec![x], outputs: vec![words("out").carries(In::x)], knobs, functions: vec![once("tally", &[0])], doc: "A planted part.", ..Node::new(new) }
}

/// A planted view of one Rust type whatever features it requests, no form of it saying which.
struct Glance(u32);

fn glance(_: mr_core::PartBits) -> Port {
    let upload = |v: &Value| vec![v.downcast_ref::<Glance>().expect("a glance").0];
    let download = |w: &[u32], _: Option<Value>, _: mr_core::PartBits| -> Value { Box::new(Glance(w.first().copied().unwrap_or(0))) };
    let parts = Parts { parts: planted::sight::SIGHT_PARTS, variant: mr_core::variant(glance), stated: &["shine", "gleam", "glint"], members: false, input_knobs: &[] };
    Port::of::<Glance>("view").stored(Stored::new(1, upload, download)).parts(parts)
}

/// A planted value of one Rust type whatever it holds, `held` saying it: words, and the part
/// `more` given on demand.
struct Bag {
    held: mr_core::PartBits,
    words: Vec<u32>,
}

fn bag_holding(held: mr_core::PartBits) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Bag>().expect("a bag").words.clone();
    let download = |w: &[u32], _: Option<Value>, held: mr_core::PartBits| -> Value { Box::new(Bag { held, words: w.to_vec() }) };
    let parts = &[TypePart { name: "more", doc: "planted", needs: &[] }];
    let parts = Parts { parts, variant: mr_core::variant(bag_holding), stated: &[], members: false, input_knobs: &[] };
    Port::of::<Bag>("bag").stored(Stored { held, ..Stored::new(1, upload, download) }).parts(parts)
}

fn bag(name: &'static str) -> Port {
    Port { name, ..bag_holding(0) }
}

/// Gives a bag of one word, holding what is asked of it.
struct Bagging(bool);
impl DynInstance for Bagging {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Bag { held: mr_core::PartBits::from(self.0), words: vec![1] });
    }
}

/// A bag of how often it ran, its state, which it declares; its object takes no words.
struct BaggingCounted(bool, u32);
impl DynInstance for BaggingCounted {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.1 += 1;
        io.write(Out::out, Bag { held: mr_core::PartBits::from(self.0), words: vec![1; self.1 as usize] });
    }
}

fn bagging_counted() -> Node {
    let new = mr_core::instance_maker(|k| Box::new(BaggingCounted(k.gives(Out::out, "more"), 0)));
    let run = FnDecl { reads: vec![Read::State], pure: false, ..once("bag", &[]) };
    let run = FnDecl { writes: [run.writes.clone(), vec![Write::State]].concat(), ..run };
    Node { functions: vec![run], ..Node { new, ..bagging() } }
}

fn bagging() -> Node {
    let new = mr_core::instance_maker(|k| Box::new(Bagging(k.gives(Out::out, "more"))));
    Node { outputs: vec![bag("out").gives("more")], functions: vec![once("bag", &[])], doc: "A planted part.", ..Node::new(new) }
}

/// Whether its bag holds anything, how many words, and whether it was made with `shine`, which it reads the
/// part `more` with: a feature bringing no input.
struct Peeking(bool);
impl DynInstance for Peeking {
    fn call(&mut self, _: usize, io: &mut Io) {
        let bag = io.read::<Bag>(In::x);
        let seen = vec![u32::from(bag.held != 0), bag.words.len() as u32, u32::from(self.0)];
        io.write(Out::out, Words(seen));
    }
}

fn peeking() -> Node {
    let f = FEATURES[0];
    let new = mr_core::instance_maker(move |k| Box::new(Peeking(k.with(f.name))));
    let inputs = vec![bag("x").reads_with("more", f), Port { name: "view", ..glance(0) }.reads(f.name)];
    Node { inputs, outputs: vec![words("out")], functions: vec![once("peek", &[0])], doc: "A planted part.", ..Node::new(new) }
}

const FEW: [u32; 2] = [4, 3];

/// Over the image 1 where made with `shine`, else 0, by a feature bringing no input.
fn flagging() -> Node {
    const CODE: &str = "$with shine\nmr_testing::planted::asked::{Asked::<1>::asked}\n$else\nmr_testing::planted::asked::{Asked::<0>::asked}\n$end\n";
    let f = FEATURES[0];
    let new = mr_core::instance_maker(move |k| Box::new(planted::asked::Asker(u32::from(k.with(f.name)))));
    let inputs = vec![planted::list("size", apis()), bag("x").reads_with("more", f), Port { name: "view", ..glance(0) }.reads(f.name)];
    let run = FnDecl { apis: vec![apis().0], ..planted::over_rows("asked", vec![], Out::out, apis()) };
    let (outputs, code) = (vec![planted::list("out", apis())], vec![(apis().0, CODE)]);
    Node { inputs, outputs, functions: vec![run], code, doc: "A planted part.", ..Node::new(new) }
}

/// Over the image its input `x` plus 5.
fn five_more() -> Node {
    let inputs = ["size", "unread", "x"].map(|n| planted::list(n, apis())).to_vec();
    let run = FnDecl { apis: vec![apis().0], ..planted::over_rows("plain", vec![In::x.read(Access::AtOwn)], Out::out, apis()) };
    let (outputs, code) = (vec![planted::list("out", apis())], vec![(apis().0, planted::asked::PLAIN)]);
    let new = mr_core::instance_maker(|_| Box::new(planted::asked::Plain));
    Node { inputs, outputs, functions: vec![run], code, doc: "A planted part.", ..Node::new(new) }
}

fn planted_library() -> Library {
    let mut lib = mr_parts::library();
    let counting = || {
        let f = FnDecl { pure: false, ..once("count", &[]) };
        Node { outputs: vec![words("out")], functions: vec![f], doc: "A planted part.", ..Node::new(mr_core::instance_maker(|_| Box::new(Counting::default()))) }
    };
    let shines_later = || {
        let mut c = glowing(FEATURES[0]);
        c.inputs[0] = words("x");
        c
    };
    lib.nodes_mut().extend([
        (Planted::Size.name(), mr_core::node_maker(|| planted::size(&FEW, apis()))),
        (Planted::Bagging.name(), mr_core::node_maker(bagging)),
        ("bagging_counted", mr_core::node_maker(bagging_counted)),
        (Planted::Peeks.name(), mr_core::node_maker(peeking)),
        (Planted::Flags.name(), mr_core::node_maker(flagging)),
        (Planted::FiveMore.name(), mr_core::node_maker(five_more)),
        (Planted::Counting.name(), mr_core::node_maker(counting)),
        (Planted::Tallies.name(), mr_core::node_maker(tallying)),
        (Planted::TalliesLater.name(), mr_core::node_maker(tallying)),
        (Planted::ShinesLater.name(), mr_core::node_maker(shines_later)),
        (Planted::Stepping.name(), mr_core::node_maker(stepping)),
        (Planted::StepsLater.name(), mr_core::node_maker(steps_later)),
        (Planted::Striding.name(), mr_core::node_maker(striding)),
        (Planted::Relays.name(), mr_core::node_maker(|| relaying(true, false))),
        ("relays_on", mr_core::node_maker(|| Node { outputs: vec![steps("out").carries(In::x)], ..relaying(true, false) })),
        (Planted::RelaysMore.name(), mr_core::node_maker(|| relaying(true, true))),
        (Planted::RelaysShown.name(), mr_core::node_maker(|| relaying(false, true))),
        (Planted::Sums.name(), mr_core::node_maker(summing)),
        ("keeps", mr_core::node_maker(keeping)),
        (Planted::Counts.name(), mr_core::node_maker(counts)),
        (Planted::Passes.name(), mr_core::node_maker(passing)),
        ("merges", mr_core::node_maker(merging)),
        (Planted::RelaysGlowing.name(), mr_core::node_maker(relaying_glowing)),
        (Planted::Looks.name(), mr_core::node_maker(looking)),
        ("hands", mr_core::node_maker(|| handing(&["x"], || Box::new(Handing)))),
        (Planted::Trails.name(), mr_core::node_maker(|| handing(&["x", "last"], || Box::new(Trailing)))),
        ("trails_later", mr_core::node_maker(|| handing(&["x", "last"], || Box::new(Trailing)))),
        ("adds_later", mr_core::node_maker(|| adding(true))),
        (Planted::AddsBy.name(), mr_core::node_maker(|| Node {
            knobs: vec![mr_core::KnobDecl { name: "by", default: Some(0.0), doc: "read by nothing", ..mr_core::KnobDecl::NONE }],
            ..adding(true)
        })),
        ("refuses", mr_core::node_maker(|| handing(&["x"], || Box::new(Refusing)))),
        ("pairs", mr_core::node_maker(pairing)),
        ("adds", mr_core::node_maker(|| adding(false))),
        ("adds_beside", mr_core::node_maker(|| adding(true))),
        (Planted::Stores.name(), mr_core::node_maker(storing)),
        (Planted::CountsStored.name(), mr_core::node_maker(counting_stored)),
        ("adapts", mr_core::node_maker(|| adapting(false))),
        (Planted::Rings.name(), mr_core::node_maker(|| adapting(true))),
        (Planted::AsksBeside.name(), mr_core::node_maker(asking)),
        (Planted::AsksLater.name(), mr_core::node_maker(asking)),
        (Planted::HandsLater.name(), mr_core::node_maker(|| Node { inputs: vec![words("x")], ..handing(&["x"], || Box::new(Handing)) })),
        (Planted::One.name(), mr_core::node_maker(|| constant(1))),
        (Planted::Ten.name(), mr_core::node_maker(|| constant(10))),
        (Planted::Hundred.name(), mr_core::node_maker(|| constant(100))),
        (Planted::Thousand.name(), mr_core::node_maker(|| constant(1000))),
        (Planted::Shines.name(), mr_core::node_maker(|| glowing(FEATURES[0]))),
        (Planted::Gleams.name(), mr_core::node_maker(|| glowing(FEATURES[1]))),
        (Planted::Glints.name(), mr_core::node_maker(|| glowing(FEATURES[2]))),
    ]);
    lib
}

/// `one`, then a node per feature of `features` adding its constant where its feature is on
/// (`on`), the view requesting them and stating `set` switchable.
fn planted_pipeline(features: usize, on: &[bool], set: &[&str]) -> BuiltPipeline {
    built(|s| {
        let mut v = s.input("Vec<Sight<0>>").named("v");
        for (f, &o) in FEATURES.iter().zip(on) {
            v = v.field(f.name, i32::from(o));
        }
        for f in set {
            v = v.field(&format!("switchable.{f}"), 1);
        }
        let mut x = s.add(Planted::One).named("one").out(Out::out);
        let parts = [(Planted::Shines, Planted::Ten), (Planted::Gleams, Planted::Hundred), (Planted::Glints, Planted::Thousand)];
        for (node, glow) in &parts[..features] {
            let n = s.add(*node).named(node.name());
            n.read(In::x, x);
            n.read(In::glow, s.add(*glow).named(glow.name()).out(Out::out));
            n.read(In::view, v);
            x = n.out(Out::out);
        }
        s.output(x).named("out");
    })
}

fn value(p: &mut CompiledPipeline) -> u32 {
    p.next_values().unwrap()[0].words[0]
}

/// What the pipeline of combination `on` compiled alone gives.
fn alone(lib: &Library, on: &[bool]) -> u32 {
    value(&mut compiled(&planted_pipeline(3, on, &[]), lib).unwrap())
}

#[test]
fn three_features_compile_one_plus_three_pipelines_and_switch_at_once() {
    let lib = planted_library();
    let set = ["shine", "gleam", "glint"];
    let mut p = compiled(&planted_pipeline(3, &[true, false, false], &set), &lib).unwrap();
    p.finish_preparing().unwrap();
    let s = p.switching().unwrap();
    assert_eq!(s.set.iter().map(|m| m.feature.as_str()).collect::<Vec<_>>(), set);
    let mut prepared = s.prepared.clone();
    prepared.sort();
    assert_eq!(prepared, vec![vec![false, false, false], vec![true, false, true], vec![true, true, false]]);
    assert_eq!(s.compiled, 1 + 3, "1 + k, not 2^k");
    assert_eq!(value(&mut p), 11);
    assert_eq!(alone(&lib, &[true, false, false]), 11);
    // One switch away: at once.
    p.set_knob("v", "gleam", 1.0).unwrap();
    let s = p.switching().unwrap();
    assert_eq!((s.present, s.waiting), (vec![true, true, false], None));
    assert_eq!(value(&mut p), alone(&lib, &[true, true, false]));
    p.finish_preparing().unwrap();
    // Its three neighbours compiled, the one left among them (its pipeline taken over); the two
    // no longer near are kept, within the cap.
    let s = p.switching().unwrap();
    assert_eq!(s.compiled, 4 + 3, "{:?}", s.prepared);
    assert!(s.prepared.len() <= 3 + Options::default().kept_paths as usize, "{:?}", s.prepared);
    // Two at once: the second leads to a neighbour of the first, which may not be ready yet.
    p.set_knob("v", "shine", 0.0).unwrap();
    p.set_knob("v", "glint", 1.0).unwrap();
    let target = vec![false, true, true];
    match p.switching().unwrap().waiting {
        Some(w) => {
            assert_eq!(w, target);
            // The present one runs until it is ready.
            let present = p.switching().unwrap().present;
            assert_ne!(present, target);
            assert_eq!(value(&mut p), alone(&lib, &present));
        }
        None => assert_eq!(p.switching().unwrap().present, target),
    }
    p.finish_preparing().unwrap();
    let s = p.switching().unwrap();
    assert_eq!((s.present, s.waiting, s.refused), (target.clone(), None, vec![]));
    assert_eq!(value(&mut p), alone(&lib, &target));
    assert_eq!(value(&mut p), 1101);
}

/// `g` compiled, every combination a switch away ready.
fn all_ready(g: &BuiltPipeline, lib: &Library, options: Options) -> CompiledPipeline {
    let mut p = CompiledPipeline::compile_with(g, lib, options).unwrap_or_else(|e| panic!("{e:?}"));
    p.finish_preparing().unwrap();
    p
}

/// An input node only a combination two switches away reads is one of the set's all the same: its
/// value set before is kept, and given once both features are on.
#[test]
fn an_input_of_any_combination_is_set_before_it_is_switched_to() {
    let lib = planted_library();
    // `k` lights `inner` with `gleam`, which lights `shines` with `shine`.
    let mut g = planted_pipeline(2, &[false, false], &["shine", "gleam"]);
    g.inputs.push(mr_testing::input_instance("k", "Words", &[]));
    g.instances.push(mr_testing::instance_of("inner", "gleams"));
    mr_testing::edge_mut(&mut g, "ten.out", "shines.glow").from = mr_testing::end("inner.out");
    g.edges.extend([("ten.out", "inner.x"), ("k", "inner.glow"), ("v", "inner.view")].map(|(a, b)| mr_testing::link(a, b)));
    let mut p = all_ready(&g, &lib, options());
    assert_eq!(value(&mut p), 1);
    p.set_input("k", &mr_core::InputElement::of("Words", &[]), vec![5]).unwrap();
    for (feature, want) in [("shine", 11), ("gleam", 116)] {
        p.set_knob("v", feature, 1.0).unwrap();
        p.finish_preparing().unwrap();
        assert_eq!(value(&mut p), want, "{feature} on");
    }
    assert!(p.set_input("nothing", &mr_core::InputElement::of("Words", &[]), vec![5]).is_err());
}

/// The library with one more native API, reaching two devices of its own, `first` and `second`, and
/// a constant in it.
fn on_other_devices() -> Library {
    struct Calls;
    impl mr_core::Backend for Calls {
        fn call(&self, instance: &mut dyn DynInstance, f: usize, io: &mut Io) {
            instance.call(f, io);
        }
    }
    let api = mr_core::ApiDecl {
        facts: mr_core::ApiFacts { native: true, shader: false, fuses: false, ties: &[], repeats: &[], band: u32::MAX },
        reaches: || ["first", "second"].map(|device| mr_core::Reach { device, host: false }).into(),
        open: mr_core::opener(|_| Ok(Box::new(Calls))),
        cache: mr_core::Cache::None("a test's"),
        forms: &[],
        combines: &[],
        misfit: None,
    };
    let mut lib = planted_library();
    lib.apis_mut().push(("beside", api));
    let there = || {
        let mut c = constant(10);
        c.functions[0].apis = vec!["beside"];
        c
    };
    lib.nodes_mut().push(("ten_beside", mr_core::node_maker(there)));
    lib
}

/// A node only a feature leads to is not there while it is off, and what is set at it then is kept
/// for when a switch brings it, by the rules it has there: a knob it has not is refused.
#[test]
fn a_knob_of_a_node_switched_away_is_set_before_it_is_switched_to() {
    let mut lib = planted_library();
    struct Stated(u32);
    impl DynInstance for Stated {
        fn call(&mut self, _: usize, io: &mut Io) {
            io.write(Out::out, Words(vec![self.0]));
        }
    }
    let states = || Node {
        knobs: vec![mr_core::KnobDecl { name: "n", default: Some(10.0), doc: "what it gives", ..mr_core::KnobDecl::NONE }],
        new: mr_core::instance_maker(|k| Box::new(Stated(k.get("n") as u32))),
        ..constant(0)
    };
    lib.nodes_mut().push(("states", mr_core::node_maker(states)));
    let mut g = planted_pipeline(1, &[false], &["shine"]);
    mr_testing::instance_mut(&mut g, "ten").node = "states".into();
    let mut p = all_ready(&g, &lib, options());
    assert!(!p.calls().iter().any(|c| c.starts_with("ten.")), "{:?}", p.calls());
    assert_eq!(value(&mut p), 1);
    p.set_knob("ten", "n", 30.0).unwrap();
    assert_eq!(p.knob_value("ten", "n", "30"), Ok(30.0));
    p.start_over("ten").unwrap();
    assert!(p.set_knob("ten", "none", 1.0).unwrap_err().contains("no knob `none`"));
    assert!(p.set_knob("nothing", "n", 1.0).unwrap_err().contains("no node instance `nothing`"));
    p.finish_preparing().unwrap();
    for (on, want) in [(1.0, 31), (0.0, 1), (1.0, 31)] {
        p.set_knob("v", "shine", on).unwrap();
        p.finish_preparing().unwrap();
        assert_eq!(value(&mut p), want, "shine {on}");
    }
}

/// Whatever devices the nodes a feature brings run on, a combination compiled before another was
/// switched to is switched to from it: the pipelines of a set run on the same devices.
#[test]
fn a_combination_kept_from_before_another_device_was_opened_is_switched_to() {
    let lib = on_other_devices();
    let mut g = planted_pipeline(2, &[false, false], &["shine", "gleam"]);
    for (instance, device) in [("ten", "first"), ("hundred", "second")] {
        g.topology.units.push(mr_core::UnitSpec::on(device, &[device]));
        let n = mr_testing::instance_mut(&mut g, instance);
        (n.node, n.unit) = ("ten_beside".into(), Some(device.into()));
    }
    let mut p = all_ready(&g, &lib, options());
    for (feature, on, want) in [("shine", 1.0, 11), ("gleam", 1.0, 21), ("shine", 0.0, 11), ("gleam", 0.0, 1)] {
        p.set_knob("v", feature, on).unwrap_or_else(|e| panic!("{feature} {on}: {e}"));
        assert_eq!(p.switching().unwrap().waiting, None);
        assert_eq!(value(&mut p), want, "{feature} {on}");
        p.finish_preparing().unwrap();
    }
}

/// A switch computes the outputs asked for as it is made, whatever was asked for as the
/// combination was first compiled: fewer than then, and more.
#[test]
fn a_switch_computes_the_outputs_asked_for_now() {
    let lib = planted_library();
    let mut g = planted_pipeline(2, &[false, false], &["shine", "gleam"]);
    mr_testing::show(&mut g, "bare", "one.out");
    let mut p = all_ready(&g, &lib, Options { narrow_after: 0, ..options() });
    let mut lit = 0.0;
    for asked in [Some(&["out"][..]), None] {
        p.want_outputs(asked).unwrap();
        p.finish_builds();
        p.next_values().unwrap();
        let computes = asked.map(|a| a.iter().map(|n| n.to_string()).collect::<Vec<_>>());
        assert_eq!(p.asking().computes, computes, "as asked");
        p.finish_preparing().unwrap();
        lit = 1.0 - lit;
        p.set_knob("v", "shine", lit).unwrap();
        assert_eq!((p.switching().unwrap().waiting, p.asking().computes), (None, computes), "switched, {asked:?} asked");
        assert_eq!(p.next_values().unwrap().len(), asked.map_or(2, <[_]>::len));
        // A knob of a node compiles the neighbours again, for the same outputs.
        p.finish_preparing().unwrap();
    }
}

/// A switch waiting for its combination is made as an edge is observed, not lost: the pipeline that
/// observes is of the combination headed for.
#[test]
fn an_edge_observed_while_a_switch_waits_keeps_the_switch() {
    let mut lib = planted_library();
    let hold = held_back(&mut lib, "glints");
    let mut p = compiled(&planted_pipeline(3, &[true, false, false], &["shine", "gleam", "glint"]), &lib).unwrap();
    p.finish_preparing().unwrap();
    hold(true);
    p.set_knob("v", "shine", 0.0).unwrap();
    p.set_knob("v", "glint", 1.0).unwrap();
    let target = vec![false, false, true];
    let waiting = p.switching().unwrap().waiting;
    let observed = p.observe(0, Some("seen"));
    let present = p.switching().unwrap().present;
    hold(false);
    assert_eq!((waiting, observed), (Some(target.clone()), Ok(())));
    assert_eq!(present, target);
    p.finish_preparing().unwrap();
    assert_eq!(p.switching().unwrap().present, target);
    assert_eq!(value(&mut p), alone(&lib, &target));
}

/// What is made, however far back, of something a switch makes otherwise starts over: a history
/// past a node handing on begins anew, over its own late edge and over one from what the switch
/// changes itself.
#[test]
fn a_switch_resets_what_is_made_otherwise() {
    let lib = planted_library();
    for (last, off, on) in [("trails", [1, 2, 3], [11, 22]), ("shines", [1, 2, 2], [11, 22])] {
        let mut g = planted_pipeline(1, &[false], &["shine"]);
        g.instances.extend([mr_testing::instance_of("hands", "hands"), mr_testing::instance_of("trails", "trails")]);
        let mut late = mr_testing::link(&format!("{last}.out"), "trails.last");
        late.timing = Timing::Late;
        g.edges.extend([mr_testing::link("shines.out", "hands.x"), mr_testing::link("hands.out", "trails.x"), late]);
        g.outputs[0].1 = mr_testing::end("trails.out");
        let mut p = compiled(&g, &lib).unwrap();
        for (shine, want) in [(0.0, &off[..]), (1.0, &on), (0.0, &off)] {
            p.finish_preparing().unwrap();
            p.set_knob("v", "shine", shine).unwrap();
            assert_eq!(p.switching().unwrap().waiting, None);
            let got: Vec<u32> = want.iter().map(|_| value(&mut p)).collect();
            assert_eq!(got, want, "`last` from {last}, shine {shine}");
        }
    }
}

/// [`planted_pipeline`] of `shine`, off, with `instances` (id, node) and `edges` (from, to, how:
/// `~` asynchronous, `<` late, else neither) behind it, showing `out`.
fn behind_shine(instances: &[(&str, &str)], edges: &[(&str, &str, char)], out: &str) -> BuiltPipeline {
    let mut g = planted_pipeline(1, &[false], &["shine"]);
    g.instances.extend(instances.iter().map(|(id, c)| mr_testing::instance_of(id, c)));
    g.edges.extend(edges.iter().map(|&(from, to, how)| {
        let mut e = mr_testing::link(from, to);
        e.timing = match how {
            '<' => Timing::Late,
            '~' => Timing::Asynchronous { knobs: vec![("waiting".into(), 3.0)] },
            _ => Timing::default(),
        };
        e
    }));
    g.outputs[0].1 = mr_testing::end(out);
    g
}

/// `g` compiled, its sections kept apart and run in turns, every combination a switch away ready.
fn in_turns(g: &BuiltPipeline, lib: &Library) -> CompiledPipeline {
    all_ready(g, lib, Options { deterministic: true, merge: Merge::Off, ..options() })
}

/// The first word of the first output of a run; 0 where none came.
fn first_word(p: &mut CompiledPipeline) -> u32 {
    p.next_values().unwrap()[0].words.first().copied().unwrap_or(0)
}

/// The outputs of 12 runs after `shine` is switched to `on`, runs giving what the one before
/// gave left out.
fn switched_to(p: &mut CompiledPipeline, on: f64) -> Vec<u32> {
    p.finish_preparing().unwrap();
    p.set_knob("v", "shine", on).unwrap();
    assert_eq!(p.switching().unwrap().waiting, None);
    let mut given: Vec<u32> = (0..12).map(|_| first_word(p)).collect();
    given.dedup();
    given
}

/// A switch looks the same however the pipeline is cut into sections: a history in a later one,
/// past any number of them, starts over with the first value made otherwise, and what was made
/// before and waited goes to the history before.
#[test]
fn a_switch_resets_a_history_in_a_later_section() {
    let lib = planted_library();
    for (first, second) in [(' ', ' '), ('~', ' '), (' ', '~'), ('~', '~')] {
        let edges = [("shines.out", "hands.x", first), ("hands.out", "trails.x", second), ("trails.out", "trails.last", '<')];
        let g = behind_shine(&[("hands", "hands_later"), ("trails", "trails_later")], &edges, "trails.out");
        let mut p = in_turns(&g, &lib);
        let cut = format!("cut {first:?} {second:?}");
        let mut last = switched_to(&mut p, 0.0).pop().unwrap();
        for (on, each) in [(1.0, 11), (0.0, 1), (1.0, 11)] {
            let was = if each == 11 { 1 } else { 11 };
            let got = switched_to(&mut p, on);
            let new = got.iter().enumerate().position(|(k, &v)| v == each && got.get(k + 1) == Some(&(2 * each))).unwrap_or_else(|| panic!("{cut}: never started over: {got:?}"));
            assert!(new <= 8, "{cut}: {got:?}");
            let mut before = got[..new].iter().copied().filter(|&v| v != last).zip(1..);
            assert!(before.all(|(v, k)| v == last + k * was), "{cut}: from {last}: {got:?}");
            assert!(got[new..].iter().copied().eq((1..).map(|k| k * each).take(got.len() - new)), "{cut}: {got:?}");
            if (first, second) == (' ', ' ') {
                assert_eq!(new, 0, "{cut}: {got:?}");
            }
            last = *got.last().unwrap();
        }
    }
}

/// Where the switch makes a node of the later section otherwise too, the history there starts over
/// with it, and is given nothing made before: neither what waited on the edge nor what the section
/// before still finishes.
#[test]
fn a_history_started_over_takes_nothing_that_waited() {
    let lib = planted_library();
    let g = behind_shine(
        &[("again", "shines_later"), ("more", "ten"), ("trails", "trails")],
        &[("shines.out", "again.x", '~'), ("more.out", "again.glow", ' '), ("v", "again.view", ' '), ("again.out", "trails.x", ' '), ("trails.out", "trails.last", '<')],
        "trails.out",
    );
    let mut p = in_turns(&g, &lib);
    for _ in 0..2 {
        switched_to(&mut p, 0.0);
        let on = switched_to(&mut p, 1.0);
        let new = on.windows(2).position(|w| w == [21, 42]).unwrap_or_else(|| panic!("never started over: {on:?}"));
        assert!(on[..new].iter().zip(1..).all(|(&v, k)| v == 10 * k), "something that waited was taken: {on:?}");
        assert!(on[new..].iter().zip(1..).all(|(&v, k)| v == 21 * k), "{on:?}");
    }
}

/// A history whose output is not asked for as the switch is made, its section running nothing then,
/// starts over all the same once it is asked for again: with the first value made otherwise. Until
/// that reaches it the old history stands, and goes on with what still waits of before (a value an
/// edge), all of it dropped then. A switch made and unmade meanwhile starts it over, and with none
/// made it goes on.
#[test]
fn a_switch_resets_a_history_not_asked_for_meanwhile() {
    let lib = planted_library();
    let trails = [("trails.out", "trails.last", '<'), ("shines.out", "beside.x", '~')];
    let one = (vec![], vec![("shines.out", "trails.x", '~')]);
    let two = (vec![("hands", "hands_later")], vec![("shines.out", "hands.x", '~'), ("hands.out", "trails.x", '~')]);
    let own = (
        vec![("again", "shines_later"), ("more", "ten")],
        vec![("shines.out", "again.x", '~'), ("more.out", "again.glow", ' '), ("v", "again.view", ' '), ("again.out", "trails.x", ' ')],
    );
    // `waits`: how many values made before may still reach the old history, dropped with it.
    for (name, (instances, edges), waits, lit) in [("one section on", one, 1, 11), ("two sections on", two, 2, 11), ("switched itself", own, 1, 21)] {
        let instances = [instances, vec![("trails", "trails_later"), ("beside", "hands_later")]].concat();
        let mut g = behind_shine(&instances, &[&edges[..], &trails[..]].concat(), "trails.out");
        g.outputs.push(("beside".into(), mr_testing::end("beside.out")));
        let history = g.outputs[0].0.clone();
        for (first, switches) in [(true, &[][..]), (true, &[1.0]), (true, &[1.0, 0.0]), (false, &[]), (false, &[1.0]), (false, &[1.0, 0.0])] {
            let mut g = g.clone();
            if !first {
                g.outputs.reverse();
            }
            let case = format!("{name}, {} output, {switches:?}", if first { "first" } else { "second" });
            let mut p = all_ready(&g, &lib, Options { deterministic: true, merge: Merge::Off, narrow_after: 0, ..options() });
            let run = |p: &mut CompiledPipeline, of: &str| p.next_values().unwrap().iter().find(|o| o.name == of).unwrap().words.first().copied().unwrap_or(0);
            let last = (0..13).map(|_| run(&mut p, &history)).last().unwrap();
            assert!(last >= 3, "{case}: {last}");
            p.want_outputs(Some(&["beside"])).unwrap();
            (0..6).for_each(|_| _ = run(&mut p, "beside"));
            for &on in switches {
                p.finish_preparing().unwrap();
                p.set_knob("v", "shine", on).unwrap();
                assert_eq!(p.switching().unwrap().waiting, None, "{case}");
                let seen = (0..6).map(|_| run(&mut p, "beside")).last().unwrap();
                assert_eq!(seen, if on == 1.0 { 11 } else { 1 }, "{case}: what is asked for follows the switch");
            }
            p.want_outputs(None).unwrap();
            let mut got: Vec<u32> = (0..16).map(|_| run(&mut p, &history)).collect();
            got.dedup();
            assert!(got.len() >= 8, "{case}: from {last}: {got:?}");
            let goes_on = |of: &[u32], from: u32, each: u32| of.iter().zip(1..).all(|(&v, k)| v == from + k * each);
            let Some(&on) = switches.last() else {
                assert!(goes_on(&got, last, 1), "{case}: from {last}: {got:?}");
                continue;
            };
            let each = if on == 1.0 { lit } else { 1 };
            let new = (0..=got.len() - 8).find(|&n| goes_on(&got[n..], 0, each) && got[..n].iter().all(|v| (last..=last + waits).contains(v)));
            assert!(new.is_some(), "{case}: from {last}: {got:?}");
        }
    }
}

/// What a switch makes otherwise reaching a history by two ways of other lengths, or a cycle of
/// sections from inside it or from outside, leaves nothing made before in it, and it goes on.
#[test]
fn a_switch_leaves_nothing_of_before_past_two_ways_or_a_cycle() {
    let lib = planted_library();
    let ways = behind_shine(
        &[("hands", "hands_later"), ("joins", "trails_later"), ("trails", "trails_later")],
        &[("shines.out", "hands.x", '~'), ("shines.out", "joins.x", '~'), ("hands.out", "joins.last", '~'), ("joins.out", "trails.x", '~'), ("trails.out", "trails.last", '<')],
        "trails.out",
    );
    let inside = behind_shine(
        &[("joins", "trails_later"), ("hands", "hands_later")],
        &[("shines.out", "joins.x", ' '), ("hands.out", "joins.last", '~'), ("joins.out", "hands.x", '~')],
        "joins.out",
    );
    let outside = behind_shine(
        &[("joins", "trails_later"), ("hands", "hands_later"), ("shows", "hands_later")],
        &[("shines.out", "joins.x", '~'), ("hands.out", "joins.last", '~'), ("joins.out", "hands.x", '~'), ("hands.out", "shows.x", '~')],
        "shows.out",
    );
    for (name, g) in [("two ways", ways), ("a cycle, inside", inside), ("a cycle, outside", outside)] {
        let mut p = in_turns(&g, &lib);
        for _ in 0..2 {
            let off = switched_to(&mut p, 0.0);
            assert!(off.iter().any(|v| v % 11 != 0), "{name}: {off:?}");
            let on = switched_to(&mut p, 1.0);
            let clean = on.iter().rposition(|v| v % 11 != 0).map_or(0, |k| k + 1);
            assert!(on.len() >= clean + 3, "{name}: something of before is left, or it stands still: {on:?}");
        }
    }
}

/// [`in_turns`], run until every section gave: what was made without some of it started over then,
/// and what the test gives after is taken once.
fn begun(g: &BuiltPipeline, lib: &Library) -> CompiledPipeline {
    let mut p = in_turns(g, lib);
    (0..6).for_each(|_| _ = p.next_values().unwrap_or_else(|f| panic!("{f}")));
    p.restarted();
    p
}

/// State a section fills with changes is lost as it starts over: the input node filling it, behind
/// another section that hands them on, is named as the value arrives, and given whole fills it
/// again. State made of nothing the switch changed goes on, and nothing is named twice.
#[test]
fn an_input_behind_another_section_fills_what_a_switch_started_over_there() {
    let lib = planted_library();
    let mut g = behind_shine(
        &[("p", "relays_glowing"), ("adds", "adds_later"), ("q", "relays"), ("stays", "adds_later"), ("both", "trails")],
        &[
            ("k", "p.x", ' '), ("ten.out", "p.glow", ' '), ("v", "p.view", ' '), ("p.out", "adds.c", '~'), ("shines.out", "adds.x", '~'),
            ("k", "q.x", ' '), ("q.out", "stays.c", '~'), ("one.out", "stays.x", '~'), ("adds.out", "both.x", ' '), ("stays.out", "both.last", ' '),
        ],
        "adds.out",
    );
    g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
    g.outputs.push(("stays".into(), mr_testing::end("stays.out")));
    g.outputs.push(("both".into(), mr_testing::end("both.out")));
    let element = mr_core::InputElement::of("Steps", &[]);
    let mut p = begun(&g, &lib);
    let run = |p: &mut CompiledPipeline| {
        let out = p.next_values().unwrap();
        ["out", "stays"].map(|n| out.iter().find(|o| o.name == n).unwrap().words[0])
    };
    p.set_input("k", &element, vec![1; 3]).unwrap();
    let before = (0..6).map(|_| run(&mut p)).last().unwrap();
    assert_eq!(before, [3, 3]);
    assert_eq!(p.restarted(), Vec::<String>::new());
    p.set_knob("v", "shine", 1.0).unwrap();
    assert_eq!(p.switching().unwrap().waiting, None);
    let (mut named, mut last) = (vec![], [0; 2]);
    for _ in 0..8 {
        last = run(&mut p);
        named.extend(p.restarted());
    }
    assert_eq!((named, last), (vec!["k".to_string()], [0, 3]));
    p.set_input("k", &element, vec![1; 3]).unwrap();
    let after = (0..6).map(|_| run(&mut p)).last().unwrap();
    assert_eq!(after[0], 3);
}

/// State begun again at the caller's word, by a knob or as such, names the input filling it over
/// asynchronous edges too, read as it is or through a node handing it on, wherever the state is:
/// in the caller's section, also where a producer reads what it gives, or in a producer. Given
/// whole it is full again.
#[test]
fn state_begun_again_names_the_input_filling_it_over_an_asynchronous_edge() {
    let lib = planted_library();
    let element = mr_core::InputElement::of("Steps", &[]);
    for through in [false, true] {
        for shown in ["stays.out", "both.out", "after.out"] {
            let mut edges = vec![("k", "q.x", ' '), (if through { "q.out" } else { "k" }, "stays.c", '~'), ("one.out", "stays.x", '~')];
            edges.push(("stays.out", "after.x", '~'));
            edges.extend([("stays.out", "both.x", ' '), ("after.out", "both.last", ' ')]);
            let mut g = behind_shine(&[("q", "relays"), ("stays", "adds_by"), ("after", "hands_later"), ("both", "trails")], &edges, shown);
            g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
            for by_knob in [true, false] {
                let at = format!("through a node instance: {through}, shown {shown}, by a knob: {by_knob}");
                let mut p = begun(&g, &lib);
                let last = |p: &mut CompiledPipeline| (0..8).map(|_| first_word(p)).last().unwrap();
                p.set_input("k", &element, vec![1; 3]).unwrap();
                let held = last(&mut p);
                assert!(held >= 3, "{at}: {held}");
                assert_eq!(p.restarted(), Vec::<String>::new(), "{at}");
                match by_knob {
                    true => p.set_knob("stays", "by", 1.0).unwrap(),
                    false => p.start_over("stays").unwrap_or_else(|e| panic!("{at}: {e}")),
                }
                assert_eq!(p.restarted(), ["k"], "{at}");
                p.set_input("k", &element, vec![1; 3]).unwrap();
                assert_eq!(last(&mut p), held, "{at}");
            }
        }
    }
}

/// So it does over a late edge, and one through a gate, read as it is or through a node handing it
/// on.
#[test]
fn state_begun_again_names_the_input_filling_it_over_a_late_edge() {
    let lib = planted_library();
    let element = mr_core::InputElement::of("Steps", &[]);
    for (through, late) in [(false, true), (true, true), (false, false), (true, false)] {
        let g = built(|s| {
            let stays = s.add(Planted::AddsBy).named("stays");
            let k = s.input("Steps").named("k");
            let relays = s.add(Planted::Relays).named("q");
            relays.read(In::x, k);
            let from = if through { relays.out(Out::out) } else { k.into() };
            let e = stays.read(In::c, from);
            _ = if late { e.late() } else { e.gate(Gate::default().knob("latency", 0)) };
            stays.read(In::x, s.add(Planted::One).named("one").out(Out::out));
            s.output(stays.out(Out::out)).named("out");
        });
        let at = format!("through a node instance: {through}, late: {late}");
        let mut p = compiled(&g, &lib).unwrap_or_else(|e| panic!("{at}: {e}"));
        p.set_input("k", &element, vec![1; 3]).unwrap();
        assert_eq!((0..4).map(|_| first_word(&mut p)).last(), Some(3), "{at}");
        assert_eq!(p.restarted(), Vec::<String>::new(), "{at}");
        p.set_knob("stays", "by", 1.0).unwrap();
        assert_eq!(p.restarted(), ["k"], "{at}");
        p.set_input("k", &element, vec![1; 3]).unwrap();
        assert_eq!((0..4).map(|_| first_word(&mut p)).last(), Some(3), "{at}");
    }
}

/// State begun again while changes still wait on the edge into its node (late, asynchronous, or a
/// gate's; from the input as it is, or through a node handing it on; the node in the caller's
/// section or in a producer) holds each change once: the input given whole after, it counts as many
/// as a pipeline begun new does.
#[test]
fn state_begun_again_takes_no_change_that_waited_beside_the_input_given_whole() {
    let lib = planted_library();
    let element = mr_core::InputElement::of("Steps", &[]);
    let mut wrong = vec![];
    for (how, through, shown) in [
        ('<', false, "stays.out"), ('<', true, "stays.out"), ('~', false, "stays.out"), ('~', true, "stays.out"),
        ('<', false, "after.out"), ('<', true, "after.out"), ('~', false, "after.out"), ('~', true, "after.out"),
    ] {
        let edges = [("k", "q.x", ' '), (if through { "q.out" } else { "k" }, "stays.c", how), ("one.out", "stays.x", ' '), ("stays.out", "after.x", '~')];
        let mut g = behind_shine(&[("q", "relays"), ("stays", "adds_by"), ("after", "hands_later")], &edges, shown);
        g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
        for runs in 0..4 {
            let mut p = in_turns(&g, &lib);
            let set = |p: &mut CompiledPipeline, steps: usize| p.set_input("k", &element, vec![1; steps]).unwrap();
            let last = |p: &mut CompiledPipeline, runs: usize| (0..runs).map(|_| first_word(p)).last();
            set(&mut p, 3);
            assert_eq!(last(&mut p, 10), Some(3));
            set(&mut p, 2);
            last(&mut p, runs);
            p.set_knob("stays", "by", 1.0).unwrap();
            assert_eq!(p.restarted(), ["k"]);
            set(&mut p, 6);
            let got = last(&mut p, 10);
            if got != Some(6) {
                wrong.push(format!("edge {how}, through a node instance: {through}, {shown}, set {runs} runs after a change: {got:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "not 6:\n{}", wrong.join("\n"));
}

/// A state that goes on beside the one begun again loses no change that waited for both: it takes
/// them, then what is given whole.
#[test]
fn state_going_on_beside_one_begun_again_takes_every_change_that_waited() {
    let lib = planted_library();
    let element = mr_core::InputElement::of("Steps", &[]);
    for (how, through) in [('<', false), ('<', true), ('~', false), ('~', true)] {
        let from = if through { "q.out" } else { "k" };
        let edges = [
            ("k", "q.x", ' '), (from, "stays.c", how), ("one.out", "stays.x", ' '), (from, "goes.c", how), ("one.out", "goes.x", ' '),
        ];
        let mut g = behind_shine(&[("q", "relays"), ("stays", "adds_by"), ("goes", "adds_by")], &edges, "goes.out");
        g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
        g.outputs.push(("stays".into(), mr_testing::end("stays.out")));
        for runs in 0..4 {
            let at = format!("edge {how}, through a node instance: {through}, set {runs} runs after a change");
            let mut p = in_turns(&g, &lib);
            let set = |p: &mut CompiledPipeline, steps: usize| p.set_input("k", &element, vec![1; steps]).unwrap();
            set(&mut p, 3);
            assert_eq!((0..10).map(|_| first_word(&mut p)).last(), Some(3), "{at}");
            set(&mut p, 2);
            (0..runs).for_each(|_| _ = first_word(&mut p));
            p.set_knob("stays", "by", 1.0).unwrap();
            assert_eq!(p.restarted(), ["k"], "{at}");
            set(&mut p, 6);
            // Not run between, the input holds what is given whole in place of the change.
            let want = if runs == 0 { 3 + 6 } else { 3 + 2 + 6 };
            assert_eq!((0..10).map(|_| first_word(&mut p)).last(), Some(want), "{at}");
        }
    }
}

/// What `out` of `g` counts 12 runs after its input `k` of steps is given whole again, 6 in all, and
/// `stays` began again, `runs` runs after 2 steps more than the 3 before were set: the steps `stays`
/// is to hold, each once.
fn after_a_change(g: &BuiltPipeline, lib: &Library, runs: usize) -> Vec<Vec<u32>> {
    let element = mr_core::InputElement::of("Steps", &[]);
    let mut p = begun(g, lib);
    let set = |p: &mut CompiledPipeline, steps: usize| p.set_input("k", &element, vec![1; steps]).unwrap();
    let last = |p: &mut CompiledPipeline, runs: usize| (0..runs).map(|_| p.next_values().unwrap()).last();
    let counts = |p: &mut CompiledPipeline, runs: usize| last(p, runs).unwrap().iter().map(|o| o.words.to_vec()).collect::<Vec<_>>();
    set(&mut p, 3);
    assert!(counts(&mut p, 12).iter().all(|w| w[..] == [3]), "before the change");
    set(&mut p, 2);
    last(&mut p, runs);
    p.set_knob("stays", "by", 1.0).unwrap();
    assert_eq!(p.restarted(), ["k"]);
    set(&mut p, 6);
    counts(&mut p, 12)
}

/// So it does however many edges on which changes wait lie between the input and the state: two
/// asynchronous ones or three, the parts between handing them on, one of those over a late edge of
/// its own, or a single one whose values a gate holds under way.
#[test]
fn state_begun_again_takes_no_change_that_waited_edges_back() {
    let lib = planted_library();
    let mut wrong = vec![];
    for (between, late) in [(vec!["q"], false), (vec!["q", "r"], false), (vec!["q", "r"], true), (vec![], false)] {
        let stops: Vec<String> = std::iter::once("k".to_string()).chain(between.iter().map(|n| format!("{n}.out"))).collect();
        let inputs: Vec<String> = between.iter().map(|n| format!("{n}.x")).chain(["stays.c".to_string()]).collect();
        let mut edges: Vec<(&str, &str, char)> = stops.iter().zip(&inputs).map(|(a, b)| (&a[..], &b[..], if late && b == "r.x" { '<' } else { '~' })).collect();
        edges.push(("one.out", "stays.x", ' '));
        let instances: Vec<(&str, &str)> = between.iter().map(|&n| (n, "relays")).chain([("stays", "adds_by")]).collect();
        let mut g = behind_shine(&instances, &edges, "stays.out");
        g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
        if between.is_empty() {
            let gate = mr_core::pipeline::GateSpec { knobs: vec![("latency".into(), 2.0)], ..Default::default() };
            g.edges.iter_mut().find(|e| e.to.instance == "stays" && e.to.port == "c").unwrap().gates.push(gate);
        }
        for runs in 0..6 {
            let got = after_a_change(&g, &lib, runs);
            if got != [[6]] {
                wrong.push(format!("through {between:?} (late between them: {late}), {runs} runs after a change: {got:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "not 6:\n{}", wrong.join("\n"));
}

/// So it does where a pipeline handed made a part further back another, the part of the state
/// staying as it was: what waits on the way there is now is what is left out.
#[test]
fn state_begun_again_takes_no_change_that_waited_behind_a_part_made_another() {
    let lib = planted_library();
    let element = mr_core::InputElement::of("Steps", &[]);
    // The steps handed on to `stays`, a part of its own, by `q`, `r` and `t`: `q` alone in its part, or
    // behind `p` there.
    let through = |more: bool| {
        let instances = [("q", "relays"), ("r", "relays"), ("t", "relays"), ("own", "one"), ("stays", "adds_by"), ("after", "hands_later")];
        let edges = [("q.out", "r.x", '~'), ("r.out", "t.x", '~'), ("t.out", "stays.c", '~'), ("own.out", "stays.x", ' '), ("stays.out", "after.x", '~')];
        let first: &[(&str, &str, char)] = if more { &[("k", "p.x", '~'), ("p.out", "q.x", ' ')] } else { &[("k", "q.x", '~')] };
        let more: &[(&str, &str)] = if more { &[("p", "relays")] } else { &[] };
        let mut g = behind_shine(&[&instances[..], more].concat(), &[&edges[..], first].concat(), "after.out");
        g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
        g
    };
    let mut wrong = vec![];
    for runs in 0..8 {
        let mut p = in_turns(&through(false), &lib);
        let set = |p: &mut CompiledPipeline, steps: usize| p.set_input("k", &element, vec![1; steps]).unwrap();
        // `n` runs, all there is given whole wherever it is asked for.
        let run = |p: &mut CompiledPipeline, n: usize, all: usize| -> Option<u32> {
            (0..n).map(|_| {
                if p.restarted().contains(&"k".to_string()) {
                    set(p, all);
                }
                first_word(p)
            }).last()
        };
        set(&mut p, 3);
        assert_eq!(run(&mut p, 16, 3), Some(3));
        hand(&mut p, &through(true)).unwrap();
        run(&mut p, 24, 3);
        set(&mut p, 2);
        run(&mut p, runs, 5);
        p.set_knob("stays", "by", 1.0).unwrap();
        let got = run(&mut p, 24, 6);
        if got != Some(6) {
            wrong.push(format!("{runs} runs after a change: {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "not 6:\n{}", wrong.join("\n"));
}

/// So it does where another state, one that goes on, reads the same edge: that one takes the change
/// that waited, the one begun again does not.
#[test]
fn state_begun_again_takes_no_change_that_waited_for_another_too() {
    let lib = planted_library();
    let mut wrong = vec![];
    for (how, through) in [('~', false), ('~', true), ('<', false), ('<', true)] {
        let from = if through { "q.out" } else { "k" };
        let edges = [
            ("k", "q.x", if how == '~' { '~' } else { ' ' }), (from, "stays.c", how), ("one.out", "stays.x", ' '), (from, "goes.c", how), ("one.out", "goes.x", ' '),
        ];
        let mut g = behind_shine(&[("q", "relays"), ("stays", "adds_by"), ("goes", "adds_by")], &edges, "goes.out");
        g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
        g.outputs.push(("stays".into(), mr_testing::end("stays.out")));
        for runs in 0..6 {
            let got = after_a_change(&g, &lib, runs);
            // Set before a run took the change, what is given whole stands in its place at the input.
            let goes = if runs == 0 && got[0] == [3 + 6] { 3 + 6 } else { 3 + 2 + 6 };
            if got != [[goes], [6]] {
                wrong.push(format!("edge {how}, through a node instance: {through}, {runs} runs after a change: {got:?}, not [[{goes}], [6]]"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A producer's node starts over by its name though the caller's section reads what it gives, a
/// node of that name standing there for what arrives.
#[test]
fn a_producers_node_starts_over_where_the_caller_reads_it() {
    let lib = planted_library();
    let edges = [("one.out", "sum.x", '~'), ("sum.out", "sum.last", '<'), ("sum.out", "shows.x", '~')];
    let g = behind_shine(&[("sum", "trails_later"), ("shows", "hands_later")], &edges, "shows.out");
    let mut p = in_turns(&g, &lib);
    let runs = |p: &mut CompiledPipeline| (0..6).map(|_| first_word(p)).collect::<Vec<_>>();
    let before = runs(&mut p);
    p.start_over("sum").unwrap();
    let after = runs(&mut p);
    assert!(after.contains(&1) && after.last() < before.last().map(|b| b + 6).as_ref(), "{before:?}, then {after:?}");
    assert!(p.start_over("v").unwrap_err().contains("the system's own"));
}

/// State made of nothing a switch makes otherwise goes on (what it was given once is not given
/// again); state reading that too starts over, the input filling it named to be given anew. An
/// edge observed, or no longer, makes nothing otherwise: both go on.
#[test]
fn a_switch_keeps_the_rest_and_observing_keeps_all() {
    let lib = planted_library();
    let mut g = planted_pipeline(1, &[false], &["shine"]);
    g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
    g.instances.extend([mr_testing::instance_of("adds", "adds"), mr_testing::instance_of("beside", "adds_beside"), mr_testing::instance_of("pairs", "pairs")]);
    g.edges.extend([("k", "adds.c"), ("k", "beside.c"), ("shines.out", "beside.x"), ("adds.out", "pairs.z"), ("beside.out", "pairs.x")].map(|(from, to)| mr_testing::link(from, to)));
    g.outputs[0].1 = mr_testing::end("pairs.out");
    let element = mr_core::InputElement::of("Steps", &[]);
    let given = |p: &mut CompiledPipeline, n: usize| {
        p.set_input("k", &element, vec![1; n]).unwrap();
        let out = p.next_values().unwrap();
        [0, 1].map(|k| out.iter().find(|o| o.name == "out").unwrap().words[k])
    };
    let mut p = compiled(&g, &lib).unwrap();
    assert_eq!([given(&mut p, 3), given(&mut p, 0)], [[3, 3]; 2]);
    let k = g.edges.iter().position(|e| e.to.to_string() == "shines.x").unwrap();
    for name in [Some("seen"), None] {
        p.observe(k, name).unwrap();
        assert_eq!((given(&mut p, 0), p.restarted()), ([3, 3], vec![]), "observed: {name:?}");
    }
    for shine in [1.0, 0.0] {
        p.finish_preparing().unwrap();
        p.set_knob("v", "shine", shine).unwrap();
        assert_eq!(p.switching().unwrap().waiting, None);
        assert_eq!(p.restarted(), ["k"], "shine {shine}");
        assert_eq!(given(&mut p, 0), [3, 0], "shine {shine}");
        assert_eq!(given(&mut p, 2)[1], 2, "shine {shine}");
        // As at first: three given, but to the one that kept them.
        p = compiled(&with_shine(&g, shine), &lib).unwrap();
        given(&mut p, 3);
    }
}

/// A state read only by a feature switched off costs nothing: `keeps`, which `shines` reads with
/// its feature alone, takes no steps in while it is off. Switched on again it starts over, the
/// input filling it named to be given what is held now, and gives what one never left out does.
#[test]
fn a_state_read_by_a_feature_switched_off_is_not_kept_up_and_returns_as_held_now() {
    let lib = planted_library();
    let pipeline = |set: &[&str]| {
        let mut g = planted_pipeline(1, &[true], set);
        g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
        g.instances.retain(|n| n.id != "ten");
        g.instances.push(mr_testing::instance_of("keeps", "keeps"));
        mr_testing::edge_mut(&mut g, "ten.out", "shines.glow").from = mr_testing::end("keeps.out");
        g.edges.push(mr_testing::link("k", "keeps.c"));
        g
    };
    let element = mr_core::InputElement::of("Steps", &[]);
    let given = |p: &mut CompiledPipeline, n: usize| {
        p.set_input("k", &element, vec![1; n]).unwrap();
        value(p)
    };
    // Never left out: 3 steps, 2, none, 1.
    let mut never = compiled(&pipeline(&[]), &lib).unwrap();
    let whole = [3, 2, 0, 1].map(|n| given(&mut never, n));
    assert_eq!(whole, [4, 6, 6, 7]);
    let mut p = compiled(&pipeline(&["shine"]), &lib).unwrap();
    p.finish_preparing().unwrap();
    assert_eq!(given(&mut p, 3), whole[0]);
    p.set_knob("v", "shine", 0.0).unwrap();
    assert_eq!(p.switching().unwrap().waiting, None);
    let took = KEPT.load(Ordering::SeqCst);
    assert_eq!([given(&mut p, 2), given(&mut p, 0)], [1, 1]);
    assert_eq!(KEPT.load(Ordering::SeqCst), took, "`keeps` took steps in, nothing reading it");
    p.finish_preparing().unwrap();
    p.set_knob("v", "shine", 1.0).unwrap();
    assert_eq!(p.switching().unwrap().waiting, None);
    // The caller gives what is held now, whole: the five steps so far; then one more.
    assert_eq!(p.restarted(), ["k"]);
    assert_eq!([given(&mut p, 5), given(&mut p, 1)], whole[2..]);
    assert_eq!(KEPT.load(Ordering::SeqCst), took + 2);
}

/// A store read only through nodes nobody reads takes nothing in, however the chain ends: at a
/// node passing its open functions on, at a second one behind it, or at a node reading its own value of
/// the run before. Read again it starts over, the input filling it named to be given what is held
/// now, and gives what one never left out does.
#[test]
fn a_store_behind_nodes_nobody_reads_is_not_kept_up() {
    let lib = planted_library();
    // `asks` reads the last of the chain with the feature `shine` alone.
    let pipeline = |chain: &[Planted], set: &[&str]| {
        let mut g = built(|s| {
            let stores = s.add(Planted::CountsStored).named("stores");
            stores.read(In::c, s.input("Steps").named("k"));
            let mut last = stores;
            for (k, node) in chain.iter().enumerate() {
                let n = s.add(*node).named(&format!("n{k}"));
                n.read(In::of, last.out(Out::out));
                if *node == Planted::Rings {
                    n.read(In::last, n.out(Out::out)).late();
                }
                last = n;
            }
            let one = s.add(Planted::One).named("one").out(Out::out);
            let mut glow = last.out(Out::out);
            if !chain.ends_with(&[Planted::Rings]) {
                let asks = s.add(Planted::AsksBeside).named("asks");
                asks.read(In::x, one.clone());
                asks.read(In::glow, glow);
                glow = asks.out(Out::out);
            }
            let mut v = s.input("Vec<Sight<0>>").named("v").field("shine", 1);
            for f in set {
                v = v.field(&format!("switchable.{f}"), 1);
            }
            let shines = s.add(Planted::Shines).named("shines");
            shines.read(In::x, one);
            shines.read(In::glow, glow);
            shines.read(In::view, v);
            s.output(shines.out(Out::out)).named("out");
        });
        // Beside it, the same end read by nobody.
        let end = g.instances.iter().find(|n| n.id == format!("n{}", chain.len() - 1)).unwrap().clone();
        let more: Vec<_> = g.edges.iter().filter(|e| e.to.instance == end.id).cloned().collect();
        g.instances.push(mr_core::pipeline::InstanceSpec { id: "unread".into(), ..end.clone() });
        for mut e in more {
            e.to.instance = "unread".into();
            if e.from.instance == end.id {
                e.from.instance = "unread".into();
            }
            g.edges.push(e);
        }
        g
    };
    let element = mr_core::InputElement::of("Steps", &[]);
    let given = |p: &mut CompiledPipeline, n: usize| {
        p.set_input("k", &element, vec![1; n]).unwrap();
        value(p)
    };
    for chain in [&[Planted::Adapts][..], &[Planted::Adapts, Planted::Adapts], &[Planted::Rings], &[Planted::Adapts, Planted::Rings]] {
        let mut never = compiled(&pipeline(chain, &[]), &lib).unwrap();
        let whole = [3, 2, 0, 1].map(|n| given(&mut never, n));
        assert_eq!(whole.map(|w| w - whole[0]), [0, 2, 2, 3], "{chain:?}");
        let mut p = compiled(&pipeline(chain, &["shine"]), &lib).unwrap();
        p.finish_preparing().unwrap();
        assert_eq!(given(&mut p, 3), whole[0], "{chain:?}");
        p.set_knob("v", "shine", 0.0).unwrap();
        assert_eq!(p.switching().unwrap().waiting, None);
        let took = STORED.load(Ordering::SeqCst);
        assert_eq!([given(&mut p, 2), given(&mut p, 0)], [1, 1], "{chain:?}");
        assert_eq!(STORED.load(Ordering::SeqCst), took, "{chain:?}: the store took steps in, nobody reading what is made of it");
        p.finish_preparing().unwrap();
        p.set_knob("v", "shine", 1.0).unwrap();
        assert_eq!(p.switching().unwrap().waiting, None);
        assert_eq!(p.restarted(), ["k"], "{chain:?}");
        assert_eq!([given(&mut p, 5), given(&mut p, 1)], whole[2..], "{chain:?}");
        assert_eq!(STORED.load(Ordering::SeqCst), took + 2, "{chain:?}");
    }
}

/// A count stored, read through open functions by `beside`, itself read by `shines` with the
/// feature `shine` alone, which is off; and by `there`, asynchronously. `shines` is an output, or
/// (`apart`) read asynchronously too, so that no output is made where the store is.
fn stored_for_two(apart: bool) -> BuiltPipeline {
    built(|s| {
        let v = s.input("Vec<Sight<0>>").named("v").field("shine", 0);
        let one = s.add(Planted::One).named("one").out(Out::out);
        let stores = s.add(Planted::Stores).named("stores");
        stores.read(In::x, s.add(Planted::Counting).named("counting").out(Out::out));
        let (beside, there) = (s.add(Planted::AsksBeside).named("beside"), s.add(Planted::AsksLater).named("there"));
        beside.read(In::x, one.clone());
        beside.read(In::glow, stores.out(Out::out));
        let shines = s.add(Planted::Shines).named("shines");
        shines.read(In::x, one);
        shines.read(In::glow, beside.out(Out::out));
        shines.read(In::view, v);
        there.read(In::x, s.add(Planted::Ten).named("ten").out(Out::out));
        there.read(In::glow, stores.out(Out::out)).asynchronous();
        s.output(there.out(Out::out)).named("there");
        let mut shown = shines.out(Out::out);
        if apart {
            let later = s.add(Planted::HandsLater).named("later");
            later.read(In::x, shown).asynchronous();
            shown = later.out(Out::out);
        }
        s.output(shown).named("shown");
    })
}

/// What a worker started by this test serves: `run` or `apart` ([`stored_for_two`]).
const CHILD: &str = "MR_SWITCHING_CHILD";

fn storing_pipeline(what: &str) -> Result<CompiledPipeline, Vec<mr_core::Invalid>> {
    CompiledPipeline::compile_with(&stored_for_two(what == "apart"), &planted_library(), options())
}

/// Run as a worker when `CHILD` is set (otherwise does nothing).
#[test]
fn child() {
    let Ok(what) = std::env::var(CHILD) else { return };
    mr_core::worker::serve(move |_| storing_pipeline(&what)).unwrap();
}

/// A state whose reader beside it is switched off, and which another section reads too at its own
/// pace, goes on being kept up: what is given there goes on rising with the count stored (in a run in which
/// nothing arrived, the empty value). On a
/// thread and in a worker process, the store in the run's section and in one of its own.
#[test]
fn a_state_read_by_another_section_is_kept_up_while_its_reader_beside_is_off() {
    use mr_core::{Isolated, RendererThread, Worker};
    for what in ["run", "apart"] {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", mr_testing::test_name(module_path!(), "child").as_str(), "--nocapture", "--test-threads=1"])
            .env(CHILD, what)
            .stdout(std::process::Stdio::null());
        let renderers: [(&str, Box<dyn Isolated>); 2] = [
            ("a thread", Box::new(RendererThread::start(what, move || storing_pipeline(what)))),
            ("a worker", Box::new(Worker::start(what, command, ""))),
        ];
        for (on, r) in renderers {
            let (start, mut seen) = (Instant::now(), vec![0]);
            while seen.len() < 5 {
                assert!(start.elapsed() < Duration::from_secs(20), "{what}, {on}: {seen:?}");
                let shot = r.shoot(vec![], true).wait().unwrap_or_else(|f| panic!("{what}, {on}: {f}"));
                let outputs = shot.outputs.unwrap_or_else(|f| panic!("{what}, {on}: {f}"));
                let there = outputs.iter().find(|o| o.name == "there").unwrap().words.first().copied().unwrap_or(0);
                if there > *seen.last().unwrap() {
                    seen.push(there);
                }
            }
        }
    }
}

/// `g`, `shine` requested as `shine` says.
fn with_shine(g: &BuiltPipeline, shine: f64) -> BuiltPipeline {
    let mut g = g.clone();
    set_field(&mut g, "v", "shine", Some(shine));
    g
}

/// A feature bringing a node no input, its ports' Rust types the same with it and without, is
/// switched as any other, in code called apart and fused: each run gives what the combination
/// compiled alone gives.
#[test]
fn a_feature_bringing_no_input_is_switched() {
    let lib = planted_library();
    let g = |on: i32, set: bool| {
        built(|s| {
            let mut v = s.input("Glance").named("v").field("shine", on);
            if set {
                v = v.field("switchable.shine", 1);
            }
            let size = s.add(Planted::Size).named("size");
            let bag = s.add(Planted::Bagging).named("bag").out(Out::out);
            let flags = s.add(Planted::Flags).named("flags");
            flags.read(In::size, size.out(Out::size));
            flags.read(In::x, bag);
            flags.read(In::view, v);
            let more = s.add(Planted::FiveMore).named("more");
            more.read(In::size, size.out(Out::size));
            more.read(In::unread, size.out(Out::size));
            more.read(In::x, flags.out(Out::out)).fuse();
            s.output(more.out(Out::out)).named("out");
        })
    };
    let made = |g: &BuiltPipeline, fuse| CompiledPipeline::compile_with(g, &lib, Options { fuse, ..options() }).unwrap_or_else(|e| panic!("{}", mr_core::compile::said(&e)));
    let all = |p: &mut CompiledPipeline| p.next_values().unwrap()[0].words.to_vec();
    for fuse in [false, true] {
        let mut p = made(&g(0, true), fuse);
        p.finish_preparing().unwrap();
        for on in [0, 1, 0] {
            p.set_knob("v", "shine", f64::from(on)).unwrap();
            assert_eq!(p.switching().unwrap().present, vec![on == 1]);
            let alone = all(&mut made(&g(on, false), fuse));
            assert_eq!(alone, vec![5 + on as u32; 12]);
            for _ in 0..2 {
                assert_eq!(all(&mut p), alone, "fused: {fuse}, shine: {on}");
            }
            p.finish_preparing().unwrap();
        }
    }
}

/// A value kept from before a switch that changed the parts it holds, its Rust type the same, is
/// none any more: its late reader is given the empty one, holding what its port says.
#[test]
fn a_value_holding_other_parts_is_not_kept_over_a_switch() {
    let lib = planted_library();
    let g = built(|s| {
        let v = s.input("Glance").named("v").field("shine", 0).field("switchable.shine", 1);
        let n = s.add(Planted::Peeks).named("peeks");
        n.read(In::x, s.add(Planted::Bagging).named("bag").out(Out::out)).late();
        n.read(In::view, v);
        s.output(n.out(Out::out)).named("out");
    });
    let mut p = compiled(&g, &lib).unwrap();
    p.finish_preparing().unwrap();
    let seen = |p: &mut CompiledPipeline| p.next_values().unwrap()[0].words.to_vec();
    assert_eq!([seen(&mut p), seen(&mut p)], [[0, 0, 0], [0, 1, 0]]);
    p.set_knob("v", "shine", 1.0).unwrap();
    assert_eq!(p.switching().unwrap().present, vec![true]);
    assert_eq!([seen(&mut p), seen(&mut p)], [[1, 0, 1], [1, 1, 1]]);
}

/// A feature that cannot be switched, a node before what it changes having to be made anew and its
/// state not to be given to that, is refused as it is prepared, with the reason, wherever the node
/// runs; asked for all the same it is refused again, and the pipeline runs on. A feature beside it
/// is ready and switched, from where the other is refused still.
#[test]
fn a_feature_that_cannot_be_switched_is_refused_as_it_is_prepared() {
    let lib = planted_library();
    // `out` is of a section of its own: what it gives comes some turns later.
    let value = |p: &mut CompiledPipeline| {
        let word = |p: &mut CompiledPipeline| p.next_values().unwrap().iter().find(|o| o.name == "out").and_then(|o| o.words.first().copied());
        (0..12).filter_map(|_| word(p)).last().unwrap()
    };
    for apart in [false, true] {
        let mut g = built(|s| {
            let v = s.input("Glance").named("v");
            let v = v.field("shine", 0).field("gleam", 0).field("switchable.shine", 1).field("switchable.gleam", 1);
            let n = s.add(Planted::Peeks).named("peeks");
            n.read(In::x, s.add(Planted::Bagging).named("bag").out(Out::out));
            n.read(In::view, v);
            let sight = s.input("Vec<Sight<0>>").named("w").field("gleam", 0).field("switchable.gleam", 1);
            let gleams = s.add(Planted::Gleams).named("gleams");
            gleams.read(In::x, s.add(Planted::One).named("one").out(Out::out));
            gleams.read(In::glow, s.add(Planted::Hundred).named("hundred").out(Out::out));
            gleams.read(In::view, sight);
            let hands = s.add(Planted::HandsLater).named("hands");
            hands.read(In::x, n.out(Out::out));
            s.output(gleams.out(Out::out)).named("out");
            s.output(hands.out(Out::out)).named("seen");
        });
        set_field(&mut g, "v", "switchable.gleam", None);
        mr_testing::instance_mut(&mut g, "bag").node = "bagging_counted".into();
        if apart {
            mr_testing::edge_mut(&mut g, "peeks.out", "hands.x").timing = Timing::Asynchronous { knobs: vec![] };
        }
        let mut p = CompiledPipeline::compile_with(&g, &lib, Options { deterministic: true, merge: Merge::Off, ..options() })
            .unwrap_or_else(|e| panic!("{}", mr_core::compile::said(&e)));
        assert_eq!(value(&mut p), 1);
        for (gleam, shown) in [(false, 1), (true, 101)] {
            let e = p.finish_preparing().expect_err("refused as it is prepared");
            assert!(e.contains("`shine` on") && e.contains("`bag` would be made anew"), "apart: {apart}: {e}");
            let s = p.switching().unwrap();
            assert_eq!((s.present, s.prepared, s.preparing), (vec![false, gleam], vec![vec![false, !gleam]], vec![]), "apart: {apart}");
            assert!(matches!(&s.refused[..], [(c, why)] if *c == [true, gleam] && why.contains("takes no words")), "{:?}", s.refused);
            assert_eq!(p.set_knob("v", "shine", 1.0).expect_err("refused again"), e);
            assert_eq!(p.switching().unwrap().waiting, None);
            assert_eq!(value(&mut p), shown);
            p.set_knob("w", "gleam", f64::from(u8::from(!gleam))).unwrap();
            assert_eq!(value(&mut p), if gleam { 1 } else { 101 });
        }
    }
}

#[test]
fn a_switch_takes_over_a_running_producer_with_its_state() {
    let lib = planted_library();
    let g = built(|s| {
        let v = s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1);
        let n = s.add(Planted::ShinesLater).named("shines");
        n.read(In::x, s.add(Planted::Counting).named("counting").out(Out::out)).asynchronous();
        n.read(In::glow, s.add(Planted::Ten).named("ten").out(Out::out));
        n.read(In::view, v);
        s.output(n.out(Out::out)).named("out");
    });
    let mut p = compiled(&g, &lib).unwrap();
    p.finish_preparing().unwrap();
    // The producer counted to 5 at least.
    let mut counted = 0;
    for _ in 0..100_000 {
        counted = value(&mut p);
        if counted >= 5 {
            break;
        }
    }
    assert!(counted >= 5, "{counted}");
    p.set_knob("v", "shine", 1.0).unwrap();
    assert_eq!(p.switching().unwrap().present, vec![true]);
    // Switched, the count goes on from where it was: the producer and its state taken over. A
    // run in which no count arrived reads the empty value, the glow alone.
    let (start, mut now) = (std::time::Instant::now(), value(&mut p));
    while now == 10 {
        assert!(start.elapsed() < std::time::Duration::from_secs(30), "no count arrived after the switch");
        std::thread::yield_now();
        now = value(&mut p);
    }
    assert!(now >= counted + 10, "{now}: the count restarted (was {counted}), the glow 10 added");
}

/// The counts a caller holds go on across a switch: the bytes of a gate only the combination
/// switched to has, and the calls through open values.
#[test]
fn a_switch_goes_on_counting_where_the_caller_looks() {
    let lib = planted_library();
    let g = built(|s| {
        let v = s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1);
        let n = s.add(Planted::Shines).named("shines");
        n.read(In::x, s.add(Planted::Counting).named("counting").out(Out::out));
        n.read(In::glow, s.add(Planted::Ten).named("ten").out(Out::out)).gate(Gate::default().knob("latency", 0));
        n.read(In::view, v);
        s.output(n.out(Out::out)).named("out");
    });
    let mut p = compiled(&g, &lib).unwrap();
    p.finish_preparing().unwrap();
    let (traffic, open) = (p.traffic(), p.open_calls());
    open.counting(true);
    assert_eq!((value(&mut p), traffic.taken(), open.calls()), (1, 0, 1));
    p.set_knob("v", "shine", 1.0).unwrap();
    assert_eq!(p.switching().unwrap().present, vec![true]);
    assert_eq!(value(&mut p), 2 + 10);
    assert_eq!(open.calls(), 2, "the calls the caller counts");
    assert!(traffic.taken() > 0, "the bytes of the gate switched to");
    assert_eq!(p.traffic().taken(), traffic.taken());
}

#[test]
fn a_switch_keeps_the_changes_waiting_for_the_part_switched() {
    let lib = planted_library();
    let g = built(|s| {
        let v = s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1);
        let n = s.add(Planted::StepsLater).named("counts");
        n.read(In::x, s.add(Planted::Stepping).named("stepping").out(Out::out)).asynchronous().knob("waiting", 4.0);
        n.read(In::glow, s.add(Planted::Ten).named("ten").out(Out::out));
        n.read(In::view, v);
        s.output(n.out(Out::out)).named("out");
    });
    let mut p = compiled(&g, &lib).unwrap();
    p.finish_preparing().unwrap();
    // The first run takes nothing; the producer then finishes the four that may wait, and stops.
    assert_eq!(value(&mut p), 0);
    let start = std::time::Instant::now();
    while STEPPED.load(Ordering::SeqCst) < 4 || !p.settled() {
        assert!(start.elapsed() < std::time::Duration::from_secs(30), "the producer stopped short");
        std::thread::yield_now();
    }
    assert_eq!(STEPPED.load(Ordering::SeqCst), 4);
    p.set_knob("v", "shine", 1.0).unwrap();
    assert_eq!(p.switching().unwrap().present, vec![true]);
    // Switched, its first run takes the four that waited, the glow 10 added.
    assert_eq!(value(&mut p), 4 + 10);
}

/// A pipeline the caller's section of which gives its producers steps, and how many it gave.
struct Giving {
    p: CompiledPipeline,
    given: u32,
}

impl Giving {
    /// Of `g`, nothing merged, every combination a switch away ready.
    fn new(g: &BuiltPipeline) -> Giving {
        let options = Options { merge: Merge::Off, narrow_after: 0, ..options() };
        let mut p = CompiledPipeline::compile_with(g, &planted_library(), options).unwrap_or_else(|e| panic!("{}", mr_core::compile::said(&e)));
        p.finish_preparing().unwrap();
        Giving { p, given: 0 }
    }

    /// The sums a run gives, its outputs the ones named.
    fn run(&mut self, outputs: &[&str]) -> Vec<u32> {
        let all = self.p.next_values().unwrap_or_else(|e| panic!("{} steps given: {e}", self.given));
        assert_eq!(all.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), outputs, "the outputs");
        self.given += STRIDES.get();
        all[0].words.to_vec()
    }

    /// Runs faster than a producer takes what they give, so some of it waits.
    fn ahead(&mut self, outputs: &[&str]) {
        (0..4).for_each(|_| drop(self.run(outputs)));
    }

    /// Runs ahead, then gives no more and runs until each step given arrived, none twice: as 1s
    /// all where `ones`, as 2s those after the first `twos` where given.
    fn all_arrive(&mut self, outputs: &[&str], ones: bool, twos: Option<u32>) -> Vec<u32> {
        self.ahead(outputs);
        STRIDES.set(0);
        let given = [ones.then_some(self.given), twos.map(|from| self.given - from)];
        let start = Instant::now();
        let mut more = 3;
        loop {
            let got = self.run(outputs);
            let of: Vec<(u32, u32)> = got.iter().zip(given).filter_map(|(got, given)| Some((*got, given?))).collect();
            assert!(of.iter().all(|(got, given)| got <= given), "{got:?} arrived of {given:?}");
            if of.iter().all(|(got, given)| got == given) {
                more -= 1;
                if more == 0 {
                    STRIDES.set(1);
                    return got;
                }
            }
            assert!(start.elapsed() < Duration::from_secs(20), "{got:?} arrived, not all of {given:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn switch(&mut self, feature: &str, on: bool) {
        self.p.set_knob("v", feature, f64::from(u8::from(on))).unwrap();
        self.p.finish_preparing().unwrap();
        assert_eq!(self.p.switching().unwrap().waiting, None);
        assert_eq!(self.p.switching().unwrap().refused, vec![]);
    }
}

/// `sums` reading what `relay`, a producer, takes of the steps `c` (with `shine`) and `d` (where
/// it always reads some) of the caller's section; `shine`, on or not, and `gleam`, off, switchable.
fn given_steps(relay: Planted, on: bool) -> BuiltPipeline {
    built(|s| {
        let v = s.input("Vec<Sight<0>>").named("v").field("shine", i32::from(on)).field("switchable.shine", 1);
        let v = v.field("gleam", 0).field("switchable.gleam", 1);
        let (c, d) = (s.add(Planted::Striding).named("c"), s.add(Planted::Striding).named("d"));
        let p = s.add(relay).named("p");
        if relay == Planted::RelaysMore {
            p.read(In::x, d.out(Out::out)).asynchronous();
        }
        p.read(In::y, c.out(Out::out)).asynchronous();
        p.read(In::view, v);
        let z = s.add(Planted::Gleams).named("z");
        z.read(In::x, s.add(Planted::One).named("one").out(Out::out));
        z.read(In::glow, s.add(Planted::Hundred).named("hundred").out(Out::out));
        z.read(In::view, v);
        let sums = s.add(Planted::Sums).named("sums");
        sums.read(In::c, c.out(Out::out));
        sums.read(In::d, d.out(Out::out));
        sums.read(In::p, p.out(Out::out)).asynchronous();
        numbered(s, sums, z.out(Out::out));
        s.output(sums.out(Out::out)).named("out");
        s.output(d.out(Out::out)).named("steps");
    })
}

const BOTH: [&str; 2] = ["out", "steps"];

/// What the caller's section gives a producer only once switched to arrives there, and is no
/// output; what it gave before goes on, each once.
#[test]
fn a_switch_gives_a_producer_more_of_the_callers_part() {
    let mut g = Giving::new(&given_steps(Planted::RelaysMore, false));
    g.all_arrive(&BOTH, true, None);
    g.ahead(&BOTH);
    g.switch("shine", true);
    let from = g.given;
    let got = g.all_arrive(&BOTH, true, Some(from));
    assert_eq!(got[2], 1);
}

/// What the caller's section gives a producer no longer once switched is asked of it no more.
#[test]
fn a_switch_gives_a_producer_less_of_the_callers_part() {
    let mut g = Giving::new(&given_steps(Planted::RelaysMore, true));
    g.all_arrive(&BOTH, true, Some(0));
    g.ahead(&BOTH);
    g.switch("shine", false);
    g.all_arrive(&BOTH, true, None);
}

/// A producer reading the caller's section goes on taking its own values, each once, as another
/// read before it is none any more, and is one again.
#[test]
fn a_switch_takes_a_producer_away_before_another() {
    let mut g = Giving::new(&built(|s| {
        let v = s.input("Vec<Sight<0>>").named("v").field("shine", 1).field("switchable.shine", 1);
        let (c, d) = (s.add(Planted::Striding).named("c"), s.add(Planted::Striding).named("d"));
        let relay = |id: &str| {
            let r = s.add(Planted::Relays).named(id);
            r.read(In::x, d.out(Out::out)).asynchronous();
            r
        };
        let looks = s.add(Planted::Looks).named("looks");
        looks.read(In::x, relay("before").out(Out::out)).asynchronous();
        looks.read(In::view, v);
        let sums = s.add(Planted::Sums).named("sums");
        sums.read(In::c, c.out(Out::out));
        sums.read(In::d, d.out(Out::out));
        sums.read(In::p, relay("p").out(Out::out)).asynchronous();
        numbered(s, sums, looks.out(Out::out));
        s.output(sums.out(Out::out)).named("out");
        s.output(d.out(Out::out)).named("steps");
    }));
    g.all_arrive(&BOTH, true, None);
    for on in [false, true] {
        g.ahead(&BOTH);
        g.switch("shine", on);
        g.all_arrive(&BOTH, true, None);
    }
}

/// A producer read by another one only once switched to gives it what it finishes, each once, and
/// no more once switched back, by an output it gave the caller or by one it did not (`passes`
/// after it in its part gives the caller's); and the edges are said as compiled for each.
#[test]
fn a_switch_changes_what_reads_a_producer() {
    for passes in [false, true] {
        let pipeline = |on: bool| built(|s| {
            let v = s.input("Vec<Sight<0>>").named("v").field("shine", i32::from(on)).field("switchable.shine", 1);
            let (c, d) = (s.add(Planted::Striding).named("c"), s.add(Planted::Striding).named("d"));
            let (q, between, looks) = (s.add(Planted::Relays).named("q"), s.add(Planted::RelaysShown).named("between"), s.add(Planted::Looks).named("looks"));
            between.read(In::y, q.out(Out::out)).asynchronous();
            between.read(In::view, v);
            looks.read(In::x, between.out(Out::out)).asynchronous();
            looks.read(In::view, v);
            q.read(In::x, d.out(Out::out)).asynchronous();
            let last = if passes { s.add(Planted::Passes).named("passes") } else { q };
            if passes {
                last.read(In::x, q.out(Out::out));
            }
            let sums = s.add(Planted::Sums).named("sums");
            sums.read(In::c, c.out(Out::out));
            sums.read(In::d, d.out(Out::out));
            sums.read(In::p, last.out(Out::out)).asynchronous();
            numbered(s, sums, looks.out(Out::out));
            s.output(sums.out(Out::out)).named("out");
            s.output(d.out(Out::out)).named("steps");
        });
        let said = |g: &Giving| g.p.edges().iter().map(|e| (e.edge.clone(), e.how.clone())).collect::<Vec<_>>();
        let mut g = Giving::new(&pipeline(false));
        for _ in 0..2 {
            g.all_arrive(&BOTH, true, None);
            g.switch("shine", true);
            assert_eq!(said(&g), said(&Giving::new(&pipeline(true))), "passes {passes}");
            let (from, start, mut through) = (g.given, Instant::now(), 0);
            (0..4).for_each(|_| through += g.run(&BOTH)[2]);
            STRIDES.set(0);
            while through < g.given - from {
                assert!(start.elapsed() < Duration::from_secs(20), "passes {passes}: {through} steps through of {}", g.given - from);
                std::thread::sleep(Duration::from_millis(10));
                through += g.run(&BOTH)[2];
            }
            assert_eq!(through, g.given - from, "passes {passes}");
            STRIDES.set(1);
            g.switch("shine", false);
            assert_eq!(said(&g), said(&Giving::new(&pipeline(false))), "passes {passes}");
        }
        g.all_arrive(&BOTH, true, None);
    }
}

/// `sums` reading what a producer takes of the steps `d`, whose own nodes are `p` and, with
/// `shine`, `extra`.
fn growing(extra: &str) -> BuiltPipeline {
    built(|s| {
        let v = s.input("Vec<Sight<0>>").named("v").field("shine", 0).field("switchable.shine", 1);
        let (c, d) = (s.add(Planted::Striding).named("c"), s.add(Planted::Striding).named("d"));
        let p = s.add(Planted::RelaysGlowing).named("p");
        p.read(In::x, d.out(Out::out)).asynchronous();
        p.read(In::glow, s.add(Planted::Ten).named(extra).out(Out::out));
        p.read(In::view, v);
        let sums = s.add(Planted::Sums).named("sums");
        sums.read(In::c, c.out(Out::out));
        sums.read(In::d, d.out(Out::out));
        sums.read(In::p, p.out(Out::out)).asynchronous();
        numbered(s, sums, s.add(Planted::One).named("one").out(Out::out));
        s.output(sums.out(Out::out)).named("out");
        s.output(d.out(Out::out)).named("steps");
    })
}

/// `pipeline` with a producer `q` between the steps `d` and the producer `p`, and another, `r`,
/// between `p` and `sums`.
fn chained(pipeline: &mut BuiltPipeline) {
    for (id, node) in [("q", "relays"), ("r", "relays_on")] {
        pipeline.instances.push(mr_testing::instance_of(id, node));
    }
    for (from, to, by) in [("d.out", "p.x", "q"), ("p.out", "sums.p", "r")] {
        let e = mr_testing::edge_mut(pipeline, from, to);
        let mut first = e.clone();
        e.from = mr_testing::end(&format!("{by}.out"));
        first.to = mr_testing::end(&format!("{by}.x"));
        pipeline.edges.push(first);
    }
}

/// A producer started in place of one with other nodes of its own gives the caller's section what
/// it finishes: each step given from the switch on arrives once, whatever its nodes are named.
#[test]
fn a_switch_changes_the_nodes_of_a_producer() {
    for extra in ["a", "z"] {
        let mut g = Giving::new(&growing(extra));
        g.all_arrive(&BOTH, true, None);
        for on in [true, false, true] {
            g.switch("shine", on);
            g.all_arrive(&BOTH, true, None);
        }
    }
}

/// What waits for a producer, and what it finished, goes on with other nodes of its own after a
/// switch, whatever its nodes are named: each step arrives, once.
#[test]
fn what_waits_goes_on_where_a_switch_changes_the_nodes_of_a_section() {
    for extra in ["a", "z"] {
        let mut g = Giving::new(&growing(extra));
        for on in [true, false, true] {
            g.ahead(&BOTH);
            let before = g.run(&BOTH)[0];
            assert!(before < g.given, "{extra}: none of the {before} steps waited");
            g.switch("shine", on);
            g.all_arrive(&BOTH, true, None);
        }
    }
}

/// So does what waits before and behind it: at `q`, which it reads, and at `r`, which reads it.
#[test]
fn the_parts_beside_a_section_with_other_nodes_go_on_with_it() {
    for extra in ["a", "z"] {
        let mut pipeline = growing(extra);
        chained(&mut pipeline);
        let mut g = Giving::new(&pipeline);
        for on in [true, false, true] {
            g.ahead(&BOTH);
            g.switch("shine", on);
            g.all_arrive(&BOTH, true, None);
        }
    }
}

/// So they do where the outputs asked for change its nodes: `extra`, after `p` in its part, is
/// read by the output `more` alone.
#[test]
fn the_parts_beside_a_section_narrowed_go_on_with_it() {
    const ALL: [&str; 3] = ["out", "steps", "more"];
    for extra in ["a", "z"] {
        let mut pipeline = built(|s| {
            let (c, d) = (s.add(Planted::Striding).named("c"), s.add(Planted::Striding).named("d"));
            let (p, e) = (s.add(Planted::Relays).named("p"), s.add(Planted::Passes).named(extra));
            p.read(In::x, d.out(Out::out)).asynchronous();
            e.read(In::x, p.out(Out::out));
            let one = s.add(Planted::One).named("one");
            let sums = |id: &str, from: &mr_core::pipeline::NodeInstance| {
                let sums = s.add(Planted::Sums).named(id);
                sums.read(In::c, c.out(Out::out));
                sums.read(In::d, d.out(Out::out));
                sums.read(In::p, from.out(Out::out)).asynchronous();
                numbered(s, sums, one.out(Out::out));
                sums
            };
            s.output(sums("sums", &p).out(Out::out)).named("out");
            s.output(d.out(Out::out)).named("steps");
            s.output(sums("more", &e).out(Out::out)).named("more");
        });
        chained(&mut pipeline);
        let mut g = Giving::new(&pipeline);
        g.ahead(&ALL);
        for (asked, outputs) in [(Some(&BOTH[..]), &BOTH[..]), (None, &ALL[..]), (Some(&BOTH[..]), &BOTH[..])] {
            let switches = g.p.asking().switches;
            g.p.want_outputs(asked).unwrap();
            g.p.finish_builds();
            g.run(outputs);
            assert_eq!(g.p.asking().switches, switches + 1, "{extra}: compiled for {outputs:?}");
            g.all_arrive(outputs, true, None);
        }
    }
}

/// What was set at an input node read asynchronously and waits for a section arrives, once, where
/// a switch changes that section's nodes, and so does what is set after it.
#[test]
fn what_an_input_gave_a_section_goes_on_where_a_switch_changes_its_nodes() {
    for extra in ["a", "z"] {
        let mut pipeline = growing(extra);
        pipeline.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
        mr_testing::edge_mut(&mut pipeline, "d.out", "p.x").from = mr_testing::end("k");
        let mut g = Giving::new(&pipeline);
        let element = mr_core::InputElement::of("Steps", &[]);
        let mut expected = 0;
        for on in [true, false, true] {
            let mut set = |g: &mut Giving| (0..5).map(|_| {
                g.p.set_input("k", &element, vec![1]).unwrap();
                expected += 1;
                g.p.next_values().unwrap()[0].words[0]
            }).last().unwrap();
            let before = set(&mut g);
            g.switch("shine", on);
            set(&mut g);
            assert!(before < expected, "{extra}: none of the {before} steps waited");
            let (start, mut more) = (Instant::now(), 3);
            while more > 0 {
                let got = g.p.next_values().unwrap()[0].words[0];
                assert!(got <= expected, "{extra}: {got} steps arrived of {expected}");
                assert!(start.elapsed() < Duration::from_secs(20), "{extra}: {got} steps arrived, not all of {expected}");
                more -= i32::from(got == expected);
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

/// An input node whose edge is made asynchronous while the pipeline's code runs is a section of its
/// own, started with the value the pipeline's text gives it: that value arrives, once.
#[test]
fn an_input_made_a_section_as_the_pipeline_runs_gives_its_stated_value_once() {
    for extra in ["a", "z"] {
        let mut pipeline = growing(extra);
        pipeline.inputs.push(mr_testing::input_instance("k", "Steps", &[("step", 1.0)]));
        let edge = mr_testing::edge_mut(&mut pipeline, "d.out", "p.x");
        (edge.from, edge.timing) = (mr_testing::end("k"), Timing::default());
        let mut g = Giving::new(&pipeline);
        // What arrived once `least` did, some runs later.
        let settled = |g: &mut Giving, least: u32| {
            let (start, mut more) = (Instant::now(), 5);
            loop {
                let got = g.p.next_values().unwrap()[0].words[0];
                more -= i32::from(got >= least);
                if more == 0 {
                    return got;
                }
                assert!(start.elapsed() < Duration::from_secs(20), "{extra}: {got} steps arrived, not {least}");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        assert_eq!(settled(&mut g, 1), 1, "{extra}");
        mr_testing::edge_mut(&mut pipeline, "k", "p.x").timing = Timing::asynchronous();
        assert_eq!(hand(&mut g.p, &pipeline), Ok(()), "{extra}");
        assert_eq!(settled(&mut g, 2), 2, "{extra}");
    }
}

/// A pipeline kept from before the caller's section gave anything takes over what it gives by now.
#[test]
fn a_switch_back_goes_on_with_what_the_callers_part_gave_since() {
    let mut g = Giving::new(&given_steps(Planted::RelaysShown, false));
    g.run(&BOTH);
    g.switch("gleam", true);
    g.run(&BOTH);
    g.switch("shine", true);
    let from = g.given;
    assert_eq!(g.all_arrive(&BOTH, false, Some(from))[2], 101);
    g.ahead(&BOTH);
    g.switch("gleam", false);
    assert_eq!(g.all_arrive(&BOTH, false, Some(from))[2], 1);
}

/// The steps waiting for a producer arrive each once as an edge is observed, as it is no longer,
/// and as fewer outputs are asked for, then all.
#[test]
fn what_waits_for_a_producer_goes_on_as_observed_and_narrowed() {
    let pipeline = given_steps(Planted::RelaysMore, true);
    let edge = pipeline.edges.iter().position(|e| e.from.instance == "one").expect("the edge from `one`");
    let mut g = Giving::new(&pipeline);
    g.all_arrive(&BOTH, true, Some(0));
    for (name, outputs) in [(Some("seen"), &["out", "steps", "seen"][..]), (None, &BOTH[..])] {
        g.ahead(if name.is_some() { &BOTH } else { &["out", "steps", "seen"] });
        g.p.observe(edge, name).unwrap();
        g.all_arrive(outputs, true, Some(0));
    }
    for (asked, outputs) in [(Some(&["out"][..]), &["out"][..]), (None, &BOTH[..])] {
        let switches = g.p.asking().switches;
        g.ahead(if asked.is_some() { &BOTH } else { &["out"] });
        g.p.want_outputs(asked).unwrap();
        g.p.finish_builds();
        g.all_arrive(outputs, true, Some(0));
        assert_eq!(g.p.asking().switches, switches + 1);
    }
}

/// A section beside the caller's, `instances` and `edges` behind the switch `shine`: its node
/// instances `shown` each read asynchronously by the caller's section, whose outputs of those names
/// are of one run.
fn beside_shown(instances: &[(&str, &str)], edges: &[(&str, &str, char)], shown: &[&str]) -> BuiltPipeline {
    let ids: Vec<String> = shown.iter().flat_map(|s| [format!("{s}_seen"), format!("{s}_all")]).collect();
    let outs: Vec<[String; 4]> = shown.iter().map(|s| [format!("{s}.out"), format!("{s}_seen.x"), format!("{s}_seen.out"), format!("{s}_all.out")]).collect();
    let (mut instances, mut edges) = (instances.to_vec(), edges.to_vec());
    let mut before = "one.out";
    let sums: Vec<[String; 2]> = shown.iter().map(|s| [format!("{s}_all.x"), format!("{s}_all.last")]).collect();
    for ((id, out), sum) in ids.chunks(2).zip(&outs).zip(&sums) {
        instances.extend([(&*id[0], "hands_later"), (&*id[1], "trails")]);
        edges.extend([(&*out[0], &*out[1], '~'), (&*out[2], &*sum[0], ' '), (before, &*sum[1], ' ')]);
        before = &out[3];
    }
    let mut g = behind_shine(&instances, &edges, before);
    g.outputs.extend(shown.iter().map(|s| (s.to_string(), mr_testing::end(&format!("{s}_seen.out")))));
    g
}

/// The next run's first words of the outputs `shown`, past the first output; 0 where none came.
fn run_shown(p: &mut CompiledPipeline) -> Vec<u32> {
    p.next_values().unwrap().iter().skip(1).map(|o| o.words.first().copied().unwrap_or(0)).collect()
}

/// Holds that what each run of a section counting its runs gave arrives in the caller's section,
/// each once and in order, over every switch.
struct InOrder(Vec<u32>);

impl InOrder {
    /// `got`, that of one run: the count of each section, 0 where none arrived.
    fn takes(&mut self, got: &[u32], said: &str) {
        for (k, (last, &now)) in self.0.iter_mut().zip(got).enumerate() {
            assert!(now == 0 || now == *last + 1, "{said}: count {k} went on from {last} with {now}");
            *last = now.max(*last);
        }
    }
}

/// A section beside the caller's keeps its state and what waits, before it and behind it, where a
/// switch changes its nodes; what was made of what the switch made otherwise starts over, and that
/// alone.
#[test]
fn a_section_beside_keeps_all_but_what_is_made_of_what_a_switch_changes() {
    let lib = planted_library();
    // `n` counts the section's runs, `kept` the steps set at `k`; `history` sums what `again` makes
    // of `n` with `more`, a node of the section with `shine` alone.
    let g = beside_shown(
        &[("n", "counting"), ("kept", "adds_by"), ("again", "shines"), ("more", "ten"), ("history", "trails")],
        &[
            ("k", "kept.c", '~'), ("n.out", "kept.x", ' '), ("n.out", "again.x", ' '), ("more.out", "again.glow", ' '), ("v", "again.view", ' '),
            ("again.out", "history.x", ' '), ("history.out", "history.last", '<'),
        ],
        &["n", "kept", "history"],
    );
    let mut g = g;
    g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
    let mut p = in_turns(&g, &lib);
    let element = mr_core::InputElement::of("Steps", &[]);
    let (mut order, mut set, mut kept, mut sum, mut glow) = (InOrder(vec![0]), 0, 0, 0, 0);
    for on in [0.0, 1.0, 0.0, 1.0] {
        let said = format!("switched to {on}");
        // Set with no run between: it waits for the section as the switch is made.
        for _ in 0..3 {
            p.set_input("k", &element, vec![1]).unwrap();
            set += 1;
        }
        p.finish_preparing().unwrap();
        p.set_knob("v", "shine", on).unwrap();
        assert_eq!(p.switching().unwrap().waiting, None);
        assert_eq!(p.restarted(), Vec::<String>::new(), "{said}: state filled by `k` started over");
        let now = if on == 1.0 { 10 } else { 0 };
        let mut over = now == glow;
        for run in 0..8 {
            let got = run_shown(&mut p);
            order.takes(&got[..1], &said);
            let [n, k, history] = got[..] else { panic!("{got:?}") };
            if n == 0 {
                continue;
            }
            assert!(k >= kept && k <= set, "{said}: {k} steps of {set}, {kept} before");
            kept = k;
            if !over && history == n + now {
                (over, sum) = (true, 0);
            }
            sum += n + if over { now } else { glow };
            assert_eq!(history, sum, "{said}, run {run}: the history at {n}");
        }
        assert!(over, "{said}: the history never started over");
        assert_eq!(kept, set, "{said}: steps lost");
        glow = now;
    }
}

/// A value set at an input node read asynchronously alone is held where a switch has the caller's
/// part read it at once too.
#[test]
fn what_an_input_holds_goes_on_where_a_switch_reads_it_at_once() {
    let lib = planted_library();
    let instances = [("asks", "hands_later"), ("own", "shines")];
    let mut g = behind_shine(&instances, &[("k", "asks.x", '~'), ("one.out", "own.x", ' '), ("k", "own.glow", ' '), ("v", "own.view", ' ')], "own.out");
    g.inputs.push(mr_testing::input_instance("k", "Words", &[]));
    g.outputs.push(("asked".into(), mr_testing::end("asks.out")));
    let mut p = in_turns(&g, &lib);
    p.set_input("k", &mr_core::InputElement::of("Words", &[]), vec![5]).unwrap();
    for _ in 0..2 {
        assert_eq!(switched_to(&mut p, 0.0).last(), Some(&1));
        assert_eq!(switched_to(&mut p, 1.0).last(), Some(&6));
    }
}

/// A switch joining two sections, or one to the caller's section, and one parting them again: state
/// goes with its node, what waits on an edge between them, before them or behind them arrives,
/// each value once, and what is made of what the switch changed starts over alone.
#[test]
fn state_and_what_waits_go_with_their_nodes_where_a_switch_joins_sections_or_parts_them() {
    let lib = planted_library();
    // `a` and `b` count the runs of a section each. `joins`, of the section of `a`, reads `b` with
    // `shine` alone. `kept_a` and `kept_b` count the steps set at `k`, `across` those `b`'s section
    // gives with each run, over an edge between the two.
    let instances = [
        ("a", "counting"), ("b", "counting"), ("joins", "shines"), ("kept_a", "adds_by"), ("kept_b", "adds_by"), ("steps", "striding"), ("with", "adds_beside"),
        ("across", "adds_by"), ("history", "trails"),
    ];
    let edges = [
        ("a.out", "joins.x", ' '), ("b.out", "joins.glow", ' '), ("v", "joins.view", ' '), ("joins.out", "history.x", ' '), ("history.out", "history.last", '<'),
        ("k", "kept_a.c", '~'), ("a.out", "kept_a.x", ' '), ("k", "kept_b.c", '~'), ("b.out", "kept_b.x", ' '),
        ("steps.out", "with.c", ' '), ("b.out", "with.x", ' '), ("steps.out", "across.c", '~'), ("a.out", "across.x", ' '),
    ];
    for callers in [false, true] {
        let mut g = beside_shown(&instances, &edges, &["a", "b", "kept_a", "kept_b", "with", "across", "history"]);
        if callers {
            // `a`'s section is the caller's section.
            g.edges.iter_mut().filter(|e| e.to.instance == "a_seen").for_each(|e| e.timing = Timing::default());
        }
        g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
        let mut p = in_turns(&g, &lib);
        let element = mr_core::InputElement::of("Steps", &[]);
        let (mut order, mut set, mut last) = (InOrder(vec![0; 2]), 0, vec![0; 7]);
        for (k, on) in [0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0].into_iter().enumerate() {
            let said = format!("the caller's {callers}, switch {k} to {on}");
            for _ in 0..3 {
                p.set_input("k", &element, vec![1]).unwrap();
                set += 1;
            }
            p.finish_preparing().unwrap();
            p.set_knob("v", "shine", on).unwrap();
            assert_eq!(p.switching().unwrap().waiting, None);
            assert_eq!(p.restarted(), Vec::<String>::new(), "{said}: state filled by `k` started over");
            let mut over = k == 0;
            // An odd number of runs one time, an even the other: what waits differs.
            for run in 0..9 + k % 2 {
                let got = run_shown(&mut p);
                // Of one run in one section, a value joined late is held where none came.
                order.takes(&got.iter().zip(&last).take(2).map(|(&g, &l)| if g == l { 0 } else { g }).collect::<Vec<_>>(), &format!("{said}, run {run}"));
                for at in 2..6 {
                    assert!(got[at] == 0 || got[at] >= last[at], "{said}, run {run}: {got:?} after {last:?}");
                }
                over |= got[6] != 0 && got[6] < last[6];
                last = last.iter().zip(&got).enumerate().map(|(at, (&l, &g))| if g == 0 { l } else if at == 6 { g } else { l.max(g) }).collect();
            }
            assert!(over, "{said}: the history never started over: {last:?}");
            assert_eq!(last[2..4], [set, set], "{said}: the steps set, by section");
            let [with, across] = last[4..6] else { unreachable!() };
            assert_eq!(with, last[1], "{said}: one step a run of `b`");
            assert!(across <= with && across + 4 >= with, "{said}: {across} steps crossed of {with}");
        }
    }
}

/// A switch joining two sections that hold other untaken changes of one input, the one not asked
/// for more of them, and one parting them again, at once or once they ran: each state takes each
/// change once, and none starts over.
#[test]
fn sections_holding_other_changes_of_one_input_take_each_once_joined_or_parted() {
    let lib = planted_library();
    let instances = [("a", "counting"), ("b", "counting"), ("joins", "shines"), ("kept_a", "adds_by"), ("kept_b", "adds_by")];
    let edges = [
        ("a.out", "joins.x", ' '), ("b.out", "joins.glow", ' '), ("v", "joins.view", ' '),
        ("k", "kept_a.c", '~'), ("a.out", "kept_a.x", ' '), ("k", "kept_b.c", '~'), ("b.out", "kept_b.x", ' '),
    ];
    let mut g = beside_shown(&instances, &edges, &["kept_a", "kept_b", "joins"]);
    g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
    let element = mr_core::InputElement::of("Steps", &[]);
    for (asked, parted_at_once, runs) in [("kept_a", false, 0), ("kept_b", false, 1), ("kept_a", true, 1), ("kept_b", true, 2)] {
        let mut p = in_turns(&g, &lib);
        let (mut set, mut last) = (0, [0; 2]);
        let mut give = |p: &mut CompiledPipeline, n: u32| {
            p.set_input("k", &element, vec![1; n as usize]).unwrap();
            set += n;
            set
        };
        let switch = |p: &mut CompiledPipeline, on: f64| {
            p.finish_preparing().unwrap();
            p.set_knob("v", "shine", on).unwrap();
            assert_eq!(p.switching().unwrap().waiting, None);
        };
        run_shown(&mut p);
        for round in 0..4 {
            let said = format!("{asked} asked for alone, parted at once {parted_at_once}, {runs} runs, round {round}");
            // The one asked for takes the first, the other neither.
            p.want_outputs(Some(&[asked])).unwrap();
            give(&mut p, 2);
            (0..6).for_each(|_| _ = p.next_values().unwrap());
            let all = give(&mut p, 3);
            (0..runs).for_each(|_| _ = p.next_values().unwrap());
            switch(&mut p, 1.0);
            if parted_at_once {
                switch(&mut p, 0.0);
            }
            p.want_outputs(None).unwrap();
            for run in 0..10 {
                assert_eq!(p.restarted(), Vec::<String>::new(), "{said}, run {run}: started over");
                for (last, now) in last.iter_mut().zip(&run_shown(&mut p)) {
                    assert!(*now == 0 || (*last..=all).contains(now), "{said}, run {run}: {now} after {last} of {all}");
                    *last = (*last).max(*now);
                }
            }
            assert_eq!(last, [all; 2], "{said}: the steps set, by section");
            if !parted_at_once {
                switch(&mut p, 0.0);
            }
        }
    }
}

/// A switch joining two sections of which one alone was reached by what an earlier change of the
/// pipeline made otherwise: the state made since goes on, taking nothing made before, and the
/// other's starts over, taking all that was made since.
#[test]
fn a_section_reached_by_a_switch_goes_on_joined_to_one_not_reached() {
    let lib = planted_library();
    // Of a section each: a history of what `source` hands on, and the sum of the steps `relay` does.
    // `both` joins the two with `shine`.
    let instances = [
        ("source", "hands"), ("strides", "striding"), ("others", "striding"), ("relay", "relays"), ("both", "shines"),
        ("history_a", "trails_later"), ("history_b", "trails_later"), ("sum_a", "adds_by"), ("sum_b", "adds_by"),
    ];
    let edges = [
        ("one.out", "source.x", ' '), ("strides.out", "relay.x", '~'),
        ("source.out", "history_a.x", '~'), ("history_a.out", "history_a.last", '<'), ("relay.out", "sum_a.c", '~'), ("history_a.out", "sum_a.x", ' '),
        ("source.out", "history_b.x", '~'), ("history_b.out", "history_b.last", '<'), ("relay.out", "sum_b.c", '~'), ("history_b.out", "sum_b.x", ' '),
        ("history_a.out", "both.x", ' '), ("history_b.out", "both.glow", ' '), ("v", "both.view", ' '),
    ];
    let g = beside_shown(&instances, &edges, &["history_a", "sum_a", "history_b", "sum_b", "both"]);
    let mut otherwise = g.clone();
    for (to, from) in [("source", "ten"), ("relay", "others")] {
        otherwise.edges.iter_mut().filter(|e| e.to.instance == to).for_each(|e| e.from.instance = from.into());
    }
    for (reached, ours, others) in [(["history_a", "sum_a"], [0, 1], [2, 3]), (["history_b", "sum_b"], [2, 3], [0, 1])] {
        for runs in 6..10 {
            let said = format!("{} reached, {runs} runs", reached[0]);
            let mut p = in_turns(&g, &lib);
            let given = |p: &mut CompiledPipeline| -> Vec<u32> {
                let given = p.next_values().unwrap();
                let first = |of: &str| given.iter().find(|o| o.name == of).and_then(|o| o.words.first().copied()).unwrap_or(0);
                ["history_a", "sum_a", "history_b", "sum_b"].map(first).to_vec()
            };
            (0..8).for_each(|_| _ = given(&mut p));
            p.want_outputs(Some(&reached)).unwrap();
            (0..4).for_each(|_| _ = given(&mut p));
            hand(&mut p, &otherwise).unwrap();
            let mut last = [0; 2];
            for _ in 0..runs {
                let got = given(&mut p);
                last = [0, 1].map(|k| if got[ours[k]] == 0 { last[k] } else { got[ours[k]] });
            }
            assert!(last[0] >= 20 && last[0] % 10 == 0 && last[1] > 0, "{said}: not reached: {last:?}");
            p.finish_preparing().unwrap();
            p.set_knob("v", "shine", 1.0).unwrap();
            assert_eq!(p.switching().unwrap().waiting, None);
            p.want_outputs(None).unwrap();
            let mut seen = vec![];
            for _ in 0..14 {
                let got = given(&mut p);
                seen.push(got.clone());
                let now = ours.map(|k| got[k]);
                assert!(now[0] == 0 || now[0] == last[0] || now[0] == last[0] + 10, "{said}: a history made since, after {last:?}: {seen:?}");
                assert!(now[1] == 0 || now[1] >= last[1], "{said}: a sum made since, after {last:?}: {seen:?}");
                last = [0, 1].map(|k| last[k].max(now[k]));
            }
            let end = seen.last().unwrap();
            assert!(end[others[0]] >= 40 && end[others[0]] % 10 == 0, "{said}: the other's history: {seen:?}");
            assert_eq!(end[ours[1]], end[others[1]], "{said}: each step made since, by state: {seen:?}");
        }
    }
}

/// A planted value answered back: what a planted storage holds; and what is asked of it, a state.
struct Loaded(Vec<u32>);
struct Wished(Vec<u32>);

/// `stored`, each word one element on a device too.
fn on_device_too(stored: Stored) -> Stored {
    static TYPES: std::sync::OnceLock<[mr_core::ApiType; 1]> = std::sync::OnceLock::new();
    Stored { types: TYPES.get_or_init(|| [mr_core::ApiType { api: apis().1, name: "u32", decls: "" }]), ..stored }
}

fn loaded(name: &'static str) -> Port {
    let up = |v: &Value| v.downcast_ref::<Loaded>().expect("what is held").0.clone();
    Port::of::<Loaded>(name).stored(on_device_too(Stored::new(1, up, |w, _, _| Box::new(Loaded(w.to_vec()))))).back(|role| wished(mr_core::Role::name(role)))
}

fn wished(name: &'static str) -> Port {
    let up = |v: &Value| v.downcast_ref::<Wished>().expect("a wish").0.clone();
    let newest = |all: &[&[u32]], into: &mut Vec<u32>| into.extend(all.iter().rfind(|w| !w.is_empty()).copied().unwrap_or_default());
    Port::of::<Wished>(name).stored(on_device_too(Stored::new(1, up, |w, _, _| Box::new(Wished(w.to_vec()))))).changes(newest).together(mr_core::end_to_end)
}

/// Gives how many steps its input `c` gave so far, its state, and the wish it heard last.
#[derive(Default)]
struct Loading(u32, u32);
impl DynInstance for Loading {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += io.read::<Steps>(In::c).0.len() as u32;
        let heard = io.read_value(In::wanted).and_then(|v| v.downcast_ref::<Wished>().expect("a wish").0.first().copied());
        self.1 = heard.unwrap_or(self.1);
        io.write(Out::out, Loaded(vec![self.0, self.1]));
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0, self.1]]
    }
}

/// Gives what it took and its input `glow` where made with `shine`; wishes for one more than that.
struct Wishing(bool);
impl DynInstance for Wishing {
    fn call(&mut self, _: usize, io: &mut Io) {
        let glow = if self.0 { first(io, In::glow) } else { 0 };
        let took = io.read::<Loaded>(In::r#in).0.clone();
        io.write(Out::out, Words([took, vec![glow]].concat()));
        io.write(Out::wish, Wished(vec![glow + 1]));
    }
}

/// `lib` with the planted storage `loads` and its receiver `wishes`, which `shine` makes otherwise.
fn answered_back(mut lib: Library) -> Library {
    let wishes = || {
        let f = FEATURES[0];
        let some = mr_core::Choice::new::<Wishing>(mr_core::strategy::STRATEGY, "some", &[], ());
        let inputs = vec![
            loaded("in").strategies([some]), words("glow").only_with(f),
            planted::sight::sight("view", apis().0, apis().1).reads(f.name),
        ];
        let mut run = once("wish", &[0, 1]);
        run.writes.push(Out::wish.write(mr_core::Out::One));
        let new = mr_core::instance_maker(move |k| Box::new(Wishing(k.with(f.name))));
        Node { inputs, outputs: vec![words("out"), wished("wish").says("in")], functions: vec![run], doc: "A planted part.", ..Node::new(new) }
    };
    let loads = || {
        let mut run = once("load", &[0, 1]);
        run.reads.push(Read::State);
        run.writes.push(Write::State);
        let new = mr_core::instance_maker(|_| Box::new(Loading::default()));
        Node { inputs: vec![steps("c"), wished("wanted").hears("out")], outputs: vec![loaded("out")], functions: vec![run], doc: "A planted part.", ..Node::new(new) }
    };
    lib.nodes_mut().extend([("wishes", mr_core::node_maker(wishes)), ("loads", mr_core::node_maker(loads))]);
    lib
}

/// A switch making what reads a storage otherwise, and with it what is asked of the storage, leaves
/// what the storage loaded as it is, nothing to be given again: what is asked goes back and is not
/// made of the picture. So it is read in its own run or by a section of its own.
#[test]
fn a_switch_behind_a_storage_leaves_what_it_loaded() {
    let lib = answered_back(planted_library());
    let element = mr_core::InputElement::of("Steps", &[]);
    for apart in [' ', '~'] {
        let mut g = behind_shine(&[("loads", "loads"), ("wishes", "wishes")], &[("k", "loads.c", ' '), ("loads.out", "wishes.in", apart), ("ten.out", "wishes.glow", ' '), ("v", "wishes.view", ' ')], "wishes.out");
        g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
        let mut p = in_turns(&g, &lib);
        p.set_input("k", &element, vec![1; 5]).unwrap();
        let run = |p: &mut CompiledPipeline| p.next_values().unwrap()[0].words.clone();
        (0..8).for_each(|_| _ = run(&mut p));
        for on in [1.0, 0.0, 1.0] {
            p.finish_preparing().unwrap();
            p.set_knob("v", "shine", on).unwrap();
            assert_eq!(p.switching().unwrap().waiting, None);
            let glow = 10 * on as u32;
            let mut given = vec![];
            for _ in 0..12 {
                assert_eq!(p.restarted(), Vec::<String>::new(), "{apart:?}, to {on}: {given:?}");
                given.push(run(&mut p));
            }
            assert!(given.iter().all(|g| g.len() < 3 || g[0] == 5), "{apart:?}, to {on}: what was loaded: {given:?}");
            assert!(given.iter().any(|g| g[..] == [5, glow + 1, glow]), "{apart:?}, to {on}: the storage hears what is asked now: {given:?}");
        }
    }
}

/// A source and its receiver, on the host or on a device: a hundred and what it hears is wanted,
/// where it hears, telling 7; what it took and a thousand times the sum of what it was told, its
/// state, wishing for one more than it took by a function of its own.
struct Hearing(bool);
impl DynInstance for Hearing {
    fn call(&mut self, f: usize, io: &mut Io) {
        let wanted = if self.0 { io.read_value(In::wanted) } else { None };
        let heard = wanted.and_then(|v| v.downcast_ref::<Wished>().expect("a wish").0.first().copied());
        match f {
            0 => io.write(Out::out, Loaded(vec![100 + heard.unwrap_or(0)])),
            _ => io.write(Out::tells, Wished(vec![7])),
        }
    }
}
#[derive(Default)]
struct OneMore(u32, u64);
impl DynInstance for OneMore {
    fn call(&mut self, f: usize, io: &mut Io) {
        let took = io.read::<Loaded>(In::r#in).0[0];
        if f == 1 {
            return io.write(Out::wish, Wished(vec![took + 1]));
        }
        let told = io.read_value(In::told).and_then(|v| v.downcast_ref::<Wished>().expect("what is told").0.first().copied());
        (self.0, self.1) = (self.0 + told.unwrap_or(0), self.1 + 1);
        io.write(Out::out, vec![1000 * self.0 + took]);
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0]]
    }
    fn words_version(&self) -> u64 {
        self.1
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        (self.0, self.1) = (words[0][0], self.1 + 1);
    }
}

/// The library with [`Hearing`], a node hearing nothing in its place, and [`OneMore`].
fn hearing() -> Library {
    let both = |name, reads: &[usize], to: Out| FnDecl { writes: vec![to.write(mr_core::Out::One)], apis: vec![apis().0, apis().1], ..once(name, reads) };
    let hears = move || Node {
        inputs: vec![wished("wanted").hears("out")],
        outputs: vec![loaded("out"), wished("tells").says("out")],
        functions: vec![both("give", &[0], Out::out), both("tell", &[0], Out::tells)],
        code: vec![(apis().1, "fn $self.give() -> u32 { return 100u + $any.wanted(0u); }\nfn $self.tell() -> u32 { return 7u; }\n")],
        doc: "A planted part.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Hearing(true))))
    };
    let deaf = move || Node {
        outputs: vec![loaded("out")],
        functions: vec![both("give", &[], Out::out)],
        code: vec![(apis().1, "fn $self.give() -> u32 { return 100u; }\n")],
        doc: "A planted part.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Hearing(false))))
    };
    let wants = move || {
        let mut take = both("take", &[0, 1], Out::out);
        take.reads.push(Read::State);
        take.writes.push(Write::State);
        let some = mr_core::Choice::new::<OneMore>(mr_core::strategy::STRATEGY, "some", &[], ());
        let code = "@group(0) @binding($bind.0) var<storage, read_write> $self.told: array<u32>;\n\
             fn $self.take() -> u32 { $self.told[0] += $any.told(0u); return 1000u * $self.told[0] + $any.in(0u); }\n\
             fn $self.wish() -> u32 { return $any.in(0u) + 1u; }\n";
        Node {
            inputs: vec![loaded("in").strategies([some]), wished("told").hears("in")],
            outputs: vec![planted::list("out", apis()), wished("wish").says("in")],
            functions: vec![take, both("wish", &[0], Out::wish)],
            code: vec![(apis().1, code)],
            doc: "A planted part.",
            ..Node::new(mr_core::instance_maker(|_| Box::new(OneMore::default())))
        }
    };
    let mut lib = planted_library();
    lib.nodes_mut().extend([
        ("hears", mr_core::node_maker(hears)),
        ("deaf", mr_core::node_maker(deaf)),
        ("wants", mr_core::node_maker(wants)),
    ]);
    lib
}

/// A receiver switched while it runs from what hears nothing to a source hearing what it wants, and
/// back, more than once, gives in every run what its pipeline compiled so gives, wherever the two
/// run.
#[test]
fn a_source_switched_to_hears_as_compiled_with_it() {
    let lib = hearing();
    for gpu in [false, true] {
        let read = |from: &str| {
            let mut g = mr_testing::wired(&[(from, from), ("wants", "wants")], &[(&format!("{from}.out"), "wants.in")], |g| mr_testing::show(g, "out", "wants.out"));
            if gpu {
                g.topology.units.push(mr_core::UnitSpec::on("gpu", &["gpu"]));
                g.instances.iter_mut().for_each(|n| n.unit = Some("gpu".into()));
            }
            g
        };
        let given = |p: &mut CompiledPipeline| -> Vec<u32> { (0..4).map(|_| shown(p)[0].1).collect() };
        let Some(mut fresh) = mr_testing::made(&read("hears"), &lib, options()) else {
            eprintln!("no device: skipped");
            continue;
        };
        let (alone, unheard) = (given(&mut fresh), [100; 4]);
        assert_eq!(alone, [7100, 14201, 21302, 28403], "gpu {gpu}");
        let mut p = compiled(&read("deaf"), &lib).unwrap();
        assert_eq!(given(&mut p), unheard, "gpu {gpu}");
        for turn in 0..2 {
            hand(&mut p, &read("hears")).unwrap();
            assert_eq!(given(&mut p), alone, "gpu {gpu}, turn {turn}: to the source that hears");
            hand(&mut p, &read("deaf")).unwrap();
            assert_eq!(given(&mut p), unheard, "gpu {gpu}, turn {turn}: and back");
        }
    }
}

/// An input node a pipeline handed brings gives the value its text states to the state it brings
/// with it, once, as where the pipeline is compiled alone.
#[test]
fn an_input_a_pipeline_handed_brings_gives_its_stated_value() {
    let lib = planted_library();
    let mut g = summed();
    let mut p = compiled(&g, &lib).unwrap();
    shown(&mut p);
    g.inputs.push(mr_testing::input_instance("k", "Steps", &[("step", 1.0)]));
    g.instances.push(mr_testing::instance_of("adds", "adds_beside"));
    g.edges.extend([mr_testing::link("k", "adds.c"), mr_testing::link("one.out", "adds.x")]);
    mr_testing::show(&mut g, "added", "adds.out");
    let added = |p: &mut CompiledPipeline| -> Vec<u32> { (0..3).map(|_| shown(p).into_iter().find(|o| o.0 == "added").unwrap().1).collect() };
    assert_eq!(added(&mut compiled(&g, &lib).unwrap()), [1; 3]);
    hand(&mut p, &g).unwrap();
    assert_eq!(added(&mut p), [1; 3]);
}

#[test]
fn the_set_refuses_what_cannot_be_switched_by_name() {
    let lib = planted_library();
    // Two of the three features' nodes: `glint` is supported by nothing.
    let e = refused(&planted_pipeline(2, &[true, false, false], &["gleam", "glint"]), &lib);
    assert!(holds(&e, Why::Unsupported, "v", "`glint` of the switchable set cannot be switched on"), "{e:?}");
    assert!(!e.iter().any(|e| e.reason.starts_with("`gleam`")), "{e:?}");
    let e = refused(&planted_pipeline(3, &[true, false, false], &["sparkle"]), &lib);
    assert!(holds(&e, Why::Unknown, "v", "`switchable.sparkle`"), "{e:?}");
    let mut g = planted_pipeline(3, &[true, false, false], &[]);
    set_field(&mut g, "v", "switchable.shine", Some(2.0));
    let e = refused(&g, &lib);
    assert!(holds(&e, Why::Value, "v", "`switchable.shine`"), "{e:?}");
    let mut p = compiled(&planted_pipeline(3, &[true, false, false], &["shine"]), &lib).unwrap();
    let e = p.set_knob("v", "shine", 0.5).expect_err("refused");
    assert!(e.contains("1 (on) or 0, not 0.5"), "{e}");
}

#[test]
fn no_set_prepares_nothing() {
    let lib = planted_library();
    let mut p = compiled(&planted_pipeline(3, &[true, false, false], &[]), &lib).unwrap();
    assert_eq!(p.switching(), None);
    p.finish_preparing().unwrap();
    assert_eq!(value(&mut p), 11);
    // Not in a set, a feature's knob switches nothing at run time, as before.
    let mut g = planted_pipeline(3, &[true, false, false], &["shine"]);
    set_field(&mut g, "v", "switchable.shine", Some(0.0));
    assert_eq!(compiled(&g, &lib).unwrap().switching(), None);
}

// ---- A view's knob of the system itself.

/// The knob switched.
const SKIP: &str = mr_core::compile::SKIP_UNCHANGED.name;

/// A view read by nothing; a constant tallied twice over, read late and tallied again; a constant
/// tallied in a producer's section that counts its runs beside it, so has a next value whenever one
/// is wanted, and read asynchronously; a producer's count read so: its tallies counted from `tag`
/// on.
fn tallied(tag: usize) -> BuiltPipeline {
    built(|s| {
        s.input("Vec<Sight<0>>").named("v");
        let tally = |name: Planted, k: usize| s.add(name).knob("tag", (tag + k) as f64);
        let (first, here) = (tally(Planted::Tallies, 0).named("first"), tally(Planted::Tallies, 0).named("here"));
        let (late, there) = (tally(Planted::Tallies, 0).named("late"), tally(Planted::Tallies, 1).named("there"));
        first.read(In::x, s.add(Planted::Ten).named("ten").out(Out::out));
        here.read(In::x, first.out(Out::out));
        late.read(In::x, here.out(Out::out)).late();
        s.output(late.out(Out::out)).named("late");
        there.read(In::x, s.add(Planted::One).named("one").out(Out::out));
        let runs = s.add(Planted::Trails).named("runs");
        runs.read(In::x, there.out(Out::out));
        runs.read(In::last, s.add(Planted::Counting).named("beside").out(Out::out));
        for (name, from) in [("made", runs.out(Out::out)), ("counted", s.add(Planted::Counting).named("counting").out(Out::out))] {
            let n = tally(Planted::TalliesLater, 2).named(name);
            n.read(In::x, from).asynchronous();
            s.output(n.out(Out::out)).named(&format!("{name}_there"));
        }
    })
}

/// Skipping what did not change, switched off and on while the pipeline runs: each run gives what
/// that run of a pipeline never switched gives (late values, a producer's state and what waits
/// for the caller's section among it). Off, every function of the caller's section and of a
/// producer runs in every run of its part; on, once more, and then only where something changed.
#[test]
fn a_knob_of_the_system_is_switched_in_every_part_and_changes_no_value() {
    let lib = planted_library();
    let options = Options { deterministic: true, merge: Merge::Off, ..options() };
    let made = |tag| CompiledPipeline::compile_with(&tallied(tag), &lib, options).unwrap_or_else(|e| panic!("{}", mr_core::compile::said(&e)));
    let (mut still, mut switched) = (made(0), made(3));
    let calls = |k: usize| CALLS[3 + k].load(Ordering::SeqCst);
    let runs = |still: &mut CompiledPipeline, switched: &mut CompiledPipeline, n: u64| {
        let before = [calls(0), calls(1)];
        for _ in 0..n {
            assert_eq!(switched.next_values().unwrap(), still.next_values().unwrap());
        }
        [calls(0) - before[0], calls(1) - before[1]]
    };
    runs(&mut still, &mut switched, 4);
    let on = runs(&mut still, &mut switched, 6);
    assert_eq!(on, [12, 0], "on: the late value's writer and reader alone, which the counts do not reach");
    switched.set_knob("v", SKIP, 0.0).unwrap();
    assert_eq!(runs(&mut still, &mut switched, 6), [18, 6], "off: each function in each run of its part");
    assert_eq!(switched.ran().len(), switched.calls().len());
    switched.set_knob("v", SKIP, 1.0).unwrap();
    assert_eq!(runs(&mut still, &mut switched, 1), [3, 1], "on: the first run runs everything");
    assert_eq!(runs(&mut still, &mut switched, 6), on);
}

/// Set off, it stays off over a switch of the set and an observation, and on again reaches the
/// pipeline they made; no knob of it makes a pipeline.
#[test]
fn a_knob_of_the_system_stays_as_set_over_a_switch() {
    let lib = planted_library();
    let mut p = compiled(&planted_pipeline(3, &[true, false, false], &["gleam"]), &lib).unwrap();
    p.finish_preparing().unwrap();
    let steady = |p: &mut CompiledPipeline| {
        value(p);
        value(p);
        (p.ran().len(), p.calls().len())
    };
    assert_eq!(steady(&mut p).0, 0);
    p.set_knob("v", SKIP, 0.0).unwrap();
    assert_eq!(p.switching().unwrap().compiled, 2, "nothing compiled for it");
    let (ran, calls) = steady(&mut p);
    assert_eq!(ran, calls);
    p.set_knob("v", "gleam", 1.0).unwrap();
    assert_eq!(p.switching().unwrap().waiting, None);
    let (ran, calls) = steady(&mut p);
    assert_eq!(ran, calls);
    p.observe(0, Some("seen")).unwrap();
    let (ran, calls) = steady(&mut p);
    assert_eq!(ran, calls);
    p.set_knob("v", SKIP, 1.0).unwrap();
    assert_eq!(steady(&mut p).0, 0);
}

// ---- Another pipeline handed to a running pipeline's code.

/// Runs `p` `n` times, its input `k` given whole, `all` steps, wherever it is asked for, but the first
/// `late` runs, which leave the asking unheard; the first word of each output of the last run.
fn answering(p: &mut CompiledPipeline, (late, n): (usize, usize), all: usize) -> Vec<u32> {
    let mut last = vec![];
    for run in 0..n {
        if run >= late && p.restarted().contains(&"k".to_string()) {
            p.set_input("k", &mr_core::InputElement::of("Steps", &[]), vec![1; all]).unwrap();
        }
        last = p.next_values().unwrap().iter().map(|o| o.words.first().copied().unwrap_or(0)).collect();
    }
    last
}

/// State that starts over as the first value made since a switch arrives holds each change once,
/// whatever that value is: a change, or the input whole, given because the switch started another
/// state over at once. The part between, which the switch makes otherwise, starts fresh or goes on;
/// the state is the caller's or a producer's.
#[test]
fn state_started_over_by_a_value_arriving_counts_the_input_given_whole_once() {
    let lib = planted_library();
    let element = mr_core::InputElement::of("Steps", &[]);
    let mut wrong = vec![];
    for (fresh, shown) in [(true, "stays.out"), (true, "after.out"), (false, "stays.out"), (false, "after.out")] {
        let mut edges = vec![
            ("k", "p.x", '~'), ("v", "p.view", ' '), ("p.out", "stays.c", '~'), ("shines.out", "stays.x", '~'), ("stays.out", "after.x", '~'),
            ("k", "beside.c", '~'), ("shines.out", "beside.x", ' '), ("made.out", "p.glow", ' '),
        ];
        edges.retain(|e| shown == "after.out" || e.1 != "after.x");
        let mut instances = vec![("p", "relays_glowing"), ("made", "ten"), ("stays", "adds_by"), ("after", "hands_later"), ("beside", "adds_by")];
        instances.retain(|n| shown == "after.out" || n.0 != "after");
        let mut g = behind_shine(&instances, &edges, shown);
        g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
        g.outputs.push(("beside".into(), mr_testing::end("beside.out")));
        if !fresh {
            // What `p` adds with `shine` is shown: made before too, in the part `p` is in, the caller's.
            g.outputs.push(("made".into(), mr_testing::end("made.out")));
        }
        for runs in 0..5 {
            let mut p = begun(&g, &lib);
            p.set_input("k", &element, vec![1; 3]).unwrap();
            assert_eq!(answering(&mut p, (0, 12), 3)[..2], [3, 3]);
            p.set_input("k", &element, vec![1; 2]).unwrap();
            answering(&mut p, (0, runs), 5);
            p.set_knob("v", "shine", 1.0).unwrap();
            assert_eq!(p.switching().unwrap().waiting, None);
            let got = answering(&mut p, (0, 16), 5);
            if got[0] != 5 {
                wrong.push(format!("fresh {fresh}, {shown}, switched {runs} runs after a change: {got:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "not 5:\n{}", wrong.join("\n"));
}

/// State begun again takes no change its input still held when it began, where a run comes before
/// the input is given whole, as a producer's on another thread may: the input in the state's own
/// part or in one before it, the caller's or a producer's. State going on beside it takes it.
#[test]
fn state_begun_again_takes_no_change_its_input_still_held() {
    let lib = planted_library();
    let element = mr_core::InputElement::of("Steps", &[]);
    let mut wrong = vec![];
    for (first, second, shown) in [
        (' ', ' ', "stays.out"), (' ', '<', "stays.out"), (' ', '~', "stays.out"), ('~', ' ', "stays.out"), ('~', '~', "stays.out"),
        (' ', ' ', "after.out"), (' ', '<', "after.out"), (' ', '~', "after.out"), ('~', ' ', "after.out"), ('~', '~', "after.out"),
    ] {
        for goes in [false, true] {
            // `q` in the part of `k` where `first` is none: a node handing on, `passes` reading in its part.
            let q = if first == '~' { "relays" } else { "passes" };
            let mut edges = vec![("k", "q.x", first), ("q.out", "stays.c", second), ("one.out", "stays.x", ' ')];
            let mut instances = vec![("q", q), ("stays", "adds_by")];
            if shown == "after.out" {
                instances.push(("after", "hands_later"));
                edges.push(("stays.out", "after.x", '~'));
            }
            if goes {
                instances.push(("goes", "adds_by"));
                edges.extend([("q.out", "goes.c", second), ("one.out", "goes.x", ' ')]);
            }
            let mut g = behind_shine(&instances, &edges, shown);
            g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
            if goes {
                g.outputs.push(("goes".into(), mr_testing::end("goes.out")));
            }
            for runs in 0..2 {
                for late in 0..3 {
                    let mut p = in_turns(&g, &lib);
                    p.set_input("k", &element, vec![1; 3]).unwrap();
                    assert_eq!(answering(&mut p, (0, 8), 3)[0], 3);
                    p.set_input("k", &element, vec![1; 2]).unwrap();
                    answering(&mut p, (0, runs), 5);
                    p.set_knob("stays", "by", 1.0).unwrap();
                    let got = answering(&mut p, (late, 14), 5);
                    // Where no run came between, what is given whole stands in the change's place.
                    let on = !goes || got[1] == 3 + 2 + 5 || late == 0 && runs == 0 && got[1] == 3 + 5;
                    if got[0] != 5 || !on {
                        wrong.push(format!("{first:?} {second:?}, {shown}, going on beside: {goes}, {runs} runs after a change, given whole {late} runs later: {got:?}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "not 5, or 10 beside:\n{}", wrong.join("\n"));
}

/// What is given whole stands in the place of a change its input still held, also where a knob set on
/// another node of the input's part, a producer's, came between.
#[test]
fn an_input_given_whole_replaces_what_its_part_took_before_its_run() {
    let lib = planted_library();
    let edges = [
        ("k", "goes.c", ' '), ("tallies.out", "goes.x", ' '), ("goes.out", "after.x", '~'), ("one.out", "tallies.x", '~'), ("k", "q.x", ' '), ("q.out", "stays.c", '~'), ("one.out", "stays.x", ' '),
    ];
    let mut g = behind_shine(&[("goes", "adds_by"), ("tallies", "tallies_later"), ("q", "passes"), ("stays", "adds_by"), ("after", "hands_later")], &edges, "stays.out");
    g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
    g.outputs.push(("goes".into(), mr_testing::end("after.out")));
    let mut p = in_turns(&g, &lib);
    let element = mr_core::InputElement::of("Steps", &[]);
    p.set_input("k", &element, vec![1; 3]).unwrap();
    assert_eq!(answering(&mut p, (0, 12), 3), [3, 3]);
    p.set_input("k", &element, vec![1; 2]).unwrap();
    p.set_knob("stays", "by", 1.0).unwrap();
    p.set_knob("tallies", "tag", 1.0).unwrap();
    assert_eq!(answering(&mut p, (0, 12), 5), [5, 3 + 5]);
}

/// State begun again takes of a node joining two ways from its input only what came the way nothing
/// was left out of: a change that waited on the longer is none for it, though the input given
/// whole came the shorter in the same run. State going on beside it, reading the same node, takes both.
#[test]
fn state_begun_again_takes_what_is_heard_of_a_node_reading_a_change_left_out_too() {
    let lib = planted_library();
    let element = mr_core::InputElement::of("Steps", &[]);
    let mut wrong = vec![];
    for (long, on, goes) in [
        ('~', ' ', false), ('<', ' ', false), ('~', ' ', true), ('<', ' ', true), ('~', '<', false), ('<', '<', true), ('~', '~', false), ('<', '~', true), ('~', '~', true),
    ] {
        let mut edges = vec![("k", "q.x", ' '), ("q.out", "m.x", long), ("k", "m.y", ' '), ("m.out", "stays.c", on), ("one.out", "stays.x", ' ')];
        let mut instances = vec![("q", "passes"), ("m", "merges"), ("stays", "adds_by")];
        if goes {
            instances.push(("goes", "adds_by"));
            edges.extend([("m.out", "goes.c", on), ("one.out", "goes.x", ' ')]);
        }
        let mut g = behind_shine(&instances, &edges, "stays.out");
        g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
        if goes {
            g.outputs.push(("goes".into(), mr_testing::end("goes.out")));
        }
        for runs in 0..3 {
            for late in 0..2 {
                let mut p = in_turns(&g, &lib);
                p.set_input("k", &element, vec![1; 3]).unwrap();
                assert_eq!(answering(&mut p, (0, 8), 3)[0], 2 * 3);
                p.set_input("k", &element, vec![1; 2]).unwrap();
                answering(&mut p, (0, runs), 5);
                p.set_knob("stays", "by", 1.0).unwrap();
                let got = answering(&mut p, (late, 14), 5);
                let on_as_before = !goes || got[1] == 2 * (3 + 2 + 5) || late == 0 && runs == 0 && got[1] == 2 * (3 + 5);
                if got[0] != 2 * 5 || !on_as_before {
                    wrong.push(format!("the longer way {long:?}, then {on:?}, going on beside: {goes}, {runs} runs after a change, given whole {late} runs later: {got:?}"));
                }
                // Begun again a second time, what was given whole may still wait at the node itself.
                p.set_input("k", &element, vec![1; 2]).unwrap();
                answering(&mut p, (0, runs), 7);
                p.set_knob("stays", "by", 2.0).unwrap();
                answering(&mut p, (0, late + 1), 7);
                p.set_knob("stays", "by", 3.0).unwrap();
                let got = answering(&mut p, (0, 14), 7);
                if got[0] != 2 * 7 {
                    wrong.push(format!("the longer way {long:?}, then {on:?}, going on beside: {goes}, begun again twice, {runs} runs after a change and {} later: {got:?}", late + 1));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "not 10, or 20 beside:\n{}", wrong.join("\n"));
}

/// `from` into a history over its own output, node instance `id` ([`Trailing`]): the sum so far.
fn trailing(g: &mut BuiltPipeline, id: &str, from: &str) {
    g.instances.push(mr_testing::instance_of(id, "trails"));
    let mut late = mr_testing::link(&format!("{id}.out"), &format!("{id}.last"));
    late.timing = Timing::Late;
    g.edges.extend([mr_testing::link(from, &format!("{id}.x")), late]);
}

/// Hands `p` `g`, which takes over at once.
fn hand(p: &mut CompiledPipeline, g: &BuiltPipeline) -> Result<(), String> {
    p.take_pipeline(g);
    p.finish_builds();
    p.took_pipeline().expect("compiled")
}

/// The first word of each output of the next run, by name.
fn shown(p: &mut CompiledPipeline) -> Vec<(String, u32)> {
    p.next_values().unwrap().into_iter().map(|o| (o.name.clone(), o.words[0])).collect()
}

/// The sum of the words of node instances `a` and `b`, shown as `all`: what makes them is of one
/// part.
fn joined(g: &mut BuiltPipeline, a: &str, b: &str) {
    g.instances.push(mr_testing::instance_of("all", "trails"));
    g.edges.extend([mr_testing::link(a, "all.x"), mr_testing::link(b, "all.last")]);
    mr_testing::show(g, "all", "all.out");
}

/// `one` summed over the runs, shown as `out`.
fn summed() -> BuiltPipeline {
    let mut g = mr_testing::wired(&[("one", "one")], &[], |g| mr_testing::show(g, "out", "sum.out"));
    trailing(&mut g, "sum", "one.out");
    g
}

/// [`summed`], its sum refined by a node of its own history, which takes the output's name; the
/// sum itself shown as `bare`.
fn refined() -> BuiltPipeline {
    let mut g = summed();
    trailing(&mut g, "after", "sum.out");
    g.outputs = vec![("out".into(), mr_testing::end("after.out")), ("bare".into(), mr_testing::end("sum.out"))];
    g
}

/// A node added behind a running history, taking its output's name, and taken away again: the
/// history's next value is that of an undisturbed run each time, where a pipeline's code made anew
/// of the pipeline begins at the first.
#[test]
fn a_pipeline_handed_goes_on_with_the_histories_running() {
    let lib = planted_library();
    let of = |named: &[(&str, u32)]| named.iter().map(|(n, v)| (n.to_string(), *v)).collect::<Vec<_>>();
    let mut p = CompiledPipeline::compile_with(&summed(), &lib, options()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut run = 0;
    let mut taken = |p: &mut CompiledPipeline, g: &BuiltPipeline| {
        p.take_pipeline(g);
        loop {
            let now = shown(p);
            run += 1;
            match p.took_pipeline() {
                Some(took) => return (took.map(|()| now).unwrap(), run),
                // It runs on as it was until the other is ready.
                None => assert_eq!(now.iter().map(|o| &o.0[..]).collect::<Vec<_>>(), if g.instances.len() == 3 { vec!["out"] } else { vec!["out", "bare"] }),
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    let (now, k) = taken(&mut p, &refined());
    assert_eq!(now, of(&[("out", k), ("bare", k)]), "the first run of the node instance added");
    assert_eq!(p.restarted(), Vec::<String>::new());
    assert!(!p.switched(), "nothing was made otherwise");
    let (now, k) = taken(&mut p, &summed());
    assert_eq!(now, of(&[("out", k)]), "the node instance taken away");
    assert_eq!(shown(&mut compiled(&refined(), &lib).unwrap()), of(&[("out", 1), ("bare", 1)]));
}

/// Open functions of a planted number.
type Asked = std::sync::Arc<dyn Fn(u32) -> u32 + Send + Sync>;

/// How often it ran, its state, made natively: its open function adds that to a number.
#[derive(Default)]
struct Ticking(u32);
impl DynInstance for Ticking {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            self.0 += 1;
            return;
        }
        let n = self.0;
        io.write::<Asked>(Out::f, std::sync::Arc::new(move |x: u32| x + n));
    }
    fn words_version(&self) -> u64 {
        self.0.into()
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0]]
    }
}

/// The sum of its two lists' first numbers; `beside` is read, so what makes it is of its part.
struct Piling;
impl DynInstance for Piling {
    fn call(&mut self, _: usize, io: &mut Io) {
        let of = |input| io.read::<Vec<u32>>(input).first().copied().unwrap_or(0);
        let sum = of(In::x) + of(In::last);
        io.write(Out::out, vec![sum]);
    }
}

/// The planted library with [`Ticking`], its type's empty value giving 7 for every number; what calls
/// it for 0, in code holding words alone; and [`Piling`].
fn ticked() -> Library {
    static CODE: std::sync::OnceLock<[(&'static str, &'static str); 1]> = std::sync::OnceLock::new();
    fn port(name: &'static str) -> Port {
        let code = CODE.get_or_init(|| [(apis().1, "fn $self.value.f(x: u32) -> u32 { return 7u; }\n")]);
        Port::of::<Asked>(name).functions(const { &[EdgeFn::closure("f", &[("x", passed::COUNT)], passed::COUNT)] }).empty(mr_core::Empty { native: || Box::new(std::sync::Arc::new(|_: u32| 7u32) as Asked), code, offers: &[] })
    }
    let ticks = || {
        let tick = FnDecl { reads: vec![Read::State], writes: vec![Write::State], pure: false, ..once("tick", &[]) };
        let open = FnDecl {
            reads: vec![Read::State],
            writes: vec![Write::Output { port: 0, how: mr_core::Out::Callable }],
            apis: vec![apis().0, apis().1],
            ..FnDecl::new("f", Domain::Open)
        };
        let code = "@group(0) @binding($bind.0) var<storage, read_write> $self.count: array<u32>;\n\
             fn $self.f.f(x: u32) -> u32 { return x + $self.count[0]; }\n";
        let new = mr_core::instance_maker(|_| Box::new(Ticking::default()));
        Node { outputs: vec![port("f")], functions: vec![tick, open], code: vec![(apis().1, code)], doc: "A planted part.", ..Node::new(new) }
    };
    let asks = || {
        let run = FnDecl { reads: vec![Read::Input { input: 0, how: Access::Calls }], apis: vec![apis().1], ..once("run", &[]) };
        let new = mr_core::instance_maker(|_| Box::new(Constant(0)));
        let code = vec![(apis().1, "fn $self.run() -> u32 { return $f.f(0u); }\n")];
        Node { inputs: vec![port("f")], outputs: vec![planted::list("out", apis())], functions: vec![run], code, doc: "A planted part.", ..Node::new(new) }
    };
    let piles = || {
        let inputs = vec![planted::list("x", apis()), planted::list("last", apis()), words("beside")];
        let new = mr_core::instance_maker(|_| Box::new(Piling));
        Node { inputs, outputs: vec![planted::list("out", apis())], functions: vec![once("pile", &[0, 1, 2])], doc: "A planted part.", ..Node::new(new) }
    };
    let mut lib = planted_library();
    lib.nodes_mut().extend([
        ("ticks", mr_core::node_maker(ticks)),
        ("asks", mr_core::node_maker(asks)),
        ("piles", mr_core::node_maker(piles)),
    ]);
    lib
}

/// A node a pipeline handed brings holds nothing yet: a late edge of its open functions gives the
/// type's empty value in the first run, as where the pipeline is compiled alone, not what the
/// functions are over the state the node was made with; a history of it goes on right.
#[test]
fn a_node_a_pipeline_handed_brings_reads_the_empty_value_late_at_first() {
    let lib = ticked();
    let mut g = summed();
    let gpu = mr_core::UnitSpec::on("gpu", &["gpu"]);
    g.topology.units.push(gpu);
    let before = g.clone();
    g.instances.extend([("ticks", "ticks"), ("asks", "asks"), ("pile", "piles")].map(|(id, c)| mr_testing::instance_of(id, c)));
    mr_testing::instance_mut(&mut g, "asks").unit = Some("gpu".into());
    let edges = [("ticks.f", "asks.f"), ("asks.out", "pile.x"), ("pile.out", "pile.last"), ("sum.out", "pile.beside")];
    let mut edges = edges.map(|(a, b)| mr_testing::link(a, b));
    (edges[0].timing, edges[2].timing) = (Timing::Late, Timing::Late);
    g.edges.extend(edges);
    mr_testing::show(&mut g, "piled", "pile.out");
    let Some(mut fresh) = mr_testing::made(&g, &lib, options()) else {
        eprintln!("no device: skipped");
        return;
    };
    let mut p = compiled(&before, &lib).unwrap();
    shown(&mut p);
    hand(&mut p, &g).unwrap();
    let piled = |p: &mut CompiledPipeline| -> Vec<u32> { (0..3).map(|_| shown(p).into_iter().find(|o| o.0 == "piled").unwrap().1).collect() };
    let alone = piled(&mut fresh);
    assert_eq!(alone, [7, 7 + 1, 7 + 1 + 2]);
    assert_eq!(piled(&mut p), alone);
}

/// Only the outputs asked for of the pipeline handed are computed and given, one it alone has
/// among them, asked for once it is handed.
#[test]
fn the_outputs_asked_for_are_those_of_the_pipeline_handed() {
    let lib = planted_library();
    let mut p = CompiledPipeline::compile_with(&summed(), &lib, options()).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(p.want_outputs(Some(&["bare"])).is_err());
    p.want_outputs(Some(&["out"])).unwrap();
    shown(&mut p);
    p.take_pipeline(&refined());
    p.want_outputs(Some(&["bare"])).unwrap();
    let mut runs = 1;
    loop {
        let now = shown(&mut p);
        runs += 1;
        if let Some(bare) = now.iter().find(|o| o.0 == "bare") {
            assert_eq!((bare.1, now.len()), (runs, 1));
            break;
        }
        assert!(runs < 100_000);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(p.took_pipeline(), Some(Ok(())));
}

/// What the pipeline handed makes otherwise starts over, with all made of it, and nothing else:
/// a node instance of another node, an edge from elsewhere, a knob said otherwise (its node
/// instance's state alone). State made of what stays goes on; the input filling state that begins
/// is named.
#[test]
fn a_pipeline_handed_starts_over_what_it_makes_otherwise() {
    let lib = planted_library();
    let mut g = summed();
    g.instances.push(mr_testing::instance_of("hundred", "hundred"));
    trailing(&mut g, "beside", "hundred.out");
    trailing(&mut g, "behind", "sum.out");
    mr_testing::show(&mut g, "beside", "beside.out");
    mr_testing::show(&mut g, "behind", "behind.out");
    joined(&mut g, "beside.out", "behind.out");
    let values = |p: &mut CompiledPipeline| shown(p).into_iter().filter(|o| o.0 != "all").map(|o| o.1).collect::<Vec<_>>();
    let mut p = compiled(&g, &lib).unwrap();
    assert_eq!([values(&mut p), values(&mut p)], [[1, 100, 1], [2, 200, 3]]);
    // Another node under the name.
    mr_testing::instance_mut(&mut g, "one").node = "ten".into();
    hand(&mut p, &g).unwrap();
    assert!(p.switched());
    assert_eq!([values(&mut p), values(&mut p)], [[10, 300, 10], [20, 400, 30]]);
    // Another edge into a node: what is before it goes on.
    mr_testing::edge_mut(&mut g, "sum.out", "behind.x").from = mr_testing::end("one.out");
    hand(&mut p, &g).unwrap();
    assert!(p.switched());
    assert_eq!([values(&mut p), values(&mut p)], [[30, 500, 10], [40, 600, 20]]);
    // The same again.
    hand(&mut p, &g).unwrap();
    assert!(!p.switched());
    assert_eq!(values(&mut p), [50, 700, 30]);

    // State filled by an input: the node there goes on, one added begins and is given it anew.
    let instances = [("one", "one"), ("adds", "adds"), ("pairs", "pairs")];
    let mut g = mr_testing::wired(&instances, &[("k", "adds.c"), ("adds.out", "pairs.z"), ("one.out", "pairs.x")], |g| {
        g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
        mr_testing::show(g, "out", "pairs.out");
    });
    let values = |p: &mut CompiledPipeline| p.next_values().unwrap()[0].words.to_vec();
    let give = |p: &mut CompiledPipeline, n: usize| p.set_input("k", &mr_core::InputElement::of("Steps", &[]), vec![1; n]).unwrap();
    let mut p = compiled(&g, &lib).unwrap();
    give(&mut p, 3);
    assert_eq!(values(&mut p), [3, 1]);
    g.instances.push(mr_testing::instance_of("more", "adds_beside"));
    g.edges.extend([mr_testing::link("k", "more.c"), mr_testing::link("one.out", "more.x")]);
    mr_testing::edge_mut(&mut g, "one.out", "pairs.x").from = mr_testing::end("more.out");
    hand(&mut p, &g).unwrap();
    assert_eq!(p.restarted(), ["k"]);
    give(&mut p, 2);
    assert_eq!(values(&mut p), [5, 2]);
}

/// A producer's section goes on with its state where the pipeline handed leaves its node instances
/// as they were, and with another node there it is that one's values that arrive.
#[test]
fn a_pipeline_handed_reaches_a_producers_part() {
    let lib = planted_library();
    let mut g = built(|s| {
        let n = s.add(Planted::TalliesLater).named("read").knob("tag", 2);
        n.read(In::x, s.add(Planted::Counting).named("made").out(Out::out)).asynchronous();
        s.output(n.out(Out::out)).named("out");
    });
    let mut p = compiled(&g, &lib).unwrap();
    let until = |p: &mut CompiledPipeline, name: &str, enough: &dyn Fn(u32) -> bool| {
        for _ in 0..100_000 {
            let out = p.next_values().unwrap();
            // Empty in a run in which none arrived.
            if let Some(&v) = out.iter().find(|o| o.name == name).and_then(|o| o.words.first()) && enough(v) {
                return v;
            }
        }
        panic!("`{name}`: no such value came")
    };
    let counted = until(&mut p, "out", &|v| v >= 5);
    trailing(&mut g, "after", "read.out");
    mr_testing::show(&mut g, "after", "after.out");
    hand(&mut p, &g).unwrap();
    let next = until(&mut p, "out", &|_| true);
    assert!(next > counted, "{next}: the producer began anew, at {counted} before");
    mr_testing::instance_mut(&mut g, "made").node = "thousand".into();
    hand(&mut p, &g).unwrap();
    assert_eq!(until(&mut p, "out", &|v| v == 1000), 1000);
}

/// What is set stays set over the pipeline handed: a knob, a feature switched, an input's value;
/// an input nothing was set at holds what the pipeline says now.
#[test]
fn what_is_set_stays_set_over_a_pipeline_handed() {
    let lib = planted_library();
    let mut g = planted_pipeline(2, &[true, false], &["shine"]);
    let mut p = compiled(&g, &lib).unwrap();
    p.finish_preparing().unwrap();
    assert_eq!(value(&mut p), 11);
    p.set_knob("v", "shine", 0.0).unwrap();
    assert_eq!(value(&mut p), 1);
    // The pipeline still says `shine` is on, and `gleam` is now switchable too.
    set_field(&mut g, "v", "switchable.gleam", Some(1.0));
    hand(&mut p, &g).unwrap();
    assert_eq!(value(&mut p), 1);
    p.finish_preparing().unwrap();
    p.set_knob("v", "gleam", 1.0).unwrap();
    assert_eq!((p.switching().unwrap().waiting, value(&mut p)), (None, 101));

    let lib = mr_parts::library();
    let (mut g, options) = (mr_testing::by_parts(&mr_testing::pipeline("spine prim=jittered_rays")), options());
    let mut cam = CompiledPipeline::compile_with(&g, &lib, options).unwrap_or_else(|e| panic!("{e:?}"));
    let size = |p: &mut CompiledPipeline| p.next_values().unwrap()[0].extent.unwrap();
    assert_eq!(size(&mut cam), [320, 200]);
    set_field(&mut g, "view", "w", Some(48.0));
    hand(&mut cam, &g).unwrap();
    assert_eq!(size(&mut cam), [48, 200], "as the pipeline says now");
    cam.set_input_field("view", "h", 20.0).unwrap();
    cam.set_knob("prim", "grid", 1.0).unwrap();
    let before = cam.next_values().unwrap();
    set_field(&mut g, "view", "h", Some(30.0));
    set_field(&mut g, "view", "w", Some(40.0));
    hand(&mut cam, &g).unwrap();
    assert_eq!(size(&mut cam), [40, 20], "the height as set");
    set_field(&mut g, "view", "w", Some(48.0));
    hand(&mut cam, &g).unwrap();
    assert!(cam.next_values().unwrap() == before, "the knob as set");
}

/// A knob set at a node the pipeline handed has not is forgotten with it: handed one of that name
/// later, it is as that pipeline says, on a pipeline's code and in what a renderer restarted sets
/// again.
#[test]
fn what_was_set_at_a_node_gone_is_forgotten() {
    let lib = planted_library();
    let mut g = built(|s| {
        s.output(s.add(Planted::Counting).named("one").out(Out::out)).named("out");
    });
    let without = g.clone();
    let tagged = |tag: f64| {
        let mut n = mr_testing::instance_of("read", "tallies_later");
        n.knobs.push(("tag".into(), tag));
        n
    };
    g.instances.push(tagged(2.0));
    g.edges.push(mr_testing::link("one.out", "read.x"));
    mr_testing::show(&mut g, "read", "read.out");
    let set = |p: &CompiledPipeline| p.knobs_set().to_vec();
    let mut p = compiled(&g, &lib).unwrap();
    p.set_knob("read", "tag", 3.0).unwrap();
    hand(&mut p, &g).unwrap();
    assert_eq!(set(&p), [("read".to_string(), "tag".to_string(), 3.0)], "kept while the node instance is there");
    hand(&mut p, &without).unwrap();
    hand(&mut p, &g).unwrap();
    assert_eq!(set(&p), []);

    use mr_core::{Isolated, RendererThread};
    let (first, own) = (g.clone(), lib.clone());
    let mut r = RendererThread::start("forgets", move || CompiledPipeline::compile_with(&first, &own, Options { deterministic: true, ..options() }));
    r.shoot(vec![("read".into(), "tag".into(), 3.0)], true).wait().unwrap();
    r.take_pipeline(&without).wait().unwrap().unwrap();
    assert_eq!(r.shoot(vec![], true).wait().unwrap().took, Some(Ok(())));
    assert_eq!(r.restart().wait().unwrap().refused, Vec::<String>::new());
}

/// What cannot take over is refused by [`CompiledPipeline::took_pipeline`], and the pipeline runs
/// on as it was: a pipeline refused itself, one of other units.
#[test]
fn a_pipeline_that_cannot_take_over_leaves_the_pipeline_running() {
    let lib = planted_library();
    let mut p = compiled(&summed(), &lib).unwrap();
    assert_eq!(value(&mut p), 1);
    let mut g = summed();
    mr_testing::instance_mut(&mut g, "one").node = "nothing".into();
    let e = hand(&mut p, &g).unwrap_err();
    assert!(e.contains("no node `nothing`"), "{e}");
    let mut g = summed();
    g.topology.units.push(mr_core::UnitSpec { name: "other".into(), ..Default::default() });
    let e = hand(&mut p, &g).unwrap_err();
    assert!(e.contains("other units"), "{e}");
    let mut g = refined();
    set_switchable_of_nothing(&mut g);
    let e = hand(&mut p, &g).unwrap_err();
    assert!(e.contains("states no feature `nothing`"), "{e}");
    assert_eq!(shown(&mut p), [("out".to_string(), 2)]);
    hand(&mut p, &refined()).unwrap();
    assert_eq!(value(&mut p), 3);
}

/// A pipeline's code that has failed takes no pipeline, not even one that would run: it says why it
/// failed, which stays its failure.
#[test]
fn a_pipeline_that_has_failed_takes_no_pipeline() {
    let mut g = summed();
    mr_testing::instance_mut(&mut g, "sum").node = "refuses".into();
    g.edges.retain(|e| e.timing != Timing::Late);
    let mut p = compiled(&g, &planted_library()).unwrap();
    let failure = p.next_values().expect_err("the node instance refuses").to_string();
    assert!(failure.contains("planted refusal"), "{failure}");
    assert_eq!(hand(&mut p, &summed()), Err(format!("the pipeline failed: {failure}")));
    assert_eq!(p.failure().map(|f| f.to_string()), Some(failure));
}

/// A view stating as switchable what its type does not.
fn set_switchable_of_nothing(g: &mut BuiltPipeline) {
    g.inputs.push(mr_testing::input_instance("v", "Vec<Sight<0>>", &[("switchable.nothing", 1.0)]));
}

/// One history started over begins as at the first run, and another, made of it, goes on; a
/// state of its own begins too, its input named; an input node and no node are refused.
#[test]
fn a_node_started_over_leaves_the_others_alone() {
    let lib = planted_library();
    let mut g = refined();
    g.inputs.push(mr_testing::input_instance("k", "Steps", &[]));
    for id in ["adds", "more"] {
        g.instances.push(mr_testing::instance_of(id, "adds_beside"));
        g.edges.extend([mr_testing::link("k", &format!("{id}.c")), mr_testing::link("one.out", &format!("{id}.x"))]);
        mr_testing::show(&mut g, id, &format!("{id}.out"));
    }
    let mut p = compiled(&g, &lib).unwrap();
    let given = |p: &mut CompiledPipeline, n: usize| {
        p.set_input("k", &mr_core::InputElement::of("Steps", &[]), vec![1; n]).unwrap();
        shown(p).into_iter().map(|o| o.1).collect::<Vec<_>>()
    };
    assert_eq!([given(&mut p, 3), given(&mut p, 0)], [[1, 1, 3, 3], [3, 2, 3, 3]]);
    p.start_over("sum").unwrap();
    assert_eq!(given(&mut p, 0), [4, 1, 3, 3], "`sum` from 1, what is made of it on from 3");
    p.start_over("after").unwrap();
    assert_eq!(given(&mut p, 0), [2, 2, 3, 3]);
    assert_eq!(p.restarted(), Vec::<String>::new());
    p.start_over("adds").unwrap();
    assert_eq!(p.restarted(), ["k"]);
    assert_eq!(given(&mut p, 1), [5, 3, 1, 4]);
    for (instance, why) in [("k", "the system's own"), ("nobody", "no node instance")] {
        let e = p.start_over(instance).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
}

/// A history of the spine's picture is put behind it while it runs, on a device it did not run on
/// before where one opens: the world is not given again. Started over, its next run is the
/// picture as it is.
#[test]
fn a_history_of_the_picture_is_put_behind_a_running_spine() {
    let lib = mr_parts::library();
    for gpu in [false, true] {
        let mut g = spine(1.0, false);
        // Another picture each run, so a history kept shows in it.
        mr_testing::instance_mut(&mut g, "prim").node = "jittered_rays".into();
        if gpu {
            // The unit is there, nothing on it.
            mr_testing::on_gpu(&mut g, |n| n.id == "shade");
            mr_testing::instance_mut(&mut g, "shade").unit = None;
        }
        let mut p = fed(&g, &lib);
        let mut plain = fed(&g, &lib);
        for _ in 0..2 {
            assert!(p.run_once().unwrap() == plain.run_once().unwrap());
        }
        let from = g.outputs[0].1.to_string();
        let mut history = mr_testing::instance_of("history", "temporal_accumulate");
        history.knobs.push(("weight".into(), 0.25));
        history.unit = gpu.then(|| g.topology.units[0].name.clone());
        g.instances.push(history);
        let mut last = mr_testing::link("history.colour", "history.last");
        last.timing = Timing::Late;
        g.edges.extend([mr_testing::link(&from, "history.colour"), mr_testing::link("view", "history.view"), last]);
        g.outputs = vec![("image".into(), mr_testing::end("history.colour")), ("bare".into(), mr_testing::end(&from))];
        p.compiled.take_pipeline(&g);
        p.compiled.finish_builds();
        match p.compiled.took_pipeline().unwrap() {
            Err(e) if gpu && CompiledPipeline::compile_with(&g, &lib, options()).is_err_and(|e| mr_testing::unopened(&e)) => {
                eprintln!("SKIPPED: {e}");
                continue;
            }
            took => took.unwrap(),
        }
        // The history, new, reads the view.
        assert_eq!(p.compiled.restarted(), ["view"], "the world is given again");
        for (k, over) in [false, false, true, false].into_iter().enumerate() {
            if over {
                p.compiled.start_over("history").unwrap();
                assert_eq!(p.compiled.restarted(), ["view"]);
            }
            let (out, bare) = (p.run_once().unwrap(), plain.run_once().unwrap());
            assert!(out[1].words == bare[0].words, "gpu {gpu}, run {k}: the spine did not go on");
            assert_eq!(out[0].words == bare[0].words, k == 0 || over, "gpu {gpu}, run {k}: the history");
        }
    }
}

/// A node with no code where it stands is refused only while something reads what it makes: lit,
/// everything on the GPU, the bounced light, which has code on the CPU alone, stands in the way of
/// nothing while bounces are off, nor with bounces and no lighting: the shading reads it with both.
/// Asked for as the pipeline runs, or as a member of its switchable set, they are refused naming
/// the node and the two features, and the pipeline runs on as it did.
#[test]
fn a_node_that_cannot_run_where_it_stands_is_refused_only_with_the_feature_using_it() {
    let lib = mr_parts::library();
    let mut g = mr_testing::by_parts(&mr_testing::pipeline("spine"));
    set_field(&mut g, "view", "lighting", Some(1.0));
    mr_testing::on_gpu(&mut g, |_| true);
    let mut off = g.clone();
    // The same, the node nothing reads where it could run.
    mr_testing::instance_mut(&mut off, "arriving").unit = None;
    let made = |g: &BuiltPipeline| mr_testing::made(g, &lib, options());
    let (Some(compiled_pipeline), Some(plain)) = (made(&g), made(&off)) else {
        eprintln!("SKIPPED: no GPU opens");
        return;
    };
    let [mut p, mut plain] = [compiled_pipeline, plain].map(|p| {
        let mut fed = mr_testing::Running::by_parts(p, 0.0);
        mr_parts::set_size(&mut fed.compiled, SIZE).unwrap();
        fed
    });
    let named = |e: &str| {
        assert!(e.contains("arriving") && e.contains("it runs for the features `bounces` and `lighting` alone"), "{e}");
        assert!(!e.contains("openness"), "{e}");
    };
    assert!(all_runs(&mut p, 2) == all_runs(&mut plain, 2), "bounces off");
    let mut on = g.clone();
    set_field(&mut on, "view", "bounces", Some(1.0));
    named(&hand(&mut p.compiled, &on).unwrap_err());
    assert!(all_runs(&mut p, 2) == all_runs(&mut plain, 2), "after the refusal");
    let mut unlit = on.clone();
    set_field(&mut unlit, "view", "lighting", None);
    assert!(made(&unlit).is_some(), "bounces without lighting");
    set_field(&mut g, "view", "switchable.bounces", Some(1.0));
    let e = refused(&g, &lib);
    assert!(holds(&e, Why::Unfit, "view", "`bounces` of the switchable set cannot be switched on"), "{e:?}");
    named(&mr_core::compile::said(&e));
}

/// The shipped pipelines, and two of them with what features no shipped pipeline uses are read
/// through: the pictures' smaller copies, and the media where the shading asks for them. Each is given
/// its world by its parts.
fn pipelines() -> Vec<(String, BuiltPipeline)> {
    let (mut levels, mut between) = (mr_testing::unasked("textured view.footprint=1"), mr_testing::unasked("spine-lit-medium"));
    levels.instances.push(mr_testing::instance_of("levels", "picture_levels"));
    levels.edges.extend([mr_testing::link("world.pictures", "levels.pictures"), mr_testing::link("levels.levels", "shade.levels")]);
    let asked = [("walk.query", "shade.query"), ("view_reach.view_reach", "shade.view_reach"), ("media_reach.media_reach", "shade.media_reach"), ("world.transmission", "shade.transmission"), ("world.transmission", "share.transmission"), ("shafts.stretch", "shade.stretch")];
    between.edges.extend(asked.map(|(from, to)| mr_testing::link(from, to)));
    let shipped = mr_parts::pipelines().into_iter().map(|p| (p.name.to_string(), mr_testing::unasked(p.name)));
    shipped.chain([("textured with levels".into(), levels), ("spine-lit-medium between".into(), between)]).map(|(name, g)| (name, mr_testing::by_parts(&g))).collect()
}

/// The features a view can request, as its type declares them.
fn requestable(lib: &Library) -> &'static [&'static str] {
    mr_core::input::stored_type(lib, "camera data").unwrap().parts.expect("parts").stated
}

/// Every feature a view can request, set as a field of the view while its pipeline runs, is
/// switched as its knob switches it: the runs after are those of the pipeline compiled for the
/// request, and a history of the picture begins with them, holding nothing of the picture before.
/// Each in the smallest pipeline ([`pipelines`]) whose picture uses it and that can be switched
/// (one holding a state no other pipeline can take over refuses it as it is prepared): a few compilations per
/// feature.
#[test]
fn every_feature_a_view_requests_is_switched_by_its_field_as_compiled() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let all = requestable(&lib).iter().copied().collect();
    let mut pipelines = pipelines();
    pipelines.sort_by_key(|(_, g)| g.instances.len());
    // As the tests' world asks, then with all a pipeline supports.
    let made = [mr_testing::world_uses(), all].into_iter().flat_map(|uses| {
        pipelines.iter().map(|(n, g)| (n.clone(), with_history(mr_testing::asking(g, &uses).0))).collect::<Vec<_>>()
    });
    let made: Vec<(String, BuiltPipeline)> = made.collect();
    let (mut seen, mut without) = (vec![], vec![]);
    for &feature in requestable(&lib) {
        let asked = |g: &BuiltPipeline, on: f64| {
            let mut g = g.clone();
            set_field(&mut g, "view", feature, Some(on));
            g
        };
        let used = |g: &BuiltPipeline| mr_core::features::used(g, &lib, &g.outputs.iter().map(|o| o.1.clone()).collect::<Vec<_>>());
        let fits = |g: &BuiltPipeline| {
            g.inputs.iter().any(|i| i.name == "view")
                && used(&asked(g, 1.0)).is_some_and(|u| u.contains(&("view".into(), feature)))
                && used(&asked(g, 0.0)).is_some()
                && [0.0, 1.0].iter().all(|&on| compiled(&asked(g, on), &lib).is_ok())
        };
        let switching = made.iter().filter(|(_, g)| fits(g)).find_map(|(name, g)| {
            let mut set = asked(g, 1.0);
            set_field(&mut set, "view", &format!("switchable.{feature}"), Some(1.0));
            let mut tried = fed(&set, &lib);
            tried.run_once().unwrap();
            if let Err(e) = tried.compiled.finish_preparing() {
                assert!(e.contains("takes no words"), "{feature} in {name}: {e}");
                return None;
            }
            // What is ready is switched to.
            tried.compiled.set_input_field("view", feature, 0.0).unwrap_or_else(|e| panic!("{feature} in {name}: {e}"));
            Some((name, g, fed(&set, &lib)))
        });
        let Some((name, g, mut p)) = switching else {
            without.push(feature);
            continue;
        };
        let [off, on] = [0.0, 1.0].map(|on| {
            let mut p = fed(&asked(g, on), &lib);
            (0..6).map(|_| p.run_once().unwrap()[1].words.clone()).collect::<Vec<_>>()
        });
        for (k, (value, right)) in [(1.0, &on), (0.0, &off), (1.0, &on)].into_iter().enumerate() {
            if k > 0 {
                p.compiled.finish_preparing().unwrap();
                p.compiled.set_input_field("view", feature, value).unwrap();
                // A part the switch has read again across an asynchronous edge is not named by
                // `restarted`: all are given with it.
                p.hands_anew();
                let s = p.compiled.switching().unwrap();
                assert_eq!((s.present, s.waiting), (vec![value == 1.0], None), "{feature} in {name}");
            }
            for n in [2 * k, 2 * k + 1] {
                let out = p.run_once().unwrap();
                // A node the switch brings begins with its first run, one going on with the next.
                assert!([n, n % 2].iter().any(|&n| out[1].words == right[n]), "{feature} at {value} in {name}, run {n}: not as compiled");
                assert!(n % 2 == 1 || out[0].words == out[1].words, "{feature} at {value} in {name}: a history holds what was before");
            }
        }
        seen.push((feature, name.as_str(), on != off));
    }
    println!("{seen:?}");
    assert!(without.is_empty(), "no pipeline uses {without:?}");
    assert!(seen.iter().any(|s| s.0 == "textures" && s.2), "textures change nothing: {seen:?}");
}

/// What says it is ready is switched to: the spine, and the cells asked by the device's hardware,
/// whose query keeps its cells, though asked for other parts of a hit, as those are its words.
#[test]
fn what_is_prepared_of_a_shipped_pipeline_is_switched_to() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let mut wrong = vec![];
    for name in ["cells-hardware", "spine"] {
        for feature in ["lighting", "mesh_textures"] {
            let mut g = mr_testing::by_parts(&mr_testing::pipeline(name));
            set_field(&mut g, "view", feature, Some(0.0));
            set_field(&mut g, "view", &format!("switchable.{feature}"), Some(1.0));
            let mut p = fed(&g, &lib);
            p.run_once().unwrap();
            p.compiled.finish_preparing().unwrap();
            if let Err(e) = p.compiled.set_knob("view", feature, 1.0) {
                wrong.push(format!("{name}: {feature}: {e}"));
            }
            p.run_once().unwrap();
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A feature its view does not state as switchable is refused, named, whether set as the view's
/// knob or as its field, and the pipeline runs on as before: nothing set is passed over in silence.
#[test]
fn a_feature_outside_the_set_is_refused_as_a_field_too() {
    let lib = mr_parts::library();
    let mut p = fed(&spine(1.0, false), &lib);
    let before = all_runs(&mut p, 1);
    for &feature in requestable(&lib) {
        for value in [0.0, 1.0] {
            let said = [p.compiled.set_input_field("view", feature, value), p.compiled.set_knob("view", feature, value)];
            for e in said.map(Result::unwrap_err) {
                assert!(e.contains(&format!("`{feature}`")) && e.contains(&format!("switchable.{feature}")), "{e}");
            }
        }
    }
    assert!(p.compiled.set_input_field("view", "switchable.lighting", 1.0).is_err(), "the set is stated, not set");
    assert!(all_runs(&mut p, 1) == before, "a refusal changed the picture");
}

/// Set for a child run of [`a_process_ends_cleanly_right_after_its_pipeline_is_dropped`]: what is
/// being compiled as it drops its pipeline.
const DROPPED_CHILD: &str = "MR_SWITCHING_DROPPED_CHILD";

/// A pipeline's code on the GPU dropped while another is compiled beside it, for a switch, for a
/// pipeline handed or for the outputs asked for, the process ending at once: it ends as any does.
/// In processes of its own, several each, as one alone may end cleanly by chance.
#[test]
fn a_process_ends_cleanly_right_after_its_pipeline_is_dropped() {
    let this = mr_testing::test_name(module_path!(), "a_process_ends_cleanly_right_after_its_pipeline_is_dropped");
    let Ok(what) = std::env::var(DROPPED_CHILD) else {
        let mut unclean = vec![];
        for what in ["switch", "pipeline", "outputs"] {
            for k in 0..4 {
                let mut run = std::process::Command::new(std::env::current_exe().unwrap());
                run.args(["--exact", this.as_str(), "--nocapture", "--test-threads=1"]).env(DROPPED_CHILD, what).env_remove("MR_OPENS");
                let out = run.output().unwrap();
                let [said, wrong] = [&out.stdout, &out.stderr].map(|s| String::from_utf8_lossy(s).into_owned());
                if !out.status.success() || !said.contains("1 passed") {
                    unclean.push(format!("{what}, run {k}: {}: {said}{wrong}", out.status));
                } else if wrong.contains("SKIPPED") {
                    return eprintln!("{wrong}");
                }
            }
        }
        return assert!(unclean.is_empty(), "{} of 12:\n{}", unclean.len(), unclean.join("\n"));
    };
    let lib = mr_parts::library();
    let mut g = spine(1.0, what == "switch");
    mr_testing::all_on_gpu(&mut g);
    g.outputs.push(("again".into(), g.outputs[0].1.clone()));
    let Some(compiled_pipeline) = mr_testing::made(&g, &lib, Options { narrow_after: 0, ..options() }) else {
        return eprintln!("SKIPPED: no GPU opens");
    };
    let mut p = mr_testing::Running::by_parts(compiled_pipeline, 0.0);
    mr_parts::set_size(&mut p.compiled, SIZE).unwrap();
    match what.as_str() {
        "switch" => p.compiled.set_knob("view", "lighting", 0.0).unwrap(),
        "pipeline" => {
            set_field(&mut g, "view", "lighting", Some(0.0));
            p.compiled.take_pipeline(&g);
        }
        _ => {
            p.compiled.want_outputs(Some(&["again"])).unwrap();
            assert!(p.compiled.asking().waiting, "nothing is compiled for the outputs asked for");
        }
    }
    let begun = Instant::now();
    drop(p);
    eprintln!("{what}: dropped in {:?}", begun.elapsed());
}
