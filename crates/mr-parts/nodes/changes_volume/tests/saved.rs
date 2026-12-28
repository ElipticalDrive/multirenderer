//! What a storage gives out saves the world it keeps: of any box asked for, its cells; and of all
//! of it, every storage's, given in pieces, each written as a stream, read back and loaded into
//! others, is that world; a planted one that drops a cell is caught.
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use mr_core::pipeline::BuildsIn as _;
use mr_core::{
    Access, BuiltPipeline, Category, Node, Domain, DynInstance, FnDecl, InputRole, Io, Library,
    Options, OutputRole, Port, CompiledPipeline, Stored, Pipeline,
};

use mr_parts::boxes::Cuboid;
use mr_parts::edges::the_world::{self, volume, world_state::{self, Entry, Mark, State}};
use mr_parts::edges::voxel_volume::{self, VoxelVolume};
use mr_parts::nodes::changes_volume::kept;
use mr_core::pipeline::generic::{Read, Write};
use mr_core::scoring::Bench;
use mr_core::pipeline::Part as _;
use crate::told::{hold_the_same, keeper, read_by_two};

mr_core::roles! { in { volume, changes, asked, heuristic } out { materials } }

mr_core::parts! { Planted { PlantedAsks = "planted_asks" } }

/// Materials, one a cell asked: a type of this test's own.
type Materials = Arc<Vec<u32>>;

fn materials(name: &'static str) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Materials>().expect("materials").to_vec();
    let down = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| Box::new(Arc::new(w.to_vec()) as Materials) as mr_core::Value;
    Port::of::<Materials>(name).modes(mr_core::asking::Modes::SYNCHRONOUS.or_other()).nothing_back().category(Category::new("planted materials", "A material a cell asked.")).stored(Stored::new(1, up, down))
}

fn compiled(g: &BuiltPipeline, lib: &Library) -> CompiledPipeline {
    CompiledPipeline::compile_with(g, lib, Options::default()).unwrap_or_else(|e| panic!("{e:?}\n{g}"))
}

/// The cells asked: a box about every cell of [`worlds`], some of it empty in each.
const ASKED: Range<i32> = -13..13;

/// Gives the material its volume has at each cell of the box [`ASKED`], x fastest, then y.
struct Asks;

impl DynInstance for Asks {
    fn call(&mut self, _: usize, io: &mut Io) {
        let volume: &voxel_volume::Value = io.read(In::volume);
        let cells = ASKED.flat_map(|z| ASKED.flat_map(move |y| ASKED.map(move |x| [x, y, z])));
        let materials: Vec<u32> = cells.map(|c| volume.material(c).into()).collect();
        io.write(Out::materials, Arc::new(materials) as Materials);
    }
}

/// The library with the node asking a volume at every cell of a box.
fn asking() -> Bench {
    let mut lib = mr_testing::library();
    let native: Vec<&str> = lib.native_apis();
    let asks = move || Node {
        inputs: vec![voxel_volume::port(In::volume)],
        outputs: vec![materials("materials")],
        functions: vec![FnDecl {
            reads: vec![In::volume.read(Access::Calls)],
            writes: vec![Out::materials.write(mr_core::Out::One)],
            apis: native.clone(),
            ..FnDecl::new("ask", Domain::Once)
        }],
        doc: "Asks a volume at every cell of a box.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Asks)))
    };
    lib.nodes_mut().push((Planted::PlantedAsks.name(), mr_core::node_maker(asks)));
    lib
}

type World = BTreeMap<[i32; 3], u32>;

/// A world, and it edited: a cell cleared and others set, some of them outside it; the same again;
/// all of it gone but one new cell; and nothing left.
fn worlds() -> Vec<World> {
    const SIDE: i32 = 18;
    let mut drawn = 1;
    let cells = (0..SIDE * SIDE * SIDE).map(|k| [k % SIDE, k / SIDE % SIDE, k / SIDE / SIDE].map(|v| v - SIDE / 2));
    let materials = cells.map(|c| (c, [0, 0, 0, 1, 2, u16::MAX.into()][mr_seeded::below(&mut drawn, 6) as usize]));
    let first: World = materials.filter(|(_, m)| *m != 0).collect();
    let mut edited = first.clone();
    edited.retain(|c, _| c[0] < 4);
    edited.extend([([11, -12, 3], 9), ([-12, 0, 12], 2)]);
    vec![first, edited.clone(), edited, World::from([([-10, 5, 7], 3)]), World::new()]
}

/// The words of the changes between two worlds.
fn between(from: &World, to: &World) -> Vec<u32> {
    let gone = from.keys().filter(|c| !to.contains_key(*c)).map(|c| (c, 0));
    let come = to.iter().filter(|(c, m)| from.get(*c) != Some(m)).map(|(c, &m)| (c, m));
    gone.chain(come).flat_map(|(c, m)| [c[0] as u32, c[1] as u32, c[2] as u32, m]).collect()
}

/// The nodes keeping a volume by a world's changes that give out what they hold, by the edge
/// types of their ports alone, each with the reference of its type.
fn saving(lib: &Library) -> Vec<(&'static str, &'static str)> {
    let volume = voxel_volume::port(mr_core::PortRole::UNNAMED).typed();
    let world = volume::port(mr_core::PortRole::UNNAMED).typed();
    let gives = |c: &Node, ty| c.outputs.iter().any(|o| o.typed() == ty);
    let outside = Some(mr_core::Meaning::Generator);
    let all = mr_core::meta::meanings(lib).into_iter().filter(|m| m.2 != outside).map(|(name, c, _)| (name, c));
    all.filter(|(_, c)| gives(c, volume) && gives(c, world))
        .filter_map(|(name, c)| Some((name, *mr_core::scoring::references_of(lib, &c).first()?)))
        .collect()
}

/// The output of node `name` of the type of `port`.
fn giving(lib: &Library, name: &str, port: Port) -> mr_core::PortRole {
    let c = lib.node(name).unwrap();
    c.outputs.iter().find(|o| o.typed() == port.typed()).unwrap().role()
}

/// How a storage is asked for what it holds.
#[derive(Clone, Copy, PartialEq)]
enum Saved {
    Not,
    /// All of it, in pieces of so many cells a side, each written as a stream and read back from it
    /// (`pieces`).
    InPieces(f64),
    /// So, but only the boxes the input `matters` names.
    Named(f64),
    /// What the input `asked` names.
    Asked,
    /// All of it, in pieces of so many cells a side, taken by the storage named by the strategy named.
    Into(f64, &'static str, &'static str),
}

/// Storage `name` on the unit of the device `on`, keeping the world `world`: what it holds given as
/// `saved` says (`held` or `pieces`, and `state`, what it says of that), and, where `shown`, its
/// volume asked at every cell; or `None` where no such device opens.
fn keeping(lib: &Library, name: &str, on: &str, shown: bool, saved: Saved) -> Option<CompiledPipeline> {
    let s = Pipeline::default();
    let storage = s.add(lib.listing(name).unwrap()).named("storage").within(s.unit(&[on]).named("there"));
    let world = s.input("world");
    storage.read(In::changes, world);
    if shown {
        let asks = s.add(Planted::PlantedAsks).named("asks");
        asks.read(In::volume, storage.out(giving(lib, name, voxel_volume::port(mr_core::PortRole::UNNAMED))));
        s.output(asks.out(Out::materials)).named("materials");
    }
    let (held, state) = (giving(lib, name, volume::port(mr_core::PortRole::UNNAMED)), giving(lib, name, world_state::port(mr_core::PortRole::UNNAMED)));
    match saved {
        Saved::Not => {}
        Saved::Asked => {
            storage.read(In::asked, s.input("world state").named("asked"));
            s.output(storage.out(held)).named("held");
            s.output(storage.out(state)).named("state");
        }
        Saved::InPieces(side) | Saved::Named(side) => {
            let write = s.add(Write).named("write").knob("way", "runs").knob("strategy", "in_pieces").knob("piece", side);
            write.value(storage.out(held));
            if let Saved::Named(_) = saved {
                write.instance().read(In::heuristic, s.input("world state").named("matters"));
            }
            let read = s.add(Read).named("read").of("world changes").knob("way", "runs");
            read.stream(write.stream);
            s.output(read.value).named("pieces");
            s.output(storage.out(state)).named("state");
            s.output(write.stream).named("saved");
        }
        Saved::Into(side, into, by) => {
            let filled = s.add(lib.listing(into).unwrap()).named("filled").knob("strategy", by).knob("piece", side);
            filled.read(In::changes, s.group(&the_world::port(mr_core::PortRole::UNNAMED).category_name()).named("kept").member("volume", storage.out(held)));
            let asks = s.add(Planted::PlantedAsks).named("asks_filled");
            asks.read(In::volume, filled.out(giving(lib, into, voxel_volume::port(mr_core::PortRole::UNNAMED))));
            s.output(asks.out(Out::materials)).named("filled");
            s.output(storage.out(state)).named("state");
        }
    }
    let g = s.built_in(lib).unwrap_or_else(|e| panic!("{name}: {e}"));
    match CompiledPipeline::compile_with(&g, lib, Options::default()) {
        Err(e) if e.iter().any(|e| e.why == mr_core::Why::unopened()) => None,
        p => Some(p.unwrap_or_else(|e| panic!("{e:?}\n{g}"))),
    }
}

/// `words` as a state.
fn stated(words: &[u32]) -> State {
    let down = world_state::port(mr_core::PortRole::UNNAMED).stored.unwrap().download;
    down(words, None, 0).downcast_ref::<world_state::Value>().unwrap().state().expect("a state")
}

fn set(p: &mut CompiledPipeline, name: &str, words: Vec<u32>) {
    let element = p.input_element(name).unwrap().clone();
    p.set_input(name, &element, words).unwrap();
}

/// What `p` gives in its next run, settled before it (what is kept is a world's, its edges
/// asynchronous: the sections it crosses have made what they make of what was set), by the names
/// of its outputs.
fn next(p: &mut CompiledPipeline) -> BTreeMap<String, Vec<u32>> {
    p.settle();
    p.next_stored().unwrap_or_else(|e| panic!("{e}")).into_iter().map(|o| (o.0.to_string(), o.1.to_vec())).collect()
}

/// Runs `p`, given the changes `changes`, until its storage is asked for nothing it did not give
/// before, and on until a run gives no piece, the last one's stream being a run after it, each run's
/// outputs handed to `each`.
fn saved(p: &mut CompiledPipeline, changes: Vec<u32>, mut each: impl FnMut(BTreeMap<String, Vec<u32>>)) {
    set(p, "world.volume", changes);
    let mut whole = 0;
    for _ in 0..100_000 {
        let given = next(p);
        let state = stated(&given["state"]);
        let quiet = given.get("pieces").is_none_or(|pieces| pieces.is_empty());
        // Of nothing asked yet it says no number.
        whole = if state.serial > 0 && state.entries.is_empty() { whole + 1 } else { 0 };
        each(given);
        // The changes set, given by the storage, taken: a run each.
        if whole > 3 && quiet {
            return;
        }
    }
    panic!("it never comes to an end");
}

/// Runs `p` until the pipeline of the outputs asked for has taken over from the one before, for the
/// `times`th time.
fn taken_over(p: &mut CompiledPipeline, times: usize) {
    for _ in 0..10_000_000 {
        if p.asking().switches >= times {
            return;
        }
        next(p);
    }
    panic!("never taken over");
}

/// The storage of `p` holds the last of `worlds`, taken in one after another while nobody asked it for
/// them: now all is asked for that `p` gives.
fn held_before(p: &mut CompiledPipeline, worlds: &[World]) {
    p.want_outputs(Some(&["materials"])).unwrap();
    taken_over(p, 1);
    for two in worlds.windows(2) {
        set(p, "world.volume", between(&two[0], &two[1]));
        next(p);
    }
    p.want_outputs(None).unwrap();
    taken_over(p, 2);
}

/// The changes from `before` to `world`, the `k`th; none of the first, which the storage of `p` holds
/// before anything is asked for ([`held_before`]), so that it is given in pieces.
fn unheld(p: &mut CompiledPipeline, k: usize, before: &World, world: &World) -> Vec<u32> {
    if k > 0 {
        return between(before, world);
    }
    held_before(p, &[before.clone(), world.clone()]);
    vec![]
}

/// The changes `words` taken into `world`.
fn take(world: &mut World, words: &[u32]) {
    for &[x, y, z, material] in words.as_chunks::<4>().0 {
        let cell = [x, y, z].map(|v| v as i32);
        match material {
            0 => world.remove(&cell),
            _ => world.insert(cell, material),
        };
    }
}

/// `storages`, made anew, taking in the streams given at the input `file`, one a run, their volumes
/// asked at every cell.
fn loading(lib: &Library, storages: &[&'static str]) -> CompiledPipeline {
    let s = Pipeline::default();
    let read = s.add(Read).named("read").of("world changes").knob("way", "runs");
    read.stream(s.input("raw stream").named("file"));
    let world = s.group(&the_world::port(mr_core::PortRole::UNNAMED).category_name()).named("loaded").member("volume", read.value);
    for (k, name) in storages.iter().enumerate() {
        let (storage, asks) = (s.add(lib.listing(name).unwrap()).named(&format!("storage{k}")), s.add(Planted::PlantedAsks).named(&format!("asks{k}")));
        storage.read(In::changes, world);
        asks.read(In::volume, storage.out(giving(lib, name, voxel_volume::port(mr_core::PortRole::UNNAMED))));
        s.output(asks.out(Out::materials)).named(&format!("materials{k}"));
    }
    compiled(&s.built_in(lib).unwrap(), lib)
}

/// Where a world kept by storage `name`, saved in pieces of 8 cells a side after each of its edits
/// and loaded into its reference and into the storage `next`, is another than the one the storage
/// says it keeps: what is saved after an edit is what changed of the pieces before, and the new.
fn lost(lib: &Library, (name, reference): (&'static str, &'static str), next: &'static str) -> Vec<String> {
    let mut p = keeping(lib, name, "cpu", true, Saved::InPieces(8.0)).expect("the CPU opens");
    let into = [reference, next];
    let mut others = loading(lib, &into);
    let (mut before, mut wrong) = (World::new(), vec![]);
    for (k, world) in worlds().into_iter().enumerate() {
        let (mut kept, mut loaded) = (vec![], BTreeMap::new());
        let changes = unheld(&mut p, k, &before, &world);
        saved(&mut p, changes, |mut given| {
            kept = given.remove("materials").unwrap();
            set(&mut others, "file", given.remove("saved").unwrap());
            loaded = self::next(&mut others);
        });
        // What the last run read comes to the storages in the run after it.
        loaded.extend(self::next(&mut others));
        assert_eq!(kept.iter().filter(|m| **m != 0).count(), world.len(), "{name}: the box asked holds the world");
        for (into, words) in into.iter().zip(loaded.values()) {
            let cells = words.iter().zip(&kept).filter(|(a, b)| a != b).count();
            if cells > 0 {
                wrong.push(format!("{name}, world {k}, saved and loaded into {into}: {cells} cells differ"));
            }
        }
        before = world;
    }
    wrong
}

/// The devices a node's code runs on, of the processor and the first GPU.
fn devices(lib: &Library, name: &str) -> &'static [&'static str] {
    let native = lib.native_apis();
    // Where its state is: the update's code, the first function's.
    let there = lib.node(name).unwrap().functions[0].apis.iter().any(|a| !native.contains(a));
    if there { &["cpu", "gpu"] } else { &["cpu"] }
}

/// Every storage gives of the boxes asked for just the cells it holds there, whatever a box's sides
/// and place, one of two boxes once, but none of what is said to be held, of which it gives what
/// changed, cleared cells too; after edits, wherever its state is; and says which boxes those are, as
/// of the value of the edge the asker names, and where its next cells lie; asked for none, nothing.
/// By an asker stating a unit a box whose cells lie in more than one of its cubes is given nothing of
/// but what changed, and it is said where the first lie. Where cells may be held from before, those
/// cleared are given.
#[test]
fn boxes_of_odd_sides_are_given_cell_for_cell() {
    let lib = asking();
    let boxes = [([-3, -9, -1], [4, -2, 10]), ([-13, 0, -7], [12, 1, 8]), ([-1, 5, -9], [30, 40, 0]), ([-9; 3], [-9, 5, 5])];
    let mut asked_there = 0;
    for (name, _) in saving(&lib) {
        for on in devices(&lib, name) {
            let Some(mut p) = keeping(&lib, name, on, false, Saved::Asked) else { continue };
            asked_there += usize::from(*on != "cpu");
            let mut before = World::new();
            // Stating none, one by which most boxes are too much, and one of which all are parts.
            for (unit, (k, world)) in [0, 4, 64].into_iter().flat_map(|unit| worlds().into_iter().enumerate().map(move |w| (unit, w))) {
                // Of each run a box and all after it wanted, those before it held; of the last none.
                let entry = |&(lo, hi): &([i32; 3], [i32; 3]), mark| Entry { lo, hi, info: 0, priority: 0.0, mark, as_of: 0 };
                let (held, wanted) = (&boxes[..k.min(4)], &boxes[k.min(4)..]);
                let away = ([-20, -20, -20], [20, -9, 20]);
                let entries = wanted.iter().map(|b| entry(b, Mark::Wanted)).chain(held.iter().map(|b| entry(b, Mark::Held)));
                let old = ([5, -13, -13], [13, 13, 2]);
                let entries: Vec<Entry> = entries.chain([entry(&away, Mark::LetGo), entry(&old, Mark::MayHold)]).collect();
                let hints = world_state::Hints { unit, ..Default::default() };
                let asked = State { serial: k as u32 + 7 + unit, as_of: k as u32 + 1, hints, entries };
                let up = world_state::port(mr_core::PortRole::UNNAMED).stored.unwrap().upload;
                let changes = between(&before, &world);
                set(&mut p, "world.volume", changes.clone());
                set(&mut p, "asked", up(&(Box::new(asked.value()) as mr_core::Value)));
                let given = next(&mut p);
                let at = |c: &[i32; 3], all: &[([i32; 3], [i32; 3])]| all.iter().any(|b| (0..3).all(|a| (b.0[a]..b.1[a]).contains(&c[a])));
                let side = unit.max(1) as i32;
                // The first cube of the cells `left`, z first in its order.
                let cubes = |left: &dyn Fn(&[i32; 3]) -> bool| -> std::collections::BTreeSet<[i32; 3]> {
                    world.keys().filter(|c| left(c)).map(|c| [c[2], c[1], c[0]].map(|v| v.div_euclid(side))).collect()
                };
                let first = |cubes: std::collections::BTreeSet<[i32; 3]>| {
                    let lo = cubes.first().map(|&[z, y, x]| [x, y, z].map(|v| side * v));
                    lo.map(|lo| entry(&(lo, lo.map(|v| v + side)), Mark::Held))
                };
                let too_much = |b: &([i32; 3], [i32; 3])| {
                    let cubes = cubes(&|c| at(c, &[*b]) && !at(c, held));
                    (unit > 0 && cubes.len() > 1).then(|| first(cubes)).flatten()
                };
                let (not, whole): (Vec<_>, Vec<_>) = wanted.iter().copied().partition(|b| too_much(b).is_some());
                let mut expected: World = world.iter().filter(|(c, _)| at(c, &whole) && !at(c, held)).map(|(c, m)| (*c, *m)).collect();
                for &[x, y, z, m] in changes.as_chunks::<4>().0 {
                    let c = [x, y, z].map(|v| v as i32);
                    if at(&c, held) || at(&c, &not) || m == 0 && (at(&c, wanted) || at(&c, &[old])) {
                        expected.insert(c, m);
                    }
                }
                let got: World = given["held"].as_chunks::<4>().0.iter().map(|&[x, y, z, m]| ([x, y, z].map(|v| v as i32), m)).collect();
                assert!(got == expected && given["held"].len() == 4 * got.len(), "{name} on {on}, by {unit}, world {k}: {} of {}", got.len(), expected.len());
                let next = first(cubes(&|c| !wanted.is_empty() && !at(c, &boxes) && !at(c, &[away])));
                let said = wanted.iter().map(|b| too_much(b).unwrap_or_else(|| entry(b, Mark::Given))).chain(next).map(|e| Entry { as_of: asked.as_of, ..e });
                assert_eq!(stated(&given["state"]), State { entries: said.collect(), hints: Default::default(), ..asked }, "{name} on {on}, by {unit}, world {k}");
                before = world;
            }
        }
    }
    eprintln!("{asked_there} storages asked on a GPU");
}

/// What a storage is asked for stands until something else is: in runs in which nothing is asked
/// anew it goes on giving what is wanted, and what changed of that and of what is held.
#[test]
fn what_is_asked_stands_while_nothing_else_is() {
    let lib = asking();
    for (name, _) in saving(&lib) {
        for on in devices(&lib, name) {
            let Some(mut p) = keeping(&lib, name, on, false, Saved::Asked) else { continue };
            let entry = |lo, hi, mark| Entry { lo, hi, info: 0, priority: 0.0, mark, as_of: 0 };
            let asked = State { serial: 1, entries: vec![entry([0; 3], [2; 3], Mark::Held), entry([4; 3], [6; 3], Mark::Wanted)], ..State::default() };
            set(&mut p, "asked", asked.words());
            let given: Vec<Vec<u32>> = [vec![0, 0, 0, 1, 4, 4, 4, 2, 9, 9, 9, 3], vec![1, 1, 1, 5], vec![0, 0, 0, 0, 4, 4, 4, 0], vec![8, 8, 8, 1]].into_iter().map(|changes| {
                set(&mut p, "world.volume", changes);
                next(&mut p).remove("held").unwrap()
            }).collect();
            assert_eq!(given, [vec![4, 4, 4, 2, 0, 0, 0, 1], vec![4, 4, 4, 2, 1, 1, 1, 5], vec![0, 0, 0, 0, 4, 4, 4, 0], vec![]], "{name} on {on}");
        }
    }
}

/// Of what a storage gives nobody asked for boxes of, a reader begun over holds again what it held,
/// and what is said of it; wherever the storage's state is.
#[test]
fn a_reader_of_a_storage_begun_over_holds_what_it_held() {
    read_beside(|_, _, _, _| {}, |p| {
        set(p, "world.volume", between(&World::new(), &worlds()[0]));
        Some(worlds()[0].clone())
    });
}

/// A storage `asker`, of the node `name`, that asks `storage` for what it holds in pieces, its volume
/// asked at every cell.
fn an_asker(s: &Pipeline, lib: &Library, name: &str, storage: mr_core::pipeline::NodeInstance) {
    let held = storage.out(giving(lib, name, volume::port(mr_core::PortRole::UNNAMED)));
    let asker = s.add(lib.listing(name).unwrap()).named("asker").knob("strategy", "in_pieces").knob("piece", 4.0);
    asker.read(In::changes, s.group(&the_world::port(mr_core::PortRole::UNNAMED).category_name()).named("kept").member("volume", held));
    let asks = s.add(Planted::PlantedAsks).named("asks");
    asks.read(In::volume, asker.out(giving(lib, name, voxel_volume::port(mr_core::PortRole::UNNAMED))));
    s.output(asks.out(Out::materials)).named("asker's");
}

/// Runs `p` until its [`an_asker`] holds as many cells as `world`.
fn asker_holds(p: &mut CompiledPipeline, world: &World) {
    let full = |p: &mut CompiledPipeline| next(p)["asker's"].iter().filter(|m| **m != 0).count() == world.len();
    assert!((0..1000).any(|_| full(p)), "the storage that asks is filled");
}

/// So does one that asks nothing beside a storage that asks, in pieces, that one begun over too.
#[test]
fn a_reader_that_asks_nothing_holds_what_it_held_beside_one_that_asks() {
    read_beside(an_asker, |p| {
        set(p, "world.volume", between(&World::new(), &worlds()[0]));
        asker_holds(p, &worlds()[0]);
        p.start_over("asker").unwrap();
        (0..4).for_each(|_| _ = next(p));
        asker_holds(p, &worlds()[0]);
        Some(worlds()[0].clone())
    });
}

/// So does one beside a storage that asked and that nobody reads any more: what that said it holds
/// goes on being given, edited since too.
#[test]
fn a_reader_that_asks_nothing_holds_what_it_held_beside_one_nobody_reads() {
    read_beside(an_asker, |p| {
        set(p, "world.volume", between(&World::new(), &worlds()[0]));
        asker_holds(p, &worlds()[0]);
        // Until it said that it holds all.
        (0..20).for_each(|_| _ = next(p));
        p.want_outputs(Some(&["of_one", "of_two"])).unwrap();
        taken_over(p, 1);
        set(p, "world.volume", between(&worlds()[0], &worlds()[1]));
        Some(worlds()[1].clone())
    });
}

/// So does one beside readers of whom a given state says what they want and hold, wherever the cells
/// of a box held lie, what was given of them as changes too.
#[test]
fn a_reader_begun_over_is_given_what_is_said_to_be_held() {
    let entry = |lo, hi, mark| Entry { lo, hi, info: 0, priority: 0.0, mark, as_of: 0 };
    let entries = vec![entry([-9; 3], [0, 9, 9], Mark::Held), entry([2; 3], [4; 3], Mark::Wanted)];
    let hints = world_state::Hints { unit: 4, ..Default::default() };
    let asked = State { serial: 1, as_of: 1, hints, entries };
    let asks = |s: &Pipeline, _: &Library, _: &str, storage: mr_core::pipeline::NodeInstance| {
        storage.read(In::asked, s.input("world state").named("asked"));
    };
    read_beside(asks, |p| {
        set(p, "asked", asked.words());
        next(p);
        set(p, "world.volume", between(&World::new(), &worlds()[0]));
        let given = |c: &[i32; 3]| c.iter().all(|v| (2..4).contains(v)) || c[0] < 0;
        Some(worlds()[0].iter().filter(|c| given(c.0)).map(|(c, m)| (*c, *m)).collect())
    });
}

/// Per storage, device and output of changes: two readers of it that ask nothing, beside what `asks`
/// has read it, hold the same once `fill` gave a world, however often the first begins over; of cells,
/// those `fill` says.
fn read_beside(asks: impl Fn(&Pipeline, &Library, &str, mr_core::pipeline::NodeInstance), fill: impl Fn(&mut CompiledPipeline) -> Option<World>) {
    for (name, _) in saving(&asking()) {
        for port in [volume::port(mr_core::PortRole::UNNAMED), world_state::port(mr_core::PortRole::UNNAMED)] {
            let mut lib = asking();
            let maker = lib.node(name).unwrap();
            let role = giving(&lib, name, port);
            let out = maker.outputs.iter().find(|o| o.role() == role).unwrap().clone();
            lib.nodes_mut().push(("keeps", keeper(&maker, out.name)));
            for on in devices(&lib, name) {
                let s = Pipeline::default();
                let storage = s.add(lib.listing(name).unwrap()).named("storage").within(s.unit(&[on]).named("there"));
                storage.read(In::changes, s.input("world"));
                asks(&s, &lib, name, storage);
                read_by_two(&s, storage.out(role), "of");
                let g = s.built_in(&lib).unwrap_or_else(|e| panic!("{name}: {e}"));
                let mut p = match CompiledPipeline::compile_with(&g, &lib, Options::default()) {
                    Err(e) if e.iter().any(|e| e.why == mr_core::Why::unopened()) => continue,
                    p => p.unwrap_or_else(|e| panic!("{e:?}\n{g}")),
                };
                let world = fill(&mut p);
                hold_the_same(&mut p, "of", &out, &format!("{name}.{} on {on}", out.name));
                if let Some(world) = world.filter(|_| out.typed() == volume::port(mr_core::PortRole::UNNAMED).typed()) {
                    let mut kept = World::new();
                    take(&mut kept, &next(&mut p)["of_one"]);
                    assert!(kept == world, "{name}.{} on {on}: holds {} cells of {}", out.name, kept.len(), world.len());
                }
            }
        }
    }
}

/// A storage that asks another for what it holds, in pieces or by what matters, and begins over asks
/// again and comes to hold the same, at every cell, edited since too.
#[test]
fn a_storage_begun_over_is_filled_again_as_it_asks() {
    let lib = asking();
    let all = saving(&lib);
    let nexts = all.iter().map(|a| a.0).cycle().skip(1);
    for ((name, _), into) in all.iter().zip(nexts) {
        for (on, by) in devices(&lib, name).iter().flat_map(|on| [(on, "in_pieces"), (on, "by_priority")]) {
            let Some(mut p) = keeping(&lib, name, on, true, Saved::Into(8.0, into, by)) else { continue };
            let mut before = World::new();
            for (k, world) in worlds().into_iter().enumerate() {
                set(&mut p, "world.volume", between(&before, &world));
                for begun in 0..3 {
                    if begun > 0 {
                        p.start_over("filled").unwrap();
                    }
                    // What it held before goes on being shown a run or two, each settled before.
                    (0..4).for_each(|_| _ = next(&mut p));
                    let full = (0..1000).any(|_| {
                        let given = next(&mut p);
                        given["filled"] == given["materials"] && given["materials"].iter().filter(|m| **m != 0).count() == world.len()
                    });
                    assert!(full, "{name} on {on} into {into}, {by}, world {k}, begun over {begun} times");
                }
                before = world;
            }
        }
    }
}

/// A storage taking in pieces what another holds, whichever of the library it is and wherever that
/// one's state is, comes to hold the same, at every cell, after edits too.
#[test]
fn a_storage_is_filled_from_any_other_in_pieces() {
    let lib = asking();
    let all = saving(&lib);
    let nexts = all.iter().map(|a| a.0).cycle().skip(1);
    for ((name, _), into) in all.iter().zip(nexts) {
        for on in devices(&lib, name) {
            let Some(mut p) = keeping(&lib, name, on, true, Saved::Into(8.0, into, "in_pieces")) else { continue };
            let mut before = World::new();
            for (k, world) in worlds().into_iter().enumerate() {
                let mut last = BTreeMap::new();
                let changes = unheld(&mut p, k, &before, &world);
                saved(&mut p, changes, |given| last = given);
                assert_eq!(last["materials"].iter().filter(|m| **m != 0).count(), world.len(), "{name} on {on}, world {k}");
                assert!(last["filled"] == last["materials"], "{name} on {on} into {into}, world {k}");
                before = world;
            }
        }
    }
}

/// A storage holding all another holds, by any strategy that asks for it whole, and from then on
/// asking for it in pieces, comes to hold the same though cells are cleared in every run meanwhile,
/// of the last pieces first: none it was given before stays.
#[test]
fn a_storage_taken_over_in_pieces_keeps_no_cell_cleared_meanwhile() {
    let lib = asking();
    let all = saving(&lib);
    let (into, in_pieces) = (all[0].0, the_world::strategy::stated().iter().position(|s| s.name() == "in_pieces").unwrap());
    for (name, _) in &all {
        for (on, whole) in devices(&lib, name).iter().flat_map(|on| [(on, "all"), (on, "by_priority")]) {
            let Some(mut p) = keeping(&lib, name, on, true, Saved::Into(4.0, into, whole)) else { continue };
            let mut world = worlds().swap_remove(0);
            set(&mut p, "world.volume", between(&World::new(), &world));
            let whole_by = (0..1000).any(|_| {
                let given = next(&mut p);
                given["filled"] == given["materials"] && given["filled"].iter().any(|m| *m != 0)
            });
            assert!(whole_by, "{name} on {on}: never whole by {whole}");
            p.restarted();
            p.set_knob("filled", "strategy", in_pieces as f64).unwrap();
            // Every cell below is cleared while it asks in pieces, however long its code takes.
            p.finish_builds();
            // What asks where nothing did is another pipeline: as it takes over it is given the
            // world.
            let given_anew = |p: &mut CompiledPipeline, world: &World| {
                if !p.restarted().is_empty() {
                    assert_eq!(whole, "all", "{name} on {on}: what each holds stands");
                    set(p, "world.volume", between(&World::new(), world));
                }
            };
            for _ in 0..40 {
                let last = world.keys().copied().max_by_key(|&[x, y, z]| [z, y, x]).unwrap();
                let less: World = world.iter().filter(|(c, _)| **c != last).map(|(c, m)| (*c, *m)).collect();
                given_anew(&mut p, &world);
                next(&mut p);
                given_anew(&mut p, &less);
                set(&mut p, "world.volume", between(&world, &less));
                let there = (0..100).any(|_| {
                    let given = next(&mut p);
                    given_anew(&mut p, &less);
                    given["materials"].iter().filter(|m| **m != 0).count() == less.len()
                });
                assert!(there, "{name} on {on}, by {whole}: cleared in the storage asked, {} left", less.len());
                world = less;
            }
            let mut end = BTreeMap::new();
            saved(&mut p, vec![], |given| end = given);
            assert_eq!(end["materials"].iter().filter(|m| **m != 0).count(), world.len(), "{name} on {on}");
            let kept = end["filled"].iter().zip(&end["materials"]).filter(|(a, b)| a != b).count();
            assert_eq!(kept, 0, "{name} on {on}, taken over from {whole}: cells another than there");
        }
    }
}

/// A world of `side` cells a side: a hill's surface, one cell thick, and a post at each corner.
fn wide(side: i32) -> World {
    let height = |x: i32, z: i32| (x * z / side + (x - side / 2).abs()) / 3;
    let hill = (0..side * side).map(|k| (k % side, k / side)).map(|(x, z)| ([x, height(x, z), z], 1 + (x ^ z) as u32 % 7));
    let posts = [[0, 0], [side - 1, 0], [0, side - 1], [side - 1, side - 1]];
    hill.chain(posts.into_iter().flat_map(|[x, z]| (0..side).map(move |y| ([x, y, z], 9)))).collect()
}

/// A world of 256 cells a side held by every storage whose state is on a GPU is saved from then on,
/// piece by piece, no call over the limit it has: each piece is asked for by itself, and joined they
/// are the world, one edited while they are given, in pieces given and to come.
#[test]
fn a_world_256_a_side_is_saved_from_a_gpu_within_the_limit() {
    let lib = asking();
    let world = wide(256);
    for (name, _) in saving(&lib).into_iter().filter(|s| devices(&lib, s.0).len() > 1) {
        let Some(mut p) = keeping(&lib, name, "gpu", true, Saved::InPieces(32.0)) else { return };
        let (mut kept, mut asked) = (World::new(), 0);
        held_before(&mut p, &[World::new(), world.clone()]);
        for _ in 0..3 {
            take(&mut kept, &next(&mut p)["pieces"]);
        }
        // Of the first piece's cells and of the last's some cleared, some made another, and new ones.
        let mut edited = world.clone();
        for z in [0, 1, 254, 255] {
            edited.retain(|c, _| c[2] != z || c[0] % 3 != 0);
            edited.iter_mut().filter(|(c, _)| c[2] == z && c[0] % 3 == 1).for_each(|(_, m)| *m = 11);
            edited.extend((0..9).map(|x| ([x, 200, z], 12)));
        }
        saved(&mut p, between(&world, &edited), |given| {
            take(&mut kept, &given["pieces"]);
            asked = stated(&given["state"]).serial;
        });
        let pieces: std::collections::BTreeSet<_> = edited.keys().map(|c| c.map(|v| v.div_euclid(32))).collect();
        assert!(asked as usize > pieces.len(), "{name}: asked {asked} times for {} pieces", pieces.len());
        assert!(kept == edited, "{name}: {} cells saved of {}", kept.len(), edited.len());
        eprintln!("{name}: asked {asked} times");
    }
}

/// A world of 256 cells a side come into a storage whose state is on a GPU while all is asked for at
/// once, by pieces: none of it is given but as the change it came as, and it is said where its first
/// cells lie.
#[test]
fn a_world_256_a_side_come_while_all_is_asked_for_is_not_given_at_once() {
    let lib = asking();
    let world = wide(256);
    for (name, _) in saving(&lib).into_iter().filter(|s| devices(&lib, s.0).len() > 1) {
        let Some(mut p) = keeping(&lib, name, "gpu", false, Saved::Asked) else { return };
        let entry = |lo, hi, mark, as_of| Entry { lo, hi, info: 0, priority: 0.0, mark, as_of };
        let hints = world_state::Hints { unit: 32, ..Default::default() };
        let asked = State { serial: 1, as_of: 5, hints, entries: vec![entry([i32::MIN; 3], [i32::MAX; 3], Mark::Wanted, 0)] };
        set(&mut p, "asked", asked.words());
        let said = |given: &BTreeMap<String, Vec<u32>>| stated(&given["state"]).entries;
        assert_eq!(said(&next(&mut p)), [entry([i32::MIN; 3], [i32::MAX; 3], Mark::Given, 5)], "{name}: of no cell all is given");
        set(&mut p, "world.volume", between(&World::new(), &world));
        let came = next(&mut p);
        assert_eq!(came["held"].len(), 4 * world.len(), "{name}: what came");
        let after = next(&mut p);
        for given in [&came, &after] {
            assert_eq!(said(given), [entry([0; 3], [32; 3], Mark::Held, 5)], "{name}");
        }
        assert_eq!(after["held"].len(), 0, "{name}");
    }
}

/// Every storage of the library gives out what it holds: saved in pieces, streamed, read back and
/// loaded into the reference and into the storage listed after it, the world is the one it keeps at
/// every cell, after edits too.
#[test]
fn a_world_any_storage_saves_is_that_world_loaded_into_another() {
    let lib = asking();
    let all = saving(&lib);
    eprintln!("{} storages save", all.len());
    assert!(all.len() > 2);
    let nexts = all.iter().map(|a| a.0).cycle().skip(1);
    let wrong: Vec<String> = all.iter().zip(nexts).flat_map(|(&storage, next)| lost(&lib, storage, next)).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A storage of this test's own, stating nothing of saving, or (`DROPS`) a way of its own that
/// leaves out a cell.
#[derive(Clone, Default)]
struct Kept<const DROPS: bool>(World);

impl<const DROPS: bool> VoxelVolume for Kept<DROPS> {
    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        let end = |a: usize, max: bool| {
            let along = self.0.keys().map(|c| c[a]);
            if max { along.max().map_or(0, |v| v + 1) } else { along.min().unwrap_or(0) }
        };
        ([0, 1, 2].map(|a| end(a, false)), [0, 1, 2].map(|a| end(a, true)))
    }
    fn material(&self, cell: [i32; 3]) -> u16 {
        self.0.get(&cell).map_or(0, |m| *m as u16)
    }
}

impl<const DROPS: bool> kept::Layout for Kept<DROPS> {
    type Volume = Self;
    fn volume(&self) -> Self {
        self.clone()
    }
    fn apply(&mut self, changes: impl Iterator<Item = ([i32; 3], u16)>) {
        for (cell, material) in changes {
            self.0.remove(&cell);
            if material != 0 {
                self.0.insert(cell, material.into());
            }
        }
    }
    fn held(&self, asked: Cuboid) -> Vec<([i32; 3], u16)> {
        kept::held(self, asked).into_iter().skip(DROPS.into()).collect()
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![]
    }
}

/// The library with [`Kept`] as a technique of the type of the storages.
fn planting<const DROPS: bool>() -> Bench {
    let mut lib = asking();
    let (saves, judge) = saving(&lib)[0];
    let is = lib.node(saves).unwrap().is;
    let planted = move || {
        let changes = the_world::port(In::changes).reads("volume").strategies(the_world::strategy::stated());
        let c = kept::node::<Kept<DROPS>>(changes, voxel_volume::port(In::volume), None);
        Node { is, tested: Some(judge), code: vec![], ..c }
    };
    lib.nodes_mut().push(("a_planted_storage", mr_core::node_maker(planted)));
    lib
}

/// A storage that leaves out a cell when it saves is found by its name, by the world read back and
/// by the check of its type, every other thing it gives right; the same storage leaving out nothing
/// is right in both.
#[test]
fn a_storage_dropping_a_cell_when_saving_is_caught_by_its_name() {
    let judged = |lib: &Bench| {
        let storage = *saving(lib).iter().find(|s| s.0 == "a_planted_storage").unwrap();
        let sampling = mr_core::scoring::Sampling { seeds: vec![1], ..Default::default() };
        let scores = mr_core::scoring::check(lib, storage.0, &sampling);
        assert!(!scores.is_empty());
        let outputs = scores.iter().flat_map(|s| s.outcome.as_ref().unwrap_or_else(|e| panic!("{}: {e}", s.node)).outputs.clone());
        let mut inexact: Vec<String> = outputs.filter(|o| o.equal != o.total).map(|o| o.output).collect();
        inexact.dedup();
        (lost(lib, storage, storage.1), inexact)
    };
    let (lost, inexact) = judged(&planting::<true>());
    // The world given in pieces and its edits, until none of its cells is left.
    assert!(lost.len() == 2 * 3 && lost.iter().all(|l| l.starts_with("a_planted_storage, ")), "{lost:#?}");
    assert_eq!(inexact, ["held"]);
    assert_eq!(judged(&planting::<false>()), (vec![], vec![]));
}

/// The calls made so far of each node of `p` on the cores of its sections.
fn calls(p: &CompiledPipeline) -> BTreeMap<String, u64> {
    let mut calls = BTreeMap::new();
    for (instance, k) in p.ran_on().into_iter().flat_map(|on| on.calls) {
        *calls.entry(instance).or_default() += k;
    }
    calls
}

/// What a storage holds, asked for by nothing, is not made: neither the storage's part of it nor
/// the node writing it runs, so nothing more is sent to a device.
#[test]
fn a_world_no_one_saves_costs_nothing() {
    let lib = asking();
    for (name, _) in saving(&lib) {
        let called = |f: &str| !lib.node(name).unwrap().functions.iter().any(|d| d.domain == Domain::Open && f == format!("storage.{}", d.name));
        for on in devices(&lib, name) {
            // Per world after the first, the calls made of each node, whichever section it is of.
            let ran = |saved: Saved, outputs: Option<&[&str]>| {
                let mut p = keeping(&lib, name, on, true, saved)?;
                if outputs.is_some() {
                    p.want_outputs(outputs).unwrap();
                    // What makes the others is left out once the pipeline without them takes over.
                    taken_over(&mut p, 1);
                }
                let (mut before, mut ran) = (World::new(), vec![]);
                for world in worlds() {
                    let so_far = calls(&p);
                    set(&mut p, "world.volume", between(&before, &world));
                    // A section whose value waits for the caller goes on once that took it.
                    let by_caller: Vec<String> = (0..2).flat_map(|_| (next(&mut p), p.ran()).1).collect();
                    p.settle();
                    let mut made = calls(&p);
                    made.iter_mut().for_each(|(instance, k)| *k -= so_far.get(instance).unwrap_or(&0));
                    for f in by_caller.iter().filter(|f| called(f) && !f.ends_with(".arrive")) {
                        *made.entry(f.split('.').next().unwrap().into()).or_default() += 1;
                    }
                    made.retain(|_, k| *k > 0);
                    ran.push(made);
                    before = world;
                }
                // The first run makes what the storage starts with, if none did before.
                ran.remove(0);
                Some(ran)
            };
            let Some(without) = ran(Saved::Not, None) else { continue };
            assert!(without[0].contains_key("storage"), "{name} on {on}: {without:?}");
            let unread = ran(Saved::InPieces(8.0), Some(&["materials"])).unwrap();
            assert_eq!(unread, without, "{name} on {on}");
            let read = ran(Saved::InPieces(8.0), None).unwrap();
            assert!(read[0]["storage"] > without[0]["storage"] && read[0].contains_key("write"), "{name}: {read:?}");
        }
    }
}

/// A world saved only once it is asked for, after edits, is all of the world then kept, its
/// storage begun over by nothing: what asks for it needs no more of the world than the storage holds.
#[test]
fn a_world_asked_for_later_is_saved_whole() {
    let lib = asking();
    let storage = saving(&lib)[0].0;
    let mut p = keeping(&lib, storage, "cpu", true, Saved::InPieces(8.0)).expect("the CPU opens");
    let [first, edited, ..] = &worlds()[..] else { unreachable!() };
    held_before(&mut p, &[World::new(), first.clone(), edited.clone()]);
    assert_eq!(p.restarted(), Vec::<String>::new());
    let mut kept = World::new();
    saved(&mut p, vec![], |given| take(&mut kept, &given["pieces"]));
    assert!(kept == *edited, "{} cells saved of {}", kept.len(), edited.len());
    // What matters was said before nobody asked: it is heard again.
    let mut p = keeping(&lib, storage, "cpu", true, Saved::Named(8.0)).expect("the CPU opens");
    let at = Entry { lo: [-5, -20, -3], hi: [9, 20, 4], info: 0, priority: 1.0, mark: Mark::Seen, as_of: 0 };
    set(&mut p, "matters", State { serial: 1, entries: vec![at], ..State::default() }.words());
    held_before(&mut p, &[World::new(), first.clone(), edited.clone()]);
    let mut kept = World::new();
    saved(&mut p, vec![], |given| take(&mut kept, &given["pieces"]));
    assert_eq!(kept, edited.iter().filter(|c| at.holds(*c.0)).map(|(c, m)| (*c, *m)).collect());
}
