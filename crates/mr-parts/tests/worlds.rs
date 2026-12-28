//! Every world of the library (each a node stating one, gathered by the build script: a world added
//! is shown with no edit here) runs through the one general pipeline on the CPU, giving every
//! output, with the features its value uses requested and those the pipeline lacks left out, said
//! by name (what an edge carries to a device is tests/joints.rs').
//! Transparency, which the general pipeline lacks, runs through the pipeline shading through
//! surfaces letting light through, on every world using it, with textures and without.
//!
//! A view asks for what the world made uses where it says nothing ([`Feeder::asked`]): a pipeline
//! lacking one is refused, naming it, until its view says it does without.
//!
//! An input fed from outside has no default world: where several worlds feed its type and none is
//! chosen, the feeder refuses, naming the input and the worlds; with one, it is taken.
use mr_core::{BuiltPipeline, Options, CompiledPipeline};
use mr_parts::{Feeder, World};
use mr_testing::{asking, set_field};

/// The general pipeline every world is shown by.
const PIPELINE: &str = "spine";

/// The image size every world is shown at, and the runs.
const SIZE: [u32; 2] = [64, 40];
const RUNS: usize = 3;

/// The tests' world (name, world).
fn the_tests_world() -> (&'static str, World) {
    mr_parts::worlds().into_iter().find(|w| w.0 == mr_testing::tests_world()).unwrap()
}

/// A pipeline has one world input: a second is refused naming both, whoever reads it, and no
/// pipeline sampled has one. Two views over one world, or two inputs of a type not saying so, are
/// no such case.
#[test]
fn a_second_world_input_is_refused_naming_both() {
    let second = |ty: &str| {
        let mut g = mr_testing::pipeline("plain");
        if ty == "world" {
            g.inputs.push(mr_testing::input_instance("outside", ty, &[]));
            let look = |e: &&mut mr_core::pipeline::EdgeSpec| e.from.instance == "world" && ["colours", "sky"].contains(&e.from.port.as_str());
            g.edges.iter_mut().filter(look).for_each(|e| e.from = mr_testing::end("outside"));
        }
        let first = mr_testing::input_of(&g, ty).to_string();
        let more = g.inputs.iter().find(|i| i.name == first).unwrap().clone();
        g.inputs.push(mr_core::pipeline::InputSpec { name: "second".into(), ..more });
        // The last of the first's readers reads the second.
        g.edges.iter_mut().rfind(|e| e.from.instance == first).unwrap().from.instance = "second".into();
        (first, refusals(&g))
    };
    let (first, said) = second("world");
    let [why] = &said[..] else { panic!("{said:?}") };
    assert!(*why == (mr_core::Why::Twice, "second") && why.reason.contains(&format!("`{first}`")), "{why:?}");
    let views = second("camera data").1;
    assert!(views.iter().all(|e| e.why != mr_core::Why::Twice), "{views:?}");
    let lib = mr_testing::library();
    let worlds = |g: &BuiltPipeline| g.inputs.iter().filter(|i| i.ty == "world").count();
    let most = (0..400).map(|seed| worlds(&mr_core::sample::sample(&lib, seed))).max();
    assert_eq!(most, Some(1));
}

#[test]
fn every_world_feeds_the_same_values_twice_and_something_first() {
    for (name, world) in mr_parts::worlds() {
        let values: Vec<f64> = world.defaults();
        let mut something = false;
        for (k, (_, port, feed)) in world.members().iter().enumerate() {
            let (mut a, mut b) = (feed(&values), feed(&values));
            let first = a();
            // An empty list is a value (a world stating no media): whole elements, perhaps none.
            let words = port.stored_form().map_or(1, |s| s.words.max(1));
            assert_eq!(first.len() % words, 0, "{name}: its feed {k} gives parts of an element first");
            something |= !first.is_empty();
            for check in port.stored_form().iter().flat_map(|s| s.checks.expect("said")) {
                let mr_core::DataTest::Alone(test) = check.test else { continue };
                assert_eq!(test(&port.stored_form().expect("stored"), &first), None, "{name}: its feed {k}, `{}`", check.name);
            }
            assert_eq!(b(), first, "{name}: its feed {k}'s first value");
            for f in 1..4 {
                assert_eq!(a(), b(), "{name}: its feed {k}'s value {f}");
            }
        }
        assert!(something, "{name}: its feeds give nothing first");
    }
}

/// The words of the first output of each of [`RUNS`] runs of `g` holding world `name` at
/// `settings`, every output holding something; else why not.
fn shown(name: &str, settings: &[(&str, f64)], g: &BuiltPipeline) -> Result<Vec<Vec<u32>>, String> {
    let run = || -> Result<Vec<Vec<u32>>, String> {
        let options = Options::default();
        let lib = mr_parts::library();
        let set: Vec<_> = settings.iter().map(|&(setting, value)| (mr_testing::WORLD, setting, value)).collect();
        let g = mr_testing::knobbed(&mr_testing::holding(g, &lib, name), &set);
        let compiled = CompiledPipeline::compile_with(&g, &lib, options).map_err(|e| mr_core::compile::said(&e))?;
        let mut fed = mr_testing::running(compiled);
        mr_parts::set_size(&mut fed, SIZE)?;
        let mut all_runs = vec![];
        for f in 0..RUNS {
            let out = fed.run_once().map_err(|e| format!("run {f}: {e}"))?;
            if let Some(o) = out.iter().find(|o| o.words.is_empty()) {
                return Err(format!("run {f}: output `{}` holds nothing", o.name));
            }
            all_runs.push(out[0].words.to_vec());
        }
        Ok(all_runs)
    };
    run().map_err(|e| format!("{name} at {settings:?}: {e}"))
}

/// Why [`shown`] gives nothing; `None`: it does.
fn runs(name: &str, settings: &[(&str, f64)], g: &BuiltPipeline) -> Option<String> {
    shown(name, settings, g).err()
}

#[test]
fn every_world_runs_through_the_general_pipeline() {
    let (g, all) = (mr_testing::unasked(PIPELINE), mr_parts::worlds());
    let failed = mr_core::scoring::each_at_once(&all, |(name, world)| {
        let (g, left) = asking(&g, &world.features(world.small));
        if !left.is_empty() {
            println!("{name}: {} left out, {PIPELINE} lacks it", left.join(", "));
        }
        runs(name, world.small, &g)
    });
    let failed: Vec<String> = failed.into_iter().flatten().collect();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// The first picture of a pipeline that settled holds its world, its storage a section of its
/// own: it is the one every later picture shows, the world standing still, and shows more than one
/// colour.
#[test]
fn the_first_settled_picture_of_a_pipeline_holds_its_world() {
    let options = Options { merge: mr_core::Merge::Off, ..Options::default() };
    let mut g = mr_testing::pipeline(PIPELINE);
    g.edges.iter_mut().filter(|e| e.from.instance == "store").for_each(|e| e.timing = mr_core::pipeline::Timing::Asynchronous { knobs: vec![] });
    let p = CompiledPipeline::compile_with(&g, &mr_parts::library(), options);
    let mut p = mr_testing::running(p.unwrap_or_else(|e| panic!("{e:?}")));
    mr_parts::set_size(&mut p, SIZE).unwrap();
    let mut picture = || {
        let all = mr_testing::first_settled(&mut p);
        all.into_iter().find(|o| o.name == "image").expect("an output image").words.to_vec()
    };
    let first = picture();
    assert!(first.chunks(3).any(|c| c != &first[..3]), "one colour: no world");
    for later in 2..=RUNS {
        assert!(picture() == first, "picture {later} shows what the first did not");
    }
}

/// The pipeline showing transparency, which [`PIPELINE`] lacks: shaded front to back through
/// surfaces letting light through.
const THROUGH: &str = "spine-transparency";

/// Every world using transparency runs through [`THROUGH`] on the CPU (its parts have no other
/// code), at its small settings and at its defaults with cells edited; what else it uses that
/// [`THROUGH`] lacks is left out, said by name (a lake's medium: reaches.rs shows it behind panes).
#[test]
fn every_world_using_transparency_runs_through_the_pipeline_showing_it() {
    let _keep = mr_core::Keep::new();
    let g = mr_testing::unasked(THROUGH);
    let using: Vec<_> = mr_parts::worlds().into_iter().filter(|w| w.1.features(w.1.small).contains("transparency")).collect();
    assert!(!using.is_empty(), "no world uses transparency");
    let mut failed = vec![];
    for (world, w) in using {
        let mut edited = vec![("edits", 3.0), ("seed", 5.0)];
        edited.retain(|e| w.settings.iter().any(|s| s.name == e.0));
        for settings in [w.small, &edited] {
            let (g, left) = asking(&g, &w.features(settings));
            assert!(!left.contains(&"transparency"), "{world}: {THROUGH} lacks {left:?}");
            if !left.is_empty() {
                println!("{world}: {} left out, {THROUGH} lacks it", left.join(", "));
            }
            failed.extend(runs(world, settings, &g));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Transparency needs no textures: with none requested, every world using it is still seen
/// through (its picture is not the one of every surface opaque), the share its materials'
/// number states.
#[test]
fn a_pane_without_textures_shows_what_is_behind_it() {
    let _keep = mr_core::Keep::new();
    let g = mr_testing::unasked(THROUGH);
    for (world, w) in mr_parts::worlds().into_iter().filter(|w| w.1.features(w.1.small).contains("transparency")) {
        let uses = |names: &[&'static str]| shown(world, w.small, &asking(&g, &names.iter().copied().collect()).0).unwrap_or_else(|e| panic!("{e}"));
        assert!(uses(&["lighting", "transparency"]) != uses(&["lighting"]), "{world}: opaque without textures");
    }
}

/// Every refusal of `g`, a device that cannot be opened here aside.
fn refusals(g: &BuiltPipeline) -> Vec<mr_core::Invalid> {
    let mut why = CompiledPipeline::refused(g, &mr_parts::library(), Options::default());
    why.retain(|e| !mr_testing::unopened(std::slice::from_ref(e)));
    why
}

/// What the views of `g` ask for holding world `world` at its default settings.
fn asked(g: &BuiltPipeline, world: &str) -> mr_parts::Asked {
    let lib = mr_parts::library();
    let mut g = g.clone();
    let maker = mr_testing::instance_mut(&mut g, mr_testing::WORLD);
    (maker.node, maker.knobs) = (world.into(), vec![]);
    Feeder::new(&[]).unwrap().asked(&g, &lib)
}

/// Every world in the general pipeline, whose view says nothing of features: refused naming
/// each the world uses that the pipeline lacks, and only then; with each said 0 it is taken, and
/// what was left out is named. What the view says is never changed.
#[test]
fn what_a_world_uses_is_asked_for_until_the_view_says_no() {
    let g = mr_testing::unasked("plain");
    let view = mr_testing::input_of(&g, "camera data").to_string();
    let mut lacking = std::collections::BTreeSet::new();
    for (world, w) in mr_parts::worlds() {
        let uses = w.features(&[]);
        let left = asking(&g, &uses).1;
        let (made, said) = (asked(&g, world), refusals(&asked(&g, world).pipeline));
        assert_eq!(said.is_empty(), left.is_empty(), "{world}: {left:?}, {said:?}");
        let mut off = g.clone();
        for f in &left {
            let named = |e: &mr_core::Invalid| e.why == mr_core::Why::Unsupported && e.reason.contains(&format!("`{f}`"));
            assert!(said.iter().any(named), "{world}: {f}: {said:?}");
            set_field(&mut off, &view, f, Some(0.0));
        }
        let requested: Vec<&str> = made.requested.iter().map(|r| r.1).collect();
        assert!(requested.len() == uses.len() && uses.iter().all(|f| requested.contains(f)), "{world}: {requested:?} of {uses:?}");
        let off = asked(&off, world);
        let out: Vec<&str> = off.left_out.iter().map(|l| l.1).collect();
        assert!(refusals(&off.pipeline).is_empty() && out.len() == left.len() && left.iter().all(|f| out.contains(f)), "{world}: {out:?} of {left:?}");
        assert!(left.iter().all(|f| off.said().iter().any(|l| l.contains("left out") && l.contains(f))), "{:?}", off.said());
        lacking.extend(left);
    }
    assert!(lacking.contains("transparency"), "{lacking:?}");
}

/// A feature a view asks for or not stays as said, whatever the world uses.
#[test]
fn what_a_view_says_of_a_feature_is_never_changed() {
    let mut g = mr_testing::unasked(PIPELINE);
    let view = mr_testing::input_of(&g, "camera data").to_string();
    set_field(&mut g, &view, "lighting", Some(0.0));
    set_field(&mut g, &view, "textures", Some(1.0));
    let made = asked(&g, mr_testing::tests_world());
    let of = |f: &str| made.pipeline.inputs.iter().find(|i| i.name == view).unwrap().fields.iter().filter(|g| g.0 == f).map(|g| g.1).collect::<Vec<_>>();
    assert_eq!((of("lighting"), of("textures"), of("transparency")), (vec![0.0], vec![1.0], vec![0.0]));
    assert_eq!(made.left_out, [(view, "lighting")]);
}

/// A world whose pictures only repeat its materials' colours uses no textures, one stating its
/// own does.
#[test]
fn pictures_made_of_the_colours_use_no_textures() {
    for (name, uses) in [(mr_testing::tests_world(), false), (mr_testing::pictured_by_side(), true)] {
        let world = mr_parts::worlds().into_iter().find(|w| w.0 == name).unwrap().1;
        assert_eq!(world.features(&[]).contains("textures"), uses, "{name}");
    }
}

/// A part of the world read only for what a feature brings is found though no view asks for the
/// feature yet: it is what says that the view is to ask.
#[test]
fn a_part_of_the_world_read_for_a_feature_alone_is_asked() {
    let g = mr_testing::unasked("plain");
    let view = mr_testing::input_of(&g, "camera data").to_string();
    // Read of a world that is an input whole, none made inside.
    let mut whole = mr_testing::by_parts(&g);
    whole.inputs.push(mr_testing::input_instance("outside", "world", &[]));
    whole.edges.iter_mut().filter(|e| e.from == mr_testing::end("world_sky")).for_each(|e| e.from = mr_testing::end("outside"));
    let read = |inputs: &[(String, String)]| inputs.iter().any(|i| i.0 == "outside.lighting.sky");
    assert!(!read(&mr_parts::inputs_of(&whole)), "read though its feature is not asked for");
    assert!(read(&mr_parts::inputs_asking(&whole, &mr_parts::library())));
    let made = asked(&g, mr_testing::tests_world());
    assert!(made.requested.contains(&(view, "lighting")), "{:?}", made.requested);
}

/// The check of a world's changes finds the first cell set twice, or set to a material past the
/// last, as a set of all cells seen does: over cells of both signs, near and far, in rows or not.
#[test]
fn a_cell_set_twice_is_found_wherever_it_lies() {
    let world = the_tests_world().1;
    let of = |(_, port, _): &&(_, mr_core::Port, _)| port.category_name() == "world changes";
    let form = world.members().iter().find(of).expect("a world has cells").1.stored_form().expect("stored");
    let [check] = form.checks.expect("said") else { panic!("one check") };
    let mr_core::DataTest::Alone(test) = check.test else { panic!("of a value alone") };
    let mut state = 7u32;
    let mut next = |most: u32| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) % most
    };
    let mut found = [0; 3];
    for round in 0..400 {
        // Few cells of a small cube, more of a large one: some rounds repeat one, some none.
        let side = [6, 40, 1 << 20][round % 3];
        let mut words = vec![];
        for _ in 0..12 {
            let [x, y, z] = [0; 3].map(|_| next(side) as i32 - side as i32 / 2);
            let material = if next(200) == 0 { 1 << 16 } else { next(5) };
            (z..z + 1 + next(3) as i32).for_each(|z| words.extend([x as u32, y as u32, z as u32, material]));
        }
        let mut seen = std::collections::HashSet::new();
        let wrong = words.as_chunks::<4>().0.iter().find_map(|&[x, y, z, m]| {
            let cell = [x, y, z].map(|c| c as i32);
            let past = m > u32::from(u16::MAX);
            let said = if past { format!("cell {cell:?} is set to material {m}, past the last, {}", u16::MAX) } else { format!("cell {cell:?} is set twice") };
            (past || !seen.insert(cell)).then_some((past, said))
        });
        found[wrong.as_ref().map_or(0, |w| 1 + usize::from(w.0))] += 1;
        assert_eq!(test(&form, &words), wrong.map(|w| w.1), "round {round}: {words:?}");
    }
    assert!(found.iter().all(|n| *n > 5), "none wrong, one twice, one past the last: {found:?}");
}

/// The pipeline's worlds and, first, one planted feeding what the tests' world feeds.
fn with_planted() -> Vec<(&'static str, World)> {
    let mut all = vec![("a_planted", World { doc: "planted", ..the_tests_world().1 })];
    all.extend(mr_parts::worlds());
    all
}

/// The members of an input `world` of the world's type, as a feeder is told of them.
fn inputs() -> Vec<(String, String)> {
    the_tests_world().1.members().into_iter().map(|(path, port, _)| (format!("world.{path}"), port.category_name())).collect()
}

#[test]
fn an_input_several_worlds_feed_is_refused_unless_one_is_chosen() {
    let Err(e) = Feeder::among(&with_planted(), &inputs(), &[]) else { panic!("fed with no world chosen") };
    assert!(e.contains("`world`") && e.contains("a_planted") && e.contains(mr_testing::tests_world()), "{e}");
    // The world is chosen once for the input: each of its members is fed by it.
    let chosen = [("world".to_string(), "a_planted".to_string())];
    let fed = Feeder::among(&with_planted(), &inputs(), &chosen).unwrap();
    let members: Vec<String> = inputs().into_iter().map(|i| i.0).filter(|n| mr_parts::feed::is(n, "world")).collect();
    assert!(members.len() > 1, "{members:?}");
    assert!(members.iter().all(|m| fed.world(m) == Some("a_planted")), "{members:?}");
}

/// A world declaring two settings of one name is refused where it is taken, by that name; beside
/// the one chosen it is in nobody's way.
#[test]
fn a_world_with_two_settings_of_one_name_is_refused_where_it_is_taken() {
    let (_, one) = the_tests_world();
    let twice: Vec<mr_core::KnobDecl> = one.settings.iter().chain(&one.settings[..1]).copied().collect();
    let all = [("doubled", World { settings: Box::leak(twice.into()), ..one }), the_tests_world()];
    let taking = |world: &str| Feeder::among(&all, &inputs(), &[("world".to_string(), world.to_string())]).map(|_| ());
    let refused = taking("doubled").expect_err("two settings of one name");
    assert_eq!([refused], mr_parts::refused_worlds(&all)[..]);
    assert_eq!(taking(mr_testing::tests_world()), Ok(()));
}

#[test]
fn the_one_world_feeding_a_type_is_taken() {
    let fed = Feeder::among(&[the_tests_world()], &inputs(), &[]).unwrap();
    for (name, _) in inputs().iter().filter(|i| fed.feeds(&i.0)) {
        assert_eq!(fed.world(name), Some(mr_testing::tests_world()));
    }
    assert!(fed.feeds("world"));
}
