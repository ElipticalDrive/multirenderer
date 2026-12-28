//! A light's size (the feature `extent`): the shares of lights by rays across them, made without
//! it, are those one ray each finds bit for bit, on the CPU and on the GPU, on the tests' world: a
//! comparison of two pipelines, which the world feeds alike (run on every world before, the
//! others showed nothing more); a view asking it is refused for a pipeline whose lit output a
//! reader of lights without it gives, naming the output and the edges.
use mr_core::{BuiltPipeline, Options, CompiledPipeline, Why};
use mr_core::pipeline::InstanceSpec;
use mr_testing::{edge_mut, end, instance_of, pipeline};

const SCREEN: [u32; 2] = [64, 40];

/// `g` with every node having code there on the device (a unit `gpu` added).
fn all_on_gpu(g: &BuiltPipeline) -> BuiltPipeline {
    let mut g = g.clone();
    mr_testing::all_on_gpu(&mut g);
    g
}

/// Whether the view of `g` asks the extent.
fn asks_extent(g: &BuiltPipeline) -> bool {
    g.inputs.iter().any(|i| i.name == "view" && i.fields.iter().any(|f| f.0 == "extent"))
}

/// `g` with its view asking the extent, or not.
fn asking(g: &BuiltPipeline, extent: bool) -> BuiltPipeline {
    let mut g = g.clone();
    let view = g.inputs.iter_mut().find(|i| i.name == "view").expect("a view");
    view.fields.retain(|f| f.0 != "extent");
    if extent {
        view.fields.push(("extent".into(), 1.0));
    }
    g
}

/// `g` with its lights a sun 0.3 radians across.
fn sunlit(g: &BuiltPipeline) -> BuiltPipeline {
    let mut g = g.clone();
    let knobs = [("hour", 10.0), ("latitude", 45.0), ("sun_size", 0.3)].map(|(k, v)| (k.to_string(), v)).to_vec();
    g.instances.push(InstanceSpec { knobs, ..instance_of("sun", "day_light") });
    for reader in ["share", "direct", "side"] {
        edge_mut(&mut g, "day.lights", &format!("{reader}.lights")).from = end("sun.lights");
    }
    g
}

/// Has `n` find the shares of lights by one ray towards each light's centre, every surface stopping
/// a ray.
fn one_ray(n: &mut InstanceSpec) {
    n.node = "hard_shares".into();
    n.knobs.push(("panes".into(), 0.0));
}

/// The words of the third run of `g` fed `world`, each taken settled; `None` where its device is
/// not here.
fn third(g: &BuiltPipeline, world: &str) -> Option<Vec<u32>> {
    let options = Options { ..Default::default() };
    let lib = mr_parts::library();
    let compiled_pipeline = mr_testing::compiled(&mr_testing::holding(g, &lib, world), &lib, options)?.unwrap_or_else(|e| panic!("{e:?}"));
    let mut fed = mr_testing::running(compiled_pipeline);
    mr_parts::set_size(&mut fed, SCREEN).unwrap();
    fed.run_settled().unwrap();
    fed.run_settled().unwrap();
    Some(fed.run_settled().unwrap().remove(0).words.to_vec())
}

/// The words of the third run of `g`, each taken settled.
fn third_fed(g: &BuiltPipeline) -> Vec<u32> {
    let p = CompiledPipeline::compile(g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut fed = mr_testing::running(p);
    mr_parts::set_size(&mut fed, SCREEN).unwrap();
    fed.run_settled().unwrap();
    fed.run_settled().unwrap();
    fed.run_settled().unwrap().remove(0).words.to_vec()
}

#[test]
fn rays_across_lights_made_without_the_extent_shade_as_one_ray_each_bit_for_bit() {
    let _keep = mr_core::Keep::new();
    let soft = pipeline("spine view.extent=1");
    assert!(asks_extent(&soft), "the soft pipeline asks the extent");
    let without = asking(&soft, false);
    // One ray towards each light's centre, by another node.
    let mut hard = without.clone();
    one_ray(mr_testing::instance_mut(&mut hard, "share"));
    let world = mr_testing::tests_world();
    for (s, h) in [(without.clone(), hard.clone()), (all_on_gpu(&without), all_on_gpu(&hard))] {
        let Some(a) = third(&s, world) else { continue };
        assert_eq!(Some(a), third(&h, world), "{world}: rays across lights without the extent");
    }
    // Asked, the extent shows: a sun 0.3 radians across shades otherwise than its centre.
    let (asked, centre) = (third_fed(&sunlit(&soft)), third_fed(&sunlit(&hard)));
    let differs = asked.iter().zip(&centre).filter(|(a, b)| a != b).count();
    eprintln!("{differs} words of the extent asked differ from shadow rays");
    assert!(differs > 0, "the extent asked changes nothing under a sun 0.3 radians across");
}

#[test]
fn a_view_asking_the_extent_is_refused_for_a_pipeline_holding_a_hard_reader() {
    let lib = mr_parts::library();
    // The spine, each light's share found by one ray.
    let mut hard = pipeline("spine");
    one_ray(mr_testing::instance_mut(&mut hard, "share"));
    // A medium's shares found so, those of the surfaces behind it by rays across the lights.
    let mut medium = pipeline("spine-lit-medium");
    medium.instances.push(instance_of("beams", ""));
    one_ray(mr_testing::instance_mut(&mut medium, "beams"));
    let read: Vec<_> = medium.edges.iter().filter(|e| e.to.instance == "share").cloned().collect();
    medium.edges.extend(read.into_iter().map(|mut e| {
        e.to.instance = "beams".into();
        e
    }));
    edge_mut(&mut medium, "share.share", "shafts.share").from = end("beams.share");
    let pipelines = [("one ray towards each light", "image, view", hard), ("a medium by one ray towards each light", "seen.stretch", medium)];
    for (holding, asked, g) in pipelines {
        let g = asking(&g, true);
        let Some(made) = mr_testing::compiled(&g, &lib, Options::default()) else { continue };
        let Err(errors) = made else { panic!("{holding}: a view asking the extent compiled") };
        let refusal = errors
            .iter()
            .find(|e| **e == (Why::Unsupported, asked) && e.reason.contains("`extent`"))
            .unwrap_or_else(|| panic!("{holding}: no refusal at `{asked}` for the extent: {errors:?}"));
        assert!(refusal.reason.contains(" -> "), "{holding}: no edge named: {}", refusal.reason);
        eprintln!("{holding}: {}", refusal.reason);
    }
}

