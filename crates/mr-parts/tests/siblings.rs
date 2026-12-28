//! Siblings, the nodes of one node type that do one job each for an API, on the devices: the
//! library with every node of code for both of its APIs parted into a sibling for each, known by the
//! name the node had. A pipeline naming that stem is moved by its place, split over the devices of
//! both and asked across them, each time giving the words the node written once for both gives. A
//! sibling is held to its own code: the one of shader text crashes where it is called natively.
use mr_core::{Library, Node, Options, pipeline::BuiltPipeline};
use mr_testing::planted;
use mr_testing::{fed, pipeline_fed, run_stored};

const SIZES: [[u32; 2]; 2] = [[48, 31], [40, 26]];

/// `c` for `api` alone, of the stem `stem`, its state laid out as its siblings' where `layout`.
fn sibling(c: &Node, stem: &'static str, api: &'static str, native: bool, layout: bool) -> Node {
    let mut c = Node { api: Some(api), stem: Some(stem), layout: layout.then_some("planted"), ..c.clone() };
    c.functions.iter_mut().for_each(|f| f.apis.retain(|a| *a == api));
    c.code.retain(|(a, _)| *a == api);
    if !native {
        let new = c.new.clone();
        c.new = mr_core::instance_maker(move |k| {
            planted::around(new(k), move |_, f, _| panic!("function {f} of the sibling of `{stem}` for `{api}` is called natively"))
        });
    }
    c
}

/// The library, each node every function of which has code for both `apis` parted in two; and the
/// stems. `layout`: whether siblings with a state name one layout of it.
fn parted(layout: bool) -> (Library, Vec<&'static str>) {
    let mut lib = mr_parts::library();
    let (scalar, wgsl) = planted::apis(&lib);
    let both = |c: &Node| !c.functions.is_empty() && c.functions.iter().all(|f| [scalar, wgsl].iter().all(|a| f.apis.contains(a)));
    let names: Vec<_> = lib.nodes().iter().map(|n| n.0).collect();
    let found: Vec<(&'static str, Node)> = names.into_iter().filter_map(|n| Some((n, lib.node(n)?))).filter(|(_, c)| both(c)).collect();
    lib.nodes_mut().retain(|(n, _)| !found.iter().any(|(stem, _)| stem == n));
    for (stem, c) in &found {
        for (api, native) in [(scalar, true), (wgsl, false)] {
            let one = sibling(c, stem, api, native, layout);
            let name: &'static str = Box::leak(format!("{stem}_{api}").into_boxed_str());
            lib.nodes_mut().push((name, mr_core::node_maker(move || one.clone())));
        }
    }
    (lib, found.into_iter().map(|(stem, _)| stem).collect())
}

/// Every output's words of a run at each of [`SIZES`], or why it was not compiled; `None` where its
/// devices cannot be opened here.
fn words(g: &BuiltPipeline, lib: &Library) -> Option<Result<Vec<Vec<Vec<u32>>>, String>> {
    let p = match mr_testing::compiled(g, lib, Options::default())? {
        Ok(p) => p,
        Err(e) => return Some(Err(mr_core::compile::said(&e))),
    };
    let mut p = fed(p);
    let mut run = |s| run_stored(&mut p, s).unwrap_or_else(|e| panic!("{e:?}")).into_iter().map(|o| o.1.to_vec()).collect();
    Some(Ok(SIZES.iter().map(|&s| run(s)).collect()))
}

/// The instances of `g` of a stem.
fn of_stems<'g>(g: &'g BuiltPipeline, stems: &[&str]) -> Vec<&'g str> {
    g.instances.iter().filter(|n| stems.contains(&n.node.as_str())).map(|n| n.id.as_str()).collect()
}

#[test]
fn a_stem_gives_what_the_node_written_for_both_gives_wherever_it_is_placed() {
    let _keep = mr_core::Keep::new();
    let (whole, (lib, stems)) = (mr_parts::library(), parted(true));
    let on = |name: &str, ids: &[&str]| format!("{name}{}", ids.iter().map(|i| format!(" {i}.place=gpu")).collect::<String>());
    let (mut ran, mut failed) = (0, vec![]);
    for name in ["spine", "plain", "faces", "textured"] {
        let g = pipeline_fed(name);
        let ids = of_stems(&g, &stems);
        // Each on the CPU; each alone on the GPU, its readers and what it reads asked across; all there.
        let mut places = vec![vec![], ids.clone()];
        places.extend(ids.iter().map(|&id| vec![id]));
        for there in places {
            let name = on(name, &there);
            let g = pipeline_fed(&name);
            let (Some(one), Some(two)) = (words(&g, &whole), words(&g, &lib)) else {
                eprintln!("SKIPPED: {name}: its devices cannot be opened here");
                continue;
            };
            match (one, two) {
                (Ok(one), Ok(two)) if one == two => ran += 1,
                (Err(_), Err(_)) => {}
                (_, two) => failed.push(format!("{name}: {}", two.err().unwrap_or("other words".into()))),
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    assert!(ran >= 4, "{ran} ran");
}

/// `g` with its instance `id` split over the CPU and the GPU.
fn on_both(g: &BuiltPipeline, id: &str) -> BuiltPipeline {
    let mut g = g.clone();
    mr_testing::on_gpu(&mut g, |n| n.id == id);
    g.topology.units.iter_mut().for_each(|u| u.devices = vec!["cpu".into(), "gpu".into()]);
    mr_testing::instance_mut(&mut g, id).on = vec!["cpu".into(), "gpu".into()];
    g
}

#[test]
fn a_stem_is_split_over_the_devices_of_two_siblings_and_one_of_them_is_not() {
    let _keep = mr_core::Keep::new();
    let (whole, (lib, stems)) = (mr_parts::library(), parted(true));
    let (mut ran, mut named) = (0, 0);
    for name in ["plain", "faces"] {
        let g = pipeline_fed(name);
        for id in of_stems(&g, &stems) {
            let split = on_both(&g, id);
            let (Some(one), Some(two)) = (words(&split, &whole), words(&split, &lib)) else {
                eprintln!("SKIPPED: {name} {id}: its devices cannot be opened here");
                continue;
            };
            let Ok(one) = one else {
                assert!(two.is_err(), "{name} {id}: the node written for both is refused, its siblings not");
                continue;
            };
            assert!(two.as_ref().is_ok_and(|two| *two == one), "{name} {id}: {}", two.err().unwrap_or("other words".into()));
            ran += 1;
            let node = &split.instances.iter().find(|n| n.id == id).expect("it").node;
            for c in lib.siblings(node) {
                let mut one = split.clone();
                let sibling = c.listed.expect("listed");
                mr_testing::instance_mut(&mut one, id).node = sibling.into();
                let e = words(&one, &lib).expect("opened above").err().unwrap_or_else(|| panic!("{name} {id}: one sibling runs in one of the two APIs"));
                assert!(e.contains(&format!("`{sibling}` is written for")) || e.contains(" code"), "{e}");
                named += 1;
            }
        }
    }
    assert!(ran >= 1 && named == 2 * ran, "{ran} ran, {named} refused");
}

/// Without a layout of its state both keep, a sibling's object is asked in its own API alone.
#[test]
fn a_state_no_layout_is_named_of_is_not_asked_across() {
    let _keep = mr_core::Keep::new();
    let ((with, _), (without, _)) = (parted(true), parted(false));
    let g = pipeline_fed("plain prim.place=gpu");
    let Some(ran) = words(&g, &with) else { return eprintln!("SKIPPED: its devices cannot be opened here") };
    assert!(ran.is_ok(), "asked across by the layout both keep");
    let e = words(&g, &without).expect("opened above").expect_err("no layout both keep");
    assert!(e.contains("store.volume: runs on `gpu` and has no `wgsl` code"), "{e}");
}

/// A sibling named itself is run where its API is, or refused: never another of its stem.
#[test]
fn a_sibling_named_stands_where_its_api_runs_alone() {
    let _keep = mr_core::Keep::new();
    let (lib, stems) = parted(true);
    for place in ["cpu", "gpu"] {
        let g = pipeline_fed("plain");
        for id in of_stems(&g, &stems) {
            let g = if place == "gpu" { pipeline_fed(&format!("plain {id}.place=gpu")) } else { g.clone() };
            let node = &g.instances.iter().find(|n| n.id == id).expect("it").node;
            for c in lib.siblings(node) {
                let mut one = g.clone();
                mr_testing::instance_mut(&mut one, id).node = c.listed.expect("listed").into();
                let Some(ran) = words(&one, &lib) else {
                    eprintln!("SKIPPED: {id} on {place}: its devices cannot be opened here");
                    continue;
                };
                let fits = (c.api == Some(planted::apis(&lib).0)) == (place == "cpu");
                assert_eq!(ran.is_ok(), fits, "{:?} as {id} on {place}: {}", c.listed, ran.err().unwrap_or("ran".into()));
            }
        }
    }
}
