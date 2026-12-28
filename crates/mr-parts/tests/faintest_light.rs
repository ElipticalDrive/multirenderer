//! How faint a light still counts, held by the one node instance `faintest` and asked by every node
//! lit by the lights: under one point light whose strength falls below the threshold within the
//! picture, a surface and a medium shade alike on the CPU and the GPU, darker beyond where it stops
//! counting and the same before; its knob set while running shows what one compiled at that value
//! does; an input asking it that nobody connects, and a setting of the view by the name it had, are
//! refused by name.
use mr_core::pipeline::AppliesTo as _;
use mr_core::{Options, CompiledPipeline, pipeline::Settings};
use mr_testing::{compiled, pipeline_fed, all_on_gpu, instance_mut, set_field};

const SIZE: [u32; 2] = [64, 40];

/// The world's lights, as the input node of the world's member.
const LIGHTS: &str = "world.lighting.lights";

/// The pipeline of `name` looking down on the tests' world, whose lights count down to `stops`
/// below white, on the GPU where `gpu`;
/// `None` where its device does not open.
fn compiled_pipeline(name: &str, stops: u32, gpu: bool) -> Option<CompiledPipeline> {
    let mut g = pipeline_fed(name);
    let eye = [("x", 16.0), ("y", 14.0), ("z", -4.0), ("tx", 16.0), ("ty", 0.0), ("tz", 14.0)];
    for (field, value) in eye {
        set_field(&mut g, "view", field, Some(value));
    }
    instance_mut(&mut g, "faintest").knobs.push(("stops".into(), f64::from(stops)));
    if gpu {
        all_on_gpu(&mut g);
    }
    let options = Options::default();
    compiled(&g, &mr_parts::library(), options).map(|p| p.unwrap_or_else(|e| panic!("{name}: {e:?}")))
}

/// The channels of the picture of `p` under a point light of strength 2 at (10, 4, 9), low over
/// the floor of the tests' world: at 2^-6 it counts up to sqrt(128) from it.
fn picture(p: CompiledPipeline) -> Vec<f32> {
    let mut fed = mr_parts::Fed::with(p, mr_testing::tests_world()).unwrap_or_else(|e| panic!("{e}"));
    mr_parts::set_size(&mut fed, SIZE).unwrap();
    fed.feeder.feed(&mut fed.compiled).unwrap_or_else(|e| panic!("{e}"));
    let light: [f32; 7] = [10.0, 4.0, 9.0, 1.0, 1.0, 1.0, 2.0];
    let words = std::iter::once(0).chain(light.map(f32::to_bits)).chain([0; 11]).collect();
    let element = fed.compiled.input_element(LIGHTS).unwrap_or_else(|e| panic!("{e}: {:?}", fed.compiled.inputs())).clone();
    fed.compiled.set_input(LIGHTS, &element, words).unwrap_or_else(|e| panic!("{e}"));
    let out = fed.compiled.next_values().unwrap_or_else(|e| panic!("{e}"));
    let image = out.into_iter().find(|o| o.name == "image").expect("an output image");
    image.words.iter().map(|w| f32::from_bits(*w)).collect()
}

/// `name` with every light counted (24 stops) and down to 6 stops, on the CPU and on the GPU.
fn crossed(name: &str) {
    let all = picture(compiled_pipeline(name, 24, false).expect("the CPU"));
    let near = picture(compiled_pipeline(name, 6, false).expect("the CPU"));
    let darker = near.iter().zip(&all).filter(|(n, a)| n < a).count();
    let same = near.iter().zip(&all).filter(|(n, a)| n == a).count();
    eprintln!("{name}: of {} channels {darker} darker at 6 stops, {same} the same", all.len());
    assert_eq!(darker + same, all.len(), "{name}: brighter with a light left out");
    assert!(darker > 100 && same > 100, "{name}: the threshold does not cross the picture");
    let Some(p) = compiled_pipeline(name, 6, true) else { return };
    // Absolute: a colour the fog leaves nearly nothing of (1e-40) is 0 on the GPU. Far below what
    // a light at the threshold adds, 2^-6 of a colour.
    let most = near.iter().zip(&picture(p)).map(|(c, g)| (c - g).abs()).fold(0.0, f32::max);
    eprintln!("{name}: the GPU within {most:e} of the CPU");
    assert!(most < 0.5f32.powi(17), "{name}: the GPU {most:e} off the CPU");
}

#[test]
fn a_surface_leaves_out_a_faint_light_alike_on_cpu_and_gpu() {
    crossed("spine");
}

#[test]
fn a_medium_leaves_out_a_faint_light_alike_on_cpu_and_gpu() {
    crossed("spine-lit-medium");
}

/// Every node lit by the lights follows the one knob, set while running, on the CPU and the GPU.
#[test]
fn the_knob_set_while_running_shows_as_compiled_at_its_value() {
    for (name, gpu) in [("spine-lit-medium", false), ("spine-lit-medium", true), ("plain", false)] {
        let (Some(mut p), Some(at)) = (compiled_pipeline(name, 24, gpu), compiled_pipeline(name, 6, gpu)) else { continue };
        p.set_knob("faintest", "stops", 6.0).unwrap_or_else(|e| panic!("{name}: {e}"));
        p.finish_builds();
        assert!(picture(p) == picture(at), "{name}, gpu {gpu}");
    }
}

#[test]
fn an_input_nobody_connects_and_the_name_it_had_are_refused() {
    let lib = mr_parts::library();
    let mut g = pipeline_fed("spine");
    g.edges.retain(|e| (e.to.instance.as_str(), e.to.port.as_str()) != ("side", "faintest"));
    let e = CompiledPipeline::compile_with(&g, &lib, Options::default()).err().expect("refused");
    assert!(e.iter().any(|e| e.to_string().contains("side") && e.reason.contains("`faintest`")), "{e:?}");
    let mut g = pipeline_fed("spine");
    Settings::parse(["view.faintest_light=8"]).unwrap().apply(&mut g, &lib, &[]).unwrap();
    let e = CompiledPipeline::compile_with(&g, &lib, Options::default()).err().expect("refused");
    assert!(e.iter().any(|e| e.to_string().contains("view") && e.reason.contains("faintest_light")), "{e:?}");
}
