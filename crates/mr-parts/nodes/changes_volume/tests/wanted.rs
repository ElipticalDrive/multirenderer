//! What a storage wants of a world's edge, by a strategy a pipeline gives it, reaches whatever
//! feeds the edge: of every receiver of the library, found by what its input states, on each engine
//! it runs on; at a pace of its own, which no run of the storage waits for. Orders are planted: a
//! section held until the test lets it go, runs counted, the deterministic schedule.
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, atomic::{AtomicU32, Ordering}};

use mr_core::members::{Through, through};
use mr_core::strategy::STRATEGY;
use mr_core::pipeline::{BuildsIn as _, Assembled, Part as _};
use mr_core::{
    Access, BuiltPipeline, Category, Choice, Node, Domain, DynInstance, FnDecl, InputRole,
    Io, KnobDecl, Knobs, Library, Options, OutputRole, Port, CompiledPipeline, Receiver, Stored,
    Pipeline,
};

use mr_parts::boxes::Cuboid;
use mr_parts::edges::the_world::{self, meshes::{self, instances}, volume, in_pieces::InPieces, strategy::{ByPriority, EVERYWHERE, Strategy, strategy, wanted}, world_state::{self, Entry, Hints, Mark, State}};
use mr_parts::edges::voxel_volume;
use mr_parts::{Clock, Feeder};
use mr_core::{PortRole, asking::{Answers, Request}};

mr_core::roles! { in { volume, copies, cells, wanted, heuristic } out { cells, changes, told, volume } }

mr_core::parts! {
    Planted {
        Counts = "planted_counts", Places = "planted_places", Source = "planted_source",
        Reads = "planted_reads", Deaf = "planted_deaf",
    }
}

/// A planted strategy's calls, by the number its node's knob `log` has: what each was made from.
static ASKED: Mutex<BTreeMap<u32, Vec<u32>>> = Mutex::new(BTreeMap::new());

const LOG: &[KnobDecl] = &[KnobDecl { name: "log", doc: "which test asks", ..KnobDecl::NONE }];

/// Keeps that the strategy was asked, of the test `knobs` say.
fn asked(own: &State, knobs: &Knobs) {
    ASKED.lock().unwrap().entry(knobs.get("log") as u32).or_default().push(own.as_of);
}

/// A number no other log has, whichever tests run beside: a test reads what its own strategies were
/// asked and nothing else. The one after it is its own too.
fn new_log() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(2, Ordering::Relaxed)
}

fn asked_of(log: u32) -> Vec<u32> {
    ASKED.lock().unwrap().get(&log).cloned().unwrap_or_default()
}

/// Three boxes of odd sides, across the origin and apart from it.
const BOXES: [Cuboid; 3] = [([-3, -9, -1], [4, -2, 10]), ([5, 0, -7], [6, 13, 8]), ([-1, 5, -9], [30, 40, 0])];

/// Wants [`BOXES`], whatever it is told.
#[derive(Default)]
struct ThreeBoxes;

impl Strategy for ThreeBoxes {
    const NAME: &'static str = "three_boxes";
    const KNOBS: &'static [KnobDecl] = LOG;
    fn wants(&mut self, own: &State, _: &State, _: &[Option<&State>], knobs: &Knobs) -> Vec<Entry> {
        asked(own, knobs);
        BOXES.map(|b| wanted(b, 0.5)).to_vec()
    }
}

/// Wants one box, another for each value its storage took in.
#[derive(Default)]
struct Following;

/// The box wanted once the value `as_of` is taken in.
fn following(as_of: u32) -> Cuboid {
    let x = 10 * as_of as i32;
    ([x, -1, 0], [x + 3, 4, 7])
}

impl Strategy for Following {
    const NAME: &'static str = "following";
    const KNOBS: &'static [KnobDecl] = LOG;
    fn wants(&mut self, own: &State, _: &State, _: &[Option<&State>], knobs: &Knobs) -> Vec<Entry> {
        asked(own, knobs);
        vec![wanted(following(own.as_of), 1.0)]
    }
}

/// Two boxes across a [`row`], of 7 and of 11 of its cells.
const OF_ROW: [Cuboid; 2] = [([3, -1, 0], [10, 1, 3]), ([20, -5, -2], [31, 2, 1])];

/// Wants [`OF_ROW`], and keeps how many boxes it is told were given.
#[derive(Default)]
struct OfRow;

impl Strategy for OfRow {
    const NAME: &'static str = "of_row";
    const KNOBS: &'static [KnobDecl] = LOG;
    fn wants(&mut self, _: &State, told: &State, _: &[Option<&State>], knobs: &Knobs) -> Vec<Entry> {
        let given = told.entries.iter().filter(|e| e.mark == Mark::Given).count() as u32;
        ASKED.lock().unwrap().entry(knobs.get("log") as u32).or_default().push(given);
        OF_ROW.map(|b| wanted(b, 0.5)).to_vec()
    }
}

/// The feed of a world of one row of cells along x, given at once.
fn row(_: &[f64]) -> mr_parts::Feed {
    let mut cells: Vec<[i32; 3]> = (0..ROW).map(|x| [x, 0, 0]).collect();
    Box::new(move || words_of_cells(&std::mem::take(&mut cells)))
}

/// Information no edge of cells holds.
const UNHELD: u32 = 1 << 5;

/// Wants information the edge does not hold, until it is told it cannot ever have it: then all of
/// another box.
#[derive(Default)]
struct Beyond;

impl Strategy for Beyond {
    const NAME: &'static str = "beyond";
    const KNOBS: &'static [KnobDecl] = LOG;
    fn wants(&mut self, own: &State, told: &State, _: &[Option<&State>], knobs: &Knobs) -> Vec<Entry> {
        asked(own, knobs);
        let beyond = Entry { info: UNHELD, ..wanted(BOXES[0], 1.0) };
        let never = told.entries.iter().any(|e| e.mark == Mark::CannotEver && e.covers(&beyond));
        vec![if never { wanted(BOXES[1], 1.0) } else { beyond }]
    }
}

/// What a planted source gave and heard.
#[derive(Default)]
struct Log {
    /// The states heard, each once: said again, a state is the same.
    heard: Vec<State>,
    given: u32,
    /// How often it was asked to give all of it again.
    anew: u32,
}

/// Which cells a planted source gives with value `n`, after what it heard.
type Cells = fn(n: u32, heard: Option<&State>) -> Vec<[i32; 3]>;

/// The stored form of cells, each full, as an edge of cells or of another part of the world has it.
type Words = fn(&[[i32; 3]]) -> Vec<u32>;

/// A source giving the cells `.1` says, each of material 1, in the form `.5`, a value a tick of its clock, and
/// telling the number of its value; to readers that hold nothing any more, all it gave.
struct Logged(Arc<Mutex<Log>>, Cells, Vec<[i32; 3]>, Clock, Option<u32>, Words);

impl mr_core::asking::Source for Logged {
    fn asked(&mut self, wanted: &Request, to: &mut Answers) {
        let mut log = self.0.lock().unwrap();
        if self.4 != Some(wanted.number)
            && let Some(state) = wanted.wants.as_deref().filter(|w| !w.is_empty()).map(|said| stated(said).expect("a state"))
            && log.heard.last() != Some(&state)
        {
            log.heard.push(state);
        }
        self.4 = Some(wanted.number);
        let told = |given: u32| {
            let value: mr_core::Value = Box::new(State { serial: given, ..State::default() }.value());
            (world_state::port(mr_core::PortRole::UNNAMED).stored.expect("a stored form").upload)(&value)
        };
        while log.given != self.3.ticks() {
            log.given += 1;
            let cells = (self.1)(log.given, log.heard.last());
            self.2.extend(&cells);
            if !wanted.anew {
                to.give((self.5)(&cells), told(log.given));
            }
        }
        if wanted.anew && log.given > 0 {
            log.anew += 1;
            to.give((self.5)(&self.2), told(log.given));
        }
    }
}

fn words_of_cells(cells: &[[i32; 3]]) -> Vec<u32> {
    cells.iter().flat_map(|c| [c[0] as u32, c[1] as u32, c[2] as u32, 1]).collect()
}

/// Copies of a mesh there is none of, one moved to each cell, of the number its x is.
fn words_of_copies(cells: &[[i32; 3]]) -> Vec<u32> {
    let copy = |c: &[i32; 3]| {
        let mut by = instances::Instance::IDENTITY;
        by.m.iter_mut().zip(c).for_each(|(row, at)| row[3] = *at as f32);
        meshes::Change::Copy(c[0] as u32, Some(by))
    };
    let port = meshes::port(mr_core::PortRole::UNNAMED);
    (port.stored.expect("a stored form").upload)(&(Box::new(meshes::Value::of(cells.iter().map(copy).collect(), 0)) as mr_core::Value))
}

fn stated(words: &[u32]) -> Option<State> {
    let value = (world_state::port(mr_core::PortRole::UNNAMED).stored.expect("a stored form").download)(words, None, 0);
    value.downcast_ref::<world_state::Value>().expect("a state").state()
}

/// One cell a value, at its number along x.
fn along(n: u32, _: Option<&State>) -> Vec<[i32; 3]> {
    vec![[n as i32, 0, 0]]
}

/// The lowest cell of each box wanted newly.
fn as_wanted(_: u32, heard: Option<&State>) -> Vec<[i32; 3]> {
    heard.map_or(vec![], |s| s.entries.iter().map(|e| e.lo).collect())
}

/// How many cells of a row along x a [`Counts`] asks for, from x = 0, and at which y.
const ROW: i32 = 400;

/// Gives which cells of two rows a volume holds, by their x: those at y = 0 and at y = -1.
struct Counts;

impl DynInstance for Counts {
    fn call(&mut self, _: usize, io: &mut Io) {
        let volume: &voxel_volume::Value = io.read(In::volume);
        let held = (0..ROW).filter(|&x| [0, -1].iter().any(|&y| volume.material([x, y, 0]) != 0));
        let held: Vec<u32> = held.map(|x| x as u32).collect();
        io.write(Out::cells, held);
    }
}

/// Gives by their x where the copies held stand.
struct Places;

impl DynInstance for Places {
    fn call(&mut self, _: usize, io: &mut Io) {
        let held: Vec<u32> = io.read::<instances::Value>(In::copies).iter().map(|by| by.m[0][3] as u32).collect();
        io.write(Out::cells, held);
    }
}

/// A source of its own section, giving one cell a run, its number along x; its log.
struct Source(Arc<Mutex<Log>>);

impl DynInstance for Source {
    fn call(&mut self, _: usize, io: &mut Io) {
        let mut log = self.0.lock().unwrap();
        log.given += 1;
        if let Some(state) = io.read_value(In::wanted).and_then(|v| v.downcast_ref::<world_state::Value>().expect("a state").state()) {
            log.heard.push(state);
        }
        let cell = volume::Change { cell: [log.given as i32, 0, 0], material: 1 };
        // The world's volume, the member written, stands for its port.
        io.write(Out::told, State { serial: log.given, ..State::default() }.value());
        io.write::<volume::Value>(Out::changes, Arc::new(vec![cell]));
    }
}

/// Gives the cells it reads.
struct HandsOn;

impl DynInstance for HandsOn {
    fn call(&mut self, _: usize, io: &mut Io) {
        let cells = io.read::<Vec<u32>>(In::cells).clone();
        io.write(Out::cells, cells);
    }
}

fn numbers(name: &'static str) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Vec<u32>>().expect("numbers").clone();
    Port::of::<Vec<u32>>(name).modes(mr_core::asking::Modes::SYNCHRONOUS.or_other()).nothing_back().category(Category::new("planted cells", "Which cells are held.")).stored(Stored::new(1, up, |w, _, _| Box::new(w.to_vec())))
}

/// The library with a node asking a volume.
fn library() -> Library {
    let mut lib = mr_parts::library();
    let native = lib.native_apis();
    let counts = Node {
        inputs: vec![voxel_volume::port(In::volume)],
        outputs: vec![numbers("cells")],
        functions: vec![FnDecl {
            reads: vec![In::volume.read(Access::Calls)],
            writes: vec![Out::cells.write(mr_core::Out::One)],
            apis: native,
            ..FnDecl::new("ask", Domain::Once)
        }],
        doc: "Asks a volume at the cells of two rows.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Counts)))
    };
    lib.nodes_mut().push((Planted::Counts.name(), mr_core::node_maker(move || counts.clone())));
    let places = Node {
        inputs: vec![instances::port(In::copies)],
        outputs: vec![numbers("cells")],
        functions: vec![FnDecl { reads: vec![In::copies.read(Access::AtAny)], writes: vec![Out::cells.write(mr_core::Out::One)], apis: lib.native_apis(), ..FnDecl::new("ask", Domain::Once) }],
        doc: "Says where copies stand.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Places)))
    };
    lib.nodes_mut().push((Planted::Places.name(), mr_core::node_maker(move || places.clone())));
    let reads = Node {
        inputs: vec![numbers("cells")],
        outputs: vec![numbers("cells")],
        functions: vec![FnDecl {
            reads: vec![In::cells.read(Access::AtAny)],
            writes: vec![Out::cells.write(mr_core::Out::One)],
            apis: lib.native_apis(),
            ..FnDecl::new("hand_on", Domain::Once)
        }],
        doc: "Hands on the cells it reads.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(HandsOn)))
    };
    lib.nodes_mut().push((Planted::Reads.name(), mr_core::node_maker(move || reads.clone())));
    lib
}

/// Every node of `lib` with an input stating strategies, by its name, that input's index and
/// name.
fn receivers(lib: &Library) -> Vec<(&'static str, usize, PortRole)> {
    let stating = |c: &Node| c.inputs.iter().position(|p| matches!(p.receiver, Some(Receiver::Strategies(_))));
    let all = lib.nodes().iter().map(|(name, make)| (*name, make()));
    all.filter_map(|(name, c)| stating(&c).map(|i| (name, i, c.inputs[i].role()))).collect()
}

/// Whether receiver `name` is one of a world's meshes, not of its cells.
fn of_meshes(lib: &Library, name: &str) -> bool {
    lib.node(name).unwrap().inputs[0].typed() == meshes::port(mr_core::PortRole::UNNAMED).typed()
}

/// The devices node `name` keeps its state on, of the processor and the first GPU.
fn devices(lib: &Library, name: &str) -> &'static [&'static str] {
    let native = lib.native_apis();
    let there = lib.node(name).unwrap().functions[0].apis.iter().any(|a| !native.contains(a));
    if there { &["cpu", "gpu"] } else { &["cpu"] }
}

/// Receiver `name` on the device `on` reading a world, given the strategy `given`, picked by its
/// name where `picked`, of the log `log`; its volume asked for its cells, or its copies for theirs.
fn receiving(lib: &Library, name: &str, on: &str, given: Choice, picked: bool, log: u32) -> Assembled {
    let (_, _, input) = receivers(lib).into_iter().find(|r| r.0 == name).expect("a receiver");
    let c = lib.node(name).unwrap();
    let (counted, asked) = if of_meshes(lib, name) { (Planted::Places, In::copies) } else { (Planted::Counts, In::volume) };
    let ty = lib.node(counted.name()).unwrap().inputs[0].typed();
    let held = c.outputs.iter().find(|o| o.typed() == ty);
    let held = held.unwrap_or_else(|| panic!("`{name}` gives no volume and no copies: teach this test what it gives")).role();
    let s = Pipeline::default();
    let strategy = given.name();
    let instance = s.add(lib.listing(name).unwrap()).named("receiver").within(s.unit(&[on]).named("there")).choice(given).knob("log", f64::from(log));
    if picked {
        instance.knob(STRATEGY, strategy);
    }
    instance.read(input, s.input(&the_world::port(mr_core::PortRole::UNNAMED).category_name()).named("world"));
    let counts = s.add(counted).named("counts");
    counts.read(asked, instance.out(held));
    s.output(counts.out(Out::cells)).named("cells");
    s.assembled(lib.clone()).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// `g` compiled, its builds waited for, under the deterministic schedule; none where its device
/// cannot be opened.
fn compiled(Assembled { pipeline: g, library: lib, .. }: &Assembled) -> Option<CompiledPipeline> {
    let options = Options { deterministic: true, ..Options::default() };
    match CompiledPipeline::compile_with(g, lib, options) {
        Err(e) if e.iter().any(|e| e.why == mr_core::Why::unopened()) => None,
        p => Some(p.unwrap_or_else(|e| panic!("{e:?}\n{g}"))),
    }
}

/// The input node of the world's changes, as a pipeline holds it.
const VOLUME: &str = "world.volume";

/// What feeds a pipeline its world from a planted source giving `cells`, and that source's log.
fn fed(cells: Cells) -> (Feeder, Arc<Mutex<Log>>) {
    fed_as(VOLUME, volume::port(mr_core::PortRole::UNNAMED), words_of_cells, cells)
}

/// [`fed`], of the world's part receiver `name` of `lib` takes.
fn fed_to(lib: &Library, name: &str, cells: Cells) -> (Feeder, Arc<Mutex<Log>>) {
    match of_meshes(lib, name) {
        true => fed_as("world.meshes", meshes::port(mr_core::PortRole::UNNAMED), words_of_copies, cells),
        false => fed(cells),
    }
}

fn fed_as(input: &str, port: Port, words: Words, cells: Cells) -> (Feeder, Arc<Mutex<Log>>) {
    let input = (input.to_string(), port.category_name());
    let log = Arc::<Mutex<Log>>::default();
    let mut feeder = Feeder::among(&[], std::slice::from_ref(&input), &[]).unwrap();
    feeder.supplying(&input, Box::new(Logged(log.clone(), cells, vec![], feeder.clock(), None, words))).unwrap();
    (feeder, log)
}

/// The cells given in the next run of `p`, its world fed by `feeder`, which first hears what was
/// said.
fn run(p: &mut CompiledPipeline, feeder: &mut Feeder) -> Vec<u32> {
    feeder.feed(p).unwrap();
    p.next_values().unwrap_or_else(|e| panic!("{e}"))[0].words.to_vec()
}

/// [`run`] of a pipeline whose source is at the far end of a connection, held here: what was said
/// crosses first, and what the source gives for it.
fn run_far(p: &mut CompiledPipeline, feeder: &mut Feeder) -> Vec<u32> {
    feeder.carry(true, |answers| Some(p.carry(answers))).unwrap();
    p.next_values().unwrap_or_else(|e| panic!("{e}"))[0].words.to_vec()
}

/// The next run of such a `p`, nothing crossing from it: what was said is left waiting, and the
/// source gives its next value unasked.
fn run_unheard(p: &mut CompiledPipeline, feeder: &mut Feeder) -> Vec<u32> {
    for (name, element, words) in feeder.values(&[]) {
        p.set_input(&name, &element, words).unwrap();
    }
    p.next_values().unwrap_or_else(|e| panic!("{e}"))[0].words.to_vec()
}

/// The boxes of `state`, each to be wanted.
fn boxes(state: &State) -> Vec<Cuboid> {
    assert!(state.entries.iter().all(|e| e.mark == Mark::Wanted));
    state.entries.iter().map(|e| (e.lo, e.hi)).collect()
}

/// Of a storage of cells on each engine, one whose state is on a GPU first where one opens.
fn storages(lib: &Library) -> Vec<(&'static str, &'static str)> {
    let all: Vec<_> = receivers(lib).into_iter().filter(|r| !of_meshes(lib, r.0)).collect();
    let there = all.iter().find(|r| devices(lib, r.0).len() > 1).expect("a storage updating on a GPU").0;
    let here = all.iter().find(|r| devices(lib, r.0).len() == 1).expect("a storage kept on the host").0;
    vec![(there, "gpu"), (there, "cpu"), (here, "cpu")]
}

/// Whatever node states strategies takes one of the pipeline's own, on every engine it runs on:
/// the source hears just what that wants; the pipeline compiled has the node instances the
/// pipeline's code placed and no other; the node is as the library has it, its functions the first
/// of the node instance's and its code the node instance's. Not picked, it changes nothing, and it
/// is picked by the knob alone, also in a running pipeline.
#[test]
fn any_receivers_strategy_is_replaced_by_a_pipelines_own() {
    let lib = library();
    let all = receivers(&lib);
    assert!(all.len() > 3, "the storages: {all:?}");
    let mut there = 0;
    for (name, ..) in &all {
        let listed = lib.node(name).unwrap();
        for on in devices(&lib, name) {
            let g = receiving(&lib, name, on, strategy::<ThreeBoxes>(), true, new_log());
            let made = through(&g.pipeline, &g.library, Through::Back).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let ids = |g: &BuiltPipeline| g.instances.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
            assert_eq!(ids(&made.pipeline), ids(&g.pipeline), "{name}");
            let instance = made.pipeline.instances.iter().find(|n| n.id == "receiver").unwrap();
            let c = made.library.node(&instance.node).unwrap();
            let declared = |c: &Node| format!("{:?}", c.functions.iter().take(listed.functions.len()).collect::<Vec<_>>());
            assert_eq!(declared(&c), declared(&listed), "{name}");
            assert_eq!(c.code, listed.code, "{name}: its code");
            let Some(mut p) = compiled(&g) else { continue };
            there += usize::from(*on != "cpu");
            let (mut feeder, log) = fed_to(&lib, name, along);
            for n in 1..=4 {
                assert_eq!(run(&mut p, &mut feeder), (1..=n).collect::<Vec<_>>(), "{name} on {on}");
            }
            let heard = std::mem::take(&mut log.lock().unwrap().heard);
            assert!(!heard.is_empty() && heard.iter().all(|s| boxes(s) == BOXES), "{name} on {on}: {heard:?}");
            // Given and not picked: all is wanted. Then picked, by the knob alone.
            let mut p = compiled(&receiving(&lib, name, on, strategy::<ThreeBoxes>(), false, new_log())).expect("opened above");
            let (mut feeder, log) = fed_to(&lib, name, along);
            (0..3).for_each(|_| _ = run(&mut p, &mut feeder));
            assert_eq!(log.lock().unwrap().heard, [], "{name} on {on}");
            let mine = lib_modes(&listed);
            p.set_knob("receiver", STRATEGY, mine as f64).unwrap();
            let given = (0..4).map(|_| run(&mut p, &mut feeder)).last().unwrap();
            assert_eq!(given, (1..=7).collect::<Vec<_>>(), "{name} on {on}: the world it held");
            let heard = &log.lock().unwrap().heard;
            assert!(!heard.is_empty() && heard.iter().all(|s| boxes(s) == BOXES), "{name} on {on}, picked: {heard:?}");
        }
    }
    eprintln!("{} receivers, {there} of them on a GPU", all.len());
}

/// A strategy switched while its storage runs, from one wanting everything to one that asks, to
/// another and back, is another wish and no other storage: the node starts nothing over, its world
/// goes on in every run, its source is asked for none of it again, and the state on its device is
/// the one it had. What is wanted next is the strategy's picked last.
#[test]
fn a_strategy_switched_while_running_keeps_its_storage_and_its_world() {
    let lib = library();
    for (name, on) in storages(&lib) {
        let log = new_log();
        let Some(mut p) = compiled(&receiving(&lib, name, on, strategy::<ThreeBoxes>(), false, log)) else { continue };
        let (mut feeder, heard) = fed(along);
        let mine = lib_modes(&lib.node(name).unwrap()) as f64;
        let mut n = 0;
        let mut goes_on = |p: &mut CompiledPipeline, picked: &str| {
            for _ in 0..4 {
                n += 1;
                assert_eq!(run(p, &mut feeder), (1..=n).collect::<Vec<_>>(), "{name} on {on}, {picked}, run {n}: its world");
                assert_eq!(p.restarted(), Vec::<String>::new(), "{name} on {on}, {picked}, run {n}");
            }
            std::mem::take(&mut heard.lock().unwrap().heard)
        };
        assert_eq!(goes_on(&mut p, "all"), [], "{name} on {on}: everything is wanted by saying nothing");
        let anew = heard.lock().unwrap().anew;
        for (strategy, picked, wants) in [
            (mine, "three_boxes", Some(&BOXES[..])),
            (1.0, "by_priority", Some(&[EVERYWHERE][..])),
            (mine, "three_boxes", Some(&BOXES[..])),
            (0.0, "all", None),
            (1.0, "by_priority", Some(&[EVERYWHERE][..])),
        ] {
            p.set_knob("receiver", STRATEGY, strategy).unwrap_or_else(|e| panic!("{name} on {on}, {picked}: {e}"));
            let said = goes_on(&mut p, picked);
            let last = said.last().map(boxes);
            assert!(wants.is_none_or(|w| last.as_deref() == Some(w)), "{name} on {on}, {picked}: {said:?}");
        }
        assert_eq!(heard.lock().unwrap().anew, anew, "{name} on {on}: the world asked for again");
    }
}

/// How many strategies `c` states: the number of the first one given it.
fn lib_modes(c: &Node) -> usize {
    c.knobs.iter().find(|k| k.name == STRATEGY).expect("the knob of its strategies").modes.len()
}

/// A strategy that does not come to an end for any number of runs holds none of its storage's: each
/// gives the world of its own value. What is waiting for it is one state, the newest: it is asked
/// once for that, and never twice for one value.
#[test]
fn a_strategy_held_for_k_runs_holds_no_picture_and_asks_nothing_twice() {
    let lib = library();
    for (name, on) in storages(&lib) {
        for k in 0..=4 {
            let log = new_log();
            let Some(mut p) = compiled(&receiving(&lib, name, on, strategy::<Following>(), true, log)) else { continue };
            let (mut feeder, heard) = fed(along);
            let mut n = 0;
            let mut next = |p: &mut CompiledPipeline, times: u32| {
                for _ in 0..times {
                    n += 1;
                    assert_eq!(run(p, &mut feeder), (1..=n).collect::<Vec<_>>(), "{name} on {on}, held for {k}, run {n}");
                }
            };
            next(&mut p, 3);
            let hold = p.pause("receiver", "wish").expect("a section of its own");
            let before = asked_of(log).len();
            next(&mut p, k);
            assert_eq!(asked_of(log).len(), before, "{name} on {on}: held");
            drop(hold);
            next(&mut p, 4);
            let asked = asked_of(log);
            assert!(asked.windows(2).all(|w| w[0] < w[1]), "{name} on {on}, held for {k}: asked once a value: {asked:?}");
            // Let go, it goes on in the run it is let go in or in the next.
            let over = asked.windows(2).map(|w| w[1] - w[0]).max().unwrap();
            assert!((k.max(1)..=k + 2).contains(&over), "{name} on {on}, held for {k}: those it was held over are one: {asked:?}");
            let heard = &heard.lock().unwrap().heard;
            assert!(heard.len() >= 4 && heard.iter().all(|s| boxes(s) == [following(s.as_of)]), "{name} on {on}: {heard:?}");
            assert!(heard.windows(2).all(|w| w[0].serial < w[1].serial), "{name} on {on}: {heard:?}");
        }
    }
}

/// Of what a storage wanted while its source heard nothing, the source hears the newest alone, and
/// how many it did not hear, by the numbers it counts them by; none of the cells wanted meanwhile
/// is given.
#[test]
fn a_wish_overtaken_before_it_is_taken_brings_nothing_and_is_counted() {
    let lib = library();
    for (name, on) in storages(&lib) {
        let log = new_log();
        let Some(mut p) = compiled(&receiving(&lib, name, on, strategy::<Following>(), true, log)) else { continue };
        let (mut feeder, heard) = fed(as_wanted);
        (0..3).for_each(|_| _ = run_far(&mut p, &mut feeder));
        let last = heard.lock().unwrap().heard.last().cloned().expect("heard");
        let said = asked_of(log).len();
        (0..5).for_each(|_| _ = run_unheard(&mut p, &mut feeder));
        let overtaken = asked_of(log).len() - said;
        assert!(overtaken >= 3, "{name} on {on}: asked meanwhile {overtaken} times");
        let given = run_far(&mut p, &mut feeder);
        let newest = heard.lock().unwrap().heard.last().cloned().unwrap();
        assert_eq!(heard.lock().unwrap().heard.iter().filter(|s| s.serial > last.serial).count(), 1, "{name} on {on}: one of them");
        assert_eq!(newest.as_of, asked_of(log)[newest.serial as usize - 1], "{name} on {on}");
        assert!(newest.serial > last.serial + 1, "{name} on {on}: those not heard, by the count: {last:?}, {newest:?}");
        let between = last.as_of + 1..newest.as_of;
        assert!(!between.is_empty() && between.clone().all(|v| !given.contains(&(10 * v))), "{name} on {on}: {between:?} of {given:?}");
        assert!(given.contains(&(10 * newest.as_of)), "{name} on {on}: {newest:?} of {given:?}");
    }
}

/// A storage whose state is on a GPU is read nothing of for its strategy: each run waits for the
/// device as often, reads as many bytes back and passes as many over gates as with all wanted.
#[test]
fn a_gpu_storages_state_adds_no_wait_and_no_copy() {
    let lib = library();
    for (name, ..) in receivers(&lib).into_iter().filter(|r| devices(&lib, r.0).len() > 1) {
        let counted = |picked: bool| {
            let mut p = compiled(&receiving(&lib, name, "gpu", strategy::<Following>(), picked, new_log()))?;
            let (mut feeder, log) = fed(along);
            let runs: Vec<(usize, usize)> = (0..6).map(|_| (run(&mut p, &mut feeder), (p.waits(), p.downloaded())).1).collect();
            assert_eq!(log.lock().unwrap().heard.is_empty(), !picked);
            let traffic = p.traffic();
            Some((runs, traffic.taken(), traffic.relayed()))
        };
        let Some(all) = counted(false) else { return eprintln!("SKIPPED: no device") };
        assert!(all.0.iter().all(|r| r.0 > 0), "it is asked for its cells: {all:?}");
        assert_eq!(counted(true).unwrap(), all, "{name}: waits and bytes read back a run, and over gates");
    }
}

/// Of information the edge does not hold the strategy is told at once that it cannot ever be had,
/// and it is asked again; the source hears nothing of it.
#[test]
fn information_the_edge_does_not_hold_comes_back_cannot_ever() {
    let lib = library();
    for (name, on) in storages(&lib) {
        let log = new_log();
        let Some(mut p) = compiled(&receiving(&lib, name, on, strategy::<Beyond>(), true, log)) else { continue };
        let (mut feeder, heard) = fed(along);
        (0..5).for_each(|_| _ = run(&mut p, &mut feeder));
        let heard = &heard.lock().unwrap().heard;
        assert!(!heard.is_empty() && heard.iter().all(|s| boxes(s) == [BOXES[1]] && s.entries[0].info == 0), "{name} on {on}: {heard:?}");
        let asked = asked_of(log);
        assert_eq!(asked.iter().filter(|a| **a == asked[0]).count(), 2, "{name} on {on}: again at once: {asked:?}");
        assert!(asked[2..].windows(2).all(|w| w[0] < w[1]), "{name} on {on}: told it for good: {asked:?}");
    }
}

/// By priority a storage wants what the heuristic names, the highest first, once it says anything:
/// nothing is said before. With nothing bound there it wants all there is. While all is wanted a
/// heuristic bound changes nothing: the pipeline compiled is the one without it.
#[test]
fn by_priority_a_storage_wants_what_the_heuristic_names() {
    let lib = library();
    let reading = |name: &str, on: &str, picked: &str, heuristic: bool| {
        let (_, _, input) = receivers(&lib).into_iter().find(|r| r.0 == name).expect("a receiver");
        let s = Pipeline::default();
        let instance = s.add(lib.listing(name).unwrap()).named("receiver").within(s.unit(&[on]).named("there")).knob(STRATEGY, picked);
        instance.read(input, s.input(&the_world::port(mr_core::PortRole::UNNAMED).category_name()).named("world"));
        if heuristic {
            instance.read(In::heuristic, s.input(&world_state::port(mr_core::PortRole::UNNAMED).category_name()).named("matters"));
        }
        let counts = s.add(Planted::Counts).named("counts");
        counts.read(In::volume, instance.out(Out::volume));
        s.output(counts.out(Out::cells)).named("cells");
        s.assembled(lib.clone()).unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let seen = |(b, priority): (Cuboid, f32)| Entry { mark: Mark::Seen, ..wanted(b, priority) };
    let named = State { serial: 1, entries: [(BOXES[0], 0.25), (BOXES[1], 4.0), (BOXES[2], 1.0)].map(seen).to_vec(), ..State::default() };
    for (name, on) in storages(&lib) {
        let Some(mut p) = compiled(&reading(name, on, "by_priority", true)) else { continue };
        let (mut feeder, log) = fed(along);
        (0..3).for_each(|_| _ = run(&mut p, &mut feeder));
        assert_eq!(log.lock().unwrap().heard, [], "{name} on {on}: the heuristic said nothing yet");
        let element = p.input_element("matters").unwrap().clone();
        let value: mr_core::Value = Box::new(named.value());
        p.set_input("matters", &element, (world_state::port(mr_core::PortRole::UNNAMED).stored.unwrap().upload)(&value)).unwrap();
        (0..3).for_each(|_| _ = run(&mut p, &mut feeder));
        let heard = log.lock().unwrap().heard.last().cloned().unwrap_or_else(|| panic!("{name} on {on}: nothing heard"));
        assert_eq!(boxes(&heard), [BOXES[1], BOXES[2], BOXES[0]], "{name} on {on}");
        let mut p = compiled(&reading(name, on, "by_priority", false)).expect("opened above");
        let (mut feeder, log) = fed(along);
        (0..3).for_each(|_| _ = run(&mut p, &mut feeder));
        let heard = &log.lock().unwrap().heard;
        assert!(!heard.is_empty() && heard.iter().all(|s| boxes(s) == [EVERYWHERE]), "{name} on {on}: {heard:?}");
        let made = |g: &Assembled| {
            let made = through(&g.pipeline, &g.library, Through::Back).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            (made.pipeline.instances.iter().map(|n| n.node.clone()).collect::<Vec<_>>(), made.pipeline.edges, made.library.nodes().len())
        };
        let (with, without) = (made(&reading(name, on, "all", true)), made(&reading(name, on, "all", false)));
        assert_eq!((&with.0, with.1.len(), with.2), (&without.0, without.1.len(), without.2), "{name} on {on}");
    }
    let told = State { entries: vec![Entry { mark: Mark::CannotEver, ..wanted(BOXES[1], 0.0) }], ..State::default() };
    let wants = ByPriority.wants(&State::default(), &told, &[Some(&named)], &Knobs::default());
    assert_eq!(wants.iter().map(|e| e.lo).collect::<Vec<_>>(), [BOXES[2].0, BOXES[0].0], "but what the source can never give");
}

/// What a storage wants of a world reaches the supplier giving it in parts: the storage holds the
/// cells of the boxes its strategy wants, each box whole or not at all, and never another cell; and
/// the strategy is told that they were given.
#[test]
fn a_storage_holds_of_a_world_what_its_strategy_wants_and_no_more() {
    let lib = library();
    let feed: fn(&str) -> Option<mr_parts::NewFeed> = |path| (path == "volume").then_some(row as mr_parts::NewFeed);
    let world = ("row", mr_parts::World { feed, settings: &[], small: &[], ..mr_parts::worlds().swap_remove(0).1 });
    for (name, on) in storages(&lib) {
        let log = new_log();
        let Some(mut p) = compiled(&receiving(&lib, name, on, strategy::<OfRow>(), true, log)) else { continue };
        let mut feeder = Feeder::among(std::slice::from_ref(&world), &p.inputs(), &[]).unwrap();
        let both: Vec<u32> = (3..10).chain(20..31).collect();
        // The world is made on a thread of its own, however long that takes.
        let given = (0..1_000_000).any(|_| {
            std::thread::yield_now();
            let held = run(&mut p, &mut feeder);
            assert!([&[], &both[..7], &both[7..], &both].contains(&&held[..]), "{name} on {on}: {held:?}");
            held == both
        });
        assert!(given, "{name} on {on}: never given");
        (0..3).for_each(|_| assert_eq!(run(&mut p, &mut feeder), both, "{name} on {on}"));
        assert_eq!(asked_of(log).last(), Some(&2), "{name} on {on}: told of both");
    }
}

/// [`InPieces`] of 16 cells a side, with the log every strategy planted here has.
#[derive(Default)]
struct Pieces(InPieces);
impl Strategy for Pieces {
    const NAME: &'static str = "own_pieces";
    const KNOBS: &'static [KnobDecl] = LOG;
    fn wants(&mut self, own: &State, told: &State, _: &[Option<&State>], _: &Knobs) -> Vec<Entry> {
        self.0.wants(own, told, &[None], &Knobs { values: vec![("piece", 16.0)], ..Knobs::default() })
    }
    fn hints(&self, own: Hints) -> Hints {
        self.0.hints(own)
    }
}

/// A storage asking for a world in pieces is given all of it, one piece after another, by the
/// world's own source, which says where its next cells lie; the end of it brings no more.
#[test]
fn a_storage_takes_a_world_in_pieces() {
    let lib = library();
    let feed: fn(&str) -> Option<mr_parts::NewFeed> = |path| (path == "volume").then_some(row as mr_parts::NewFeed);
    let world = ("row", mr_parts::World { feed, settings: &[], small: &[], ..mr_parts::worlds().swap_remove(0).1 });
    for (name, on) in storages(&lib) {
        let Some(mut p) = compiled(&receiving(&lib, name, on, strategy::<Pieces>(), true, new_log())) else { continue };
        let mut feeder = Feeder::among(std::slice::from_ref(&world), &p.inputs(), &[]).unwrap();
        let mut counts = vec![];
        // The world is made on a thread of its own, however long that takes.
        let given = (0..1_000_000).any(|_| {
            std::thread::yield_now();
            let held = run(&mut p, &mut feeder);
            assert!(held.iter().copied().eq(0..held.len() as u32), "{name} on {on}: {held:?}");
            counts.push(held.len());
            held.len() == ROW as usize
        });
        counts.dedup();
        assert!(given, "{name} on {on}: never given");
        assert_eq!(counts, (0..=ROW as usize / 16).map(|k| 16 * k).collect::<Vec<_>>(), "{name} on {on}");
        (0..3).for_each(|_| assert_eq!(run(&mut p, &mut feeder).len(), ROW as usize, "{name} on {on}"));
    }
}

/// A world whose setting changes is taken in pieces again, all of it, whether the one before was
/// taken whole or half: at the end the storage holds the cells of the new one alone, as of that one
/// opened anew, and at no run a cell that neither has.
#[test]
fn a_world_changed_is_taken_in_pieces_again() {
    const LONG: u32 = 160;
    /// A row of [`LONG`] cells, from where its setting says.
    fn row_from(values: &[f64]) -> mr_parts::Feed {
        let from = values[0] as i32;
        let mut cells: Vec<[i32; 3]> = (from..from + LONG as i32).map(|x| [x, 0, 0]).collect();
        Box::new(move || words_of_cells(&std::mem::take(&mut cells)))
    }
    const FROM: &[KnobDecl] = &[KnobDecl { name: "from", default: Some(0.0), range: Some((0.0, 200.0)), step: 1.0, doc: "where", ..KnobDecl::NONE }];
    let lib = library();
    let feed: fn(&str) -> Option<mr_parts::NewFeed> = |path| (path == "volume").then_some(row_from as mr_parts::NewFeed);
    let world = ("row", mr_parts::World { feed, settings: FROM, small: &[], ..mr_parts::worlds().swap_remove(0).1 });
    let mut wrong = vec![];
    for (name, on) in storages(&lib) {
        for (taken, from) in [(LONG, 100), (LONG / 2, 40), (LONG / 2, 200), (0, 40)] {
            let Some(mut p) = compiled(&receiving(&lib, name, on, strategy::<Pieces>(), true, new_log())) else { continue };
            let mut feeder = Feeder::among(std::slice::from_ref(&world), &p.inputs(), &[]).unwrap();
            // Each world is made on a thread of its own, however long that takes.
            let mut until = |feeder: &mut Feeder, whole: &dyn Fn(&[u32]) -> bool| {
                let mut held = vec![];
                (0..50_000).any(|_| {
                    std::thread::yield_now();
                    held = run(&mut p, feeder);
                    let of = |from: u32| held.iter().all(|x| (from..from + LONG).contains(x));
                    assert!(of(0) || of(from), "{name} on {on}: {held:?}");
                    whole(&held)
                });
                held
            };
            assert_eq!(until(&mut feeder, &|held| held.len() as u32 >= taken).len() as u32, taken, "{name} on {on}");
            feeder.set(VOLUME, "from", f64::from(from)).unwrap();
            let held = until(&mut feeder, &|held| held.iter().copied().eq(from..from + LONG));
            if !held.iter().copied().eq(from..from + LONG) {
                wrong.push(format!("{name} on {on}, {taken} taken of the one before: {} cells of the one from {from}", held.len()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Storage `name` on the device `on`, wanting what the strategy `given` says, else by priority what
/// the input `matters` names, reading a
/// source of the section `source` alone, logged in `log`; its cells asked for, the storage `apart`:
/// a section of its own too.
fn of_a_source(lib: &Library, (name, on): (&str, &str), given: Option<Choice>, apart: bool, log: &Arc<Mutex<Log>>) -> Assembled {
    let of = log.clone();
    let source = Node {
        inputs: vec![world_state::port(In::wanted).hears("changes")],
        outputs: vec![the_world::port(Out::changes).gives("volume"), world_state::port(Out::told).says("changes")],
        functions: vec![FnDecl {
            reads: vec![In::wanted.read(Access::AtAny)],
            writes: [Out::changes, Out::told].map(|role| role.write(mr_core::Out::One)).to_vec(),
            apis: lib.native_apis(),
            pure: false,
            ..FnDecl::new("give", Domain::Once)
        }],
        doc: "A planted source.",
        ..Node::new(mr_core::instance_maker(move |_| Box::new(Source(of.clone()))))
    };
    let mut lib = lib.clone();
    lib.nodes_mut().push((Planted::Source.name(), mr_core::node_maker(move || source.clone())));
    let (_, _, input) = receivers(&lib).into_iter().find(|r| r.0 == name).expect("a receiver");
    let s = Pipeline::default();
    let instance = s.add(lib.listing(name).unwrap()).named("receiver").within(s.unit(&[on]).named("there"));
    instance.read(input, s.add(Planted::Source).named("source").out(Out::changes)).asynchronous();
    if let Some(given) = given {
        let named = given.name();
        instance.choice(given).knob(STRATEGY, named);
    } else {
        instance.knob(STRATEGY, "by_priority").read(In::heuristic, s.input(&world_state::port(mr_core::PortRole::UNNAMED).category_name()).named("matters"));
    }
    let counts = s.add(Planted::Counts).named("counts");
    counts.read(In::volume, instance.out(Out::volume));
    let seen = s.add(Planted::Reads).named("seen");
    let edge = seen.read(In::cells, counts.out(Out::cells));
    if apart {
        edge.asynchronous();
    }
    s.output(seen.out(Out::cells)).named("cells");
    s.assembled(lib).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Sets that the box `at` matters, as state number `serial` of what says so, and makes a run.
fn run_naming(p: &mut CompiledPipeline, at: Cuboid, serial: u32) {
    let element = p.input_element("matters").unwrap().clone();
    let named = State { serial, entries: vec![Entry { mark: Mark::Seen, ..wanted(at, 1.0) }], ..State::default() };
    p.set_input("matters", &element, named.words()).unwrap();
    p.next_values().unwrap_or_else(|e| panic!("{e}"));
}

/// A source inside a pipeline begun over hears again what its storage wants, though that is no other
/// than before and what says it is called for no other cause.
#[test]
fn a_source_begun_over_hears_the_wish_that_stands() {
    let lib = library();
    for (name, on) in storages(&lib) {
        let log = Arc::<Mutex<Log>>::default();
        let Some(mut p) = compiled(&of_a_source(&lib, (name, on), None, false, &log)) else { continue };
        (0..4).for_each(|_| run_naming(&mut p, BOXES[0], 1));
        for turn in 0..3 {
            p.settle();
            log.lock().unwrap().heard.clear();
            p.start_over("source").unwrap();
            for _ in 0..4 {
                run_naming(&mut p, BOXES[0], 1);
                p.settle();
            }
            let heard = &log.lock().unwrap().heard;
            assert!(heard.last().is_some_and(|s| boxes(s) == [BOXES[0]]), "{name} on {on}, begun over {turn} times: {heard:?}");
        }
    }
}

/// Of a source at a pace of its own: held while its storage wants one thing after another, it hears
/// the newest alone, and by its number how many it did not; the same wanted again has no number of
/// its own, and makes the source run no more than its storage takes values.
#[test]
fn a_source_of_its_own_pace_hears_the_newest_wish_and_the_same_once() {
    let lib = library();
    for (name, on) in storages(&lib) {
        let log = Arc::<Mutex<Log>>::default();
        let Some(mut p) = compiled(&of_a_source(&lib, (name, on), None, false, &log)) else { continue };
        let mut serial = 0;
        let mut next = |p: &mut CompiledPipeline, at: Cuboid| {
            serial += 1;
            run_naming(p, at, serial);
        };
        (0..4).for_each(|_| next(&mut p, BOXES[0]));
        let heard = || log.lock().unwrap().heard.iter().map(|s| (s.serial, boxes(s))).collect::<Vec<_>>();
        let first = heard();
        assert!(!first.is_empty() && first.iter().all(|h| *h == (1, vec![BOXES[0]])), "{name} on {on}: {first:?}");
        let hold = p.pause("source", "give").expect("a section of its own");
        // Four wishes, each said by the end of the run it is wanted in or of the next.
        for at in [BOXES[1], BOXES[2], BOXES[1], BOXES[1], BOXES[2], BOXES[2]] {
            next(&mut p, at);
        }
        assert_eq!(heard(), first, "{name} on {on}: held");
        drop(hold);
        (0..3).for_each(|_| next(&mut p, BOXES[2]));
        let since = heard()[first.len()..].to_vec();
        assert!(!since.is_empty() && since.iter().all(|h| *h == (5, vec![BOXES[2]])), "{name} on {on}: three unheard: {since:?}");
        let before = log.lock().unwrap().given;
        (0..8).for_each(|_| next(&mut p, BOXES[2]));
        let runs = log.lock().unwrap().given - before;
        assert!((7..=8).contains(&runs), "{name} on {on}: {runs} runs for 8 values taken");
    }
}

/// What says which boxes matter begins again and counts from less: what it says since stands, for
/// the strategy reading it in every run and for one held while states from before and since wait for
/// it together, and the source hears what is wanted by it.
#[test]
fn what_a_maker_begun_again_says_stands_though_it_counts_from_less() {
    let lib = library();
    for (name, on) in storages(&lib) {
        let log = Arc::<Mutex<Log>>::default();
        let Some(mut p) = compiled(&of_a_source(&lib, (name, on), None, false, &log)) else { continue };
        let heard = || log.lock().unwrap().heard.last().map(boxes);
        (6..10).for_each(|serial| run_naming(&mut p, BOXES[0], serial));
        assert_eq!(heard(), Some(vec![BOXES[0]]), "{name} on {on}: before");
        (1..5).for_each(|serial| run_naming(&mut p, BOXES[1], serial));
        assert_eq!(heard(), Some(vec![BOXES[1]]), "{name} on {on}: begun again");
        let hold = p.pause("receiver", "wish").expect("a section of its own");
        run_naming(&mut p, BOXES[0], 5);
        run_naming(&mut p, BOXES[2], 1);
        assert_eq!(heard(), Some(vec![BOXES[1]]), "{name} on {on}: held");
        drop(hold);
        // Nothing is said again: what waited is all there is.
        (0..4).for_each(|_| _ = p.next_values().unwrap_or_else(|e| panic!("{e}")));
        assert_eq!(heard(), Some(vec![BOXES[2]]), "{name} on {on}: begun again while held");
    }
}

/// Gives one cell a run and hears nothing.
struct Deaf(i32);

impl DynInstance for Deaf {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += 1;
        // The world's volume, the member written, stands for its port.
        io.write::<volume::Value>(Out::changes, Arc::new(vec![volume::Change { cell: [self.0, 0, 0], material: 1 }]));
    }
}

/// Of a source that hears nothing nobody reads what is wanted: the strategy is never run, and it is
/// no hindrance where the storage's state is on a device it has no code for; each run taken
/// settled, the source a section one value ahead, the storage is given what it always is.
#[test]
fn a_strategy_nobody_hears_is_no_hindrance() {
    let mut lib = library();
    let source = Node {
        outputs: vec![the_world::port(Out::changes).gives("volume")],
        functions: vec![FnDecl {
            writes: vec![Out::changes.write(mr_core::Out::One)],
            apis: lib.native_apis(),
            // Of the run alone: what it counts by is not stated kept, or it would have to be told
            // who begins over.
            pure: false,
            ..FnDecl::new("give", Domain::Once)
        }],
        doc: "A planted source hearing nothing.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Deaf(0))))
    };
    lib.nodes_mut().push((Planted::Deaf.name(), mr_core::node_maker(move || source.clone())));
    for (name, on) in storages(&lib) {
        let (log, (_, _, input)) = (new_log(), receivers(&lib).into_iter().find(|r| r.0 == name).expect("a receiver"));
        let s = Pipeline::default();
        let instance = s.add(lib.listing(name).unwrap()).named("receiver").within(s.unit(&[on]).named("there")).choice(strategy::<ThreeBoxes>());
        instance.knob("log", f64::from(log)).knob(STRATEGY, ThreeBoxes::NAME);
        instance.read(input, s.add(Planted::Deaf).named("source").out(Out::changes));
        let counts = s.add(Planted::Counts).named("counts");
        counts.read(In::volume, instance.out(Out::volume));
        s.output(counts.out(Out::cells)).named("cells");
        let Some(mut p) = compiled(&s.assembled(lib.clone()).unwrap_or_else(|e| panic!("{name}: {e}"))) else { continue };
        for n in 1..=4 {
            p.settle();
            // The first run holds no world yet: the source begins with it.
            assert_eq!(p.next_values().unwrap_or_else(|e| panic!("{e}"))[0].words[..], (1..n).collect::<Vec<_>>(), "{name} on {on}");
        }
        assert_eq!(asked_of(log), Vec::<u32>::new(), "{name} on {on}: asked for nobody");
    }
}

/// Lets the sections of `p`, asked for nothing more, come to rest; refused where they drive each
/// other: by the calls they make, which end where all they owe is done, however long a device or
/// a loaded machine takes to do it.
fn comes_to_rest(p: &CompiledPipeline) -> Result<(), String> {
    let calls = || p.ran_on().into_iter().flat_map(|r| r.calls).collect::<Vec<_>>();
    let sum = |c: &[(String, u64)]| c.iter().map(|c| c.1).sum::<u64>();
    let before = sum(&calls());
    while !p.settled() {
        let now = calls();
        if sum(&now) > before + 10_000 {
            return Err(format!("never at rest: the sections drive each other: {now:?}"));
        }
        std::thread::yield_now();
    }
    Ok(())
}

/// `g` compiled, its sections running freely; none where its device cannot be opened.
fn running_freely(g: &Assembled) -> Option<CompiledPipeline> {
    let options = Options { merge: mr_core::Merge::Off, ..Options::default() };
    match CompiledPipeline::compile_with(&g.pipeline, &g.library, options) {
        Err(e) if e.iter().any(|e| e.why == mr_core::Why::unopened()) => None,
        p => Some(p.unwrap_or_else(|e| panic!("{e:?}"))),
    }
}

/// Source, storage and strategy, each a section running freely, do not drive each other: once what
/// is wanted was heard and nobody asks for more, all stand.
#[test]
fn a_source_its_storage_and_its_strategy_come_to_rest() {
    let lib = library();
    for (name, on) in storages(&lib) {
        let log = Arc::<Mutex<Log>>::default();
        let Some(mut p) = running_freely(&of_a_source(&lib, (name, on), None, true, &log)) else { continue };
        let mut serial = 0;
        for at in BOXES {
            // Said while the sections run, a few times over, then nothing more; a section waiting
            // for room goes on only as a run takes its value.
            let heard = (0..10).any(|_| {
                for _ in 0..3 {
                    serial += 1;
                    run_naming(&mut p, at, serial);
                }
                comes_to_rest(&p).unwrap_or_else(|e| panic!("{name} on {on}: {e}"));
                log.lock().unwrap().heard.last().is_some_and(|s| boxes(s) == [at])
            });
            assert!(heard, "{name} on {on}: at rest, {at:?} not heard");
        }
    }
}

/// So they do whose strategy wants another box of every state its storage is in, which what the
/// source then gives makes another: what is wanted has no source run.
#[test]
fn a_strategy_wanting_something_new_of_every_state_drives_nobody() {
    let lib = library();
    for (name, on) in storages(&lib) {
        let log = Arc::<Mutex<Log>>::default();
        let Some(mut p) = running_freely(&of_a_source(&lib, (name, on), Some(strategy::<Following>()), true, &log)) else { continue };
        for _ in 0..10 {
            p.next_values().unwrap_or_else(|e| panic!("{e}"));
            comes_to_rest(&p).unwrap_or_else(|e| panic!("{name} on {on}: {e}"));
        }
        assert!(log.lock().unwrap().heard.windows(2).any(|w| boxes(&w[0]) != boxes(&w[1])), "{name} on {on}: one box after another");
    }
}

/// A storage starting over while a state it said waits to be heard counts on: what the source hears
/// then is the newest, of a number no state had, and all it holds is given it anew.
#[test]
fn a_storage_starting_over_counts_its_states_on() {
    let lib = library();
    for (name, on) in storages(&lib) {
        let log = new_log();
        let Some(mut p) = compiled(&receiving(&lib, name, on, strategy::<Following>(), true, log)) else { continue };
        let (mut feeder, heard) = fed(along);
        (0..4).for_each(|_| _ = run_far(&mut p, &mut feeder));
        // Some wait unheard, and the node is made anew: a knob of its strategy's own is one of its.
        (0..2).for_each(|_| _ = run_unheard(&mut p, &mut feeder));
        let said = asked_of(log).len() as u32;
        p.set_knob("receiver", "log", f64::from(log + 1)).unwrap();
        let given = (0..3).map(|_| run_far(&mut p, &mut feeder)).last().unwrap();
        assert_eq!(given, (1..=9).collect::<Vec<_>>(), "{name} on {on}: all it held, given anew");
        assert!(!asked_of(log + 1).is_empty(), "{name} on {on}: made anew");
        let heard = &heard.lock().unwrap().heard;
        assert!(heard.windows(2).all(|w| w[0].serial < w[1].serial), "{name} on {on}: {heard:?}");
        assert!(heard.last().unwrap().serial > said, "{name} on {on}: after the {said} said before: {heard:?}");
    }
}

/// Everywhere is every cell, so what covers it covers any box.
#[test]
fn everywhere_covers_every_box() {
    assert!(BOXES.iter().all(|&b| wanted(EVERYWHERE, 0.0).covers(&wanted(b, 0.0))));
}
