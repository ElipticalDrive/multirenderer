//! Another API in the library changes nothing for what does not name it, wherever it is listed: a
//! native one on the system's own device, which no node has code for, is planted first in the
//! list and last, and every answer that rests on an API is as without it.
use mr_core::scoring::Bench;
use mr_core::{BuiltPipeline, Node, Domain, FnDecl, Library, Out, CompiledPipeline, Topology, Write, scoring};
use mr_testing::planted;
use mr_testing::{end, input_instance, instance_of};

/// A node whose code is its own object's alone, so runs in every native API.
fn gives(lib: &Library) -> Node {
    let native = lib.native_apis();
    let give = FnDecl { apis: native, writes: vec![Write::Output { port: 0, how: Out::One }], ..FnDecl::new("give", Domain::Once) };
    Node { functions: vec![give], ..planted::size(&[3, 5], planted::apis(lib)) }
}

/// What a pipeline of an input node, which the system runs, and of `gives` puts out.
fn run(lib: &Library) -> String {
    let mut lib = lib.clone();
    let c = gives(&lib);
    lib.nodes_mut().push(("gives", mr_core::node_maker(move || c.clone())));
    let ty = mr_core::input::stored_types(&lib)[0].0.clone();
    let pipeline = BuiltPipeline {
        instances: vec![instance_of("g", "gives")],
        inputs: vec![input_instance("i", &ty, &[])],
        outputs: vec![("given".into(), end("i")), ("size".into(), end("g.size"))],
        topology: Topology::default(),
        ..Default::default()
    };
    match CompiledPipeline::compile(&pipeline, &lib) {
        Ok(mut p) => format!("{:?}", p.next_stored().map(|all| all.into_iter().map(|o| (o.0, o.1.to_vec())).collect::<Vec<_>>())),
        Err(e) => format!("{e:?}"),
    }
}

/// Every answer resting on an API of `lib`, each with what it is of.
fn answers(lib: &Bench) -> Vec<(&'static str, String)> {
    let placed = |c: &Node| scoring::placements(lib, c).into_iter().map(|p| (p.unit, p.api)).collect::<Vec<_>>();
    let places: Vec<_> = lib.made().parts.iter().map(|p| (p.name, placed(&p.node))).collect();
    vec![
        ("where the system runs", format!("{:?}", lib.system().map(|(a, device)| (a.0, device)))),
        ("the APIs a planted part is written for", format!("{:?}", planted::apis(lib))),
        ("the native API that fuses, opened", format!("{:?}", mr_testing::fusing_backend(lib).err())),
        ("where each node is checked", format!("{places:?}")),
        ("a run of what every native API runs", run(lib)),
        ("each split joined again", format!("{:?}", scoring::split_round_trips(lib))),
        ("each stream read back", format!("{:?}", scoring::way_round_trips(lib))),
    ]
}

#[test]
fn another_native_api_without_code_changes_no_answer_wherever_it_is_listed() {
    let lib = mr_testing::library();
    let without = answers(&lib);
    assert!(without[4].1.starts_with("Ok"), "{}", without[4].1);
    let mut changed = vec![];
    for at in [0, lib.apis().len()] {
        let mut with = lib.clone();
        with.apis_mut().insert(at, mr_testing::another_native(&lib));
        let differ = answers(&with).into_iter().zip(&without).filter(|(now, was)| now != *was);
        changed.extend(differ.map(|(now, was)| format!("listed {at}, {}: {:.300}\n  without it: {:.300}", now.0, now.1, was.1)));
    }
    assert!(changed.is_empty(), "{}", changed.join("\n"));
}

/// One the node has code of its own for is another way to run it: which is said, not chosen.
#[test]
fn a_node_with_code_for_two_native_apis_says_which() {
    let mut lib = mr_parts::library();
    let another = mr_testing::another_native(&lib);
    lib.apis_mut().insert(0, another);
    let c = Node { code: vec![("another", "")], ..gives(&lib) };
    lib.nodes_mut().push(("gives", mr_core::node_maker(move || c.clone())));
    let on = |api: Option<&str>| BuiltPipeline {
        instances: vec![mr_core::pipeline::InstanceSpec { api: api.map(String::from), ..instance_of("g", "gives") }],
        outputs: vec![("size".into(), end("g.size"))],
        ..Default::default()
    };
    let refused = CompiledPipeline::compile(&on(None), &lib).map(|_| ()).expect_err("two fit");
    assert_eq!(refused, [(mr_core::Why::Placement, "g")]);
    CompiledPipeline::compile(&on(Some("another")), &lib).unwrap_or_else(|e| panic!("{e:?}"));
}
