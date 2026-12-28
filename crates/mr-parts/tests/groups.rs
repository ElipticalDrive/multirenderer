//! Groups (`mr_core::groups`): values of a type of members marked as arriving together, stated
//! by a pipeline. A group whose members read together are made by
//! several nodes has one joining section in the compiled pipeline; one node making them needs none;
//! a member read alone is the output it was given. Outputs in no group together are made apart,
//! each at its own pace: while the maker of one is held the other's values keep arriving; the
//! same two in one group arrive together, in one run. Two outputs reading one input node are
//! made apart too, and setting it never waits for the held one. Over planted types: `nest`, its member
//! `inner` a type of members again (`u`, `v`), its member `plain`; each leaf one word.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};

use mr_core::pipeline::{Gate, GroupSpec, InputSpec};
use mr_testing::{built, group_of, input_instance, link, instance_of, show, wired};
use mr_core::{
    Access, Category, Node, Domain, DynInstance, FnDecl, BuiltPipeline, Io, Knobs, Library, Need,
    Parts, Port, PortRole, CompiledPipeline, Read, Stored, TypePart, Value, Write, groups::Join,
    pipeline::{Group, NodeInstance, Output, Pipeline, by_name}, Why,
};

mr_core::roles! { in { n, p, far, gone, pair, q, u } out { out, u, v, o, other, x } }

mr_core::parts! {
    Planted {
        GiveBoth = "give_both", ReadInner = "read_inner", GiveU = "give_u", GiveV = "give_v",
        ReadU = "read_u", ReadPart = "read_part", GivePlain = "give_plain", ReadNest = "read_nest",
        CountU = "count_u", HeldV = "held_v", CountV = "count_v", ReadArriving = "read_arriving",
        ReadNumber = "read_number", SomeNear = "some_near", SomeFar = "some_far",
        SomeReader = "some_reader", SomeProbe = "some_probe", SomePart = "some_part",
        Other = "other", N = "n", HeldNumber = "held_number",
    }
}

struct Nest;
struct Inner;
struct U(u32);
struct V(u32);
struct Plain(u32);

const NEST: &[TypePart] =
    &[TypePart { name: "inner", doc: "a member of members", needs: &[] }, TypePart { name: "plain", doc: "a word", needs: &[] }];
const INNER: &[TypePart] = &[TypePart { name: "u", doc: "a word", needs: &[] }, TypePart { name: "v", doc: "a word", needs: &[] }];

trait Word: Send + Sync + 'static {
    const NAME: &'static str;
    fn new(w: u32) -> Self;
    fn get(&self) -> u32;
}

macro_rules! word {
    ($($t:ident $name:literal),*) => {$(
        impl Word for $t {
            const NAME: &'static str = $name;
            fn new(w: u32) -> Self { $t(w) }
            fn get(&self) -> u32 { self.0 }
        }
    )*};
}
word!(U "nest inner u", V "nest inner v", Plain "nest plain");

fn word<T: Word>() -> Port {
    let up = |v: &Value| vec![v.downcast_ref::<T>().expect("its word").get()];
    let down = |w: &[u32], _, _| Box::new(T::new(w.first().copied().unwrap_or(0))) as Value;
    Port::of::<T>("").category(Category::new(T::NAME, "a word")).stored(Stored::new(1, up, down))
}

fn members(port: Port, parts: &'static [TypePart], variant: fn(mr_core::PartBits) -> Port) -> Port {
    port.parts(Parts { parts, variant: mr_core::variant(variant), stated: &[], members: true, input_knobs: &[] })
}

fn inner_variant(held: mr_core::PartBits) -> Port {
    match held {
        1 => word::<U>(),
        2 => word::<V>(),
        _ => Port::of::<Inner>("").category(Category::new("nest inner", "two words")),
    }
}

fn nest_variant(held: mr_core::PartBits) -> Port {
    match held {
        1 => inner(""),
        2 => word::<Plain>(),
        _ => Port::of::<Nest>("").category(Category::new("nest", "a member of members and a word")),
    }
}

fn inner(name: &'static str) -> Port {
    members(Port { name, ..inner_variant(0) }, INNER, inner_variant)
}

fn nest(name: &'static str) -> Port {
    members(Port { name, ..nest_variant(0) }, NEST, nest_variant)
}

fn native() -> &'static str {
    static NATIVE: OnceLock<&str> = OnceLock::new();
    NATIVE.get_or_init(|| mr_testing::planted::apis(&mr_parts::library()).0)
}

fn number(name: &'static str) -> Port {
    Port::of::<u32>(name).stored(Stored::new(1, |v| vec![*v.downcast_ref::<u32>().expect("a number")], |w, _, _| Box::new(w.first().copied().unwrap_or(0))))
}

/// A node of one function run once, reading every input and writing every output.
fn once(inputs: Vec<Port>, outputs: Vec<Port>, pure: bool, new: impl Fn(&Knobs) -> Box<dyn DynInstance> + Send + Sync + 'static) -> Node {
    let f = FnDecl {
        reads: (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect(),
        writes: (0..outputs.len()).map(|port| Write::Output { port, how: mr_core::Out::One }).collect(),
        pure,
        apis: vec![native()],
        ..FnDecl::new("f", Domain::Once)
    };
    Node { inputs, outputs, functions: vec![f], doc: "A planted part.", ..Node::new(mr_core::instance_maker(new)) }
}

/// Gives `u` 3 (`U`), `v` 5 (`V`), `plain` 7 (`Plain`), each at the output beside it.
struct Give(&'static [(Out, u32)]);
impl DynInstance for Give {
    fn call(&mut self, _: usize, io: &mut Io) {
        for (to, w) in self.0 {
            match w {
                3 => io.write(*to, U(3)),
                5 => io.write(*to, V(5)),
                _ => io.write(*to, Plain(7)),
            }
        }
    }
}

/// Gives which of its runs this is, a slow one after a while.
struct Count<T>(u32, bool, std::marker::PhantomData<T>);
impl<T: Word> DynInstance for Count<T> {
    fn call(&mut self, _: usize, io: &mut Io) {
        if self.1 {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        self.0 += 1;
        io.write(Out::out, T::new(self.0));
    }
}

/// Holds the runs of `held_v` while set.
static HELD: AtomicBool = AtomicBool::new(false);

/// Waits while [`HELD`] is set (60 s at most).
fn held() {
    let start = Instant::now();
    while HELD.load(SeqCst) && start.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Gives the number it reads, its run [`held`].
struct HeldPasses;
impl DynInstance for HeldPasses {
    fn call(&mut self, f: usize, io: &mut Io) {
        held();
        Passes.call(f, io);
    }
}

/// Gives which of its runs this is, each run [`held`].
struct Held(u32);
impl DynInstance for Held {
    fn call(&mut self, _: usize, io: &mut Io) {
        held();
        self.0 += 1;
        io.write(Out::out, V(self.0));
    }
}

/// Its value's words, each 1000 times the one after.
struct Sum(Vec<PortRole>);
impl DynInstance for Sum {
    fn call(&mut self, _: usize, io: &mut Io) {
        let word = |i: &PortRole| {
            let v = io.read_value(*i).expect("bound");
            let of = [v.downcast_ref::<U>().map(Word::get), v.downcast_ref::<V>().map(Word::get), v.downcast_ref::<Plain>().map(Word::get)];
            of.into_iter().flatten().next().expect("a word")
        };
        let sum: u32 = self.0.iter().map(word).fold(0, |s, w| s * 1000 + w);
        io.write(Out::out, sum);
    }
}

/// Gives the number it reads.
struct Passes;
impl DynInstance for Passes {
    fn call(&mut self, _: usize, io: &mut Io) {
        let n = *io.read::<u32>(In::n);
        io.write(Out::out, n);
    }
}

fn named(p: Port, name: &'static str) -> Port {
    Port { name, ..p }
}

fn read_inner(p: Port) -> Node {
    let p = p.reads("u").reads("v");
    once(vec![p], vec![number("out")], true, |k| Box::new(Sum(vec![k.member_read(In::p, "u").unwrap(), k.member_read(In::p, "v").unwrap()])))
}

fn library() -> Library {
    let mut lib = mr_parts::library();
    let count = |t: fn() -> Node| mr_core::node_maker(t);
    lib.nodes_mut().extend([
        ("give_u", count(|| once(vec![], vec![named(word::<U>(), "out")], true, |_| Box::new(Give(&[(Out::out, 3)]))))),
        ("give_v", count(|| once(vec![], vec![named(word::<V>(), "out")], true, |_| Box::new(Give(&[(Out::out, 5)]))))),
        ("give_plain", count(|| once(vec![], vec![named(word::<Plain>(), "out")], true, |_| Box::new(Give(&[(Out::out, 7)]))))),
        ("give_both", count(|| once(vec![], vec![named(word::<U>(), "u"), named(word::<V>(), "v")], true, |_| Box::new(Give(&[(Out::u, 3), (Out::v, 5)]))))),
        ("count_u", count(|| once(vec![], vec![named(word::<U>(), "out")], false, |_| Box::new(Count::<U>(0, false, Default::default()))))),
        ("count_v", count(|| once(vec![], vec![named(word::<V>(), "out")], false, |_| Box::new(Count::<V>(0, true, Default::default()))))),
        ("held_v", count(|| once(vec![], vec![named(word::<V>(), "out")], false, |_| Box::new(Held(0))))),
        ("held_number", count(|| once(vec![number("n")], vec![number("out")], true, |_| Box::new(HeldPasses)))),
        ("read_u", count(|| once(vec![named(word::<U>(), "u")], vec![number("out")], true, |_| Box::new(Sum(vec![number("u").role()]))))),
        ("read_inner", count(|| read_inner(inner("p")))),
        ("read_arriving", count(|| read_inner(Port { need: Need::Always, ..inner("p") }))),
        ("read_number", count(|| once(vec![number("n")], vec![number("out")], true, |_| Box::new(Passes)))),
        ("read_part", count(|| once(vec![inner("p").reads("v")], vec![number("out")], true, |k| Box::new(Sum(vec![k.member_read(In::p, "v").unwrap()]))))),
        ("read_nest", count(|| once(vec![nest("p").reads("inner.u").reads("inner.v").reads("plain")], vec![number("out")], true, |k| {
            let i = k.member_read(In::p, "inner").unwrap();
            Box::new(Sum(vec![k.member_read(i, "u").unwrap(), k.member_read(i, "v").unwrap(), k.member_read(In::p, "plain").unwrap()]))
        }))),
    ]);
    lib
}

/// The pipeline `code` builds, which the pipeline's code the converter writes of it would build
/// (its statements in `says`).
fn both(code: fn(&Pipeline), says: &[&str]) -> BuiltPipeline {
    let pipeline = built(code);
    let rust = by_name(&pipeline).unwrap();
    says.iter().for_each(|w| assert!(rust.contains(w), "{w} in\n{rust}"));
    pipeline
}

fn compile(pipeline: &BuiltPipeline) -> CompiledPipeline {
    CompiledPipeline::compile(pipeline, &library()).unwrap_or_else(|e| panic!("{e:?}"))
}

fn output(p: &mut CompiledPipeline, name: &str) -> u32 {
    p.next_stored().unwrap_or_else(|f| panic!("{f}")).into_iter().find(|o| o.0 == name).expect("an output").1[0]
}

fn join(name: &str, ty: &str, members: &[(&str, &str)], readers: &[&str]) -> Join {
    Join {
        name: name.into(),
        ty: ty.into(),
        members: members.iter().map(|(m, from)| (m.to_string(), from.to_string())).collect(),
        readers: readers.iter().map(|r| r.to_string()).collect(),
    }
}

#[test]
fn a_group_made_by_one_part_has_no_joining_part() {
    let compiled = |s: &Pipeline| {
        let (a, r) = (s.add(Planted::GiveBoth).named("a"), s.add(Planted::ReadInner).named("r"));
        r.read(In::p, s.group("nest inner").named("g").member("u", a.out(Out::u)).member("v", a.out(Out::v)));
        s.output(r.out(Out::out)).named("shown");
    };
    let mut p = compile(&both(compiled, &["s.group(\"nest inner\").named(\"g\").member(\"u\", a.out(\"u\"))"]));
    assert_eq!(p.joins(), []);
    assert_eq!(output(&mut p, "shown"), 3005);
}

/// Read by two whole and by two member by member: one joining section, read by the first two; the
/// others read the members where their makers left them.
#[test]
fn a_group_made_by_two_parts_is_joined_once_and_a_member_read_alone_is_not_the_join() {
    let compiled = |s: &Pipeline| {
        let (a, b) = (s.add(Planted::GiveU).named("a"), s.add(Planted::GiveV).named("b"));
        let (r, q) = (s.add(Planted::ReadInner).named("r"), s.add(Planted::ReadInner).named("q"));
        let (one, part) = (s.add(Planted::ReadU).named("one"), s.add(Planted::ReadPart).named("part"));
        let g = s.group("nest inner").named("g").member("u", a.out(Out::out)).member("v", b.out(Out::out));
        r.read(In::p, g).observe("seen");
        q.read(In::p, g);
        one.read(In::u, g.out("u"));
        part.read(In::p, g);
        s.output(r.out(Out::out)).named("shown");
        s.output(q.out(Out::out)).named("also");
        s.output(one.out(Out::out)).named("single");
        s.output(part.out(Out::out)).named("partial");
        s.output(g.out("v")).named("taken");
    };
    let mut p = compile(&both(compiled, &["one.read(\"u\", g.out(\"u\"));", "r.read(\"p\", g).observe(\"seen\");"]));
    assert_eq!(p.joins(), [join("join of g", "nest inner", &[("u", "a.out"), ("v", "b.out")], &["r.p", "q.p"])]);
    assert_eq!(p.joins()[0].to_string(), "join of g: u from a.out, v from b.out; read by r.p, q.p");
    let shown: Vec<(&str, bool)> = p.edges().iter().map(|e| (e.edge.as_str(), e.joined.is_some())).collect();
    let want = [("a.out -> r.p.u", true), ("b.out -> r.p.v", true), ("a.out -> q.p.u", true), ("b.out -> q.p.v", true), ("a.out -> one.u", false), ("b.out -> part.p.v", false)];
    assert_eq!(shown, want);
    assert!(p.edges()[0].to_string().contains("; joined by the join of g"), "{}", p.edges()[0]);
    assert_eq!(p.made_from()[..2], ["g.value -> r.p", "g.value -> r.p"]);
    // Within a run it has nothing to wait for: only the pipeline's nodes run.
    let mut calls = p.calls();
    calls.sort();
    assert_eq!(calls, ["a.f", "b.f", "one.f", "part.f", "q.f", "r.f"]);
    for (name, value) in [("shown", 3005), ("also", 3005), ("single", 3), ("partial", 5), ("taken", 5), ("seen.u", 3), ("seen.v", 5)] {
        assert_eq!(output(&mut p, name), value, "{name}");
    }
}

#[test]
fn a_group_read_member_by_member_alone_has_no_joining_part_and_a_member_nobody_reads_none_to_give() {
    let p = compile(&built(|s| {
        let a = s.add(Planted::GiveU).named("a");
        let b = s.add(Planted::GiveV).named("b");
        let r = s.add(Planted::ReadU).named("r");
        let q = s.add(Planted::ReadPart).named("q");
        let g = s.group("nest inner")
            .named("g")
            .member("u", a.out(Out::out))
            .member("v", b.out(Out::out));
        r.read(In::u, g.out("u"));
        q.read(In::p, g);
        s.output(r.out(Out::out)).named("x");
        s.output(q.out(Out::out)).named("y");
    }));
    assert_eq!(p.joins(), []);
    let mut p = compile(&built(|s| {
        let b = s.add(Planted::GiveV).named("b");
        let q = s.add(Planted::ReadPart).named("q");
        let g = s.group("nest inner").named("g").member("v", b.out(Out::out));
        q.read(In::p, g);
        s.output(q.out(Out::out)).named("y");
    }));
    assert_eq!(output(&mut p, "y"), 5);
}

/// Between a type and that of one of its members, to any depth, an edge carries that member, either
/// way: as named by hand, and nothing is joined.
#[test]
fn an_edge_between_a_whole_and_one_member_of_it_carries_that_member() {
    let mut p = compile(&both(|s| {
        let (a, b, c) = (s.add(Planted::GiveU).named("a"), s.add(Planted::GiveV).named("b"), s.add(Planted::GivePlain).named("c"));
        let (one, deep, part) = (s.add(Planted::ReadU).named("one"), s.add(Planted::ReadU).named("deep"), s.add(Planted::ReadPart).named("part"));
        let g = s.group("nest inner").named("g").member("u", a.out(Out::out)).member("v", b.out(Out::out));
        let outer = s.group("nest").named("outer").member("inner", g).member("plain", c.out(Out::out));
        one.read(In::u, g);
        deep.read(In::u, outer);
        part.read(In::p, b.out(Out::out));
        for (r, shown) in [(one, "one's"), (deep, "deep's"), (part, "part's")] {
            s.output(r.out(Out::out)).named(shown);
        }
    }, &["one.read(\"u\", g);", "deep.read(\"u\", outer);", "part.read(\"p\", b.out(\"out\"));"]));
    assert_eq!(p.joins(), []);
    let edges: Vec<&str> = p.edges().iter().map(|e| e.edge.as_str()).collect();
    assert_eq!(edges, ["a.out -> one.u", "a.out -> deep.u", "b.out -> part.p.v"]);
    // Reading no input, all of it is made beside the caller, and arrives.
    let start = Instant::now();
    while p.next_stored().unwrap().iter().any(|o| o.1[0] == 0) && start.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(1));
    }
    for (name, value) in [("one's", 3), ("deep's", 3), ("part's", 5)] {
        assert_eq!(output(&mut p, name), value, "{name}");
    }
}

/// Inside a group a group: each joined once, the outer one of the inner one's joined value; a
/// whole group shown is an output per member, its caller reading them together.
#[test]
fn a_group_inside_a_group_is_joined_by_its_own_part_and_that_by_the_outer_one() {
    let compiled = |s: &Pipeline| {
        let (a, b, c) = (s.add(Planted::GiveU).named("a"), s.add(Planted::GiveV).named("b"), s.add(Planted::GivePlain).named("c"));
        let (r, i, deep) = (s.add(Planted::ReadNest).named("r"), s.add(Planted::ReadInner).named("i"), s.add(Planted::ReadU).named("deep"));
        let outer = s.group("nest").named("outer");
        let within = s.group("nest inner").named("in").member("u", a.out(Out::out)).member("v", b.out(Out::out));
        outer.member("inner", within).member("plain", c.out(Out::out));
        r.read(In::p, outer);
        i.read(In::p, outer.out("inner"));
        deep.read(In::u, outer.out("inner.u"));
        s.output(r.out(Out::out)).named("shown");
        s.output(i.out(Out::out)).named("inside");
        s.output(deep.out(Out::out)).named("single");
        s.output(outer).named("all");
    };
    let mut p = compile(&both(compiled, &["let outer = s.group(\"nest\").named(\"outer\");", "outer.member(\"inner\", in_2).member(\"plain\", c.out(\"out\"));"]));
    let outer = join("join of outer", "nest", &[("inner", "join of in"), ("plain", "c.out")], &["r.p", "all"]);
    let within = join("join of in", "nest inner", &[("u", "a.out"), ("v", "b.out")], &["i.p", "join of outer"]);
    let mut found = p.joins().to_vec();
    found[1].readers.sort();
    assert_eq!(found, [outer, within]);
    for (name, value) in [("shown", 3005007), ("inside", 3005), ("single", 3), ("all.inner.u", 3), ("all.inner.v", 5), ("all.plain", 7)] {
        assert_eq!(output(&mut p, name), value, "{name}");
    }
    // The inner members of one part: only the outer group is joined.
    let one = |s: &Pipeline| {
        let a = s.add(Planted::GiveBoth).named("a");
        let c = s.add(Planted::GivePlain).named("c");
        let r = s.add(Planted::ReadNest).named("r");
        let in_2 = s.group("nest inner")
            .named("in")
            .member("u", a.out(Out::u))
            .member("v", a.out(Out::v));
        let outer = s.group("nest")
            .named("outer")
            .member("inner", in_2)
            .member("plain", c.out(Out::out));
        r.read(In::p, outer);
        s.output(r.out(Out::out)).named("shown");
    };
    let mut p = compile(&built(one));
    assert_eq!(p.joins(), [join("join of outer", "nest", &[("inner", "in.value"), ("plain", "c.out")], &["r.p"])]);
    assert_eq!(output(&mut p, "shown"), 3005007);
}

#[test]
fn a_group_of_input_nodes_is_given_by_its_caller_and_joined() {
    let compiled = |s: &Pipeline| {
        let (x, y) = (s.input("nest inner u").named("x"), s.input("nest inner v").named("y"));
        let r = s.add(Planted::ReadInner).named("r");
        r.read(In::p, s.group("nest inner").named("g").member("u", x).member("v", y));
        s.output(r.out(Out::out)).named("shown");
    };
    let mut p = compile(&both(compiled, &[".member(\"u\", x).member(\"v\", y)"]));
    assert_eq!(p.joins(), [join("join of g", "nest inner", &[("u", "x.value"), ("v", "y.value")], &["r.p"])]);
    p.set_input("x", &mr_core::input::InputElement::of("nest inner u", &[]), vec![4]).unwrap();
    p.set_input("y", &mr_core::input::InputElement::of("nest inner v", &[]), vec![6]).unwrap();
    assert_eq!(output(&mut p, "shown"), 4006);
}

/// An input node that is a member and has members itself, read through the group and beside it.
#[test]
fn an_input_node_with_members_of_its_own_is_a_groups_member_whole() {
    let text = |s: &Pipeline| {
        let in_2 = s.input("nest inner").named("in");
        let c = s.add(Planted::GivePlain).named("c");
        let r = s.add(Planted::ReadNest).named("r");
        let part = s.add(Planted::ReadPart).named("part");
        let g = s.group("nest").named("g").member("inner", in_2).member("plain", c.out(Out::out));
        part.read(In::p, in_2);
        r.read(In::p, g);
        s.output(r.out(Out::out)).named("shown");
        s.output(part.out(Out::out)).named("partial");
    };
    let mut p = compile(&built(text));
    let mut inputs: Vec<String> = p.inputs().into_iter().map(|i| i.0).collect();
    inputs.sort();
    assert_eq!(inputs, ["in.u", "in.v"]);
    assert_eq!(p.joins(), [join("join of g", "nest", &[("inner", "in.value"), ("plain", "c.out")], &["r.p"])]);
    p.set_input("in.u", &mr_core::input::InputElement::of("nest inner u", &[]), vec![4]).unwrap();
    p.set_input("in.v", &mr_core::input::InputElement::of("nest inner v", &[]), vec![6]).unwrap();
    // `part` reads `in` beside the group, not needing it joined: its output is made apart.
    assert_eq!((came(&mut p, "shown"), came(&mut p, "partial")), (4006007, 6));
}

/// The first value of output `name` that is not its empty value (0), asking until it came: an
/// output made apart arrives at its own pace (60 s bound a hang).
fn came(p: &mut CompiledPipeline, name: &str) -> u32 {
    let start = Instant::now();
    loop {
        let w = output(p, name);
        if w != 0 {
            return w;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "`{name}` never came");
    }
}

/// Outputs in no group together are made by parts apart, each a producer at its own pace, the
/// caller taking what each finished (an output with nothing new holding the last, the empty
/// value 0 before the first): while `held_v`'s run is held, `count_u`'s values keep arriving, in
/// order; let go, `held_v`'s arrive. The same kind of two outputs in one group are one part, the
/// caller's: each run gives both, of that run.
#[test]
fn outputs_in_no_group_together_arrive_each_at_its_own_pace() {
    HELD.store(true, SeqCst);
    let pipeline = built(|s| {
        s.output(s.add(Planted::CountU).named("a").out(Out::out)).named("u");
        s.output(s.add(Planted::HeldV).named("b").out(Out::out)).named("v");
    });
    let mut p = compile(&pipeline);
    assert_eq!(p.tasks(), 2, "a producer per output");
    let start = Instant::now();
    // A word's empty value is 0: no run gave it.
    let next = |p: &mut CompiledPipeline| {
        assert!(start.elapsed() < Duration::from_secs(60), "values stopped coming");
        let out = p.next_stored().unwrap_or_else(|f| panic!("{f}"));
        let of = |name: &str| out.iter().find(|o| o.0 == name).expect("an output").1.first().copied().filter(|&w| w != 0);
        (of("u"), of("v"))
    };
    let mut us = vec![];
    while us.len() < 5 {
        let (u, v) = next(&mut p);
        assert_eq!(v, None, "the held run gave a value");
        // An output with nothing new holds the last value that arrived.
        us.extend(u.filter(|u| us.last() != Some(u)));
    }
    assert_eq!(us, [1, 2, 3, 4, 5], "u's values in order, while v's run is held");
    HELD.store(false, SeqCst);
    while next(&mut p).1.is_none() {}
    // Both reading one input node, which joins no parts: set at every ask, it never waits for
    // the held run, and the other output shows each value; let go, the held one shows the last.
    HELD.store(true, SeqCst);
    let mut p = compile(&built(|s| {
        let n = s.input("u32").named("n");
        for (name, node) in [("u", Planted::ReadNumber), ("v", Planted::HeldNumber)] {
            let r = s.add(node).named(&format!("r{name}"));
            r.read(In::n, n);
            s.output(r.out(Out::out)).named(name);
        }
    }));
    assert_eq!((p.tasks(), p.inputs().len()), (2, 1));
    let set = |p: &mut CompiledPipeline, n: u32| p.set_input("n", &mr_core::input::InputElement::of("u32", &[]), vec![n]).unwrap();
    for n in 1..=5 {
        set(&mut p, n);
        loop {
            let (u, v) = next(&mut p);
            assert_eq!(v, None, "the held run gave a value");
            if u == Some(n) {
                break;
            }
        }
    }
    HELD.store(false, SeqCst);
    while next(&mut p).1 != Some(5) {}
    let grouped = built(|s| {
        let (a, b) = (s.add(Planted::CountU).named("a"), s.add(Planted::CountV).named("b"));
        s.output(s.group("nest inner").named("g").member("u", a.out(Out::out)).member("v", b.out(Out::out))).named("both");
    });
    let mut p = compile(&grouped);
    assert_eq!(p.tasks(), 0, "one part, the caller's");
    for run in 1..=5 {
        let out = p.next_stored().unwrap_or_else(|f| panic!("{f}"));
        let words: Vec<(&str, &[u32])> = out.iter().map(|o| (o.0.as_str(), &o.1[..])).collect();
        assert_eq!(words, [("both.u", &[run][..]), ("both.v", &[run][..])]);
    }
}

/// Runs of `text` until 20 values arrived, in order, each with members of one run (`count_u`'s
/// and `count_v`'s, one slower than the other): before the first both empty, and where none arrived
/// both of the last, held.
fn arrive_together(code: impl FnOnce(&Pipeline)) {
    let pipeline = built(code);
    let mut p = compile(&pipeline);
    assert_eq!(p.joins().len(), 1);
    let (mut seen, mut last, start) = (0, 0, std::time::Instant::now());
    while seen < 20 {
        let w = output(&mut p, "shown");
        assert_eq!(w / 1000, w % 1000, "{pipeline}");
        assert!(w >= last, "{pipeline}: {w} after {last}");
        seen += usize::from(w > last);
        last = w;
        assert!(start.elapsed().as_secs() < 60, "{seen} arrived");
    }
}

/// Two makers joined by nothing else are one producer where their group is read asynchronously,
/// so its members arrive together, through gates too, though each has its own.
#[test]
fn a_group_read_asynchronously_arrives_whole() {
    // The edge read asynchronously, more values let wait than one, or a gate on it.
    let read = |waiting: Option<i32>, latency: Option<i32>| {
        move |s: &Pipeline| {
            let (a, b) = (s.add(Planted::CountU).named("a"), s.add(Planted::CountV).named("b"));
            let r = s.add(Planted::ReadArriving).named("r");
            let g = s.group("nest inner").named("g").member("u", a.out(Out::out)).member("v", b.out(Out::out));
            let mut edge = r.read(In::p, g).asynchronous();
            if let Some(waiting) = waiting {
                edge = edge.knob("waiting", waiting);
            }
            if let Some(latency) = latency {
                edge.gate(Gate::default().knob("latency", latency));
            }
            s.output(r.out(Out::out)).named("shown");
        }
    };
    arrive_together(read(None, None));
    arrive_together(read(Some(3), None));
    arrive_together(read(None, Some(1)));
}

/// A joining section is the one place that waits: a producer reading what one joins stays a part of
/// its own, though nothing else keeps it from running in lockstep with the makers; its members
/// arrive together.
#[test]
fn a_producer_reading_a_joined_group_is_not_in_lockstep_with_its_makers() {
    let text = |s: &Pipeline| {
        let a = s.add(Planted::CountU).named("a");
        let b = s.add(Planted::CountV).named("b");
        let q = s.add(Planted::ReadArriving).named("q");
        let r = s.add(Planted::ReadNumber).named("r");
        let g = s.group("nest inner")
            .named("g")
            .member("u", a.out(Out::out))
            .member("v", b.out(Out::out));
        q.read(In::p, g).asynchronous();
        r.read(In::n, q.out(Out::out)).asynchronous();
        s.output(r.out(Out::out)).named("shown");
    };
    let p = compile(&built(text));
    assert_eq!(p.tasks(), 2);
    let said: Vec<_> = p.edges().iter().filter(|e| e.edge.ends_with("-> q.p") || e.edge.contains("-> q.p.")).collect();
    assert!(!said.is_empty() && said.iter().all(|e| matches!(&e.lockstep, Some(Err(why)) if why.contains("join of g"))), "{said:?}");
    arrive_together(text);
}

#[test]
fn a_group_read_late_is_the_value_before() {
    let mut p = compile(&built(|s| {
        let a = s.add(Planted::CountU).named("a");
        let b = s.add(Planted::CountV).named("b");
        let r = s.add(Planted::ReadInner).named("r");
        let g = s.group("nest inner")
            .named("g")
            .member("u", a.out(Out::out))
            .member("v", b.out(Out::out));
        r.read(In::p, g).late();
        s.output(r.out(Out::out)).named("shown");
    }));
    assert_eq!((0..3).map(|_| output(&mut p, "shown")).collect::<Vec<_>>(), [0, 1001, 2002]);
}

/// What a group is given wrongly, and its reader: `a` gives a `u`, `b` a `v`, `r` reads both.
struct Given<'s> {
    s: &'s Pipeline,
    a: NodeInstance<'s>,
    b: NodeInstance<'s>,
    r: NodeInstance<'s>,
}

impl<'s> Given<'s> {
    /// A group of type `ty` given `members`.
    fn group(&self, ty: &str, members: &[(&str, Output<'s>)]) -> Group<'s> {
        members.iter().fold(self.s.group(ty).named("g"), |g, (m, from)| g.member(m, from.clone()))
    }

    /// The one that is right.
    fn good(&self) -> Group<'s> {
        self.group("nest inner", &[("u", self.a.out(Out::out)), ("v", self.b.out(Out::out))])
    }
}

#[test]
fn what_is_no_group_is_refused() {
    let refused = |state: fn(&Given), why: Why, at: &str, named: &str| {
        let pipeline = built(|s| {
            let (a, b) = (s.add(Planted::GiveU).named("a"), s.add(Planted::GiveV).named("b"));
            let r = s.add(Planted::ReadInner).named("r");
            state(&Given { s, a, b, r });
            s.output(r.out(Out::out)).named("shown");
        });
        let e = CompiledPipeline::compile(&pipeline, &library()).err().unwrap_or_else(|| panic!("compiled: {why:?} at {at}"));
        assert!(e.iter().any(|i| *i == (why, at) && i.reason.contains(named)), "{why:?} at {at}: {e:?}");
    };
    refused(|g| {
        let (a, b) = (g.a.out(Out::out), g.b.out(Out::out));
        g.r.read(In::p, g.group("nest inner", &[("u", a.clone()), ("u", a), ("v", b)]));
    }, Why::Twice, "g", "`u`");
    refused(|g| {
        let (a, b) = (g.a.out(Out::out), g.b.out(Out::out));
        g.r.read(In::p, g.group("nest inner", &[("u", a), ("v", b.clone()), ("w", b)]));
    }, Why::Unknown, "g", "`w`");
    refused(|g| {
        let a = g.a.out(Out::out);
        g.r.read(In::p, g.group("nest inner", &[("u", a.clone()), ("v", a)]));
    }, Why::TypeMismatch, "g", "`v`");
    refused(|g| { g.r.read(In::p, g.group("nest inner", &[("u", g.a.out(Out::out))])); }, Why::Unfit, "r.p", "v");
    refused(|g| { g.r.read(In::p, g.group("nest inner", &[("u", g.a.out(Out::out)), ("v", g.b.out(Out::other))])); }, Why::Unknown, "g", "`other`");
    refused(|g| { g.r.read(In::p, g.group("nest inner", &[])); }, Why::MissingInput, "g", "");
    refused(|g| { g.r.read(In::p, g.group("nest inner u", &[("u", g.a.out(Out::out))])); }, Why::TypeMismatch, "g", "`nest inner u`");
    refused(|g| { g.r.read(In::p, g.group("nothing", &[("u", g.a.out(Out::out))])); }, Why::Unknown, "g", "`nothing`");
    refused(|g| { g.r.read(In::p, g.good().out("w")); }, Why::Unknown, "g.w -> r.p", "`w`");
    refused(|g| { g.r.read(In::q, g.good()); }, Why::Unknown, "r.q", "`q`");
    refused(|g| {
        let good = g.good();
        g.s.add(Planted::ReadNumber).named("s").read(In::n, good);
        g.r.read(In::p, good);
    }, Why::TypeMismatch, "g.value -> s.n", "");
    // One member of what is given is taken, and is not given.
    refused(|g| {
        let v = g.group("nest inner", &[("v", g.b.out(Out::out))]);
        g.s.add(Planted::ReadU).named("s").read(In::u, v);
        g.r.read(In::p, v);
    }, Why::PartsNotGiven, "s.u", "u");
    refused(|g| {
        let own = g.group("nest", &[]);
        g.r.read(In::p, own.member("inner", own));
    }, Why::TypeMismatch, "g", "`inner`");
    // Read as it arrives, one of input nodes alone cannot be known to arrive together.
    let inputs = built(|s| {
        let (x, y) = (s.input("nest inner u").named("x"), s.input("nest inner v").named("y"));
        let r = s.add(Planted::ReadArriving).named("r");
        r.read(In::p, s.group("nest inner").named("g").member("u", x).member("v", y)).asynchronous();
        s.output(r.out(Out::out)).named("shown");
    });
    let e = CompiledPipeline::compile(&inputs, &library()).err().unwrap();
    assert_eq!(e, [(Why::NotBuilt, "join of g")]);
    // An input node read whole by no port there is, a group beside it or not, ends in a refusal.
    for grouped in [false, true] {
        let pipeline = built(|s| {
            let (whole, r) = (s.input("nest inner").named("in"), s.add(Planted::ReadInner).named("r"));
            if grouped {
                s.group("nest").named("g").member("inner", whole);
            }
            r.read(In::gone, whole);
            s.output(r.out(Out::out)).named("shown");
        });
        let e = CompiledPipeline::compile(&pipeline, &library()).err().unwrap();
        assert!(e.iter().any(|i| i.at.contains("r.gone") || i.at.contains("in.value")), "{e:?}");
    }
}

/// Faults of groups and of values of members, all in one pipeline: each says what it says alone.
#[test]
fn a_fault_of_a_group_is_refused_beside_every_other() {
    // A group `name` given `members` (the ends of its own node instances `a`, a `u`, and `b`, a
    // `v`, or of others by their whole name), read by its `r`; and `more`.
    let read = |name: &str, members: &[(&str, &str)], more: fn(&mut BuiltPipeline)| {
        let [a, b, r] = ["a", "b", "r"].map(|n| format!("{name}{n}"));
        wired(&[(&a, "give_u"), (&b, "give_v"), (&r, "read_inner")], &[(name, &format!("{r}.p"))], |g| {
            g.groups.push(group_of(name, "nest inner", members));
            show(g, &format!("{name}o"), &format!("{r}.out"));
            more(g);
        })
    };
    let faults: [(BuiltPipeline, &[(Why, &str)]); 10] = [
        (read("t", &[("u", "ta.out"), ("v", "ta.out")], |_| {}), &[(Why::TypeMismatch, "t")]),
        // Given a node instance of no node: refused by the node instance alone.
        (read("n", &[("u", "na.out"), ("v", "nn.out")], |g| g.instances.push(instance_of("nn", "nothing"))), &[(Why::Unknown, "nn")]),
        (read("i", &[("u", "ia.out"), ("v", "in")], |g| g.inputs.push(input_instance("in", "nothing", &[]))), &[(Why::Unknown, "i")]),
        (read("p", &[("u", "pa.out")], |_| {}), &[(Why::Unfit, "pr.p")]),
        (read("m", &[("u", "ma.out"), ("v", "mb.out")], |g| {
            g.instances.push(instance_of("ms", "read_number"));
            g.edges.push(link("m", "ms.n"));
        }), &[(Why::TypeMismatch, "m.value -> ms.n")]),
        // A group given a refused one is as refused, and says nothing.
        (read("o", &[("w", "oa.out")], |g| {
            g.groups.push(group_of("oo", "nest", &[("inner", "o")]));
            g.instances.push(instance_of("os", "read_u"));
            g.edges.push(link("oo.inner.u", "os.u"));
        }), &[(Why::Unknown, "o")]),
        // Given a node that is not there, given a member by an edge, and of a name taken: no
        // pipeline can state these.
        (read("x", &[("u", "xa.out"), ("v", "gone.out")], |_| {}), &[(Why::Unknown, "x")]),
        (read("e", &[("u", "ea.out"), ("v", "eb.out")], |g| g.edges.push(link("ea.out", "e.u"))), &[(Why::Unknown, "ea.out -> e.u")]),
        (read("w", &[("u", "wa.out"), ("v", "wb.out")], |g| g.groups.push(group_of("w", "nest inner", &[("u", "wa.out")]))), &[(Why::Twice, "w")]),
        (wired(&[("z", "read_u")], &[], |_| {}), &[(Why::MissingInput, "z")]),
    ];
    mr_testing::refused_beside_each_other(&library(), &faults);
}

/// The example of the builder's documentation.
#[test]
fn the_example_builds_what_it_says() {
    let s = Pipeline::default();
    let (near, far) = (s.add(Planted::SomeNear), s.add(Planted::SomeFar));
    let both = s.group("some members").named("both");
    both.member("near", near.out(Out::out)).member("far", far.out(Out::out));
    s.add(Planted::SomeReader).read(In::pair, both);
    s.add(Planted::SomeProbe).read(In::far, both.out("far"));
    let g = s.built().unwrap();
    let member = |name: &str, from: &str| (name.to_string(), mr_testing::end(from));
    assert_eq!((g.groups[0].name.as_str(), g.groups[0].ty.as_str()), ("both", "some members"));
    assert_eq!(g.groups[0].members, [member("near", "some_near.out"), member("far", "some_far.out")]);
    assert_eq!(g.edges[1].from.to_string(), "both.far");
}

#[test]
fn a_group_given_no_name_is_named_after_its_type_and_nothing_shares_its_name() {
    let s = Pipeline::default();
    let a = s.add(Planted::SomePart);
    let g = s.group("some members").member("x", a.out(Out::x));
    s.group("some members");
    s.output(g);
    let g = s.built().unwrap();
    assert_eq!(g.groups.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["some_members", "some_members2"]);
    assert_eq!(g.outputs, [("some_members".to_string(), mr_testing::end("some_members"))]);
    s.add(Planted::Other).named("x");
    s.group("t").named("x");
    assert!(s.built().unwrap_err().contains("more than one input node, node instance or group named `x`"));
    let (s, other) = (Pipeline::default(), Pipeline::default());
    s.group("t").member("m", other.add(Planted::N).out(Out::o));
    assert!(s.built().unwrap_err().contains("another pipeline"));
}

#[test]
fn a_status_tells_the_joining_parts() {
    let text = |s: &Pipeline| {
        let a = s.add(Planted::GiveU).named("a");
        let b = s.add(Planted::GiveV).named("b");
        let r = s.add(Planted::ReadInner).named("r");
        let g = s.group("nest inner")
            .named("g")
            .member("u", a.out(Out::out))
            .member("v", b.out(Out::out));
        r.read(In::p, g);
        s.output(r.out(Out::out)).named("shown");
    };
    let p = compile(&built(text));
    let status = mr_core::Status::of(&p);
    assert_eq!(status.joins, p.joins());
    assert_eq!(status.edge_shown("g.value -> r.p").and_then(|e| e.joined.clone()).as_deref(), Some("join of g"));
}

/// A shipped renderer whose world is a group of three input nodes compiles as the shipped one:
/// the same functions run, every edge comes out alike (fused, stored, called), its world only
/// put together by one joining section; the features a view requests reach through it.
#[test]
fn a_world_put_together_by_a_group_compiles_as_one_that_comes_whole() {
    let lib = mr_parts::library();
    // Its world an input whole, in place of the nodes making it and its day.
    let mut shipped = mr_testing::pipeline("spine");
    let making = |id: &str| ["world", "day"].contains(&id);
    shipped.instances.retain(|n| !making(&n.id));
    shipped.edges.retain(|e| !making(&e.to.instance));
    shipped.edges.iter_mut().filter(|e| making(&e.from.instance)).for_each(|e| e.from = mr_testing::end("world"));
    shipped.inputs.push(mr_testing::input_instance("world", "world", &[]));
    let at = shipped.inputs.iter().position(|i| i.ty == "world").expect("its world");
    let world = shipped.inputs[at].name.clone();
    let port = mr_core::input::stored_type(&lib, "world").unwrap();
    let parts = port.parts.as_ref().unwrap().parts;
    let mut put_together = shipped.clone();
    let own = parts.iter().enumerate().map(|(k, m)| {
        let (name, ty) = (format!("its_{}", m.name), port.member(k).category_name());
        InputSpec { name, ty, fields: vec![], knobs: vec![], places: Default::default() }
    });
    put_together.inputs.splice(at..=at, own);
    let members = parts.iter().map(|m| (m.name.to_string(), mr_testing::end(&format!("its_{}", m.name)))).collect();
    put_together.groups.push(GroupSpec { name: world.clone(), ty: "world".into(), members, places: Default::default() });
    let compile = |g: &BuiltPipeline| CompiledPipeline::compile(g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let (whole, grouped) = (compile(&shipped), compile(&put_together));
    // Names of the world's input nodes apart.
    let own = |calls: Vec<String>| {
        let mut own: Vec<String> = calls.into_iter().map(|c| c.replace("its_", &format!("{world}."))).collect();
        own.sort();
        own
    };
    assert_eq!(own(whole.calls()), own(grouped.calls()));
    let came = |p: &CompiledPipeline| own(p.edges().iter().map(|e| format!("{} {:?} {:?}", e.edge, e.how, e.parts)).collect()).into_iter().map(|e| e.replace(".value", "")).collect::<Vec<_>>();
    assert_eq!(came(&whole), came(&grouped));
    assert_eq!(whole.features(), grouped.features());
    assert_eq!(whole.joins(), []);
    // The storage reads its volume alone; what reads materials and lighting reads each alone
    // too, where no port of the renderer reads both.
    let together = grouped.edges().iter().filter(|e| e.joined.is_some()).count();
    assert_eq!(together > 0, !grouped.joins().is_empty());
}
