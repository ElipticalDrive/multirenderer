//! A knob's value as code reads it: a value between a knob's steps reads as its nearest step, on
//! every API a node has code in, compiled and set live alike (the one rounding of the core,
//! [`mr_core::KnobDecl::rounded`]).
use mr_core::{InputElement, CompiledPipeline};
use mr_testing::{built, unopened};
use mr_parts::parts::Tone;

/// The library, the vignette's knob `strength` given steps of 1/256.
fn library() -> mr_core::Library {
    let mut lib = mr_parts::library();
    let mut c = lib.node("vignette").expect("the vignette");
    c.knobs.iter_mut().filter(|k| k.name == "strength").for_each(|k| k.step = 1.0 / 256.0);
    mr_testing::remade(&mut lib, "vignette", mr_core::node_maker(move || c.clone()));
    lib
}

/// The vignette's output words with its knob `strength` compiled at `compiled`, then set live
/// to each of `live` (the words after each), its node in API `api`; none where the device does
/// not open.
fn darkened(api: &str, native: bool, compiled: f64, live: &[f64]) -> Option<Vec<Vec<u32>>> {
    let g = built(|s| {
        let view = s.input("camera data").named("view");
        let colours = s.input("field of colours").named("colours");
        let mut dark = s.add(Tone::Vignette).named("dark").api(api).knob("strength", compiled);
        if !native {
            dark = dark.within(s.unit(&["gpu"]).named("gpu"));
        }
        dark.colour(colours);
        dark.view(view);
        s.output(dark.colour).named("o");
    });
    let mut p = match CompiledPipeline::compile(&g, &library()) {
        Ok(p) => p,
        Err(e) if unopened(&e) => return None,
        Err(e) => panic!("{e:?}\n{g}"),
    };
    mr_parts::set_size(&mut p, [16, 12]).unwrap();
    // Colours of every pixel, each channel another value in [0, 2).
    let colours = (0..16 * 12 * 3).map(|i: u32| ((i * 37 % 101) as f32 / 50.0).to_bits()).collect();
    p.set_input("colours", &InputElement::of("field of colours", &[]), colours).unwrap();
    let words = |p: &mut CompiledPipeline| p.next_stored().unwrap().into_iter().find(|o| o.0 == "o").expect("o").1.to_vec();
    let mut out = vec![words(&mut p)];
    for &v in live {
        p.set_knob("dark", "strength", v).unwrap();
        p.finish_builds();
        out.push(words(&mut p));
    }
    Some(out)
}

/// On every API of the vignette, `strength` (planted steps of 1/256) at 0.25 + 0.4/256 reads as
/// 0.25: compiled so it gives the words of 0.25 compiled, and set live from 0.5 (other words) to
/// 0.5 + 0.3/256 and then to 0.25 + 0.4/256 it gives those of 0.5 and of 0.25 again.
#[test]
fn a_value_between_steps_reads_as_its_nearest_step_on_every_api_compiled_and_live() {
    let lib = library();
    let step = 1.0 / 256.0;
    let (low, high) = (0.25, 0.5);
    let mut ran = vec![];
    for (api, _) in &lib.node("vignette").expect("the vignette").code {
        let native = lib.apis().iter().find(|(a, _)| a == api).expect("a known API").1.facts.native;
        let Some(at_low) = darkened(api, native, low, &[]) else { continue };
        let between = darkened(api, native, low + 0.4 * step, &[]).unwrap();
        assert_eq!(between, at_low, "{api}: compiled between steps");
        let live = darkened(api, native, high, &[high + 0.3 * step, low + 0.4 * step]).unwrap();
        assert_ne!(live[0], at_low[0], "{api}: the two steps give other words");
        assert_eq!([&live[1], &live[2]], [&live[0], &at_low[0]], "{api}: set live between steps");
        ran.push(*api);
    }
    assert!(ran.contains(&"scalar"), "{ran:?}");
}
