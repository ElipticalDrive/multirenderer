//! The calls of a volume, counted: a planted pass-through between the spine's storage and its
//! walk counts each call of the volume (its port the storage's own, so it offers what the
//! storage offers and the walk picks the same code) and changes no hit. Parts are found by the
//! spine's shape and their ports' types, never by name. And the type's adapter of `empty` in a
//! reader requiring it ([`planted`]). Linked against the library as other
//! crates link it (`tests/linked.rs`): it reaches mr-testing, which the unit tests may not
//! (`tests/one_library.rs`).
use std::any::TypeId;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mr_core::pipeline::{EdgeSpec, End, InstanceSpec, Part as _};
use mr_core::{
    Access, Node, Cursor, Domain, DynInstance, FnDecl, BuiltPipeline, InputRole, Io, Library,
    Options, OutputRole,
};
use mr_core::{Port, CompiledPipeline, Stored};

use mr_parts::edges::voxel_volume::{Value, VoxelVolume, planted, port};
use mr_parts::nodes::changes_volume::generators::cells_volume;
use mr_parts::planted as shapes;

mr_core::roles! { in { r#in, v, volume, size, changes } out { out, v, size, volume } }

mr_core::parts! {
    Planted {
        Size = "size", Ramp = "ramp", Cells = "cells", CalledCells = "called_cells",
        Boxes = "boxes", Every = "every",
    }
}

/// The camera's grid: one ray per pixel.
const SCREEN: [u32; 2] = [64, 40];

/// Calls of a volume, by function.
#[derive(Default)]
struct Counts(AtomicU64);

/// A volume whose every call is counted, then asked of the volume it holds.
struct Counted(Value, Arc<Counts>);

impl Counted {
    fn tick(&self) {
        self.1.0.fetch_add(1, Ordering::Relaxed);
    }

}

impl VoxelVolume for Counted {
    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        self.tick();
        self.0.bounds()
    }
    fn material(&self, cell: [i32; 3]) -> u16 {
        self.tick();
        self.0.material(cell)
    }
    fn empty(&self, lo: [i32; 3], hi: [i32; 3]) -> bool {
        self.tick();
        self.0.empty(lo, hi)
    }
    fn material_at(&self, cell: [i32; 3], at: &mut Cursor) -> u16 {
        self.tick();
        self.0.material_at(cell, at)
    }
    fn empty_at(&self, lo: [i32; 3], hi: [i32; 3], at: &mut Cursor) -> bool {
        self.tick();
        self.0.empty_at(lo, hi, at)
    }
}

/// The planted pass-through's node: hands its input on, counted.
struct Pass(Arc<Counts>);

impl DynInstance for Pass {
    fn call(&mut self, _: usize, io: &mut Io) {
        let volume: Value = io.read::<Value>(In::r#in).clone();
        io.write::<Value>(Out::out, Arc::new(Counted(volume, self.0.clone())));
    }
}

/// The planted counting pass-through: input `in`, output `out`, both of the storage's output
/// port `ty` (its offers too).
fn pass(ty: Port, counts: Arc<Counts>) -> Node {
    let port = |name| Port { name, within: vec![], carries: vec![], ..ty.clone() };
    Node {
        inputs: vec![port("in")],
        outputs: vec![port("out")],
        functions: vec![FnDecl {
            reads: vec![In::r#in.read(Access::Calls)],
            writes: vec![Out::out.write(mr_core::Out::Callable)],
            apis: vec!["scalar"],
            ..FnDecl::new("pass", Domain::Open)
        }],
        doc: "Passes its volume on, each call counted.",
        ..Node::new(mr_core::instance_maker(move |_| Box::new(Pass(counts.clone()))))
    }
}

/// The tests' plain pipeline, the unlit spine, cut to its hits (camera, storage, walk, rays),
/// output `hits`; the ids of its storage and walk.
struct Spine {
    g: BuiltPipeline,
    store: String,
    walk: String,
}

/// A storage: its name, its input's name and its output.
type Store = (&'static str, &'static str, Port);
/// A walk: its name, its input's name and its output's.
type Walk = (&'static str, &'static str, &'static str);
/// A part as a pipeline names it: its name, its input's name and its output's.
type Named<'a> = (&'a str, &'a str, &'a str);

/// The spine's hits by its shape (camera, storage, walk, rays found as the tests find them).
fn spine() -> Spine {
    let full = mr_testing::pipeline("plain");
    let (cam, store) = (mr_testing::unfed(&full), mr_testing::storage(&full));
    let ids = [cam, store, mr_testing::walk(&full), mr_testing::rays(&full)];
    let kept: Vec<String> = ids.iter().map(|n| n.id.clone()).collect();
    let rays = &kept[3];
    let read = full.edges.iter().find(|e| &e.from.instance == rays).expect("the rays feed a reader");
    let inputs: Vec<&String> = full.inputs.iter().map(|i| &i.name).collect();
    let mut g = full.clone();
    g.instances.retain(|n| kept.contains(&n.id));
    let fed = |e: &&EdgeSpec| inputs.contains(&&e.from.instance) || kept.contains(&e.from.instance);
    let into = full.edges.iter().filter(|e| kept.contains(&e.to.instance));
    g.edges = into.filter(fed).cloned().collect();
    g.inputs.retain(|i| g.edges.iter().any(|e| e.from.instance == i.name));
    // Cut before what reads the features its inputs request (the shading): it requests none.
    let lib = mr_parts::library();
    for i in &mut g.inputs {
        let port = mr_core::input::stored_type(&lib, &i.ty).ok();
        let stated = port.and_then(|p| p.parts).map_or(&[][..], |p| p.stated);
        i.fields.retain(|(f, _)| !stated.contains(&f.as_str()));
    }
    g.outputs = vec![("hits".into(), read.from.clone())];
    Spine { g, store: kept[1].clone(), walk: kept[2].clone() }
}

impl Spine {
    /// The type of node `id`'s port an edge of the pipeline reaches: its input if `to`, else its
    /// output.
    fn ty(&self, lib: &Library, id: &str, to: bool) -> TypeId {
        let instance = self.g.instances.iter().find(|n| n.id == id).unwrap();
        let c = lib.node(&instance.node).unwrap();
        let end = |e: &EdgeSpec| if to { e.to.clone() } else { e.from.clone() };
        let port = end(self.g.edges.iter().find(|e| end(e).instance == id).unwrap()).port;
        let ports = if to { &c.inputs } else { &c.outputs };
        ports.iter().find(|p| p.name == port).unwrap().ty
    }

    /// The hits of `walk` over `store`, through the pass-through `counted` (if any).
    fn pipeline(&self, store: Named, walk: Named, counted: Option<&str>) -> BuiltPipeline {
        let mut g = self.g.clone();
        for n in &mut g.instances {
            if n.id == self.store || n.id == self.walk {
                n.node = if n.id == self.store { store.0 } else { walk.0 }.into();
                n.knobs.clear();
            }
        }
        for e in &mut g.edges {
            if e.to.instance == self.store {
                e.to.port = store.1.into();
            }
            if e.from.instance == self.store {
                e.from.port = store.2.into();
            }
            if e.to.instance == self.walk {
                e.to.port = walk.1.into();
            }
            if e.from.instance == self.walk {
                e.from.port = walk.2.into();
            }
        }
        if let Some(c) = counted {
            let between = |e: &&mut EdgeSpec| e.from.instance == self.store && e.to.instance == self.walk;
            let e = g.edges.iter_mut().find(between).expect("the storage feeds the walk");
            let mut out = e.clone();
            out.from = End { instance: "count".into(), port: "out".into() };
            e.to = End { instance: "count".into(), port: "in".into() };
            g.edges.push(out);
            g.instances.push(InstanceSpec {
                id: "count".into(),
                node: c.into(),
                knobs: vec![],
                unit: None,
                api: None,
                on: vec![],
                by: None,
                of: None,
                choices: vec![],
                places: Default::default(),
            });
        }
        g
    }
}

/// The library with a counting pass-through `counted_K` for the K-th storage, counting in
/// `counts`; the storages (parts reading what the spine's storage reads and giving a voxel
/// volume), the walks (parts reading a voxel volume and giving what the spine's walk gives).
fn counting(spine: &Spine, counts: &Arc<Counts>) -> (Library, Vec<Store>, Vec<Walk>) {
    let mut lib = mr_parts::library();
    let volume = TypeId::of::<Value>();
    let changes = spine.ty(&lib, &spine.store, true);
    let query = spine.ty(&lib, &spine.walk, false);
    let mut stores = vec![];
    let mut walks = vec![];
    for (name, _) in lib.nodes() {
        let c = lib.node(name).unwrap();
        let input = |ty| c.inputs.iter().find(|p| p.ty == ty);
        let output = |ty| c.outputs.iter().find(|p| p.ty == ty);
        if let (Some(i), Some(o)) = (input(changes), output(volume)) {
            stores.push((*name, i.name, o.clone()));
        }
        if let (Some(i), Some(o)) = (input(volume), output(query)) {
            walks.push((*name, i.name, o.name));
        }
    }
    for (k, (_, _, o)) in stores.iter().enumerate() {
        let (o, counts) = (o.clone(), counts.clone());
        let name: &'static str = Box::leak(format!("counted_{k}").into_boxed_str());
        let make = mr_core::node_maker(move || pass(o.clone(), counts.clone()));
        lib.nodes_mut().push((name, make));
    }
    (lib, stores, walks)
}

/// The hits of the first run of `g` on `world`, each part called through its dynamic code.
fn hits(g: &BuiltPipeline, lib: &Library, world: &str) -> Result<(std::sync::Arc<[u32]>, Stored), String> {
    let options = Options { fuse: false, ..Options::default() };
    let p = CompiledPipeline::compile_with(g, lib, options).map_err(|e| format!("{e:?}"))?;
    let mut p = mr_parts::Fed::with(p, world)?;
    mr_parts::set_size(&mut p.compiled, SCREEN)?;
    let out = p.run_stored().map_err(|f| f.to_string())?;
    let (_, words, stored) = out.into_iter().find(|(n, ..)| n == "hits").ok_or("no hits")?;
    Ok((words, stored))
}

/// The pass-through counts calls and changes no hit: the spine's walk's hits over its storage
/// through it are its hits without it.
#[test]
fn the_counted_volume_answers_as_the_volume() {
    let (spine, counts) = (spine(), Arc::new(Counts::default()));
    let (lib, stores, walks) = counting(&spine, &counts);
    let instance = |id: &str| spine.g.instances.iter().find(|n| n.id == id).unwrap().node.clone();
    let k = stores.iter().position(|s| s.0 == instance(&spine.store)).expect("the spine's storage");
    let walk = *walks.iter().find(|w| w.0 == instance(&spine.walk)).expect("the spine's walk");
    let store = (stores[k].0, stores[k].1, stores[k].2.name);
    let world = mr_testing::tests_world();
    let direct = hits(&spine.pipeline(store, walk, None), &lib, world).unwrap().0;
    let counted = format!("counted_{k}");
    let through = hits(&spine.pipeline(store, walk, Some(&counted)), &lib, world).unwrap().0;
    assert!(counts.0.load(Ordering::SeqCst) > 0, "calls counted");
    assert!(direct.iter().any(|&w| w != 0) && direct == through, "the same hits");
}

/// Per index `k`: twice the word there, and 1 more if every cell of box `k` is of material 0,
/// each asked its own.
struct EveryCell;

impl DynInstance for EveryCell {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (v, volume): (&Vec<u32>, &Value) = (io.read(In::v), io.read(In::volume));
        let empty = |k: u32| {
            let (lo, hi) = planted::of(k);
            let row = |y, z| (lo[0]..hi[0]).all(|x| volume.material([x, y, z]) == 0);
            (lo[2]..hi[2]).all(|z| (lo[1]..hi[1]).all(|y| row(y, z)))
        };
        let out: Vec<u32> = io.places().map(|px| 2 * v[px[0] as usize] + empty(px[0]) as u32).collect();
        io.write(Out::out, out);
    }
}

/// A reader stating scalar code, requiring `empty` of a storage offering none, is given the
/// type's adapter: compiled in, around a storage compiled in or one called, or called; each gives
/// what every cell asked gives.
#[test]
fn an_adapter_is_compiled_into_the_code_of_its_reader() {
    use mr_testing::FedRuns;
    let _keep = mr_core::Keep::new();
    let mut lib = mr_parts::library();
    const BOXES: [u32; 2] = [planted::SIDE.pow(3), 1];
    let apis = shapes::apis(&lib);
    let native = apis.0;
    let list = move |name| shapes::list(name, apis);
    let over = move |name, to: Out, reads| FnDecl {
        reads,
        writes: vec![to.write(mr_core::Out::One)],
        apis: vec![native],
        ..FnDecl::new(name, Domain::Grid(In::size.extent(&shapes::FLAT)))
    };
    let part = move |inputs, output, f, new: fn(&mr_core::Knobs) -> Box<dyn DynInstance>, code: Option<&'static str>| Node {
        inputs,
        outputs: vec![output],
        functions: vec![f],
        code: code.map(|c| (native, c)).into_iter().collect(),
        doc: "A planted part.",
        ..Node::new(mr_core::instance_maker(new))
    };
    let ramp = move || part(vec![list("size")], list("v"), over("ramp", Out::v, vec![]), |_| Box::new(shapes::Ramp), Some(shapes::RAMP));
    let both = || vec![In::v.read(Access::AtOwn), In::volume.read(Access::Calls)];
    let boxes = move || {
        let inputs = vec![list("size"), list("v"), port(In::volume).requires("empty")];
        part(inputs, list("out"), over("boxes", Out::out, both()), |_| Box::new(planted::Boxes), Some(planted::BOXES))
    };
    let every = move || part(vec![list("size"), list("v"), port(In::volume)], list("out"), over("every", Out::out, both()), |_| Box::new(EveryCell), None);
    // The storage with no code to build: called at run time.
    let called = || Node { code: vec![], ..cells_volume::reference() };
    lib.nodes_mut().extend([
        (Planted::Size.name(), mr_core::node_maker(move || shapes::size(&BOXES, apis))),
        (Planted::Ramp.name(), mr_core::node_maker(ramp)),
        (Planted::Boxes.name(), mr_core::node_maker(boxes)),
        (Planted::Every.name(), mr_core::node_maker(every)),
        (Planted::Cells.name(), mr_core::node_maker(cells_volume::reference)),
        (Planted::CalledCells.name(), mr_core::node_maker(called)),
    ]);
    for (storage, fuse) in [(Planted::Cells, false), (Planted::Cells, true), (Planted::CalledCells, true)] {
        let what = format!("{storage:?}, fuse {fuse}");
        let g = mr_testing::built(|s| {
            let n = s.add(Planted::Size).named("n");
            let store = s.add(storage).named("store");
            store.read(In::changes, s.input("world").named("world"));
            let ramp = s.add(Planted::Ramp).named("ramp");
            ramp.read(In::size, n.out(Out::size));
            for reader in [Planted::Boxes, Planted::Every] {
                let r = s.add(reader).named(reader.name());
                r.read(In::size, n.out(Out::size));
                r.read(In::v, ramp.out(Out::v));
                r.read(In::volume, store.out(Out::volume));
                s.output(r.out(Out::out)).named(reader.name());
            }
        });
        let options = Options { fuse, ..Options::default() };
        let p = mr_core::CompiledPipeline::compile_with(&g, &lib, options).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        let shown = |edge: &str| p.edges().iter().find(|e| e.edge == edge).expect("the edge").clone();
        let how = |edge: &str| shown(edge).how.to_string();
        let given = vec![mr_core::FnGiven { name: "empty", how: mr_core::Given::Adapter }];
        assert_eq!(shown("store.volume -> boxes.volume").functions, given, "{what}");
        assert_eq!(how("store.volume -> boxes.volume") == "compiled into its caller", fuse && storage == Planted::Cells, "{what}: {}", how("store.volume -> boxes.volume"));
        assert_eq!(how("ramp.v -> boxes.v") == "fused", fuse, "{what}: {}", how("ramp.v -> boxes.v"));
        let mut p = mr_testing::fed(p);
        let mut told = false;
        for run in 0..4 {
            let out: std::collections::HashMap<String, Vec<u32>> = p.stored().unwrap_or_else(|f| panic!("{what}: {f}")).into_iter().map(|o| (o.0.clone(), o.1.to_vec())).collect();
            assert_eq!(out["boxes"], out["every"], "{what}, run {run}");
            let says = |bit| out["every"].iter().any(|v| v % 2 == bit);
            told |= says(0) && says(1);
        }
        assert!(told, "{what}: some box is empty and some is not");
    }
}
