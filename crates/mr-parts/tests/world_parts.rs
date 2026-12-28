//! The world is one input node of a structure, its parts given where a node reads them: in a
//! shipped structure, a part no node reads (lighting where the view requests none, pictures
//! without textures) is no input of the program, so it is neither fed, stored nor bound.
use mr_core::{BuiltStructure, Program};
use mr_testing::{sized, structure, set_field};

/// The inputs a program of `g` is fed.
fn inputs(g: &BuiltStructure) -> Vec<String> {
    let lib = mr_parts::library();
    let p = Program::compile(g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    p.inputs().into_iter().map(|(n, _)| n).collect()
}

/// Neither is it fed what only the nodes read that lighting alone reads: those finding the share of
/// each light, how open the sky is and the light arriving from other surfaces.
#[test]
fn a_structure_reading_no_lighting_is_fed_none() {
    let lit = structure("spine");
    let mut unlit = lit.clone();
    set_field(&mut unlit, "view", "lighting", Some(0.0));
    assert_ne!(lit, unlit);
    let (lit, unlit) = (inputs(&lit), inputs(&unlit));
    assert!(lit.iter().any(|n| n == "world.lighting.sky"), "{lit:?}");
    assert!(unlit.iter().all(|n| !n.starts_with("world.lighting")), "{unlit:?}");
    assert!(unlit.iter().any(|n| n == "world.geometry") && unlit.iter().any(|n| n == "world.materials.colours"), "{unlit:?}");
}

#[test]
fn a_structure_without_textures_holds_no_pictures() {
    let textured = structure("textured.rs");
    let mut plain = textured.clone();
    set_field(&mut plain, "view", "textures", None);
    assert_ne!(textured, plain);
    let (textured, plain) = (inputs(&textured), inputs(&plain));
    assert!(textured.iter().any(|n| n == "world.materials.pictures"), "{textured:?}");
    assert!(plain.iter().all(|n| n != "world.materials.pictures"), "{plain:?}");
    let spine = inputs(&structure("spine"));
    assert!(spine.iter().all(|n| !n.contains("pictures")), "{spine:?}");
}

/// What [`shown`] gives: the frame, or why it failed; and what is warned.
type Shown = (Result<Vec<u32>, mr_core::Failure>, Vec<(String, String)>);

/// The frame of `g` given the world whose member `input` is as `change` makes it.
fn shown(g: &BuiltStructure, input: &str, change: impl Fn(&mut Vec<u32>)) -> Shown {
    let mut p = Program::compile(g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut changed = false;
    for (name, element, mut words) in sized(g, [16, 12]) {
        if name == input {
            changed = true;
            change(&mut words);
        }
        // One that fails the program is seen in its frame.
        let _ = p.set_input(&name, &element, words);
    }
    assert!(changed, "no input `{input}`");
    let frame = p.settled_values().map(|o| o[0].words.to_vec());
    (frame, p.warned())
}

const PICTURES: &str = "world.materials.pictures";
const LIGHTS: &str = "world.lighting.lights";

/// Every material's side `side` of the textures stored as `words` names texture `named` (from 1 on,
/// 0 none), at the corners 0: the table of the sides, as the type lays it out, a word how many
/// materials and per side ten, the first the name.
fn name_on(words: &mut [u32], side: usize, named: u32) {
    const SIDE: usize = 10;
    let materials = words[0] as usize;
    for m in 0..materials {
        words[1 + SIDE * (6 * m + side)..][..SIDE].copy_from_slice(&[named, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
}

/// Where the first texel of the map stands in the textures stored as `words`: after the sides, how
/// many textures and each one's place, and the map's size.
fn first_texel(words: &[u32]) -> usize {
    let count = 1 + 60 * words[0] as usize;
    count + 1 + 4 * words[count] as usize + 2
}

/// A world whose data is broken: the reader that cannot go on fails the frame, named with its input
/// and what is wrong; one that can says so, and shows what it says it goes on with.
#[test]
fn broken_data_is_said_by_what_reads_it() {
    let textured = structure("textured.rs");
    // The member broken, who reads it, what is said, and how it is broken.
    type Broken<'a> = (&'a str, &'a str, &'a str, &'a dyn Fn(&mut Vec<u32>));
    let stops: [Broken; 6] = [
        ("world.geometry", "store", "material 70000", &|w| w[3] = 70000),
        ("world.geometry", "store", "is set twice", &|w| w.extend_from_within(..4)),
        ("world.materials.colours", "shade", "`g` of item 0 is NaN", &|w| w[1] = f32::NAN.to_bits()),
        (LIGHTS, "shade", "light 0 is of kind 9", &|w| w[0] = 9),
        (PICTURES, "shade", "words end before", &|w| w.truncate(w.len() / 2)),
        (PICTURES, "shade", "texel 0 of the map", &|w| { let at = first_texel(w); w[at] = f32::INFINITY.to_bits() }),
    ];
    for (input, node, said, change) in stops {
        let (frame, _) = shown(&textured, input, change);
        let f = frame.expect_err(said);
        assert!(f.at == node && f.reason.starts_with("refused: ") && f.reason.contains(input) && f.reason.contains(said), "{f}");
    }
    let none_there = shown(&textured, PICTURES, |w| name_on(w, 2, 0));
    let (frame, warned) = shown(&textured, PICTURES, |w| name_on(w, 2, 99));
    assert_eq!(frame, none_there.0, "the colour in place of a texture not there");
    assert!(warned.len() == 1 && warned[0].0 == "shade" && warned[0].1.contains("names texture 98 of"), "{warned:?}");
    assert_eq!(none_there.1, []);
}

/// A light naming a texture the map has not shines alike every way, and its reader says so
/// whichever of the two came first.
#[test]
fn a_light_naming_a_texture_that_is_not_there_is_said() {
    let mut g = structure("spine");
    set_field(&mut g, "view", "light_textures", Some(1.0));
    let light = |texture: u32| move |w: &mut Vec<u32>| {
        const WORDS: usize = 19;
        let l = w.chunks_mut(WORDS).find(|l| l[0] != 3).expect("a light with a direction");
        l[15] = texture;
        l[16..19].copy_from_slice(&[0.0f32, 1.0, 0.0].map(f32::to_bits));
    };
    let (plain, warned) = shown(&g, LIGHTS, light(0));
    assert_eq!(warned, []);
    let (frame, warned) = shown(&g, LIGHTS, light(1000));
    assert_eq!(frame, plain);
    assert!(warned.iter().any(|(n, w)| n == "shade" && w.contains("names texture 999 of")), "{warned:?}");
}

/// A world lacking what a requested feature needs is said by its reader, which goes on with what it
/// says; one holding more than is read is given without it, and nothing is said.
#[test]
fn a_world_lacking_what_is_requested_is_said_and_one_with_more_is_not() {
    let textured = structure("textured.rs");
    let mut plain = textured.clone();
    set_field(&mut plain, "view", "textures", None);
    let (frame, warned) = shown(&textured, PICTURES, |w| *w = vec![0; 5]);
    let without = shown(&plain, "world.geometry", |_| {});
    assert_eq!(frame, without.0, "each material's colour");
    assert!(warned.len() == 1 && warned[0].0 == "shade" && warned[0].1.contains("maps no texture"), "{warned:?}");
    let (frame, warned) = shown(&textured, LIGHTS, Vec::clear);
    assert!(frame.is_ok() && warned.len() == 1 && warned[0].1.contains("it holds nothing"), "{warned:?}");
    // The world of textures, given to a view asking for none.
    let program = Program::compile(&plain, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut fed = mr_parts::Fed::with(program, mr_testing::pictured_by_side()).unwrap();
    mr_parts::set_size(&mut fed, [16, 12]).unwrap();
    assert!(!fed.frame().unwrap()[0].words.is_empty());
    assert_eq!(fed.warned(), []);
}

/// A view looking at its own eye has no direction: said as the frame begins, when all its fields
/// are set, not at one of them on the way to another place.
#[test]
fn a_view_is_looked_at_once_all_its_fields_are_set() {
    let g = structure("spine");
    let mut p = Program::compile(&g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}"));
    for (name, element, words) in sized(&g, [16, 12]) {
        p.set_input(&name, &element, words).unwrap();
    }
    let mut at = |fields: [(&str, f64); 6]| {
        fields.iter().for_each(|(f, v)| p.set_input_field("view", f, *v).unwrap());
        p.next_values().map(|_| ())
    };
    at([("x", 1.0), ("y", 2.0), ("z", 3.0), ("tx", 5.0), ("ty", 6.0), ("tz", 7.0)]).unwrap();
    at([("x", 5.0), ("y", 6.0), ("z", 7.0), ("tx", 1.0), ("ty", 2.0), ("tz", 3.0)]).unwrap();
    let f = at([("x", 1.0), ("y", 2.0), ("z", 3.0), ("tx", 1.0), ("ty", 2.0), ("tz", 3.0)]).unwrap_err();
    assert!(f.reason.starts_with("refused: ") && f.reason.contains("is the eye itself"), "{f}");
}
