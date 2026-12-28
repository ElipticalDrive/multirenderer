//! Worlds given in parts: a planted receiver keeping what it is given and wanting the boxes a test
//! says, fed by every world, by planted providers held by a latch, and by a planted world whose
//! making is held.
use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::ThreadId;

use mr_core::asking::Request;

use mr_core::{
    Access, Node, Domain, DynInstance, Element, FnDecl, InputRole, InputValue, Io, Knobs,
    OutputRole, Port, CompiledPipeline, Pipeline,
};

use crate::boxes::Cuboid;
use super::volume::{self, Change};
use super::in_pieces::InPieces;
use super::parted::{Answer, Parted, Provider};
use super::strategy::Strategy as _;
use super::world_state::{self, Entry, Mark, State};
use crate::{Clock, Fed, Feeder, World};
use mr_core::asking::Source;
use mr_core::pipeline::Part as _;

mr_core::roles! { in { told, changes } out { runs, wish } }

mr_core::parts! { Planted { Keeps = "keeps" } }

/// The full cells of a world, or of what a receiver holds.
type Held = BTreeMap<[i32; 3], u16>;

fn taken(held: &mut Held, words: &[u32]) {
    for c in words.as_chunks::<{ Change::WORDS }>().0.iter().map(|w| Change::read(w)) {
        if c.material == 0 { held.remove(&c.cell) } else { held.insert(c.cell, c.material) };
    }
}

/// `whole`, the boxes `at` alone.
fn within(whole: &Held, at: &[Entry]) -> Held {
    let inside = |c: &[i32; 3]| at.iter().any(|e| e.holds(*c));
    whole.iter().filter(|c| inside(c.0)).map(|(c, m)| (*c, *m)).collect()
}

/// The box `lo..hi`, wanted.
fn wish(lo: [i32; 3], hi: [i32; 3], priority: f32) -> Entry {
    Entry { lo, hi, info: 0, priority, mark: Mark::Wanted, as_of: 0 }
}

fn marked(told: &State, mark: Mark) -> Vec<Entry> {
    marked_of(&told.entries, mark)
}

fn marked_of(entries: &[Entry], mark: Mark) -> Vec<Entry> {
    entries.iter().filter(|e| e.mark == mark).copied().collect()
}

fn place(e: &Entry) -> Cuboid {
    (e.lo, e.hi)
}

/// A planted receiver, as a test sees it: what it wants, and what it was given.
#[derive(Default)]
struct Seen {
    wants: Vec<Entry>,
    held: Held,
    told: State,
    runs: u32,
}

struct Keeps(Arc<Mutex<Seen>>);

impl DynInstance for Keeps {
    fn call(&mut self, _: usize, io: &mut Io) {
        let mut s = self.0.lock().unwrap();
        s.runs += 1;
        // The world's volume, the member read, stands for its port.
        for c in io.read::<volume::Value>(In::changes).iter() {
            if c.material == 0 { s.held.remove(&c.cell) } else { s.held.insert(c.cell, c.material) };
        }
        if let Some(told) = io.read_value(In::told).and_then(|v| v.downcast_ref::<world_state::Value>().expect("a state").state()) {
            s.told = told;
        }
        io.write(Out::runs, vec![s.runs]);
        io.write(Out::wish, State { serial: s.runs, as_of: s.told.serial, entries: s.wants.clone(), ..State::default() }.value());
    }
}

/// A pipeline of one receiver, seen by what it is given with.
fn receiving() -> (CompiledPipeline, Arc<Mutex<Seen>>) {
    let seen = Arc::<Mutex<Seen>>::default();
    let of = seen.clone();
    let runs = Port::of::<Vec<u32>>("runs").stored(mr_core::Stored::new(1, |v| v.downcast_ref::<Vec<u32>>().expect("runs").clone(), |w, _, _| Box::new(w.to_vec())));
    let some = [mr_core::Choice::new::<Keeps>(mr_core::strategy::STRATEGY, "some", &[], ())];
    let keeps = Node {
        inputs: vec![super::port(In::changes).reads("volume").strategies(some), world_state::port(In::told).hears("changes")],
        outputs: vec![runs, world_state::port(Out::wish).says("changes")],
        functions: vec![FnDecl {
            reads: [In::changes, In::told].map(|role| role.read(Access::AtAny)).to_vec(),
            writes: [Out::runs, Out::wish].map(|role| role.write(mr_core::Out::One)).to_vec(),
            apis: crate::library().native_apis(),
            pure: false,
            ..FnDecl::new("f", Domain::Once)
        }],
        doc: "A planted receiver.",
        ..Node::new(mr_core::instance_maker(move |_: &Knobs| Box::new(Keeps(of.clone()))))
    };
    let mut lib = crate::library();
    lib.nodes_mut().push((Planted::Keeps.name(), mr_core::node_maker(move || keeps.clone())));
    let s = Pipeline::default();
    let world = s.input(&super::port(mr_core::PortRole::UNNAMED).category_name()).named("world");
    let instance = s.add(Planted::Keeps).named("keeps");
    instance.read(In::changes, world);
    s.output(instance.out(Out::runs)).named("runs");
    let g = s.built().unwrap_or_else(|e| panic!("{e}"));
    (CompiledPipeline::compile(&g, &lib).unwrap_or_else(|e| panic!("{e:?}")), seen)
}

/// The input node of the world's changes, as a pipeline holds it.
const VOLUME: &str = "world.volume";

/// A pipeline of one receiver fed by the world `world`, its settings the small ones it states; and
/// the settings' values.
fn fed_by(world: (&'static str, World)) -> (Fed, Arc<Mutex<Seen>>, Vec<f64>) {
    let (p, seen) = receiving();
    let mut feeder = Feeder::among(std::slice::from_ref(&world), &p.inputs(), &[]).unwrap();
    let mut values = world.1.defaults();
    for (name, value) in world.1.small {
        let k = world.1.settings.iter().position(|s| s.name == *name).expect("a setting it has");
        values[k] = world.1.settings[k].rounded(*value);
        feeder.set(VOLUME, name, *value).unwrap();
    }
    (Fed::of(p, feeder), seen, values)
}

/// Makes the run `f` until it says so, giving way in between to what works beside it: no run waits
/// for that, so how many it takes is not known, but that they end is.
fn until(what: &str, mut f: impl FnMut() -> bool) {
    let came = (0..10_000_000).any(|_| {
        std::thread::yield_now();
        f()
    });
    assert!(came, "never: {what}");
}

/// Every world, its receiver wanting boxes of odd sides, then more of them, then one holding all:
/// at every value it holds what the world has then in the boxes it is told were given, and nothing
/// else; at the end the world, cell for cell. A world to come is among them.
#[test]
fn every_world_loads_in_parts_to_the_same_world() {
    let mut whole_at_once = vec![];
    for (name, world) in crate::worlds() {
        let (mut fed, seen, values) = fed_by((name, world.clone()));
        let mut feed = (world.feed)("volume").expect("a world's volume")(&values);
        let (mut truth, first) = (Held::new(), feed());
        taken(&mut truth, &first);
        assert!(!truth.is_empty(), "{name}: no cell");
        let lo = [0, 1, 2].map(|a| truth.keys().map(|c| c[a]).min().unwrap() - 1);
        let hi = [0, 1, 2].map(|a| truth.keys().map(|c| c[a]).max().unwrap() + 2);
        let side = [0, 1, 2].map(|a| ((hi[a] - lo[a]) / 3) | 1);
        let boxes: Vec<Entry> = (0..64i32)
            .map(|k| {
                let from = [0, 1, 2].map(|a| lo[a] + ((k >> (2 * a)) & 3) * side[a]);
                wish(from, [0, 1, 2].map(|a| from[a] + side[a]), (k * 37 % 64) as f32)
            })
            .collect();
        let some: Vec<Entry> = boxes.iter().step_by(3).copied().collect();
        // Beyond anything the edits reach, of odd sides.
        let all = vec![wish(lo.map(|c| c - 100_001), hi.map(|c| c + 100_000), 0.0)];
        let mut first = Some(());
        for wants in [some, boxes, all] {
            seen.lock().unwrap().wants = wants.clone();
            until(&format!("{name} given"), || {
                if first.take().is_none() {
                    taken(&mut truth, &feed());
                }
                fed.run_once().unwrap_or_else(|e| panic!("{name}: {e}"));
                let s = seen.lock().unwrap();
                let given = marked(&s.told, Mark::Given);
                assert_eq!(s.told.serial, s.runs, "{name}");
                assert!(s.held == within(&truth, &given), "{name}, value {}: {} boxes given", s.runs, given.len());
                if s.runs == 1 && !s.held.is_empty() {
                    whole_at_once.push(name);
                }
                wants.iter().all(|w| given.iter().any(|g| g.covers(w)))
            });
        }
        assert!(seen.lock().unwrap().held == truth, "{name}: the world");
    }
    assert_eq!(whole_at_once, Vec::<&str>::new(), "given before anything was wanted");
}

/// What a planted provider has, and whether it is let go yet.
#[derive(Default)]
struct Store {
    cells: Held,
    ready: bool,
    /// The boxes it was asked for.
    asked: Vec<Cuboid>,
    /// What changed since it was last asked.
    changed: Vec<Change>,
}

/// Has the cells of a store, of the boxes `of` tells; where the store is not ready, not yet.
struct Partial(Arc<Mutex<Store>>, fn(&Entry) -> bool);

impl Provider for Partial {
    fn changed(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.0.lock().unwrap().changed)
    }
    fn give(&mut self, asked: &Entry) -> Answer {
        let mut s = self.0.lock().unwrap();
        s.asked.push(place(asked));
        match (self.1(asked), s.ready) {
            (false, _) => Answer::Lacks,
            (true, false) => Answer::NotNow,
            (true, true) => Answer::Has(within(&s.cells, std::slice::from_ref(asked)).into_iter().map(Change::from).collect()),
        }
    }
    fn first(&self, (lo, hi): Cuboid, side: i32, known: &dyn Fn(Cuboid) -> bool) -> Option<Cuboid> {
        let s = self.0.lock().unwrap();
        let of_it = s.cells.keys().filter(|&&c| s.ready && wish(lo, hi, 0.0).holds(c) && !known((c, c.map(|v| v + 1))));
        of_it.map(|&c| cube(c, side)).min_by_key(|&([x, y, z], _)| [z, y, x])
    }
}

/// The aligned cube of `side` cells a side `cell` lies in.
fn cube(cell: [i32; 3], side: i32) -> Cuboid {
    let lo = cell.map(|v| v.div_euclid(side) * side);
    (lo, lo.map(|v| v + side))
}

/// The cells of a cube of 12 a side from (-6, -6, -6) that `full` tells, each of a material of its
/// place.
fn cells(full: impl Fn([i32; 3]) -> bool) -> Held {
    let all = (0..12 * 12 * 12).map(|i| [i % 12 - 6, i / 12 % 12 - 6, i / 144 - 6]);
    all.filter(|&c| full(c)).map(|c| (c, (c[0] + 7) as u16)).collect()
}

/// Two boxes of odd sides, apart: below and from x = 1 on.
const LOW: Cuboid = ([-5, -6, -3], [0, 1, 4]);
const HIGH: Cuboid = ([1, -5, -6], [4, 6, 5]);

/// Of two providers the first never answers for the boxes it has, wanted most: every run is made all
/// the same, what the second has is given in the run after it is wanted, and the first's box is told
/// as not now, and is given in the run after the first has it. A box neither has is told as one that
/// cannot ever be given, as is information of a box beside its cells.
#[test]
fn a_provider_that_never_answers_holds_no_run() {
    let (mut p, seen) = receiving();
    let world = cells(|c| (c[0] + c[1] + c[2]) % 3 != 0);
    let store = |ready| Arc::new(Mutex::new(Store { cells: world.clone(), ready, ..Store::default() }));
    let (slow, quick) = (store(false), store(true));
    let input = p.inputs().into_iter().find(|i| i.0 == VOLUME).expect("the changes");
    let mut feeder = Feeder::among(&[], &p.inputs(), &[]).unwrap();
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(Partial(slow.clone(), |e| e.hi[0] <= 0)), Box::new(Partial(quick.clone(), |e| e.hi[0] <= 6))];
    let parted = Parted::of(providers, feeder.clock());
    feeder.supplying(&input, Box::new(parted)).unwrap();
    let nowhere = ([7, 0, 0], [8, 3, 5]);
    let apart = Entry { info: 2, ..wish(HIGH.0, HIGH.1, 0.0) };
    seen.lock().unwrap().wants = vec![wish(HIGH.0, HIGH.1, 1.0), wish(LOW.0, LOW.1, 2.0), wish(nowhere.0, nowhere.1, 3.0), apart];
    let places = |mark| marked(&seen.lock().unwrap().told, mark).iter().map(place).collect::<Vec<_>>();
    for run in 1..=20 {
        feeder.feed(&mut p).unwrap();
        assert_eq!(p.next_values().unwrap()[0].words[..], [run]);
        let (given, not_now) = if run == 1 { (vec![], vec![]) } else { (vec![HIGH], vec![LOW]) };
        assert_eq!((places(Mark::Given), places(Mark::NotNow)), (given.clone(), not_now), "run {run}");
        assert_eq!(places(Mark::CannotEver), if run == 1 { vec![] } else { vec![nowhere, HIGH] }, "run {run}");
        let given: Vec<Entry> = given.iter().map(|g| wish(g.0, g.1, 0.0)).collect();
        assert_eq!(seen.lock().unwrap().held, within(&world, &given), "run {run}");
    }
    assert!(!quick.lock().unwrap().asked.contains(&LOW), "what the first will have is asked of no other");
    slow.lock().unwrap().ready = true;
    feeder.feed(&mut p).unwrap();
    p.next_values().unwrap();
    assert_eq!((places(Mark::Given), places(Mark::NotNow)), (vec![LOW, HIGH], vec![]));
    let both = [LOW, HIGH].map(|g| wish(g.0, g.1, 0.0));
    assert_eq!(seen.lock().unwrap().held, within(&world, &both));
}

/// Whether the planted world may be made, and what wakes its making.
static MAY: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// The thread the runs are made on, which is what lets the world be made.
static RUNS: OnceLock<ThreadId> = OnceLock::new();

/// The feed of a world whose making is held until [`MAY`]: 64 cells, then one more a value. Made
/// where the runs are it would wait for ever, so it fails there.
fn held_back(_: &[f64]) -> crate::Feed {
    assert_ne!(RUNS.get(), Some(&std::thread::current().id()), "a run waits for the world to be made");
    drop(MAY.1.wait_while(MAY.0.lock().unwrap(), |may| !*may).unwrap());
    let mut k = 0;
    Box::new(move || {
        let from = if k == 0 { 0 } else { 63 + k };
        k += 1;
        (from..63 + k).flat_map(|x| [x, 0, 0, 1]).collect()
    })
}

/// While a world is made, however long, every run is made and its receiver told that what it wants
/// cannot be given now; then it is given the world as of that value, no change of it lost.
#[test]
fn a_world_never_made_holds_no_run() {
    RUNS.set(std::thread::current().id()).expect("set once");
    let feed: crate::feed::Member = |path| (path == "volume").then_some(held_back as crate::NewFeed);
    let (_, one) = crate::worlds().swap_remove(0);
    let (mut fed, seen, _) = fed_by(("held_back", World { feed, settings: &[], small: &[], ..one }));
    let at = ([0, -2, 0], [i32::MAX, 3, 1]);
    seen.lock().unwrap().wants = vec![wish(at.0, at.1, 0.0)];
    let mut one_run = || {
        fed.run_once().unwrap();
        let s = seen.lock().unwrap();
        let of = |mark| marked(&s.told, mark).iter().map(place).collect::<Vec<_>>();
        (s.runs, s.held.len() as u32, of(Mark::NotNow), of(Mark::Given))
    };
    for run in 1..=50 {
        assert_eq!(one_run(), (run, 0, if run == 1 { vec![] } else { vec![at] }, vec![]));
    }
    *MAY.0.lock().unwrap() = true;
    MAY.1.notify_all();
    until("the world made", || !one_run().3.is_empty());
    let (runs, held, not_now, given) = one_run();
    assert_eq!((held, not_now, given), (63 + runs, vec![], vec![at]));
}

/// The words of what a receiver wants, its state number `serial`.
fn wanting(serial: u32, entries: &[Entry]) -> Vec<u32> {
    State { serial, entries: entries.to_vec(), ..State::default() }.words()
}

/// A receiver that takes several values at once, the changes joined and of what is told the newest
/// alone, holds what is told there and nothing else: an answer to a wish overtaken since, its value
/// overtaken before it was taken, is told in the newest too, as are the changes since of its cells.
/// A wish overtaken before it was answered is answered never.
#[test]
fn an_answer_overtaken_is_whole_in_the_newest_told() {
    let never = ([5, 0, 0], [6, 1, 1]);
    for at_once in 1..=6 {
        let world = cells(|c| c[1] % 2 == 0);
        let store = Arc::new(Mutex::new(Store { cells: world, ready: true, ..Store::default() }));
        let late = Arc::new(Mutex::new(Store { cells: cells(|_| true), ..Store::default() }));
        let mut parted = Parted::of(vec![Box::new(Partial(late.clone(), |e| e.lo[0] == 5)), Box::new(Partial(store.clone(), |_| true))], Clock::default());
        parted.in_parts(true);
        let (mut held, mut waits) = (Held::new(), vec![]);
        for value in 1..=6u32 {
            // First one box and one that is not had yet; then another, those overtaken; then none.
            let wants: &[Entry] = match value {
                1 => &[wish(LOW.0, LOW.1, 0.0), wish(never.0, never.1, 9.0)],
                2 => &[wish(HIGH.0, HIGH.1, 0.0)],
                _ => &[],
            };
            parted.wanted(&wanting(value, wants));
            late.lock().unwrap().ready = value > 1;
            {
                // One cell of the first box and one of none given change with every value.
                let mut s = store.lock().unwrap();
                s.changed = [[-3, 0, 0], [5, 5, 5]].map(|cell| Change { cell, material: value as u16 + 20 }).to_vec();
                let changed = s.changed.clone();
                changed.iter().for_each(|c| _ = s.cells.insert(c.cell, c.material));
            }
            waits.push((parted.next(true), parted.told()));
            if waits.len() < at_once {
                continue;
            }
            let as_one = |port: Port, words: Vec<&[u32]>| {
                let mut one = vec![];
                port.changes.expect("changes")(&words, &mut one);
                one
            };
            taken(&mut held, &as_one(volume::port(mr_core::PortRole::UNNAMED), waits.iter().map(|w| &w.0[..]).collect()));
            let told = as_one(world_state::port(mr_core::PortRole::UNNAMED), waits.iter().map(|w| &w.1[..]).collect());
            let told = world_state::collect(told).state().expect("a state");
            waits.clear();
            let given: Vec<_> = marked(&told, Mark::Given).iter().map(place).collect();
            assert_eq!((told.serial, given), (value, if value == 1 { vec![LOW] } else { vec![LOW, HIGH] }), "{at_once} at once");
            assert_eq!(held, within(&store.lock().unwrap().cells, &marked(&told, Mark::Given)), "{at_once} at once, value {value}");
        }
        let asked = late.lock().unwrap().asked.iter().filter(|b| **b == never).count();
        assert_eq!(asked, 1, "asked while it was wanted, and no more");
    }
}

/// The boxes that matter most are given first, each as it was asked, one that goes past what a value
/// gives whole; the rest are told as not now until their turn.
#[test]
fn boxes_are_given_by_priority_each_as_asked() {
    let store = Arc::new(Mutex::new(Store { cells: cells(|_| true), ready: true, ..Store::default() }));
    let mut parted = Parted::of(vec![Box::new(Partial(store.clone(), |_| true))], Clock::default()).at_once(100);
    parted.in_parts(true);
    assert!(!parted.settled(), "nobody said yet what is wanted");
    let (tiny, small) = (([5, 5, 5], [6, 6, 6]), ([-6, 3, -6], [-1, 6, -1]));
    let wants = [wish(tiny.0, tiny.1, 0.5), wish(small.0, small.1, 2.0), wish(LOW.0, LOW.1, 1.0), wish(HIGH.0, HIGH.1, 3.0)];
    parted.wanted(&wanting(1, &wants));
    assert!(!parted.settled(), "heard, and nothing given");
    let mut told = || {
        let given = parted.next(true).len() / Change::WORDS;
        let state = world_state::collect(parted.told()).state().expect("a state");
        let of = |mark| marked(&state, mark).iter().map(|e| (place(e), e.as_of)).collect::<Vec<_>>();
        (given, of(Mark::Given), of(Mark::NotNow), parted.settled())
    };
    assert_eq!(told(), (3 * 11 * 11, vec![(HIGH, 1)], vec![(small, 1), (LOW, 1), (tiny, 1)], false));
    assert_eq!(told(), (75 + 5 * 7 * 7, vec![(small, 2), (LOW, 2), (HIGH, 1)], vec![(tiny, 2)], false));
    assert_eq!(told(), (1, vec![(small, 2), (LOW, 2), (HIGH, 1), (tiny, 3)], vec![], true));
    assert_eq!(told().0, 0, "given once");
    parted.wanted(&wanting(2, &[Entry { info: 2, ..wants[0] }]));
    assert!(!parted.settled(), "heard anew");
    parted.next(true);
    assert!(parted.settled(), "what cannot ever be given is not on its way");
    assert_eq!(store.lock().unwrap().asked, [HIGH, small, LOW, tiny]);
}

/// A slab of one cell's height, `start` its place along y, one more cell a value.
fn slab(values: &[f64]) -> crate::Feed {
    let (y, mut k) = (values[0] as u32, 0);
    Box::new(move || {
        k += 1;
        let first = (0..100).flat_map(|i| [i % 10, y, i / 10, 1]);
        if k == 1 { first.collect() } else { vec![10 + k, y, 0, 2] }
    })
}

/// The cells of [`slab`] at `start` as of its value `value`.
fn slab_at(start: u32, value: u32) -> Held {
    let mut held = Held::new();
    let mut feed = slab(&[f64::from(start)]);
    (0..value).for_each(|_| taken(&mut held, &feed()));
    held
}

/// What a receiver of [`slab`] holds and was told, its feeder's values heard.
#[derive(Default)]
struct Hears(Held, State);

impl Hears {
    fn hear(&mut self, values: &[InputValue]) {
        for (name, _, words) in values {
            if name == VOLUME {
                taken(&mut self.0, words);
            } else {
                let told = world_state::collect(words.to_vec()).state().expect("a state");
                assert!(told.serial >= self.1.serial, "a later value has no smaller number");
                self.1 = told;
            }
        }
    }
    fn given(&self) -> Vec<Entry> {
        marked(&self.1, Mark::Given)
    }
}

/// The feeder of [`slab`], its receivers saying what they want from the first value or not.
fn slabs(in_parts: bool) -> Feeder {
    const START: &[mr_core::KnobDecl] = &[crate::setting::count("start", 0.0, (0.0, 100.0), "where")];
    let feed: crate::feed::Member = |path| (path == "volume").then_some(slab as crate::NewFeed);
    let (_, one) = crate::worlds().swap_remove(0);
    let mut inputs = vec![(VOLUME.to_string(), volume::port(mr_core::PortRole::UNNAMED).category_name())];
    if in_parts {
        inputs.push((mr_core::asking::told(VOLUME), world_state::port(mr_core::PortRole::UNNAMED).category_name()));
    }
    Feeder::among(&[("slab", World { feed, settings: START, small: &[], ..one })], &inputs, &[]).unwrap()
}

/// What the receiver wants, as a pipeline tells the feeder: the request standing.
fn back(entries: &[Entry]) -> Vec<(String, Request)> {
    vec![(VOLUME.to_string(), Request { number: 1, wants: Some(wanting(1, entries).into()), anew: false })]
}

/// A world given in parts whose settings change takes the one before away and gives the parts of the
/// new; a reader made anew is given what is held; where all is wanted from then on, all is given.
/// What it says is numbered on through all of it.
#[test]
fn a_world_in_parts_is_set_anew_reread_and_wanted_whole() {
    let (mut feeder, mut kept, mut value) = (slabs(true), Hears::default(), 0);
    let wants = back(&[wish([3, -1, -2], [16, 60, 7], 0.0)]);
    let run = |feeder: &mut Feeder, kept: &mut Hears, back: &[(String, Request)], restarted: &[String]| {
        feeder.anew(restarted);
        let values = feeder.given(true, back.to_vec());
        kept.hear(&values);
        values
    };
    for start in [0, 50] {
        feeder.set(VOLUME, "start", f64::from(start)).unwrap();
        value = 0;
        until("the part given", || {
            run(&mut feeder, &mut kept, &wants, &[]);
            value += 1;
            assert_eq!(kept.0, within(&slab_at(start, value), &kept.given()), "at {start}, value {value}");
            !kept.given().is_empty()
        });
    }
    let mut anew = Hears::default();
    anew.hear(&run(&mut feeder, &mut kept, &wants, &[VOLUME.to_string()]));
    value += 1;
    let part = within(&slab_at(50, value), &kept.given());
    assert!(!part.is_empty() && part.len() < slab_at(50, value).len());
    assert_eq!((&anew.0, &kept.0), (&part, &part));
    run(&mut feeder, &mut kept, &[(VOLUME.to_string(), Request { number: 2, ..Request::default() })], &[]);
    assert_eq!(kept.0, slab_at(50, value + 1), "nobody says what they want: all");
}

/// What a receiver let go is said gone, so it holds what it wants and no more; let go in the request a
/// reader made anew is answered by, it is given that one once it is wanted again.
#[test]
fn what_is_let_go_is_taken_away_and_comes_again() {
    let (mut feeder, mut kept) = (slabs(true), Hears::default());
    let (left, right) = (wish([0; 3], [4, 1, 10], 0.0), wish([5, 0, 0], [9, 1, 10], 0.0));
    let let_go = Entry { mark: Mark::LetGo, ..left };
    let asked = |number, entries: &[Entry]| vec![(VOLUME.to_string(), Request { number, wants: Some(wanting(number, entries).into()), anew: false })];
    until("the part given", || {
        kept.hear(&feeder.given(kept.given().is_empty(), asked(1, &[left])));
        !kept.given().is_empty()
    });
    let whole = slab_at(0, 1);
    let part = |at: Entry| within(&whole, &[at]);
    assert!(kept.0 == part(left) && !kept.0.is_empty());
    kept.hear(&feeder.given(false, asked(2, &[right, let_go])));
    assert_eq!(kept.0, part(right));
    kept.hear(&feeder.given(false, asked(3, &[left, right])));
    assert_eq!(kept.0, within(&whole, &[left, right]));
    // A reader made anew beside one that is not, the left let go at once.
    let mut anew = Hears::default();
    feeder.anew(&[VOLUME.to_string()]);
    for (number, wants) in [(4, vec![right, let_go]), (5, vec![left, right])] {
        let values = feeder.given(false, asked(number, &wants));
        kept.hear(&values);
        anew.hear(&values);
        let wanted: Vec<Entry> = wants.into_iter().filter(|e| e.mark == Mark::Wanted).collect();
        assert_eq!((&anew.0, &kept.0), (&within(&whole, &wanted), &within(&whole, &wanted)), "request {number}");
    }
}

/// A world held (its clock not ticking, as where the pipeline around is paused) gives what its
/// readers come to want all the same, of the world as it stands: asked again and again with no
/// tick, it gives the part once it is made, no value of time with it, and time goes on from there
/// with the next tick. Before the first tick there is no world to give of.
#[test]
fn a_world_held_gives_what_comes_to_be_wanted_and_moves_no_time() {
    let (mut feeder, mut kept) = (slabs(true), Hears::default());
    let less = |wants: Option<Vec<u32>>, number| vec![(VOLUME.to_string(), Request { number, wants: wants.map(Into::into), anew: false })];
    let part = [wish([3, -1, -2], [16, 60, 7], 0.0)];
    assert_eq!(feeder.given(false, less(Some(wanting(1, &part)), 1)), [], "no tick yet");
    kept.hear(&feeder.given(true, less(Some(vec![]), 2)));
    assert!(kept.0.is_empty() && kept.given().is_empty(), "nothing is wanted: {:?}", kept.1);
    let wants = less(Some(wanting(1, &part)), 3);
    until("the part given, the world held", || {
        kept.hear(&feeder.given(false, wants.clone()));
        !kept.given().is_empty()
    });
    assert_eq!((kept.1.serial, &kept.0), (1, &within(&slab_at(0, 1), &kept.given())), "of the first value, however often asked");
    assert!(!kept.0.is_empty() && feeder.given(false, wants.clone()).is_empty(), "given once");
    kept.hear(&feeder.given(true, wants));
    assert_eq!((kept.1.serial, &kept.0), (2, &within(&slab_at(0, 2), &kept.given())), "time goes on with the tick");
}

/// What was asked for before the first tick is given no more once a newer request stands in which
/// nothing is said, though its provider has it ready by that tick; asked for again, it is.
#[test]
fn a_request_saying_nothing_takes_the_place_of_the_one_before() {
    let store = Arc::new(Mutex::new(Store { cells: cells(|_| true), ready: true, ..Store::default() }));
    let inputs = [
        (VOLUME.to_string(), volume::port(mr_core::PortRole::UNNAMED).category_name()),
        (mr_core::asking::told(VOLUME), world_state::port(mr_core::PortRole::UNNAMED).category_name()),
    ];
    let mut feeder = Feeder::among(&[], &inputs, &[]).unwrap();
    let parted = Parted::of(vec![Box::new(Partial(store.clone(), |_| true))], feeder.clock());
    feeder.supplying(&inputs[0], Box::new(parted)).unwrap();
    let request = |wants: &[u32], number| vec![(VOLUME.to_string(), Request { number, wants: Some(wants.into()), anew: false })];
    let part = wanting(1, &[wish(LOW.0, LOW.1, 0.0)]);
    let mut kept = Hears::default();
    assert_eq!(feeder.given(false, request(&part, 1)), [], "no tick yet");
    kept.hear(&feeder.given(true, request(&[], 2)));
    assert!(kept.0.is_empty() && kept.given().is_empty(), "nothing is wanted: {:?}", kept.1);
    kept.hear(&feeder.given(false, request(&part, 3)));
    assert_eq!(kept.given().iter().map(place).collect::<Vec<_>>(), [LOW]);
}

/// A box its reader let go is forgotten: no change to it is given, and wanted again it is given
/// whole, but for what its reader kept, lying in another box wanted since. One it may hold cells of is
/// not forgotten.
#[test]
fn a_box_let_go_is_forgotten_until_it_is_wanted_again() {
    let all = cells(|_| true);
    let store = Arc::new(Mutex::new(Store { cells: all.clone(), ready: true, ..Store::default() }));
    let mut parted = Parted::of(vec![Box::new(Partial(store.clone(), |_| true))], Clock::default());
    parted.in_parts(true);
    let entry = |mark, (lo, hi): Cuboid| Entry { mark, ..wish(lo, hi, 0.0) };
    let mut number = 0;
    // The cells given once `entries` are said, and the boxes told as given.
    let mut said = |entries: &[Entry]| {
        number += 1;
        parted.wanted(&wanting(number, entries));
        let mut given = Held::new();
        taken(&mut given, &parted.next(false));
        let told = world_state::collect(parted.told()).state().expect("a state");
        (given, marked(&told, Mark::Given).iter().map(place).collect::<Vec<_>>())
    };
    // Over a part of the first alone.
    let over = ([-2, -6, -3], [1, 1, 4]);
    let [low, both] = [LOW, over].map(|at| entry(Mark::Wanted, at));
    let part = |at: &[Entry]| within(&all, at);
    let gone = entry(Mark::LetGo, LOW);
    assert_eq!(said(&[low]), (part(&[low]), vec![LOW]));
    assert_eq!(said(&[entry(Mark::Wanted, HIGH), gone]), (part(&[entry(Mark::Wanted, HIGH)]), vec![HIGH]), "let go");
    assert_eq!(said(&[low]).0, part(&[low]), "wanted again");
    assert_eq!(said(&[gone, entry(Mark::MayHold, LOW)]), (Held::new(), vec![LOW, HIGH]), "it may be held");
    let less = |of: Held, than: Held| of.into_iter().filter(|c| !than.contains_key(&c.0)).collect::<Held>();
    assert_eq!(said(&[both, gone]).0, less(part(&[both]), part(&[low])), "what both have is kept");
    assert_eq!(said(&[low]).0, less(part(&[low]), part(&[both])), "and the rest given again");
}

/// What readers keep of a box let go, lying in one wanted and not to be had yet, is not kept up to
/// date. Readers that begin anew hold nothing of it, whether they said already what they want or not:
/// what they are given is what lies in the boxes given, as it is now.
#[test]
fn readers_begun_anew_are_given_nothing_kept_of_what_was_let_go() {
    let over = ([-2, -6, -3], [1, 1, 4]);
    let entry = |mark, (lo, hi): Cuboid| Entry { mark, ..wish(lo, hi, 0.0) };
    let wants = wanting(2, &[entry(Mark::Wanted, over), entry(Mark::Wanted, HIGH), entry(Mark::LetGo, LOW)]);
    for said in [vec![], wants.clone()] {
        let store = Arc::new(Mutex::new(Store { cells: cells(|_| true), ready: true, ..Store::default() }));
        let late = Arc::new(Mutex::new(Store { cells: cells(|_| true), ..Store::default() }));
        let inputs = [
            (VOLUME.to_string(), volume::port(mr_core::PortRole::UNNAMED).category_name()),
            (mr_core::asking::told(VOLUME), world_state::port(mr_core::PortRole::UNNAMED).category_name()),
        ];
        let mut feeder = Feeder::among(&[], &inputs, &[]).unwrap();
        // What lies in the box over a part of the first is not to be had yet.
        let parted = Parted::of(vec![Box::new(Partial(late, |e| e.lo[0] == -2)), Box::new(Partial(store.clone(), |_| true))], feeder.clock());
        feeder.supplying(&inputs[0], Box::new(parted)).unwrap();
        let request = |wants: &[u32], number, anew| vec![(VOLUME.to_string(), Request { number, wants: Some(wants.into()), anew })];
        let (mut kept, mut anew) = (Hears::default(), Hears::default());
        kept.hear(&feeder.given(true, request(&wanting(1, &[wish(LOW.0, LOW.1, 0.0)]), 1, false)));
        kept.hear(&feeder.given(false, request(&wants, 2, false)));
        assert!(kept.0.keys().any(|c| entry(Mark::Held, LOW).holds(*c)), "what both have is kept");
        let cell = Change { cell: [-1, -1, -1], material: 99 };
        store.lock().unwrap().changed = vec![cell];
        store.lock().unwrap().cells.insert(cell.cell, cell.material);
        kept.hear(&feeder.given(true, vec![]));
        let values = feeder.given(false, request(&said, 3, true));
        anew.hear(&values);
        kept.hear(&values);
        let now = within(&store.lock().unwrap().cells, &[wish(HIGH.0, HIGH.1, 0.0)]);
        assert_eq!(anew.given().iter().map(place).collect::<Vec<_>>(), [HIGH]);
        assert!(anew.0 == now && kept.0 == now, "asked with {} words: {} cells and {} of {}", said.len(), anew.0.len(), kept.0.len(), now.len());
    }
}

/// A world gone through in pieces says where the next cells lie, by the unit asked for, of what
/// nothing was said of; nothing where nothing is left, no unit is stated or nothing is wanted.
#[test]
fn a_world_says_where_its_next_cells_lie() {
    let (mut feeder, mut kept) = (slabs(true), Hears::default());
    let whole = slab_at(0, 1);
    let entry = |mark, (lo, hi): Cuboid| Entry { mark, ..wish(lo, hi, 0.0) };
    let asked = |number, unit, entries: Vec<Entry>| {
        let hints = world_state::Hints { unit, ..world_state::Hints::default() };
        let said = State { serial: number, hints, entries, ..State::default() }.words();
        vec![(VOLUME.to_string(), Request { number, wants: Some(said.into()), anew: false })]
    };
    let corner = ([-900; 3], [-899; 3]);
    let all = |to: i32| ([-900; 3], [900, 900, to]);
    let first = asked(1, 4, vec![entry(Mark::Wanted, corner)]);
    kept.hear(&feeder.given(true, first.clone()));
    until("the world made", || {
        kept.hear(&feeder.given(false, first.clone()));
        !kept.given().is_empty()
    });
    // By hand, of the cells themselves: the least cube holding one not named.
    let next = |named: &[Cuboid]| {
        let left = whole.keys().filter(|c| !named.iter().any(|b| entry(Mark::Held, *b).holds(**c)));
        left.map(|c| [c[2], c[1], c[0]].map(|v| v.div_euclid(4) * 4)).min().map(|[z, y, x]| ([x, y, z], [x + 4, y + 4, z + 4]))
    };
    let said = |kept: &Hears| marked(&kept.1, Mark::Held).iter().map(place).next();
    assert_eq!(said(&kept), next(&[corner]));
    let middle = next(&[corner]).expect("cells").1[2];
    let steps = [
        (4, vec![entry(Mark::Wanted, corner), entry(Mark::Held, all(middle))], next(&[all(middle)])),
        (4, vec![entry(Mark::Wanted, corner), entry(Mark::LetGo, all(900))], None),
        (0, vec![entry(Mark::Wanted, corner)], None),
        (4, vec![entry(Mark::Held, corner)], None),
    ];
    for (k, (unit, entries, then)) in steps.into_iter().enumerate() {
        kept.hear(&feeder.given(false, asked(k as u32 + 2, unit, entries)));
        assert_eq!(said(&kept), then, "step {k}");
    }
}

/// By a unit a box is given only where its cells lie in one aligned cube of it, whichever provider
/// has them; of another it is said where the first lie, the box wanted up to there is given, and then
/// the rest. Nothing of it is on its way meanwhile. By no unit, and by one larger than the box, it is
/// given as it is asked, or cannot be where no provider has all of it.
#[test]
fn a_box_over_two_cubes_of_the_unit_says_where_its_first_cells_lie() {
    let (low, high) = ([1, 1, 1], [5, 2, 1]);
    let (both, first, rest): (Cuboid, _, _) = (([0; 3], [8, 4, 4]), ([0; 3], [4, 4, 4]), ([4, 0, 0], [8, 4, 4]));
    // The provider asked first has the first cells, or the second one; or it has all.
    for (nearer, farther) in [(vec![low], vec![high]), (vec![high], vec![low]), (vec![low, high], vec![])] {
        let whole = nearer.len() == 2;
        let store = |of: &[[i32; 3]]| Arc::new(Mutex::new(Store { cells: of.iter().map(|&c| (c, 7)).collect(), ready: true, ..Store::default() }));
        // Each has the boxes on its own cells' side of the plane between the cubes.
        let side = |of: &[[i32; 3]]| -> fn(&Entry) -> bool {
            match of {
                [one] if one[0] < 4 => |e| e.hi[0] <= 4,
                [_] => |e| e.lo[0] >= 4,
                [_, ..] => |_| true,
                [] => |_| false,
            }
        };
        let of = |cells: &[[i32; 3]]| Box::new(Partial(store(cells), side(cells))) as Box<dyn Provider>;
        let mut parted = Parted::of(vec![of(&nearer), of(&farther)], Clock::default());
        parted.in_parts(true);
        let (mut held, mut number) = (Held::new(), 0);
        let mut asked = |unit, wanted: Cuboid, has: &[Cuboid]| {
            number += 1;
            let entry = |mark| move |&(lo, hi): &Cuboid| Entry { mark, ..wish(lo, hi, 0.0) };
            let entries = has.iter().map(entry(Mark::Held)).chain([entry(Mark::Wanted)(&wanted)]).collect();
            let hints = world_state::Hints { unit, ..world_state::Hints::default() };
            parted.wanted(&State { serial: number, hints, entries, ..State::default() }.words());
            taken(&mut held, &parted.next(false));
            let told = world_state::collect(parted.told()).state().expect("a state");
            let places = |mark| marked(&told, mark).iter().map(place).collect::<Vec<_>>();
            let cells: Vec<[i32; 3]> = held.keys().copied().collect();
            assert!(parted.settled(), "nothing is on its way");
            (places(Mark::Given), places(Mark::Held), places(Mark::CannotEver), cells)
        };
        let what = format!("{nearer:?} before {farther:?}");
        assert_eq!(asked(4, both, &[]), (vec![], vec![first], vec![], vec![]), "{what}: over two cubes");
        assert_eq!(asked(4, first, &[]), (vec![first], vec![rest], vec![], vec![low]), "{what}: up to the first");
        assert_eq!(asked(4, rest, &[first]), (vec![first, rest], vec![], vec![], vec![low, high]), "{what}: the rest");
        let mut parted = Parted::of(vec![of(&nearer), of(&farther)], Clock::default());
        parted.in_parts(true);
        for unit in [0, 16] {
            let hints = world_state::Hints { unit, ..world_state::Hints::default() };
            parted.wanted(&State { serial: 1, hints, entries: vec![wish(both.0, both.1, 0.0)], ..State::default() }.words());
            let cells = parted.next(false).len() / Change::WORDS;
            let told = world_state::collect(parted.told()).state().expect("a state");
            let mark = if whole { Mark::Given } else { Mark::CannotEver };
            assert_eq!(told.entries.iter().map(|e| (place(e), e.mark)).collect::<Vec<_>>(), [(both, mark)], "{what}, by {unit}");
            assert_eq!(cells, if whole && unit == 0 { 2 } else { 0 }, "{what}, by {unit}: given once");
            assert!(parted.settled());
        }
    }
}

/// Of a world all is wanted of, all is given with its first value, and nothing is said with it. Once
/// its readers say what they want, they are told that they have it all, and it goes on as it did.
#[test]
fn a_world_given_whole_stays_so() {
    let (mut feeder, mut kept) = (slabs(false), Hears::default());
    let first = feeder.values(&[]);
    assert_eq!(first.len(), 1, "nothing is said: {first:?}");
    kept.hear(&first);
    assert_eq!(kept.0, slab_at(0, 1));
    kept.hear(&feeder.given(true, back(&[wish([0; 3], [1; 3], 0.0)])));
    assert_eq!(kept.0, slab_at(0, 2));
    assert!(kept.given()[0].covers(&wish([-900; 3], [900; 3], 0.0)) && kept.1.serial == 2, "{:?}", kept.1);
}

/// Before its first run a pipeline names the input nodes less than all is wanted of, nothing being
/// said yet.
#[test]
fn a_pipeline_tells_before_its_first_run_that_less_than_all_is_wanted() {
    let (mut p, _) = receiving();
    let wanted = Request { wants: Some(Arc::from([])), ..Default::default() };
    assert_eq!(p.carry(vec![]), [(VOLUME.to_string(), wanted)]);
    assert!(p.inputs().iter().any(|i| i.0 == mr_core::asking::told(VOLUME)), "{:?}", p.inputs());
}

/// Gone through in pieces, what several providers have is held whole and as it is now, though all of
/// it becomes another meanwhile or once it was gone through: each says what changed of its own.
#[test]
fn what_several_providers_have_is_gone_through_in_pieces_as_it_changes() {
    // The nearer has the boxes below a plane, the farther any.
    let has: [fn(&Entry) -> bool; 2] = [|e| e.hi[2] <= 0, |_| true];
    let (before, after) = (cells(|c| (c[0] + c[1] + c[2]) % 3 == 0), cells(|c| c[0] * c[1] % 2 == 0));
    let mut in_all = 0;
    for changed in 0.. {
        let store = || Arc::new(Mutex::new(Store { cells: before.clone(), ready: true, ..Store::default() }));
        let stores = [store(), store()];
        let providers = stores.iter().zip(has).map(|(s, has)| Box::new(Partial(s.clone(), has)) as Box<dyn Provider>);
        let mut parted = Parted::of(providers.collect(), Clock::default());
        parted.in_parts(true);
        let (mut by, mut told, mut held, mut runs) = (InPieces::default(), State::default(), Held::new(), 0);
        let knobs = Knobs { values: vec![("piece", 4.0)], ..Knobs::default() };
        loop {
            let entries = by.wants(&State::default(), &told, &[None], &knobs);
            let whole = marked_of(&entries, Mark::Wanted).is_empty();
            if whole && runs > changed {
                break;
            }
            if runs == changed {
                in_all += u32::from(whole);
                for s in &stores {
                    let mut s = s.lock().unwrap();
                    let gone = before.keys().filter(|c| !after.contains_key(*c)).map(|&c| (c, 0));
                    (s.changed, s.cells) = (gone.chain(after.clone()).map(Change::from).collect(), after.clone());
                }
            }
            runs += 1;
            assert!(runs < 1000, "changed at {changed}: it comes to no end");
            parted.wanted(&State { serial: runs, hints: by.hints(world_state::Hints::default()), entries, ..State::default() }.words());
            taken(&mut held, &parted.next(true));
            told = world_state::collect(parted.told()).state().expect("a state");
        }
        assert_eq!(held, after, "changed at {changed}");
        if in_all > 2 {
            break;
        }
    }
}
