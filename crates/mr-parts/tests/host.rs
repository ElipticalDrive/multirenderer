//! A renderer's source built through its host and run in a worker process (`mr_parts::host`):
//! the pipeline the worker reports is the one the same source builds in this process, each
//! place the same; a source that does not compile is a diagnostic on its line. A node a
//! source defines (`sources/own.rs`) runs among the library's, built through its host and in
//! this process alike, giving what its code computes, and meets the library's checks there
//! (the host's check request) and here; a wrong one fails them, and one no reference judges
//! declaring a feature never on. A pipeline holding a source of the pipeline's own
//! (`sources/own_sky.rs`) gives in a worker of the pipeline's host what it gives here. The hosts
//! are built once and
//! kept (under `target/hosts/`): a run after the first builds nothing.
use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
use std::path::{Path, PathBuf};
use std::time::Instant;

use mr_core::pipeline::BuildsIn as _;
use mr_core::{
    Node, BuiltPipeline, Isolated, Options, CompiledPipeline,
    scoring::Sampling,
    compile::Output,
    source::Places,
    pipeline::{Build, Settings, Pipeline},
};
use mr_testing::{outputs_at, settled_at, sized};

#[path = "sources/small.rs"]
mod small;
#[path = "sources/own_sky.rs"]
mod own_sky;
#[path = "sources/own_conversion.rs"]
mod own_conversion;
#[path = "sources/own_painting.rs"]
mod own_painting;
#[path = "sources/own_taking.rs"]
mod own_taking;

use own_sky::own;

const SIZE: [u32; 2] = [64, 48];

fn source(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sources").join(name)
}

/// Where each object of `g` was made, and each call that changed it: line and column, and
/// whether in the file `file`.
fn places(g: &BuiltPipeline, file: &str) -> Vec<(bool, u32, u32)> {
    let mut all: Vec<&Places> = g.topology.units.iter().map(|u| &u.places).collect();
    all.extend(g.inputs.iter().map(|i| &i.places).chain(g.instances.iter().map(|n| &n.places)));
    all.extend(g.groups.iter().map(|x| &x.places).chain(g.edges.iter().map(|e| &e.places)));
    all.push(&g.places);
    let made = all.iter().filter_map(|p| p.made);
    let said = g.outputs.iter().filter_map(|(name, _)| g.places.said(mr_core::source::Call::Output, name));
    made.chain(said).map(|p| (Path::new(p.file).ends_with(file), p.line, p.column)).collect()
}

#[test]
fn a_source_run_by_its_host_reports_the_pipeline_it_builds_here() {
    let reported = mr_parts::host::pipeline(&source("small.rs")).unwrap_or_else(|e| panic!("{e}"));
    let s = Pipeline::default();
    small::Renderer.build(&s);
    let here = s.built_in(&mr_parts::library()).unwrap();
    assert_eq!(reported, here);
    let (there, here) = (places(&reported, "sources/small.rs"), places(&here, "sources/small.rs"));
    assert_eq!(there, here);
    assert_eq!(here.len(), reported.inputs.len() + reported.instances.len() + reported.edges.len() + 1);
    assert!(here.iter().all(|p| p.0), "{here:?}");
}

/// While a host runs, the libraries the next build writes are free to be written: it holds copies.
#[test]
fn a_running_host_holds_no_library_a_build_writes() {
    if cfg!(not(windows)) {
        return eprintln!("SKIPPED: a file in use may be replaced here, and a host runs from the files built");
    }
    let host = mr_parts::host::build(&source("small.rs")).unwrap_or_else(|d| panic!("{d:?}"));
    let worker = mr_parts::host::start(&host, &Options::default());
    worker.pipeline().wait().unwrap().unwrap();
    let copies = host.program.parent().unwrap();
    let built = copies.ancestors().nth(2).unwrap();
    for name in ["mr_core", "mr_parts"].map(|n| format!("{DLL_PREFIX}{n}{DLL_SUFFIX}")) {
        let open = |dir: &Path| std::fs::File::options().write(true).open(dir.join(&name));
        assert!(open(copies).is_err(), "{name} is not run from {}", copies.display());
        open(built).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

/// The sources of a directory built in one build: one pipeline, serving for each host its own
/// renderer, what that defines of its own with it and nothing of the others.
#[test]
fn the_sources_of_a_directory_share_one_pipeline_each_served_as_alone() {
    let dir = mr_testing::Scratch::new("sources-together");
    for name in ["own.rs", "small.rs"] {
        std::fs::copy(source(name), dir.join(name)).unwrap();
    }
    let hosts = mr_parts::host::build_all(&dir).unwrap_or_else(|d| panic!("{d:?}"));
    assert_eq!(hosts.iter().map(|h| h.renderer()).collect::<Vec<_>>(), ["own", "small"]);
    assert_eq!(hosts[0].program, hosts[1].program);
    for (host, name) in hosts.iter().zip(["own.rs", "small.rs"]) {
        let worker = mr_parts::host::start(host, &Options::default());
        let together = worker.pipeline().wait().unwrap().unwrap();
        let alone = mr_parts::host::reported(&source(name)).unwrap();
        assert_eq!(together.pipeline, alone.pipeline, "{name}");
        let own = |r: &mr_core::worker::Reported| r.own.len();
        assert_eq!((own(&together), own(&together) > 0), (own(&alone), name == "own.rs"), "{name}");
    }
}

#[test]
fn a_source_that_does_not_compile_is_a_diagnostic_on_its_line() {
    let wrong = source("wrong.rs");
    let said = mr_parts::host::build(&wrong).expect_err("it does not compile");
    let on = |d: &&mr_parts::host::Diagnostic| d.error && d.file.as_deref().is_some_and(|f| f.ends_with("sources/wrong.rs"));
    let d = said.iter().find(on).unwrap_or_else(|| panic!("{said:?}"));
    assert_eq!((d.line, d.column), (12, 26), "{d}");
    assert!(d.message.contains("mismatched types"), "{d}");
}

/// Of nodes placed as Rust values, a wrong input, a value of another type and a wrong output are
/// each refused by the compiler on its line, by name, and nothing else is.
#[test]
fn a_node_type_s_wrong_name_or_type_is_a_diagnostic_on_its_line() {
    let said = mr_parts::host::build(&source("wrong_typed.rs")).unwrap_err();
    let mut errors: Vec<(usize, &str)> = said.iter().filter(|d| d.error && d.line > 0).map(|d| (d.line, d.message.as_str())).collect();
    errors.sort();
    let text = std::fs::read_to_string(source("wrong_typed.rs")).unwrap();
    let line = |what: &str| text.lines().position(|l| l.contains(what)).unwrap() + 1;
    let want = [
        (line("camra"), "no method named `camra` found for struct `mr_parts::placed::query_hits::QueryHits<'s>` in the current scope"),
        (line("sky"), "an input taking `Lights` is given `View`"),
        (line("prim.hit)"), "no field `hit` on type `mr_parts::placed::query_hits::QueryHits<'_>`"),
    ];
    assert_eq!(errors, want, "{said:?}");
}

/// What `pipeline` gives in `worker` once its world is in it: made inside, it arrives some runs
/// after the first, and the worker says when all is in.
fn settled_in(worker: &mr_core::Worker, pipeline: &BuiltPipeline) -> Vec<Output> {
    let mut shot = worker.shoot_with(vec![], sized(pipeline, SIZE), true).wait().unwrap();
    let began = Instant::now();
    while !worker.status().wait().unwrap().holds_all {
        assert!(began.elapsed() < CompiledPipeline::MOST, "no run was made of everything given");
        shot = worker.shoot(vec![], true).wait().unwrap();
    }
    shot.outputs.unwrap()
}

/// The words of output `name` of `outputs`.
fn words<'a>(outputs: &'a [Output], name: &str) -> &'a [u32] {
    &outputs.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no output `{name}`")).words
}

/// `toned` is `image` taken along the curve of the source's own code, and differs from it.
fn toned_by_its_code(outputs: &[Output]) {
    let (image, toned) = (words(outputs, "image"), words(outputs, "toned"));
    let want: Vec<u32> = image.iter().map(|w| own::curved(f32::from_bits(*w), own::WHITE).to_bits()).collect();
    assert_eq!(toned, want);
    assert_ne!(toned, image, "nothing toned");
}

#[test]
fn a_node_of_the_pipeline_runs_among_the_library_s_here_and_through_its_host() {
    let here = mr_parts::assembled(|s| own::Renderer.build(s)).unwrap();
    assert_eq!(here.own, ["own_curve"]);
    let mut compiled = CompiledPipeline::compile_with(&here.pipeline, &here.library, Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let outputs = settled_at(&mut compiled, SIZE).unwrap();
    toned_by_its_code(&outputs);

    let host = mr_parts::host::build(&source("own.rs")).unwrap_or_else(|d| panic!("{d:?}"));
    assert!(host.sources.iter().any(|f| f.ends_with("sources/own.rs")), "{:?}", host.sources);
    // None the build makes itself (what its build script writes beside the pipeline), which a
    // build changes: a watch on them would build again what it just built.
    let made = host.program.ancestors().find(|d| d.file_name().is_some_and(|n| n == "hosts")).unwrap();
    assert!(!host.sources.iter().any(|f| f.starts_with(made)), "{:?}", host.sources);
    let worker = mr_parts::host::start(&host, &Options::default());
    let reported = worker.pipeline().wait().unwrap().unwrap();
    let own: Vec<&str> = reported.own.iter().map(|d| d.name).collect();
    assert_eq!((&reported.pipeline, own), (&here.pipeline, vec!["own_curve"]));
    // Declared as it is here: another process holds its ports, knobs, metadata and reference.
    let held = mr_parts::host::library(&reported).node("own_curve").unwrap();
    let mine = own::node();
    let ports = |c: &Node| c.inputs.iter().chain(&c.outputs).map(|p| (p.name, p.ty)).collect::<Vec<_>>();
    assert_eq!((ports(&held), held.knobs, held.meta, held.tested), (ports(&mine), mine.knobs, mine.meta, mine.tested));
    let there = settled_in(&worker, &here.pipeline);
    toned_by_its_code(&there);
    assert_eq!(words(&there, "toned"), words(&outputs, "toned"));
}

/// A host's pipeline's code given settings builds its pipeline with them, as a pipeline's code here
/// does.
#[test]
fn settings_given_a_host_s_worker_set_the_pipeline_it_serves() {
    let settings = Settings::parse(["shade=material_shade", "view.w=64"]).unwrap();
    let mut here = mr_parts::assembled(|s| small::Renderer.build(s)).unwrap();
    mr_parts::set(&mut here, &settings).unwrap();
    let host = mr_parts::host::build(&source("small.rs")).unwrap_or_else(|d| panic!("{d:?}"));
    let worker = mr_parts::host::start_with(&host, &Options::default(), &settings);
    let reported = worker.pipeline().wait().unwrap().unwrap();
    assert_eq!(reported.pipeline, here.pipeline);
    assert!(reported.pipeline.instances.iter().any(|n| n.id == "shade" && n.node == "material_shade"));
    let shot = worker.shoot_with(vec![], sized(&here.pipeline, SIZE), true).wait().unwrap();
    assert!(shot.outputs.is_ok(), "{:?}", shot.outputs.err());
}

#[test]
fn a_node_of_the_pipeline_meets_the_library_s_checks_there_and_here() {
    let lines = |c: &mr_testing::hosted::Checked| c.lines.join("\n");
    let there = mr_testing::hosted::check(&source("own.rs")).unwrap_or_else(|d| panic!("{d:?}"));
    assert!(there.failures.is_empty(), "{:?}", there.failures);
    let here = mr_parts::assembled(|s| own::Renderer.build(s)).unwrap();
    let judges = mr_core::scoring::references_of(&here.library, &own::node());
    let compared = |l: &String| judges.iter().any(|r| l.starts_with(&format!("own_curve vs {r} ")));
    assert!(!judges.is_empty() && there.lines.iter().any(compared), "{}", lines(&there));
    let checked = mr_testing::hosted::checks(&here, &Sampling::default());
    assert_eq!(checked, there);

    // A wrong one, its declaration the same, fails its check against the reference: it brings
    // a colour brighter by 1 than its knob says to 1.
    let wrong = || Node { new: mr_core::instance_maker(|k| own::instance(k.get("white") + 1.0)), ..own::node() };
    let s = Pipeline::default();
    own::Renderer.build(&s);
    s.own_instance("own_wrong", wrong);
    let wrong = s.assembled(mr_parts::library()).unwrap();
    let checked = mr_testing::hosted::checks(&wrong, &Sampling::default());
    assert!(checked.failures.iter().any(|f| f.contains("own_wrong")), "{checked:?}");
    assert!(checked.failures.iter().all(|f| !f.contains("own_curve")), "{checked:?}");
}

/// Nodes of a pipeline's own laid out beside its source as the library's are, in their node type's
/// directory with their facts in JSON, are found by its host's build, and one is checked against the
/// reference its JSON alone names; a JSON naming none is refused by the build, in the same words as
/// the library's, those the library has of that type named.
#[test]
fn a_pipeline_s_nodes_laid_out_in_their_type_s_directory_are_found_by_its_host() {
    let checked = mr_testing::hosted::check(&source("laid_out.rs")).unwrap_or_else(|d| panic!("{d:?}"));
    assert!(checked.failures.is_empty(), "{:?}", checked.failures);
    assert!(checked.lines.iter().any(|l| l.starts_with("halved vs halved_reference ")), "{:?}", checked.lines);
    let own = mr_parts::host::derived(&source("laid_out.rs"));
    assert!(own.runs.iter().any(|r| r == "nodes/tone"), "{own:?}");

    let dir = mr_testing::Scratch::new("laid-out-wrong");
    let ty = dir.join("laid_out/nodes/tone");
    std::fs::create_dir_all(&ty).unwrap();
    std::fs::copy(source("laid_out.rs"), dir.join("laid_out.rs")).unwrap();
    std::fs::copy(source("laid_out/nodes/tone/halved.rs"), ty.join("halved.rs")).unwrap();
    std::fs::copy(source("laid_out/nodes/tone/halved.json"), ty.join("halved.json")).unwrap();
    let said = mr_parts::host::build(&dir.join("laid_out.rs")).expect_err("its reference is not there");
    let want = "nodes/tone/halved.json: \"reference\": \"references/halved_reference\" points at nothing; this type's references: references/";
    assert!(said.iter().any(|d| d.message.contains(want)), "{said:?}");
}

/// A node of the pipeline no reference judges (a copy of the library's first such that is no
/// probe: a second probe of one edge type is refused as that, before its features are asked),
/// declaring a feature no input of it reads from a type stating it, fails its checks as never
/// on: its path would never run.
#[test]
fn a_node_of_the_pipeline_no_reference_judges_is_held_to_its_features() {
    const GLOW: mr_core::Feature = mr_core::Feature { name: "glow", doc: "a feature nothing reads", concerns: &[] };
    let lib = mr_parts::library();
    let unjudged = |c: &Node| !c.outputs.is_empty() && c.probes.is_none() && !mr_core::scoring::has_reference(&lib, c);
    let (_, make) = lib.nodes().iter().find(|(_, m)| unjudged(&m())).expect("a node no reference judges").clone();
    let glowing = move || {
        let c = make();
        let outputs = c.outputs.iter().map(|p| mr_core::Port { only_with: vec![GLOW], ..p.clone() }).collect();
        Node { outputs, ..c }
    };
    let s = Pipeline::default();
    own::Renderer.build(&s);
    s.own_instance("own_glow", glowing);
    let a = s.assembled(mr_parts::library()).unwrap();
    let checked = mr_testing::hosted::checks(&a, &Sampling::default());
    let said = |f: &String| f.contains("own_glow") && f.contains("`glow`") && f.contains("never on");
    assert!(checked.failures.iter().any(said), "{checked:?}");
}

#[test]
fn a_node_of_the_pipeline_is_defined_once_under_a_name_the_library_lacks() {
    let s = Pipeline::default();
    s.own_instance("own_curve", own::node);
    s.own_instance("own_curve", own::node);
    let twice = s.assembled(mr_parts::library()).err().unwrap();
    assert!(twice.contains("defined twice"), "{twice}");
    let s = Pipeline::default();
    s.own_instance(mr_parts::library().nodes()[0].0, own::node);
    let taken = s.assembled(mr_parts::library()).err().unwrap();
    assert!(taken.contains("one of the library's"), "{taken}");
}

/// A pipeline holding a source and a technique of the pipeline's own gives in a worker of the
/// pipeline's host, where their code is built, every word it gives in this process.
#[test]
fn a_pipeline_with_a_source_of_the_pipeline_s_own_runs_in_its_host_as_here() {
    let host = mr_parts::host::build(&source("own_sky.rs")).unwrap_or_else(|d| panic!("{d:?}"));
    let worker = mr_parts::host::start(&host, &Options::default());
    let reported = worker.pipeline().wait().unwrap().unwrap();
    let here = mr_parts::assembled(|s| own_sky::Renderer.build(s)).unwrap();
    assert_eq!(here.pipeline, reported.pipeline);
    let there = settled_in(&worker, &here.pipeline);
    let mut compiled = CompiledPipeline::compile_with(&here.pipeline, &here.library, Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let ours = settled_at(&mut compiled, SIZE).unwrap();
    for name in ["image", "toned"] {
        assert_eq!(words(&there, name), words(&ours, name), "{name}");
    }
    toned_by_its_code(&there);
}

/// Two values of one conversion the pipeline defines are two nodes of one node type, each
/// giving what its own value computes, here and in the pipeline's host, whose checks take them as
/// unchecked.
#[test]
fn a_conversion_placed_twice_gives_what_each_value_computes_here_and_in_its_host() {
    let here = mr_parts::assembled(|s| own_conversion::Renderer.build(s)).unwrap();
    assert_eq!(here.own, ["brighten", "brighten2"]);
    assert_eq!(here.library.types().len(), mr_parts::library().types().len() + 1);
    assert_eq!(mr_core::scoring::unchecked(&here.library), here.own);
    let mut compiled = CompiledPipeline::compile_with(&here.pipeline, &here.library, Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let ours = settled_at(&mut compiled, SIZE).unwrap();
    let host = mr_parts::host::build(&source("own_conversion.rs")).unwrap_or_else(|d| panic!("{d:?}"));
    let worker = mr_parts::host::start(&host, &Options::default());
    let reported = worker.pipeline().wait().unwrap().unwrap();
    assert_eq!(reported.pipeline, here.pipeline);
    let types: Vec<_> = reported.own.iter().map(|d| (d.name, d.node_type)).collect();
    assert_eq!(types, [("brighten", Some("Brightened")), ("brighten2", Some("Brightened"))]);
    let there = settled_in(&worker, &here.pipeline);
    let image: Vec<f32> = words(&ours, "image").iter().map(|w| f32::from_bits(*w)).collect();
    let [w, h] = SIZE.map(|n| n as usize);
    for (name, by) in [("dim", 0.5), ("bright", 2.0)] {
        let factor = |k: usize| by + (1.0 - by) * ((k / 3 / w) as f32 / h as f32);
        // Saturated at full white, as every value written to an output of colours is.
        let want: Vec<u32> = image.iter().enumerate().map(|(k, c)| (c * factor(k)).min(1.0).to_bits()).collect();
        assert!(words(&ours, name) == want, "{name} here");
        assert!(words(&there, name) == want, "{name} in its host");
    }
    assert_ne!(words(&ours, "dim"), words(&ours, "bright"));
    let checked = mr_testing::hosted::check(&source("own_conversion.rs")).unwrap_or_else(|d| panic!("{d:?}"));
    assert_eq!((checked.failures.len(), &checked), (0, &mr_testing::hosted::checks(&here, &Sampling::default())));
}

/// A conversion's ports are its type's: two handed each other's value do not compile, each said
/// on its line.
#[test]
fn a_conversion_s_ports_swapped_do_not_compile() {
    let text = std::fs::read_to_string(source("own_conversion.rs")).unwrap();
    let (right, swapped) = ("dim = s.add(Brighten { by: 0.5 }).colour(shade.colour).view(view)", "dim = s.add(Brighten { by: 0.5 }).colour(view).view(shade.colour)");
    assert!(text.contains(right));
    let file = mr_testing::Scratch::new("swapped-conversion").file("swapped_conversion.rs");
    std::fs::write(&file, text.replace(right, swapped)).unwrap();
    let said = mr_parts::host::build(&file).unwrap_err();
    let line = text.lines().position(|l| l.contains(right)).unwrap() + 1;
    let errors: Vec<(usize, &str)> = said.iter().filter(|d| d.error && d.line > 0).map(|d| (d.line, d.message.as_str())).collect();
    assert_eq!(errors.len(), 2, "{said:?}");
    assert!(errors.iter().all(|e| e.0 == line), "{errors:?}");
    assert!(errors.iter().any(|e| e.1.contains("an input taking `View` is given")), "{errors:?}");
}

/// A conversion takes a member of a whole as the library's nodes do, and a node of the
/// library reads what it gives at its own index.
#[test]
fn a_conversion_stands_between_the_library_s_nodes() {
    let a = mr_parts::assembled(|s| own_painting::Renderer.build(s)).unwrap();
    let mut compiled = CompiledPipeline::compile_with(&a.pipeline, &a.library, Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let outputs = settled_at(&mut compiled, SIZE).unwrap();
    assert!(words(&outputs, "painted").iter().all(|w| *w == 0.5f32.to_bits()));
    assert_eq!(words(&outputs, "shown").len(), words(&outputs, "painted").len());
    assert_ne!(words(&outputs, "shown"), words(&outputs, "painted"));
}

/// A port of a pipeline's own conversion states what its type does and nothing a node of the
/// library states of its own: it starts as no input the conversion has not, asks for no feature, and
/// a member of a whole is taken and given within the whole, as the library's nodes do.
#[test]
fn a_conversion_s_ports_state_their_types_alone() {
    let a = mr_parts::assembled(|s| own_taking::Renderer.build(s)).unwrap();
    assert_eq!(mr_core::meta::refused(&a.library), Vec::<String>::new());
    let c = a.library.node("take").unwrap();
    let asked: Vec<_> = c.inputs.iter().filter(|p| p.spare || !p.features().is_empty()).map(|p| p.name).collect();
    assert_eq!(asked, Vec::<&str>::new());
    let mut compiled = CompiledPipeline::compile_with(&a.pipeline, &a.library, Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(words(&outputs_at(&mut compiled, SIZE).unwrap(), "faces").is_empty());
}
