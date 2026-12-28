//! Declarations state only what differs from their defaults: a component written from
//! `Component::new` with only its required fields equals the one written out in full, as do a
//! function, a knob, a node type and a stored form. A field of a metadata form with a default
//! may go unstated (the component is given the default); one without stays required, refused in
//! plain words when missing.
use std::sync::Arc;

use mr_core::{
    Access, Cases, Component, Domain, DynNode, EdgeOf, FnDecl, InputOf, InputRole, KnobDecl,
    Library, Loss, Meaning, MetaField, MetaValue, NodeType, OutputOf, OutputRole, OwnFacts, Port,
    PortRole, Read, Role, Stored, Value, Write, known, known_maker, meta, node_maker,
};
use mr_core::structure::Structure;

mr_core::parts! { Planted { Number = "number", User = "user", A = "a", B = "b" } }

mr_core::roles! { in { a } out { out } }

fn maker() -> mr_core::MakeNode {
    node_maker(|_| -> Box<dyn DynNode> { panic!("not made in these tests") })
}

fn upload(_: &Value) -> Vec<u32> {
    vec![]
}

fn download(_: &[u32], _: Option<Value>, _: mr_core::PartBits) -> Value {
    Box::new(())
}

/// Every field of two components, the makers by identity, the known answers by what they give.
fn same(a: &Component, b: &Component) -> bool {
    let d = |c: &Component| {
        format!(
            "{} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {}",
            c.doc,
            c.inputs,
            c.outputs,
            c.knobs,
            c.functions,
            c.code,
            c.meta,
            c.tested,
            c.cases,
            c.loss,
            (c.known)().len()
        )
    };
    d(a) == d(b) && Arc::ptr_eq(&a.new, &b.new)
}

#[test]
fn a_declaration_of_only_the_required_fields_equals_the_one_written_in_full() {
    let new = maker();
    let short = Component {
        outputs: vec![Port::of::<u32>(Out::out.name())],
        knobs: vec![KnobDecl { name: "k", default: Some(1.0), ..Default::default() }],
        functions: vec![FnDecl {
            writes: vec![Out::out.write(mr_core::Out::One)],
            pure: false,
            ..FnDecl::new("give", Domain::Once)
        }],
        ..Component::new("Gives a number.", new.clone())
    };
    let full = Component {
        doc: "Gives a number.",
        is: None,
        inputs: vec![],
        outputs: vec![Port::of::<u32>(Out::out.name())],
        knobs: vec![KnobDecl { name: "k", default: Some(1.0), doc: "", ..KnobDecl::NONE }],
        functions: vec![FnDecl {
            name: "give",
            domain: Domain::Once,
            reads: vec![],
            stated: None,
            writes: vec![Out::out.write(mr_core::Out::One)],
            pure: false,
            apis: vec![],
            chooses: None,
            band: 1,
        }],
        new,
        code: vec![],
        meta: &[],
        tested: None,
        listed: None,
        probes: None,
        known: known_maker(known::none),
        cases: Cases { covers: vec![], rank: None, keeps: vec![], own: vec![] },
        loss: Loss::None,
        settles: None,
        unlisted: None,
        defined: None,
        asks: None,
        beside: None,
        misnamed: None,
        own: OwnFacts { same: vec![], of: vec![], before: vec![], hides: vec![] },
    };
    assert!(same(&short, &full));
    let read = Read::Input { input: 0, how: Access::AtOwn };
    let f = FnDecl { reads: vec![read], ..FnDecl::new("f", Domain::Once) };
    let g = FnDecl { name: "f", domain: Domain::Once, reads: vec![read], stated: None, writes: vec![], pure: true, apis: vec![], chooses: None, band: 1 };
    assert_eq!(format!("{f:?}"), format!("{g:?}"));
    let t = NodeType { doc: "A type.", form: &[MetaField::IS_COMPARED], ..Default::default() };
    let u = NodeType { doc: "A type.", is: None, inputs: vec![], input_roles: vec![], same: vec![], of: vec![], before: vec![], outputs: vec![], output_roles: vec![], checked_by: vec![], cases: vec![], form: &[MetaField::IS_COMPARED] };
    assert_eq!(format!("{t:?}"), format!("{u:?}"));
    let s = Stored { fields: &[], ..Stored::new(2, upload, download) };
    let full = Stored { words: 2, types: &[], shared: None, upload, download, held: 0, measure: None, fields: &[], input_knobs: &[], form: None, combine: None, checks: None };
    assert_eq!(format!("{s:?}"), format!("{full:?}"));
}

/// The identity of the node type a test's library declares, one to a library.
fn number() -> Option<std::any::TypeId> {
    Some(std::any::TypeId::of::<u32>())
}

/// A type of components giving a number, its form `is` and a field `subtype` defaulting to
/// `plain`.
fn typed() -> NodeType {
    const SUBTYPE: MetaField = MetaField {
        name: "subtype",
        doc: "Which kind of number it gives.",
        values: &[MetaValue { name: "plain", meaning: None }, MetaValue { name: "odd", meaning: None }],
        default: Some("plain"),
        subtype: false,
    };
    NodeType { doc: "Gives a number.", is: number(), outputs: vec![OutputOf::new("out", EdgeOf::of::<u32>())], form: &[MetaField::IS_COMPARED, SUBTYPE], ..Default::default() }
}

fn stating(meta: &'static [(&'static str, &'static str)]) -> Component {
    let give = FnDecl { writes: vec![Out::out.write(mr_core::Out::One)], ..FnDecl::new("give", Domain::Once) };
    Component { is: number(), outputs: vec![Port::of::<u32>(Out::out.name())], functions: vec![give], meta, ..Component::new("Gives a number.", maker()) }
}

/// One compared with the reference `truth`.
fn named() -> Component {
    Component { tested: Some("truth"), ..stating(&[]) }
}

#[test]
fn a_metadata_field_with_a_default_may_go_unstated() {
    let t = typed();
    assert_eq!(meta::fit(&t, &[]), Ok(None));
    assert_eq!(meta::fit(&t, &[]), meta::fit(&t, &[("subtype", "plain")]));
    assert_eq!(meta::fit(&t, &[("is", "reference"), ("subtype", "odd")]), Ok(Some(Meaning::Reference)));
    let wrong = NodeType {
        form: &[MetaField { name: "subtype", values: &[MetaValue { name: "plain", meaning: None }], default: Some("odd"), ..MetaField::NONE }],
        ..typed()
    };
    assert_eq!(meta::fit(&wrong, &[]), Err("its type's field `subtype` defaults to `odd`, a value it does not allow (it allows: plain)".into()));
    let lib = Library::new(vec![("number", mr_core::component_maker(named)), ("truth", mr_core::component_maker(|| stating(&[("is", "reference")])))], vec![("number", typed)], vec![]);
    assert!(meta::refused(&lib).is_empty(), "{:?}", meta::refused(&lib));
    assert_eq!(meta::meaning(&lib, &lib.component("number").unwrap()), Some(Meaning::Compared));
}

#[test]
fn a_metadata_field_without_a_default_is_still_required() {
    fn sorted() -> NodeType {
        const SORT: MetaField = MetaField { name: "sort", values: &[MetaValue { name: "odd", meaning: None }], ..MetaField::NONE };
        NodeType { form: &[MetaField::IS_COMPARED, SORT], ..typed() }
    }
    assert_eq!(meta::fit(&sorted(), &[("is", "reference")]), Err("it states no value of field `sort`".into()));
    // One whose values say what a component is to the checks is stated by those that are one.
    assert_eq!(meta::fit(&sorted(), &[("sort", "odd")]), Ok(None));
    let lib = Library::new(vec![("number", mr_core::component_maker(|| stating(&[("is", "reference")])))], vec![("number", sorted)], vec![]);
    assert_eq!(
        meta::refused(&lib),
        vec!["component `number`: its metadata does not fit the form of its node type `number`: it states no value of field `sort`".to_string()]
    );
}

/// A subtype field lists no values and no default: any value a reference states fits the form, and
/// it states one; what names its reference states none, that one saying it of both; and a form listing values or a
/// default of a subtype is refused.
#[test]
fn a_subtype_field_takes_any_value_and_lists_none() {
    const KIND: MetaField = MetaField { name: "kind", doc: "A subtype.", subtype: true, ..MetaField::NONE };
    let t = NodeType { form: &[MetaField::IS_COMPARED, KIND], ..typed() };
    assert_eq!(meta::fit(&t, &[("is", "reference"), ("kind", "anything")]), Ok(Some(Meaning::Reference)));
    assert_eq!(meta::fit(&t, &[("is", "reference")]), Err("it states no value of field `kind`".into()));
    assert_eq!(meta::means(&t, &named()), Ok(Some(Meaning::Compared)));
    assert_eq!(meta::means(&t, &stating(&[])), Ok(None));
    let both = Component { meta: &[("kind", "a")], ..named() };
    assert_eq!(meta::means(&t, &both), Err("it states `kind` `a` and names the reference `truth`, which says that of both".into()));
    let said = "its type's field `kind` is a subtype, whose values are those its references declare, yet it lists values or a default of its own";
    const LISTING: MetaField = MetaField { values: &[MetaValue { name: "a", meaning: None }], ..KIND };
    const DEFAULTING: MetaField = MetaField { default: Some("a"), ..KIND };
    for f in [LISTING, DEFAULTING] {
        let form: &'static [MetaField] = Box::leak(vec![MetaField::IS_COMPARED, f].into_boxed_slice());
        assert_eq!(meta::fit(&NodeType { form, ..typed() }, &[("is", "reference"), ("kind", "a")]), Err(said.into()));
    }
}

/// A knob's declared range reaches the library's component as declared, and is no clamp: a
/// value past either end is given as written.
#[test]
fn a_declared_range_reaches_the_library_and_clamps_nothing() {
    const RANGED: KnobDecl = KnobDecl { name: "k", default: Some(2.0), range: Some((1.0, 4.0)), ..KnobDecl::NONE };
    let lib = Library::new(
        vec![("number", mr_core::component_maker(|| Component { knobs: vec![RANGED, KnobDecl { name: "j", ..KnobDecl::NONE }], ..stating(&[]) }))],
        vec![("number", typed)],
        vec![],
    );
    let c = lib.component("number").unwrap();
    assert_eq!(c.knobs.iter().map(|k| k.range).collect::<Vec<_>>(), [Some((1.0, 4.0)), None]);
    for v in ["-3", "0.5", "9", "1000"] {
        let s = Structure::default();
        s.add(Planted::Number).named("n").knob("k", v);
        let g = s.built_in(&lib).unwrap();
        assert_eq!(g.nodes[0].knobs, [("k".to_string(), v.parse().unwrap())]);
    }
}

/// A wrong fact of a function is refused where the component is listed, before anything compiles
/// it: of two functions writing one output, and of one reading an input there is not.
#[test]
fn a_wrong_function_fact_is_refused_when_the_part_is_listed() {
    let refused = |c: Component| {
        let made = mr_core::component_maker(move || c.clone());
        let c = made();
        let lib = Library::new(vec![("number", made)], vec![("number", typed)], vec![]);
        assert_eq!(meta::refusal(&lib, "number", &c).into_iter().collect::<Vec<_>>(), meta::refused(&lib));
        meta::refused(&lib)
    };
    let right = stating(&[("is", "reference")]);
    assert_eq!(refused(right.clone()), Vec::<String>::new());
    let mut twice = right.clone();
    twice.functions.push(FnDecl { name: "again", ..right.functions[0].clone() });
    assert_eq!(refused(twice), ["component `number` declares itself wrongly: output `out` is written by 2 functions, not one"]);
    let mut reading = right;
    reading.functions[0].reads = vec![Read::Input { input: 0, how: Access::AtAny }];
    assert_eq!(refused(reading), ["component `number` declares itself wrongly: `give` reads input 0, which does not exist"]);
}

/// An input of a type that is answered back states how it has its part in that: one stating
/// neither is refused by its component and its name where the component is listed, and, with its
/// kind, where it is a program's own, before anything is compiled; as is one of no such type
/// stating something, one of no strategy, one of a strategy twice and one of strategies nothing
/// runs.
#[test]
fn a_receiver_stating_neither_is_refused_by_name() {
    fn asked(role: PortRole) -> Port {
        Port::of::<f32>(role.name()).category(mr_core::Category::new("wishes", "What is wanted."))
    }
    fn strategy(name: &'static str) -> mr_core::Choice {
        mr_core::Choice::new::<()>(mr_core::strategy::STRATEGY, name, &[], ())
    }
    type Stating = fn(Port) -> Port;
    let refused_asking = |fault: Stating, asks: Option<mr_core::MakeAsking>| {
        let mut c = user(Domain::Once, mr_core::Out::One, "m::{f}", "t::{at, collect}");
        c.functions[0].reads = vec![In::a.read(Access::AtAny)];
        c.asks = asks;
        c.inputs[0] = fault(c.inputs[0].clone().category(mr_core::Category::new("numbers", "A number.")));
        let lib = Library::new(vec![("user", mr_core::component_maker(move || c.clone()))], vec![("passing", passing)], fusing());
        let g = Structure::default();
        g.add(Planted::User).named("x");
        let compiled = mr_core::Program::refused(&g.built().unwrap(), &lib, Default::default());
        let of_kind = |e: &mr_core::Invalid| (e.why == mr_core::Why::Part).then(|| (e.at.clone(), e.reason.clone()));
        let compiled: Vec<_> = compiled.iter().filter_map(of_kind).collect();
        let listed = meta::refused(&lib);
        assert_eq!(compiled, listed.iter().map(|why| ("x".to_string(), why.clone())).collect::<Vec<_>>());
        listed
    };
    let refused = |fault: Stating| refused_asking(fault, Some(Arc::new(|c| c)));
    let neither = "component `user`: its input `a` takes numbers, whose receivers say wishes back, and states neither \
                   that it is a passive reader (`Port::passive`) nor its strategies (`Port::strategies`)";
    assert_eq!(refused(|p| p.back(asked)), [neither]);
    let right: [Stating; 3] = [|p| p, |p| p.back(asked).passive(), |p| p.back(asked).strategies(["all", "near"].map(strategy))];
    for stated in right {
        assert_eq!(refused(stated), Vec::<String>::new());
    }
    let wrong: [(Stating, &str); 3] = [
        (|p| p.passive(), "states how it answers back, and nothing is said back over an edge of numbers as it reads it"),
        (|p| p.back(asked).strategies([]), "states that it has strategies, and none of them"),
        (|p| p.back(asked).strategies(["all", "all"].map(strategy)), "states the strategy `all` twice"),
    ];
    for (fault, why) in wrong {
        assert_eq!(refused(fault), [format!("component `user`: its input `a` {why}")]);
    }
    let unrun = refused_asking(|p| p.back(asked).strategies([strategy("all")]), None);
    assert_eq!(unrun, ["component `user`: its input `a` states strategies, and nothing of its component runs the one picked (`Component::asks`)"]);
    // What it hears is said over an edge of its own that is answered back, in that type.
    let hearing: [(Stating, &str); 3] = [
        (|p| Port { hears: Some("b"), ..p }, "`b`, which it has not"),
        (|p| Port { hears: Some("a"), ..p }, "`a`, over whose edges nothing is said back"),
        (|p| Port { hears: Some("a"), ..p.back(asked).passive() }, "`a`, over whose edges wishes is said, and it is of numbers"),
    ];
    for (fault, why) in hearing {
        assert_eq!(refused(fault), [format!("component `user`: its input `a` hears what is said over {why}")]);
    }
}

/// A known answer expecting nothing of any output, or standing twice, is refused by its name:
/// either would count as an answer and prove nothing.
#[test]
fn a_known_answer_that_expects_nothing_or_stands_twice_is_refused() {
    let trust = |answers: &'static [(&'static str, Option<u32>)]| {
        let known = |&(name, out): &(&'static str, Option<u32>)| {
            let expect = vec![out.map(|v| known::Expect::Stored(Box::new(v)))];
            known::Known { name, at: vec![], frames: vec![known::Frame { inputs: vec![], expect }] }
        };
        let known = known_maker(move || answers.iter().map(known).collect());
        known::trust(&Component { known, ..stating(&[]) }).expect_err("refused")
    };
    let said = trust(&[("asks", Some(1)), ("empty", None)]);
    assert!(said == "empty expects nothing of any output", "{said}");
    let said = trust(&[("asks", Some(1)), ("asks", Some(1))]);
    assert!(said.starts_with("two known answers are `asks`"), "{said}");
}

/// A knob stating no default is 0 and warned of by its name and its component's, never refused;
/// one stating 0 is not; nor is a knob without a doc, warned of too.
#[test]
fn a_knob_stating_no_default_is_0_and_warned_of() {
    const STATED: KnobDecl = KnobDecl { name: "stated", default: Some(0.0), doc: "a number", range: Some((0.0, 1.0)), ..KnobDecl::NONE };
    const UNSTATED: KnobDecl = KnobDecl { name: "unstated", default: None, ..STATED };
    const WORDLESS: KnobDecl = KnobDecl { name: "wordless", doc: "", ..STATED };
    let warned = |knobs: &'static [KnobDecl]| {
        let make = mr_core::component_maker(|| Component { knobs: knobs.to_vec(), ..stating(&[("is", "reference")]) });
        let lib = Library::new(vec![("number", make)], vec![("number", typed)], vec![]);
        assert_eq!(meta::refused(&lib), Vec::<String>::new());
        meta::warned(&lib)
    };
    assert_eq!((UNSTATED.default_value(), STATED.default_value()), (0.0, 0.0));
    assert_eq!(warned(&[STATED]), Vec::<String>::new());
    let said = ["component `number`: its knob `unstated` states no default, so it is 0", "component `number`: its knob `wordless` does not say what it does (`doc`)"];
    assert_eq!(warned(&[STATED, UNSTATED, WORDLESS]), said);
}

/// A number of a technique or a reference stating neither a range nor modes is refused, by its name
/// and its component's, for its checks would try its default alone; of a generator, which nothing
/// tries at its ends, it is not, nor is one with a range, with modes, or the rank of the free cases.
#[test]
fn a_number_no_check_could_try_beyond_its_default_is_refused() {
    const BARE: KnobDecl = KnobDecl { name: "bare", default: Some(1.0), doc: "a number", ..KnobDecl::NONE };
    const NAMED: KnobDecl = KnobDecl { modes: &[mr_core::Mode { value: 1.0, name: "on" }], ..BARE };
    const RANK: mr_core::Rank = mr_core::Rank { knob: "bare", most: 2 };
    let refused = |is: &'static str, knob: KnobDecl, rank: Option<mr_core::Rank>| {
        let meta: &'static [(&str, &str)] = if is == "technique" { &[] } else { Box::leak(Box::new([("is", is)])) };
        let cases = Cases { rank, ..Default::default() };
        let c = Component { knobs: vec![knob], cases, tested: (is == "technique").then_some("truth"), ..stating(meta) };
        let truth = mr_core::component_maker(|| stating(&[("is", "reference")]));
        let lib = Library::new(vec![("number", mr_core::component_maker(move || c.clone())), ("truth", truth)], vec![("number", typed)], vec![]);
        meta::refused(&lib).into_iter().filter(|why| why.contains("its knob `bare` states neither a range")).collect::<Vec<_>>()
    };
    for is in ["technique", "reference"] {
        let said = refused(is, BARE, None);
        assert!(said.len() == 1 && said[0].starts_with("component `number`"), "{is}: {said:?}");
        assert!(refused(is, KnobDecl { range: Some((0.0, 4.0)), ..BARE }, None).is_empty(), "{is}");
        assert!(refused(is, NAMED, None).is_empty(), "{is}");
    }
    assert!(refused("reference", BARE, Some(RANK)).is_empty());
    assert!(refused("generator", BARE, None).is_empty());
}

struct Idle;
impl mr_core::Backend for Idle {}

/// An API that fuses, as the scalar one does.
fn fusing() -> Vec<(&'static str, mr_core::ApiDecl)> {
    let facts = mr_core::ApiFacts { native: true, shader: false, fuses: true, ties: &[], repeats: &[], band: u32::MAX };
    let decl = mr_core::ApiDecl {
        facts,
        reaches: || vec![mr_core::Reach { device: "host", host: true }],
        open: mr_core::opener(|_| Ok(Box::new(Idle))),
        cache: mr_core::Cache::None("a test's"),
        forms: &[],
        combines: &[],
        misfit: None,
    };
    vec![("host", decl)]
}

/// A port of a type with parts, its scalar code `code`.
fn parted(code: &'static str) -> Port {
    fn variant(_: mr_core::PartBits) -> Port {
        Port::of::<u32>("").category(mr_core::Category::new("tinted numbers", "A number, tinted where asked."))
    }
    let parts = mr_core::Parts {
        parts: &[mr_core::TypePart { name: "tint", doc: "a tint", needs: &[] }],
        variant: mr_core::variant(variant),
        stated: &[],
        members: false,
        input_knobs: &[],
    };
    Port { name: "out", ..variant(0) }.code("host", code).parts(parts)
}

fn tinted() -> NodeType {
    NodeType { doc: "Gives a tinted number.", is: number(), outputs: vec![OutputOf::new("out", EdgeOf::of::<u32>())], form: &[MetaField::IS_COMPARED], ..Default::default() }
}

/// A type with parts is refused, by name, where its scalar code states no `narrow` or no `to`: a
/// build narrows a value, or an element computed in place, to the parts its reader takes, and
/// without them the node would run unfused. An open type, having no element computed in place,
/// is asked for `narrow` alone.
#[test]
fn a_type_with_parts_without_narrow_or_to_is_refused_with_its_name() {
    let giving = |code: &'static str| Component { outputs: vec![parted(code)], ..stating(&[]) };
    let lib = |code: &'static str| Library::new(vec![("tinted", mr_core::component_maker(move || giving(code)))], vec![("tinted", tinted)], fusing());
    let refused = meta::refused(&lib("m::{at}"));
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].contains("`tinted numbers`") && refused[0].contains("`narrow`"), "{refused:?}");
    let element = meta::refused(&lib("m::{at, narrow}"));
    assert_eq!(element.len(), 1, "{element:?}");
    assert!(element[0].contains("`tinted numbers`") && element[0].contains("`to`"), "{element:?}");
    let open = meta::refused(&lib("m::{open}"));
    assert_eq!(open.len(), 1, "{open:?}");
    assert!(open[0].contains("`tinted numbers`") && open[0].contains("`narrow`"), "{open:?}");
    for whole in ["m::{at, narrow, to}", "m::{open, narrow}"] {
        let none = meta::refused(&lib(whole));
        assert!(none.is_empty(), "{whole}: {none:?}");
    }
}

fn passing() -> NodeType {
    let of = EdgeOf::of::<u32>();
    NodeType { doc: "Passes a number.", is: number(), inputs: vec![InputOf::new("a", of)], outputs: vec![OutputOf::new("out", of)], form: &[MetaField::IS_COMPARED], ..Default::default() }
}

/// A component whose function `f` (`domain`, writing `out` as `how`) reads its input at its own
/// index, listing the fusing API; its code `code`, its ports' type's code `port`.
fn user(domain: Domain, how: mr_core::Out, code: &'static str, port: &'static str) -> Component {
    let f = FnDecl {
        reads: vec![In::a.read(Access::AtOwn)],
        writes: vec![Out::out.write(how)],
        apis: vec!["host"],
        ..FnDecl::new("f", domain)
    };
    Component {
        is: number(),
        inputs: vec![Port::of::<u32>(In::a.name()).code("host", port).stored(Stored::new(1, upload, download))],
        outputs: vec![Port::of::<u32>(Out::out.name()).code("host", port)],
        functions: vec![f],
        code: vec![("host", code)],
        ..Component::new("Passes a number.", maker())
    }
}

/// A shape is known by its name, so two of one name are refused with where each stands, in one
/// component, in two of a library and in two nodes of a structure; one shape in all of them is not,
/// nor are two of two names.
#[test]
fn two_shapes_of_one_name_are_refused_naming_both() {
    const ROW: mr_core::Shape = mr_core::Shape::new("row", |w| [w[0], 1]);
    const COLUMN: mr_core::Shape = mr_core::Shape::new("column", |w| [1, w[0]]);
    const OTHER: mr_core::Shape = mr_core::Shape::new("row", |w| [1, w[0]]);
    type Of = &'static mr_core::Shape;
    let over = |shape: Of| Domain::Grid(mr_core::Extent { input: 0, shape });
    let one = move |shape: Of| user(over(shape), mr_core::Out::One, "m::{f}", "t::{at, collect}");
    let lib = |parts: Vec<(&'static str, Component)>| {
        let parts = parts.into_iter().map(|(name, c)| (name, mr_core::component_maker(move || c.clone()))).collect();
        Library::new(parts, vec![("passing", passing)], fusing())
    };
    let named = |e: &str| e.contains("two shapes are named `row`") && e.matches("declarations.rs:").count() == 2;
    let shapes = |lib: &Library| -> Vec<String> { meta::refused(lib).into_iter().filter(|e| e.contains("two shapes")).collect() };
    let within = |then: Of| {
        let mut c = stating(&[("is", "reference")]);
        let how = mr_core::Out::Whole(mr_core::Extent { input: 0, shape: then });
        (c.functions[0].domain, c.functions[0].writes) = (over(&ROW), vec![Write::Output { port: 0, how }]);
        shapes(&Library::new(vec![("number", mr_core::component_maker(move || c.clone()))], vec![("number", typed)], vec![]))
    };
    assert!(within(&ROW).is_empty() && within(&COLUMN).is_empty());
    let e = within(&OTHER);
    assert!(e.len() == 1 && named(&e[0]) && e[0].matches("(in `give`)").count() == 2, "{e:?}");
    for (shape, refused) in [(&ROW, false), (&COLUMN, false), (&OTHER, true)] {
        let lib = lib(vec![("a", one(&ROW)), ("b", one(shape))]);
        let g = mr_core::structure::Structure::default();
        g.add(Planted::A).named("x");
        g.add(Planted::B).named("y");
        let at = |e: &mr_core::Invalid| (e.why == mr_core::Why::Part).then(|| (e.at.clone(), e.reason.clone()));
        let compiled = mr_core::Program::refused(&g.built().unwrap(), &lib, Default::default());
        let (listed, compiled) = (shapes(&lib), compiled.iter().filter_map(at).collect::<Vec<_>>());
        if !refused {
            assert!(listed.is_empty() && compiled.is_empty(), "{listed:?} {compiled:?}");
            continue;
        }
        assert_eq!((listed.len(), compiled.len()), (1, 1), "{listed:?} {compiled:?}");
        for e in [&listed[0], &compiled[0].1] {
            assert!(named(e) && e.contains("(component `a`)") && e.contains("(component `b`)"), "{e}");
        }
        assert_eq!(compiled[0].0, "y");
    }
}

/// What a build of a fusing API needs of a function's code and of its ports' types is refused
/// where the declaration lacks it, naming the function and what is lacking: its element item
/// under some choice of its code, an open function reading at its own index, a function not
/// open writing open functions, an item of a port's type a use takes (`collect` here).
#[test]
fn a_function_whose_build_lacks_an_item_is_refused_naming_it() {
    const ONE: mr_core::Shape = mr_core::Shape::new("one", |_| [1, 1]);
    let grid = Domain::Grid(In::a.extent(&ONE));
    let lib = |c: Component| {
        let c = Arc::new(c);
        Library::new(vec![("user", mr_core::component_maker(move || (*c).clone()))], vec![("passing", passing)], fusing())
    };
    let fine = meta::refused(&lib(user(grid, mr_core::Out::One, "m::{f}", "t::{at, collect}")));
    assert!(fine.is_empty(), "{fine:?}");
    let cases = [
        (user(grid, mr_core::Out::One, "$if a.x\nm::{f}\n$end", "t::{at, collect}"), "element function `f`"),
        (user(Domain::Open, mr_core::Out::Callable, "m::{f}", "t::{at, collect}"), "at its own index though open"),
        (user(grid, mr_core::Out::Callable, "m::{f}", "t::{at, collect}"), "writes open functions to its output `out`"),
        (user(grid, mr_core::Out::One, "m::{f}", "t::{at}"), "states no `collect`"),
    ];
    for (c, why) in cases {
        let refused = meta::refused(&lib(c));
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].contains("function `f`") && refused[0].contains(why), "{why}: {refused:?}");
    }
}

/// Every function a build makes is held to what its build takes, over any domain: one calling
/// open functions once a frame lacking a use's item, one over items lacking the `len` of the
/// input it runs over, are refused naming the function and the item, as is one writing a whole
/// grid, which no build does; each stating them is not, nor one once a frame calling none (never built).
#[test]
fn every_domain_built_is_refused_lacking_what_its_build_takes() {
    let lib = |c: Component| {
        let c = Arc::new(c);
        Library::new(vec![("user", mr_core::component_maker(move || (*c).clone()))], vec![("passing", passing)], fusing())
    };
    let calling = |domain: Domain, port: &'static str| {
        let mut c = user(domain, mr_core::Out::One, "m::{f}", port);
        c.functions[0].reads = vec![In::a.read(Access::Calls)];
        c
    };
    let items = In::a.items();
    const ONE: mr_core::Shape = mr_core::Shape::new("one", |_| [1, 1]);
    let mut whole = calling(Domain::Once, "t::{open, collect}");
    whole.functions[0].writes = vec![Write::Output { port: 0, how: mr_core::Out::Whole(In::a.extent(&ONE)) }];
    let mut once = user(Domain::Once, mr_core::Out::One, "m::{f}", "t::{at}");
    once.functions[0].reads = vec![In::a.read(Access::AtAny)];
    let cases = [
        (calling(Domain::Once, "t::{open}"), Some("states no `collect`")),
        (calling(Domain::Once, "t::{open, collect}"), None),
        (whole, Some("writes the whole grid of its output `out` by one call")),
        (calling(items, "t::{open, collect}"), Some("states no `len`")),
        (calling(items, "t::{open, len, collect}"), None),
        (once, None),
    ];
    for (c, why) in cases {
        let refused = meta::refused(&lib(c));
        match why {
            Some(why) => {
                assert_eq!(refused.len(), 1, "{why}: {refused:?}");
                assert!(refused[0].contains("function `f`") && refused[0].contains(why), "{why}: {refused:?}");
            }
            None => assert!(refused.is_empty(), "{refused:?}"),
        }
    }
}

/// Inputs a node type states to be of the same data are inputs of it, two at least, each in one
/// group: anything else is refused, naming the type and the input.
#[test]
fn inputs_of_the_same_data_are_two_or_more_the_type_has() {
    fn refused(same: &'static [&'static [&'static str]]) -> Vec<String> {
        static SAME: std::sync::Mutex<&'static [&'static [&'static str]]> = std::sync::Mutex::new(&[]);
        *SAME.lock().unwrap() = same;
        fn taking() -> NodeType {
            let same = SAME.lock().unwrap().iter().map(|g| g.to_vec()).collect();
            NodeType { inputs: ["a", "b"].map(|n| InputOf::new(n, EdgeOf::of::<u32>())).to_vec(), input_roles: vec![InputOf::new("d", EdgeOf::of::<u32>())], same, of: vec![("out", vec!["a"])], ..typed() }
        }
        meta::refused(&Library::new(vec![], vec![("number", taking)], vec![]))
    }
    let said = |inputs: &str, why: &str| vec![format!("node type `number` states its inputs {inputs} to be of the same data{why}")];
    assert_eq!(refused(&[&["a", "b"]]), Vec::<String>::new());
    assert_eq!(refused(&[&["a"]]), said("`a`", ": that takes two inputs at least"));
    assert_eq!(refused(&[&["a", "c"]]), said("`a`, `c`", ", but it has no input `c`"));
    assert_eq!(refused(&[&["a", "d"]]), said("`a`, `d`", ", but not every component has the input `d`: each having it states that itself"));
    assert_eq!(refused(&[&["a", "a"]]), said("`a`, `a`", ", but names `a` twice: an input stands in one group, once"));
}

/// What an output's data comes from is stated of outputs and inputs the type has, each once, and
/// where a group of inputs of the same data asks it, at once or through another type, of every
/// type with several inputs: anything else is refused, naming the type and the output.
#[test]
fn what_an_outputs_data_comes_from_is_stated_where_it_is_asked() {
    type Stated = &'static [(&'static str, &'static [&'static str])];
    static OF: std::sync::Mutex<Stated> = std::sync::Mutex::new(&[]);
    fn port<T: 'static>(name: &'static str) -> InputOf {
        InputOf::new(name, EdgeOf::of::<T>())
    }
    // Two numbers into a wide one; the wide one, with a view, into what a group asks for.
    fn first() -> NodeType {
        let of = OF.lock().unwrap().iter().map(|(o, i)| (*o, i.to_vec())).collect();
        NodeType { inputs: vec![port::<u32>("a"), port::<u32>("b")], outputs: vec![OutputOf::new("wide", EdgeOf::of::<u64>())], of, ..typed() }
    }
    fn second() -> NodeType {
        let of = vec![("hit", vec!["wide"])];
        NodeType { is: Some(std::any::TypeId::of::<u8>()), inputs: vec![port::<u64>("wide"), port::<f32>("view")], outputs: vec![OutputOf::new("hit", EdgeOf::of::<i64>())], of, ..typed() }
    }
    fn asking() -> NodeType {
        NodeType { is: Some(std::any::TypeId::of::<u16>()), inputs: vec![port::<i64>("x"), port::<i64>("y")], outputs: vec![OutputOf::new("shown", EdgeOf::of::<f64>())], same: vec![vec!["x", "y"]], ..typed() }
    }
    let refused = |of: Stated, asked: bool| {
        *OF.lock().unwrap() = of;
        let mut types: Vec<(&'static str, mr_core::MakeNodeType)> = vec![("first", first), ("second", second)];
        types.extend(asked.then_some(("asking", asking as mr_core::MakeNodeType)));
        meta::refused(&Library::new(vec![], types, vec![]))
    };
    let unsaid = "node type `first` has several inputs and states not which of them the data of its output `wide` comes from, which inputs expected to be of the same data ask";
    assert_eq!(refused(&[], true), [unsaid]);
    assert_eq!(refused(&[], false), Vec::<String>::new(), "asked by nothing");
    assert_eq!(refused(&[("wide", &["a", "b"])], true), Vec::<String>::new());
    let said = |output: &str, why: &str| format!("node type `first` states what the data of its output `{output}` comes from{why}");
    assert_eq!(refused(&[("wide", &["a", "c"])], false), [said("wide", ", but it has no input `c`")]);
    assert_eq!(refused(&[("wide", &["a", "a"])], false), [said("wide", ", but names `a` twice")]);
    assert_eq!(refused(&[("narrow", &["a"])], false), [said("narrow", ", but it has no output `narrow`")]);
    assert_eq!(refused(&[("wide", &["a"]), ("wide", &["b"])], false), [said("wide", " twice")]);
}

/// An input a node type states to be another's value of the run before names another input of the
/// type, of its edge type and itself fed: anything else is refused, naming the type and both.
#[test]
fn a_value_of_the_run_before_is_of_another_input_of_its_type() {
    type Stated = &'static [(&'static str, &'static str)];
    fn refused(before: Stated) -> Vec<String> {
        static BEFORE: std::sync::Mutex<Stated> = std::sync::Mutex::new(&[]);
        *BEFORE.lock().unwrap() = before;
        fn taking() -> NodeType {
            let words = |name| InputOf::new(name, EdgeOf::of::<u32>());
            NodeType {
                inputs: vec![words("a"), words("b"), words("c"), words("d"), words("l"), InputOf::new("x", EdgeOf::of::<f32>())],
                input_roles: vec![words("y")],
                same: vec![vec!["a", "d"]],
                of: vec![("out", vec!["a"])],
                before: BEFORE.lock().unwrap().to_vec(),
                ..typed()
            }
        }
        // Whose input `l` is a list, and `y` its own.
        let own = || {
            let words = ["a", "b", "c", "d"].map(Port::of::<u32>);
            let own = [Port::of::<f32>("x"), Port::of::<u32>("l").list(), Port::of::<u32>("y").optional()];
            Component { inputs: words.into_iter().chain(own).collect(), ..stating(&[]) }
        };
        meta::refused(&Library::new(vec![("number", mr_core::component_maker(own))], vec![("number", taking)], vec![]))
    }
    let said = |then: &str, now: &str, why: &str| format!("node type `number` states its input `{then}` to be the value of `{now}` of the run before{why}");
    assert_eq!(refused(&[("b", "a"), ("c", "a")]), Vec::<String>::new());
    assert_eq!(refused(&[("b", "e")]), [said("b", "e", ", but it has no input `e`")]);
    assert_eq!(refused(&[("e", "a")]), [said("e", "a", ", but it has no input `e`")]);
    assert_eq!(refused(&[("x", "a")]), [said("x", "a", ", but they are of edge types f32 and u32")]);
    assert_eq!(refused(&[("y", "a")]), [said("y", "a", ", but not every component has the input `y`: each having it states that itself")]);
    assert_eq!(refused(&[("l", "a")]), [said("l", "a", ", but `l` is a list, whose members have no values of before one by one")]);
    assert_eq!(refused(&[("b", "b")]), [said("b", "b", ": that is itself")]);
    assert_eq!(refused(&[("b", "a"), ("c", "b")]), [said("c", "b", ", but `b` is a value of the run before itself")]);
    assert_eq!(refused(&[("b", "a"), ("b", "c")]), [said("b", "c", ", but states what `b` is twice")]);
    assert_eq!(refused(&[("d", "b")]), [said("d", "b", ", and to be of the same data as others: it is of the data `b` is")]);
}

/// A component states these of its inputs and outputs where one of them is of a role not every
/// component of its type has, each once with what the type states: one it has not, one the type states
/// too, and what is of required ones alone, the type's to state, are refused, naming the component.
#[test]
fn a_component_states_what_is_so_of_its_own_roles() {
    mr_core::roles! { in { a, b, c, d, own, absent } out { out, more } }
    fn number_of() -> NodeType {
        let role = |n| InputOf::new(n, EdgeOf::of::<u32>());
        NodeType {
            inputs: ["a", "b", "c", "d"].map(role).to_vec(),
            input_roles: ["own", "absent"].map(role).to_vec(),
            output_roles: vec![OutputOf::new("more", EdgeOf::of::<u32>())],
            same: vec![vec!["a", "b"]],
            of: vec![("out", vec!["a"])],
            ..typed()
        }
    }
    let refused = |own: OwnFacts| {
        let made = move || {
            let mut c = Component { own: own.clone(), ..stating(&[]) };
            c.inputs = ["a", "b", "c", "d"].map(Port::of::<u32>).into_iter().chain([Port::of::<u32>("own").optional()]).collect();
            c.outputs.push(Port::of::<u32>("more"));
            c.functions[0].writes.push(Out::more.write(mr_core::Out::One));
            c
        };
        meta::refused(&Library::new(vec![("one", mr_core::component_maker(made))], vec![("number", number_of)], vec![]))
    };
    let more = || OwnFacts::default().of(Out::more, [In::own]);
    let same = |why: &str| vec![format!("component `one` states its inputs {why}")];
    assert_eq!(refused(more().same([In::c, In::own])), Vec::<String>::new());
    assert_eq!(refused(more().before(In::own, In::a)), Vec::<String>::new());
    assert_eq!(refused(more().same([In::c, In::absent])), same("`c`, `absent` to be of the same data, but it has no input `absent`"));
    assert_eq!(refused(more().same([In::a, In::own])), same("`a`, `own` to be of the same data, but names `a` twice: an input stands in one group, once"));
    assert_eq!(refused(more().same([In::c, In::d])), same("`c`, `d` to be of the same data, all of which every component of its type has: the type states that"));
    let of = |output: &str, why: &str| format!("component `one` states what the data of its output `{output}` comes from{why}");
    assert_eq!(refused(more().of(Out::out, [In::own])), [of("out", " twice")]);
    let unsaid = "component `one` has several inputs and states not which of them the data of its output `more` comes from, which inputs expected to be of the same data ask";
    assert_eq!(refused(OwnFacts::default()), [unsaid]);
}

/// An edge type is of the library by its declaration: one no component carries is among the
/// types an input node may be of, its knobs are among those declared, its generators are asked
/// for, and what is wrong with it is refused and warned of, each naming it.
#[test]
fn an_edge_type_no_component_carries_is_walked() {
    fn lone(names: [&'static str; 2]) -> Library {
        let knob = |name| mr_core::InputKnob { knob: mr_core::KnobDecl { name, ..mr_core::KnobDecl::NONE }, apply: |_, _, _| {}, member: "", recompiles: false, widens: false };
        let stored = Stored { input_knobs: names.map(knob).to_vec().leak(), checks: Some(&[]), ..Stored::new(1, upload, download) };
        let category = mr_core::Category::new("lone numbers", "A number nobody carries.");
        let port = Port::of::<u32>("").category(category).stored(stored).generators(&["absent"]).modes(mr_core::asking::Modes::SYNCHRONOUS).nothing_back();
        Library::new(vec![], vec![], vec![]).with_edges(vec![("lone", vec![port])])
    }
    let sound = lone(["low", "high"]);
    assert!(mr_core::input::stored_type(&sound, "lone numbers").is_ok());
    assert_eq!(meta::refused(&sound), Vec::<String>::new());
    assert!(meta::knobs(&sound).iter().any(|(of, knobs)| of == "edge type `lone numbers`" && knobs.len() == 2));
    assert!(meta::warned(&sound).iter().any(|w| w.contains("edge type `lone numbers`")), "{:?}", meta::warned(&sound));
    assert_eq!(meta::unfed(&sound), ["edge type `lone numbers` lists `absent`, which is no generator of the library"]);
    let twice = meta::refused(&lone(["low", "low"]));
    assert!(matches!(&twice[..], [why] if why.contains("edge type `lone numbers`") && why.contains("`low`")), "{twice:?}");
    let nothing = Library::new(vec![], vec![], vec![]).with_edges(vec![("mute", vec![])]);
    assert_eq!(meta::refused(&nothing), ["edge type `mute` declares no port: nothing says what it carries"]);
}
