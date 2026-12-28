//! A knob changed live remakes its node instance, its state starting over as at the first run (a
//! storage made anew is filled again from the world): asked of every node's knobs, once
//! each, and of a renderer started anew.
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use mr_testing::holders::{Holder, holders, placed, standing, swapped};
use mr_testing::{run_stored, pipeline_fed, unopened};

use mr_core::compile::StoredOutput;
use mr_core::{BuiltPipeline, Invalid, CompiledPipeline};

const SCREEN: [u32; 2] = [160, 100];

/// The words of every output a fed pipeline of `g` shows at its first `N` runs, `change` made
/// after the first; where it does not compile, why.
fn runs<const N: usize>(g: &BuiltPipeline, change: impl FnOnce(&mut CompiledPipeline)) -> Result<[Vec<StoredOutput>; N], Vec<Invalid>> {
    let mut p = mr_testing::fed(CompiledPipeline::compile(g, &mr_parts::library())?);
    let run = |p: &mut _| run_stored(p, SCREEN).unwrap_or_else(|e| panic!("{e}"));
    let mut change = Some(change);
    Ok(std::array::from_fn(|k| {
        if k == 1 {
            change.take().expect("once")(&mut p);
        }
        run(&mut p)
    }))
}

/// A renderer started anew ([`Isolated::restart`]) while its world is fed edits shows the world
/// as it is held now, its edits included, when its feeder starts anew the inputs the restart's
/// reply names (as `fly`'s window does): what one never restarted shows at the same run. The
/// restart replays the last value set, a list of edits, and the run after gives what is held in
/// its place. The reply names the inputs filling a state that started over: among them those a
/// knob remaking the storage names ([`CompiledPipeline::restarted`]: the world), each an input of
/// the pipeline, each once.
#[test]
fn a_renderer_started_anew_is_given_the_world_held_now() {
    use mr_core::{Isolated, RendererThread};
    let _keep = mr_core::Keep::new();
    let g = pipeline_fed("plain");
    if let Err(e) = CompiledPipeline::compile(&g, &mr_parts::library()) {
        assert!(unopened(&e), "{e:?}");
        eprintln!("SKIPPED: {e:?}");
        return;
    }
    let inputs: Vec<(String, String)> = mr_parts::inputs_of(&g);
    let mut feeder = mr_testing::feeder(&inputs);
    feeder.set(mr_testing::world(&g), "edits", 20.0).unwrap();
    let start = |name: &str| {
        let made = g.clone();
        RendererThread::start(name, move || CompiledPipeline::compile(&made, &mr_parts::library()))
    };
    let mut r = start("restarted");
    let driven = mr_parts::sized(&g, SCREEN).unwrap();
    let given = |r: &RendererThread, feeder: &mut mr_parts::Feeder, restarted: &[String]| {
        let values = driven.iter().cloned().chain(feeder.values(restarted)).collect();
        let shot = r.shoot_with(vec![], values, true).wait().unwrap();
        mr_parts::images(&shot.outputs.unwrap(), Some(SCREEN)).into_iter().find(|(n, _)| n == "image").unwrap().1
    };
    let shoot = |r: &RendererThread, feeder: &mut mr_parts::Feeder| given(r, feeder, &[]);
    let first = shoot(&r, &mut feeder);
    let edited = (0..3).map(|_| shoot(&r, &mut feeder)).last().unwrap();
    assert_ne!(edited.matching(&first), 1.0, "the edits change the image");
    let restarted = r.restart().wait().unwrap();
    assert_eq!(restarted.refused, Vec::<String>::new());
    let named = &restarted.restarted;
    // Each an input of the pipeline or a member of one (an input of a type of members stands as
    // its members held).
    assert!(named.iter().all(|n| g.inputs.iter().any(|i| mr_parts::feed::is(n, &i.name))), "{named:?}");
    assert!(named.iter().enumerate().all(|(k, n)| !named[..k].contains(n)), "{named:?}");
    let lib = mr_parts::library();
    let store = mr_testing::storage(&g);
    let node = lib.node(&store.node).expect("the storage's node");
    let knob = node.knobs.first().expect("a storage's knob");
    let value = mr_testing::other_values(knob)[0];
    let mut p = CompiledPipeline::compile(&g, &lib).unwrap();
    p.set_knob(&store.id, knob.name, value).unwrap();
    let by_knob = p.restarted();
    assert!(by_knob.iter().any(|i| mr_parts::feed::is(i, mr_testing::world(&g))), "{by_knob:?}");
    assert!(by_knob.iter().all(|i| named.contains(i)), "{by_knob:?} not all in {named:?}");
    let shown = given(&r, &mut feeder, &restarted.restarted);
    let (kept, mut beside) = (start("kept"), mr_testing::feeder(&inputs));
    beside.set(mr_testing::world(&g), "edits", 20.0).unwrap();
    let now = (0..5).map(|_| shoot(&kept, &mut beside)).last().unwrap();
    assert_ne!(now.matching(&first), 1.0, "the edits change the image");
    assert_eq!(shown.matching(&now), 1.0, "the image after the restart");
}

/// The tests' world, its changes planted: its first value, then one clearing a strip of its floor
/// and setting a block above it, then none.
fn edited_once() -> (&'static str, mr_parts::World) {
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
    ("edited_once", mr_parts::World { feed, ..tests_world() })
}

/// `g` with every node standing twice, its twin named `ID_twin`, reading the same inputs; each
/// output is shown of the twin too, as `NAME_twin`.
fn twinned(g: &BuiltPipeline) -> BuiltPipeline {
    let mut out = g.clone();
    let twin = |id: &str| if g.instances.iter().any(|n| n.id == id) { format!("{id}_twin") } else { id.to_string() };
    out.instances.extend(g.instances.iter().cloned().map(|mut n| {
        n.id = twin(&n.id);
        n
    }));
    out.edges.extend(g.edges.iter().cloned().map(|mut e| {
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
    let (g, mut lib) = (pipeline_fed("plain"), mr_parts::library());
    let store = mr_testing::storage(&g);
    let node = lib.node(&store.node).expect("the storage's node");
    let knob = node.knobs.first().expect("a storage's knob");
    let mut both = twinned(&g);
    mr_testing::together(&mut both, &mut lib);
    let p = CompiledPipeline::compile(&both, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let feeder = mr_parts::Feeder::among(&[edited_once()], &p.inputs(), &[]).unwrap();
    let mut p = mr_parts::Fed::of(p, feeder);
    let mut shown = |change: &dyn Fn(&mut CompiledPipeline)| {
        change(&mut p.compiled);
        let images = mr_testing::run_at(&mut p, SCREEN).unwrap_or_else(|e| panic!("{e}"));
        let of = |name: &str| images.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no {name}")).1.rgb.clone();
        [of("o.image"), of("o.image_twin")]
    };
    let [first, _] = shown(&|_| ());
    let [edited, beside] = shown(&|_| ());
    assert!(edited == beside && edited != first, "the edits change both images alike");
    let [remade, beside] = shown(&|p| p.set_knob(&store.id, knob.name, mr_testing::other_values(knob)[0]).unwrap());
    assert!(beside == edited, "the storage beside it");
    assert!(remade == edited, "the storage remade");
}

/// The tests' world held in part: the cells of a window along x, moved by a number the pipeline
/// sets, the floor alone standing for what lies outside, all of one material.
struct Window {
    whole: Vec<[u32; 4]>,
    at: Arc<AtomicI32>,
    /// The cells its values so far come to, those taken away since among them, as 0.
    held: BTreeMap<[u32; 3], u32>,
    /// The clock its values go by, and how many it made.
    clock: mr_parts::Clock,
    made: u32,
}

impl mr_core::asking::Source for Window {
    /// A value a tick; to readers that hold nothing any more, all that holds now, which readers that
    /// went on take too: what was taken away stands in it so.
    fn asked(&mut self, wanted: &mr_core::asking::Request, to: &mut mr_core::asking::Answers) {
        let mut values = vec![];
        while self.made != self.clock.ticks() {
            self.made += 1;
            values.push(self.next());
        }
        if wanted.anew && self.made > 0 {
            values = vec![self.held.iter().flat_map(|(&[x, y, z], &m)| [x, y, z, m]).collect()];
        }
        values.into_iter().for_each(|v| to.give(v, vec![]));
    }
}

impl Window {
    fn next(&mut self) -> Vec<u32> {
        let at = self.at.load(Ordering::Relaxed);
        let stands = |&[x, y, z, material]: &[u32; 4]| match (at..at + 16).contains(&(x as i32)) {
            true => Some(([x, y, z], material)),
            false => (y == 0).then_some(([x, y, z], 1)),
        };
        let now: BTreeMap<_, _> = self.whole.iter().filter_map(stands).collect();
        let gone = self.held.iter().filter(|(c, m)| **m != 0 && !now.contains_key(*c)).map(|(&c, _)| (c, 0));
        let come = now.iter().filter(|(c, m)| self.held.get(*c) != Some(m)).map(|(&c, &m)| (c, m));
        let changes: Vec<_> = gone.chain(come).collect();
        self.held.extend(changes.iter().copied());
        changes.into_iter().flat_map(|([x, y, z], m)| [x, y, z, m]).collect()
    }
}

/// A pipeline's own supplier of the world's changes, a window moved while it runs, the rest of the
/// world the tests': of two storages, the one a knob remakes is given what the supplier holds now,
/// so it answers as the one beside it, the window standing or moving in that run: whether the
/// supplier is asked for what it holds before the clock ticks for that run, with the tick
/// (deterministic: as the run begins), or whichever comes first.
#[test]
fn a_storage_remade_is_given_what_the_pipelines_own_supplier_holds() {
    let _keep = mr_core::Keep::new();
    let (g, mut lib) = (pipeline_fed("plain"), mr_parts::library());
    let store = mr_testing::storage(&g);
    let node = lib.node(&store.node).expect("the storage's node");
    let knob = node.knobs.first().expect("a storage's knob");
    let mut both = twinned(&g);
    mr_testing::together(&mut both, &mut lib);
    for (deterministic, before) in [(false, false), (false, true), (true, false)] {
        let options = mr_core::Options { deterministic, ..Default::default() };
        let p = CompiledPipeline::compile_with(&both, &lib, options).unwrap_or_else(|e| panic!("{e:?}"));
        let mut feeder = mr_testing::feeder(&p.inputs());
        let changes = |i: &&(String, String)| mr_core::input::stored_type(&lib, &i.1).unwrap().changes.is_some();
        let inputs = p.inputs();
        let input = inputs.iter().find(changes).expect("the world's changes");
        let first = feeder.values(&[]).into_iter().find(|v| v.0 == input.0).unwrap().2;
        let at = Arc::new(AtomicI32::new(0));
        let window = |f: &mr_parts::Feeder| Window { whole: first.as_chunks::<4>().0.to_vec(), at: at.clone(), held: BTreeMap::new(), clock: f.clock(), made: 0 };
        let begun = feeder.supplying(input, Box::new(window(&feeder))).unwrap_err();
        assert!(begun.contains(&input.0), "{begun}");
        let mut feeder = mr_testing::feeder(&inputs);
        feeder.supplying(input, Box::new(window(&feeder))).unwrap();
        let mut p = mr_parts::Fed::of(p, feeder);
        let (name, other) = (knob.name, mr_testing::other_values(knob)[0]);
        let mut shown = |to: i32, set: Option<f64>| {
            at.store(to, Ordering::Relaxed);
            if let Some(value) = set {
                p.compiled.set_knob(&store.id, name, value).unwrap();
                if before {
                    p.compiled.settle();
                }
            }
            let images = mr_testing::run_at(&mut p, SCREEN).unwrap_or_else(|e| panic!("{e}"));
            let of = |name: &str| images.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no {name}")).1.rgb.clone();
            let [image, beside] = [of("o.image"), of("o.image_twin")];
            assert!(image == beside, "the two storages, the window at {to}, deterministic {deterministic}, asked before the tick {before}");
            image
        };
        let first = shown(0, None);
        let moved = shown(8, None);
        assert!(moved != first, "the window moved");
        assert!(shown(8, Some(other)) == moved, "the storage remade, the window standing");
        assert!(shown(16, Some(knob.default_value())) != moved, "the storage remade as the window moves");
    }
}

/// A world's setting changed while its pipeline runs shows the world of the new value alone, as a
/// pipeline given it from the first run does: no cell of the world before is left.
#[test]
fn a_world_set_anew_leaves_none_of_the_one_before() {
    let _keep = mr_core::Keep::new();
    let g = mr_testing::pipeline_fed("spine");
    let made = || mr_testing::fed(CompiledPipeline::compile(&g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}")));
    let smaller = |p: &mut mr_parts::Fed| p.feeder.set(mr_testing::world(&g), "size", 12.0).unwrap();
    let image = |p: &mut mr_parts::Fed| mr_testing::run_at(p, SCREEN).unwrap().into_iter().find(|(n, _)| n == "image").unwrap().1.rgb;
    let (mut set, mut fresh) = (made(), made());
    let before = image(&mut set);
    smaller(&mut set);
    smaller(&mut fresh);
    let expected = image(&mut fresh);
    assert!(before != expected, "the setting changes the image");
    assert!(image(&mut set) == expected, "cells of the world before are left");
}

/// What a fresh pipeline of `g` whose storages say what they want of the world shows once it is
/// settled ([`CompiledPipeline::settled`]): its first runs may hold no world yet. None where all is
/// wanted: such a one is given the whole world with its first run.
fn settled(g: &BuiltPipeline) -> Option<Vec<StoredOutput>> {
    let mut p = mr_testing::fed(CompiledPipeline::compile(g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}")));
    // Named before the first run: the input nodes less than all is wanted of.
    if p.compiled.carry(vec![]).is_empty() {
        return None;
    }
    // The world is made, and the sections run, on threads of their own.
    let until = |p: &mut mr_parts::Fed, so: &mut dyn FnMut(&mut mr_parts::Fed) -> bool| {
        let came = (0..1_000_000).any(|_| {
            std::thread::yield_now();
            so(p)
        });
        assert!(came, "never settled");
    };
    until(&mut p, &mut |p| {
        run_stored(p, SCREEN).unwrap_or_else(|e| panic!("{e}"));
        p.settled()
    });
    Some(run_stored(&mut p, SCREEN).unwrap_or_else(|e| panic!("{e}")))
}

/// A knob changed live after the first run gives what a pipeline compiled with the value gives
/// at its second, or at its first (a node instance counting its runs counts anew, the world still);
/// where the value has its storage say what it wants of the world, what that pipeline gives once it
/// is settled, and nothing less: the live one holds the world already, and shows it in every run
/// ([`settled`]). Every knob of every node standing in pipelines, set to each other value
/// ([`mr_testing::other_values`]), at every placement its code offers, in the smallest shipped
/// pipeline holding its type that runs it there ([`mr_testing::holders`]). Once per node,
/// however many pipelines hold it. A value a fresh pipeline refuses is skipped, saying so.
#[test]
fn a_knob_set_live_shows_as_compiled() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let made = lib.made();
    let pipelines = mr_testing::shipped_fed();
    let (mut knobs, mut in_parts, mut differ) = (0, 0, vec![]);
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
                    let same = match settled(&fresh) {
                        None => {
                            let [_, got] = runs(&g, set).unwrap_or_else(|e| panic!("{what}: {e:?}"));
                            shows(&got, &expected)
                        }
                        Some(settled) => {
                            in_parts += 1;
                            let [_, live @ ..] = runs::<6>(&g, set).unwrap_or_else(|e| panic!("{what}: {e:?}"));
                            live.iter().all(|got| shows(got, std::slice::from_ref(&settled)))
                        }
                    };
                    if !same {
                        differ.push(what);
                    }
                    knobs += 1;
                }
            }
        }
    }
    eprintln!("{knobs} knob values, {in_parts} of them having a storage say what it wants");
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
    assert!(knobs >= 1 && in_parts >= 1);
}
