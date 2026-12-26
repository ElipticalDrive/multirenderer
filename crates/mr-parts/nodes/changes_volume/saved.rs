//! What a storage gives out saves the world it keeps: every storage's, written as a stream, read
//! back and loaded into others, is that world; a planted one that drops a cell is caught.
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use mr_core::{Access, BuiltStructure, Category, Component, Domain, DynNode, FnDecl, Io, Library, Options, Out, Port, Program, Read, Stored, Structure, Write};

use crate::edges::the_world::{self, geometry};
use crate::edges::voxel_volume::{self, VoxelVolume, kept};

/// Materials, one a cell asked: a type of this test's own.
type Materials = Arc<Vec<u32>>;

fn materials(name: &'static str) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Materials>().expect("materials").to_vec();
    let down = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| Box::new(Arc::new(w.to_vec()) as Materials) as mr_core::Value;
    Port::of::<Materials>(name).category(Category::new("planted materials", "A material a cell asked.")).stored(Stored::new(1, up, down))
}

fn compiled(g: &BuiltStructure, lib: &Library) -> Program {
    Program::compile_with(g, lib, Options::default()).unwrap_or_else(|e| panic!("{e:?}\n{g}"))
}

/// The cells asked: a box about every cell of [`worlds`], some of it empty in each.
const ASKED: Range<i32> = -13..13;

/// Gives the material its volume has at each cell of the box [`ASKED`], x fastest, then y.
struct Asks;

impl DynNode for Asks {
    fn call(&mut self, _: usize, io: &mut Io) {
        let volume: &voxel_volume::Value = io.input(0);
        let cells = ASKED.flat_map(|z| ASKED.flat_map(move |y| ASKED.map(move |x| [x, y, z])));
        let materials: Vec<u32> = cells.map(|c| volume.material(c).into()).collect();
        io.put(0, Arc::new(materials) as Materials);
    }
}

/// The library with the node asking a volume at every cell of a box.
fn asking() -> Library {
    let mut lib = crate::library();
    let native: Vec<&str> = lib.apis().iter().filter(|(_, a)| a.facts.native).map(|(n, _)| *n).collect();
    let asks = move || Component {
        inputs: vec![voxel_volume::port("volume")],
        outputs: vec![materials("materials")],
        functions: vec![FnDecl {
            reads: vec![Read::Input { input: 0, how: Access::Calls }],
            writes: vec![Write::Output { port: 0, how: Out::One }],
            apis: native.clone(),
            ..FnDecl::new("ask", Domain::Once)
        }],
        ..Component::new("Asks a volume at every cell of a box.", mr_core::node_maker(|_| Box::new(Asks)))
    };
    lib.components_mut().push(("planted_asks", mr_core::component_maker(asks)));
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

/// The components keeping a volume by a world's changes that give out what they hold, by the edge
/// types of their ports alone, each with the reference of its type.
fn saving(lib: &Library) -> Vec<(&'static str, &'static str)> {
    let volume = voxel_volume::port("").typed();
    let world = geometry::port("").typed();
    let gives = |c: &Component, ty| c.outputs.iter().any(|o| o.typed() == ty);
    let outside = Some(mr_core::Meaning::Generator);
    let all = mr_core::meta::meanings(lib).into_iter().filter(|m| m.2 != outside).map(|(name, c, _)| (name, c));
    all.filter(|(_, c)| gives(c, volume) && gives(c, world))
        .filter_map(|(name, c)| Some((name, *mr_core::check::references_of(lib, &c).first()?)))
        .collect()
}

/// The output of component `name` of the type of `port`.
fn giving(lib: &Library, name: &str, port: Port) -> &'static str {
    let c = lib.component(name).unwrap();
    c.outputs.iter().find(|o| o.typed() == port.typed()).unwrap().name
}

/// Storage `name` keeping the world `world`, its volume asked at every cell; and, where `saved`,
/// what it holds taken out as a stream.
fn keeping(lib: &Library, name: &str, saved: bool) -> Program {
    let s = Structure::default();
    let storage = s.node(name).named("storage");
    storage.read("changes", s.input("world"));
    let asks = s.node("planted_asks").named("asks");
    asks.read("volume", storage.out(giving(lib, name, voxel_volume::port(""))));
    s.output(asks.out("materials")).named("materials");
    if saved {
        let write = s.node("write").named("write").knob("way", "runs");
        write.read("value", storage.out(giving(lib, name, geometry::port(""))));
        s.output(write.out("stream")).named("saved");
    }
    compiled(&s.built_in(lib).unwrap(), lib)
}

/// What each of `storages`, made anew, says at every cell once the stream `saved` is loaded into it.
fn loaded(lib: &Library, storages: &[&'static str], saved: Vec<u32>) -> Vec<Vec<u32>> {
    let s = Structure::default();
    let read = s.node("read").named("read").of("world changes").knob("way", "runs");
    read.read("stream", s.input("raw stream").named("file"));
    let world = s.group(&the_world::port("").category_name()).named("loaded").member("geometry", read.out("value"));
    for (k, name) in storages.iter().enumerate() {
        let (storage, asks) = (s.node(name).named(&format!("storage{k}")), s.node("planted_asks").named(&format!("asks{k}")));
        storage.read("changes", world);
        asks.read("volume", storage.out(giving(lib, name, voxel_volume::port(""))));
        s.output(asks.out("materials")).named(&format!("materials{k}"));
    }
    let mut p = compiled(&s.built_in(lib).unwrap(), lib);
    let element = p.input_element("file").unwrap().clone();
    p.set_input("file", &element, saved).unwrap();
    p.next_stored().unwrap_or_else(|e| panic!("{storages:?}: {e}")).into_iter().map(|o| o.1.to_vec()).collect()
}

/// Where a world kept by storage `name`, saved after each of its edits and loaded into its
/// reference and into the storage `next`, is another than the one the storage says it keeps.
fn lost(lib: &Library, (name, reference): (&'static str, &'static str), next: &'static str) -> Vec<String> {
    let mut p = keeping(lib, name, true);
    let (mut before, mut wrong) = (World::new(), vec![]);
    let element = p.input_element("world.geometry").unwrap().clone();
    for (k, world) in worlds().into_iter().enumerate() {
        p.set_input("world.geometry", &element, between(&before, &world)).unwrap();
        let mut given = p.next_stored().unwrap_or_else(|e| panic!("{name}: {e}")).into_iter();
        let (kept, saved) = (given.next().unwrap().1.to_vec(), given.next().unwrap().1.to_vec());
        assert_eq!(kept.iter().filter(|m| **m != 0).count(), world.len(), "{name}: the box asked holds the world");
        for (into, words) in [reference, next].iter().zip(loaded(lib, &[reference, next], saved)) {
            let cells = words.iter().zip(&kept).filter(|(a, b)| a != b).count();
            if cells > 0 {
                wrong.push(format!("{name}, world {k}, saved and loaded into {into}: {cells} cells differ"));
            }
        }
        before = world;
    }
    wrong
}

/// Every storage of the library gives out what it holds: saved, streamed, read back and loaded into
/// the reference and into the storage listed after it, the world is the one it keeps at every cell,
/// after edits too.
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
struct Planted<const DROPS: bool>(World);

impl<const DROPS: bool> VoxelVolume for Planted<DROPS> {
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

impl<const DROPS: bool> kept::Layout for Planted<DROPS> {
    type By = geometry::Value;
    fn apply(&mut self, cell: [i32; 3], material: u16) {
        self.0.remove(&cell);
        if material != 0 {
            self.0.insert(cell, material.into());
        }
    }
    fn held(&self) -> Vec<([i32; 3], u16)> {
        kept::held(self).into_iter().skip(DROPS.into()).collect()
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![]
    }
}

/// The library with [`Planted`] as a technique of the type of the storages.
fn planting<const DROPS: bool>() -> Library {
    let mut lib = asking();
    let is = lib.component(saving(&lib)[0].0).unwrap().is;
    let planted = move || {
        let changes = the_world::port("changes").reads("geometry").asynchronous();
        let c = kept::component::<Planted<DROPS>>("A planted storage.", changes, voxel_volume::port("volume"), kept::Update::Once, None);
        Component { is, code: vec![], ..c }
    };
    lib.components_mut().push(("a_planted_storage", mr_core::component_maker(planted)));
    lib
}

/// A storage that leaves out a cell when it saves is found by its name, by the world read back and
/// by the check of its type, every other thing it gives right; the same storage leaving out nothing
/// is right in both.
#[test]
fn a_storage_dropping_a_cell_when_saving_is_caught_by_its_name() {
    let judged = |lib: &Library| {
        let storage = *saving(lib).iter().find(|s| s.0 == "a_planted_storage").unwrap();
        let sampling = mr_core::check::Sampling { seeds: vec![1], ..Default::default() };
        let scores = mr_core::check::check(lib, storage.0, &sampling);
        assert!(!scores.is_empty());
        let outputs = scores.iter().flat_map(|s| s.outcome.as_ref().unwrap_or_else(|e| panic!("{}: {e}", s.component)).outputs.clone());
        let mut inexact: Vec<String> = outputs.filter(|o| o.equal != o.total).map(|o| o.output).collect();
        inexact.dedup();
        (lost(lib, storage, storage.1), inexact)
    };
    let (lost, inexact) = judged(&planting::<true>());
    // Every world but the one of no cell.
    assert!(lost.len() == 2 * (worlds().len() - 1) && lost.iter().all(|l| l.starts_with("a_planted_storage, ")), "{lost:#?}");
    assert_eq!(inexact, ["held"]);
    assert_eq!(judged(&planting::<false>()), (vec![], vec![]));
}

/// What a storage holds, asked for by nothing, is not made.
#[test]
fn a_world_no_one_saves_costs_nothing() {
    let lib = asking();
    for (name, _) in saving(&lib) {
        let ran = |saved: bool| {
            let mut p = keeping(&lib, name, saved);
            let element = p.input_element("world.geometry").unwrap().clone();
            p.set_input("world.geometry", &element, between(&World::new(), &worlds()[0])).unwrap();
            p.next_stored().unwrap_or_else(|e| panic!("{name}: {e}"));
            p.ran().into_iter().filter(|f| f.starts_with("storage.")).collect::<Vec<_>>()
        };
        let (mut with, without) = (ran(true), ran(false));
        with.retain(|f| f != "storage.held");
        assert_eq!(with, without, "{name}");
        assert_eq!(ran(true).len(), without.len() + 1, "{name}");
    }
}
