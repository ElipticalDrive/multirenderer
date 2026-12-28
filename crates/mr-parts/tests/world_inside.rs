//! A world made by a node inside a pipeline: the picture is that of the same world handed in from
//! outside, whatever its readers ask of it and whichever of its knobs is set while it runs; and one
//! whose cells come from a file the host lends, which without it is refused by the file's name.
use std::sync::Arc;

use mr_core::pipeline::BuiltPipeline;
use mr_core::strategy::STRATEGY;
use mr_core::{CompiledPipeline, Host, Invalid, Library, Why};
use mr_parts::feed::{Fed, Feeder};
use mr_testing::{end, input_instance, instance_mut, instance_of, pipeline, unopened};

const SIZE: [u32; 2] = [160, 100];
/// The world outside, and the node making it inside, with the settings both are given: a small one.
const OUTSIDE: &str = "forest";
const INSIDE: &str = "forest_world";
const SMALL: [(&str, f64); 3] = [("extent", 24.0), ("trees", 4.0), ("high", 12.0)];

/// `g`, its input node `world` replaced by a node instance making the world, by the part each reader
/// reads; an edge for a part this world has not is left out, its reader refused if it needs one.
fn holding(mut g: BuiltPipeline, lib: &Library) -> BuiltPipeline {
    let part = |to: &mr_core::pipeline::End| {
        let node = &g.instances.iter().find(|n| n.id == to.instance).expect("a reader").node;
        let reads = lib.node(node).expect("listed").inputs.into_iter().find(|p| p.name == to.port).expect("its input").reads;
        let parts = [("volume", "cells"), ("materials.colours", "colours"), ("lighting.sky", "sky"), ("lighting.lights", "lights")];
        parts.into_iter().find(|p| p.0 == reads[0].0).map(|p| p.1)
    };
    g.edges.retain_mut(|e| {
        let from = if e.from == end("world") { part(&e.to) } else { return true };
        from.is_some_and(|from| {
            e.from = end(&format!("world.{from}"));
            true
        })
    });
    g.inputs.retain(|i| i.name != "world");
    g.instances.push(instance_of("world", INSIDE));
    small(g)
}

/// `g`, the world inside it given the settings of [`SMALL`].
fn small(mut g: BuiltPipeline) -> BuiltPipeline {
    instance_mut(&mut g, "world").knobs = SMALL.map(|(k, v)| (k.to_string(), v)).to_vec();
    g
}

/// `g`, the world it holds, if any, handed in from outside instead.
pub(crate) fn handed(mut g: BuiltPipeline) -> BuiltPipeline {
    if !g.instances.iter().any(|n| n.id == "world") {
        return g;
    }
    g.instances.retain(|n| n.id != "world");
    g.edges.iter_mut().filter(|e| e.from.instance == "world").for_each(|e| e.from = end("world"));
    g.inputs.push(input_instance("world", "world", &[]));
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

/// The shipped pipeline that holds its world, and the spine on the host given one, against each with
/// the same world from outside.
#[test]
fn a_world_inside_gives_the_picture_of_the_same_world_handed_in() {
    let lib = mr_parts::library();
    let (shipped, spine) = (small(pipeline("cells-hardware")), pipeline("spine view.media=0"));
    for (inside, from_outside) in [(shipped.clone(), handed(shipped)), (holding(spine.clone(), &lib), spine)] {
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
    let g = holding(pipeline("plain"), &lib);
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
    let g = holding(pipeline("plain"), &lib);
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

/// The hour of a world inside moves its sun: at noon the picture is that of the world handed in,
/// whose day is noon where nothing is said, and set while it runs that of one compiled at it.
#[test]
fn the_hour_of_a_world_inside_moves_its_sun() {
    let lib = mr_parts::library();
    let given = pipeline("spine-lit-medium view.lighting=1 view.media=0");
    let mut g = holding(given.clone(), &lib);
    let mut running = compiled(&g, &lib).unwrap();
    let noon = picture(&mut running);
    assert!(noon == settled(&mut fed(&given, &lib).unwrap()));
    running.set_knob("world", "hour", 8.0).unwrap();
    instance_mut(&mut g, "world").knobs.push(("hour".into(), 8.0));
    let morning = picture(&mut compiled(&g, &lib).unwrap());
    assert!(morning != noon, "the hour changes nothing seen");
    assert!(picture(&mut running) == morning);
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
    let mut g = holding(pipeline("plain"), lib);
    g.instances.push(instance_of("kept", "kept_cells"));
    g.edges.iter_mut().filter(|e| e.from == end("world.cells")).for_each(|e| e.from = end("kept.cells"));
    g
}

/// The cells from a file the host lends, the look from the world: the picture of the world. Nobody
/// lending it, the pipeline is refused by the file's name; one holding something else fails it so.
#[test]
fn a_world_kept_in_a_file_is_read_through_the_host() {
    let lib = mr_parts::library();
    let want = picture(&mut compiled(&holding(pipeline("plain"), &lib), &lib).unwrap());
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
