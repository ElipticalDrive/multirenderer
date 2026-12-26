//! The world is one input node of a structure, its parts given where a node reads them: in a
//! shipped structure, a part no node reads (lighting where the view requests none, pictures
//! without textures) is no input of the program, so it is neither fed, stored nor bound.
use mr_core::{BuiltStructure, Program};
use mr_testing::{structure, set_field};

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
    for name in ["spine", "spine-lit"] {
        let lit = structure(name);
        let mut unlit = lit.clone();
        set_field(&mut unlit, "view", "lighting", Some(0.0));
        assert_ne!(lit, unlit);
        let (lit, unlit) = (inputs(&lit), inputs(&unlit));
        assert!(lit.iter().any(|n| n == "world.lighting.sky"), "{name}: {lit:?}");
        assert!(unlit.iter().all(|n| !n.starts_with("world.lighting")), "{name}: {unlit:?}");
        assert!(unlit.iter().any(|n| n == "world.geometry") && unlit.iter().any(|n| n == "world.materials.colours"), "{name}: {unlit:?}");
    }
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
