//! Members on the GPU: a planted type of members, `nest`, its member `a` a value of open
//! functions (`get(k)`) and its member `inner` a type of members again, whose member `u` is
//! such a value. A provider gives each member's functions where it is held, named in its WGSL
//! as `$self.out.a.get` and `$self.out.inner.u.get`; one reader calls `$t.a.get`, another
//! `$t.inner.u.get`, over a grid. On the CPU and in a unit on the GPU, every value equals.
//! And a node giving one stored member alone (`duo`, its member `a`) is known, asked for its
//! state, compared with its reference, and drawn into
//! sampled pipelines as one giving a value of that member's type is.
//! And a node reading two members, each in another member of the value (`tree`: `x.a` and
//! `y.b`), is handed both, in its dynamic code, built and for its known answers.
use mr_testing::{stored_words, unopened};
use std::any::{Any, TypeId};
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use mr_core::EdgeFn;
use mr_core::scoring::{Bench, Sampling, Score, check};
use mr_core::pipeline::{AppliesTo as _, Part as _, Settings};
use mr_core::{PortRole, picked};
use mr_core::known::{self, Expect, KnownRun, Known, given};
use mr_core::{
    Access, Category, Node, Domain, DynInstance, EdgeOf, FnDecl, BuiltPipeline, InputOf,
    InputRole, Io, KnobDecl, Library, MetaField, NodeType, Options, OutputOf, OutputRole, Parts,
    Port, Read, Stored, TypePart, Value, Write,
};
use mr_parts::passed;
use mr_testing::planted::{self, nested};
use mr_testing::{built, placed};

mr_core::roles! { in { t, size, r#in, hint, a, b, now, before, beside, v } out { out, v, size } }

mr_core::parts! {
    Planted {
        Size = "size", GiveNest = "give_nest", MemberSource = "seeded_member",
        WordsSource = "words_source", TakesHint = "takes_hint", More = "more", Few = "few",
        Minus = "minus", Ramp = "ramp", Plant = "plant", ReadTree = "read_tree", ReadA = "read_a",
        ReadU = "read_u",
    }
}

const N: u32 = 16;

fn apis() -> (&'static str, &'static str) {
    mr_testing::planted::apis(&mr_parts::library())
}

/// Values by index.
type Get = Arc<dyn Fn(u32) -> u32 + Send + Sync>;

struct Nest;
struct Inner;
struct A(Get);
struct U(Get);

const NEST: &[TypePart] = &[
    TypePart { name: "a", doc: "a member of open functions", needs: &[] },
    TypePart { name: "inner", doc: "a member of members", needs: &[] },
];
const INNER: &[TypePart] = &[TypePart { name: "u", doc: "a member of open functions", needs: &[] }];

/// What a member of open functions is asked.
const GET: &[EdgeFn] = &[EdgeFn::closure("get", &[("k", passed::COUNT)], passed::COUNT)];

fn inner_variant(held: mr_core::PartBits) -> Port {
    match held {
        1 => Port::of::<U>("").functions(GET).category(Category::new("nest inner u", "values by index")),
        _ => Port::of::<Inner>("").category(Category::new("nest inner", "a member of members")),
    }
}

fn nest_variant(held: mr_core::PartBits) -> Port {
    match held {
        1 => Port::of::<A>("").functions(GET).category(Category::new("nest a", "values by index")),
        2 => inner_variant(0).parts(Parts { parts: INNER, variant: mr_core::variant(inner_variant), stated: &[], members: true, input_knobs: &[] }),
        _ => Port::of::<Nest>("").category(Category::new("nest", "a member and a member of members")),
    }
}

fn nest(name: &'static str) -> Port {
    Port { name, ..nest_variant(0) }.parts(Parts { parts: NEST, variant: mr_core::variant(nest_variant), stated: &[], members: true, input_knobs: &[] })
}

/// A list of words: one `u32` per element.
fn list(name: &'static str) -> Port {
    planted::list(name, apis())
}

fn node(
    inputs: Vec<Port>,
    outputs: Vec<Port>,
    f: FnDecl,
    new: impl Fn(&mr_core::Knobs) -> Box<dyn DynInstance> + Send + Sync + 'static,
    wgsl: &'static str,
) -> Node {
    planted::node(inputs, outputs, vec![f], new, "", wgsl, apis())
}

fn of_a(k: u32) -> u32 {
    k * 2 + 1
}

fn of_u(k: u32) -> u32 {
    k * 3 + 5
}

/// Gives each member held: `a` by [`of_a`], `inner.u` by [`of_u`].
struct Give(Option<PortRole>, Option<PortRole>);

impl DynInstance for Give {
    fn call(&mut self, _: usize, io: &mut Io) {
        if let Some(a) = self.0 {
            io.write(a, A(Arc::new(of_a)));
        }
        if let Some(u) = self.1 {
            io.write(u, U(Arc::new(of_u)));
        }
    }
}

const GIVE_WGSL: &str = "
$holds out.a
fn $self.out.a.get(k: u32) -> u32 { return k * 2u + 1u; }
$end
$holds out.inner.u
fn $self.out.inner.u.get(k: u32) -> u32 { return k * 3u + 5u; }
$end
";

fn give() -> Node {
    let f = FnDecl {
        writes: vec![Out::out.write(mr_core::Out::Callable)],
        apis: vec![apis().0, apis().1],
        ..FnDecl::new("nest", Domain::Open)
    };
    let new = |k: &mr_core::Knobs| {
        let u = k.member_written(Out::out, "inner").and_then(|i| k.member_written(i, "u"));
        Box::new(Give(k.member_written(Out::out, "a"), u)) as Box<dyn DynInstance>
    };
    node(vec![], vec![nest("out").gives("a").gives("inner.u")], f, new, GIVE_WGSL)
}

/// Per index `k`: the member read at `k`, plus 100.
struct Reader(PortRole, fn(&Value) -> &Get);

impl DynInstance for Reader {
    fn call(&mut self, _: usize, io: &mut Io) {
        let get = (self.1)(io.read_value(self.0).expect("its member given")).clone();
        io.write(Out::out, io.places().map(|px| get(px[0]) + 100).collect::<Vec<u32>>());
    }
}

fn reader(
    part: &'static str,
    at: fn(&mr_core::Knobs) -> Option<PortRole>,
    get: fn(&Value) -> &Get,
    wgsl: &'static str,
) -> Node {
    let f = FnDecl {
        reads: vec![In::t.read(Access::Calls)],
        writes: vec![Out::out.write(mr_core::Out::One)],
        apis: vec![apis().0, apis().1],
        ..FnDecl::new("read", Domain::Grid(In::size.extent(&planted::FLAT)))
    };
    let new = move |k: &mr_core::Knobs| Box::new(Reader(at(k).expect("its member held"), get)) as Box<dyn DynInstance>;
    node(vec![list("size"), nest("t").reads(part)], vec![list("out")], f, new, wgsl)
}

fn read_a() -> Node {
    reader(
        "a",
        |k| k.member_read(In::t, "a"),
        |v| &v.downcast_ref::<A>().expect("a").0,
        "fn $self.read(px: vec2<u32>, extent: vec2<u32>) -> u32 { return $t.a.get(px.x) + 100u; }\n",
    )
}

fn read_u() -> Node {
    reader(
        "inner.u",
        |k| k.member_read(k.member_read(In::t, "inner")?, "u"),
        |v| &v.downcast_ref::<U>().expect("u").0,
        "fn $self.read(px: vec2<u32>, extent: vec2<u32>) -> u32 { return $t.inner.u.get(px.x) + 100u; }\n",
    )
}

fn library() -> Library {
    let mut lib = mr_parts::library();
    lib.nodes_mut().extend([
        (Planted::Size.name(), mr_core::node_maker(|| planted::size(&[N, 1], apis()))),
        (Planted::GiveNest.name(), mr_core::node_maker(give)),
        (Planted::ReadA.name(), mr_core::node_maker(read_a)),
        (Planted::ReadU.name(), mr_core::node_maker(read_u)),
    ]);
    lib
}

/// The planted pipeline, its provider and readers in unit `gpu` if `gpu`; `readers` of them.
fn pipeline(gpu: bool, readers: &[Planted]) -> BuiltPipeline {
    built(|s| {
        let gpu = gpu.then(|| s.unit(&["gpu"]));
        let n = s.add(Planted::Size).named("n");
        let t = placed(s.add(Planted::GiveNest).named("t"), gpu);
        for r in readers {
            let reader = placed(s.add(*r).named(r.name()), gpu);
            reader.read(In::size, n.out(Out::size));
            reader.read(In::t, t.out(Out::out));
            s.output(reader.out(Out::out)).named(r.name());
        }
    })
}

/// A reader by name and the values it reads, before it adds 100.
type Reads = (Planted, fn(u32) -> u32);

/// A node giving members and nodes reading a member and a member of a member, by the open
/// functions of each, equal on the CPU and on the GPU; read alone, each member is given alone.
#[test]
fn members_and_members_of_members_are_given_and_read_on_the_gpu_by_their_dotted_names() {
    let lib = library();
    let want = |f: fn(u32) -> u32| (0..N).map(|k| f(k) + 100).collect::<Vec<u32>>();
    let (a, u): (Reads, Reads) = ((Planted::ReadA, of_a), (Planted::ReadU, of_u));
    for on_gpu in [false, true] {
        for readers in [&[a, u][..], &[a], &[u]] {
            let names: Vec<Planted> = readers.iter().map(|r| r.0).collect();
            let what = format!("{names:?} {}", if on_gpu { "on the gpu" } else { "on the cpu" });
            let mut p = match mr_core::CompiledPipeline::compile(&pipeline(on_gpu, &names), &lib) {
                Ok(p) => p,
                Err(e) if on_gpu && unopened(&e) => {
                    eprintln!("SKIPPED on the GPU: {e:?}");
                    return;
                }
                Err(e) => panic!("{what}: {e:?}"),
            };
            for run in 0..2 {
                let out = stored_words(&mut p);
                for (r, f) in readers {
                    assert_eq!(out[r.name()], want(*f), "{what}, run {run}");
                }
            }
        }
    }
}

/// A type of members, its member `a` a stored value ([`Listed`]).
struct Duo;
#[derive(Clone, Debug, PartialEq)]
struct Listed(Vec<u32>);

const DUO: &[TypePart] = &[
    TypePart { name: "a", doc: "a stored member", needs: &[] },
    TypePart { name: "b", doc: "a member nothing here gives", needs: &[] },
];

fn listed(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Listed>().expect("a member").0.clone();
    let download = |w: &[u32], _: Option<Value>, _: mr_core::PartBits| Box::new(Listed(w.to_vec())) as Value;
    Port::of::<Listed>(name)
        .category(Category::new("duo a", "a stored member"))
        .stored(Stored {
            input_knobs: &[planted::sight::PRECISION],
            ..Stored::new(1, upload, download)
        })
}

fn duo_variant(held: mr_core::PartBits) -> Port {
    match held {
        1 => listed(""),
        2 => Port::of::<A>("").functions(GET).category(Category::new("duo b", "values by index")),
        _ => Port::of::<Duo>("").category(Category::new("duo", "two members")),
    }
}

fn duo(name: &'static str) -> Port {
    Port { name, ..duo_variant(0) }
        .parts(Parts { parts: DUO, variant: mr_core::variant(duo_variant), stated: &[], members: true, input_knobs: &[] })
}

/// Each item of `duo.a` plus one, the last `off` more; the values alone where nothing is read.
struct Up {
    generates: bool,
    off: u32,
    ran: u32,
}

impl DynInstance for Up {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.ran += 1;
        let mut v = if self.generates { (0..9).map(|k| k * self.ran).collect() } else { io.read::<Listed>(In::r#in).0.clone() };
        v.iter_mut().for_each(|x| *x += 1);
        if let Some(last) = v.last_mut() {
            *last += self.off;
        }
        io.write(Out::out, Listed(v));
    }
}

fn answers() -> Vec<Known> {
    let run = |v: &[u32], w: &[u32]| KnownRun {
        inputs: vec![given(Listed(v.to_vec()))],
        expect: vec![Some(Expect::stored(Listed(w.to_vec())))],
    };
    vec![
        Known { name: "two", at: vec![], runs: vec![run(&[1, 5], &[2, 6])] },
        Known { name: "one", at: vec![], runs: vec![run(&[7], &[8])] },
    ]
}

/// The node [`Up`] adding `off` more, stating itself as `is`.
fn up(is: &'static [(&'static str, &'static str)], off: u32) -> Node {
    let generates = is == [("is", "generator")];
    let inputs = if generates { vec![] } else { vec![duo("in").reads("a")] };
    let state = if generates { vec![Write::State] } else { vec![] };
    let f = FnDecl {
        reads: if generates { vec![Read::State] } else { vec![Read::Input { input: 0, how: Access::AtAny }] },
        writes: [state, vec![Out::out.write(mr_core::Out::Emit)]].concat(),
        apis: vec![apis().0],
        ..FnDecl::new("up", Domain::Once)
    };
    Node {
        meta: is,
        tested: is.is_empty().then_some("up_reference"),
        ..node(inputs, vec![duo("out").gives("a")], f, move |_| Box::new(Up { generates, off, ran: 0 }), "")
    }
}

/// The ports a planted node type takes or gives.
type Ports = Vec<(&'static str, EdgeOf)>;

/// A planted node type known by `T`.
fn planted_type<T: Any>(inputs: Ports, outputs: Ports, fields: &'static [MetaField]) -> NodeType {
    let inputs = inputs.into_iter().map(|(name, e)| InputOf::new(name, e)).collect();
    let outputs = outputs.into_iter().map(|(name, e)| OutputOf::new(name, e)).collect();
    NodeType { doc: "planted", is: Some(TypeId::of::<T>()), inputs, outputs, fields, ..Default::default() }
}

fn duo_library() -> Bench {
    fn ty<T: Any>(inputs: Ports) -> NodeType {
        planted_type::<T>(inputs, vec![("out", EdgeOf::of::<Listed>())], &[MetaField::IS_COMPARED])
    }
    let mut lib = mr_testing::library();
    lib.types_mut().extend([
        ("planted_duo", (|| NodeType { fields: &[MetaField::IS_SOURCE], ..ty::<Duo>(vec![]) }) as fn() -> NodeType),
        ("planted_up", || ty::<Up>(vec![("in", EdgeOf::of::<Listed>())])),
    ]);
    lib.nodes_mut().extend([
        ("duo_values", mr_core::node_of::<Duo>(|| up(&[("is", "generator")], 0))),
        ("up_reference", mr_core::node_of::<Up>(|| up(&[("is", "reference")], 0))),
        ("up_right", mr_core::node_of::<Up>(|| up(UNSTATED, 0))),
        ("up_wrong", mr_core::node_of::<Up>(|| up(UNSTATED, 3))),
    ]);
    lib.feeding(&duo("duo"), &["duo_values"]).knowing("up_reference", answers)
}

/// A known answer states the member's value, word for word in its stored form: the right one
/// is trusted, one giving another value is not.
#[test]
fn a_node_giving_one_stored_member_is_held_to_its_known_answers() {
    let worked = known::known_maker(answers);
    assert_eq!(known::trust_reference(&up(&[("is", "reference")], 0), &worked), Ok(2));
    let why = known::trust(&up(UNSTATED, 3), &worked).expect_err("another value");
    assert!(why.contains("element 1: [9], expected [6]"), "{why}");
}

/// A function giving one stored member is seen to read its state unsaid by what it gives, and
/// a knob needing recompilation of the member it reads reaches the node made for its answers.
#[test]
fn a_node_giving_one_stored_member_is_seen_to_read_its_state() {
    let mut c = up(&[("is", "generator")], 0);
    c.functions[0].reads.clear();
    let why = known::undeclared_state_reads(&mr_testing::library(), &c, &known::known_reads(&c, &known::known_maker(Vec::new)), &|_, _| None).expect_err("unsaid");
    assert!(why.contains("`out` differs"), "{why}");
    let mut c = up(UNSTATED, 0);
    c.new = mr_core::instance_maker(|k| {
        assert!(k.recompiled("precision").is_some(), "its member's knob reaches it");
        Box::new(Up { generates: false, off: 0, ran: 0 })
    });
    assert_eq!(known::trust(&c, &known::known_maker(answers)), Ok(2));
}

/// The check compares the member given with the reference's, under the output's own name, and
/// counts what it changes of the member read; a wrong value is found.
#[test]
fn a_technique_giving_one_stored_member_is_scored_against_its_reference() {
    let lib = duo_library();
    let sampling = Sampling { seeds: vec![1, 2], runs: 3, ways: Sampling::WAYS };
    let fraction = |name: &str| {
        let scores = check(&lib, name, &sampling);
        assert!(!scores.is_empty(), "{name}: no score");
        let of = |s: &Score| {
            let ideal = s.outcome.as_ref().unwrap_or_else(|e| panic!("{s}: {e}"));
            assert_eq!(ideal.outputs.iter().map(|o| o.output.as_str()).collect::<Vec<_>>(), ["out"], "{s}");
            assert_eq!(ideal.outputs[0].changed.len(), 1, "{s}: what it changed of its input is counted");
            (ideal.equal, ideal.total)
        };
        scores.iter().map(of).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    };
    let (equal, total) = fraction("up_right");
    assert!(total > 0 && equal == total, "{equal} of {total}");
    let (equal, total) = fraction("up_wrong");
    assert_eq!(equal * 9, total * 8, "one item of nine wrong: {equal} of {total}");
}

/// Nine times its seed, as the member's value (`MEMBER`) or as a list of words.
struct Seeded<const MEMBER: bool>(u32);

impl<const MEMBER: bool> DynInstance for Seeded<MEMBER> {
    fn call(&mut self, _: usize, io: &mut Io) {
        let v = vec![self.0; 9];
        if MEMBER { io.write(Out::out, Listed(v)) } else { io.write(Out::out, v) }
    }
}

fn seeded<const MEMBER: bool>() -> Node {
    let f = FnDecl {
        writes: vec![Write::Output { port: 0, how: mr_core::Out::Emit }],
        apis: vec![apis().0],
        ..FnDecl::new("seeded", Domain::Once)
    };
    let out = if MEMBER { listed("out") } else { list("out") };
    Node {
        meta: &[("is", "generator")],
        knobs: vec![KnobDecl { name: "seed", default: Some(1.0), doc: "which values", ..Default::default() }],
        ..node(vec![], vec![out], f, |k| Box::new(Seeded::<MEMBER>(k.get("seed") as u32)), "")
    }
}

/// Each item of its first input plus one, taking no `hint` (`None`); taking it, plus two where it
/// is bound to a value beginning as the first input's does, plus one and what `Some` says more
/// where it is not connected.
struct Hinted(Option<u32>);

impl DynInstance for Hinted {
    fn call(&mut self, _: usize, io: &mut Io) {
        let v = io.read::<Listed>(In::r#in).0.clone();
        let more = match self.0 {
            Some(unbound) if io.read_value(In::hint).is_none() => unbound,
            Some(_) => u32::from(io.read::<Vec<u32>>(In::hint)[0] == v[0]),
            None => 0,
        };
        io.write(Out::out, Listed(v.iter().map(|x| x + 1 + more).collect()));
    }
}

fn hinted(is: &'static [(&'static str, &'static str)], hint: Option<u32>) -> Node {
    let read = |input| Read::Input { input, how: Access::AtAny };
    let mut inputs = vec![listed("in")];
    if hint.is_some() {
        inputs.push(list("hint").optional());
    }
    let f = FnDecl {
        reads: (0..inputs.len()).map(read).collect(),
        writes: vec![Out::out.write(mr_core::Out::Emit)],
        apis: vec![apis().0],
        ..FnDecl::new("hinted", Domain::Once)
    };
    Node {
        meta: is,
        tested: is.is_empty().then_some("hinted_reference"),
        ..node(inputs, vec![listed("out")], f, move |_| Box::new(Hinted(hint)), "")
    }
}

/// The [`answers`] with no `hint` connected.
fn unhinted() -> Vec<Known> {
    let mut all = answers();
    all.iter_mut().flat_map(|k| &mut k.runs).for_each(|f| f.inputs.push(None));
    all
}

const REFERENCE: &[(&str, &str)] = &[("is", "reference")];
/// Of what names the reference it is compared with.
const UNSTATED: &[(&str, &str)] = &[];

/// The planted library with the generators [`Hinted`] is fed by, its type naming the `hint` some
/// nodes have, and the answers of its reference, which lacks that input.
fn hinted_library() -> Bench {
    let mut lib = duo_library();
    lib.nodes_mut().retain(|(name, _)| !name.starts_with("up_"));
    let words = || planted_type::<Seeded<false>>(vec![], vec![("out", EdgeOf::of::<Vec<u32>>())], &[MetaField::IS_SOURCE]);
    lib.types_mut().push(("planted_words", words));
    mr_testing::retyped(&mut lib, "planted_up", || {
        let mut ty = planted_type::<Up>(vec![("in", EdgeOf::of::<Listed>())], vec![("out", EdgeOf::of::<Listed>())], &[MetaField::IS_COMPARED]);
        ty.input_roles.push(InputOf::new("hint", EdgeOf::of::<Vec<u32>>()));
        ty
    });
    lib.nodes_mut().extend([
        ("seeded_member", mr_core::node_of::<Duo>(seeded::<true>)),
        ("seeded_words", mr_core::node_of::<Seeded<false>>(seeded::<false>)),
    ]);
    lib.feeding(&listed("in"), &["seeded_member"])
        .feeding(&list("hint"), &["seeded_words"])
        .knowing("hinted_reference", answers)
}

/// An optional input the reference lacks, of no feature, makes no other node type: the node is
/// compared with the reference, and fed that input alone, with a value other than the paired
/// one's (every item is wrong where it is not).
#[test]
fn an_optional_input_the_reference_lacks_is_fed_to_the_checked_node_alone() {
    let mut lib = hinted_library();
    lib.nodes_mut().extend([
        ("hinted_reference", mr_core::node_of::<Up>(|| hinted(REFERENCE, None))),
        ("hinted", mr_core::node_of::<Up>(|| hinted(UNSTATED, Some(0)))),
    ]);
    let made = lib.made();
    let ty = |name| made.type_name(made.parts.iter().find(|p| p.name == name).expect("planted"));
    assert_eq!((ty("hinted"), ty("hinted_reference")), (Some("planted_up"), Some("planted_up")));
    let scores = check(&lib, "hinted", &Sampling { seeds: vec![1, 2], runs: 2, ways: Sampling::WAYS });
    assert!(!scores.is_empty(), "no score");
    for s in scores {
        let ideal = s.outcome.as_ref().unwrap_or_else(|e| panic!("{s}: {e}"));
        assert!(ideal.total > 0 && ideal.equal == ideal.total, "{s}");
    }
}

/// An optional input nothing can feed fails the check, naming the node, the input and why each
/// generator its type is fed by does not: none given a value of the type, or none fed at all.
/// Nothing is scored without it, unsaid.
#[test]
fn an_optional_input_no_generator_feeds_fails_the_check() {
    const OTHER: &[&str] = &["seeded_member", "absent"];
    for (generators, why) in [
        (OTHER, "`seeded_member` gives no value of it; `absent` is no generator of the library"),
        (&[], "no generator feeds its type"),
    ] {
        let mut lib = hinted_library().feeding(&list("hint"), generators);
        lib.nodes_mut().extend([
            ("hinted_reference", mr_core::node_of::<Up>(|| hinted(REFERENCE, None))),
            ("hinted", mr_core::node_of::<Up>(|| hinted(UNSTATED, Some(0)))),
        ]);
        let scores = check(&lib, "hinted", &Sampling { seeds: vec![1], runs: 1, ways: Sampling::WAYS });
        assert!(!scores.is_empty(), "no score");
        for s in scores {
            let e = s.outcome.as_ref().expect_err("scored without its hint, unsaid");
            assert!(!e.unreachable && e.why.contains("`hinted`") && e.why.contains("`hint`") && e.why.contains(why), "{e}");
        }
    }
}

/// So does one of a generator the node is fed by, however far back: it is named, with the input
/// and why nothing gives it. A generator lacking a value it needs is none of those feeding it, whatever
/// else it lacks.
#[test]
fn an_optional_input_of_a_generator_nothing_feeds_fails_the_check() {
    const NONE: &[&str] = &[];
    const ITSELF: &[&str] = &["starved"];
    fn roles() -> Vec<InputOf> {
        [("over", EdgeOf::of::<Vec<u32>>()), ("hint", EdgeOf::of::<nested::A>()), ("more", EdgeOf::of::<nested::A>())].map(|(n, e)| InputOf::new(n, e)).into()
    }
    // Of the type of the hints, which nothing but what is named here feeds.
    let hint = |name| Port { name, ..x_variant(1) };
    // What feeds the node, the generators of the starved one's hint, whether it needs another
    // input too that nothing feeds, and why the check fails, if it does.
    for (feeding, hints, needed, why) in [
        (&["starved"][..], NONE, false, Some("no generator feeds its type")),
        (&["starved"], ITSELF, false, Some("`starved` gives no value of it")),
        (&["over_starved"], NONE, false, Some("no generator feeds its type")),
        (&["seeded_member", "starved"], NONE, false, Some("no generator feeds its type")),
        (&["seeded_member", "starved"], NONE, true, None),
    ] {
        let mut lib = hinted_library().feeding(&listed("in"), feeding).feeding(&hint("hint"), hints).feeding(&list("over"), ITSELF);
        for (ty, is) in lib.types_mut().iter_mut() {
            match *ty {
                "planted_duo" => *is = || NodeType { input_roles: roles(), ..planted_type::<Duo>(vec![], vec![("out", EdgeOf::of::<Listed>())], &[MetaField::IS_SOURCE]) },
                "planted_words" => *is = || NodeType { input_roles: roles(), ..planted_type::<Seeded<false>>(vec![], vec![("out", EdgeOf::of::<Vec<u32>>())], &[MetaField::IS_SOURCE]) },
                _ => {}
            }
        }
        let reading = |c: Node, inputs: Vec<Port>| {
            let mut c = c;
            c.functions[0].reads = (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect();
            Node { inputs, ..c }
        };
        let starving = move || [hint("hint").optional()].into_iter().chain(needed.then(|| hint("more"))).collect();
        // It gives the words the one over it reads, or the member the node does.
        let starved = match feeding.contains(&"over_starved") {
            true => mr_core::node_of::<Seeded<false>>(move || reading(seeded::<false>(), starving())),
            false => mr_core::node_of::<Duo>(move || reading(seeded::<true>(), starving())),
        };
        lib.nodes_mut().extend([
            ("starved", starved),
            ("over_starved", mr_core::node_of::<Duo>(move || reading(seeded::<true>(), vec![list("over")]))),
            ("hinted_reference", mr_core::node_of::<Up>(|| hinted(REFERENCE, None))),
            ("hinted", mr_core::node_of::<Up>(|| hinted(UNSTATED, None))),
        ]);
        let scores = check(&lib, "hinted", &Sampling { seeds: vec![1], runs: 1, ways: Sampling::WAYS });
        assert!(!scores.is_empty(), "no score");
        for s in scores {
            match (why, &s.outcome) {
                (None, Ok(ideal)) => assert!(ideal.total > 0 && ideal.equal == ideal.total, "{s}"),
                (Some(why), Err(e)) => assert!(!e.unreachable && e.why.contains("generator `starved`") && e.why.contains("`hint`") && e.why.contains(why), "{e}"),
                (_, outcome) => panic!("{feeding:?}, {hints:?}: {outcome:?}"),
            }
        }
    }
}

/// An optional input of no feature is fed one way more, not connected, the others fed as ever: a
/// node wrong only there scores less, whether or not its reference takes that input, and one right
/// there scores fully.
#[test]
fn a_node_wrong_only_where_an_optional_input_is_not_connected_is_found() {
    for (reference, more) in [(None, 0), (None, 3), (Some(0), 0), (Some(0), 3)] {
        let mut lib = hinted_library();
        if reference.is_some() {
            lib = lib.knowing("hinted_reference", unhinted);
        }
        lib.nodes_mut().extend([
            ("hinted_reference", mr_core::node_of::<Up>(move || hinted(REFERENCE, reference))),
            ("hinted", mr_core::node_of::<Up>(move || hinted(UNSTATED, Some(more)))),
        ]);
        let scores = check(&lib, "hinted", &Sampling { seeds: vec![1, 2], runs: 2, ways: Sampling::WAYS });
        assert_eq!(scores.len(), 1, "the way is no key of its own");
        let ideal = scores[0].outcome.as_ref().unwrap_or_else(|e| panic!("{}: {e}", scores[0]));
        let unfed = ideal.fed.iter().filter(|f| f.iter().any(|p| p == "hint: not connected")).count();
        assert_eq!(unfed, 1, "{:?}", ideal.fed);
        let wrong = if more > 0 { ideal.total / ideal.fed.len() } else { 0 };
        assert_eq!(ideal.equal, ideal.total - wrong, "a reference taking {reference:?}, {more} more: {}", scores[0]);
    }
}

/// The words of [`Seeded`] at its default seed, counting its runs.
struct Counted(Arc<AtomicU32>);

impl DynInstance for Counted {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0.fetch_add(1, Ordering::Relaxed);
        io.write(Out::out, vec![1u32; 9]);
    }
}

/// An edge into an optional input is never refused, though the type's reference takes that input:
/// while a node lacking it stands there, put there by a setting, the edge is unread and its
/// writer, read by nobody else, does not run; the pipeline and its text hold it, so that the
/// node having the input, set again, reads it as before.
#[test]
fn an_edge_into_an_optional_input_waits_unread_for_a_node_having_it() {
    let runs = Arc::new(AtomicU32::new(0));
    let mut lib = hinted_library();
    let counted = runs.clone();
    lib.nodes_mut().extend([
        (Planted::WordsSource.name(), mr_core::node_maker(move || {
            let runs = counted.clone();
            Node { new: Arc::new(move |_| Box::new(Counted(runs.clone()))), ..seeded::<false>() }
        })),
        ("lacks_hint", mr_core::node_of::<Up>(|| hinted(UNSTATED, None))),
        (Planted::TakesHint.name(), mr_core::node_of::<Up>(|| hinted(REFERENCE, Some(0)))),
    ]);
    let first = built(|s| {
        let (member, words) = (s.add(Planted::MemberSource).named("member"), s.add(Planted::WordsSource).named("words"));
        let up = s.add(Planted::TakesHint).named("up");
        up.read(In::r#in, member.out(Out::out));
        up.read(In::hint, words.out(Out::out));
        s.output(up.out(Out::out)).named("out");
    });
    let mut g = first.clone();
    // One more where the hint is not given, two where it is.
    for (node, each) in [("takes_hint", 3), ("lacks_hint", 2), ("takes_hint", 3)] {
        let set = Settings::parse([format!("up={node}").as_str()]).unwrap();
        set.apply(&mut g, &lib, &[]).unwrap();
        assert_eq!(g.edges, first.edges, "{node}");
        assert_eq!(g.to_string(), first.to_string().replace("takes_hint", node));
        let before = runs.load(Ordering::Relaxed);
        let mut p = mr_core::CompiledPipeline::compile(&g, &lib).unwrap_or_else(|e| panic!("{node}: {e:?}"));
        let out = stored_words(&mut p);
        assert_eq!(out.values().collect::<Vec<_>>(), [&vec![each; 9]], "{node}: {out:?}");
        assert_eq!(runs.load(Ordering::Relaxed) > before, node == "takes_hint", "{node}");
        assert_eq!(p.edges().iter().any(|e| e.edge.contains("up.hint")), node == "takes_hint", "{node}");
    }
    assert_eq!(g, first);
}

/// Its input `a` less its input `b`, item by item; `a` the input of index `FIRST`.
struct Apart<const FIRST: usize>;

impl<const FIRST: usize> DynInstance for Apart<FIRST> {
    fn call(&mut self, _: usize, io: &mut Io) {
        let less = |(a, b): (&u32, &u32)| a.wrapping_sub(*b);
        let v = io.read::<Listed>(In::a).0.iter().zip(&io.read::<Listed>(In::b).0).map(less).collect();
        io.write(Out::out, Listed(v));
    }
}

/// What the reference [`Apart`] gives, worked by hand.
fn apart_answers() -> Vec<Known> {
    let answer = |name, a: &[u32], b: &[u32], out: &[u32]| Known {
        name,
        at: vec![],
        runs: vec![KnownRun {
            inputs: vec![given(Listed(a.to_vec())), given(Listed(b.to_vec()))],
            expect: vec![Some(Expect::stored(Listed(out.to_vec())))],
        }],
    };
    vec![answer("two", &[5, 9], &[1, 2], &[4, 7]), answer("one", &[3], &[1], &[2])]
}

fn apart<const FIRST: usize>(is: &'static [(&'static str, &'static str)]) -> Node {
    let read = |input| Read::Input { input, how: Access::AtAny };
    let f = FnDecl {
        reads: vec![read(0), read(1)],
        writes: vec![Out::out.write(mr_core::Out::Emit)],
        apis: vec![apis().0],
        ..FnDecl::new("apart", Domain::Once)
    };
    let inputs = if FIRST == 0 { ["a", "b"] } else { ["b", "a"] }.map(listed).to_vec();
    Node {
        meta: is,
        tested: is.is_empty().then_some("apart_reference"),
        ..node(inputs, vec![listed("out")], f, |_| Box::new(Apart::<FIRST>), "")
    }
}

/// Two inputs of one edge type pair with the reference's by their names: a node listing
/// them in the other order is fed what the reference is, each value under its name.
#[test]
fn inputs_of_one_edge_type_pair_by_their_names_in_whatever_order() {
    let mut lib = duo_library();
    lib.nodes_mut().retain(|(name, _)| !name.starts_with("up_"));
    let ty = || {
        let port = |name| (name, EdgeOf::of::<Listed>());
        planted_type::<Apart<0>>(vec![port("a"), port("b")], vec![port("out")], &[MetaField::IS_COMPARED])
    };
    lib.types_mut().push(("planted_apart", ty));
    lib.nodes_mut().extend([
        ("seeded_member", mr_core::node_of::<Duo>(seeded::<true>)),
        ("apart_reference", mr_core::node_of::<Apart<0>>(|| apart::<0>(&[("is", "reference")]))),
        ("apart_other_order", mr_core::node_of::<Apart<0>>(|| apart::<1>(UNSTATED))),
    ]);
    let lib = lib.feeding(&listed("a"), &["seeded_member"]).knowing("apart_reference", apart_answers);
    let scores = check(&lib, "apart_other_order", &Sampling { seeds: vec![1, 2], runs: 2, ways: Sampling::WAYS });
    assert!(!scores.is_empty(), "no score");
    for s in scores {
        let ideal = s.outcome.as_ref().unwrap_or_else(|e| panic!("{s}: {e}"));
        assert!(ideal.total > 0 && ideal.equal == ideal.total, "{s}");
    }
}

/// What [`minus`] gives, worked by hand.
fn minus_answers() -> Vec<Known> {
    let run = KnownRun {
        inputs: vec![given(Listed(vec![5, 9])), given(Listed(vec![1, 2]))],
        expect: vec![Some(Expect::stored(Listed(vec![4, 7])))],
    };
    vec![Known { name: "two", at: vec![], runs: vec![run] }]
}

/// Each item of its first input, read as the member `a` of a `duo`, less that of its second, a
/// value of that member's type, giving `out`.
fn minus(out: Port) -> Node {
    let read = |input| Read::Input { input, how: Access::AtOwn };
    let f = FnDecl {
        reads: vec![read(0), read(1)],
        writes: vec![Write::Output { port: 0, how: mr_core::Out::One }],
        apis: vec![apis().0],
        ..FnDecl::new("less", In::a.items())
    };
    node(vec![duo("a").reads("a"), listed("b")], vec![out], f, |_| Box::new(Apart::<0>), "")
}

/// A node is handed, for its known answers, a member standing as its input at that input.
#[test]
fn known_answers_hand_a_member_standing_as_an_input_at_that_input() {
    assert_eq!(known::trust(&minus(listed("out")), &known::known_maker(minus_answers)), Ok(1));
}

/// A node writes an output standing as one member at that output, known and in a pipeline.
#[test]
fn a_node_writes_an_output_standing_as_one_member() {
    assert_eq!(known::trust(&minus(duo("out").gives("a")), &known::known_maker(minus_answers)), Ok(1));
    let source = |out, off| Node { outputs: vec![out], ..up(&[("is", "generator")], off) };
    let mut lib = duo_library();
    lib.nodes_mut().extend([
        (Planted::Minus.name(), mr_core::node_maker(|| minus(duo("out").gives("a")))),
        (Planted::More.name(), mr_core::node_maker(move || source(duo("out").gives("a"), 3))),
        (Planted::Few.name(), mr_core::node_maker(move || source(listed("out"), 0))),
    ]);
    let g = built(|s| {
        let (more, few, minus) = (s.add(Planted::More), s.add(Planted::Few), s.add(Planted::Minus));
        minus.read(In::a, more.out(Out::out));
        minus.read(In::b, few.out(Out::out));
        s.output(minus.out(Out::out)).named("shown");
    });
    let mut p = mr_core::CompiledPipeline::compile(&g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    for run in 0..2 {
        assert_eq!(stored_words(&mut p)["shown.a"], [0, 0, 0, 0, 0, 0, 0, 0, 3], "run {run}");
    }
}

/// A sampled pipeline starts at a node giving one stored member, whether drawn or named,
/// shows it, and runs.
#[test]
fn a_sampled_pipeline_shows_an_output_standing_as_one_member() {
    use mr_core::sample::{Feeds, sample, sample_from};
    let mut lib = duo_library();
    lib.nodes_mut().retain(|(name, _)| ["duo_values", "up_reference", "up_right"].contains(name));
    let mut ran = 0;
    for seed in 0..20 {
        let from = sample_from(&lib, "up_right", seed).unwrap_or_else(|| panic!("seed {seed}: none grown from it"));
        for g in [sample(&lib, seed), from] {
            assert!(!g.outputs.is_empty(), "seed {seed}: it shows nothing:\n{g}");
            let Ok(mut p) = mr_core::CompiledPipeline::compile(&g, &lib) else { continue };
            Feeds::new(&lib, &p, seed).and_then(|mut f| f.feed(&mut p)).unwrap_or_else(|e| panic!("seed {seed}: {e}\n{g}"));
            let shown = stored_words(&mut p);
            assert!(shown.keys().all(|n| n.ends_with("_out.a")) && shown.len() == g.outputs.len(), "seed {seed}: {:?}", shown.keys());
            ran += 1;
        }
    }
    assert!(ran > 0, "none was valid");
}

/// A type of members, each a type of members again: `x` of `a`, `y` of `b`, stored lists.
struct Tree;
struct X;
struct Y;

const TREE: &[TypePart] = &[
    TypePart { name: "x", doc: "a member of members", needs: &[] },
    TypePart { name: "y", doc: "a member of members", needs: &[] },
];
const TREE_X: &[TypePart] = &[TypePart { name: "a", doc: "a stored member", needs: &[] }];
const TREE_Y: &[TypePart] = &[TypePart { name: "b", doc: "a stored member", needs: &[] }];

fn members(port: Port, parts: &'static [TypePart], variant: fn(mr_core::PartBits) -> Port) -> Port {
    port.parts(Parts { parts, variant: mr_core::variant(variant), stated: &[], members: true, input_knobs: &[] })
}

fn x_variant(held: mr_core::PartBits) -> Port {
    let upload = |v: &Value| v.downcast_ref::<nested::A>().expect("its list").0.clone();
    let download = |w: &[u32], _: Option<Value>, _: mr_core::PartBits| Box::new(nested::A(w.to_vec())) as Value;
    match held {
        1 => Port::of::<nested::A>("").category(Category::new("tree x a", "a list")).stored(Stored::new(1, upload, download)),
        _ => Port::of::<X>("").category(Category::new("tree x", "one list")),
    }
}

fn y_variant(held: mr_core::PartBits) -> Port {
    let upload = |v: &Value| v.downcast_ref::<nested::B>().expect("its list").0.clone();
    let download = |w: &[u32], _: Option<Value>, _: mr_core::PartBits| Box::new(nested::B(w.to_vec())) as Value;
    match held {
        1 => Port::of::<nested::B>("").category(Category::new("tree y b", "a list")).stored(Stored::new(1, upload, download)),
        _ => Port::of::<Y>("").category(Category::new("tree y", "one list")),
    }
}

fn tree_variant(held: mr_core::PartBits) -> Port {
    match held {
        1 => members(x_variant(0), TREE_X, x_variant),
        2 => members(y_variant(0), TREE_Y, y_variant),
        _ => Port::of::<Tree>("").category(Category::new("tree", "two members of members")),
    }
}

fn tree(name: &'static str) -> Port {
    members(Port { name, ..tree_variant(0) }, TREE, tree_variant)
}

const TREE_SIZE: [u32; 2] = [5, 3];
const AS: [u32; 2] = [2, 9];
const BS: [u32; 3] = [4, 1, 6];

/// Gives [`AS`] and [`BS`] at the outputs of its two members.
struct Plant(PortRole, PortRole);

impl DynInstance for Plant {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(self.0, nested::A(AS.to_vec()));
        io.write(self.1, nested::B(BS.to_vec()));
    }
}

fn plant() -> Node {
    let f = FnDecl {
        writes: vec![Out::out.write(mr_core::Out::Emit)],
        apis: vec![apis().0],
        ..FnDecl::new("plant", Domain::Once)
    };
    let new = |k: &mr_core::Knobs| {
        let leaf = |member, part| k.member_written(k.member_written(Out::out, member).expect("held"), part).expect("held");
        Box::new(Plant(leaf("x", "a"), leaf("y", "b"))) as Box<dyn DynInstance>
    };
    node(vec![], vec![tree("out").gives("x.a").gives("y.b")], f, new, "")
}

fn ramp() -> Node {
    let f = FnDecl { apis: vec![apis().0], ..planted::over_rows("ramp", vec![], Out::v, apis()) };
    let c = node(vec![list("size")], vec![list("v")], f, |_| Box::new(planted::Ramp), "");
    Node { code: vec![(apis().0, planted::RAMP)], ..c }
}

/// What [`read_tree`] gives, worked by hand.
fn tree_answers() -> Vec<Known> {
    let lists = known::by_member(vec![("x.a", given(nested::A(vec![2, 9]))), ("y.b", given(nested::B(vec![4, 1])))]);
    let run = KnownRun {
        inputs: vec![given(vec![2u32, 1]), given(vec![5u32, 6]), lists],
        expect: vec![Some(Expect::stored(vec![40_205u32, 10_906]))],
    };
    vec![Known { name: "two", at: vec![], runs: vec![run] }]
}

/// The node of [`nested::nested`].
fn read_tree() -> Node {
    let read = |input, how| Read::Input { input, how };
    let f = FnDecl {
        reads: vec![read(1, Access::AtOwn), read(2, Access::AtAny)],
        apis: vec![apis().0],
        ..planted::over_rows("nested", vec![], Out::out, apis())
    };
    let new = |k: &mr_core::Knobs| {
        let leaf = |member, part| k.member_read(k.member_read(In::t, member).expect("held"), part).expect("held");
        Box::new(nested::Nested { a: leaf("x", "a"), b: leaf("y", "b") }) as Box<dyn DynInstance>
    };
    let inputs = vec![list("size"), list("v"), tree("t").reads("x.a").reads("y.b")];
    Node {
        code: vec![(apis().0, nested::CODE)],
        ..node(inputs, vec![list("out")], f, new, "")
    }
}

/// The reader of two members in different members, its list fused into it or apart: two runs
/// give what is worked out here.
fn reads_two_nested_members(fuse: bool) {
    let mut lib = mr_parts::library();
    lib.nodes_mut().extend([
        (Planted::Size.name(), mr_core::node_maker(|| planted::size(&TREE_SIZE, apis()))),
        (Planted::Ramp.name(), mr_core::node_maker(ramp)),
        (Planted::Plant.name(), mr_core::node_maker(plant)),
        (Planted::ReadTree.name(), mr_core::node_maker(read_tree)),
    ]);
    let g = built(|s| {
        let (size, ramp, plant) = (s.add(Planted::Size).named("size"), s.add(Planted::Ramp), s.add(Planted::Plant));
        let r = s.add(Planted::ReadTree).named("r");
        ramp.read(In::size, size.out(Out::size));
        r.read(In::size, size.out(Out::size));
        let edge = r.read(In::v, ramp.out(Out::v));
        if fuse { edge.fuse() } else { edge.apart() };
        r.read(In::t, plant.out(Out::out));
        s.output(r.out(Out::out)).named("shown");
    });
    let wait = Options::default();
    let mut p = mr_core::CompiledPipeline::compile_with(&g, &lib, wait).unwrap_or_else(|e| panic!("{e:?}"));
    let made: Vec<&str> = p.builds().iter().map(|b| b.function.as_str()).collect();
    assert_eq!(made, if fuse { vec!["r.nested"] } else { vec![] });
    let at = |i: u32| (i * 7 + 3) % 61 + 100 * AS[i as usize % 2] + 10_000 * BS[i as usize % 3];
    let want: Vec<u32> = (0..TREE_SIZE[0] * TREE_SIZE[1]).map(at).collect();
    for run in 0..2 {
        assert_eq!(stored_words(&mut p)["shown"], want, "run {run}");
    }
}

#[test]
fn a_made_form_is_handed_two_members_in_different_members() {
    reads_two_nested_members(false);
}

#[test]
fn built_code_is_handed_two_members_in_different_members() {
    reads_two_nested_members(true);
}

/// Known answers give each of the members by its name; one the node does not read is refused.
#[test]
fn known_answers_give_two_members_in_different_members_by_their_names() {
    let c = read_tree();
    assert_eq!(known::trust(&c, &known::known_maker(tree_answers)), Ok(1));
    let other = known::by_member(vec![("x.b", given(nested::B(vec![1])))]);
    let inputs = [given(vec![2u32, 1]), given(vec![5u32, 6]), other];
    let why = known::call(&c, &inputs.each_ref().map(Option::as_ref)).expect_err("no such member");
    assert_eq!(why, "input `t` holds no member `x.b`");
}

/// A value of a type of three parts, of one Rust type whatever it holds: per element a word and
/// one for each part held.
#[derive(Clone)]
struct Three {
    held: mr_core::PartBits,
    words: Vec<u32>,
}

/// The third is stated by input nodes alone, so a value no input node stated it of holds the
/// first two at most.
const THREE: &[TypePart] = &[
    TypePart { name: "x", doc: "a part given on demand", needs: &[] },
    TypePart { name: "y", doc: "a part given on demand", needs: &[] },
    TypePart { name: "z", doc: "a part stated", needs: &[] },
];

fn width(held: mr_core::PartBits) -> usize {
    1 + held.count_ones() as usize
}

/// How a [`Three`] holding the parts `HELD` divides; it takes no other.
struct Holding<const HELD: mr_core::PartBits>;

impl<const HELD: mr_core::PartBits> mr_core::Split for Holding<HELD> {
    const NAME: &'static str = "held";
    type Value = Three;
    type Piece = Three;
    const REACH: mr_core::Across = mr_core::Across::Anywhere;
    fn count(v: &Three) -> usize {
        v.words.len() / width(v.held)
    }
    fn piece(v: &Three, cells: &mr_core::Cells) -> Three {
        assert_eq!(v.held, HELD, "split as a value holding other parts");
        Three { held: HELD, words: cells.of(&v.words, width(HELD)).flatten().copied().collect() }
    }
    fn join(pieces: Vec<(mr_core::Cells, Three)>, _: Option<Three>) -> Three {
        assert!(pieces.iter().all(|(_, p)| p.held == HELD), "joined of pieces holding other parts");
        let words = pieces.into_iter().map(|(cells, p)| (cells, p.words)).collect();
        Three { held: HELD, words: mr_core::split::joined(words, width(HELD)) }
    }
}

/// Every variant shares one Rust type and one `upload`; that of `x` and `y` alone divides their
/// values.
fn three_variant(held: mr_core::PartBits) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Three>().expect("its value").words.clone();
    let download = |w: &[u32], _: Option<Value>, held: mr_core::PartBits| Box::new(Three { held, words: w.to_vec() }) as Value;
    let port = Port::of::<Three>("").category(Category::new("planted threes", "a word and three parts")).stored(Stored::new(width(held), upload, download));
    if held == 0b11 { port.splits::<Holding<0b11>>() } else { port.splits::<Holding<0>>() }
}

struct Threes(mr_core::PartBits);

impl DynInstance for Threes {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, Three { held: self.0, words: (0..5 * width(self.0) as u32).map(|k| 7 * k + 1).collect() });
    }
}

/// A value holding two of its type's three parts is split by the variant holding those two and
/// comes back word for word holding them, though all variants share one Rust type and one stored
/// form's functions: what it holds is stated, not found by them.
#[test]
fn a_value_holding_two_of_three_parts_comes_back_from_its_split() {
    let out = || {
        Port { name: "out", ..three_variant(0) }
            .parts(Parts { parts: THREE, variant: mr_core::variant(three_variant), stated: &["z"], members: false, input_knobs: &[] })
            .gives("x")
            .gives("y")
    };
    let f = || FnDecl { writes: vec![Write::Output { port: 0, how: mr_core::Out::One }], apis: vec![apis().0], ..FnDecl::new("threes", Domain::Once) };
    let held = |k: &mr_core::Knobs| THREE.iter().enumerate().filter(|(_, p)| k.gives(Out::out, p.name)).fold(0, |m, (b, _)| m | 1 << b);
    let mut lib = mr_testing::library();
    lib.types_mut().push(("planted_three", || planted_type::<Three>(vec![], vec![("out", EdgeOf::of::<Three>())], &[MetaField::IS_SOURCE])));
    lib.nodes_mut().push((
        "planted_threes",
        mr_core::node_of::<Three>(move || Node { meta: &[("is", "generator")], ..node(vec![], vec![out()], f(), move |k| Box::new(Threes(held(k))), "") }),
    ));
    let lib = lib.feeding(&out(), &["planted_threes"]);
    let tried = mr_core::scoring::split_round_trips(&lib);
    let (_, _, of) = tried.iter().find(|(n, ..)| *n == std::any::type_name::<Three>()).expect("the type's split tried");
    assert!(matches!(of, Ok(n) if *n > 0), "{of:?}");
}

/// Its seed and how many times it ran, as two words: a value, or (`OPEN`) functions by index over
/// its state, of a type that states no empty value.
struct Counting<const OPEN: bool> {
    seed: u32,
    ran: u32,
}

impl<const OPEN: bool> DynInstance for Counting<OPEN> {
    fn call(&mut self, f: usize, io: &mut Io) {
        self.ran += u32::from(f == 0);
        let v = [self.seed, self.ran];
        match (OPEN, f) {
            (false, _) => io.write(Out::out, v.to_vec()),
            (true, 0) => {}
            (true, _) => io.write(Out::out, A(Arc::new(move |k| v[k as usize]))),
        }
    }
    fn words_version(&self) -> u64 {
        u64::from(self.ran)
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.seed, self.ran]]
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        (self.seed, self.ran) = (words[0][0], words[0][1]);
    }
}

/// A port of what [`Counting`] gives.
fn counted<const OPEN: bool>(name: &'static str) -> Port {
    match OPEN {
        true => Port::of::<A>(name).functions(GET).category(Category::new("counted", "values by index")),
        false => list(name),
    }
}

fn counting<const OPEN: bool>() -> Node {
    let f = FnDecl { reads: vec![Read::State], writes: vec![Write::State], apis: vec![apis().0], ..FnDecl::new("count", Domain::Once) };
    let write = |how| Write::Output { port: 0, how };
    let functions = match OPEN {
        true => vec![f.clone(), FnDecl { writes: vec![write(mr_core::Out::Callable)], ..FnDecl { name: "value", domain: Domain::Open, ..f } }],
        false => vec![FnDecl { writes: vec![Write::State, write(mr_core::Out::Emit)], ..f }],
    };
    Node {
        meta: &[("is", "generator")],
        knobs: vec![KnobDecl { name: "seed", default: Some(1.0), doc: "which values", ..Default::default() }],
        functions,
        outputs: vec![counted::<OPEN>("out")],
        doc: "A planted part.",
        ..Node::new(mr_core::instance_maker(|k| Box::new(Counting::<OPEN> { seed: k.get("seed") as u32, ran: 0 })))
    }
}

/// By how many runs its input `now` is past its input `before`, or 1000 where the two are not of
/// one seed, 2000 where only `before` is given, 3000 where it is not; the number it is made with
/// in place of the first two, or (the second) of the third.
struct Since<const OPEN: bool>(Option<u32>, Option<u32>);

impl<const OPEN: bool> DynInstance for Since<OPEN> {
    fn call(&mut self, _: usize, io: &mut Io) {
        let of = |input| {
            let v = io.read_value(input)?;
            Some(if OPEN { [0, 1].map(|k| (v.downcast_ref::<A>().expect("functions").0)(k)) } else { v.downcast_ref::<Vec<u32>>().expect("words")[..].try_into().expect("two") })
        };
        let since = match (of(In::now), of(In::before)) {
            (Some([s, now]), Some([t, before])) => self.0.unwrap_or(if s == t { now.wrapping_sub(before) } else { 1000 }),
            (None, Some(_)) => self.1.unwrap_or(2000),
            (_, None) => 3000,
        };
        io.write(Out::out, Listed(vec![since]));
    }
}

/// What the reference [`Since`] gives, worked by hand.
fn since_answers<const OPEN: bool>() -> Vec<Known> {
    let value = |v: [u32; 2]| if OPEN { given(A(Arc::new(move |k| v[k as usize]))) } else { given(v.to_vec()) };
    let answer = |name, now, before, out| Known {
        name,
        at: vec![],
        runs: vec![KnownRun { inputs: vec![value(now), value(before)], expect: vec![Some(Expect::stored(Listed(vec![out])))] }],
    };
    vec![answer("one seed", [4, 9], [4, 7], 2), answer("two seeds", [4, 9], [5, 7], 1000)]
}

/// [`Since`], its inputs optional if `spared`.
fn since<const OPEN: bool>(is: &'static [(&'static str, &'static str)], spared: bool, gives: (Option<u32>, Option<u32>)) -> Node {
    let read = |input| Read::Input { input, how: if OPEN { Access::Calls } else { Access::AtAny } };
    let f = FnDecl {
        reads: vec![read(0), read(1)],
        writes: vec![Out::out.write(mr_core::Out::Emit)],
        apis: vec![apis().0],
        ..FnDecl::new("since", Domain::Once)
    };
    let port = |name| if spared { counted::<OPEN>(name).optional() } else { counted::<OPEN>(name) };
    Node {
        meta: is,
        tested: is.is_empty().then_some("since_reference"),
        own: if spared { mr_core::OwnFacts::default().before(In::before, In::now) } else { mr_core::OwnFacts::default() },
        ..node(vec![port("now"), port("before")], vec![listed("out")], f, move |_| Box::new(Since::<OPEN>(gives.0, gives.1)), "")
    }
}

/// The library with the reference [`Since`] and the technique `since` giving as `gives` says, its
/// type, or if `spared` each of them, stating `before` to be the value of `now` of the run before.
fn since_library<const OPEN: bool>(spared: bool, gives: (Option<u32>, Option<u32>)) -> Bench {
    fn edge<const OPEN: bool>() -> EdgeOf {
        if OPEN { EdgeOf::of::<A>() } else { EdgeOf::of::<Vec<u32>>() }
    }
    fn ty<const OPEN: bool, const SPARED: bool>() -> NodeType {
        let mut ty = planted_type::<Since<OPEN>>(vec![], vec![("out", EdgeOf::of::<Listed>())], &[MetaField::IS_COMPARED]);
        match SPARED {
            true => ty.input_roles = ["now", "before"].map(|n| InputOf::new(n, edge::<OPEN>())).to_vec(),
            false => ty.inputs = ["now", "before"].map(|n| InputOf::new(n, edge::<OPEN>())).to_vec(),
        }
        // Of inputs not every node has, each node states it.
        ty.before = if SPARED { vec![] } else { vec![("before", "now")] };
        ty
    }
    let mut lib = mr_testing::library();
    lib.types_mut().extend([
        ("planted_count", (|| planted_type::<Counting<OPEN>>(vec![], vec![("out", edge::<OPEN>())], &[MetaField::IS_SOURCE])) as fn() -> NodeType),
        ("planted_since", if spared { ty::<OPEN, true> } else { ty::<OPEN, false> }),
    ]);
    lib.nodes_mut().extend([
        ("counting", mr_core::node_of::<Counting<OPEN>>(counting::<OPEN>)),
        ("since_reference", mr_core::node_of::<Since<OPEN>>(move || since::<OPEN>(REFERENCE, spared, (None, None)))),
        ("since", mr_core::node_of::<Since<OPEN>>(move || since::<OPEN>(UNSTATED, spared, gives))),
    ]);
    lib.feeding(&counted::<OPEN>("now"), &["counting"]).knowing("since_reference", since_answers::<OPEN>)
}

/// The equal values and all of them of the check of `since`, with what fed each way.
fn since_scored(lib: &Bench) -> (usize, usize, Vec<Vec<String>>) {
    let scores = check(lib, "since", &Sampling { seeds: vec![1, 2], runs: 3, ways: Sampling::WAYS });
    assert!(!scores.is_empty(), "no score");
    scores.iter().fold((0, 0, vec![]), |(equal, total, mut fed), s| {
        let ideal = s.outcome.as_ref().unwrap_or_else(|e| panic!("{s}: {e}"));
        assert!(ideal.total > 0, "{s}");
        fed.extend(ideal.fed.clone());
        (equal + ideal.equal, total + ideal.total, fed)
    })
}

/// A node always saying one run has passed from `before` to `now` is right in every run but the
/// first of each seed, where none has; one always saying they are of two seeds in none.
fn one_run_passes<const OPEN: bool>() {
    let (equal, total, _) = since_scored(&since_library::<OPEN>(false, (Some(1), None)));
    assert_eq!(equal * 3, total * 2, "one run passed, in two runs of three");
    let (equal, _, _) = since_scored(&since_library::<OPEN>(false, (Some(1000), None)));
    assert_eq!(equal, 0, "of two seeds");
}

/// An input that is another's value of the run before is fed what that one was fed one run
/// earlier, in the first run what it is fed then.
#[test]
fn a_stored_input_that_is_anothers_value_of_before_is_fed_it_a_run_later() {
    one_run_passes::<false>();
}

/// So is one of open functions, whose type states no empty value.
#[test]
fn an_open_input_that_is_anothers_value_of_before_is_fed_it_a_run_later() {
    one_run_passes::<true>();
}

/// Where the input it is the value of is left unconnected, it is fed as ever: a node wrong only
/// there is found in that way alone, of the three.
#[test]
fn a_value_of_before_is_fed_where_the_input_it_is_of_is_not_connected() {
    let (equal, total, fed) = since_scored(&since_library::<false>(true, (None, Some(5))));
    let ways = |input: &str| fed.iter().filter(|f| f.iter().any(|p| *p == format!("{input}: not connected"))).count();
    assert_eq!((fed.len(), ways("now"), ways("before")), (3, 1, 1), "{fed:?}");
    assert_eq!(equal * 3, total * 2);
}

/// Its inputs `now`, `before` and `beside` as three words, the last of them 1 more where `now` or
/// `beside` holds the case it is made with (0: right everywhere).
struct Beside(u32);

impl DynInstance for Beside {
    fn call(&mut self, _: usize, io: &mut Io) {
        let [now, before] = [In::now, In::before].map(|input| io.read::<Vec<u32>>(input)[0]);
        let beside = io.read::<Listed>(In::beside).0[0];
        let wrong = self.0 > 0 && [now, beside].contains(&self.0);
        io.write(Out::out, vec![now, before, beside + u32::from(wrong)]);
    }
}

/// What the reference [`Beside`] gives, worked by hand.
fn beside_answers() -> Vec<Known> {
    let answer = |name, now: u32, before: u32, beside: u32| Known {
        name,
        at: vec![],
        runs: vec![KnownRun {
            inputs: vec![given(vec![now]), given(vec![before]), given(Listed(vec![beside]))],
            expect: vec![Some(Expect::stored(vec![now, before, beside]))],
        }],
    };
    vec![answer("one", 1, 2, 3), answer("two", 6, 5, 4)]
}

fn beside(is: &'static [(&'static str, &'static str)], wrong_at: u32) -> Node {
    let read = |input| Read::Input { input, how: Access::AtAny };
    let f = FnDecl {
        reads: vec![read(0), read(1), read(2)],
        writes: vec![Out::out.write(mr_core::Out::Emit)],
        apis: vec![apis().0],
        ..FnDecl::new("beside", Domain::Once)
    };
    Node {
        meta: is,
        tested: is.is_empty().then_some("beside_reference"),
        ..node(vec![list("now"), list("before"), listed("beside")], vec![list("out")], f, move |_| Box::new(Beside(wrong_at)), "")
    }
}

/// `n`, giving picked values, as what lies beside a generator's code says it.
fn generator(doc: &'static str, n: Node) -> Node {
    Node { doc, meta: &[("is", "generator")], ..n }
}

/// As many cases as a check has places, numbered from `first`, each giving what `of` makes of its number.
fn numbered<V>(first: u32, of: fn(u32) -> V) -> picked::Cases<V> {
    (first..).take(picked::PLACES).map(|k| (&*String::leak(format!("case {k}")), of(k))).collect()
}

/// Every case of a list is met by a run that is scored where an input is another's value of the
/// run before: of the list of that other's type, of a third input's, and of the node's own,
/// each as long as a list may be. A node instance wrong at one case alone scores less, whichever it
/// is.
#[test]
fn every_picked_case_is_scored_where_an_input_is_anothers_value_of_before() {
    let give = || FnDecl { apis: vec![apis().0], ..picked::give(mr_core::Out::Emit) };
    let scored = |wrong_at: u32| {
        let mut lib = mr_testing::library();
        lib.types_mut().extend([
            ("planted_words", (|| planted_type::<Counting<false>>(vec![], vec![("out", EdgeOf::of::<Vec<u32>>())], &[MetaField::IS_SOURCE])) as fn() -> NodeType),
            ("planted_listed", || planted_type::<Duo>(vec![], vec![("out", EdgeOf::of::<Listed>())], &[MetaField::IS_SOURCE])),
            ("planted_beside", || {
                let words = |name| (name, EdgeOf::of::<Vec<u32>>());
                let inputs = vec![words("now"), words("before"), ("beside", EdgeOf::of::<Listed>())];
                NodeType { before: vec![("before", "now")], ..planted_type::<Beside>(inputs, vec![words("out")], &[MetaField::IS_COMPARED]) }
            }),
        ]);
        lib.nodes_mut().extend([
            ("picked_words", mr_core::node_of::<Counting<false>>(move || generator("Picked words.", picked::node(list("out"), give(), 1.0, vec![], |_| numbered(1, |k| vec![k]))))),
            ("picked_listed", mr_core::node_of::<Duo>(move || generator("Picked lists.", picked::node(listed("out"), give(), 1.0, vec![], |_| numbered(101, |k| Listed(vec![k])))))),
            ("beside_reference", mr_core::node_of::<Beside>(|| beside(REFERENCE, 0))),
            ("beside", mr_core::node_of::<Beside>(move || beside(UNSTATED, wrong_at))),
        ]);
        let lib = lib
            .feeding(&list("now"), &["picked_words"])
            .feeding(&listed("beside"), &["picked_listed"])
            .knowing("beside_reference", beside_answers)
            .owning("beside", vec![mr_core::scoring::OwnCases::of("now", list("out"), give(), numbered(201, |k| vec![k]))]);
        let scores = check(&lib, "beside", &Sampling::default());
        assert!(!scores.is_empty(), "no score");
        scores.iter().fold((0, 0), |(equal, total), s| {
            let ideal = s.outcome.as_ref().unwrap_or_else(|e| panic!("{s}: {e}"));
            (equal + ideal.equal, total + ideal.total)
        })
    };
    let (equal, total) = scored(0);
    assert!(total > 0 && equal == total, "{equal} of {total}");
    let unmet = |first: u32| (first..).take(picked::PLACES).filter(|&k| scored(k).0 == total).collect::<Vec<u32>>();
    assert_eq!([1, 101, 201].map(unmet), [const { Vec::<u32>::new() }; 3], "cases no scored run meets, per list");
}
