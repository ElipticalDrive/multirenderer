//! What the receivers of a world's changes say back over its edge, and its source forward: planted
//! receivers wanting one box each, fed by a source that keeps what it hears.
use std::sync::{Arc, Mutex};

use mr_core::pipeline::BuildsIn as _;
use mr_core::{
    Access, BuiltPipeline, Choice, Node, Domain, DynInstance, FnDecl, InputRole, Io,
    Isolated, KnobDecl, Knobs, Library, Options, OutputRole, Port, CompiledPipeline, RendererThread, Pipeline,
    members::{Through, through},
};

use super::{volume, world_state};
use crate::{Clock, Feeder};
use mr_core::asking::{Answers, Request, Source};

mr_core::roles! { in { changes, told, asked, a, b } out { out, wish, given, said } }

mr_core::parts! { Planted { Both = "both", Picky = "picky", Greedy = "greedy", Hears = "hears" } }

/// A port of numbers, each a word.
fn numbers(name: &'static str) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Vec<u32>>().expect("numbers").clone();
    Port::of::<Vec<u32>>(name).stored(mr_core::Stored::new(1, up, |w, _, _| Box::new(w.to_vec())))
}

/// What its source hears and gives, in order.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    Heard(Vec<([i32; 3], [i32; 3])>),
    Gave(u32),
}

/// Gives one cell a tick of its clock, at the value's number along x, and tells that number; logs
/// that and each request it hears, by its number once.
struct Listens(Arc<Mutex<Vec<Line>>>, u32, Clock, Option<u32>);

impl Source for Listens {
    fn asked(&mut self, wanted: &Request, to: &mut Answers) {
        if self.3 != Some(wanted.number)
            && let Some(said) = wanted.wants.as_deref().filter(|w| !w.is_empty())
        {
            let state = world_state::collect(said.to_vec()).state().expect("a state");
            assert_eq!(state.as_of, self.1, "made of the value given last");
            self.0.lock().unwrap().push(Line::Heard(state.entries.iter().map(|e| (e.lo, e.hi)).collect()));
        }
        self.3 = Some(wanted.number);
        while self.1 != self.2.ticks() {
            self.1 += 1;
            self.0.lock().unwrap().push(Line::Gave(self.1));
            to.give(vec![self.1, 0, 0, 1], world_state::State { serial: self.1, ..Default::default() }.words());
        }
    }
}

/// Wants one box, its knob `at` saying which, longer by its run; gives the cells it took along x and
/// the serial it was told with them.
struct Picky(i32, i32, bool);

impl DynInstance for Picky {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.1 += 1;
        let told = io.read_value(In::told).and_then(|v| v.downcast_ref::<world_state::Value>().expect("a state").state());
        // The world's volume, the member read, stands for its port.
        let cells = io.read::<volume::Value>(In::changes).iter().map(|c| c.cell[0] as u32);
        let serial = told.map_or(0, |t| t.serial);
        io.write(Out::out, cells.chain([serial]).collect::<Vec<u32>>());
        if self.2 {
            let (lo, hi) = wanted(self.0, self.1);
            let entry = world_state::Entry { lo, hi, info: 0, priority: 1.0, mark: world_state::Mark::Wanted, as_of: serial };
            let state = world_state::State { serial: self.1 as u32, as_of: serial, entries: vec![entry], ..Default::default() };
            io.write(Out::wish, state.value());
        }
    }
}

/// The box a [`Picky`] at `at` wants in run `run`: of odd sides, across the origin.
fn wanted(at: i32, run: i32) -> ([i32; 3], [i32; 3]) {
    ([at, -5, 0], [at + 3, 2, run])
}

/// The library with planted `picky`, `greedy` (the same, wanting all, so saying nothing) and `both`
/// (what two gave, end to end).
fn asking() -> Library {
    let part = |inputs: Vec<Port>, outputs: Vec<Port>, new: fn(&Knobs) -> Box<dyn DynInstance>| Node {
        functions: vec![FnDecl {
            reads: inputs.iter().map(|p| p.role().read(Access::AtAny)).collect(),
            writes: outputs.iter().map(|p| p.role().write(mr_core::Out::One)).collect(),
            apis: crate::library().native_apis(),
            pure: false,
            ..FnDecl::new("f", Domain::Once)
        }],
        inputs,
        outputs,
        knobs: vec![KnobDecl { name: "at", ..KnobDecl::NONE }],
        doc: "A planted node instance.",
        ..Node::new(mr_core::instance_maker(new))
    };
    let inputs = |strategy: Choice| vec![super::port(In::changes).reads("volume").strategies([strategy]), world_state::port(In::told).hears("changes")];
    let wish = world_state::port(Out::wish).says("changes");
    let all = [
        ("picky", part(inputs(strategy("some")), vec![numbers("out"), wish], |k| Box::new(Picky(k.get("at") as i32, 0, true)))),
        ("greedy", Node { asks: Some(Arc::new(|c| c)), ..part(inputs(strategy("all").idle()), vec![numbers("out")], |k| Box::new(Picky(k.get("at") as i32, 0, false))) }),
        ("both", part(vec![numbers("a"), numbers("b")], vec![numbers("out")], |_| Box::new(Both))),
    ];
    let mut lib = crate::library();
    lib.nodes_mut().extend(all.map(|(n, c)| (n, mr_core::node_maker(move || c.clone()))));
    lib
}

fn strategy(name: &'static str) -> Choice {
    Choice::new::<Picky>(mr_core::strategy::STRATEGY, name, &[], ())
}

struct Both;

impl DynInstance for Both {
    fn call(&mut self, _: usize, io: &mut Io) {
        let all = [In::a, In::b].map(|role| io.read::<Vec<u32>>(role).clone()).concat();
        io.write(Out::out, all);
    }
}

/// The input node of the world's changes, as the pipeline holds it: a member of the world.
const VOLUME: &str = "world.volume";

/// Two receivers of the nodes `kinds` reading the changes of one input node of the world.
fn asked_by(kinds: [Planted; 2]) -> BuiltPipeline {
    let s = Pipeline::default();
    let world = s.input(&super::port(mr_core::PortRole::UNNAMED).category_name()).named("world");
    let both = s.add(Planted::Both).named("both");
    for (k, (kind, to)) in kinds.into_iter().zip([In::a, In::b]).enumerate() {
        let reader = s.add(kind).named(["one", "two"][k]).knob("at", 10.0 * k as f64);
        reader.read(In::changes, world);
        both.read(to, reader.out(Out::out));
    }
    s.output(both.out(Out::out)).named("out");
    s.built().unwrap_or_else(|e| panic!("{e}"))
}

/// What the receivers of a world want in one run its source hears before the value of the next,
/// that of both, and after the last run with no run asked; what it says with a value reaches both
/// in the run of that value. The pipeline run here, asked for no output, and run by a renderer,
/// alike; where one receiver wants all, the source hears nothing.
#[test]
fn a_wish_reaches_the_supplier_in_the_next_run() {
    const RUNS: i32 = 4;
    let run = |kinds: [Planted; 2], how: &str| -> Vec<Line> {
        let g = asked_by(kinds);
        let log = Arc::<Mutex<Vec<Line>>>::default();
        let input = (VOLUME.to_string(), volume::port(mr_core::PortRole::UNNAMED).category_name());
        let mut feeder = Feeder::among(&[], std::slice::from_ref(&input), &[]).unwrap();
        feeder.supplying(&input, Box::new(Listens(log.clone(), 0, feeder.clock(), None))).unwrap();
        // Each reader's cell and the serial it was told with it.
        let given = |run: u32| if kinds[1] == Planted::Picky { [run; 4] } else { [run, 0, run, 0] };
        if how == "renderer" {
            let r = RendererThread::start("asking", move || CompiledPipeline::compile(&g, &asking()));
            for k in 1..=RUNS {
                feeder.carry(true, |answers| r.carry(answers).wait().ok()).unwrap();
                let shot = r.shoot_with(vec![], vec![], true).wait().unwrap();
                assert_eq!(shot.refused, Vec::<String>::new(), "{kinds:?}");
                assert_eq!(shot.outputs.unwrap()[0].words[..], given(k as u32), "{kinds:?}, run {k}");
            }
            feeder.carry(false, |answers| r.carry(answers).wait().ok()).unwrap();
        } else {
            let options = Options::default();
            let mut p = CompiledPipeline::compile_with(&g, &asking(), options).unwrap_or_else(|e| panic!("{e:?}"));
            if how == "nothing asked for" {
                p.want_outputs(Some(&[])).unwrap();
            }
            for k in 1..=RUNS {
                feeder.feed(&mut p).unwrap();
                let out = p.next_values().unwrap();
                match how {
                    "pipeline" => assert_eq!(out[0].words[..], given(k as u32), "{kinds:?}, run {k}"),
                    _ => assert_eq!(out.len(), 0),
                }
            }
            p.settle();
        }
        std::mem::take(&mut *log.lock().unwrap())
    };
    for how in ["pipeline", "nothing asked for", "renderer"] {
        let mut log = run([Planted::Picky, Planted::Picky], how);
        assert!(matches!(log.pop(), Some(Line::Heard(_))), "{how}: heard after the last run, none asked");
        let boxes = |run: i32| Line::Heard(vec![wanted(0, run), wanted(10, run)]);
        let expected: Vec<Line> = (1..=RUNS).flat_map(|k| (k > 1).then(|| boxes(k - 1)).into_iter().chain([Line::Gave(k as u32)])).collect();
        assert_eq!(log, expected, "{how}");
        let log = run([Planted::Picky, Planted::Greedy], how);
        assert_eq!(log, (1..=RUNS as u32).map(Line::Gave).collect::<Vec<_>>(), "{how}: all is wanted");
    }
}

/// Gives one cell a run and tells the run's number; keeps the states it hears.
struct Hears(Arc<Mutex<Vec<world_state::State>>>, u32);

impl DynInstance for Hears {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.1 += 1;
        if let Some(state) = io.read_value(In::asked).and_then(|v| v.downcast_ref::<world_state::Value>().expect("a state").state()) {
            self.0.lock().unwrap().push(state);
        }
        io.write(Out::said, world_state::State { serial: self.1, ..Default::default() }.value());
        // The world's volume, the member written, stands for its port.
        io.write::<volume::Value>(Out::given, Arc::new(vec![volume::Change { cell: [self.1 as i32, 0, 0], material: 1 }]));
    }
}

/// A receiver begun again counts its states from less: of what it said before and since while its
/// source was held, the source hears the last it said and nothing from before.
#[test]
fn a_receiver_begun_again_is_heard_though_it_counts_from_less() {
    let log = Arc::<Mutex<Vec<world_state::State>>>::default();
    let of = log.clone();
    let source = Node {
        inputs: vec![world_state::port(In::asked).hears("given")],
        outputs: vec![super::port(Out::given).gives("volume"), world_state::port(Out::said).says("given")],
        functions: vec![FnDecl {
            reads: vec![In::asked.read(Access::AtAny)],
            writes: [Out::given, Out::said].map(|role| role.write(mr_core::Out::One)).to_vec(),
            apis: crate::library().native_apis(),
            pure: false,
            ..FnDecl::new("give", Domain::Once)
        }],
        doc: "A planted source.",
        ..Node::new(mr_core::instance_maker(move |_| Box::new(Hears(of.clone(), 0))))
    };
    let mut lib = asking();
    lib.nodes_mut().push(("hears", mr_core::node_maker(move || source.clone())));
    let s = Pipeline::default();
    let reader = s.add(Planted::Picky).named("one");
    reader.read(In::changes, s.add(Planted::Hears).named("source").out(Out::given)).asynchronous();
    s.output(reader.out(Out::out)).named("out");
    let g = s.assembled(lib).unwrap_or_else(|e| panic!("{e}"));
    let options = Options { deterministic: true, ..Options::default() };
    let mut p = CompiledPipeline::compile_with(&g.pipeline, &g.library, options).unwrap_or_else(|e| panic!("{e:?}"));
    let run = |p: &mut CompiledPipeline, times: usize| (0..times).for_each(|_| _ = p.next_values().unwrap_or_else(|e| panic!("{e}")));
    // Which box each state heard wants, and its number.
    let heard = || log.lock().unwrap().iter().map(|s| (s.entries[0].lo[0], s.serial)).collect::<Vec<_>>();
    run(&mut p, 6);
    let before = heard();
    assert!(before.last().is_some_and(|h| h.0 == 0 && h.1 > 2), "{before:?}");
    let hold = p.pause("source", "give").expect("a section of its own");
    run(&mut p, 1);
    p.set_knob("one", "at", 10.0).unwrap();
    run(&mut p, 2);
    assert_eq!(heard(), before, "held");
    drop(hold);
    run(&mut p, 1);
    p.settle();
    let since = heard()[before.len()..].to_vec();
    assert!(since.first().is_some_and(|h| h.1 < before.last().unwrap().1), "from less: {since:?} after {before:?}");
    assert!(since.iter().all(|h| h.0 == 10), "none from before: {since:?}");
}

/// Of receivers wanting less than all, their pipeline is compiled with what carries it: the input
/// node beside theirs. Of any wanting all it is compiled as stated.
#[test]
fn only_what_is_wanted_less_than_whole_adds_to_a_pipeline() {
    let adds = |kinds: [Planted; 2]| {
        let made = |stage| through(&asked_by(kinds), &asking(), stage).unwrap_or_else(|e| panic!("{e:?}")).pipeline;
        let after = made(Through::Back);
        assert_eq!(after == made(Through::Members), !after.inputs.iter().any(|i| i.name == mr_core::asking::told(VOLUME)), "{kinds:?}");
        after.inputs.len()
    };
    assert_eq!([[Planted::Picky, Planted::Picky], [Planted::Picky, Planted::Greedy], [Planted::Greedy, Planted::Greedy]].map(adds), [2, 1, 1]);
}
