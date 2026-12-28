//! What a node type giving a view's hits promises: the hit of a pixel lies at its distance along the
//! ray of the camera the node instance gives, or, of a node giving none, of the camera it takes. So
//! a node giving a pixel the hit of another's ray and not saying whose ray it was is found. Asked
//! of every node of every type giving hits that the plain pipeline's rays can feed (their camera,
//! their query, their hits and the view), found by what the types state: the node stands beside
//! those rays, and a planted node instance says how far each hit's point is from the sides of the
//! cell it names.
use std::any::TypeId;
use std::collections::BTreeMap;

use mr_core::scoring::placements;
use mr_core::meta::meaning;
use mr_core::pipeline::{End, InstanceSpec};
use mr_core::{BuiltPipeline, Node, Library, Meaning, Need, Options, UnitSpec};
use mr_testing::{end, running, run_stored, link, made, instance_of, rays, shown, pipeline, words};

#[path = "sources/off_rays.rs"]
mod off_rays;

const SIZE: [u32; 2] = [64, 40];
const RUNS: usize = 4;
/// How far from its cell's sides a hit's point may lie by rounding, in cells.
const ROUNDED: f32 = 1e-3;

/// The types of a view's hits, its camera and the view, as the planted node reads them.
fn types() -> [TypeId; 3] {
    ["hits", "camera", "view"].map(|n| off_rays::off().inputs.iter().find(|i| i.name == n).expect("an input").typed())
}

/// The plain pipeline's rays: the pipeline without what shades them, and where a value of each type
/// they read or give comes from.
fn cast() -> (BuiltPipeline, BTreeMap<TypeId, End>) {
    let mut g = pipeline("plain");
    let (last, prim) = (shown(&g).id.clone(), rays(&g).clone());
    let hits = g.edges.iter().find(|e| e.to.instance == last && e.from.instance == prim.id).expect("the rays' hits read").from.clone();
    let c = mr_parts::library().node(&prim.node).unwrap();
    let given = c.outputs.iter().find(|o| o.name == hits.port).unwrap().typed();
    let read = g.edges.iter().filter(|e| e.to.instance == prim.id);
    let mut from: BTreeMap<TypeId, End> = read.map(|e| (c.inputs.iter().find(|i| i.name == e.to.port).unwrap().typed(), e.from.clone())).collect();
    from.insert(given, hits);
    g.instances.retain(|n| n.id != last);
    g.edges.retain(|e| e.to.instance != last);
    // What the shading alone read of the view is asked no more.
    g.inputs.iter_mut().for_each(|i| i.fields.retain(|(f, _)| ["w", "h"].contains(&f.as_str())));
    (g, from)
}

/// The nodes concerned: of each node type giving hits, those whose inputs can all come `from`
/// the rays (no generator, which makes values to check by).
fn concerned(lib: &Library, from: &BTreeMap<TypeId, End>) -> Vec<(&'static str, Node)> {
    let [hits, ..] = types();
    let fed = |c: &Node| c.inputs.iter().all(|i| i.need != Need::Always || from.contains_key(&i.typed()));
    let all = lib.nodes().iter().map(|(n, make)| (*n, make()));
    let instance = |c: &Node| matches!(meaning(lib, c), Some(Meaning::Compared | Meaning::Reference));
    all.filter(|(_, c)| instance(c) && c.outputs.iter().any(|o| o.typed() == hits) && fed(c)).collect()
}

/// Of node `name` at each placement, the pixels of all runs whose hit is off the ray of the
/// camera it gives, or of the one it takes where it gives none; with `taken`, of the one it takes.
fn astray(lib: &Library, name: &str, c: &Node, taken: bool) -> Vec<usize> {
    let [hits, camera, view] = types();
    let mut found = vec![];
    for place in placements(lib, c) {
        let (mut g, from) = cast();
        if let Some((unit, device)) = &place.unit {
            g.topology.units.push(UnitSpec::on(unit, &[device]));
        }
        let unit = place.unit.as_ref().map(|u| u.0.clone());
        g.instances.extend([InstanceSpec { unit, api: Some(place.api.into()), ..instance_of("tried", name) }, instance_of("off", "off")]);
        let mut edge = |from: &End, to: String| g.edges.push(mr_core::pipeline::EdgeSpec { from: from.clone(), ..link("x", &to) });
        for i in &c.inputs {
            if let Some(end) = from.get(&i.typed()) {
                edge(end, format!("tried.{}", i.name));
            }
        }
        let given = |ty: TypeId| c.outputs.iter().find(|o| o.typed() == ty).map(|o| end(&format!("tried.{}", o.name)));
        edge(&given(hits).expect("hits"), "off.hits".into());
        edge(&given(camera).filter(|_| !taken).unwrap_or_else(|| from[&camera].clone()), "off.camera".into());
        edge(&from[&view], "off.view".into());
        g.outputs = vec![("off".into(), end("off.off"))];
        let Some(p) = made(&mr_testing::holding(&g, lib, mr_testing::tests_world()), lib, Options::default()) else {
            eprintln!("SKIPPED: {name} ({}): its device cannot be opened here", place.shown);
            continue;
        };
        let mut p = running(p);
        let mut run = || words::<BTreeMap<_, _>>(run_stored(&mut p, SIZE).unwrap_or_else(|f| panic!("{name} ({}): {f}", place.shown))).remove("off").unwrap();
        let off: Vec<u32> = (0..RUNS).flat_map(|_| run()).collect();
        assert!(off.iter().any(|&w| f32::from_bits(w) != 0.0), "{name} ({}): no hit", place.shown);
        found.push(off.iter().filter(|&&w| f32::from_bits(w) > ROUNDED).count());
    }
    found
}

/// Each node's hits lie on the rays of the camera it gives; of one that gives a camera, not all
/// lie on those of the camera it takes: without the one it gives it would be found.
#[test]
fn hits_lie_on_the_rays_of_the_camera_given_with_them() {
    let mut lib = mr_parts::library();
    lib.nodes_mut().push(("off", mr_core::node_maker(off_rays::off)));
    let [_, camera, _] = types();
    let (mut wrong, mut lending) = (vec![], 0);
    for (name, c) in concerned(&lib, &cast().1) {
        let astray = |taken| astray(&lib, name, &c, taken);
        let own = astray(false);
        println!("{name}: {own:?} pixels off the rays of the camera with its hits");
        if own.iter().any(|&n| n > 0) {
            wrong.push(format!("{name}: {own:?} pixels hold a hit off the rays of the camera with its hits: it gives another ray's hit and not that ray's camera"));
        }
        if c.outputs.iter().any(|o| o.typed() == camera) {
            lending += 1;
            let taken = astray(true);
            println!("{name}: {taken:?} off those of the camera it takes");
            assert!(taken.iter().all(|&n| n > 0), "{name}: its camera is the one it takes, and no fault of it would be seen: {taken:?}");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(lending > 0, "no node gives a camera with its hits");
}
