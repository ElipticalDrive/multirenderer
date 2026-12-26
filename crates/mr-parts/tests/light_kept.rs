//! The light a medium keeps where next to nothing is left of it: exp(-tau) below 2^-126, the least
//! number a GPU need tell from 0. However many parts the light scattered in is summed over, the light
//! kept is of the whole stretch's depth, so what is lost there is the same at every number of them.
use mr_testing::unopened;
use mr_core::{Builds, Options, Program};

const SIZE: [u32; 2] = [32, 32];

/// What the one medium takes away per unit of distance, per colour, scattering all of it. Of stretches up to 1
/// long the depths reach 84, 90 and 100: exp(-84) is above 2^-126 = exp(-87.34), the others pass it.
const EXTINCTION: [f32; 3] = [84.0, 90.0, 100.0];

fn feed(path: &str) -> Option<mr_parts::NewFeed> {
    if path == "lighting.media" {
        return Some(|_| {
            let numbers = EXTINCTION.into_iter().chain([1.0; 3]).chain([0.0; 6]).chain([1.0]);
            let words: Vec<u32> = numbers.map(f32::to_bits).collect();
            Box::new(move || words.clone())
        });
    }
    let worlds = mr_parts::worlds();
    (worlds.iter().find(|w| w.0 == mr_testing::tests_world()).expect("the world").1.feed)(path)
}

/// Per pixel the light kept over a stretch of random length, by `technique` summing the light
/// scattered in over `steps` parts. None where no device opens.
fn kept(technique: &str, steps: u32, gpu: bool) -> Option<Vec<[f32; 3]>> {
    let mut g = mr_testing::structure("spine-lit-medium");
    mr_testing::node_mut(&mut g, "shafts").component = technique.into();
    g.nodes.push(mr_testing::node_of("probe", "stretch_probe"));
    for (from, to) in [("shafts.stretch", "probe.stretch"), ("cam.camera", "probe.camera"), ("view", "probe.view")] {
        g.edges.push(mr_testing::link(from, to));
    }
    mr_testing::show(&mut g, "samples", "probe.samples");
    if gpu {
        mr_testing::all_on_gpu(&mut g);
    }
    let g = mr_testing::knobbed(&g, &[("shafts", "steps", f64::from(steps)), ("probe", "range", 1.0), ("probe", "media", 1.0)]);
    let mut all = mr_parts::worlds();
    all.retain(|w| w.0 == mr_testing::tests_world());
    all[0].1.feed = feed;
    let options = Options { builds: Builds::Wait, swap_checks: 0, ..Options::default() };
    let p = match Program::compile_with(&g, &mr_parts::library(), options) {
        Err(e) if unopened(&e) => return None,
        made => made.unwrap_or_else(|e| panic!("{technique}: {e:?}")),
    };
    let chosen: Vec<_> = p.inputs().iter().map(|i| (i.0.clone(), all[0].0.to_string())).collect();
    let feeder = mr_parts::Feeder::among(&all, &p.inputs(), &chosen).unwrap_or_else(|e| panic!("{e}"));
    let mut p = mr_parts::Fed::of(p, feeder);
    let mut out: std::collections::HashMap<String, Vec<u32>> = mr_testing::words(mr_testing::frame_stored(&mut p, SIZE).unwrap());
    let words = out.remove("samples").expect("shown");
    Some(words.as_chunks::<6>().0.iter().map(|w| [0, 1, 2].map(|k| f32::from_bits(w[k]))).collect())
}

#[test]
fn light_too_little_for_a_gpu_is_lost_alike_at_every_number_of_parts() {
    let lib = mr_parts::library();
    let loss = lib.component("lit_medium").expect("listed").loss;
    let stated = |device: &str, steps: u32| {
        let departs = mr_core::Departs::Knob("steps", f64::from(steps));
        let all = loss.stated_at(device, if steps == 8 { &[] } else { std::slice::from_ref(&departs) });
        all.and_then(|s| s.steps).unwrap_or_else(|| panic!("no bound stated on {device} at {steps} parts"))
    };
    let truth = kept("lit_medium_reference", 8, false).expect("on the CPU");
    let (mut lost, mut least) = (0, 1.0f32);
    for (device, gpu) in [("cpu", false), ("gpu", true)] {
        for steps in [1, 8, 32] {
            let Some(got) = kept("lit_medium", steps, gpu) else { continue };
            for (i, (got, want)) in got.iter().zip(&truth).enumerate() {
                for k in 0..3 {
                    // Below it, 0 or within the steps of any other number.
                    let gone = gpu && got[k] == 0.0 && want[k] < f32::MIN_POSITIVE;
                    let off = mr_core::math::rounding_steps(got[k], want[k]);
                    assert!(gone || off <= stated("cpu", steps), "{device}, {steps} parts, sample {i}, colour {k}: {} not {}, {off} steps", got[k], want[k]);
                    lost += usize::from(gone && want[k] > 0.0);
                    least = least.min(if want[k] > 0.0 { want[k] } else { 1.0 });
                }
            }
            stated(device, steps);
        }
    }
    println!("{lost} lost on the GPU, least kept {least:e}");
    assert!(least < f32::MIN_POSITIVE, "no stretch keeps so little");
}
