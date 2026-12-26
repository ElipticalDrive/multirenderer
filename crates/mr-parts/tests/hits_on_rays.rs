//! What a node type giving a view's hits promises: the hit of a pixel lies at its distance along the
//! ray of the camera the node gives, or, of a component giving none, of the camera it takes. So a
//! component giving a pixel the hit of another's ray and not saying whose ray it was is found. Asked
//! of every component of every type giving hits that the plain program's rays can feed (their camera,
//! their query, their hits and the view), found by what the types state: the component stands beside
//! those rays, and a planted node says how far each hit's point is from the sides of the cell it
//! names.
use std::any::TypeId;
use std::collections::BTreeMap;

use mr_core::check::placements;
use mr_core::meta::meaning;
use mr_core::structure::{End, NodeSpec};
use mr_core::{BuiltStructure, Component, Library, Meaning, Need, Options, UnitSpec};
use mr_testing::{end, fed, frame_stored, link, made, node_of, rays, shown, structure, words};

#[path = "sources/off_rays.rs"]
mod off_rays;

const SIZE: [u32; 2] = [64, 40];
const FRAMES: usize = 4;
/// How far from its cell's sides a hit's point may lie by rounding, in cells.
const ROUNDED: f32 = 1e-3;

/// The types of a view's hits, its camera and the view, as the planted node reads them.
fn types() -> [TypeId; 3] {
    ["hits", "camera", "view"].map(|n| off_rays::off().inputs.iter().find(|i| i.name == n).expect("an input").typed())
}

/// The plain program's rays: the structure without what shades them, and where a value of each type
/// they read or give comes from.
fn cast() -> (BuiltStructure, BTreeMap<TypeId, End>) {
    let mut g = structure("plain");
    let (last, prim) = (shown(&g).id.clone(), rays(&g).clone());
    let hits = g.edges.iter().find(|e| e.to.node == last && e.from.node == prim.id).expect("the rays' hits read").from.clone();
    let c = mr_parts::library().component(&prim.component).unwrap();
    let given = c.outputs.iter().find(|o| o.name == hits.port).unwrap().typed();
    let read = g.edges.iter().filter(|e| e.to.node == prim.id);
    let mut from: BTreeMap<TypeId, End> = read.map(|e| (c.inputs.iter().find(|i| i.name == e.to.port).unwrap().typed(), e.from.clone())).collect();
    from.insert(given, hits);
    g.nodes.retain(|n| n.id != last);
    g.edges.retain(|e| e.to.node != last);
    // What the shading alone read of the view is asked no more.
    g.inputs.iter_mut().for_each(|i| i.fields.retain(|(f, _)| ["w", "h"].contains(&f.as_str())));
    (g, from)
}

/// The components concerned: of each node type giving hits, those whose inputs can all come `from`
/// the rays (no generator, which stands outside a structure).
fn concerned(lib: &Library, from: &BTreeMap<TypeId, End>) -> Vec<(&'static str, Component)> {
    let [hits, ..] = types();
    let fed = |c: &Component| c.inputs.iter().all(|i| i.need != Need::Always || from.contains_key(&i.typed()));
    let all = lib.components().iter().map(|(n, make)| (*n, make()));
    let node = |c: &Component| matches!(meaning(lib, c), Some(Meaning::Compared | Meaning::Reference));
    all.filter(|(_, c)| node(c) && c.outputs.iter().any(|o| o.typed() == hits) && fed(c)).collect()
}

/// Of component `name` at each placement, the pixels of all frames whose hit is off the ray of the
/// camera it gives, or of the one it takes where it gives none; with `taken`, of the one it takes.
fn astray(lib: &Library, name: &str, c: &Component, taken: bool) -> Vec<usize> {
    let [hits, camera, view] = types();
    let mut found = vec![];
    for place in placements(lib, c) {
        let (mut g, from) = cast();
        if let Some((unit, device)) = &place.unit {
            g.topology.units.push(UnitSpec::on(unit, &[device]));
        }
        let unit = place.unit.as_ref().map(|u| u.0.clone());
        g.nodes.extend([NodeSpec { unit, api: Some(place.api.into()), ..node_of("tried", name) }, node_of("off", "off")]);
        let mut edge = |from: &End, to: String| g.edges.push(mr_core::structure::EdgeSpec { from: from.clone(), ..link("x", &to) });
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
        let Some(p) = made(&g, lib, Options::default()) else {
            eprintln!("SKIPPED: {name} ({}): its device cannot be opened here", place.shown);
            continue;
        };
        let mut p = fed(p);
        let mut frame = || words::<BTreeMap<_, _>>(frame_stored(&mut p, SIZE).unwrap_or_else(|f| panic!("{name} ({}): {f}", place.shown))).remove("off").unwrap();
        let off: Vec<u32> = (0..FRAMES).flat_map(|_| frame()).collect();
        assert!(off.iter().any(|&w| f32::from_bits(w) != 0.0), "{name} ({}): no hit", place.shown);
        found.push(off.iter().filter(|&&w| f32::from_bits(w) > ROUNDED).count());
    }
    found
}

/// Each component's hits lie on the rays of the camera it gives; of one that gives a camera, not all
/// lie on those of the camera it takes: without the one it gives it would be found.
#[test]
fn hits_lie_on_the_rays_of_the_camera_given_with_them() {
    let mut lib = mr_parts::library();
    lib.components_mut().push(("off", mr_core::component_maker(off_rays::off)));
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
    assert!(lending > 0, "no component gives a camera with its hits");
}
