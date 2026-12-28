//! Inputs and outputs named by their roles: where a node lists an input among the others says
//! nothing, in what it declares or in its node instances' own code.
use mr_core::{Access, Node, InputRole, Options, CompiledPipeline, Why, node_maker};
use mr_testing::{link, instance_of, ports::reverse_inputs, remade, show, pipeline};

mr_core::roles! { in { absent } }

/// The nodes whose inputs are listed in reverse: a technique, its reference, and what takes
/// their picture.
const REVERSED: [&str; 3] = ["lit_shade", "lit_reference", "tone_curve"];

/// The words of a small picture of surfaces letting light through, shaded by `shading` and taken along
/// a curve, its functions fused or not (`fuse`), the inputs of `reversed` listed in reverse.
fn picture(shading: &str, fuse: bool, reversed: &[&'static str]) -> Vec<u32> {
    let mut lib = mr_parts::library();
    for name in reversed {
        let c = lib.node(name).unwrap_or_else(|| panic!("no node `{name}`"));
        remade(&mut lib, name, node_maker(move || {
            let mut c: Node = c.clone();
            reverse_inputs(&mut c);
            c
        }));
    }
    let mut g = pipeline(&format!("spine-transparency shade={shading}"));
    g.instances.push(instance_of("tone", "tone_curve"));
    g.edges.extend([link("shade.colour", "tone.colour"), link("view", "tone.view")]);
    g.outputs.clear();
    show(&mut g, "image", "tone.colour");
    let options = Options { fuse, ..Options::default() };
    let p = CompiledPipeline::compile_with(&g, &lib, options).unwrap_or_else(|e| panic!("{reversed:?}: {}", mr_core::compile::said(&e)));
    let mut p = mr_testing::running(p);
    mr_parts::set_size(&mut p, [48, 30]).unwrap();
    let out = mr_testing::first_settled(&mut p);
    out.into_iter().find(|o| o.name == "image").expect("image").words.to_vec()
}

/// Each shading, and the curve after it, shows the same picture with its inputs listed in reverse:
/// by its nodes' own code, and by the code built together.
#[test]
fn the_order_inputs_are_listed_in_says_nothing() {
    let _keep = mr_core::Keep::new();
    for shading in &REVERSED[..2] {
        for fuse in [false, true] {
            let as_listed = picture(shading, fuse, &[]);
            assert!(as_listed.iter().any(|&w| w != as_listed[0]), "{shading}, fused {fuse}: the picture shows something");
            assert!(picture(shading, fuse, &REVERSED) == as_listed, "{shading}, fused {fuse}: another picture, the inputs reversed");
        }
    }
}

/// A node whose function reads by a role it gave no input is refused where a pipeline is compiled
/// with it, naming it, its function and the role, before anything is made of it.
#[test]
fn a_pipeline_with_a_role_without_an_input_is_refused_by_name() {
    let mut lib = mr_parts::library();
    let c = lib.node("tone_curve").expect("listed");
    remade(&mut lib, "tone_curve", node_maker(move || {
        let mut c: Node = c.clone();
        c.functions[0].reads.push(In::absent.read(Access::AtAny));
        c
    }));
    let mut g = pipeline("spine");
    g.instances.push(instance_of("tone", "tone_curve"));
    g.edges.extend([link("shade.colour", "tone.colour"), link("view", "tone.view")]);
    show(&mut g, "toned", "tone.colour");
    let refused = CompiledPipeline::compile_with(&g, &lib, Options::default()).err().expect("refused");
    let said = refused.iter().find(|r| **r == (Why::Part, "tone")).unwrap_or_else(|| panic!("{refused:?}")).reason.clone();
    assert!(["`tone_curve`", "`toned`", "the role `absent`"].iter().all(|n| said.contains(n)), "{said}");
}
