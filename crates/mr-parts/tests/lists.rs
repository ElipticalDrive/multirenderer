//! List inputs ([`mr_core::Port::list`](fn@mr_core::Port::list)), with planted components: an
//! input taking several edges, each a member with its own timing, whatever their number.
//!
//! `merge` hands on the items of its members, one member after the other in the order of their
//! numbers: a merge node is any node reading a list. A loop reading what two outputs gave it
//! loses nothing of either, equal to a loop by hand; a late member is empty in the first run; a
//! list with no member runs where it is optional and is refused where it is needed; a component
//! lacking the list, put in the place of one having it, leaves its edges unread. `summed` is a
//! node type with a reference, whose technique in text repeats its lines per member: compared
//! with two members and with none, wrong ones found each way.
use std::any::TypeId;

use mr_core::known::{Expect, Frame, Known, by_member, given};
use mr_core::structure::{Node, Part as _, Structure};
use mr_core::{
    Access, BuiltStructure, Component, Domain, DynNode, EdgeOf, FnDecl, GridSize,
    InputRole, Io, KnobShape, Knobs, Library, MetaField, NodeType, OutputOf, OutputRole, Port,
    PortRole, Program, Read, Write, Why, Invalid,
};
use mr_parts::planted::{self, changing};
use mr_testing::{built, stored_words};

mr_core::roles! { in { r#in, first, items } out { out, none, more, seen } }

mr_core::parts! {
    Planted {
        Items = "items", Ticks = "ticks", Halves = "halves", Held = "held", Merge = "merge",
        Wrong = "wrong", MergeNone = "merge_none", MergeSome = "merge_some", MergeOne = "merge_one",
    }
}

fn apis() -> (&'static str, &'static str) {
    planted::apis(&mr_parts::library())
}

fn words(name: &'static str) -> Port {
    planted::list(name, apis())
}

/// A function of a native API, once a run, reading `reads` at any index, writing its output 0.
fn once(reads: &[usize]) -> FnDecl {
    let reads = reads.iter().map(|&input| Read::Input { input, how: Access::AtAny }).collect();
    FnDecl { reads, writes: vec![Out::out.write(mr_core::Out::One)], apis: vec![apis().0], ..FnDecl::new("give", Domain::Once) }
}

fn component(inputs: Vec<Port>, functions: Vec<FnDecl>, new: fn(&Knobs) -> Box<dyn DynNode>) -> Component {
    Component { inputs, outputs: vec![words("out")], functions, ..Component::new("Planted, of lists.", mr_core::node_maker(new)) }
}

/// The items of every member of its list input 0, in order, after `own`.
struct Merge {
    members: Vec<PortRole>,
    own: Vec<u32>,
}

impl DynNode for Merge {
    fn call(&mut self, _: usize, io: &mut Io) {
        let given = self.members.iter().flat_map(|k| io.read::<Vec<u32>>(*k).clone());
        io.write(Out::out, self.own.iter().copied().chain(given).collect::<Vec<u32>>());
    }
}

/// Marks the node type of `merge` and what stands in its place.
struct Merged;

fn merge() -> Component {
    component(vec![words("in").ordered_list().optional()], vec![once(&[0])], |k| Box::new(Merge { members: k.members_read(In::r#in), own: vec![] }))
}

/// [`merge`] needing a member, its items of a type synchronous only.
fn merge_some() -> Component {
    let c = merge();
    Component { inputs: vec![words("in").modes(mr_core::asking::Modes::SYNCHRONOUS).ordered_list()], ..c }
}

/// Of the type of [`merge`], with no list: its one item is 7.
fn merge_none() -> Component {
    component(vec![], vec![once(&[])], |_| Box::new(Merge { members: vec![], own: vec![7] }))
}

/// Of the type of [`merge`], taking one value of the role.
fn merge_one() -> Component {
    component(vec![words("in").optional()], vec![once(&[0])], |_| Box::new(Merge { members: vec![words("in").role()], own: vec![] }))
}

/// The items 40, 27, 13; `none`: no items.
struct Items;

impl DynNode for Items {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, ITEMS.to_vec());
        io.write(Out::none, Vec::<u32>::new());
    }
}

const ITEMS: [u32; 3] = [40, 27, 13];

fn items() -> Component {
    let mut f = once(&[]);
    f.writes.push(Out::none.write(mr_core::Out::One));
    Component { outputs: vec![words("out"), words("none")], ..component(vec![], vec![f], |_| Box::new(Items)) }
}

/// The number of its run, from 1.
struct Ticks(u32);

impl DynNode for Ticks {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += 1;
        io.write(Out::out, vec![self.0]);
    }
}

fn ticks() -> Component {
    let mut f = once(&[]);
    f.reads = vec![Read::State];
    f.writes.push(Write::State);
    component(vec![], vec![f], |_| Box::new(Ticks(0)))
}

/// Items over `in`, starting as `first`: `out` v / 2 of each above 1 and `more` v / 3 of each
/// above 2, work that ends; `seen` each.
struct Halves;

fn halves_of(items: &[u32]) -> [Vec<u32>; 2] {
    [2, 3].map(|d| items.iter().filter(|v| **v >= d).map(|v| v / d).collect())
}

impl DynNode for Halves {
    fn call(&mut self, _: usize, io: &mut Io) {
        let items: Vec<u32> = io.read::<Vec<u32>>(In::r#in).clone();
        let [half, third] = halves_of(&items);
        io.write(Out::out, half);
        io.write(Out::more, third);
        io.write(Out::seen, items);
    }
}

fn halves() -> Component {
    let out = |port, how| Write::Output { port, how };
    let f = FnDecl {
        reads: vec![In::r#in.read(Access::AtOwn)],
        writes: vec![out(0, mr_core::Out::Work), out(1, mr_core::Out::Work), out(2, mr_core::Out::Emit)],
        apis: vec![apis().0],
        ..FnDecl::new("halve", In::r#in.items())
    };
    let outputs = vec![words("out"), words("more"), words("seen")];
    Component { outputs, ..component(vec![words("in").starts_as(In::first), words("first").optional()], vec![f], |_| Box::new(Halves)) }
}

fn merged() -> NodeType {
    let list = EdgeOf::of::<Vec<u32>>();
    NodeType {
        doc: "Merges items.",
        is: Some(TypeId::of::<Merged>()),
        input_roles: vec![mr_core::InputOf::new("in", list)],
        outputs: vec![OutputOf::new("out", list)],
        form: &[MetaField::IS_COMPARED],
        ..Default::default()
    }
}

fn library() -> Library {
    let mut lib = changing::library();
    lib.types_mut().extend([("merged", merged as mr_core::MakeNodeType), ("summed", summed_type), ("totalled", || NodeType { is: Some(TypeId::of::<Total>()), ..summed_type() })]);
    lib.components_mut().extend([
        (Planted::Merge.name(), mr_core::component_of::<Merged>(merge)),
        ("merge_some", mr_core::component_of::<Merged>(merge_some)),
        ("merge_none", mr_core::component_of::<Merged>(merge_none)),
        ("merge_one", mr_core::component_of::<Merged>(merge_one)),
        (Planted::Items.name(), mr_core::component_maker(items)),
        (Planted::Ticks.name(), mr_core::component_maker(ticks)),
        (Planted::Halves.name(), mr_core::component_maker(halves)),
        ("summed", mr_core::component_of::<Summed>(summed)),
        ("summed_text", mr_core::component_of::<Summed>(|| summed_text(0, SUMMED))),
        ("summed_first", mr_core::component_of::<Summed>(|| summed_text(1, SUMMED))),
        ("summed_empty", mr_core::component_of::<Summed>(|| summed_text(2, SUMMED))),
        ("summed_unsaid", mr_core::component_of::<Summed>(|| as_a_set(summed_text(0, SUMMED)))),
        ("total", mr_core::component_of::<Total>(|| total(3))),
        ("total_back", mr_core::component_of::<Total>(|| compared_total(4))),
        ("total_weighed", mr_core::component_of::<Total>(|| compared_total(0))),
    ]);
    lib
}

fn named<'s>(s: &'s Structure, id: &str, component: Planted) -> Node<'s> {
    s.add(component).named(id)
}

/// The structure `wire` makes around the node `m` of `component`, its `out` shown.
fn around(component: Planted, wire: impl FnOnce(&Structure, Node)) -> BuiltStructure {
    built(|s| {
        let m = named(s, "m", component);
        wire(s, m);
        s.output(m.out(Out::out)).named("out");
    })
}

/// What `out` holds in each of `runs` runs.
fn runs(g: &BuiltStructure, runs: usize) -> Vec<Vec<u32>> {
    let mut p = Program::compile(g, &library()).unwrap_or_else(|e| panic!("{g}{e:?}"));
    (0..runs).map(|_| stored_words(&mut p).remove("out").expect("shown")).collect()
}

fn refusals(g: &BuiltStructure) -> Vec<Invalid> {
    Program::compile(g, &library()).err().expect("refused")
}

/// Members named by any numbers are read in the order of the numbers; `read_each` numbers on
/// after those there are; one output may be two members.
#[test]
fn a_list_is_read_in_the_order_of_its_members_numbers() {
    let g = around(Planted::Merge, |s, m| {
        let (a, t) = (named(s, "a", Planted::Items), named(s, "t", Planted::Ticks));
        m.read(In::r#in.member(5), a.out(Out::out));
        m.read(In::r#in.member(2), t.out(Out::out));
        let made = m.read_each(In::r#in, [t.out(Out::out), a.out(Out::none), t.out(Out::out)]);
        assert_eq!(made.len(), 3);
    });
    let into: Vec<&str> = g.edges.iter().map(|e| e.to.port.as_str()).collect();
    assert_eq!(into, ["in.5", "in.2", "in.6", "in.7", "in.8"]);
    assert_eq!(runs(&g, 2), [vec![1, 40, 27, 13, 1, 1], vec![2, 40, 27, 13, 2, 2]]);
}

/// Declared by `node_type!`, the method of a role not required takes a value of the role's edge type,
/// marked as any value read is, and what such an output gives is of its role's; a list's
/// members are named, by whoever builds the structure.
#[test]
fn a_roles_method_takes_its_edge_type_and_a_lists_members_are_named() {
    mod gathers {
        mr_core::node_type! {
            Gathers: "Gathers items.";
            takes { size: Vec<u32> }
            roles { items: Vec<u32>, more: Vec<u32> }
            gives { out: Vec<u32> }
            roles { rest: Vec<u32> }
            form: &[mr_core::MetaField::IS_COMPARED],
        }
    }
    struct Gather;
    impl mr_core::structure::Part for Gather {
        type Is<'s> = gathers::Gathers<'s>;
        fn name(&self) -> &'static str {
            "gather"
        }
    }
    let t = gathers::node_type();
    assert_eq!((t.input_names(), t.output_names()), (vec!["size", "items", "more"], vec!["out", "rest"]));
    let g = built(|s| {
        let (a, x) = (named(s, "a", Planted::Items), s.add(Gather));
        x.size(a.out(Out::none)).more(x.rest.late());
        x.node().read(In::items.member(0), a.out(Out::out));
        x.node().read(In::items.member(1), x.out).late();
        s.output(x.out).named("out");
    });
    let into: Vec<(&str, bool)> = g.edges.iter().map(|e| (e.to.port.as_str(), e.timing == mr_core::structure::Timing::Late)).collect();
    assert_eq!(into, [("size", false), ("more", true), ("items.0", false), ("items.1", true)]);
}

/// Each member has its own timing: a late one is empty in the first run, then the run before's;
/// an asynchronous one is taken where the list's type supports it, and refused where it does not.
#[test]
fn each_member_has_its_own_timing() {
    let late = around(Planted::Merge, |s, m| {
        let t = named(s, "t", Planted::Ticks);
        let made = m.read_each(In::r#in, [t.out(Out::out), t.out(Out::out)]);
        made.into_iter().next().expect("two").late();
    });
    assert_eq!(runs(&late, 3), [vec![1], vec![1, 2], vec![2, 3]]);
    let apart = |component: Planted| {
        around(component, |s, m| {
            m.read(In::r#in.member(0), named(s, "a", Planted::Items).out(Out::out));
            m.read(In::r#in.member(1), named(s, "t", Planted::Ticks).out(Out::out)).asynchronous();
        })
    };
    for got in runs(&apart(Planted::Merge), 3) {
        assert!(got.starts_with(&ITEMS) && got.len() <= ITEMS.len() + 1, "{got:?}");
    }
    assert_eq!(refusals(&apart(Planted::MergeSome)), [(Why::TypeMismatch, "t.out -> m.in.1")]);
}

/// A list with no member runs where its component does without it, and is refused as any input
/// not connected where it needs it.
#[test]
fn a_list_without_members_is_as_its_need_says() {
    let alone = |component: Planted| around(component, |_, _| ());
    assert_eq!(runs(&alone(Planted::Merge), 1), [Vec::<u32>::new()]);
    assert_eq!(refusals(&alone(Planted::MergeSome)), [(Why::MissingInput, "m")]);
}

/// An edge into the list itself is a member of it; two of them, two into one member and an iterated
/// one into a member, which starts as nothing, are each refused by name.
#[test]
fn an_edge_enters_a_list_as_one_member() {
    let bare = |edges: usize| {
        around(Planted::Merge, |s, m| {
            let t = named(s, "t", Planted::Ticks);
            m.read(In::r#in.member(3), t.out(Out::out));
            (0..edges).for_each(|_| _ = m.read(In::r#in, t.out(Out::out)));
        })
    };
    assert_eq!(runs(&bare(1), 1), [[1, 1]]);
    let said = refusals(&bare(2));
    assert!(said.iter().all(|e| *e == (Why::Unknown, "t.out -> m.in")) && said[0].reason.contains("(`in.0`, `in.1`)"), "{said:?}");
    let twice = around(Planted::Merge, |s, m| {
        m.read(In::r#in.member(0), named(s, "a", Planted::Items).out(Out::out));
        m.read(In::r#in.member(0), named(s, "t", Planted::Ticks).out(Out::out));
    });
    let said = refusals(&twice);
    assert!(said == [(Why::Twice, "t.out -> m.in.0")] && said[0].reason.contains("`a.out -> m.in.0`"), "{said:?}");
    let fed_back = around(Planted::Merge, |s, m| {
        let h = named(s, "h", Planted::Halves);
        h.read(In::first, named(s, "a", Planted::Items).out(Out::out));
        h.read(In::r#in, m.out(Out::out));
        m.read(In::r#in.member(0), h.out(Out::out)).iterated();
    });
    let said = refusals(&fed_back);
    assert!(said.iter().any(|e| *e == (Why::TypeMismatch, "h.out -> m.in.0")), "{said:?}");
}

/// A component of the type lacking the list, in the place of one having it: its edges stand
/// unread, whatever their number, and the structure is not refused.
#[test]
fn a_component_without_the_list_leaves_its_edges_unread() {
    let of = |component: Planted| {
        around(component, |s, m| {
            let a = named(s, "a", Planted::Items);
            m.read_each(In::r#in, [a.out(Out::out), a.out(Out::none), a.out(Out::out)]);
        })
    };
    assert_eq!(runs(&of(Planted::Merge), 1)[0].len(), 2 * ITEMS.len());
    assert_eq!(runs(&of(Planted::MergeNone), 1), [[7]]);
    let edges = mr_core::meta::taken(&of(Planted::MergeNone), &library()).0.edges.len();
    assert_eq!(edges, 0, "each unread");
}

/// A component taking one value of the role, in the place of one having a list of it, reads any one of
/// those connected, the others unread, and no edge is refused, whatever their numbers; the one having
/// the list put back reads them all. So the one edge into the one value is a list's member.
#[test]
fn a_component_taking_fewer_of_a_role_reads_any_of_them() {
    let of = |component: Planted, edges: usize| {
        around(component, |s, m| {
            let t = named(s, "t", Planted::Ticks);
            (0..edges).for_each(|k| _ = m.read(In::r#in.member(2 * k + 1), t.out(Out::out)));
        })
    };
    let lib = library();
    for edges in 1..4 {
        let mut g = of(Planted::Merge, edges);
        let whole = g.clone();
        assert_eq!(runs(&g, 1), [vec![1; edges]]);
        for (component, read) in [("merge_one", 1), ("merge", edges)] {
            mr_core::structure::Settings::parse([format!("m={component}").as_str()]).unwrap().apply(&mut g, &lib, &[]).unwrap();
            assert_eq!(g.edges, whole.edges, "{component}");
            assert_eq!(runs(&g, 1), [vec![1; read]], "{component}");
            assert_eq!(mr_core::meta::taken(&g, &lib).0.edges.len(), read, "{component}");
        }
    }
    let one = |component: Planted| around(component, |s, m| _ = m.read(In::r#in, named(s, "t", Planted::Ticks).out(Out::out)));
    for component in [Planted::MergeOne, Planted::Merge] {
        assert_eq!(runs(&one(component), 1), [[1]], "{component:?}");
    }
}

/// One of them observed is refused, by the edge and the observation's name: no input takes what it
/// carries, so none is there to hand out. The component having the list hands it out.
#[test]
fn an_edge_observed_into_a_list_its_component_is_without_is_refused() {
    let of = |component: Planted| {
        let mut g = around(component, |s, m| {
            let a = named(s, "a", Planted::Items);
            m.read_each(In::r#in, [a.out(Out::out)]);
        });
        g.edges.iter_mut().find(|e| e.from.node == "a").expect("the edge").observe = Some("seen".into());
        g
    };
    let made = |component: Planted| Program::compile(&of(component), &library());
    let mut p = made(Planted::Merge).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(p.next_values().unwrap().iter().any(|o| o.name == "seen"));
    let e = made(Planted::MergeNone).err().expect("refused");
    let at = of(Planted::MergeNone).edges.iter().find(|e| e.observe.is_some()).map(|e| format!("{} -> {}", e.from, e.to)).unwrap();
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(e[0] == (Why::Unknown, at.as_str()) && e[0].reason.contains("`seen`"), "{e:?}");
}

/// `q` reads in every round both what `p` gave in it and what itself gave in the round before
/// (kept by `h`, which starts with no items), merged; and what it gives besides feeds `p`. Nothing
/// is lost: `q` sees what a loop by hand does.
#[test]
fn a_loop_reading_a_merge_loses_nothing_of_either() {
    let g = built(|s| {
        let (a, p, q) = (named(s, "a", Planted::Items), named(s, "p", Planted::Halves), named(s, "q", Planted::Halves));
        let (h, m) = (named(s, "h", Planted::Held), named(s, "m", Planted::Merge));
        p.read(In::first, a.out(Out::out));
        p.read(In::r#in, q.out(Out::more)).iterated();
        h.read(In::first, a.out(Out::none));
        h.read(In::r#in, q.out(Out::out)).iterated();
        m.read_each(In::r#in, [p.out(Out::out), h.out(Out::out)]);
        q.read(In::r#in, m.out(Out::out));
        s.output(q.out(Out::seen)).named("out");
    });
    let (mut p, mut held, mut seen): (_, _, Vec<u32>) = (ITEMS.to_vec(), vec![], vec![]);
    let mut rounds = 0;
    while !(p.is_empty() && held.is_empty()) {
        let q = [std::mem::take(&mut halves_of(&p)[0]), held].concat();
        seen.extend(&q);
        [held, p] = halves_of(&q);
        rounds += 1;
    }
    assert!(rounds > 3, "several rounds: {rounds}");
    // An item handed on by one alone would leave the other's out.
    let mut lib = library();
    lib.components_mut().push((Planted::Held.name(), mr_core::component_maker(held_back)));
    let mut program = Program::compile(&g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    for _ in 0..2 {
        assert_eq!(stored_words(&mut program)["out"], seen);
    }
}

/// What it runs over, handed on: `in`, starting as `first`.
fn held_back() -> Component {
    struct Held;
    impl DynNode for Held {
        fn call(&mut self, _: usize, io: &mut Io) {
            let items = io.read::<Vec<u32>>(In::r#in).clone();
            io.write(Out::out, items);
        }
    }
    let mut f = once(&[0]);
    f.domain = In::r#in.items();
    f.reads = vec![In::r#in.read(Access::AtOwn)];
    component(vec![words("in").starts_as(In::first), words("first").optional()], vec![f], |_| Box::new(Held))
}

/// A list is refused where a function would run over it, or as what an input starts as.
#[test]
fn a_list_declared_as_one_value_is_refused() {
    let said = |c: Component| {
        let mut lib = library();
        lib.components_mut().push(("wrong", mr_core::component_maker(move || c.clone())));
        let g = around(Planted::Wrong, |s, m| _ = m.read(In::r#in.member(0), named(s, "a", Planted::Items).out(Out::out)));
        let e = Program::compile(&g, &lib).err().expect("refused");
        assert!(e.iter().any(|e| *e == (Why::Part, "m")), "{e:?}");
        mr_core::compile::said(&e)
    };
    let over = |domain| {
        let mut c = merge();
        c.functions[0].domain = domain;
        said(c)
    };
    for domain in [In::r#in.items(), Domain::Grid(In::r#in.extent(&planted::FLAT))] {
        let why = over(domain);
        assert!(why.contains("`give` runs over its input `in`, a list, which has several values and no one size"), "{why}");
    }
    // Nor is a grid it writes, not running over it, sized by one.
    let size = In::r#in.extent(&planted::FLAT);
    for how in [mr_core::Out::Whole(size), mr_core::Out::Scatter(mr_core::Combine::Unique, size)] {
        let mut c = merge();
        c.functions[0].writes = vec![Write::Output { port: 0, how }];
        let why = said(c);
        assert!(why.contains("`give` states the size of a grid from its input `in`, a list, which has several values and no one size"), "{how:?}: {why}");
    }
    let mut c = merge();
    c.inputs.push(words("more").starts_as(In::r#in).optional());
    let why = said(c);
    assert!(why.contains("its input `more` starts as `in`, a list"), "{why}");
    // Whether an input is a list is its component's to say: another of the type takes one value.
    let mut lib = library();
    fn plain() -> Component {
        Component { inputs: vec![words("in").optional()], ..merge() }
    }
    lib.components_mut().push(("plain", mr_core::component_of::<Merged>(plain)));
    let why = mr_core::meta::refused(&lib).join("\n");
    assert!(!why.contains("component `plain`"), "{why}");
}

/// Marks the node type of `summed`.
struct Summed;

fn summed_type() -> NodeType {
    let readings = EdgeOf::of::<Vec<changing::Reading>>();
    NodeType {
        doc: "Sums readings.",
        is: Some(TypeId::of::<Summed>()),
        input_roles: vec![mr_core::InputOf::new("in", readings)],
        outputs: vec![OutputOf::new("out", readings)],
        form: &[MetaField::IS_COMPARED],
        ..Default::default()
    }
}

/// Per index the sum of its members' readings there, member k's k + 1 times; `wrong` 1 leaves
/// out the last of several members, 2 gives ones where there is none; 3 weighs them alike, 4 too, read
/// from the last to the first.
struct Sum {
    members: Vec<PortRole>,
    wrong: u32,
}

impl DynNode for Sum {
    fn call(&mut self, _: usize, io: &mut Io) {
        let count = self.members.len() - usize::from(self.wrong == 1 && self.members.len() > 1);
        let mut sums = vec![u32::from(self.wrong == 2 && count == 0); changing::MANY];
        let mut members: Vec<(usize, PortRole)> = self.members[..count].iter().copied().enumerate().collect();
        if self.wrong == 4 {
            members.reverse();
        }
        for (k, member) in members {
            let given = io.read::<Vec<changing::Reading>>(member);
            let weight = if self.wrong > 2 { 1 } else { k as u32 + 1 };
            sums.iter_mut().zip(given).for_each(|(s, r)| *s += weight * r.0);
        }
        io.write(Out::out, sums.into_iter().map(changing::Reading).collect::<Vec<_>>());
    }
}

/// The reference.
fn summed() -> Component {
    let port = |name| Port { name, ..changing::source().outputs[0].clone() };
    let known = || {
        let all = |r: u32| given(vec![changing::Reading(r); changing::MANY]);
        let expect = |r: u32| vec![Some(Expect::stored(vec![changing::Reading(r); changing::MANY]))];
        let frames = vec![
            Frame { inputs: vec![by_member(vec![("0", all(5)), ("1", all(7))])], expect: expect(19) },
            Frame { inputs: vec![by_member(vec![("0", all(1)), ("1", all(3))])], expect: expect(7) },
        ];
        let alone = vec![Frame { inputs: vec![None], expect: expect(0) }];
        vec![Known { name: "two members", at: vec![], frames }, Known { name: "no member", at: vec![], frames: alone }]
    };
    Component {
        inputs: vec![port("in").ordered_list().optional()],
        outputs: vec![port("out")],
        functions: vec![once(&[0])],
        meta: &[("is", "reference")],
        known: mr_core::known_maker(known),
        ..Component::new("Planted: its members' readings summed.", mr_core::node_maker(|k| Box::new(Sum { members: k.members_read(In::r#in), wrong: 0 })))
    }
}

/// Marks the node type of `total`: the members' readings summed, each as it is.
struct Total;

/// `c`, saying nothing of an order of its members.
fn as_a_set(mut c: Component) -> Component {
    c.inputs[0].ordered = false;
    c
}

/// The reference of [`Total`], its members a set, summing them as `wrong` says.
fn total(wrong: u32) -> Component {
    let known = || {
        let all = |r: u32| given(vec![changing::Reading(r); changing::MANY]);
        let one = |name, a, b| {
            let expect = vec![Some(Expect::stored(vec![changing::Reading(a + b); changing::MANY]))];
            Known { name, at: vec![], frames: vec![Frame { inputs: vec![by_member(vec![("0", all(a)), ("1", all(b))])], expect }] }
        };
        vec![one("five and seven", 5, 7), one("one and three", 1, 3)]
    };
    Component { known: mr_core::known_maker(known), new: mr_core::node_maker(move |k| Box::new(Sum { members: k.members_read(In::r#in), wrong })), ..as_a_set(summed()) }
}

/// The same, compared with it.
fn compared_total(wrong: u32) -> Component {
    Component { meta: &[], tested: Some("total"), known: mr_core::known_maker(mr_core::known::none), ..total(wrong) }
}

/// A row of [`changing::MANY`].
const ROW: KnobShape = KnobShape::new("row", |_| [changing::MANY as u32, 1]);

/// The same in text, over a row, its members read at the call's own index.
fn summed_text(wrong: u32, code: &'static str) -> Component {
    let f = FnDecl {
        reads: vec![Read::Input { input: 0, how: Access::AtOwn }],
        writes: vec![Write::Output { port: 0, how: mr_core::Out::One }],
        apis: vec![apis().0, apis().1],
        ..FnDecl::new("sum", Domain::Grid(GridSize::Knobs(&ROW)))
    };
    Component {
        functions: vec![f],
        code: vec![(apis().1, code)],
        meta: &[],
        tested: Some("summed"),
        known: mr_core::known_maker(mr_core::known::none),
        new: mr_core::node_maker(move |k| Box::new(Sum { members: k.members_read(In::r#in), wrong })),
        ..summed()
    }
}

const SUMMED: &str = "
fn $self.sum(px: vec2<u32>, extent: vec2<u32>,
$each in
    v#: u32,
$end
) -> u32 {
    var sum = 0u;
$each in
    sum += (#u + 1u) * v#;
$end
    return sum;
}
";

/// A type with a list is compared with its reference with two members, each fed by a value of its
/// own, and with none: the technique in text exact, one leaving the second member out and one
/// wrong without members each found.
#[test]
fn a_list_is_checked_with_members_and_without() {
    let _keep = mr_core::Keep::new();
    let lib = library();
    let refused = mr_core::meta::refused(&lib);
    assert!(!refused.iter().any(|w| w.contains("summed")), "{refused:?}");
    let sampling = mr_core::check::Sampling { seeds: vec![1], frames: 2, ways: 8 };
    let equal = |name: &str| -> Vec<(String, bool)> {
        let scores = mr_core::check::check(&lib, name, &sampling).into_iter().filter(|s| !s.outcome.as_ref().is_err_and(|e| e.unreachable));
        scores.map(|s| (s.placement.clone(), s.outcome.as_ref().map(|i| i.total > 0 && i.equal == i.total).unwrap_or_else(|e| panic!("{s}: {e:?}")))).collect()
    };
    let exact = equal("summed_text");
    assert!(!exact.is_empty() && exact.iter().all(|s| s.1), "{exact:?}");
    let native = |name: &str| equal(name).into_iter().filter(|s| s.0.contains(apis().0)).any(|s| !s.1);
    assert!(native("summed_first"), "the second member left out is found");
    assert!(native("summed_empty"), "ones without members are found");
}

/// The members of a list are a set but to a node stating that it goes by their order: one reading them
/// from the last to the first scores the same; one weighing them by their places is found where it does
/// not state it, against a reference going by their order as against one that does not, and so is a
/// reference, by its known answers.
#[test]
fn members_are_a_set_but_to_a_node_stating_their_order() {
    let _keep = mr_core::Keep::new();
    let lib = library();
    let sampling = mr_core::check::Sampling { seeds: vec![1], frames: 2, ways: 8 };
    let share = |name: &str| {
        let scores = mr_core::check::check(&lib, name, &sampling).into_iter().filter(|s| !s.outcome.as_ref().is_err_and(|e| e.unreachable));
        let made: Vec<(u64, u64)> = scores.map(|s| s.outcome.as_ref().map(|i| (i.equal as u64, i.total as u64)).unwrap_or_else(|e| panic!("{s}: {e:?}"))).collect();
        assert!(!made.is_empty() && made.iter().all(|s| s.1 > 0), "{name}: {made:?}");
        made.iter().all(|s| s.0 == s.1)
    };
    assert_eq!(["total_back", "total_weighed", "summed_text", "summed_unsaid"].map(share), [true, false, true, false]);
    let answers = |c: Component| (c.known)().iter().map(|k| mr_core::known::run(&c, k)).collect::<Result<Vec<_>, _>>();
    assert_eq!([answers(total(3)).is_ok(), answers(total(4)).is_ok(), answers(summed()).is_ok()], [true; 3]);
    let said = answers(as_a_set(summed())).expect_err("it goes by an order it does not state");
    assert!(said.contains("in another order, which it does not state it goes by"), "{said}");
}

/// Structures sampled over a library with lists compile or are refused by reason, members bound
/// among them.
#[test]
fn lists_are_sampled_by_their_members() {
    let lib = library();
    let mut bound = [0; 2];
    for seed in 0..60 {
        let g = mr_core::sample::sample_from(&lib, "merge", seed).expect("listed");
        for e in g.edges.iter().filter(|e| e.to.node == "n0") {
            let (list, k) = mr_core::lists::member(&e.to.port).unwrap_or_else(|| panic!("{}", e.to));
            assert_eq!(list, "in");
            bound[k] += 1;
        }
    }
    assert!(bound.iter().all(|n| *n > 0), "{bound:?}");
}
