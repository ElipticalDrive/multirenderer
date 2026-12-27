//! Inputs and outputs named by their roles: where a component lists an input among the others says
//! nothing, in what it declares or in its nodes' own code.
use mr_core::{Access, Builds, Component, InputRole, Options, Program, Why, component_maker};
use mr_testing::{link, node_of, ports::reverse_inputs, remade, show, structure};

mr_core::roles! { in { absent } }

/// The components whose inputs are listed in reverse: a technique, its reference, and what takes
/// their picture.
const REVERSED: [&str; 3] = ["lit_shade", "lit_reference", "tone_curve"];

/// The words of a small picture of surfaces letting light through, shaded by `shading` and taken along
/// a curve, its builds made as `builds` says, the inputs of `reversed` listed in reverse.
fn picture(shading: &str, builds: Builds, reversed: &[&'static str]) -> Vec<u32> {
    let mut lib = mr_parts::library();
    for name in reversed {
        let c = lib.component(name).unwrap_or_else(|| panic!("no component `{name}`"));
        remade(&mut lib, name, component_maker(move || {
            let mut c: Component = c.clone();
            reverse_inputs(&mut c);
            c
        }));
    }
    let mut g = structure(&format!("spine-transparency shade={shading}"));
    g.nodes.push(node_of("tone", "tone_curve"));
    g.edges.extend([link("shade.colour", "tone.colour"), link("view", "tone.view")]);
    g.outputs.clear();
    show(&mut g, "image", "tone.colour");
    let options = Options { builds, ..Options::default() };
    let p = Program::compile_with(&g, &lib, options).unwrap_or_else(|e| panic!("{reversed:?}: {}", mr_core::compile::said(&e)));
    let mut p = mr_testing::fed(p);
    mr_parts::set_size(&mut p, [48, 30]).unwrap();
    let out = mr_testing::first_settled(&mut p);
    out.into_iter().find(|o| o.name == "image").expect("image").words.to_vec()
}

/// Each shading, and the curve after it, shows the same picture with its inputs listed in reverse:
/// by its nodes' own code, before anything is built, and by the code built together.
#[test]
fn the_order_inputs_are_listed_in_says_nothing() {
    let _keep = mr_core::Keep::new();
    for shading in &REVERSED[..2] {
        for builds in [Builds::Background, Builds::Wait] {
            let as_listed = picture(shading, builds, &[]);
            assert!(as_listed.iter().any(|&w| w != as_listed[0]), "{shading}, {builds:?}: the picture shows something");
            assert!(picture(shading, builds, &REVERSED) == as_listed, "{shading}, {builds:?}: another picture, the inputs reversed");
        }
    }
}

/// A component whose function reads by a role it gave no input is refused where a program is compiled
/// with it, naming it, its function and the role, before anything is made of it.
#[test]
fn a_program_with_a_role_without_an_input_is_refused_by_name() {
    let mut lib = mr_parts::library();
    let c = lib.component("tone_curve").expect("listed");
    remade(&mut lib, "tone_curve", component_maker(move || {
        let mut c: Component = c.clone();
        c.functions[0].reads.push(In::absent.read(Access::AtAny));
        c
    }));
    let mut g = structure("spine");
    g.nodes.push(node_of("tone", "tone_curve"));
    g.edges.extend([link("shade.colour", "tone.colour"), link("view", "tone.view")]);
    show(&mut g, "toned", "tone.colour");
    let refused = Program::compile_with(&g, &lib, Options::default()).err().expect("refused");
    let said = refused.iter().find(|r| **r == (Why::Part, "tone")).unwrap_or_else(|| panic!("{refused:?}")).reason.clone();
    assert!(["`tone_curve`", "`toned`", "the role `absent`"].iter().all(|n| said.contains(n)), "{said}");
}
