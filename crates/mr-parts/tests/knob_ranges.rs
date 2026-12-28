//! Knob ranges by what declares them (components, the system for every node, the types' input nodes, an edge's timing, gates,
//! the options, worlds): no declaration has two knobs of one name; every declared default lies in its knob's range; a
//! stepped knob states values on its steps (its default, its range's ends, its modes); a range
//! walked in ratio has both ends above 0; and a technique and a reference judging it that state a
//! knob of the same name state the same range, step and spacing (one declaration for both, never
//! two copies drifting apart); and a knob no code reads is told by its component's check.
//! A camera of a view states no knob: what it shows is the view's to say.
use mr_core::{Component, InputKnob, KnobDecl, Meaning, NodeType, Options, Parts, Spacing, Stored, check, meta, model::declared_twice};

mr_core::roles! { out { colour } }

/// What is wrong with the declaration `k`: a default, an end or a mode off its steps, a step
/// below 0, a range walked in ratio with an end at or below 0 (or none to walk).
fn faults(k: &KnobDecl) -> Vec<String> {
    let mut out = vec![];
    let ends = k.range.map_or(vec![], |(low, high)| vec![low, high]);
    for v in [k.default_value()].into_iter().chain(ends).chain(k.modes.iter().map(|m| m.value)) {
        if k.rounded(v) != v {
            out.push(format!("knob {}: {v} lies between its steps of {}", k.name, k.step));
        }
    }
    if k.step.is_nan() || k.step < 0.0 {
        out.push(format!("knob {}: a step of {}", k.name, k.step));
    }
    if k.spacing == Spacing::Logarithmic && !k.range.is_some_and(|(low, _)| low > 0.0) {
        out.push(format!("knob {} is walked in ratio over {:?}: both ends above 0 (else state it in stops)", k.name, k.range));
    }
    out
}

/// The faults are found in planted declarations: an end at or below 0 of a range walked in
/// ratio, none at all, a default or an end between steps; a knob of quarters walked in ratio
/// from 1/4 has none.
#[test]
fn a_planted_knob_off_its_steps_or_spacing_is_refused() {
    let log = KnobDecl { name: "k", default: Some(2.0), range: Some((0.25, 64.0)), spacing: Spacing::Logarithmic, ..KnobDecl::NONE };
    assert!(faults(&KnobDecl { step: 0.25, ..log }).is_empty());
    assert_eq!(faults(&KnobDecl { range: Some((0.0, 64.0)), ..log }).len(), 1);
    assert_eq!(faults(&KnobDecl { range: Some((-1.0, 64.0)), ..log }).len(), 1);
    assert_eq!(faults(&KnobDecl { range: None, ..log }).len(), 1);
    let stepped = KnobDecl { step: 1.0, range: Some((1.0, 64.0)), spacing: Spacing::Linear, ..log };
    assert_eq!(faults(&KnobDecl { default: Some(2.5), ..stepped }).len(), 1);
    assert_eq!(faults(&KnobDecl { range: Some((0.5, 64.0)), ..stepped }).len(), 1);
}

/// Every knob declared by whatever declares one, with what: those of the library
/// ([`meta::knobs`]) and of the worlds.
fn declared() -> Vec<(String, KnobDecl)> {
    let worlds = mr_parts::worlds().into_iter().map(|(n, w)| (format!("world `{n}`"), w.settings.to_vec()));
    let all = meta::knobs(&mr_parts::library()).into_iter().chain(worlds);
    all.flat_map(|(of, knobs)| knobs.into_iter().map(move |k| (of.clone(), k))).collect()
}

/// Nothing is warned of the library and its worlds as they are: every knob states its default and
/// what it does. A world's setting stating no default is warned of, naming both.
#[test]
fn every_knob_states_its_default_and_what_it_does() {
    let lib = mr_parts::library();
    assert_eq!(mr_parts::warned(&lib, &mr_parts::worlds()), Vec::<String>::new());
    let (_, one) = mr_parts::worlds().swap_remove(0);
    let settings = &[KnobDecl { name: "k", default: None, doc: "planted", ..KnobDecl::NONE }];
    let said = mr_parts::warned(&lib, &[("planted", mr_parts::World { settings, ..one })]);
    assert_eq!(said, ["world `planted`: its knob `k` states no default, so it is 0"]);
}

/// No knob has a fault ([`faults`]), whoever declares it, and a range holds its default; the
/// numbers a world states for a small run lie on its settings' steps.
#[test]
fn every_knob_states_values_on_its_steps_and_a_walk_it_can_take() {
    let all = declared();
    for of in ["edge type `camera data`", "edge type `world`", "an asynchronous edge", "a gate", "every node", "the set of compile options", "world `"] {
        assert!(all.iter().any(|(o, k)| o.starts_with(of) && k.range.is_some()), "{of}: no range declared");
    }
    let mut found: Vec<String> = all.iter().flat_map(|(of, k)| faults(k).into_iter().map(move |f| format!("{of}: {f}"))).collect();
    let outside = |k: &KnobDecl| k.range.is_some_and(|(low, high)| !(low < high && (low..=high).contains(&k.default_value())));
    found.extend(all.iter().filter(|(_, k)| outside(k)).map(|(of, k)| format!("{of}: knob {}: {} in {:?}", k.name, k.default_value(), k.range)));
    for (name, w) in mr_parts::worlds() {
        let off = |(n, v): &&(&str, f64)| w.settings.iter().find(|k| k.name == *n).is_none_or(|k| k.rounded(*v) != *v);
        found.extend(w.small.iter().filter(off).map(|(n, v)| format!("world {name}: small at {n} {v}")));
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// Two knobs of one name in one declaration are refused, naming it, whoever declares them; the
/// library and its worlds as they are have none.
#[test]
fn two_knobs_of_one_name_in_one_declaration_are_refused() {
    let k = |default| KnobDecl { name: "k", default: Some(default), ..KnobDecl::NONE };
    let twice = |of: &str| format!("{of} declares two knobs named `k`: the second could never be set");
    assert_eq!(meta::refused(&mr_parts::library()), Vec::<String>::new());
    assert_eq!(mr_parts::refused_worlds(&mr_parts::worlds()), Vec::<String>::new());
    // The planted component's ports first among the types' own declarations, so that its types are read from them.
    let refused = |change: &dyn Fn(&mut Component)| {
        let mut lib = mr_parts::library();
        let mut c = lib.component("pinhole_camera").expect("a camera");
        change(&mut c);
        lib.edges_mut().insert(0, ("planted", c.inputs.clone()));
        lib.components_mut().insert(0, ("planted", mr_core::component_maker(move || c.clone())));
        meta::refused(&lib)
    };
    let said = refused(&|c| c.knobs = vec![k(0.0), k(1.0)]);
    assert!(said.contains(&twice("component `planted`")), "{said:#?}");
    // A stored type's own, and those a type of members states.
    const K: InputKnob = InputKnob {
        knob: KnobDecl { name: "k", ..KnobDecl::NONE },
        apply: |_, _, _| {},
        member: "",
        recompiles: false,
        widens: false,
    };
    let said = refused(&|c| {
        let p = c.inputs.iter_mut().find(|p| p.stored.is_some_and(|s| !s.input_knobs.is_empty())).expect("a view");
        p.stored = p.stored.map(|s| Stored { input_knobs: &[K, K], ..s });
    });
    assert!(said.contains(&twice("edge type `camera data`")), "{said:#?}");
    // One name for two settings of one view: a knob, and a part it requests, a knob of the
    // system or a field of its value.
    let c = mr_parts::library().component("pinhole_camera").expect("a camera");
    let view = c.inputs.into_iter().find(|p| p.stored.is_some_and(|s| !s.input_knobs.is_empty())).expect("a view");
    let part = view.parts.as_ref().expect("parts").stated[0];
    for name in [part, mr_core::of_system::OF_SYSTEM[0].name, view.stored.expect("stored").fields[0].name] {
        let knobs: &'static [InputKnob] = Box::leak(Box::new([InputKnob { knob: KnobDecl { name, ..K.knob }, ..K }]));
        let said = refused(&|c| {
            let p = c.inputs.iter_mut().find(|p| p.ty == view.ty).expect("a view");
            p.stored = p.stored.map(|s| Stored { input_knobs: knobs, ..s });
        });
        let twice = format!("edge type `camera data` declares two knobs named `{name}`: the second could never be set");
        assert!(said.contains(&twice), "{said:#?}");
    }
    let said = refused(&|c| {
        let mut world = mr_core::Port { name: "world", ..(mr_parts::worlds()[0].1.port)(mr_core::PortRole::UNNAMED) };
        world.parts = world.parts.map(|p| Parts { input_knobs: &[K, K], ..p });
        c.inputs.push(world);
    });
    assert!(said.contains(&twice("edge type `world`")), "{said:#?}");
    let (_, one) = mr_parts::worlds().swap_remove(0);
    let settings: &'static [KnobDecl] = Box::leak(Box::new([k(0.0), k(1.0)]));
    assert_eq!(mr_parts::refused_worlds(&[("planted", mr_parts::World { settings, ..one })]), [twice("world `planted`")]);
    // A gate's, an edge timing's and the options' lists are the core's own, held by the same rule.
    let options: Vec<KnobDecl> = Options::KNOBS.iter().map(|o| o.knob).collect();
    for (of, list) in [("a gate", mr_core::gate::KNOBS), ("the options", &options)] {
        assert_eq!(declared_twice(of, list), None);
        assert!(declared_twice(of, list.iter().chain(&list[..1])).is_some_and(|s| s.contains(list[0].name)), "{of}");
    }
}

#[test]
fn references_state_their_techniques_ranges() {
    let lib = mr_parts::library();
    let made: Vec<_> = lib.components().iter().filter_map(|(n, _)| lib.component(n).map(|c| (*n, c))).collect();
    let mut compared = 0;
    for (name, c) in made.iter().filter(|(_, c)| meta::meaning(&lib, c) != Some(Meaning::Reference)) {
        for r in check::references_of(&lib, c) {
            let rc = &made.iter().find(|m| m.0 == r).expect("a reference made").1;
            for k in &c.knobs {
                let Some(rk) = rc.knobs.iter().find(|rk| rk.name == k.name) else { continue };
                compared += 1;
                assert_eq!((k.range, k.step, k.spacing), (rk.range, rk.step, rk.spacing), "{name} and its reference {r} state knob {}'s range apart", k.name);
            }
        }
    }
    assert!(compared > 0, "no knob shared with a reference");
}

/// What a view shows is said by the view alone, so that it holds whatever camera reads it: no
/// component (technique or reference) of a node type whose every component gives a camera declares a
/// knob. A camera only some components of a type give ([`NodeType::output_roles`]) is that of the rays a
/// technique casts, beside what its type gives: how it casts them is the technique's to say.
#[test]
fn no_camera_of_a_view_declares_a_knob() {
    let lib = mr_parts::library();
    let camera = lib.component("pinhole_camera").expect("a camera").outputs[0].ty;
    let given = meta::meanings(&lib).into_iter().filter(|(_, c, m)| {
        let of_view = |t: &NodeType| t.outputs.iter().any(|o| o.edge.ty == camera);
        matches!(m, Some(Meaning::Compared | Meaning::Reference)) && meta::type_of(&lib, c).is_some_and(|(_, t)| of_view(&t))
    });
    let cameras: Vec<_> = given.map(|(n, c, _)| (n, c.knobs.iter().map(|k| k.name).collect::<Vec<_>>())).collect();
    assert!(cameras.len() > 1, "{cameras:?}");
    let stating: Vec<_> = cameras.iter().filter(|(_, knobs)| !knobs.is_empty()).collect();
    assert!(stating.is_empty(), "cameras stating knobs, the view's to say: {stating:?}");
}

/// A component's check tells of a knob no code of it reads, naming the component, the knob and what
/// fed its inputs, and fails nothing; of a knob of cost alone, read and changing no result, which its
/// reference does not state, it tells nothing. A knob the reference states too, read and heeded by
/// the reference alone, is told as ignored; heeded by neither, as shown by no input.
#[test]
fn a_knob_no_code_reads_is_told_and_one_of_cost_alone_is_not() {
    const REFERENCE: &str = "sobel_reference";
    const PLANTED: &str = "planted_outline";
    const PASSES: KnobDecl = KnobDecl { name: "passes", default: Some(1.0), doc: "planted", range: Some((1.0, 3.0)), step: 1.0, ..KnobDecl::NONE };
    let lib = mr_parts::library();
    let r = lib.component(REFERENCE).unwrap();
    // How the reference's maker is given its knobs: as they are, and with `strength` read but at
    // its default.
    type Given = fn(&mr_core::Knobs) -> mr_core::Knobs;
    let heeding: Given = |k| k.clone();
    let ignoring: Given = |k| {
        k.get("strength");
        let values = k.values.iter().map(|&(n, v)| (n, if n == "strength" { 1.0 } else { v })).collect();
        mr_core::Knobs { values, ..k.clone() }
    };
    let made = |given: Given, passes: Option<fn(&mr_core::Knobs) -> usize>, technique: bool| {
        let r = r.clone();
        mr_core::component_maker(move || {
            let of = r.clone();
            let new = mr_core::node_maker(move |k| {
                let times = passes.map_or(1, |p| p(k));
                // Its work done `times` over, the last time's output given: what its knob costs.
                mr_testing::around::around((of.new)(&given(k)), move |inner, function, io| {
                    for _ in 1..times {
                        inner.call(function, io);
                        io.take_written(Out::colour).expect("the output written");
                    }
                    inner.call(function, io);
                })
            });
            let mut c = Component { new, ..r.clone() };
            c.knobs.extend(passes.map(|_| PASSES));
            if technique {
                (c.meta, c.tested, c.known) = (&[], Some(REFERENCE), mr_core::known_maker(Vec::new));
            }
            c
        })
    };
    let told = |reference: Given, given: Given, passes: Option<fn(&mr_core::Knobs) -> usize>| {
        let mut lib = lib.clone();
        mr_testing::remade(&mut lib, REFERENCE, made(reference, None, false));
        lib.components_mut().push((PLANTED, made(given, passes, true)));
        let scores = check::check(&lib, PLANTED, &check::Sampling { seeds: vec![1], frames: 2, ways: 4 });
        let judged = mr_core::guard::Records::default().judge(&lib, &scores);
        assert!(scores.iter().all(|s| s.outcome.is_ok()), "{scores:#?}");
        assert!(passes.is_none() || scores.iter().any(|s| s.modes.contains(&("passes", "highest"))), "{scores:#?}");
        // (One ignoring the knob is off its reference at the ends too: scores that fail.)
        let unshown = mr_core::guard::failures(&judged).into_iter().filter(|f| f.starts_with(mr_core::guard::NOT_SHOWN));
        let said: Vec<String> = unshown.chain(mr_core::guard::declared(&judged)).collect();
        println!("{said:#?}");
        said
    };
    let holds = |said: Vec<String>, names: &[&str]| assert!(said.len() == 1 && names.iter().all(|n| said[0].contains(n)), "{said:#?}");
    assert_eq!(told(heeding, heeding, None), Vec::<String>::new());
    holds(told(heeding, heeding, Some(|_| 1)), &[mr_core::guard::UNREAD, "`planted_outline` declares knob `passes`", "colour by "]);
    assert_eq!(told(heeding, heeding, Some(|k| k.get("passes") as usize)), Vec::<String>::new());
    holds(told(heeding, ignoring, None), &[mr_core::guard::IGNORED, "`planted_outline` declares knob `strength` and ignores it", "colour by ", "`sobel_reference` does not"]);
    holds(told(ignoring, ignoring, None), &[mr_core::guard::NOT_SHOWN, "`planted_outline`'s check do not show knob `strength`", "colour by "]);
}

/// A source of a world runs in a part of its own, its values read asynchronously by what probes its
/// type's contract: the knobs its code reads there count as read, and one it does not read is told.
#[test]
fn a_knob_read_in_a_producer_is_read() {
    const UNUSED: KnobDecl = KnobDecl { name: "unused", default: Some(0.0), doc: "planted", ..KnobDecl::NONE };
    for source in ["picked_changes", "random_changes", "passing_cells", "stated_cells"] {
        let mut lib = mr_parts::library();
        let mut c = lib.component(source).unwrap();
        c.knobs.push(UNUSED);
        mr_testing::remade(&mut lib, source, mr_core::component_maker(move || c.clone()));
        let scores = check::check(&lib, source, &check::Sampling { seeds: vec![1], frames: 2, ways: 4 });
        assert!(scores.iter().all(|s| s.outcome.is_ok()), "{scores:#?}");
        let told: Vec<&str> = scores.iter().flat_map(|s| &s.shows).filter(|s| s.shown == check::shows::Shown::Unread).map(|s| s.name).collect();
        assert_eq!(told, ["unused"], "{source}");
    }
}
