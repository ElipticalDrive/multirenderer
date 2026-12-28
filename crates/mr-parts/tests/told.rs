//! A node inside a pipeline that keeps something and gives changes is told that a reader of it
//! begins over ([`mr_core::Anew`]), and gives again what holds: to that reader alone.
use mr_core::{Anew, CompiledPipeline, Library, Node, Port, Stored, Timer, pipeline::{NodeInstance, Pipeline}};
use mr_testing::built;
use std::time::{Duration, Instant};

mr_core::roles! { in { steps } out { out, steps } }
mr_core::parts! { Planted { Steps = "steps", Ticks = "ticks", Sums = "sums", Passes = "passes" } }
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
            timer.after(Duration::from_millis(2));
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
    lib.nodes_mut().extend([("steps", stepping), ("ticks", ticking), ("sums", sums), ("passes", passes)]);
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

/// Every output comes to hold all steps, and goes on holding them: none is given twice.
fn holds_all(p: &mut CompiledPipeline, what: &str) {
    let all = |of: &[(String, u32)]| of.iter().all(|o| o.1 == ALL);
    // What was made before goes on being shown a while.
    for _ in 0..10 {
        shown(p);
        std::thread::sleep(Duration::from_millis(2));
    }
    let began = Instant::now();
    loop {
        let now = shown(p);
        if all(&now) {
            break;
        }
        assert!(began.elapsed().as_secs() < 5 && now.iter().all(|o| o.1 <= ALL), "{what}: {now:?}");
        std::thread::sleep(Duration::from_millis(1));
    }
    for _ in 0..15 {
        std::thread::sleep(Duration::from_millis(1));
        let now = shown(p);
        assert!(all(&now), "{what}, given twice: {now:?}");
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
