//! A world made by a node inside a pipeline: the picture is that of the same world handed in from
//! outside, whatever its readers ask of it and whichever of its knobs is set while it runs; and one
//! whose cells come from a file the host lends, which without it is refused by the file's name.
use std::sync::Arc;

use mr_core::pipeline::BuiltPipeline;
use mr_core::strategy::STRATEGY;
use mr_core::{CompiledPipeline, Host, Invalid, Library, Why};
use mr_parts::feed::{Fed, Feeder};
use mr_testing::{end, handed, instance_mut, instance_of, link, pipeline, shipped, unasked, unopened};

const SIZE: [u32; 2] = [160, 100];
/// The world outside, and the node making it inside, with the settings both are given: a small one.
const OUTSIDE: &str = "forest";
const INSIDE: &str = "forest";
const DAY: &str = "sun_at_hour";
const SMALL: [(&str, f64); 3] = [("extent", 24.0), ("trees", 4.0), ("high", 12.0)];

/// `g`, its input node `world` replaced by a node instance making the world, by the part each reader
/// reads, the lights by way of the day's; an edge for a part no world has is left out, its reader
/// refused if it needs one.
fn holding(mut g: BuiltPipeline, lib: &Library) -> BuiltPipeline {
    let part = |to: &mr_core::pipeline::End| {
        let node = &g.instances.iter().find(|n| n.id == to.instance).expect("a reader").node;
        let reads = lib.node(node).expect("listed").inputs.into_iter().find(|p| p.name == to.port).expect("its input").reads;
        let part = reads[0].0;
        Some(if part == "volume" { "cells" } else { part.rsplit('.').next()? })
    };
    g.edges.retain_mut(|e| {
        let from = if e.from == end("world") { part(&e.to) } else { return true };
        from.is_some_and(|from| {
            e.from = end(&if from == "lights" { "day.lights".into() } else { format!("world.{from}") });
            true
        })
    });
    g.inputs.retain(|i| i.name != "world");
    g.instances.extend([instance_of("world", INSIDE), instance_of("day", DAY)]);
    g.edges.push(link("world.lights", "day.lights"));
    small(g)
}

/// `g`, the world inside it given the settings of [`SMALL`].
fn small(mut g: BuiltPipeline) -> BuiltPipeline {
    instance_mut(&mut g, "world").knobs.extend(SMALL.map(|(k, v)| (k.to_string(), v)));
    g
}

/// `g` compiled with `lib`, none where its devices do not open here.
fn compiled(g: &BuiltPipeline, lib: &Library) -> Option<CompiledPipeline> {
    match CompiledPipeline::compile(g, lib) {
        Err(e) if unopened(&e) => {
            eprintln!("SKIPPED: {e:?}");
            None
        }
        p => Some(p.unwrap_or_else(|e| panic!("{g}{e:?}"))),
    }
}

fn picture(p: &mut CompiledPipeline) -> Vec<u32> {
    mr_parts::set_size(p, SIZE).unwrap();
    p.settled_values().unwrap_or_else(|f| panic!("{f}")).remove(0).words.to_vec()
}

/// `g`, the world handed in from outside.
fn fed(g: &BuiltPipeline, lib: &Library) -> Option<Fed> {
    let p = compiled(g, lib)?;
    let mut feeder = Feeder::of_world(&p.inputs(), OUTSIDE).unwrap();
    SMALL.iter().for_each(|(k, v)| feeder.set("world", k, *v).unwrap());
    let mut p = Fed::of(p, feeder);
    mr_parts::set_size(&mut p, SIZE).unwrap();
    Some(p)
}

fn settled(p: &mut Fed) -> Vec<u32> {
    p.run_settled().unwrap_or_else(|f| panic!("{f}")).remove(0).words.to_vec()
}

fn is_a_picture(words: &[u32]) {
    assert!(words.chunks(3).any(|c| c != &words[..3]), "one colour: no world");
}

/// The rays a device's hardware answers, and the spine on the host, each given the world inside
/// against each with the same world from outside.
#[test]
fn a_world_inside_gives_the_picture_of_the_same_world_handed_in() {
    let lib = mr_parts::library();
    let spine = handed(pipeline("spine view.media=0"));
    let hardware = handed(pipeline("cells-hardware"));
    for from_outside in [hardware, spine] {
        let inside = holding(from_outside.clone(), &lib);
        let Some(want) = fed(&from_outside, &lib).as_mut().map(settled) else { continue };
        is_a_picture(&want);
        let mut p = compiled(&inside, &lib).expect("opened just now");
        assert!(p.inputs().iter().all(|(name, _)| name == "view"), "{:?}", p.inputs());
        assert!(picture(&mut p) == want, "{inside}");
        assert!(picture(&mut p) == want, "asked again: {inside}");
    }
}

/// Asked for box by box, by whichever strategy the storage goes by, the whole world comes all the
/// same.
#[test]
fn a_world_inside_is_given_as_its_storage_asks() {
    let lib = mr_parts::library();
    let g = holding(handed(pipeline("plain")), &lib);
    let want = picture(&mut compiled(&g, &lib).unwrap());
    is_a_picture(&want);
    for (strategy, piece) in [("by_priority", None), ("in_pieces", Some(8.0)), ("in_pieces", None)] {
        let mut g = g.clone();
        let stated = lib.node(&instance_mut(&mut g, "store").node).unwrap().knobs;
        let modes = stated.iter().find(|k| k.name == STRATEGY).expect("strategies").modes;
        let picked = modes.iter().find(|m| m.name == strategy).expect("stated").value;
        let knobs = &mut instance_mut(&mut g, "store").knobs;
        knobs.push((STRATEGY.into(), picked));
        knobs.extend(piece.map(|p| ("piece".to_string(), p)));
        let mut p = compiled(&g, &lib).unwrap();
        assert!(picture(&mut p) == want, "{strategy} {piece:?}");
    }
}

/// A knob of the world set while the pipeline runs shows the world compiled with it, with nothing
/// left of the one before; so does its storage begun over.
#[test]
fn a_knob_of_a_world_inside_set_while_it_runs_shows_that_world() {
    let lib = mr_parts::library();
    let g = holding(handed(pipeline("plain")), &lib);
    let mut running = compiled(&g, &lib).unwrap();
    let mut now = g;
    let mut before = picture(&mut running);
    for (knob, value) in [("seed", 7.0), ("extent", 12.0), ("extent", 24.0)] {
        running.set_knob("world", knob, value).unwrap();
        instance_mut(&mut now, "world").knobs.push((knob.into(), value));
        let want = picture(&mut compiled(&now, &lib).unwrap());
        assert!(want != before, "{knob}={value} changes nothing seen");
        assert!(picture(&mut running) == want, "{knob}={value}");
        before = want;
    }
    running.start_over("store").unwrap();
    assert!(picture(&mut running) == before, "its storage begun over");
}

/// Sets `knob` of the storage `store` while `p` runs. Of the runs made since, those that say they are
/// made of everything given show `want`, the world whole, and some do.
fn remade(p: &mut CompiledPipeline, store: &str, (knob, value): (&str, f64), want: &[u32], what: &str) {
    p.set_knob(store, knob, value).unwrap();
    p.finish_builds();
    let began = std::time::Instant::now();
    for whole in 0..3 {
        let shown = loop {
            let shown = p.next_values().unwrap_or_else(|f| panic!("{f}")).remove(0).words;
            assert!(began.elapsed().as_secs() < 20, "{what}: `{knob}` at {value}: never whole");
            // Said at once, or once what the run left the sections to do is done.
            if p.holds_all() || { p.settle(); p.holds_all() } {
                break shown;
            }
        };
        assert!(shown[..] == want[..], "{what}: `{knob}` at {value}: whole run {whole} after {:?} lacks the world", began.elapsed());
    }
}

/// The storage of a world inside remade by any of its knobs set while the pipeline runs, there and
/// back, holds the world again, and no run says so before it does.
#[test]
fn a_storage_remade_by_a_knob_says_it_holds_the_world_once_it_does() {
    let lib = mr_parts::library();
    let g = pipeline("spine");
    let store = mr_testing::storage(&g).clone();
    let mut p = compiled(&g, &lib).unwrap();
    let want = picture(&mut p);
    is_a_picture(&want);
    for k in lib.node(&store.node).unwrap().knobs {
        for value in mr_testing::other_values(&k).into_iter().flat_map(|v| [v, k.default_value()]) {
            remade(&mut p, &store.id, (k.name, value), &want, &store.node);
        }
    }
}

/// The strategies of a storage one after another, by number: each three of them in a row.
pub(crate) const WALK: [usize; 14] = [0, 1, 0, 1, 2, 0, 2, 1, 2, 1, 0, 2, 0, 1];

/// So does each storage, here and on a GPU, whichever strategies it asked by before: each pair and
/// each three of them one after the other. Asking anew, it hears a world that began over with it and
/// numbers its answers from the start.
#[test]
fn a_storage_asking_by_one_strategy_after_another_holds_the_world() {
    let lib = mr_parts::library();
    let made = lib.made();
    let store = mr_testing::storage(&pipeline("plain")).clone();
    let storages = made.of_type(made.type_name(made.part(&store.node).expect("listed")).expect("typed"));
    for node in storages.filter(|p| p.meaning == Some(mr_core::Meaning::Compared)).map(|p| p.name) {
        let knob = lib.node(node).unwrap().knobs.into_iter().find(|k| k.name == STRATEGY).expect("a strategy");
        let values: Vec<f64> = knob.modes.iter().map(|m| m.value).collect();
        let threes: std::collections::BTreeSet<&[usize]> = WALK.windows(3).filter(|w| w[0] != w[1] && w[1] != w[2]).collect();
        assert_eq!((values.len(), threes.len()), (3, 3 * 2 * 2), "every three, one after the other");
        for place in ["", " store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu"] {
            let what = format!("{node}{place}");
            let g = pipeline(&format!("plain {}={node}{place}", store.id));
            let Some(mut p) = compiled(&g, &lib) else { continue };
            let want = picture(&mut p);
            is_a_picture(&want);
            WALK.iter().for_each(|&k| remade(&mut p, &store.id, (STRATEGY, values[k]), &want, &what));
        }
    }
}

/// Runs `p` until it shows `want`, and then a while, in which it goes on showing it.
fn comes_to(p: &mut CompiledPipeline, want: &[u32], what: &str) {
    let began = std::time::Instant::now();
    while picture(p) != want {
        assert!(began.elapsed().as_secs() < 20, "{what}: never shown");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(1));
        assert!(picture(p) == want, "{what}: shown, and then no more");
    }
}

/// A world inside goes on by its clock, as many values as it is told, and shows then what the same
/// world handed in shows after as many: whether its storage asks for all of it or box by box, and
/// begun over, before it stands or after.
#[test]
fn a_world_inside_goes_on_by_the_clock() {
    const TIMES: usize = 6;
    let lib = mr_parts::library();
    let given = handed(pipeline("plain"));
    let mut p = fed(&given, &lib).unwrap();
    p.feeder.set("world", "edits", 24.0).unwrap();
    let still = settled(&mut p);
    (1..TIMES).for_each(|_| _ = settled(&mut p));
    let want = settled(&mut p);
    assert!(want != still, "its edits are not seen");
    let mut g = holding(given, &lib);
    instance_mut(&mut g, "world").knobs.extend([("edits", 24.0), ("every", 0.003), ("times", TIMES as f64)].map(|(k, v)| (k.to_string(), v)));
    for strategy in [None, Some("by_priority"), Some("in_pieces")] {
        let mut g = g.clone();
        if let Some(strategy) = strategy {
            let stated = lib.node(&instance_mut(&mut g, "store").node).unwrap().knobs;
            let modes = stated.iter().find(|k| k.name == STRATEGY).expect("strategies").modes;
            instance_mut(&mut g, "store").knobs.push((STRATEGY.into(), modes.iter().find(|m| m.name == strategy).expect("stated").value));
        }
        let mut p = compiled(&g, &lib).unwrap();
        for _ in 0..3 {
            picture(&mut p);
            p.start_over("store").unwrap();
        }
        comes_to(&mut p, &want, &format!("{strategy:?}, begun over as it goes on"));
        p.start_over("store").unwrap();
        comes_to(&mut p, &want, &format!("{strategy:?}, begun over as it stands"));
        p.set_knob("world", "times", 0.0).unwrap();
        p.set_knob("world", "every", 0.0).unwrap();
        comes_to(&mut p, &still, &format!("{strategy:?}, made to stand"));
    }
}

/// A feature switched on while the pipeline runs shows what the pipeline compiled with it shows, the
/// parts of the world only it reads made then; switched off, what the one without shows.
#[test]
fn a_feature_switched_on_is_given_its_parts_of_a_world_inside() {
    let lib = mr_parts::library();
    let with = |lighting: f64| {
        let mut g = pipeline("spine");
        mr_testing::set_field(&mut g, "view", "lighting", Some(lighting));
        mr_testing::set_field(&mut g, "view", &format!("{}lighting", mr_core::compile::SWITCHABLE), Some(1.0));
        g
    };
    let of = |lighting: f64| picture(&mut compiled(&with(lighting), &lib).unwrap());
    let (dark, lit) = (of(0.0), of(1.0));
    assert!(dark != lit, "the lighting changes nothing seen");
    for first in [0.0, 1.0] {
        let mut p = compiled(&with(first), &lib).unwrap();
        for lighting in [first, 1.0 - first, first, 1.0 - first] {
            p.set_knob("view", "lighting", lighting).unwrap();
            comes_to(&mut p, if lighting == 1.0 { &lit } else { &dark }, &format!("from {first}, lighting {lighting}"));
        }
    }
}

/// The hour of the day a world inside is shown at moves its sun: at noon the picture is that of the
/// world handed in, whose day is noon where nothing is said, and set while it runs that of one
/// compiled at it.
#[test]
fn the_hour_of_a_world_inside_moves_its_sun() {
    let lib = mr_parts::library();
    let given = handed(pipeline("spine-lit-medium view.lighting=1 view.media=0"));
    let mut g = holding(given.clone(), &lib);
    let mut running = compiled(&g, &lib).unwrap();
    let noon = picture(&mut running);
    assert!(noon == settled(&mut fed(&given, &lib).unwrap()));
    running.set_knob("day", "hour", 8.0).unwrap();
    instance_mut(&mut g, "day").knobs.push(("hour".into(), 8.0));
    let morning = picture(&mut compiled(&g, &lib).unwrap());
    assert!(morning != noon, "the hour changes nothing seen");
    assert!(picture(&mut running) == morning);
}

/// The world each shipped pipeline holds, by the name it is handed in by too.
fn held(g: &BuiltPipeline) -> String {
    let worlds = mr_parts::worlds();
    let mut of = g.instances.iter().filter(|n| worlds.iter().any(|w| w.0 == n.node));
    let world = of.next().unwrap_or_else(|| panic!("no world: {g}"));
    assert!(of.next().is_none(), "two worlds: {g}");
    world.node.clone()
}

/// Every shipped pipeline holds its world and the day it is shown at, has no input for one, and
/// shows what it shows of that world handed in, its views asking alone for what it uses.
#[test]
fn every_shipped_pipeline_holds_its_world() {
    let lib = mr_parts::library();
    for (name, g) in shipped() {
        let (world, given) = (held(&g), handed(g.clone()));
        assert!(g.inputs.iter().all(|i| i.ty != "world"), "{name}");
        assert_eq!(given.instances.len() + 2, g.instances.len(), "{name}: its world and its day");
        let Some(mut p) = compiled(&g, &lib) else { continue };
        let shown = picture(&mut p);
        is_a_picture(&shown);
        let asked = Feeder::of_world(&mr_parts::inputs_asking(&given, &lib), &world).unwrap().asked(&given, &lib).pipeline;
        let p = compiled(&asked, &lib).expect("opened just now");
        let feeder = Feeder::of_world(&p.inputs(), &world).unwrap();
        let mut p = Fed::of(p, feeder);
        mr_parts::set_size(&mut p, SIZE).unwrap();
        assert!(settled(&mut p) == shown, "{name}");
    }
}

/// What a world inside gives crosses to its readers together, its changes and its standing parts: in
/// a run in which nothing changed, what reads the standing parts is not run for the changes there
/// might have been.
#[test]
fn a_still_world_inside_makes_nothing_again() {
    let lib = mr_parts::library();
    for name in ["spine", "spine-lit-medium"] {
        let mut p = compiled(&pipeline(name), &lib).unwrap();
        let shown = picture(&mut p);
        assert!(picture(&mut p) == shown, "{name}");
        assert_eq!(p.ran(), Vec::<String>::new(), "{name}");
    }
}

/// The hour of a shipped pipeline's day, set before it is compiled and while it runs, moves the sun
/// alike, and at noon again the picture is the first.
#[test]
fn the_hour_of_a_shipped_pipelines_day_is_set_before_and_while_it_runs() {
    let lib = mr_parts::library();
    for name in ["spine", "spine-lit-medium"] {
        let mut running = compiled(&unasked(name), &lib).unwrap();
        let noon = picture(&mut running);
        for hour in [8.0, 17.5] {
            let want = picture(&mut compiled(&unasked(&format!("{name} day.hour={hour}")), &lib).unwrap());
            assert!(want != noon, "{name}: hour {hour} changes nothing seen");
            running.set_knob("day", "hour", hour).unwrap();
            assert!(picture(&mut running) == want, "{name}: hour {hour} set while it runs");
        }
        running.set_knob("day", "hour", 12.0).unwrap();
        assert!(picture(&mut running) == noon, "{name}: noon again");
    }
}

/// What a world inside uses its node says, by its knobs: a view saying nothing of it asks for it, so
/// a pipeline that cannot is refused by the feature's name, and one saying it does without is not.
#[test]
fn a_view_asks_for_what_a_world_inside_uses() {
    let lib = mr_parts::library();
    let why = |name: &str| CompiledPipeline::compile(&unasked(name), &lib).err().map(|e| mr_core::compile::said(&e));
    assert_eq!(why("spine world=textured view.textures=0 view.fractional_coordinates=0"), None);
    let refused = why("spine world=textured").expect("no textures there");
    assert!(refused.contains("textures"), "{refused}");
    // Whoever feeds what is fed from outside asks the same, says what it uses, and how to go without.
    let nothing = Feeder::new(&[]).unwrap();
    let asked = nothing.asked(&unasked("spine-lit-medium"), &lib);
    assert!(asked.used("lighting") && asked.said().iter().any(|l| l.contains("lighting")), "{:?}", asked.said());
    assert!(picture(&mut compiled(&asked.pipeline, &lib).unwrap()) == picture(&mut compiled(&unasked("spine-lit-medium"), &lib).unwrap()));
    let lacking = nothing.asked(&unasked("spine world=textured"), &lib);
    let why = CompiledPipeline::compile(&lacking.pipeline, &lib).map(|_| ()).expect_err("no textures there");
    assert!(lacking.without(&why).is_some_and(|w| w.contains("view.textures=0")), "{why:?}");
    // Of a sun of some size its extent is asked for; of one that is a point it is not.
    let shown = |name: &str| picture(&mut compiled(&unasked(name), &lib).unwrap());
    let [unsaid, said, without] = ["", " view.extent=1", " view.extent=0"].map(|v| shown(&format!("spine world.sun_size=0.3 day.hour=9{v}")));
    assert!(unsaid == said, "its extent is asked for");
    assert!(unsaid != without, "a sun of a size is seen to be one");
}

/// The file `cells` as the way `runs` writes them: a run of 16 bytes per cell of `cells`, words of
/// three coordinates and a material.
pub(crate) fn file(cells: &[u32]) -> Vec<u8> {
    let runs = cells.as_chunks::<4>().0.iter().flat_map(|&[x, y, z, material]| [x, y, z, material | 1 << 16]);
    runs.flat_map(u32::to_le_bytes).collect()
}

/// The cells of the small forest.
pub(crate) fn cells() -> Vec<u32> {
    let (_, world) = mr_parts::worlds().into_iter().find(|w| w.0 == OUTSIDE).unwrap();
    let mut values = world.defaults();
    for (name, value) in SMALL {
        values[world.settings.iter().position(|s| s.name == name).unwrap()] = value;
    }
    (world.feed)("volume").unwrap()(&values)()
}

/// A library lending `bytes` as the file of the node instance `kept`.
fn lending(bytes: Vec<u8>) -> Library {
    let mut lib = mr_parts::library();
    lib.lend(Host::new(move |name| if name == "kept.cells" { Some(Arc::new(bytes.clone())) } else { None }));
    lib
}

/// The pipeline `plain`, its world's cells of the file of node instance `kept`, its look made.
pub(crate) fn kept(lib: &Library) -> BuiltPipeline {
    let mut g = holding(handed(pipeline("plain")), lib);
    g.instances.push(instance_of("kept", "kept_cells"));
    g.edges.iter_mut().filter(|e| e.from == end("world.cells")).for_each(|e| e.from = end("kept.cells"));
    g
}

/// The cells from a file the host lends, the look from the world: the picture of the world. Nobody
/// lending it, the pipeline is refused by the file's name; one holding something else fails it so.
#[test]
fn a_world_kept_in_a_file_is_read_through_the_host() {
    let lib = mr_parts::library();
    let want = picture(&mut compiled(&holding(handed(pipeline("plain")), &lib), &lib).unwrap());
    let kept = kept(&lib);
    let all = file(&cells());
    assert!(picture(&mut compiled(&kept, &lending(all.clone())).unwrap()) == want);

    let refused: Vec<Invalid> = CompiledPipeline::compile(&kept, &lib).map(|_| ()).expect_err("no file");
    assert!(refused.iter().any(|e| e.why == Why::MissingInput && e.to_string().contains("`kept.cells`")), "{refused:?}");

    let twice = file(&[0, 0, 0, 1, 0, 0, 0, 1]);
    for (bytes, why) in [(all[1..].to_vec(), "no whole runs"), (twice, "set twice")] {
        let mut p = compiled(&kept, &lending(bytes)).unwrap();
        mr_parts::set_size(&mut p, SIZE).unwrap();
        let failed = p.settled_values().map(|_| ()).expect_err("a file of something else").to_string();
        assert!(failed.contains("kept.cells") && failed.contains(why), "{failed}");
    }
}
