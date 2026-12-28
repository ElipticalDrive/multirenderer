//! The contract of every kind of thing the library, its worlds and its pipelines are made of: the
//! table, a [`ThingKind`] each, and the three tests that hold it (`mr_testing::kinds`). What a kind
//! promises stands here, or in the type declaring one; `scripts/contract.py KIND` prints it, and
//! `scripts/contract.py --unheld` what nothing holds. The planted faults are declarations of one
//! made-up node type, no library part.
use std::any::TypeId;

use mr_core::known::{self, Expect, KnownRun, Known};
use mr_core::{
    Access, ApiDecl, ApiFacts, Case, CheckedBy, Combine, Node, Covers, Departs, Domain,
    DynInstance, EdgeOf, Feature, FnDecl, InputOf, InputRole, Io, Keeps, KnobDecl, Library, Loss,
    MakeNodeType, Meaning, MetaField, MetaValue, Mode, Need, NodeType, Options, OutputOf,
    OutputRole, OwnFacts, Parts, Port, Rank, Read, Region, Shape, Stored, Takes, TypePart, Value,
    Write, node_maker, guard, meta, instance_maker, variant,
};
use mr_parts::World;
use mr_testing::gated;
use mr_testing::kinds::{By::*, Held::*, ThingKind, Seen, Thing, When::*, astray, blind, broken, homeless, rule, says};

mr_core::roles! { in { a, b } out { out } }

/// The table: every kind of the library, its worlds and its pipelines.
const KINDS: &[ThingKind] = &[
    LIBRARY, NODE, REFERENCE, KNOWN_ANSWER, KNOB, EDGE_TYPE, GENERATOR, PROBE, NODE_TYPE, FEATURE, API, WORLD, OPTION, UNIT, PIPELINE_CODE,
    PIPELINE, EDGE, GATE, RECORD,
];

#[test]
fn everything_keeps_its_kinds_contract() {
    let broken = broken(KINDS, &Seen::shipped());
    assert!(broken.is_empty(), "{broken:#?}");
}

#[test]
fn every_holder_catches_its_planted_fault() {
    let blind = blind(KINDS);
    assert!(blind.is_empty(), "{blind:#?}");
}

/// Also that whatever the library's directories and the core's model hold is of one kind.
#[test]
fn the_table_points_at_what_exists() {
    let astray = [astray(KINDS), homeless(KINDS)].concat();
    assert!(astray.is_empty(), "{astray:#?}");
}

/// What points at nothing is found: a type, a function, tests not there or not run, a rule, words of
/// the build, a promise said twice over or not at all, and a part named.
#[test]
fn a_table_pointing_at_nothing_is_found() {
    let part: &'static str = mr_parts::PARTS[0].name;
    let refusal = Refusal { when: Listed, by: "mr_core::meta::absent", ask: refused, planted: || passing(|_| {}), said: "" };
    let promises = vec![
        rule("no such", Author, Review),
        says("a", Author, Type("mr_core::Node::absent")),
        says("b", Author, Test("binding::absent")),
        says("c", Author, Test("binding::wanted")),
        says("d", Author, Build("absent words")),
        says("f", Author, Procedure("nodes/absent")),
        says("e", Author, refusal),
        says("e", Author, Review),
        says("", Author, Review),
        says(part, Author, Review),
    ];
    let kind = ThingKind { name: "planted", ty: "mr_core::Absent", dir: "", made_of: &[], all: |_| vec![], promises: promises.leak() };
    let found = astray(std::slice::from_ref(&kind));
    let part = format!("names the part `{part}`");
    let wanted = [
        "no type `mr_core::Absent`", "no rule `no such`", "a: no `mr_core::Node::absent`", "b: no test", "c: no test", "d: the build says no",
        "f: no `nodes/absent`",
        "e: no `mr_core::meta::absent`", "e: promised twice", "is said by a rule or in words", &part,
    ];
    let missed: Vec<_> = wanted.iter().filter(|w| !found.iter().any(|f| f.contains(**w))).collect();
    assert!(missed.is_empty() && found.len() == wanted.len(), "{missed:?} of {found:#?}");
    assert_eq!(broken(&[kind], &passing(|_| {})), ["planted: nothing of the kind is found"]);
}

const LIBRARY: ThingKind = ThingKind {
    name: "library",
    ty: "mr_core::Library",
    dir: "",
    made_of: &["Made", "MadeNode", "Code"],
    all: |seen| vec![Thing::new("shipped", seen.library.clone())],
    promises: &[
        says("it is refused nothing, and every check of its nodes can be fed", Author, Walk {
            ask: |seen, _| {
                let all = [refused(seen), unfed(seen), refused_worlds(seen)].concat();
                kept(all.is_empty(), all.join("; "))
            },
            planted: || (passing(|c| c.meta = &[("sort", "odd")]), Thing::new("planted", ())),
        }),
        says("it warns of nothing", Author, Walk {
            ask: |seen, _| {
                let all = mr_parts::warned(&seen.library, &seen.worlds);
                kept(all.is_empty(), all.join("; "))
            },
            planted: || (passing(|c| c.knobs = vec![KnobDecl { name: "size", ..KnobDecl::NONE }]), Thing::new("planted", ())),
        }),
        rule("T4", Core, Test("binding::no_part_named_outside_itself")),
        rule("D1", Core, Test("binding::the_core_names_no_device")),
    ],
};

const NODE: ThingKind = ThingKind {
    name: "node",
    ty: "mr_core::Node",
    dir: "",
    made_of: &[
        "FnDecl", "Shape", "KnobShape", "Samplings", "StatedSteps", "OwnFacts", "DynInstance", "AsAny", "Io", "InstanceRef", "Group",
        "Choices", "AtRun", "No", "On", "Off", "Signature", "Formed", "Chooses", "HoldsParts", "Timer", "Anew", "GivenSoFar",
        "Nearest", "Unique", "Combined", "Emitted", "InGrid",
        "Defined", "Held", "OpenCalls", "FileDecl", "File", "Bytes", "Host",
    ],
    all: nodes,
    promises: &[
        says("its name is its directory's, in lower snake case", Author, Build("a name is lower snake case (it becomes a module)")),
        says("its JSON names one test procedure, of its own node type", Author, Build("is of the node type {type}")),
        says("it states a node type the library declares", Author, Refusal {
            when: Listed, by: "mr_core::meta::misfit_in_type", ask: refused, said: "states no node type the library declares",
            planted: || passing(|c| c.is = Some(TypeId::of::<u8>())),
        }),
        rule("Q9", Author, Refusal {
            when: Listed, by: "mr_core::model::made::fit", ask: refused, said: "its metadata does not fit the fields of its node type",
            planted: || passing(|c| c.meta = &[("sort", "odd")]),
        }),
        rule("Q9", Author, Refusal {
            when: Listed, by: "mr_core::model::made::means", ask: refused, said: "it is the one or compared with the other",
            planted: || library(vec![Node { tested: Some("two"), ..reference() }, reference()], passes, vec![]),
        }),
        rule("Q9", Author, Refusal {
            when: Listed, by: "mr_core::meta::reference_misfit", ask: refused, said: "names as its reference `two`, which is no reference",
            planted: || library(vec![Node { tested: Some("two"), ..passer() }, passer()], passes, vec![]),
        }),
        rule("Q9", Author, Refusal {
            when: Listed, by: "mr_core::meta::reference_misfit", ask: refused, said: "which requires the input `more` (",
            planted: || {
                let more = || {
                    let mut c = reference();
                    c.inputs.push(Port { need: Need::Always, name: "more", ..c.inputs[0].clone() });
                    c
                };
                let ty = || NodeType { input_roles: vec![InputOf::new("more", EdgeOf::of::<u32>())], ..passes() };
                library(vec![Node { tested: Some("two"), ..passer() }, more()], ty, vec![])
            },
        }),
        rule("Q8", Author, Refusal {
            when: Listed, by: "mr_core::meta::port_misfit", ask: refused, said: "is none its type names",
            planted: || passing(|c| c.inputs[0].name = "other"),
        }),
        rule("Q8", Author, Type("mr_core::Port::need")),
        rule("Q8", Author, Refusal {
            when: Listed, by: "mr_core::meta::port_misfit", ask: refused, said: "which its type requires of every node",
            planted: || passing(|c| c.inputs[0].need = Need::Optional),
        }),
        rule("Q8", Author, Refusal {
            when: Listed, by: "mr_core::meta::port_misfit", ask: refused, said: "of its type 0 times, not once",
            planted: || passing(|c| c.outputs.clear()),
        }),
        rule("Q8", Author, Type("mr_core::Role")),
        rule("Q8", Core, Test("input_kinds::a_role_has_the_edge_type_its_type_gives_it")),
        rule("Q8", Core, Test("input_kinds::an_edge_waits_for_a_node_having_an_input_of_its_role")),
        rule("Q8", Core, Test("lists::a_node_taking_fewer_of_a_role_reads_the_first_of_the_list")),
        rule("Q8", Author, Test("lists::members_are_compared_in_the_order_of_the_list")),
        rule("Q8", Core, Test("input_kinds::an_input_its_reference_lacks_is_fed_and_one_its_reference_requires_is_had")),
        rule("Q8", Core, Test("input_kinds::an_output_no_reference_gives_is_compared_with_nothing_and_said")),
        rule("N1", Author, Type("mr_core::DynInstance")),
        rule("N1", Core, Test("schedule::a_node_is_called_at_its_interval_with_nothing_new")),
        rule("N2", Author, Review),
        rule("N3", Core, Type("mr_core::Io")),
        rule("N5", Core, Test("added_parts::adding_parts_touches_only_their_files")),
        rule("N5", Author, Test("binding::no_part_named_outside_itself")),
        rule("N6", Author, Type("mr_core::FnDecl")),
        rule("N6", Author, Test("state_reads::every_node_of_the_library_declares_the_state_it_reads")),
        says("a function changes no state it does not declare it writes", Author, Test("references::a_function_changes_no_state_it_does_not_declare")),
        rule("N6", Author, Refusal {
            when: Listed, by: "mr_core::compile::node_instances::check_declaration", ask: refused, said: "is written by 2 functions, not one",
            planted: || passing(|c| c.functions.push(FnDecl { name: "again", ..c.functions[0].clone() })),
        }),
        says("a function reads and writes ports there are", Author, Refusal {
            when: Listed, by: "mr_core::compile::node_instances::check_declaration", ask: refused, said: "reads input 5, which does not exist",
            planted: || passing(|c| c.functions[0].reads = vec![Read::Input { input: 5, how: Access::AtAny }]),
        }),
        says("a function over the items of an input reads it", Author, Refusal {
            when: Listed, by: "mr_core::compile::node_instances::check_declaration", ask: refused, said: "runs over the items of input 0 without reading it",
            planted: || passing(|c| (c.functions[0].domain, c.functions[0].reads) = (In::a.items(), vec![])),
        }),
        rule("N7", Author, Type("mr_core::Out::Scatter")),
        rule("N7", Author, Refusal {
            when: Listed, by: "mr_core::compile::node_instances::check_declaration", ask: refused, said: "which runs such a function several times per call",
            planted: || {
                const ONE: &Shape = &Shape::new("one", |_| [1, 1]);
                let writes = vec![Out::out.write(mr_core::Out::Scatter(Combine::Nearest)), Write::State];
                running(ApiFacts { repeats: &[Combine::Nearest], ..FACTS }, |c| {
                    c.functions[0].writes = writes;
                    c.outputs[0].extent = Some(In::a.extent(ONE));
                })
            },
        }),
        rule("N7", Author, Refusal {
            when: Listed, by: "mr_core::compile::node_instances::check_declaration", ask: refused, said: "runs once a run and has no index",
            planted: || passing(|c| c.functions[0].reads = vec![In::a.read(Access::AtOwn)]),
        }),
        rule("N6", Author, Refusal {
            when: Listed, by: "mr_core::compile::node_instances::band", ask: refused, said: "which has no order of calls to band",
            planted: || passing(|c| c.functions[0].band = 2),
        }),
        rule("N6", Author, Refusal {
            when: Listed, by: "mr_core::compile::node_instances::band", ask: refused, said: "runs bands of at most",
            planted: || running(ApiFacts { band: 4, ..FACTS }, |c| (c.functions[0].domain, c.functions[0].band) = (In::a.items(), 8)),
        }),
        says("a grid's shape is known by its name, one shape's alone", Author, Refusal {
            when: Listed, by: "mr_core::compile::node_instances::check_declaration", ask: refused, said: "two shapes are named `one`",
            planted: || {
                const ONE: &Shape = &Shape::new("one", |_| [1, 1]);
                const TWO: &Shape = &Shape::new("one", |_| [2, 1]);
                passing(|c| {
                    let over = |shape| Domain::Grid(In::a.extent(shape));
                    let again = FnDecl { name: "again", domain: over(TWO), ..c.functions[0].clone() };
                    c.functions[0].domain = over(ONE);
                    c.functions.push(again);
                })
            },
        }),
        says("an API it names is one of the library's", Author, Refusal {
            when: Listed, by: "mr_core::meta::api_misfit", ask: refused, said: "which the library lacks",
            planted: || passing(|c| c.functions[0].apis = vec![PLANTED]),
        }),
        says("an API it has code for is one a function of it lists to run in", Author, Refusal {
            when: Listed, by: "mr_core::meta::api_misfit", ask: refused, said: "which none of its functions lists to run in",
            planted: || running(FACTS, |c| (c.code, c.functions[0].apis) = (vec![(PLANTED, "")], vec![])),
        }),
        says("a function listing an API that is not native has code for it", Author, Refusal {
            when: Listed, by: "mr_core::meta::api_misfit", ask: refused, said: "it has no code for that API",
            planted: || running(ApiFacts { native: false, ..FACTS }, |_| {}),
        }),
        says("its code for an API that builds functions together states each built one by its name", Author, Refusal {
            when: Listed, by: "mr_core::meta::use_misfit", ask: refused, said: "its code states no element function `give`",
            planted: || running(ApiFacts { fuses: true, ..FACTS }, |c| {
                c.code = vec![(PLANTED, "fn other() {}")];
                c.functions[0].domain = In::a.items();
                c.functions.push(FnDecl { writes: vec![], domain: Domain::Open, ..c.functions[0].clone() });
            }),
        }),
        says("its WGSL passes the lint", Author, Test("node::every_nodes_wgsl_passes_the_lint")),
        says("what its WGSL calls and gives over its edges is what their types declare, and nothing called at once calls what is called one at a time", Author, Test("open_compiled::a_node_calling_or_giving_what_no_edge_type_declares_is_refused_by_name")),
        says("its WGSL over items takes its inputs by their roles and the rest of the call by `$call`", Author, Test("open_compiled::a_text_over_items_naming_no_input_it_reads_is_refused_by_name")),
        says("a function of its WGSL that others call only reads", Author, Test("open_compiled::a_node_whose_function_others_call_writes_is_refused_by_name")),
        says("every top-level name of its WGSL is its own", Author, Test("node::every_top_level_name_of_a_nodes_wgsl_is_its_own")),
        says("a line of its code that chooses names what it declares", Author, Test("node::every_directive_of_a_nodes_code_names_what_it_declares")),
        says("its element function for the CPU takes its arguments in the order of its reads", Author, Test("scalar_calls::every_scalar_function_takes_its_arguments_in_the_order_of_its_reads")),
        says("its stand-alone form is written from its functions' signatures, none by hand", Author, Test("formed::no_node_writes_its_stand_alone_form_by_hand")),
        says("what it states of the data of its inputs and outputs is of one not every node of its type has", Author, Refusal {
            when: Listed, by: "mr_core::meta::same_misfit", ask: refused, said: "the type states that",
            planted: || {
                const TWO: fn() -> Vec<InputOf> = || ["a", "b"].map(|i| InputOf::new(i, EdgeOf::of::<u32>())).to_vec();
                let stating = || {
                    let c = passer();
                    let again = Port { name: "b", ..c.inputs[0].clone() };
                    Node { own: OwnFacts::default().same([In::a, In::b]), inputs: vec![c.inputs[0].clone(), again], ..c }
                };
                library(vec![stating()], || NodeType { inputs: TWO(), of: vec![("out", vec!["a"])], ..passes() }, vec![])
            },
        }),
        says("it reaches for no file, environment, clock, network or device", Author, Test("binding::no_part_reaches_for_files_the_environment_the_clock_or_the_network")),
        rule("O1", Author, Review),
        rule("A4", Author, Review),
        rule("F7", Author, Test("parts::a_part_read_with_a_feature_declares_it")),
        says("each feature it declares can be on", Author, Test("features::every_feature_declared_can_be_on")),
        says("a feature its code for an API lacks is refused there", Core, Test("features::a_feature_the_code_of_an_api_lacks_is_refused_there")),
        says("it stands in the place of any other of its node type, refused only for a reason", Author, Test("swaps::every_node_of_a_node_instances_type_stands_in_its_place")),
        rule("Q7", Author, Procedure("nodes/against_reference")),
        rule("Q13", Author, Test("references::a_planted_region_is_respected")),
        says("a region taking a knob's value names a knob it declares", Author, Refusal {
            when: Listed, by: "mr_core::meta::misfit_in_type", ask: refused, said: "takes the value of knob `absent`, which it does not declare",
            planted: || passing(|c| {
                let region = Region { name: "near", ty: TypeId::of::<u32>, takes: Takes::Knob("absent"), test: |_, _| true };
                c.inputs[0] = c.inputs[0].clone().within(region, &[]);
            }),
        }),
        rule("Q11", Author, Test("guard::rounding_beyond_its_stated_bound_is_said_and_fails_nothing")),
        rule("Q11", Author, Refusal {
            when: Listed, by: "mr_core::Loss::misfit", ask: refused, said: "it declares no such knob",
            planted: || passing(|c| c.loss = Loss::RoundingAt(&[], &[(Departs::Knob("absent", 1.0), &[])])),
        }),
        says("an input starting as another over a late edge names one of its type", Author, Refusal {
            when: Listed, by: "mr_core::meta::start_misfit", ask: refused, said: "starts as `absent`, which is no other input of its type",
            planted: || passing(|c| c.inputs[0].starts_as = Some("absent")),
        }),
        says("an input given back what an output was kept as on disk names one of its type", Author, Refusal {
            when: Listed, by: "mr_core::compile::node_instances::check_declaration", ask: refused, said: "given back what `absent` was kept as on disk, which is no output of it",
            planted: || passing(|c| c.inputs[0].kept_as = Some("absent")),
        }),
        rule("G30", Author, Refusal {
            when: Listed, by: "mr_core::model::receiver::misfit", ask: refused, said: "states neither that it is a passive reader",
            planted: || passing(|c| c.inputs[0].back = mr_core::SaidBack::By(|role| Port::of::<u32>(mr_core::Role::name(role)))),
        }),
        says("what it says over an edge, or hears there, is said over an edge of its own that is answered back", Author, Refusal {
            when: Listed, by: "mr_core::model::receiver::misheard", ask: refused, said: "is said over `absent`, which it has not",
            planted: || passing(|c| c.outputs[0].says = Some("absent")),
        }),
        says("given back what it kept on disk it answers as when it makes that anew", Author, Test("kept::a_node_given_back_what_it_kept_answers_as_made_anew")),
        says("an output made to come nearer to an input's truth names one of its type", Author, Refusal {
            when: Listed, by: "mr_core::meta::towards_misfit", ask: refused, said: "comes nearer to the truth of `absent`, which is no input of its type",
            planted: || passing(|c| c.outputs[0].towards = Some("absent")),
        }),
        rule("Q11", Author, Test("truth::an_effect_is_measured_against_the_truth_of_what_it_is_fed")),
        rule("L5", Core, Test("failure::a_crash_in_any_node_leaves_the_pipeline_running")),
        rule("G9", Core, Test("world_parts::broken_data_is_said_by_what_reads_it")),
    ],
};

const REFERENCE: ThingKind = ThingKind {
    name: "reference",
    ty: "mr_core::Meaning::Reference",
    dir: "",
    made_of: &["Breach", "Cases", "Rank", "Covers", "Keeps"],
    all: |seen| meaning(seen, Meaning::Reference),
    promises: &[
        rule("Q9", Author, Review),
        says("it is written for clarity alone", Author, Review),
        rule("Q10", Core, Test("references::an_untrusted_reference_scores_nothing")),
        says("it passes its known answers", Author, Procedure("nodes/known_answers")),
        rule("Q10", Author, Refusal {
            when: Checked, by: "mr_core::known::trust_reference", ask: untrusted, said: "1 known answer(s): a reference needs",
            planted: || answering(|_| {}, || vec![answer("one")]),
        }),
        rule("Q10", Author, Refusal {
            when: Checked, by: "mr_core::known::trust_reference", ask: untrusted, said: "no known answer at it differs",
            planted: || answering(
                |c| {
                    c.knobs = vec![SIDE.knob(0.0)];
                    c.cases.covers = vec![Covers::of(SIDE)];
                },
                || vec![answer("one"), answer("two")],
            ),
        }),
        says("a case it covers is decided by a knob of it", Author, Refusal {
            when: Checked, by: "mr_core::known::trust_reference", ask: untrusted, said: "it covers case `side` by `side`, which is no knob of it",
            planted: || answering(|c| c.cases.covers = vec![Covers::of(SIDE)], || vec![answer("one"), answer("two")]),
        }),
        rule("Q15", Author, Test("cases::a_case_stated_right_scores_all_and_wrong_lower_on_the_made_inputs_only")),
        says("every case it covers is met by what is made to check it", Author, Test("cases::every_decided_case_the_library_states_is_exercised")),
        rule("Q15", Core, Test("references::a_case_answered_otherwise_than_stated_is_said_and_fails_nothing")),
        rule("Q15", Core, Test("cases::a_case_not_covered_or_not_stated_marks_the_node_and_refuses_nothing")),
        rule("Q15", Core, Test("cases::a_free_case_scores_equal_for_each_allowed_answer_and_is_named")),
        rule("Q15", Author, Refusal {
            when: Listed, by: "mr_core::meta::misfit_in_type", ask: refused, said: "can be left free, and it declares no rank",
            planted: || sided(|c| c.cases.covers = vec![Covers::of(SIDE)]),
        }),
        says("the knob its rank is given by is one it declares", Author, Refusal {
            when: Listed, by: "mr_core::meta::misfit_in_type", ask: refused, said: "its rank is knob `absent`, which it does not declare",
            planted: || sided(|c| {
                c.cases.covers = vec![Covers::of(SIDE)];
                c.cases.rank = Some(Rank { knob: "absent", most: 2 });
            }),
        }),
        says("a case it covers is one its type describes, its knob giving that one's answers", Author, Refusal {
            when: Listed, by: "mr_core::meta::case_misfit", ask: refused, said: "it covers the corner case `side`, which its type does not describe",
            planted: || passing(|c| c.cases.covers = vec![Covers::of(SIDE)]),
        }),
        says("no other of its type judges the same sources equally", Author, Refusal {
            when: Listed, by: "mr_core::meta::undecided", ask: refused, said: "nothing says which judges it",
            planted: judged_by_two,
        }),
        says("it states the range of a knob its techniques state one of", Author, Test("knob_ranges::references_state_their_techniques_ranges")),
        rule("Q11", Author, Test("truth::a_technique_is_held_to_the_contract_and_scored_against_the_truth")),
    ],
};

const KNOWN_ANSWER: ThingKind = ThingKind {
    name: "known answer",
    ty: "mr_core::known::Known",
    dir: "",
    made_of: &[],
    all: |seen| {
        let of = |p: &meta::MadeNode| seen.library.known(p.name)().into_iter().map(|k| Thing::new(format!("{}: {}", p.name, k.name), k)).collect::<Vec<_>>();
        seen.library.made().parts.iter().flat_map(of).collect()
    },
    promises: &[
        says("it is worked by hand, never taken from what runs", Author, Review),
        says("it states each output's value, or questions its value answers", Author, Type("mr_core::known::Expect")),
        says("its node passes it", Author, Procedure("nodes/known_answers")),
        says("it expects something of some output", Author, Refusal {
            when: Checked, by: "mr_core::known::passed", ask: untrusted, said: "empty expects nothing of any output",
            planted: || answering(|_| {}, || vec![Known { runs: vec![KnownRun { inputs: vec![None], expect: vec![None] }], ..answer("empty") }]),
        }),
        says("no other of its node has its name and settings", Author, Refusal {
            when: Checked, by: "mr_core::known::passed", ask: untrusted, said: "two known answers are `one`",
            planted: || answering(|_| {}, || vec![answer("one"), answer("one")]),
        }),
        says("it sets knobs its node declares, to values they take", Author, Refusal {
            when: Checked, by: "mr_core::known::set", ask: untrusted, said: "the node declares no knob `absent`",
            planted: || answering(|_| {}, || vec![Known { at: vec![("absent", "1")], ..answer("one") }]),
        }),
        says("each run of it gives every input and expects of every output", Author, Refusal {
            when: Checked, by: "mr_core::known::run_as_set", ask: untrusted, said: "0 inputs and 1 outputs given, the node instance has 1 and 1",
            planted: || answering(|_| {}, || vec![Known { runs: vec![KnownRun { inputs: vec![], ..run() }], ..answer("one") }]),
        }),
    ],
};

const KNOB: ThingKind = ThingKind {
    name: "knob",
    ty: "mr_core::KnobDecl",
    dir: "",
    made_of: &["Mode", "Knobs", "Tested", "InputKnob"],
    all: |seen| {
        let of_worlds = seen.worlds.iter().map(|(name, w)| (format!("world `{name}`"), w.settings.to_vec()));
        let all = meta::knobs(&seen.library).into_iter().chain(of_worlds);
        all.flat_map(|(of, knobs)| knobs.into_iter().map(move |k| Thing::new(format!("{of}: {}", k.name), k))).collect()
    },
    promises: &[
        says("no other of the same thing has its name", Author, Refusal {
            when: Listed, by: "mr_core::model::declared_twice", ask: refused, said: "declares two knobs named `size`",
            planted: || passing(|c| c.knobs = vec![KnobDecl { name: "size", default: Some(0.0), ..KnobDecl::NONE }; 2]),
        }),
        says("of a technique or a reference, a number states its range or its modes, a seed too", Author, Refusal {
            when: Listed, by: "mr_core::meta::unranged", ask: refused, said: "its knob `size` states neither a range",
            planted: || {
                let knobs = vec![KnobDecl { name: "size", default: Some(0.0), ..KnobDecl::NONE }];
                library(vec![Node { knobs, tested: Some("two"), ..passer() }, reference()], passes, vec![])
            },
        }),
        rule("O1", Author, Test("knob_ranges::every_knob_states_its_default_and_what_it_does")),
        rule("O1", Core, Test("declarations::a_knob_stating_no_default_is_0_and_warned_of")),
        says("its default, its modes and the ends of its range stand on its steps", Author, Test("knob_ranges::every_knob_states_values_on_its_steps_and_a_walk_it_can_take")),
        rule("O1", Core, Type("mr_core::model::as_read")),
        rule("O1", Author, Review),
        rule("Q13", Core, Test("declarations::a_declared_range_reaches_the_library_and_clamps_nothing")),
        rule("Q13", Core, Procedure("nodes/against_reference")),
        rule("Q13", Core, Test("references::one_feature_more_adds_one_check_and_no_reference")),
        rule("Q13", Core, Test("guard::a_score_at_a_knobs_end_is_judged_by_its_stated_loss_alone")),
        rule("Q13", Core, Test("guard::a_score_at_a_knobs_end_is_recorded_with_the_knobs_value")),
        says("a node whose code reads it nowhere is told by its check, as is one ignoring it where its reference does not; one of cost alone is not", Core, Test("knob_ranges::a_knob_no_code_reads_is_told_and_one_of_cost_alone_is_not")),
        says("set while the pipeline runs, it shows as if compiled so", Core, Test("refed::a_knob_set_live_shows_as_compiled")),
        rule("F6", Core, Test("recompiling::a_change_of_the_knob_leaves_stale_only_the_nodes_asking_it")),
    ],
};

const EDGE_TYPE: ThingKind = ThingKind {
    name: "edge type",
    ty: "mr_parts::EdgeType",
    dir: "edges",
    made_of: &[
        "Port", "Category", "InformationKind", "Stored", "DataCheck", "Meets", "ApiType", "Element", "Form", "Combining", "Difference", "Field", "Empty",
        "TypeFn", "EdgeFn", "Region", "Within", "Cursor", "CursorValue", "Parts", "TypePart", "Follows", "Family", "Holds",
        "ElementPart", "Members", "Set", "Laid", "Nil", "Has", "Not", "Chosen", "AskedBy",
        "Modes", "Cells", "Split", "Splitting", "Joins", "Way", "Streaming", "Stream",
    ],
    all: |seen| edge_types(seen).into_iter().map(|p| Thing::new(p.category_name(), p)).collect(),
    promises: &[
        rule("T8", Author, Review),
        rule("T9", Author, Review),
        rule("T3", Core, Test("added_parts::adding_parts_touches_only_their_files")),
        says("it has a name of its own, one to a Rust type", Author, Test("categories::every_port_type_declares_one_category_of_its_own")),
        says("it says what it is in one sentence", Author, Test("categories::every_port_type_says_what_it_is_in_a_sentence")),
        says("every port of it says the same of the type", Author, Walk {
            ask: |seen, t| {
                let p = t.of::<Port>();
                let said = |q: &Port| {
                    let splits: Vec<&str> = q.splittings.iter().map(|s| s.name()).collect();
                    let ways: Vec<&str> = q.ways().iter().map(|w| w.name()).collect();
                    let stored = q.stored.as_ref().map(|s| (s.words, s.types));
                    let called: Vec<&str> = q.called().map(|f| f.name).collect();
                    format!("{:?} {splits:?} {ways:?} {stored:?} {called:?} {}", q.category, q.one_input)
                };
                let made = seen.library.made();
                let other = made.parts.iter().find(|c| ports(c).any(|q| q.ty == p.ty && q.held == p.held && said(q) != said(p)));
                kept(other.is_none(), format!("a port of `{}` says otherwise", other.map_or("", |c| c.name)))
            },
            planted: || {
                let seen = passing(|c| c.outputs[0].one_input = true);
                let first = edge_types(&seen).remove(0);
                (seen, Thing::new("number", first))
            },
        }),
        rule("G12", Author, Refusal {
            when: Listed, by: "mr_core::asking::unstated", ask: refused, said: "states no mode",
            planted: || stating(Port::of::<u32>("").nothing_back().never_sent("planted"), false),
        }),
        says("it says what is said back over its edges, or that nothing is", Author, Refusal {
            when: Listed, by: "mr_core::asking::unstated", ask: refused, said: "does not say what is said back over its edges",
            planted: || stating(Port::of::<u32>("").modes(mr_core::asking::Modes::SYNCHRONOUS).never_sent("planted"), false),
        }),
        says("it says what may be called over its edges, where a node gives functions of it", Author, Refusal {
            when: Listed, by: "mr_core::asking::unstated", ask: refused, said: "does not say what may be called over its edges",
            planted: || stating(Port::of::<u32>("").modes(mr_core::asking::Modes::SYNCHRONOUS).nothing_back(), true),
        }),
        says("it says how a value of it is sent, or why none is, where that does not follow from the rest", Author, Refusal {
            when: Listed, by: "mr_core::asking::unstated", ask: refused, said: "does not say how a value of it is sent",
            planted: || stating(Port::of::<u32>("").modes(mr_core::asking::Modes::SYNCHRONOUS).nothing_back(), false),
        }),
        rule("G9", Author, Refusal {
            when: Listed, by: "mr_core::asking::unstated", ask: refused, said: "does not say what makes a value of it well formed",
            planted: || {
                let stored = Stored::new(1, |_| vec![], |_, _, _| Box::new(0u32));
                stating(Port::of::<u32>("").modes(mr_core::asking::Modes::SYNCHRONOUS).nothing_back().stored(stored), false)
            },
        }),
        says("a generator giving it feeds it, by a file beside it", Author, Refusal {
            when: Listed, by: "mr_core::scoring::Bench::unfed", ask: unfed, said: "which no generator giving it feeds",
            planted: || passing(|_| {}),
        }),
        says("what is said to feed it is a generator of the library", Author, Refusal {
            when: Listed, by: "mr_core::scoring::Bench::unfed", ask: unfed, said: "is fed by `absent`, which is no generator of the library",
            planted: || {
                let seen = passing(|_| {});
                Seen { library: seen.library.feeding(&passer().inputs[0], &["absent"]), ..seen }
            },
        }),
        says("every word of its element is of a node it names", Author, Test("measures::every_stored_type_names_every_word_of_its_element")),
        says("a name of its WGSL at top level is declared once among all of them", Author, Test("node::every_top_level_wgsl_name_of_the_edge_types_and_the_prelude_is_declared_once")),
        says("the parts it has are no more than a set of them has bits for", Author, Refusal {
            when: Declared, by: "mr_core::Port::parts", ask: refused, said: "a set of them is held as the bits of one word",
            planted: || {
                const MANY: &[TypePart] = &[TypePart { name: "part", doc: "", needs: &[] }; Parts::MOST + 1];
                let parts = Parts { parts: MANY, variant: variant(|_| Port::of::<u32>("")), stated: &[], members: false, input_knobs: &[] };
                passing(|c| c.inputs[0] = c.inputs[0].clone().parts(parts))
            },
        }),
        says("a part or an optional function a port names is one it states", Author, Refusal {
            when: Declared, by: "mr_core::Port::offers", ask: refused, said: "states no optional function",
            planted: || passing(|c| c.outputs[0] = c.outputs[0].clone().offers("absent")),
        }),
        says("a feature its input node can request is one some node declares", Author, Walk {
            ask: |seen, t| {
                let known = features(seen);
                let stated = t.of::<Port>().parts.as_ref().map_or(&[][..], |p| p.stated);
                let lone: Vec<_> = stated.iter().filter(|n| !known.iter().any(|f| f.name == **n)).collect();
                kept(lone.is_empty(), format!("no node declares {lone:?}"))
            },
            planted: || {
                let parts = Parts { parts: &[], variant: variant(|_| Port::of::<u32>("")), stated: &["shine"], members: false, input_knobs: &[] };
                (passing(|_| {}), Thing::new("number", Port::of::<u32>("").parts(parts)))
            },
        }),
        says("a value written by a way it states and read back is that value, or within what the way states it loses", Author, Test("streams::every_way_of_every_type_gives_its_values_back")),
        says("having parts, it states how a value and an element are narrowed to some of them", Author, Test("declarations::a_type_with_parts_without_narrow_or_to_is_refused_with_its_name")),
        says("an optional function of it a node requires is given, or its default is, else refused", Core, Test("optional::a_required_function_without_default_is_refused")),
        says("its empty value offers what it says one offers", Author, Test("optional::an_empty_value_offers_what_its_type_says")),
        rule("T11", Core, Test("joints::each_edge_type_travels_each_way_it_can_as_it_does_plainly")),
        rule("Q18", Core, Test("joints::each_edge_type_travels_each_way_it_can_as_it_does_plainly")),
        rule("T11", Author, Test("written_form::a_form_an_api_s_extension_lacks_is_refused")),
        says("a split it states gives its values back word for word", Author, Test("split_type::every_type_stating_a_split_gives_its_values_back_word_for_word")),
        rule("T20", Core, Test("shares::each_algorithm_of_a_type_is_checked")),
        says("what it offers beyond its ports is said in its declaration, which the build calls by its directory", Author, Type("mr_parts::EdgeType::observers")),
        says("the checks walk over it whether or not a node carries it", Core, Test("declarations::an_edge_type_no_node_carries_is_walked")),
        says("a directory declares it", Author, Walk {
            ask: |seen, t| {
                let made = seen.library.made();
                kept(!made.undeclared().iter().any(|p| p.ty == t.of::<Port>().ty), "only a node's port states it")
            },
            planted: || {
                let seen = passing(|_| {});
                let first = edge_types(&seen).remove(0);
                (seen, Thing::new("number", first))
            },
        }),
        says("one directory declares it", Author, Refusal {
            when: Listed, by: "mr_core::meta::refused", ask: refused, said: "`one` and `two` declare one edge type",
            planted: || {
                let number = || vec![Port::of::<u32>("")];
                let mut seen = passing(|_| {});
                *seen.library.edges_mut() = vec![("one", number()), ("two", number())];
                seen
            },
        }),
    ],
};

const GENERATOR: ThingKind = ThingKind {
    name: "generator",
    ty: "mr_core::Meaning::Generator",
    dir: "",
    made_of: &[],
    all: |seen| meaning(seen, Meaning::Generator),
    promises: &[
        rule("T11", Author, Refusal {
            when: Listed, by: "mr_core::scoring::Bench::unfed", ask: unfed, said: "`one` feeds no edge type, so no check is fed by it, and it states not why",
            planted: || library(vec![Node { meta: &[("is", "generator")], ..passer() }], passes, vec![]),
        }),
        says("it states why it feeds no type only where it feeds none", Author, Refusal {
            when: Listed, by: "mr_core::scoring::Bench::unfed", ask: unfed, said: "`one` states why it feeds no edge type, but",
            planted: || passing(|c| c.unlisted = Some("planted")),
        }),
        rule("Q11", Author, Test("references::the_first_generator_of_each_type_gives_picked_cases_alone")),
        says("what it gives in its stored form is the same on a GPU", Author, Procedure("nodes/generator")),
    ],
};

const PROBE: ThingKind = ThingKind {
    name: "probe",
    ty: "mr_core::Meaning::Probe",
    dir: "",
    made_of: &[],
    all: |seen| meaning(seen, Meaning::Probe),
    promises: &[
        says("it states which input it probes", Author, Refusal {
            when: Listed, by: "mr_core::meta::misfit_in_type", ask: refused, said: "a probe stating no input it probes",
            planted: || library(vec![Node { meta: &[("is", "probe")], ..passer() }], || NodeType { fields: &[MetaField::IS_PROBE], ..passes() }, vec![]),
        }),
        says("no other probes its edge type", Author, Refusal {
            when: Listed, by: "mr_core::meta::undecided", ask: refused, said: "both probe edge type",
            planted: || {
                let probe = || Node { meta: &[("is", "probe")], probes: Some(0), ..passer() };
                library(vec![probe(), probe()], || NodeType { fields: &[MetaField::IS_PROBE], ..passes() }, vec![])
            },
        }),
    ],
};

const NODE_TYPE: ThingKind = ThingKind {
    name: "node type",
    ty: "mr_core::NodeType",
    dir: "nodes",
    made_of: &["MetaValue", "MetaField", "EdgeOf", "InputOf", "OutputOf", "Role", "InputRole", "OutputRole", "PortRole", "CheckedBy", "Case", "TakesEdge", "GivesEdge"],
    all: |seen| seen.library.made().types.iter().map(|(n, t)| Thing::new(n, t.clone())).collect(),
    promises: &[
        says("it has an identity its nodes state it by", Author, Refusal {
            when: Listed, by: "mr_core::meta::refused", ask: refused, said: "has no identity",
            planted: || library(vec![], || NodeType { is: None, ..passes() }, vec![]),
        }),
        rule("Q9", Author, Refusal {
            when: Listed, by: "mr_core::meta::refused", ask: refused, said: "are one type: a node type is declared in one place",
            planted: || {
                let mut seen = passing(|_| {});
                seen.library.types_mut().push(("again", passes));
                seen
            },
        }),
        says("only its nodes name it", Core, Test("binding::a_node_type_is_named_by_its_nodes_alone")),
        says("some node is of it", Author, Walk {
            ask: |seen, t| kept(!of_type(seen, t).is_empty(), "no node states it"),
            planted: || (library(vec![], passes, vec![]), Thing::new("passing", passes())),
        }),
        rule("Q8", Author, Walk {
            ask: |seen, t| {
                let (all, ty) = (of_type(seen, t), t.of::<NodeType>());
                let had = |name: &str, side: fn(&Node) -> &Vec<Port>| all.iter().any(|c| side(c).iter().any(|p| p.name == name));
                // One a strategy of a node reads is the node's where that is picked.
                let of_strategy = |name: &str| {
                    let mut stated = all.iter().flat_map(|c| &c.inputs).filter_map(|p| match &p.receiver {
                        Some(mr_core::Receiver::Strategies(all)) => Some(all),
                        _ => None,
                    });
                    stated.any(|all| all.iter().any(|s| s.inputs().any(|p| p.name == name)))
                };
                let inputs = ty.input_names().into_iter().filter(|n| !had(n, |c| &c.inputs) && !of_strategy(n));
                let lacking: Vec<&str> = inputs.chain(ty.output_names().into_iter().filter(|n| !had(n, |c| &c.outputs))).collect();
                kept(lacking.is_empty(), format!("no node of it has {lacking:?}"))
            },
            planted: || (passing(|_| {}), Thing::new("passing", NodeType { outputs: vec![OutputOf::new("other", EdgeOf::of::<u32>())], ..passes() })),
        }),
        rule("Q9", Author, Test("references::a_technique_no_reference_covers_is_found_and_one_naming_none_is_unchecked")),
        rule("Q9", Author, Refusal {
            when: Listed, by: "mr_core::meta::offers_meaning", ask: refused, said: "offers no value carrying a meaning to the checks",
            planted: || library(vec![passer()], || NodeType { fields: &[], ..passes() }, vec![]),
        }),
        rule("Q9", Author, Refusal {
            when: Listed, by: "mr_core::model::made::fit", ask: refused, said: "is a subtype, whose values are those its references declare",
            planted: || {
                const SUBTYPE: MetaField = MetaField { name: "sort", values: &[MetaValue { name: "odd", meaning: None }], subtype: true, ..MetaField::NONE };
                library(vec![passer()], || NodeType { fields: &[MetaField::IS_COMPARED, SUBTYPE], ..passes() }, vec![])
            },
        }),
        says("a node of it does the job of the reference it names", Core, Test("references::a_technique_is_compared_with_the_reference_it_names")),
        says("inputs it states to be of the same data are two or more it has", Author, Refusal {
            when: Listed, by: "mr_core::meta::same_misfit", ask: refused, said: "that takes two inputs at least",
            planted: || library(vec![], || NodeType { same: vec![vec!["a"]], ..passes() }, vec![]),
        }),
        says("what it states an output's data to come from are inputs it has", Core, Refusal {
            when: Listed, by: "mr_core::meta::of_misfit", ask: refused, said: "but it has no input `b`",
            planted: || library(vec![], || NodeType { of: vec![("out", vec!["b"])], ..passes() }, vec![]),
        }),
        says("one with several inputs states which an output's data comes from, where inputs of the same data ask", Core, Refusal {
            when: Listed, by: "mr_core::meta::of_unstated", ask: refused, said: "states not which of them the data of its output `out` comes from",
            planted: || {
                const TWO: fn() -> Vec<InputOf> = || ["a", "b"].map(|i| InputOf::new(i, EdgeOf::of::<u32>())).to_vec();
                library(vec![], || NodeType { inputs: TWO(), same: vec![vec!["a", "b"]], ..passes() }, vec![])
            },
        }),
        says("a node of it giving, for a ray, what another ray met says which ray that was", Author, Test("hits_on_rays::hits_lie_on_the_rays_of_the_camera_given_with_them")),
        rule("Q15", Author, Type("mr_core::NodeType::cases")),
        rule("Q15", Author, Refusal {
            when: Listed, by: "mr_core::meta::case_misfit", ask: refused, said: "whose answers are `left`, `right`, `any`",
            planted: || sided(|c| c.cases.keeps = vec![Keeps { case: "side", mode: "up", apis: &[] }]),
        }),
        rule("Q14", Author, Test("references::the_declared_checks_of_every_source_are_the_contracts_of_its_outputs")),
        rule("Q14", Author, Refusal {
            when: Listed, by: "mr_core::meta::checks", ask: refused, said: "the library has no reference taking and giving that",
            planted: || {
                let source = || NodeType { inputs: vec![], checked_by: vec![CheckedBy { inputs: vec![EdgeOf::of::<u32>()], outputs: vec![] }], ..passes() };
                library(vec![], source, vec![])
            },
        }),
        says("a kind of thing added to it touches it and its nodes alone", Core, Test("cases::a_kind_added_to_one_type_touches_that_type_and_its_nodes_only")),
        rule("Q9", Author, Review),
    ],
};

const FEATURE: ThingKind = ThingKind {
    name: "feature",
    ty: "mr_core::Feature",
    dir: "",
    made_of: &[],
    all: |seen| features(seen).into_iter().map(|f| Thing::new(f.name, f)).collect(),
    promises: &[
        says("it says what it is", Author, Walk {
            ask: |_, t| kept(!t.of::<Feature>().doc.trim().is_empty(), "it says nothing"),
            planted: || (passing(|_| {}), Thing::new("shine", feature(""))),
        }),
        says("whatever has it declares the same one", Author, Walk {
            ask: |seen, t| kept(features(seen).iter().filter(|f| f.name == t.name).count() < 2, "two are declared under its name"),
            planted: || {
                let seen = passing(|c| {
                    c.inputs[0].only_with = vec![feature("it shines")];
                    c.outputs[0].only_with = vec![feature("it glows")];
                });
                (seen, Thing::new("shine", feature("it shines")))
            },
        }),
        // Those of `src/featured.rs` cannot be left out: one declaration makes them and the list.
        says("a view can request it", Author, Walk {
            ask: |seen, t| kept(edge_types(seen).iter().filter_map(|p| p.parts.as_ref()).any(|p| p.stated.contains(&t.name.as_str())), "no edge type's input node states it"),
            planted: || {
                let shine = feature("it shines");
                (passing(|c| c.inputs[0].only_with = vec![shine]), Thing::new("shine", shine))
            },
        }),
        says("a node declaring it and ignoring it is told by its check, and one whose inputs do not show it apart", Core, Test("features::a_feature_declared_and_ignored_is_told_and_one_no_input_shows_apart")),
        // All of them stand in one file of the library's crate, in code the parts share.
        rule("F1", Author, Review),
        rule("F6", Author, Test("categories::every_feature_is_asked_at_some_edge")),
        rule("F8", Core, Type("mr_core::of_system::OF_SYSTEM")),
    ],
};

const API: ThingKind = ThingKind {
    name: "API",
    ty: "mr_core::ApiDecl",
    dir: "apis",
    made_of: &["Files", "Kept", "KeptFile", "Shared"],
    all: |seen| seen.library.apis().iter().map(|(n, d)| Thing::new(n, d.clone())).collect(),
    promises: &[
        rule("D5", Author, Type("mr_core::ApiFacts")),
        rule("D5", Core, Test("binding::no_part_named_outside_itself")),
        says("a native one holds the code of every form a type states", Author, Test("host::a_conversion_stands_between_the_library_s_nodes")),
        says("its code is a shader only where it is text", Author, Walk {
            ask: |_, t| {
                let f = t.of::<ApiDecl>().facts;
                kept(!(f.shader && f.native), "it is native and states a shader")
            },
            planted: || {
                let seen = running(ApiFacts { shader: true, ..FACTS }, |_| {});
                let decl = seen.library.apis()[0].1.clone();
                (seen, Thing::new(PLANTED, decl))
            },
        }),
        says("the system runs in one, a native one", Author, Walk {
            ask: |seen, t| {
                let says = |d: &ApiDecl| (d.reaches)().iter().any(|r| r.host);
                let others = seen.library.apis().iter().filter(|(n, d)| *n != t.name && says(d)).count();
                let decl = t.of::<ApiDecl>();
                kept(!says(decl) || decl.facts.native && others == 0, "it says that the system runs in it, which another says too or a native one alone may")
            },
            planted: || {
                let mut seen = running(FACTS, |_| {});
                let reaches = || vec![mr_core::Reach { device: "planted", host: true }];
                let decl = ApiDecl { reaches, ..seen.library.apis()[0].1.clone() };
                *seen.library.apis_mut() = vec![(PLANTED, decl.clone()), ("beside", decl.clone())];
                (seen, Thing::new(PLANTED, decl))
            },
        }),
    ],
};

const WORLD: ThingKind = ThingKind {
    name: "world",
    ty: "mr_parts::World",
    dir: "worlds",
    made_of: &[],
    all: |seen| seen.worlds.iter().map(|(n, w)| Thing::new(n, w.clone())).collect(),
    promises: &[
        says("no two of its settings have one name", Author, Refusal {
            when: Listed, by: "mr_parts::refused_worlds", ask: refused_worlds, said: "declares two knobs named `size`",
            planted: || {
                const SIZE: KnobDecl = KnobDecl { name: "size", default: Some(0.0), ..KnobDecl::NONE };
                let mut seen = passing(|_| {});
                seen.worlds = mr_parts::worlds().into_iter().take(1).map(|(n, w)| (n, World { settings: &[SIZE, SIZE], ..w })).collect();
                seen
            },
        }),
        says("it feeds the same values each time, and something first", Author, Test("worlds::every_world_feeds_the_same_values_twice_and_something_first")),
        says("a pipeline runs in it", Author, Test("worlds::every_world_runs_through_the_general_pipeline")),
        rule("G8", Core, Test("worlds::a_second_world_input_is_refused_naming_both")),
        rule("G8", Pipeline, Test("worlds::an_input_several_worlds_feed_is_refused_unless_one_is_chosen")),
    ],
};

const OPTION: ThingKind = ThingKind {
    name: "compile option",
    ty: "mr_core::compile::OptionDecl",
    dir: "",
    made_of: &[],
    all: |_| Options::KNOBS.iter().map(|o| Thing::new(o.knob.name, (o.get, o.put, o.knob))).collect(),
    promises: &[
        rule("C3", Author, Type("mr_core::Options::KNOBS")),
        says("set to its default, or to an end of its range, it has that value", Author, Walk {
            ask: |_, t| {
                let (get, put, knob) = *t.of::<Setting>();
                let ends = knob.range.map(|(a, b)| [a, b]);
                std::iter::once(knob.default_value()).chain(ends.into_iter().flatten()).try_for_each(|v| {
                    let mut o = Options::default();
                    put(&mut o, v)?;
                    kept(get(&o) == v, format!("set to {v}, it is {}", get(&o)))
                })
            },
            planted: || {
                let deaf: Setting = (|_| 1.0, |_, _| Ok(()), KnobDecl::NONE);
                (passing(|_| {}), Thing::new("deaf", deaf))
            },
        }),
        rule("I6", Core, Test("failure::a_time_limit_set_live_is_given_to_the_node_s_calls_alone")),
    ],
};

/// How an option is read and set, and its knob.
type Setting = (fn(&Options) -> f64, fn(&mut Options, f64) -> Result<(), String>, KnobDecl);

const UNIT: ThingKind = ThingKind {
    name: "unit",
    ty: "mr_core::UnitSpec",
    dir: "",
    made_of: &[],
    all: |seen| seen.pipelines.iter().flat_map(|(n, g)| g.topology.units.iter().map(move |u| Thing::new(format!("{n}: {}", u.name), u.clone()))).collect(),
    promises: &[
        rule("D21", Pipeline, Test("topology::what_is_no_topology_is_refused_saying_why")),
        rule("D21", Core, Test("topology::units_owning_more_cores_than_the_machine_has_are_said_so")),
        says("one on another GPU gives the same", Core, Test("topology::nodes_run_on_several_gpus")),
    ],
};

const PIPELINE_CODE: ThingKind = ThingKind {
    name: "pipeline code",
    ty: "mr_parts::Written",
    dir: "",
    made_of: &[],
    all: |_| mr_parts::pipelines().iter().map(|p| Thing::new(p.name, *p)).collect(),
    promises: &[
        rule("Q18", Pipeline, Test("pipelines::every_shipped_pipeline_runs")),
        rule("R7", Pipeline, Test("pipelines::no_two_shipped_pipelines_are_one")),
        rule("R9", Pipeline, Type("mr_core::pipeline::RENDERER")),
        rule("R9", Pipeline, Type("mr_core::pipeline::Build")),
        says("it names a node only as a string, as its pipeline does", Pipeline, Test("binding::a_pipelines_code_names_nodes_only_as_a_written_one_does")),
        says("every node instance of it is known by the place in its file that made it", Core, Test("pipelines::every_node_of_a_shipped_pipeline_was_made_in_its_file")),
        says("a node of its own is defined once, under a name the library lacks", Pipeline, Test("host::a_node_of_the_pipeline_is_defined_once_under_a_name_the_library_lacks")),
    ],
};

const PIPELINE: ThingKind = ThingKind {
    name: "pipeline",
    ty: "mr_core::BuiltPipeline",
    dir: "",
    made_of: &["Invalid"],
    all: |seen| seen.pipelines.iter().map(|(n, g)| Thing::new(n, g.clone())).collect(),
    promises: &[
        says("what no pipeline is is refused, saying why", Pipeline, Test("pipelines::what_no_pipeline_is_is_refused")),
        says("a refusal says by its kind whether it is of what this machine lacks, never by its words", Core, Test("swaps::a_refusal_is_unreachable_or_unfit_by_its_kind_not_its_words")),
        rule("C13", Core, Test("failure::a_pipeline_whose_code_does_not_build_is_refused")),
        rule("C15", Core, Test("failure::what_runs_gives_every_run_until_a_change_is_built")),
        says("each output of it supports what its view asks", Pipeline, Test("features::every_shipped_pipeline_supports_per_output_what_its_views_request")),
    ],
};

const EDGE: ThingKind = ThingKind {
    name: "edge",
    ty: "mr_core::pipeline::EdgeSpec",
    dir: "",
    made_of: &[],
    all: |seen| seen.pipelines.iter().flat_map(|(n, g)| g.edges.iter().map(move |e| Thing::new(format!("{n}: {:?}", e.to), e.clone()))).collect(),
    promises: &[
        says("it is of one timing", Pipeline, Type("mr_core::pipeline::Timing")),
        says("an edge marked with two timings is refused", Pipeline, Test("pipelines::what_no_pipeline_is_is_refused")),
    ],
};

const GATE: ThingKind = ThingKind {
    name: "gate",
    ty: "mr_core::pipeline::GateSpec",
    dir: "",
    made_of: &[],
    all: |_| vec![Thing::new("a gate", gated(&[]))],
    promises: &[
        says("without latency or loss it changes nothing", Core, Test("gates::every_edge_gated_without_latency_gives_the_plain_runs")),
        rule("I2", Core, Test("gates::a_lossy_gate_leaves_zeros_where_pieces_were_lost")),
        says("an edge of any type at any loss runs, or fails alone", Core, Test("gates::every_edge_at_loss_runs_or_fails_contained")),
        rule("I4", Core, Test("gates::latency_is_added_to_every_run_and_gates_add_up")),
        rule("I4", Core, Test("gates::a_gated_asynchronous_edge_never_holds_the_run")),
    ],
};

const RECORD: ThingKind = ThingKind {
    name: "record",
    ty: "mr_core::guard::Records",
    dir: "",
    made_of: &[],
    all: recorded,
    promises: &[
        says("it is of a node the library has", Author, Walk {
            ask: |seen, t| kept(seen.library.made().part(&t.name).is_some(), "the library has no such node"),
            planted: || (passing(|_| {}), Thing::new("absent", ())),
        }),
        says("it is a file per node", Core, Test("guard::a_record_is_a_file_per_node")),
        says("written and read, it is the same", Core, Test("guard::a_record_reads_back")),
        rule("Q3", Core, Type("mr_core::scoring::Ideal")),
        rule("Q4", Core, Test("guard::a_planted_wrong_node_is_said_worse")),
        rule("Q4", Core, Test("guard::a_recorded_key_no_longer_given_fails_until_recorded_anew")),
        says("a recorded node giving no score fails", Core, Test("guard::a_recorded_node_giving_no_score_fails")),
        rule("Q13", Core, Test("guard::only_a_reference_against_itself_may_give_its_input_back")),
        says("an output of a type without a measure is compared by equality alone, and missing elements are counted", Core, Test("measures::unmeasured_is_equality_only_and_missing_is_counted")),
    ],
};

fn nodes(seen: &Seen) -> Vec<Thing> {
    seen.library.made().parts.iter().map(|p| Thing::new(p.name, p.node.clone())).collect()
}

/// A port of each edge type of the library.
fn edge_types(seen: &Seen) -> Vec<Port> {
    seen.library.made().edges.clone()
}

fn ports(p: &meta::MadeNode) -> impl Iterator<Item = &Port> {
    p.node.inputs.iter().chain(&p.node.outputs)
}

/// Every feature a port declares, once for each way it is declared.
fn features(seen: &Seen) -> Vec<Feature> {
    let mut out: Vec<Feature> = vec![];
    for f in seen.library.made().parts.iter().flat_map(ports).flat_map(Port::features) {
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

fn meaning(seen: &Seen, what: Meaning) -> Vec<Thing> {
    let made = seen.library.made();
    made.parts.iter().filter(|p| p.meaning == Some(what)).map(|p| Thing::new(p.name, p.node.clone())).collect()
}

/// The node type `t` names, and the nodes of it.
fn of_type(seen: &Seen, t: &Thing) -> Vec<Node> {
    seen.library.made().of_type(&t.name).map(|p| p.node.clone()).collect()
}

/// `Ok` where `kept`, else `why`.
fn kept(kept: bool, why: impl ToString) -> Result<(), String> {
    kept.then_some(()).ok_or_else(|| why.to_string())
}

/// The nodes a record is kept of, by its file's name.
fn recorded(_: &Seen) -> Vec<Thing> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(guard::NODE_SCORES);
    let files = guard::files(&dir).expect("the records");
    files.iter().filter_map(|f| f.file_stem()?.to_str()).map(|n| Thing::new(n, ())).collect()
}

// How what is seen is refused: each as whoever calls the function refusing it hears it.

fn refused(seen: &Seen) -> Vec<String> {
    meta::refused(&seen.library)
}

fn unfed(seen: &Seen) -> Vec<String> {
    seen.library.unfed()
}

fn refused_worlds(seen: &Seen) -> Vec<String> {
    mr_parts::refused_worlds(&seen.worlds)
}

fn untrusted(seen: &Seen) -> Vec<String> {
    seen.library.made().parts.iter().filter_map(|p| known::trust_reference(&p.node, &seen.library.known(p.name)).err()).collect()
}

// The planted: nodes of a node type `passing` (a number in, a number out), sound but for the
// fault put in, in a library of their own.

/// The API the planted name, which only a library of [`running`] has.
const PLANTED: &str = "planted";
const FACTS: ApiFacts = ApiFacts { native: true, shader: false, fuses: false, ties: &[], repeats: &[], band: u32::MAX };

fn passes() -> NodeType {
    let number = EdgeOf::of::<u32>();
    NodeType {
        doc: "Passes a number.",
        is: Some(TypeId::of::<u32>()),
        inputs: vec![InputOf::new("a", number)],
        outputs: vec![OutputOf::new("out", number)],
        fields: &[MetaField::IS_COMPARED],
        ..Default::default()
    }
}

/// Its node gives 1, whatever it reads.
struct Gives;

impl DynInstance for Gives {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, 1u32);
    }
}

fn passer() -> Node {
    let stored = Stored::new(1, |v: &Value| vec![*v.downcast_ref::<u32>().expect("a number")], |w: &[u32], _, _| Box::new(w[0]));
    let reads = vec![In::a.read(Access::AtAny)];
    let give = FnDecl { reads, writes: vec![Out::out.write(mr_core::Out::One)], ..FnDecl::new("give", Domain::Once) };
    Node {
        is: passes().is,
        inputs: vec![Port::of::<u32>("a").stored(stored)],
        outputs: vec![Port::of::<u32>("out").stored(stored)],
        functions: vec![give],
        doc: "Passes a number.",
        ..Node::new(instance_maker(|_| Box::new(Gives)))
    }
}

fn reference() -> Node {
    Node { meta: &[("is", "reference")], ..passer() }
}

/// The type of a source of numbers, checked by those passing one.
fn gives() -> NodeType {
    let number = EdgeOf::of::<u32>();
    NodeType {
        doc: "Gives a number.",
        is: Some(TypeId::of::<Gives>()),
        outputs: vec![OutputOf::new("out", number)],
        checked_by: vec![CheckedBy { inputs: vec![number], outputs: vec![number] }],
        fields: &[MetaField::IS_SOURCE],
        ..Default::default()
    }
}

/// A source of numbers and two references of the type its own says checks it.
fn judged_by_two() -> Seen {
    let mut seen = library(vec![reference(), reference()], passes, vec![]);
    let give = FnDecl { reads: vec![], ..passer().functions.remove(0) };
    let source = Node { is: gives().is, inputs: vec![], functions: vec![give], ..passer() };
    seen.library.nodes_mut().push(("source", node_maker(move || source.clone())));
    seen.library.types_mut().push(("giving", gives));
    seen
}

/// A feature of the planted, said to be `doc`.
const fn feature(doc: &'static str) -> Feature {
    Feature { name: "shine", doc, concerns: &[] }
}

/// What is seen of `parts`, their node type `ty` and the APIs `apis` alone.
fn library(parts: Vec<Node>, ty: MakeNodeType, apis: Vec<(&'static str, ApiDecl)>) -> Seen {
    let parts = ["one", "two", "three"].into_iter().zip(parts).map(|(n, c)| (n, node_maker(move || c.clone()))).collect();
    Seen { library: Library::new(parts, vec![("passing", ty)], apis).into(), worlds: vec![], pipelines: vec![] }
}

/// A node with `fault` put in.
fn passing(fault: impl FnOnce(&mut Node)) -> Seen {
    let mut c = passer();
    fault(&mut c);
    library(vec![c], passes, vec![])
}

/// An edge type declared as `port` alone, whose one node gives functions of it (`called`) or a
/// value.
fn stating(port: Port, called: bool) -> Seen {
    let mut seen = passing(|c| {
        if called {
            c.functions = vec![FnDecl { writes: vec![Out::out.write(mr_core::Out::Callable)], ..FnDecl::new("give", Domain::Open) }];
        }
    });
    *seen.library.edges_mut() = vec![("one", vec![port])];
    seen
}

/// A corner case of the planted.
const SIDE: Case = Case {
    name: "side",
    doc: "Which side.",
    answers: &[Mode { value: 0.0, name: "left" }, Mode { value: 1.0, name: "right" }],
    any: Some(Mode { value: 2.0, name: "any" }),
    made: &[],
};

/// A node of a type describing [`SIDE`], with `fault` put in.
fn sided(fault: impl FnOnce(&mut Node)) -> Seen {
    let mut c = passer();
    fault(&mut c);
    library(vec![c], || NodeType { cases: vec![SIDE], ..passes() }, vec![])
}

/// One whose function runs in an API of `facts`, with `fault` put in.
fn running(facts: ApiFacts, fault: impl FnOnce(&mut Node)) -> Seen {
    let mut c = passer();
    c.functions[0].apis = vec![PLANTED];
    fault(&mut c);
    let open = mr_core::opener(|_| Err("never opened".into()));
    let api = ApiDecl { facts, reaches: Vec::new, open, cache: mr_core::Cache::None("never run"), forms: &[], combines: &[], misfit: None };
    library(vec![c], passes, vec![(PLANTED, api)])
}

/// A reference with `fault` put in, giving the known answers `known`.
fn answering(fault: impl FnOnce(&mut Node), known: fn() -> Vec<Known>) -> Seen {
    let mut c = reference();
    fault(&mut c);
    let seen = library(vec![c], passes, vec![]);
    Seen { library: seen.library.knowing("one", known), ..seen }
}

/// A known answer of [`passer`], which it passes.
fn answer(name: &'static str) -> Known {
    Known { name, at: vec![], runs: vec![run()] }
}

fn run() -> KnownRun {
    KnownRun { inputs: vec![known::given(1u32)], expect: vec![Some(Expect::stored(1u32))] }
}
