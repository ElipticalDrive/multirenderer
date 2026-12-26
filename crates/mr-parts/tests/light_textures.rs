//! A light's texture (the feature `light_textures`) in the picture of a shipped structure: a
//! texture of two halves, one dark, worked by hand on both devices; made without the feature the
//! code compiled is the same as where nothing binds the textures; a view asking it is refused, by
//! name, for a structure that cannot serve it. (That each shading and medium lights by it as its
//! type's reference does is the component checks', whose lights hold two: `light_mix`.)
use std::sync::{Arc, Mutex};

use mr_core::{Builds, BuiltStructure, Options, Why};
use mr_testing::{all_on_gpu, compiled, recorded, set_field, structure};

const SIDE: u32 = 48;
const LIGHTS: &str = "world.lighting.lights";
const PICTURES: &str = "world.materials.pictures";

/// `spine-lit`, its view close above the top (at y = 1) of the block over x from 2 to 3 and z from
/// 0 to 1, wholly on it, the picture's middle column of the plane x = 2.5; asking light textures or
/// not.
fn over_the_block(textures: bool) -> BuiltStructure {
    let mut g = structure("spine-lit");
    let eye = [("x", 2.5), ("y", 1.5), ("z", 0.49), ("tx", 2.5), ("ty", 1.0), ("tz", 0.5)];
    for (field, value) in eye.into_iter().chain([("w", f64::from(SIDE)), ("h", f64::from(SIDE)), ("light_textures", f64::from(u8::from(textures)))]) {
        set_field(&mut g, "view", field, Some(value));
    }
    g
}

/// A white point light in its stored form (kind 0; place; colour; intensity; size; two half-edges;
/// texture; the way it faces), 2 above the block's middle, facing +z, through texture `texture` - 1
/// of the map (0: none).
fn lamp(intensity: f32, texture: u32) -> Vec<u32> {
    let fs = [2.5, 3.0, 0.5, 1.0, 1.0, 1.0, intensity].into_iter().chain([0.0; 7]);
    std::iter::once(0).chain(fs.map(f32::to_bits)).chain([texture]).chain([0.0, 0.0, 1.0].map(f32::to_bits)).collect()
}

/// A map in its stored form of one texture shown by no face: two texels side by side, dark and (1,
/// 1/2, 1/4).
fn halves() -> Vec<u32> {
    let texels = [0.0, 0.0, 0.0, 1.0, 0.5, 0.25].map(f32::to_bits);
    [0, 1, 0, 0, 2, 1, 2, 1].into_iter().chain(texels).chain([0]).collect()
}

/// The picture under each of `lights`, their textures those of [`halves`]; `None` where a device
/// does not open here.
fn shown<const N: usize>(g: &BuiltStructure, lights: [Vec<u32>; N]) -> Option<[Vec<[f32; 3]>; N]> {
    let options = Options { builds: Builds::Wait, ..Options::default() };
    let p = compiled(g, &mr_parts::library(), options)?.unwrap_or_else(|e| panic!("{e:?}"));
    let mut p = mr_parts::Fed::with(p, mr_testing::pictured_by_side()).unwrap_or_else(|e| panic!("{e}"));
    mr_parts::set_size(&mut p, [SIDE; 2]).unwrap();
    p.feeder.feed(&mut p.program).unwrap_or_else(|e| panic!("{e}"));
    let mut give = |name: &str, words: Vec<u32>| {
        let element = p.program.input_element(name).unwrap_or_else(|e| panic!("{e}: {:?}", p.program.inputs())).clone();
        p.program.set_input(name, &element, words).unwrap_or_else(|e| panic!("{e}"));
    };
    give(PICTURES, halves());
    Some(lights.map(|light| {
        let element = p.program.input_element(LIGHTS).unwrap_or_else(|e| panic!("{e}")).clone();
        p.program.set_input(LIGHTS, &element, light).unwrap_or_else(|e| panic!("{e}"));
        let out = p.program.next_values().unwrap_or_else(|e| panic!("{e}"));
        let image = out.into_iter().find(|o| o.name == "image").expect("an output image");
        image.words.chunks(3).map(|c| [0, 1, 2].map(|k| f32::from_bits(c[k]))).collect()
    }))
}

/// The light hangs 2 above the block's middle, x = 2.5, facing +z, its texture's dark half towards
/// -x: one half of the picture's columns is as without a light, the other lit by 1, 1/2 and 1/4 of
/// what the light brings without a texture.
#[test]
fn a_texture_of_two_halves_lights_one_side_of_a_block_s_top() {
    let _keep = mr_core::Keep::new();
    let here = over_the_block(true);
    let mut there = here.clone();
    all_on_gpu(&mut there);
    for (on, g) in [("cpu", here), ("gpu", there)] {
        let Some([dark, plain, halves]) = shown(&g, [lamp(0.0, 0), lamp(4.0, 0), lamp(4.0, 1)]) else {
            eprintln!("{on}: no device, skipped");
            continue;
        };
        let mut lit = [0; 2];
        for (i, ((d, p), h)) in dark.iter().zip(&plain).zip(&halves).enumerate() {
            assert!((0..3).all(|k| p[k] > d[k] + 0.01), "{on}: pixel {i} sees no light: {p:?}");
            let side = usize::from(i as u32 % SIDE >= SIDE / 2);
            if h == d {
                continue;
            }
            lit[side] += 1;
            for (k, part) in [1.0, 0.5, 0.25].into_iter().enumerate() {
                let want = d[k] + part * (p[k] - d[k]);
                assert!((h[k] - want).abs() < 1e-5, "{on}: pixel {i}, colour {k}: {}, not {want}", h[k]);
            }
        }
        let half = (SIDE * SIDE / 2) as usize;
        assert!(lit == [0, half] || lit == [half, 0], "{on}: {lit:?} pixels lit to the two sides");
    }
}

/// The code built for `g` with every node on the device; `None` where it does not open here.
fn sources(g: &BuiltStructure) -> Option<Vec<String>> {
    let mut g = g.clone();
    all_on_gpu(&mut g);
    let kept = Arc::new(Mutex::new(vec![]));
    let lib = recorded::recording(mr_parts::library(), &kept, |_| true);
    compiled(&g, &lib, Options { builds: Builds::Wait, ..Options::default() })?.unwrap_or_else(|e| panic!("{e:?}"));
    let mut all = std::mem::take(&mut *kept.lock().unwrap());
    all.sort();
    Some(all)
}

/// `g` with nothing bound to its nodes' lights' textures.
fn unbound(mut g: BuiltStructure) -> BuiltStructure {
    g.edges.retain(|e| e.to.port != "light_textures");
    g
}

#[test]
fn without_the_feature_the_code_compiled_is_that_of_a_structure_binding_none() {
    let _keep = mr_core::Keep::new();
    let reads = |s: &[String]| s.iter().any(|s| s.contains("light_texel"));
    let Some(without) = sources(&over_the_block(false)) else { return eprintln!("no device, skipped") };
    assert!(!without.is_empty() && !reads(&without));
    assert_eq!(Some(without), sources(&unbound(over_the_block(false))));
    assert!(sources(&over_the_block(true)).is_some_and(|s| reads(&s)), "asked, the textures are read");
}

/// The unshadowed shading of the plain program takes no light's texture, and the lit one none where
/// nothing binds them; nor does a medium of the lights' shafts then, behind a shading that does.
#[test]
fn a_view_asking_light_textures_is_refused_where_they_are_not_served() {
    let mut medium = structure("spine-lit-medium");
    medium.edges.retain(|e| (e.to.node.as_str(), e.to.port.as_str()) != ("shafts", "light_textures"));
    for (holding, mut g) in [("a shading of ambient light alone", structure("plain")), ("textures bound to nothing", unbound(structure("spine-lit"))), ("a medium taking none", medium)] {
        set_field(&mut g, "view", "light_textures", Some(1.0));
        let Some(made) = compiled(&g, &mr_parts::library(), Options::default()) else { continue };
        let Err(errors) = made else { panic!("{holding}: a view asking light textures compiled") };
        let named = errors.iter().find(|e| e.why == Why::Unsupported && e.reason.contains("`light_textures`")).unwrap_or_else(|| panic!("{holding}: {errors:?}"));
        eprintln!("{holding}: {}: {}", named.at, named.reason);
    }
}
