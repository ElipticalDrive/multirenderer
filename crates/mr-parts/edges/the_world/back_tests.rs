//! What the receivers of a world's changes say back over its edge, and its supplier forward: planted
//! receivers wanting one box each, fed by a supplier that keeps what it hears.
use std::sync::{Arc, Mutex};

use mr_core::{
    Access, Builds, BuiltStructure, Component, Domain, DynNode, FnDecl, Io, Isolated, KnobDecl, Knobs, Library, Options, Out, Port, Program, Read, Renderer,
    Structure, Write,
    members::{Through, through},
};

use super::{geometry, world_state};
use crate::{Feeder, Supplier};

/// A port of numbers, each a word.
fn numbers(name: &'static str) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Vec<u32>>().expect("numbers").clone();
    Port::of::<Vec<u32>>(name).stored(mr_core::Stored::new(1, up, |w, _, _| Box::new(w.to_vec())))
}

/// What its supplier hears and gives, in order.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    Heard(Vec<([i32; 3], [i32; 3])>),
    Gave(u32),
}

/// Gives one cell a value, at the value's number along x, and tells that number; logs that and what
/// it hears.
struct Listens(Arc<Mutex<Vec<Line>>>, u32);

impl Supplier for Listens {
    fn next(&mut self) -> Vec<u32> {
        self.1 += 1;
        self.0.lock().unwrap().push(Line::Gave(self.1));
        vec![self.1, 0, 0, 1]
    }
    fn held(&mut self) -> Vec<u32> {
        (1..=self.1).flat_map(|x| [x, 0, 0, 1]).collect()
    }
    fn wanted(&mut self, said: &[u32]) {
        let state = stated(said).expect("a state");
        assert_eq!(state.as_of, self.1, "made of the value given last");
        self.0.lock().unwrap().push(Line::Heard(state.entries.iter().map(|e| (e.lo, e.hi)).collect()));
    }
    fn told(&mut self) -> Vec<u32> {
        words_of(&world_state::State { serial: self.1, ..Default::default() })
    }
}

/// The stored form of `state`, and the state of a stored form.
fn words_of(state: &world_state::State) -> Vec<u32> {
    let value: mr_core::Value = Box::new(state.value());
    (world_state::port("").stored.expect("a stored form").upload)(&value)
}

fn stated(words: &[u32]) -> Option<world_state::State> {
    let value = (world_state::port("").stored.expect("a stored form").download)(words, None, 0);
    value.downcast_ref::<world_state::Value>().expect("a state").state()
}

/// Wants one box, its knob `at` saying which, longer by its run; gives the cells it took along x and
/// the serial it was told with them.
struct Picky(i32, i32, bool);

impl DynNode for Picky {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.1 += 1;
        let told = io.value(1).and_then(|v| v.downcast_ref::<world_state::Value>().expect("a state").state());
        // The world's geometry, the member read, stands after the inputs declared.
        let cells = io.input::<geometry::Value>(2).iter().map(|c| c.cell[0] as u32);
        let serial = told.map_or(0, |t| t.serial);
        io.put(0, cells.chain([serial]).collect::<Vec<u32>>());
        if self.2 {
            let (lo, hi) = wanted(self.0, self.1);
            let entry = world_state::Entry { lo, hi, info: 0, priority: 1.0, mark: world_state::Mark::Wanted, as_of: serial };
            let state = world_state::State { serial: self.1 as u32, as_of: serial, entries: vec![entry], ..Default::default() };
            io.put(1, state.value());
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
    let part = |inputs: Vec<Port>, outputs: Vec<Port>, new: fn(&Knobs) -> Box<dyn DynNode>| Component {
        functions: vec![FnDecl {
            reads: (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect(),
            writes: (0..outputs.len()).map(|port| Write::Output { port, how: Out::One }).collect(),
            apis: crate::library().native_apis(),
            pure: false,
            ..FnDecl::new("f", Domain::Once)
        }],
        inputs,
        outputs,
        knobs: vec![KnobDecl { name: "at", ..KnobDecl::NONE }],
        ..Component::new("A planted node.", mr_core::node_maker(new))
    };
    let inputs = |names| vec![super::port("changes").reads("geometry").strategies(names), world_state::port("told").hears("changes")];
    let wish = world_state::port("wish").says("changes");
    let all = [
        ("picky", part(inputs(&["some"]), vec![numbers("out"), wish], |k| Box::new(Picky(k.get("at") as i32, 0, true)))),
        ("greedy", part(inputs(&["all"]), vec![numbers("out")], |k| Box::new(Picky(k.get("at") as i32, 0, false)))),
        ("both", part(vec![numbers("a"), numbers("b")], vec![numbers("out")], |_| Box::new(Both))),
    ];
    let mut lib = crate::library();
    lib.components_mut().extend(all.map(|(n, c)| (n, mr_core::component_maker(move || c.clone()))));
    lib
}

struct Both;

impl DynNode for Both {
    fn call(&mut self, _: usize, io: &mut Io) {
        let all = [0, 1].map(|i| io.input::<Vec<u32>>(i).clone()).concat();
        io.put(0, all);
    }
}

/// The input node of the world's changes, as the program holds it: a member of the world.
const GEOMETRY: &str = "world.geometry";

/// Two receivers of the components `kinds` reading the changes of one input node of the world.
fn asked_by(kinds: [&str; 2]) -> BuiltStructure {
    let s = Structure::default();
    let world = s.input(&super::port("").category_name()).named("world");
    let both = s.node("both").named("both");
    for (k, (kind, to)) in kinds.into_iter().zip(["a", "b"]).enumerate() {
        let reader = s.node(kind).named(["one", "two"][k]).knob("at", 10.0 * k as f64);
        reader.read("changes", world);
        both.read(to, reader.out("out"));
    }
    s.output(both.out("out")).named("out");
    s.built().unwrap_or_else(|e| panic!("{e}"))
}

/// What the receivers of a world want in one run its supplier hears before the value of the next,
/// that of both; what it says with a value reaches both in the run of that value. The program run
/// here, asked for no output, and run by a renderer, alike; where one receiver wants all, the
/// supplier hears nothing.
#[test]
fn a_wish_reaches_the_supplier_in_the_next_run() {
    const RUNS: i32 = 4;
    let run = |kinds: [&str; 2], how: &str| -> Vec<Line> {
        let g = asked_by(kinds);
        let log = Arc::<Mutex<Vec<Line>>>::default();
        let input = (GEOMETRY.to_string(), geometry::port("").category_name());
        let mut feeder = Feeder::among(&[], std::slice::from_ref(&input), &[]).unwrap();
        feeder.supplying(&input, Box::new(Listens(log.clone(), 0))).unwrap();
        // Each reader's cell and the serial it was told with it.
        let given = |run: u32| if kinds[1] == "picky" { [run; 4] } else { [run, 0, run, 0] };
        if how == "renderer" {
            let r = Renderer::start("asking", move || Program::compile(&g, &asking()));
            for k in 1..=RUNS {
                let shot = r.shoot_with(vec![], feeder.values(&[]), true).wait().unwrap();
                assert_eq!(shot.refused, Vec::<String>::new(), "{kinds:?}");
                assert_eq!(shot.outputs.unwrap()[0].words[..], given(k as u32), "{kinds:?}, run {k}");
                feeder.hear(&shot.back);
            }
        } else {
            let options = Options { builds: Builds::Wait, ..Options::default() };
            let mut p = Program::compile_with(&g, &asking(), options).unwrap_or_else(|e| panic!("{e:?}"));
            if how == "nothing asked for" {
                p.want_outputs(Some(&[])).unwrap();
            }
            for k in 1..=RUNS {
                feeder.feed(&mut p).unwrap();
                let out = p.next_values().unwrap();
                match how {
                    "program" => assert_eq!(out[0].words[..], given(k as u32), "{kinds:?}, run {k}"),
                    _ => assert_eq!(out.len(), 0),
                }
            }
        }
        std::mem::take(&mut *log.lock().unwrap())
    };
    for how in ["program", "nothing asked for", "renderer"] {
        let mut log = run(["picky", "picky"], how);
        if how == "renderer" {
            assert!(matches!(log.pop(), Some(Line::Heard(_))), "heard after the last run");
        }
        let boxes = |run: i32| Line::Heard(vec![wanted(0, run), wanted(10, run)]);
        let expected: Vec<Line> = (1..=RUNS).flat_map(|k| (k > 1).then(|| boxes(k - 1)).into_iter().chain([Line::Gave(k as u32)])).collect();
        assert_eq!(log, expected, "{how}");
        let log = run(["picky", "greedy"], how);
        assert_eq!(log, (1..=RUNS as u32).map(Line::Gave).collect::<Vec<_>>(), "{how}: all is wanted");
    }
}

/// Of receivers wanting less than all, their structure is compiled with what carries it: the input
/// node beside theirs. Of any wanting all it is compiled as stated.
#[test]
fn only_what_is_wanted_less_than_whole_adds_to_a_structure() {
    let adds = |kinds: [&str; 2]| {
        let made = |stage| through(&asked_by(kinds), &asking(), stage).unwrap_or_else(|e| panic!("{e:?}")).structure;
        let after = made(Through::Back);
        assert_eq!(after == made(Through::Members), !after.inputs.iter().any(|i| i.name == mr_core::back::told(GEOMETRY)), "{kinds:?}");
        after.inputs.len()
    };
    assert_eq!([["picky", "picky"], ["picky", "greedy"], ["greedy", "greedy"]].map(adds), [2, 1, 1]);
}
