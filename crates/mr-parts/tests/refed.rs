//! A knob changed live remakes its node instance, its state starting over as at the first run (a
//! storage made anew is filled again from the world): asked of every node's knobs, once
//! each.
use mr_testing::holders::{Holder, holders, placed, standing, swapped};
use mr_testing::{run_stored, pipeline};

use mr_core::compile::StoredOutput;
use mr_core::{BuiltPipeline, Invalid, CompiledPipeline};

const SCREEN: [u32; 2] = [160, 100];

/// The words of every output a pipeline of `g`, given its world by its parts, shows at its first `N` runs, `change` made
/// after the first; where it does not compile, why.
fn runs<const N: usize>(g: &BuiltPipeline, change: impl FnOnce(&mut CompiledPipeline)) -> Result<[Vec<StoredOutput>; N], Vec<Invalid>> {
    let mut p = mr_testing::Running::by_parts(CompiledPipeline::compile(g, &mr_parts::library())?, 0.0);
    let run = |p: &mut _| run_stored(p, SCREEN).unwrap_or_else(|e| panic!("{e}"));
    let mut change = Some(change);
    Ok(std::array::from_fn(|k| {
        if k == 1 {
            change.take().expect("once")(&mut p);
        }
        run(&mut p)
    }))
}

/// The tests' world, its changes planted: its first value, then one clearing a strip of its floor
/// and setting a block above it, then none.
fn edited_once() -> mr_parts::World {
    fn tests_world() -> mr_parts::World {
        mr_parts::worlds().into_iter().find(|w| w.0 == mr_testing::tests_world()).unwrap().1
    }
    fn changes(values: &[f64]) -> mr_parts::Feed {
        let whole = tests_world().members().into_iter().find(|m| m.1.changes.is_some()).unwrap().2;
        let (mut whole, mut value) = (whole(values), 0);
        Box::new(move || {
            value += 1;
            let strip = (0..32).flat_map(|x| (4..14).map(move |z| [x, 0, z, 0]));
            let block = (12..20).flat_map(|x| (20..24).map(move |y| [x, y, 10, 5]));
            match value {
                1 => whole(),
                2 => strip.chain(block).flatten().collect(),
                _ => vec![],
            }
        })
    }
    fn feed(path: &str) -> Option<mr_parts::NewFeed> {
        let of_changes = |m: &(String, mr_core::Port, _)| m.0 == path && m.1.changes.is_some();
        match tests_world().members().iter().any(of_changes) {
            true => Some(changes),
            false => (tests_world().feed)(path),
        }
    }
    mr_parts::World { feed, ..tests_world() }
}

/// `g` with every node but those making its world standing twice, its twin named `ID_twin`, reading the same inputs; each
/// output is shown of the twin too, as `NAME_twin`.
fn twinned(g: &BuiltPipeline) -> BuiltPipeline {
    let mut out = g.clone();
    let once = |id: &str| [mr_testing::WORLD, "day"].contains(&id);
    let twin = |id: &str| if !once(id) && g.instances.iter().any(|n| n.id == id) { format!("{id}_twin") } else { id.to_string() };
    out.instances.extend(g.instances.iter().filter(|n| !once(&n.id)).cloned().map(|mut n| {
        n.id = twin(&n.id);
        n
    }));
    out.edges.extend(g.edges.iter().filter(|e| !once(&e.to.instance)).cloned().map(|mut e| {
        (e.from.instance, e.to.instance) = (twin(&e.from.instance), twin(&e.to.instance));
        e
    }));
    out.outputs.extend(g.outputs.iter().cloned().map(|(name, mut end)| {
        end.instance = twin(&end.instance);
        (format!("{name}_twin"), end)
    }));
    out
}

/// Two storages of one world, a cell cleared and others set after its first value: a knob
/// remaking one of them alone has it given the world held now, so it answers as the other does,
/// and as before.
#[test]
fn a_storage_remade_answers_as_the_one_beside_it() {
    let _keep = mr_core::Keep::new();
    let (g, mut lib) = (pipeline("plain"), mr_parts::library());
    let store = mr_testing::storage(&g);
    let node = lib.node(&store.node).expect("the storage's node");
    let knob = node.knobs.first().expect("a storage's knob");
    let mut both = twinned(&g);
    mr_testing::together(&mut both, &mut lib);
    let both = mr_testing::knobbed(&mr_testing::planting(&both, &mut lib, edited_once()), &[(mr_testing::WORLD, "every", 0.001)]);
    let options = mr_core::Options { deterministic: true, ..Default::default() };
    let p = CompiledPipeline::compile_with(&both, &lib, options).unwrap_or_else(|e| panic!("{e:?}"));
    let mut p = mr_testing::Running::going_on(p);
    let shown = |p: &mut mr_testing::Running| {
        let images = mr_testing::run_at(p, SCREEN).unwrap_or_else(|e| panic!("{e}"));
        let of = |name: &str| images.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no {name}")).1.rgb.clone();
        [of("o.image"), of("o.image_twin")]
    };
    // What is told and given crosses to the world and back, each part by itself: some runs later.
    const LATER: usize = 50;
    let [edited, beside] = (0..LATER).map(|_| shown(&mut p)).last().expect("runs");
    assert!(edited == beside, "the edits change both images alike");
    let mut still = mr_testing::running(CompiledPipeline::compile(&g, &lib).unwrap_or_else(|e| panic!("{e:?}")));
    let images = mr_testing::run_at(&mut still, SCREEN).unwrap_or_else(|e| panic!("{e}"));
    assert!(images[0].1.rgb != edited, "the edits change the image");
    p.set_knob(&store.id, knob.name, mr_testing::other_values(knob)[0]).unwrap();
    let came = (0..LATER).any(|_| {
        let [remade, beside] = shown(&mut p);
        assert!(beside == edited, "the storage beside it");
        remade == edited
    });
    assert!(came, "the storage remade");
}

/// A world's setting changed while its pipeline runs shows the world of the new value alone, as a
/// pipeline given it from the first run does: no cell of the world before is left.
#[test]
fn a_world_set_anew_leaves_none_of_the_one_before() {
    let _keep = mr_core::Keep::new();
    let g = pipeline("spine");
    let made = || mr_testing::running(CompiledPipeline::compile(&g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}")));
    let smaller = |p: &mut mr_testing::Running| p.set_world("size", 12.0);
    let image = |p: &mut mr_testing::Running| mr_testing::run_at(p, SCREEN).unwrap().into_iter().find(|(n, _)| n == "image").unwrap().1.rgb;
    let (mut set, mut fresh) = (made(), made());
    let before = image(&mut set);
    smaller(&mut set);
    smaller(&mut fresh);
    let expected = image(&mut fresh);
    assert!(before != expected, "the setting changes the image");
    assert!(image(&mut set) == expected, "cells of the world before are left");
}

/// A knob changed live after the first run gives what a pipeline compiled with the value gives
/// at its second, or at its first (a node instance counting its runs counts anew, the world still,
/// given whole). Every knob of every node standing in pipelines, set to each other value
/// ([`mr_testing::other_values`]), at every placement its code offers, in the smallest shipped
/// pipeline holding its type that runs it there ([`mr_testing::holders`]). Once per node,
/// however many pipelines hold it. A value a fresh pipeline refuses is skipped, saying so.
#[test]
fn a_knob_set_live_shows_as_compiled() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let made = lib.made();
    let pipelines = mr_testing::shipped().into_iter().map(|(name, g)| (name, mr_testing::by_parts(&g))).collect::<Vec<_>>();
    let (mut knobs, mut differ) = (0, vec![]);
    for (ty, held) in holders(&made, &pipelines) {
        for q in standing(&made, ty).filter(|q| !q.node.knobs.is_empty()) {
            for place in mr_core::scoring::placements(&lib, &q.node) {
                let there = |(file, g, at): Holder| {
                    let g = swapped(&placed(g, at, &place), at, (q.name, &q.node));
                    match CompiledPipeline::compile(&g, &lib) {
                        Ok(_) => Some((file.to_string(), g, at)),
                        Err(e) => {
                            assert!(e.iter().all(|e| e.why.unfit() || e.why == mr_core::Why::Unreachable), "{file}: {}: {e:?}", q.name);
                            None
                        }
                    }
                };
                let Some((file, g, at)) = held.iter().copied().find_map(there) else {
                    eprintln!("SKIPPED {} on {}: no shipped pipeline runs it there", q.name, place.shown);
                    continue;
                };
                for (k, value) in q.node.knobs.iter().flat_map(|k| mr_testing::other_values(k).into_iter().map(move |v| (k, v))) {
                    let what = format!("{} on {} in {file}, knob `{}` at {value}", q.name, place.shown, k.name);
                    let mut fresh = g.clone();
                    let n = &mut fresh.instances[at];
                    n.knobs.retain(|(name, _)| name != k.name);
                    n.knobs.push((k.name.into(), value));
                    let expected = match runs::<2>(&fresh, |_| ()) {
                        Ok(e) => e,
                        Err(e) => {
                            eprintln!("SKIPPED {what}: a fresh pipeline refuses it: {e:?}");
                            continue;
                        }
                    };
                    let set = |p: &mut CompiledPipeline| p.set_knob(&g.instances[at].id, k.name, value).unwrap_or_else(|e| panic!("{what}: {e}"));
                    let shows = |got: &[StoredOutput], expected: &[Vec<StoredOutput>]| {
                        assert!(!got.is_empty(), "{what}: nothing shown");
                        expected.iter().any(|e| e.iter().map(|o| &o.1).eq(got.iter().map(|o| &o.1)))
                    };
                    let [_, got] = runs(&g, set).unwrap_or_else(|e| panic!("{what}: {e:?}"));
                    let same = shows(&got, &expected);
                    if !same {
                        differ.push(what);
                    }
                    knobs += 1;
                }
            }
        }
    }
    eprintln!("{knobs} knob values");
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
    assert!(knobs >= 1);
}
