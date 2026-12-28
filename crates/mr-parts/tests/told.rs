//! A node inside a pipeline that keeps something and gives changes is told that a reader of it
//! begins over ([`mr_core::Anew`]), and gives again what holds: to that reader alone.
use mr_core::{Anew, CompiledPipeline, Library, Node, Options, Port, Stored, Timer, pipeline::{NodeInstance, Part as _, Pipeline}};
use mr_core::{InputRole as _, Role as _, pipeline::BuildsIn as _};
use mr_testing::built;
use std::time::{Duration, Instant};

mr_core::roles! { in { steps, changes, seen } out { out, steps, changes, held, state } }
mr_core::parts! { Planted { Steps = "steps", Ticks = "ticks", Sums = "sums", Passes = "passes", Untold = "untold", Maker = "maker", Source = "source_of", Keeps = "keeps", Shows = "shows" } }
impl mr_core::GivesEdge<{ Out::out as usize }> for Out {
    type Edge = Vec<u32>;
}
impl mr_core::GivesEdge<{ Out::steps as usize }> for Out {
    type Edge = Steps;
}
impl mr_core::TakesEdge<{ In::steps as usize }> for In {
    type Edge = Steps;
}

/// Numbers to be added to those before.
pub struct Steps(Vec<u32>);

fn steps(name: &'static str) -> Port {
    let words = |v: &mr_core::Value| v.downcast_ref::<Steps>().expect("steps").0.clone();
    Port::of::<Steps>(name).stored(Stored::new(1, words, |w, _, _| Box::new(Steps(w.to_vec())))).changes(mr_core::end_to_end)
}

fn numbers(name: &'static str) -> Port {
    let words = |v: &mr_core::Value| v.downcast_ref::<Vec<u32>>().expect("numbers").clone();
    Port::of::<Vec<u32>>(name).stored(Stored::new(1, words, |w, _, _| Box::new(w.to_vec())))
}

/// How many steps are given after the first, 100: 1 each.
const EDITS: u32 = 5;
/// What they come to.
const ALL: u32 = 100 + EDITS;

/// What is given in call `call`, from one.
fn step(call: u32) -> Vec<u32> {
    match call {
        1 => vec![100],
        c if c <= 1 + EDITS => vec![1],
        _ => vec![],
    }
}

/// Gives 100, then its edits, a call each, by its timer.
struct Stepping {
    calls: u32,
    given: u32,
}

#[mr_macros::functions]
impl Stepping {
    #[function(gives = Out::steps)]
    fn step(&mut self, timer: &Timer, anew: &Anew) -> Steps {
        if anew.is() {
            return Steps(vec![self.given]);
        }
        self.calls += 1;
        if self.calls <= EDITS {
            timer.after(0.002);
        }
        let now = step(self.calls);
        self.given += now.iter().sum::<u32>();
        Steps(now)
    }
}

/// The same, a step in every run.
struct Ticking {
    calls: u32,
    given: u32,
}

#[mr_macros::functions]
impl Ticking {
    #[function(gives = Out::steps)]
    fn tick(&mut self, anew: &Anew) -> Steps {
        if anew.is() {
            return Steps(vec![self.given]);
        }
        self.calls += 1;
        let now = step(self.calls);
        self.given += now.iter().sum::<u32>();
        Steps(now)
    }
}

/// Gives one step more in each call, and is told nothing of who reads it.
struct Untold(u32);

#[mr_macros::functions]
impl Untold {
    #[function(gives = Out::steps)]
    fn untold(&mut self) -> Steps {
        self.0 += 1;
        Steps(vec![self.0])
    }
}

/// The sum of the steps it was given.
#[derive(Default)]
struct Sums(u32);

#[mr_macros::functions]
impl Sums {
    #[function(gives = Out::out)]
    fn sum(&mut self, steps: &Steps) -> Vec<u32> {
        self.0 += steps.0.iter().sum::<u32>();
        vec![self.0]
    }
}

/// Hands steps on.
struct Passes;

#[mr_macros::functions]
impl Passes {
    #[function(gives = Out::steps)]
    fn pass(&self, steps: &Steps) -> Steps {
        Steps(steps.0.clone())
    }
}

impl mr_core::TakesEdge<{ In::seen as usize }> for In {
    type Edge = Vec<u32>;
}

/// Shows what it is given, reading steps beside it.
struct Shows;

#[mr_macros::functions]
impl Shows {
    #[function(gives = Out::out)]
    #[allow(clippy::ptr_arg)] // The edge type it reads.
    fn show(&self, steps: &Steps, seen: &Vec<u32>) -> Vec<u32> {
        let _ = steps;
        seen.clone()
    }
}

fn library() -> Library {
    let mut lib = mr_parts::library();
    let native = lib.native_apis()[0];
    let stepping = mr_core::node_maker(move || {
        let new = mr_core::instance_maker(|_| Box::new(Stepping { calls: 0, given: 0 }));
        Node { outputs: vec![steps("steps")], knobs: vec![mr_core::KnobDecl { name: "nothing", default: Some(9.0), ..Default::default() }], doc: "Steps by a timer.", ..Node::new(new) }.formed(Stepping::forms(), native, None)
    });
    let ticking = mr_core::node_maker(move || {
        let new = mr_core::instance_maker(|_| Box::new(Ticking { calls: 0, given: 0 }));
        Node { outputs: vec![steps("steps")], knobs: vec![mr_core::KnobDecl { name: "nothing", default: Some(9.0), ..Default::default() }], doc: "Steps, one a run.", ..Node::new(new) }.formed(Ticking::forms(), native, None)
    });
    let sums = mr_core::node_maker(move || {
        let new = mr_core::instance_maker(|_| Box::new(Sums::default()));
        Node { inputs: vec![steps("steps")], outputs: vec![numbers("out")], doc: "Sums.", ..Node::new(new) }.formed(Sums::forms(), native, None)
    });
    let passes = mr_core::node_maker(move || {
        let new = mr_core::instance_maker(|_| Box::new(Passes));
        Node { inputs: vec![steps("steps")], outputs: vec![steps("steps")], doc: "Passes.", ..Node::new(new) }.formed(Passes::forms(), native, None)
    });
    let untold = mr_core::node_maker(move || {
        let new = mr_core::instance_maker(|_| Box::new(Untold(0)));
        Node { outputs: vec![steps("steps")], doc: "Steps, told nothing.", ..Node::new(new) }.formed(Untold::forms(), native, None)
    });
    let shows = mr_core::node_maker(move || {
        let new = mr_core::instance_maker(|_| Box::new(Shows));
        Node { inputs: vec![steps("steps"), numbers("seen")], outputs: vec![numbers("out")], doc: "Shows.", ..Node::new(new) }.formed(Shows::forms(), native, None)
    });
    lib.nodes_mut().extend([("shows", shows), ("steps", stepping), ("ticks", ticking), ("sums", sums), ("passes", passes), ("untold", untold)]);
    lib
}

fn compiled(write: impl Fn(&Pipeline)) -> CompiledPipeline {
    CompiledPipeline::compile(&built(write), &library()).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The outputs of a run, by name.
fn shown(p: &mut CompiledPipeline) -> Vec<(String, u32)> {
    let mut all: Vec<_> = p.next_stored().unwrap_or_else(|f| panic!("{f}")).into_iter().map(|o| (o.0, o.1.iter().sum())).collect();
    all.sort();
    all
}

/// Every output comes to hold all steps, and goes on holding them; at no time more: none is given
/// twice. What was made before a state began over is shown until its section has begun it, however
/// late that is.
fn holds_all(p: &mut CompiledPipeline, what: &str) {
    for _ in 0..10 {
        shown(p);
        std::thread::sleep(Duration::from_millis(2));
    }
    let (began, mut held) = (Instant::now(), 0);
    while held < 15 {
        let now = shown(p);
        assert!(now.iter().all(|o| o.1 <= ALL), "{what}, given twice: {now:?}");
        held = if now.iter().all(|o| o.1 == ALL) { held + 1 } else { 0 };
        assert!(began.elapsed().as_secs() < 5, "{what}: {now:?}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// How an edge stands between a maker and its reader.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Ordinary,
    Late,
    Asynchronous,
    /// Asynchronous, and through a node holding nothing behind it.
    Through,
}
const WAYS: [Way; 4] = [Way::Ordinary, Way::Late, Way::Asynchronous, Way::Through];

fn summed<'s>(s: &'s Pipeline, from: NodeInstance<'s>, way: Way, name: &str) {
    let sums = s.add(Planted::Sums).named(name);
    let source = match way {
        Way::Through => {
            let passes = s.add(Planted::Passes).named(&format!("to_{name}"));
            passes.read(In::steps, from.out(Out::steps)).asynchronous();
            passes
        }
        _ => from,
    };
    let edge = sums.read(In::steps, source.out(Out::steps));
    match way {
        Way::Late => _ = edge.late(),
        Way::Asynchronous => _ = edge.asynchronous(),
        _ => {}
    }
    s.output(sums.out(Out::out)).named(&format!("of_{name}"));
}

/// Two readers of one maker, over each pair of edges.
fn pairs(mut each: impl FnMut(Planted, Way, Way)) {
    for maker in [Planted::Steps, Planted::Ticks] {
        for one in WAYS {
            for two in WAYS {
                each(maker, one, two);
            }
        }
    }
}

/// A reader started over holds what it did, its neighbour what it held, whichever edges they read
/// by, whether the maker waits for a call or gives in every run; also while steps are still given.
#[test]
fn a_reader_begun_over_is_given_all_and_no_other() {
    pairs(|maker, one, two| {
        let mut p = compiled(|s| {
            let from = s.add(maker).named("from");
            summed(s, from, one, "one");
            summed(s, from, two, "two");
        });
        let what = |then: &str| format!("{maker:?} {one:?} {two:?}: {then}");
        shown(&mut p);
        for name in ["one", "two", "one"] {
            p.start_over(name).unwrap();
            shown(&mut p);
        }
        holds_all(&mut p, &what("begun over while steps are given"));
        for name in ["one", "two"] {
            p.start_over(name).unwrap();
            holds_all(&mut p, &what(&format!("{name} begun over")));
        }
        ["one", "two"].iter().for_each(|n| p.start_over(n).unwrap());
        holds_all(&mut p, &what("both begun over"));
    });
}

/// A run says it is made of all that was given only once a reader begun over was given all again:
/// not while that waits for it, made as something new by a maker that was told. Runs in turns, so
/// that a value always waits for the run after the one it was made behind.
#[test]
fn a_run_is_not_made_of_all_while_a_reader_begun_over_lacks_it() {
    for maker in [Planted::Steps, Planted::Ticks] {
        for one in [Way::Ordinary, Way::Asynchronous, Way::Through] {
            let pipeline = built(|s| {
                let from = s.add(maker).named("from");
                summed(s, from, one, "one");
                summed(s, from, Way::Asynchronous, "two");
            });
            let options = Options { deterministic: true, ..Options::default() };
            let mut p = CompiledPipeline::compile_with(&pipeline, &library(), options).unwrap_or_else(|e| panic!("{e:?}"));
            holds_all(&mut p, &format!("{maker:?} {one:?}"));
            for name in ["one", "two"] {
                p.start_over(name).unwrap();
                let runs: Vec<_> = (0..20).map(|_| (shown(&mut p), p.holds_all())).collect();
                let whole: Vec<_> = runs.iter().filter(|r| r.1).collect();
                let all = whole.iter().all(|r| r.0.iter().all(|o| o.1 == ALL));
                assert!(all && !whole.is_empty(), "{maker:?} {one:?}: {name} begun over: {runs:?}");
            }
        }
    }
}

/// Also where it begins over before the first steps reach it, or while they are on their way: over
/// and over, as that falls between any two runs.
#[test]
fn a_reader_begun_over_as_the_first_steps_come_is_given_them() {
    for turn in 0..150 {
        let mut p = compiled(|s| {
            let from = s.add(Planted::Ticks).named("from");
            summed(s, from, Way::Asynchronous, "one");
            summed(s, from, Way::Through, "two");
        });
        shown(&mut p);
        for name in ["one", "two", "one"] {
            p.start_over(name).unwrap();
            shown(&mut p);
        }
        let began = Instant::now();
        loop {
            let now = shown(&mut p);
            if now.iter().all(|o| o.1 == ALL) {
                break;
            }
            assert!(began.elapsed().as_secs() < 5 && now.iter().all(|o| o.1 <= ALL), "turn {turn}: {now:?}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// So too where the caller's section hands on what arrives there, holding nothing of who made it:
/// that one is told in the section it stands in.
#[test]
fn a_reader_of_what_the_callers_section_hands_on_is_given_all() {
    for maker in [Planted::Steps, Planted::Ticks] {
        let mut p = compiled(|s| {
            let passes = s.add(Planted::Passes).named("passes");
            passes.read(In::steps, s.add(maker).named("from").out(Out::steps)).asynchronous();
            let sums = s.add(Planted::Sums).named("one");
            sums.read(In::steps, passes.out(Out::steps)).asynchronous();
            // What makes the output reads `passes` in its run, so both are the caller's.
            let shows = s.add(Planted::Shows).named("shows");
            shows.read(In::steps, passes.out(Out::steps));
            shows.read(In::seen, sums.out(Out::out)).asynchronous();
            s.output(shows.out(Out::out)).named("of_one");
        });
        for turn in 0..4 {
            for _ in 0..10 {
                shown(&mut p);
                std::thread::sleep(Duration::from_millis(2));
            }
            let began = Instant::now();
            loop {
                let one = shown(&mut p).iter().find(|o| o.0 == "of_one").expect("an output").1;
                if one == ALL {
                    break;
                }
                assert!(began.elapsed().as_secs() < 5 && one <= ALL, "{maker:?}, begun over {turn} times: {one}");
                std::thread::sleep(Duration::from_millis(1));
            }
            p.start_over("one").unwrap();
        }
    }
}

/// A reader that is there only since a switch is given all too, the one before it nothing twice.
#[test]
fn a_reader_there_since_a_switch_is_given_all() {
    pairs(|maker, one, two| {
        let write = |both: bool| {
            move |s: &Pipeline| {
                let from = s.add(maker).named("from");
                summed(s, from, one, "one");
                if both {
                    summed(s, from, two, "two");
                }
            }
        };
        let what = |then: &str| format!("{maker:?} {one:?} {two:?}: {then}");
        let mut p = compiled(write(false));
        holds_all(&mut p, &what("alone"));
        for (both, begins) in [(true, false), (false, false), (true, true), (false, true)] {
            if begins {
                p.start_over("one").unwrap();
            }
            p.take_pipeline(&built(write(both)));
            p.finish_builds();
            assert_eq!(p.took_pipeline(), Some(Ok(())));
            holds_all(&mut p, &what(&format!("both {both}, one begun over before {begins}")));
        }
    });
}

/// A knob set on the maker starts it over, and its readers with it: they hold what it gives from
/// then on alone.
#[test]
fn readers_hold_what_a_maker_started_over_by_a_knob_gives() {
    pairs(|maker, one, two| {
        let mut p = compiled(|s| {
            let from = s.add(maker).named("from");
            summed(s, from, one, "one");
            summed(s, from, two, "two");
        });
        for turn in 0..3 {
            holds_all(&mut p, &format!("{maker:?} {one:?} {two:?}: knob set {turn} times"));
            p.set_knob("from", "nothing", f64::from(turn)).unwrap();
        }
    });
}

/// A maker keeping something that is not told is refused where a reader keeping something reads it,
/// whatever hands its changes on between, by both names; not where nobody keeps them.
#[test]
fn a_maker_that_is_not_told_is_refused_by_name() {
    let refused = |way: Way| {
        let of = built(|s| summed(s, s.add(Planted::Untold).named("from"), way, "one"));
        format!("{:?}", CompiledPipeline::compile(&of, &library()).err().expect("refused"))
    };
    for way in WAYS {
        let said = refused(way);
        assert!(said.contains("`from` gives changes and keeps something") && said.contains("`one`, which keeps"), "{way:?}: {said}");
    }
    compiled(|s| { s.output(s.add(Planted::Untold).named("from").out(Out::steps)).named("steps"); });
}

/// An output that is the steps themselves is given each once, whoever begins over beside it.
#[test]
fn an_output_of_changes_is_given_none_twice() {
    for way in WAYS {
        let mut p = compiled(|s| {
            let from = s.add(Planted::Steps).named("from");
            summed(s, from, way, "one");
            s.output(from.out(Out::steps)).named("steps");
        });
        let (mut given, began) = (0, Instant::now());
        let mut run = |p: &mut CompiledPipeline| {
            let now = shown(p);
            given += now[1].1;
            assert!(began.elapsed().as_secs() < 5, "{way:?}: {now:?}, steps {given}");
            std::thread::sleep(Duration::from_millis(1));
            (now[0].1, given)
        };
        while run(&mut p) != (ALL, ALL) {}
        p.start_over("one").unwrap();
        // What was made before goes on being shown a while.
        (0..10).for_each(|_| _ = run(&mut p));
        while run(&mut p).0 != ALL {}
        for _ in 0..10 {
            assert_eq!(run(&mut p), (ALL, ALL), "{way:?}");
        }
    }
}

/// Keeps all it is given of changes, joined as its input's type joins them, and gives the words.
struct Keeps(Port, Vec<u32>);

impl mr_core::DynInstance for Keeps {
    fn call(&mut self, _: usize, io: &mut mr_core::Io) {
        if let Some(value) = io.read_value(In::steps) {
            let words = (self.0.stored.expect("a stored form").upload)(value);
            let mut joined = vec![];
            (self.0.changes.expect("changes"))(&[&self.1, &words], &mut joined);
            self.1 = joined;
        }
        io.write(Out::out, self.1.clone());
    }
}

/// A reader of what the output `out` of `maker` carries, keeping it all.
pub(crate) fn keeper(maker: &Node, out: &str) -> mr_core::MakeNode {
    let port = maker.outputs.iter().find(|p| p.name == out).expect("the output");
    let port = port.standing().unwrap_or_else(|| port.clone());
    let mut port = Port { name: In::steps.name(), within: vec![], says: None, ..port };
    // World changes are asked for: it takes what comes.
    if port.asked_by.is_some() {
        port = port.passive();
    }
    let apis = mr_parts::library().native_apis();
    mr_core::node_maker(move || {
        let kept = port.clone();
        Node {
            inputs: vec![port.clone()],
            outputs: vec![numbers("out")],
            functions: vec![mr_core::FnDecl {
                reads: vec![In::steps.read(mr_core::Access::AtAny), mr_core::Read::State],
                writes: vec![mr_core::Write::State, mr_core::Write::Output { port: 0, how: mr_core::Out::Emit }],
                apis: apis.clone(),
                ..mr_core::FnDecl::new("keep", mr_core::Domain::Once)
            }],
            doc: "Keeps.",
            ..Node::new(mr_core::instance_maker(move |_| Box::new(Keeps(kept.clone(), vec![]))))
        }
    })
}

/// The cells set in the words of cell changes, in one order.
fn cells(words: &[u32]) -> Vec<[u32; 4]> {
    let mut set: Vec<_> = words.as_chunks::<4>().0.iter().filter(|c| c[3] != 0).copied().collect();
    set.sort();
    set
}

/// The words of the outputs `names` after a run.
fn both(p: &mut CompiledPipeline, names: &[String; 2], volume: bool) -> [Vec<u32>; 2] {
    let all = p.next_stored().unwrap_or_else(|f| panic!("{f}"));
    names.each_ref().map(|name| {
        let words = all.iter().find(|o| o.0 == *name).expect("an output").1.clone();
        if volume { cells(&words).concat() } else { words.to_vec() }
    })
}

/// The outputs of `maker` that carry changes its functions told of it give again.
fn told_outputs(maker: &Node) -> Vec<Port> {
    let given = |k: usize| maker.functions.iter().any(|f| f.takes_anew() && f.writes_output(k));
    maker.outputs.iter().enumerate().filter(|(k, p)| p.standing().as_ref().unwrap_or(p).changes.is_some() && given(*k)).map(|(_, p)| p.clone()).collect()
}

/// The first generator of `lib` that reads nothing and gives the type of `port`, and the output.
fn generator(lib: &Library, port: &Port) -> Option<(&'static str, mr_core::PortRole)> {
    let all = mr_core::meta::meanings(lib).into_iter().filter(|(_, c, is)| *is == Some(mr_core::Meaning::Generator) && c.inputs.is_empty());
    let mut giving = all.filter_map(|(name, c, _)| Some((name, c.outputs.iter().find(|o| o.typed() == port.typed())?.role())));
    giving.next()
}

/// The inputs of `c` it cannot do without.
fn needed(c: &Node) -> impl Iterator<Item = &Port> {
    c.inputs.iter().filter(|i| i.need == mr_core::Need::Always)
}

/// Feeds each input `to`, of node `c`, cannot do without: by a generator, or by a node whose own
/// such inputs generators feed.
fn fed(s: &Pipeline, lib: &Library, c: &Node, to: NodeInstance) {
    for i in needed(c) {
        let made = generator(lib, i).or_else(|| {
            let able = lib.nodes().iter().map(|(name, make)| (*name, make())).filter(|(_, c)| needed(c).all(|i| generator(lib, i).is_some()));
            able.into_iter().find_map(|(name, c)| Some((name, c.outputs.iter().find(|o| o.typed() == i.typed())?.role())))
        });
        let (name, out) = made.unwrap_or_else(|| panic!("nothing gives what `{}` takes", i.name));
        let from = s.add(lib.listing(name).unwrap());
        fed(s, lib, &lib.node(name).unwrap(), from);
        to.read(i.role(), from.out(out));
    }
}

fn built_of(lib: &Library, code: impl FnOnce(&Pipeline)) -> mr_core::BuiltPipeline {
    let s = Pipeline::default();
    code(&s);
    s.built_in(lib).unwrap_or_else(|e| panic!("{e}"))
}

/// Of every node of the library that says it is told, whatever it says that by, a reader of each
/// output of changes begun over comes to hold what one beside it does that never did. One may hold
/// nothing, as the meshes of a world without any, only where another output of its node holds
/// something, and an output of its type does of another node.
#[test]
fn a_reader_of_each_maker_of_changes_holds_what_it_held() {
    let checks = mr_testing::library();
    let mut lib = mr_parts::library();
    let new: Vec<_> = checks.nodes().iter().filter(|n| lib.node(n.0).is_none()).cloned().collect();
    lib.nodes_mut().extend(new);
    // To a world read of a file, one cell: a run of one.
    lib.lend(mr_core::Host::new(|_| Some(std::sync::Arc::new([0i32, 0, 0, 1 | 1 << 16].iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>()))));
    let mut seen = vec![];
    for (name, maker) in lib.nodes().iter().map(|(name, make)| (*name, make())) {
        for out in told_outputs(&maker) {
            let mut lib = lib.clone();
            lib.nodes_mut().push((Planted::Keeps.name(), keeper(&maker, out.name)));
            let of = built_of(&lib, |s| {
                let from = s.add(lib.listing(name).unwrap()).named("from");
                fed(s, &lib, &maker, from);
                read_by_two(s, from.out(out.role()), "of");
            });
            let mut p = CompiledPipeline::compile(&of, &lib).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            seen.push((name, out.typed(), out.name, came_to_hold(&mut p, "of", &out, &format!("{name}.{}", out.name))));
        }
    }
    assert!(!seen.is_empty(), "a node that is told");
    for (name, ty, port, _) in seen.iter().filter(|s| !s.3) {
        assert!(seen.iter().any(|s| s.3 && s.0 == *name), "{name} is seen to give nothing at all");
        assert!(seen.iter().any(|s| s.3 && s.1 == *ty), "{name}.{port}: nothing of its type is seen to be given");
    }
}

/// Two keepers ([`keeper`]) of `from`, `NAME_one` and `NAME_two`, what each holds an output of its
/// name.
pub(crate) fn read_by_two(s: &Pipeline, from: mr_core::pipeline::Output, name: &str) {
    for reader in ["one", "two"].map(|which| format!("{name}_{which}")) {
        let keeps = s.add(Planted::Keeps).named(&reader);
        keeps.read(In::steps, from.clone());
        s.output(keeps.out(Out::out)).named(&reader);
    }
}

/// The two keepers `name` ([`read_by_two`]) of the output `out` come to hold the same, and something,
/// at first and each time the first begins over; else it is said of `whose`.
pub(crate) fn hold_the_same(p: &mut CompiledPipeline, name: &str, out: &Port, whose: &str) {
    assert!(came_to_hold(p, name, out, whose), "{whose}: holds nothing");
}

/// As [`hold_the_same`], and whether they hold something: not, where both held nothing from the
/// first for as long as is waited.
fn came_to_hold(p: &mut CompiledPipeline, name: &str, out: &Port, whose: &str) -> bool {
    let out = out.standing().unwrap_or_else(|| out.clone());
    let volume = out.stored.is_some_and(|s| s.fields.iter().any(|f| f.name == "cx"));
    let names = ["one", "two"].map(|which| format!("{name}_{which}"));
    for turn in 0..4 {
        if turn > 0 {
            p.start_over(&names[0]).unwrap();
        }
        // What was made before goes on being shown a while.
        for _ in 0..10 {
            both(p, &names, volume);
            std::thread::sleep(Duration::from_millis(2));
        }
        let began = Instant::now();
        loop {
            let [one, two] = both(p, &names, volume);
            if one == two && !two.is_empty() {
                break;
            }
            let (one, two) = (one.len(), two.len());
            if turn == 0 && one + two == 0 && began.elapsed().as_secs() >= 5 {
                return false;
            }
            assert!(began.elapsed().as_secs() < 5, "{whose}, begun over {turn} times: holds {one} words, the other {two}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    true
}
