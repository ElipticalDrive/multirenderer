//! A renderer written as a Rust program (`mr_core::pipeline`): every shipped one builds, runs
//! breaking no rule (its picture is given no score), and is as the converter writes the pipeline
//! it builds, so what the converter writes builds an equal pipeline; so for a pipeline of made-up
//! names holding everything a pipeline's code can state; and what the builder names, takes and
//! refuses of its own. Named settings given a pipeline (a node instance's node and unit, a knob, an
//! input's field) are applied to what it built: the spine placed on the GPU by them is the
//! pipeline's code placing it there, picture and pipeline; what names nothing there is refused by
//! name, with what there is.
use mr_core::pipeline::{AppliesTo as _, BuildsIn as _};
use mr_core::{
    Node, BuiltPipeline, KnobDecl, Options, Topology, UnitSpec,
    pipeline::{EdgeSpec, Gate, NodeInstance, InstanceSpec, Settings, Pipeline, Timing, by_name, written},
    source::{Call, Place, Places},
};
use mr_testing::{end, gated, input_instance, link, instance_of};

#[path = "pipelines/every-statement.rs"]
mod every_statement;

/// Node types there are not, for a pipeline holding every statement.
mod made_up {
    use mr_core::pipeline::{Part, Typed};

    mod eye {
        mr_core::own_node_type! {
            SomeCamera: "A camera there is not.";
            takes {}
            roles { pose: u8 }
            gives {}
            roles { camera: u16, rays: u32, chunks: u64 }
            fields: &[],
        }
    }

    mod walk {
        mr_core::own_node_type! {
            SomeWalk: "A walk there is not.";
            takes {}
            roles { pose: u8, camera: u16, rays: u32, last: i64, kept: i64, changes: u64, lights: i8, lit: i16, a: i32 }
            gives {}
            roles { out: i32, next: i64 }
            fields: &[],
        }
    }

    /// The one node of its type.
    pub struct Camera;

    /// Walks.
    pub enum Walk {
        SomeWalk,
    }

    impl Part for Camera {
        type Is<'s> = eye::SomeCamera<'s>;
        fn name(&self) -> &'static str {
            "some_camera"
        }
    }

    impl Part for Walk {
        type Is<'s> = walk::SomeWalk<'s>;
        fn name(&self) -> &'static str {
            "some_walk"
        }
    }

    /// The node of that name as the value a pipeline places.
    pub fn typed(name: &str) -> Option<Typed> {
        let (value, ty) = match name {
            "some_camera" => ("Camera", eye::node_type()),
            "some_walk" => ("Walk::SomeWalk", walk::node_type()),
            _ => return None,
        };
        Some(Typed { module: "super::made_up", value: value.into(), inputs: ty.input_names(), outputs: ty.output_names() })
    }
}

/// Every shipped pipeline compiles and runs, the world it is fed changing every run: no run
/// fails and no output is missing. What its picture is worth is nobody's to say here.
#[test]
fn every_shipped_pipeline_runs() {
    let ran = mr_testing::run_changing(&mr_testing::shipped());
    let failed: Vec<&String> = ran.iter().filter_map(|r| r.as_ref().err()).collect();
    assert!(failed.is_empty(), "{failed:#?}");
    assert!(ran.iter().filter(|r| matches!(r, Ok(true))).count() >= 2, "hardly one ran");
}

/// The pipeline a pipeline's code builds.
fn built(pipeline: fn(&Pipeline)) -> BuiltPipeline {
    let s = Pipeline::default();
    pipeline(&s);
    s.built_in(&mr_parts::library()).unwrap()
}

#[test]
fn the_code_of_every_shipped_pipeline_builds_and_is_what_the_converter_writes_of_it() {
    let pipelines = mr_parts::pipelines();
    assert!(!pipelines.is_empty());
    let mut wrong = vec![];
    for p in &pipelines {
        assert_eq!(p.built().unwrap(), built(p.pipeline), "{}", p.name);
        if p.description().is_empty() {
            wrong.push(format!("pipelines/{}.rs: no head comment saying what it is", p.name));
        }
        if p.rewritten().unwrap() != p.text {
            wrong.push(format!("pipelines/{0}.rs: not as the converter writes it: run `multirenderer pipeline {0} crates/mr-parts/pipelines`", p.name));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// One pipeline's code stands for one pipeline: no two shipped ones build the same node instances,
/// by name and node type, joined by the same edges with the same marks, whatever nodes run them,
/// where, and at what knobs and fields.
#[test]
fn no_two_shipped_pipelines_are_one() {
    let same = mr_testing::same_pipelines(&mr_testing::shipped());
    assert!(same.is_empty(), "one pipeline, two pipelines: {same:?}");
}

/// A pipeline's code stating everything one can is written again, word for word, from the pipeline
/// it builds: nothing it states is lost on the way.
#[test]
fn everything_a_pipeline_states_is_written_again() {
    let p = mr_parts::Written { name: "every-statement", text: include_str!("pipelines/every-statement.rs"), pipeline: mr_core::pipeline::build::<every_statement::Renderer> };
    assert_eq!(written(&p.built().unwrap(), &p.description(), made_up::typed).unwrap(), p.text);
}

mr_core::parts! {
    /// Nodes there are not.
    MadeUp {
        A = "a", B = "b", Walk = "walk", Store = "store", SomeCamera = "some_camera",
        SomeWalk = "some_walk", SomePart = "some_part",
    }
}

mr_core::roles! { in { eye, hits, r#in, more, pose, rays, view } out { eye, hits, more, near, out, rays } }

fn set(values: &[(&str, f64)]) -> Vec<(String, f64)> {
    values.iter().map(|(n, v)| (n.to_string(), *v)).collect()
}

/// The topology of the one unit `dev_dev1`.
fn on_both() -> Topology {
    Topology { units: vec![UnitSpec::on("dev_dev1", &["dev", "dev1"])], ..Topology::default() }
}

/// The example of the module's documentation.
#[test]
fn the_example_builds_what_it_says() {
    let s = Pipeline::default();
    let k = s.unit(&["dev", "dev1"]);
    let view = s.input("some category").named("view").field("x", 1);
    let cam = s.add(MadeUp::SomeCamera).named("cam").knob("tilt", 0.5);
    let walk = s.add(MadeUp::SomeWalk).within(k).api("some_api").on(&["dev1"]);
    cam.read(In::pose, view);
    walk.read(In::eye, cam.out(Out::eye)).late();
    walk.read(In::rays, cam.out(Out::rays)).asynchronous().knob("waiting", f64::INFINITY);
    walk.read(In::more, cam.out(Out::more)).observe("seen").gate(Gate::default().knob("latency", 20));
    s.output(walk.out(Out::hits)).named("shown");
    let (unit, api, on) = (Some("dev_dev1".into()), Some("some_api".into()), vec!["dev1".into()]);
    let gates = vec![gated(&[("latency", 20.0)])];
    let want = BuiltPipeline {
        topology: on_both(),
        inputs: vec![input_instance("view", "some category", &[("x", 1.0)])],
        instances: vec![
            InstanceSpec { knobs: set(&[("tilt", 0.5)]), ..instance_of("cam", "some_camera") },
            InstanceSpec { unit, api, on, ..instance_of("some_walk", "some_walk") },
        ],
        edges: vec![
            link("view", "cam.pose"),
            EdgeSpec { timing: Timing::Late, ..link("cam.eye", "some_walk.eye") },
            EdgeSpec { timing: Timing::Asynchronous { knobs: set(&[("waiting", f64::INFINITY)]) }, ..link("cam.rays", "some_walk.rays") },
            EdgeSpec { observe: Some("seen".into()), gates, ..link("cam.more", "some_walk.more") },
        ],
        outputs: vec![("shown".into(), end("some_walk.hits"))],
        ..BuiltPipeline::default()
    };
    assert_eq!(s.built().unwrap(), want);
}

/// The names given stand; an object given none is named after what it is, numbered from 2 where
/// that is taken, by a name given anywhere or by an object created before.
#[test]
fn an_object_given_no_name_is_named_after_what_it_is() {
    let s = Pipeline::default();
    let k = s.unit(&["dev", "dev1"]);
    let view = s.input("some category");
    let a = s.add(MadeUp::Walk).within(k);
    let b = s.add(MadeUp::Walk);
    s.add(MadeUp::Store).named("walk2");
    a.read(In::view, view);
    b.read(In::hits, a.out(Out::hits)).observe("hits");
    s.output(b.out(Out::hits));
    s.output(view);
    let want = BuiltPipeline {
        topology: on_both(),
        inputs: vec![input_instance("some_category", "some category", &[])],
        instances: vec![InstanceSpec { unit: Some("dev_dev1".into()), ..instance_of("walk", "walk") }, instance_of("walk3", "walk"), instance_of("walk2", "store")],
        edges: vec![link("some_category", "walk.view"), EdgeSpec { observe: Some("hits".into()), ..link("walk.hits", "walk3.hits") }],
        outputs: vec![("hits2".into(), end("walk3.hits")), ("some_category".into(), end("some_category"))],
        ..BuiltPipeline::default()
    };
    assert_eq!(s.built().unwrap(), want);
}

/// A knob's value is also a mode's name, as the library declares it.
#[test]
fn a_knob_takes_the_name_of_a_mode() {
    let lib = mr_parts::library();
    let modes = |name: &'static str| {
        let knobs = lib.node(name).map_or(vec![], |c| c.knobs);
        knobs.into_iter().find_map(move |k| Some((name, k.name, *k.modes.first()?)))
    };
    let (node, knob, mode) = lib
        .nodes()
        .iter()
        .find_map(|(name, _)| modes(name))
        .expect("a knob with modes");
    let s = Pipeline::default();
    s.add(lib.listing(node).unwrap()).knob(knob, mode.name);
    assert_eq!(s.built_in(&lib).unwrap().instances[0].knobs, [(knob.to_string(), mode.value)]);
    // Without the library a name is no value.
    assert!(s.built().unwrap_err().contains(mode.name));
}

#[test]
fn what_no_pipeline_is_is_refused() {
    let refused = |build: &dyn Fn(&Pipeline), says: &str| {
        let s = Pipeline::default();
        build(&s);
        let e = s.built().unwrap_err();
        assert!(e.contains(says), "{e}");
    };
    refused(&|s| { s.add(MadeUp::A).named("x"); s.input("b").named("x"); }, "more than one input node, node instance or group named `x`");
    refused(&|s| { s.unit(&["a"]).named("x"); s.unit(&["b"]).named("x"); }, "more than one unit named `x`");
    refused(
        &|s| {
            let n = s.add(MadeUp::A);
            n.read(In::r#in, n.out(Out::out)).observe("x");
            s.output(n.out(Out::out)).named("x");
        },
        "more than one output or observed edge named `x`",
    );
    refused(&|s| { let n = s.add(MadeUp::A); n.read(In::r#in, n.out(Out::out)).late().iterated(); }, "edge a.out -> a.in: marked `late` and `iterated`");
    refused(&|s| { let n = s.add(MadeUp::A); n.read(In::r#in, n.out(Out::out)).asynchronous().knob("waiting", 2).late(); }, "marked `asynchronous` and `late`");
    refused(&|s| { let n = s.add(MadeUp::A); n.read(In::r#in, n.out(Out::out)).fuse().late(); }, "marked `fuse` and `late`");
    for name in ["two words", "a.b", "a=b", ""] {
        refused(&|s| { s.add(MadeUp::A).named(name); }, &format!("`{name}`: a name is one word without `.` or `=`"));
        refused(&|s| { s.unit(&["a"]).named(name); }, "a name is one word");
        refused(&|s| { s.output(s.add(MadeUp::A).out(Out::out)).named(name); }, "a name is one word");
        refused(&|s| { let n = s.add(MadeUp::A); n.read(In::r#in, n.out(Out::out)).observe(name); }, "a name is one word");
    }
    refused(&|s| { let n = s.add(MadeUp::A); n.read(In::r#in, n.out(Out::out)).gate(Gate::default().knob("latency", "soon")); }, "soon");
    let other = Pipeline::default();
    let theirs = other.add(MadeUp::A);
    let s = Pipeline::default();
    s.output(s.add(MadeUp::A).out(Out::out));
    theirs.read(In::r#in, s.add(MadeUp::B).out(Out::out));
    assert!(other.built().unwrap_err().contains("another pipeline"));
    // A pipeline no pipeline's code builds is written as none, and says why where it is said.
    let whole = || BuiltPipeline { instances: vec![instance_of("a", "b")], edges: vec![link("a.out", "a.in")], ..BuiltPipeline::default() };
    type Change = fn(&mut BuiltPipeline);
    let changes: [(Change, &str); 7] = [
        (|g| g.edges[0].from = end("c.d"), "no node instance is named `c`"),
        (|g| g.instances[0].unit = Some("k".into()), "no unit is named `k`"),
        (|g| g.instances.push(instance_of("a", "b")), "more than one input node, node instance or group named `a`"),
        (|g| g.instances[0].id = "two words".into(), "a name is one word"),
        (|g| (g.edges[0].observe, g.outputs) = (Some("x".into()), vec![("x".into(), end("a.out"))]), "more than one output or observed edge named `x`"),
        (|g| g.checked = true, "only the system sets"),
        (|g| g.without.push(("a".into(), vec!["lighting"])), "only the system sets"),
    ];
    assert!(by_name(&whole()).is_ok());
    for (change, says) in changes {
        let mut g = whole();
        change(&mut g);
        let e = by_name(&g).unwrap_err();
        assert!(e.contains(says), "{e}");
        assert!(g.to_string().contains(&e), "{g}");
    }
}

/// A function of a pipeline: what it creates has its own line.
fn made_inside<'s>(s: &'s Pipeline, line: &mut u32) -> NodeInstance<'s> {
    *line = line!() + 1;
    s.add(MadeUp::SomePart)
}

/// One that passes its caller's line through.
#[track_caller]
fn made_for_the_caller(s: &Pipeline) -> NodeInstance<'_> {
    s.add(MadeUp::SomePart)
}

/// Everything created or changed through the API says the line of the call that did it.
#[test]
fn what_a_pipeline_makes_knows_the_line_that_made_it() {
    let here = |at: Option<Place>| at.map(|p| (p.file, p.line));
    let at = |line: u32| Some((file!(), line));
    let s = Pipeline::default();
    let (k, unit) = (s.unit(&["dev"]), line!());
    let (view, input) = (s.input("some category"), line!());
    let (cam, instance) = (s.add(MadeUp::SomeCamera).named("cam").knob("tilt", 1), line!());
    let (walk, chained) = (
        s.add(MadeUp::SomeWalk)
            .named("walk")
            .knob("steps", 2),
        line!() - 3,
    );
    let (both, group) = (s.group("some members").named("both"), line!());
    let (edge, read) = (walk.read(In::eye, cam.out(Out::eye)), line!());
    let gated = line!() + 1;
    edge.gate(Gate::default().knob("latency", 20)).observe("seen");
    cam.read(In::pose, view);
    cam.knob("tilt", 3); let set = line!();
    both.member("near", cam.out(Out::near)); let member = line!();
    k.cores(2); let cores = line!();
    s.default_unit(k); let default = line!();
    let shown = s.output(walk.out(Out::hits)); let output = line!();
    shown.named("image"); let named = line!();
    let mut inside = 0;
    made_inside(&s, &mut inside).named("inside");
    made_for_the_caller(&s).named("passed"); let passed = line!();
    let g = s.built().unwrap();

    let instance_named = |id: &str| &g.instances.iter().find(|n| n.id == id).unwrap().places;
    assert_eq!(here(instance_named("cam").made), at(instance));
    assert_eq!(here(instance_named("cam").said(Call::Knob, "tilt")), at(set), "the call that set it last");
    assert_eq!(here(instance_named("cam").said(Call::Named, "")), at(instance));
    assert_eq!(instance_named("cam").said(Call::Knob, "roll"), None);
    assert_eq!(here(instance_named("walk").made), at(chained), "where the chain began");
    assert_eq!(here(instance_named("walk").said(Call::Knob, "steps")), at(chained + 2));
    assert_eq!(here(instance_named("inside").made), at(inside));
    assert_eq!(here(instance_named("passed").made), at(passed));
    assert_eq!(instance_named("passed").to_string(), format!("at {}:{passed}", file!()));
    let unit_of = &g.topology.units[0].places;
    assert_eq!((here(unit_of.made), here(unit_of.said(Call::Cores, ""))), (at(unit), at(cores)));
    assert_eq!(here(g.inputs[0].places.made), at(input));
    let group_of = &g.groups[0].places;
    assert_eq!((here(group_of.made), here(group_of.said(Call::Member, "near"))), (at(group), at(member)));
    let edge = &g.edges[0];
    assert_eq!((here(edge.places.made), here(edge.places.said(Call::Observe, ""))), (at(read), at(gated)));
    let gate = &edge.gates[0].places;
    assert_eq!((here(gate.made), here(gate.said(Call::Knob, "latency"))), (at(gated), at(gated)));
    assert_eq!(here(g.places.said(Call::Output, "image")), at(output));
    assert_eq!(here(g.places.said(Call::Named, "image")), at(named));
    assert_eq!(here(g.places.said(Call::DefaultUnit, "")), at(default));
}

/// Where a pipeline was said is no part of what it is; what no pipeline made says so.
#[test]
fn pipelines_equal_but_for_their_places_are_equal() {
    let one = mr_testing::built(|s| _ = s.add(MadeUp::SomePart).knob("k", 1));
    let other = mr_testing::built(|s| {
        s.add(MadeUp::SomePart).knob("k", 1);
    });
    assert_ne!(one.instances[0].places.made, other.instances[0].places.made);
    assert_eq!(one, other);
    let mut by_none = one.clone();
    by_none.instances[0].places = Places::default();
    assert_eq!(by_none, one);
    assert_eq!(by_none.instances[0].places.to_string(), "by no pipeline");
}

#[test]
fn every_node_of_a_shipped_pipeline_was_made_in_its_file() {
    for p in mr_parts::pipelines() {
        let file = format!("crates/mr-parts/pipelines/{}.rs", p.name);
        for n in &p.built().unwrap().instances {
            let at = n.places.made.unwrap_or_else(|| panic!("{}: {} has no place", p.name, n.id));
            assert!(std::path::Path::new(at.file).ends_with(&file), "{}: {} at {at}", p.name, n.id);
            let line = p.text.lines().nth(at.line as usize - 1).unwrap();
            let value = n.node.parse::<mr_parts::parts::Nodes>().unwrap().value();
            assert!(line.contains(&format!("s.add({value})")), "{}: {} at {at}: {line}", p.name, n.id);
        }
    }
}

/// The shipped pipeline's code `name`'s pipeline given the settings `words`.
fn given(name: &str, words: &[&str]) -> Result<BuiltPipeline, String> {
    let settings = Settings::parse(words.iter().copied())?;
    mr_testing::pipeline_code(name).built_with(&settings)
}

#[test]
fn the_spine_placed_on_the_gpu_by_settings_is_the_spine_with_those_nodes_in_a_gpu_unit() {
    let spine = mr_testing::unasked("spine");
    for placed in [&["walk", "prim", "shade"][..], &["cam", "store", "walk", "prim", "shade"]] {
        let words: Vec<String> = placed.iter().map(|n| format!("{n}.place=gpu")).collect();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let g = given("spine", &words).unwrap();
        let units: Vec<(&str, &[String])> = g.topology.units.iter().map(|u| (u.name.as_str(), &u.devices[..])).collect();
        assert_eq!(units, [("gpu", &["gpu".to_string()][..])], "{words:?}");
        for n in &g.instances {
            assert_eq!(n.unit.as_deref(), placed.contains(&n.id.as_str()).then_some("gpu"), "{words:?}: {}", n.id);
        }
        // But for the units, the spine: one pipeline.
        let mut unplaced = g.clone();
        unplaced.topology = spine.topology.clone();
        unplaced.instances.iter_mut().for_each(|n| n.unit = None);
        assert_eq!(unplaced, spine, "{words:?}");
    }
}

/// Generators stand in a pipeline as any node does: a tone curve over colours one of them makes
/// from a view gives, run by run, the words with the view made in the pipeline too (which then has
/// no input) that it gives handed that view's values at an input, natively and with the node
/// instances on a GPU.
#[test]
fn a_view_made_in_a_pipeline_gives_what_it_gives_handed_from_outside() {
    const SEED: u64 = 3;
    let lib = mr_testing::library();
    let node = lib.node("tone_curve").expect("listed");
    let input = |name: &str| node.inputs.iter().find(|i| i.name == name).expect("its input");
    let generators = |name: &str| lib.feeds(input(name)).iter().map(|g| (*g, lib.node(g).expect("listed")));
    // The colours of a scene, seen through the view.
    let (colours, _) = generators("colour").find(|(_, c)| c.outputs.iter().any(|o| o.truth_of.is_some())).expect("a generator of a scene's colours");
    let (view, viewed) = generators("view").find(|(_, c)| c.inputs.is_empty()).expect("a generator of views reading nothing");
    for name in [colours, view] {
        assert_eq!(lib.made().part(name).expect("listed").meaning, Some(mr_core::Meaning::Generator));
    }
    for on_gpu in [false, true] {
        let pipeline = |inside: bool| {
            let from = if inside { format!("view.{}", viewed.outputs[0].name) } else { "view".to_string() };
            let edges = [(from.as_str(), "made.view"), (from.as_str(), "n.view"), ("made.colour", "n.colour")];
            let mut p = mr_testing::wired(&[("made", colours), ("n", "tone_curve")], &edges, |p| p.outputs.push(("o".into(), end("n.colour"))));
            if inside {
                let seeded = viewed.knobs.iter().any(|k| k.name == "seed");
                let knobs = if seeded { vec![("seed".to_string(), SEED as f64)] } else { vec![] };
                p.instances.push(InstanceSpec { knobs, ..instance_of("view", view) });
            } else {
                p.inputs.push(input_instance("view", &input("view").category_name(), &[]));
            }
            if on_gpu {
                mr_testing::all_on_gpu(&mut p);
                assert!(p.instances.iter().any(|n| n.id == "n" && n.unit.is_some()), "the tone curve on the GPU");
            }
            p
        };
        let runs = |p: &BuiltPipeline| -> Option<Vec<Vec<u32>>> {
            let mut c = match mr_core::CompiledPipeline::compile(p, &lib) {
                Err(e) if mr_testing::unopened(&e) => return None,
                c => c.unwrap_or_else(|e| panic!("{p}{e:?}")),
            };
            let mut feeds = mr_core::sample::Feeds::new(&lib, &c, SEED).unwrap();
            let mut run = || {
                feeds.feed(&mut c).unwrap();
                c.next_stored().unwrap_or_else(|f| panic!("{f}")).remove(0).1.to_vec()
            };
            Some((0..8).map(|_| run()).collect())
        };
        let made = pipeline(true);
        assert!(made.inputs.is_empty());
        let Some(inside) = runs(&made) else {
            eprintln!("SKIPPED: the GPU cannot be opened");
            continue;
        };
        let outside = runs(&pipeline(false)).expect("opened above");
        assert!(inside.iter().any(|w| !w.is_empty() && *w != inside[0]), "values, changing by the run: {:?}", inside.iter().map(Vec::len).collect::<Vec<_>>());
        assert!(inside == outside, "on the GPU: {on_gpu}");
    }
}

#[test]
fn a_setting_chooses_a_node_of_the_node_instance_s_type_a_knob_and_a_field() {
    let g = given("plain", &["shade=material_shade", "walk=brute_walk", "view.w=64", "view.w=32"]).unwrap();
    let instance = |id: &str| g.instances.iter().find(|n| n.id == id).unwrap().node.clone();
    assert_eq!((instance("shade"), instance("walk")), ("material_shade".to_string(), "brute_walk".to_string()));
    assert!(g.inputs[0].fields.contains(&("w".to_string(), 32.0)), "{:?}", g.inputs[0].fields);
    // The pipeline is the same: what each node runs is all that changed.
    let spine = mr_testing::unasked("plain");
    assert_eq!((g.edges.len(), g.instances.len()), (spine.edges.len(), spine.instances.len()));
    // An output's connection is no setting.
    assert_eq!(given("plain", &["image=none"]).unwrap(), spine);
}

#[test]
fn a_setting_naming_nothing_there_is_refused_by_name_with_what_there_is() {
    let refused = |words: &[&str]| given("plain", words).unwrap_err();
    let cases = [
        (&["shadd=face_shade"][..], "no node instance or input node `shadd` (there are: world, day, cam, store, walk, view_reach, prim, faintest, shade, view)"),
        (&["shade=no_such_shade"], "no node `no_such_shade` (there are: "),
        (&["shade=lit_shade"], "`lit_shade` is of node type `lit_shading`, the node instance of node type `shading`"),
        (&["walk.place=nowhere"], "no unit `nowhere` (units: none; device slots: "),
        (&["view=face_shade"], "`view` is an input node, which runs no node"),
        (&["view.w=wide"], "a field's value is a number, not `wide`"),
    ];
    for (words, said) in cases {
        let e = refused(words);
        assert!(e.contains(said), "{words:?}: {e}");
        assert!(e.contains(&format!("`{}`", words[0])), "{words:?}: {e}");
    }
    assert!(Settings::parse(["=x"]).is_err() && Settings::parse(["n.=x"]).is_err());
}

/// `place` names a node instance's unit: a node's knob of that name cannot be set by name.
#[test]
fn a_knob_named_place_cannot_be_set_by_name() {
    fn placed() -> Node {
        let c = Node { doc: "Gives nothing.", ..Node::new(mr_core::instance_maker(|_| unimplemented!())) };
        Node { knobs: vec![KnobDecl { name: "place", ..Default::default() }], ..c }
    }
    let mut a = mr_parts::assembled(|s| _ = s.own_instance("some_placed", placed).named("n")).unwrap();
    let e = Settings::parse(["n.place=gpu"]).unwrap().apply(&mut a.pipeline, &a.library, &[]).unwrap_err();
    assert!(e.contains("declares a knob `place`, which cannot be set by name"), "{e}");
}

/// The time limit the system gives a node instance whose calls a device's host submits is the node
/// instance's: it stays as the node and the place change, and a node with none has it refused.
#[test]
fn a_time_limit_is_the_node_s_whatever_it_runs_and_wherever() {
    // The plain pipeline with an effect behind its picture.
    let limits = |words: &[&str]| {
        let lib = mr_parts::library();
        let mut g = mr_testing::behind_the_output(&lib, &mr_testing::unasked("plain"), "vignette");
        Settings::parse(words.iter().copied()).unwrap().apply(&mut g, &lib, &[]).unwrap();
        mr_testing::instance_mut(&mut g, "post").knobs.clone()
    };
    let said = ("time_limit".to_string(), 50.0);
    for words in [
        &["post.time_limit=50"][..],
        &["post.time_limit=50", "post=tone_curve", "post.place=gpu"],
        &["post.place=cpu", "post=tone_curve", "post.time_limit=50"],
    ] {
        assert!(limits(words).contains(&said), "{words:?}");
    }
    fn native() -> Node {
        Node { doc: "Gives nothing.", ..Node::new(mr_core::instance_maker(|_| unimplemented!())) }
    }
    let mut a = mr_parts::assembled(|s| _ = s.own_instance("some_native", native).named("n")).unwrap();
    let e = Settings::parse(["n.time_limit=50"]).unwrap().apply(&mut a.pipeline, &a.library, &[]).unwrap_err();
    assert!(e.contains("`some_native` has no knob `time_limit`"), "{e}");
    // A node whose functions are only called by others makes no call of its own.
    assert!(given("plain", &["walk.time_limit=50"]).unwrap_err().contains("has no knob `time_limit`"));
    let mut wrong = given("plain", &[]).unwrap();
    for value in [-1.0, f64::NAN, f64::INFINITY] {
        wrong.instances.iter_mut().find(|n| n.id == "shade").unwrap().knobs = vec![("time_limit".into(), value)];
        let e = mr_core::CompiledPipeline::compile(&wrong, &mr_parts::library()).map(|_| ()).unwrap_err();
        let of_it: Vec<_> = e.iter().filter(|e| e.reason.contains("`time_limit`")).collect();
        assert!(of_it.len() == 1 && *of_it[0] == (mr_core::Why::Value, "shade"), "{e:?}");
    }
}

/// A knob the pipeline wrote belongs to the node it wrote it for: another chosen by a
/// setting keeps those it declares, whichever order the settings come in; a knob a setting names
/// that the chosen node lacks is refused by name.
#[test]
fn a_node_chosen_by_a_setting_drops_the_pipeline_s_knobs_it_lacks() {
    // The plain pipeline, its rays jittered as its text would state it.
    let given = |words: &[&str]| {
        let mut g = mr_testing::unasked("plain");
        let rays = mr_testing::instance_mut(&mut g, "prim");
        (rays.node, rays.knobs) = ("jittered_rays".into(), vec![("grid".into(), 2.0), ("seed".into(), 3.0)]);
        Settings::parse(words.iter().copied())?.apply(&mut g, &mr_parts::library(), &[]).map(|_| g)
    };
    let knobs = |g: &BuiltPipeline| g.instances.iter().find(|n| n.id == "prim").unwrap().knobs.clone();
    let first = given(&["prim=primary", "walk=brute_walk"]).unwrap();
    assert_eq!(knobs(&first), []);
    assert_eq!(first, given(&["walk=brute_walk", "prim=primary"]).unwrap());
    assert_eq!(knobs(&given(&["prim=jittered_rays", "prim.grid=4"]).unwrap()), knobs(&given(&["prim.grid=4", "prim=jittered_rays"]).unwrap()));
    assert!(knobs(&given(&["prim.grid=4"]).unwrap()).contains(&("grid".to_string(), 4.0)));
    for words in [["prim=primary", "prim.grid=2"], ["prim.grid=2", "prim=primary"]] {
        let e = given(&words).unwrap_err();
        assert!(e.contains("`prim.grid=2`: `primary` has no knob `grid`"), "{words:?}: {e}");
    }
    if let Some(p) = mr_testing::compiled(&first, &mr_parts::library(), Options::default()) {
        p.unwrap_or_else(|e| panic!("{e:?}"));
    }
}

/// What an input holds is asked by its name as the pipeline wrote it; one of a type of members
/// stands as its members, and asked by its written name it names each of them, which answer.
#[test]
fn an_input_of_members_asked_by_its_written_name_names_its_members() {
    let mut a = mr_parts::pipeline("spine").unwrap().assembled().unwrap();
    a.pipeline.inputs.push(mr_testing::input_instance("outside", "world", &[]));
    let look = |e: &&mut mr_core::pipeline::EdgeSpec| e.from.instance == "world" && ["colours", "sky"].contains(&e.from.port.as_str());
    a.pipeline.edges.iter_mut().filter(look).for_each(|e| e.from = mr_testing::end("outside"));
    let held = |name: &str| mr_parts::input_held(&a.pipeline, &a.library, name);
    let names = mr_parts::inputs_of(&a.pipeline).into_iter().map(|i| i.0);
    let members: Vec<String> = names.filter(|n| n.starts_with("outside.")).collect();
    assert!(members.len() > 1, "{members:?}");
    let e = held("outside").unwrap_err();
    assert!(e.starts_with("input node `outside` stands as its members"), "{e}");
    for m in &members {
        assert!(e.contains(&format!("`{m}`")), "{m}: {e}");
        held(m).unwrap_or_else(|e| panic!("{m}: {e}"));
    }
    assert!(held("view").is_ok());
    assert_eq!(held("outsid").unwrap_err(), "no input node `outsid`");
}

/// The nodes shading is asked of are judged one by one against their references; that together they
/// make the picture their references make together is seen here: in shipped pipelines, by the features
/// asked of them, of a world of glass before what is not, every node instance from the shading back to the light on a surface in the
/// place of whose node its reference can stand.
#[test]
fn a_shading_and_what_it_asks_give_the_picture_of_their_references() {
    const SCREEN: [u32; 2] = [96, 60];
    const SEEN: &str = "view.x=-5 view.y=11 view.z=-7 view.tx=4 view.ty=4 view.tz=4";
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let picture = |g: &BuiltPipeline, what: &str| {
        let g = &mr_testing::holding(g, &lib, "glass_shell");
        let made = mr_testing::compiled(g, &lib, Options::default()).expect("the CPU").unwrap_or_else(|e| panic!("{what}: {e:?}"));
        let mut p = mr_testing::running(made);
        mr_parts::set_size(&mut p, SCREEN).unwrap();
        let words = mr_testing::first_settled(&mut p).into_iter().find(|o| o.name == "image").expect("image").words.to_vec();
        words.into_iter().map(f32::from_bits).collect::<Vec<_>>()
    };
    for asked in ["spine", "spine view.occlusion=1", "spine view.bounces=1", "spine view.bounces=1 view.transparency=1", "spine-transparency view.transparency=1 view.textures=1"] {
        let g = mr_testing::pipeline(&format!("{asked} {SEEN}"));
        let mut plain = g.clone();
        let mut placed = 0;
        for id in ["shade", "surface", "direct", "side", "arriving"] {
            let Some(instance) = plain.instances.iter_mut().find(|n| n.id == id) else { continue };
            let references = mr_core::scoring::references_of(&lib, &lib.node(&instance.node).expect("listed"));
            let [reference] = references[..] else { panic!("one reference of `{}`: {references:?}", instance.node) };
            instance.node = reference.into();
            placed += 1;
        }
        assert!(placed >= 4, "{asked}: {placed} references placed");
        let (got, want) = (picture(&g, asked), picture(&plain, asked));
        assert!(got.iter().any(|c| *c != got[0]), "{asked}: one colour everywhere");
        let off = got.iter().zip(&want).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        println!("{asked}: at most {off} off");
        assert!(got.len() == want.len() && off < 1.0 / 4096.0, "{asked}: {off} off the references");
    }
}
