//! The planted node over the items of a list ([`sorted`]), run in pipelines: every sink an output
//! may be put into. Linked against the library as other crates link it (`tests/linked.rs`): it
//! reaches mr-testing, which the unit tests may not (`tests/one_library.rs`).
use mr_core::pipeline::Part as _;
use mr_core::{Access, CompiledPipeline, Domain, FnDecl, Node, Options, OutputRole as _, Read, Role as _};
use mr_testing::edges::field::planted as sorted;
use mr_testing::planted::{self, once};
use mr_testing::built;

mr_core::roles! { in { } out { set } }

impl mr_core::GivesEdge<{ Out::set as usize }> for Out {
    type Edge = mr_parts::list::Value<planted::Count>;
}

mr_core::parts! {
    Sorting { Fed = "fed", Table = "table", Sorted = "sorted" }
}

/// The worth of each item of the planted set: among those of one cell of `near`, some equally near,
/// one far one before a nearer; one cell of it left empty.
const SET: [u32; 9] = [13, 5, 4, 12, 6, 21, 7, 3, 10];

/// Gives [`SET`].
struct Fed;

#[mr_macros::functions]
impl Fed {
    #[function(gives = Out::set)]
    fn set(&mut self) -> mr_parts::list::Value<planted::Count> {
        SET.map(planted::Count).to_vec().into()
    }
}

/// A node over the items of a list, a value returned and a sink of each kind, run alone and built
/// together with the table it asks: every output what its sink's name says of the items one by one.
#[test]
fn a_function_over_items_puts_into_its_sinks_alone_and_built_together() {
    let _keep = mr_core::Keep::new();
    let mut lib = mr_parts::library();
    let table = || {
        let f = FnDecl { writes: vec![once::Out::table.write(mr_core::Out::Callable)], apis: vec!["scalar"], ..FnDecl::new("table", Domain::Open) };
        Node {
            outputs: vec![once::port(once::Out::table, "scalar")],
            functions: vec![f],
            code: vec![("scalar", once::GIVE)],
            doc: "A planted table.",
            ..Node::new(mr_core::instance_maker(|_| Box::new(once::Giver)))
        }
    };
    let fed = || {
        let node = Node { outputs: vec![sorted::list(Out::set)], doc: "A planted set.", ..Node::new(mr_core::instance_maker(|_| Box::new(Fed))) };
        node.formed(Fed::forms(), "scalar", None)
    };
    lib.nodes_mut().extend([
        (Sorting::Fed.name(), mr_core::node_maker(fed)),
        (Sorting::Table.name(), mr_core::node_maker(table)),
        (Sorting::Sorted.name(), mr_core::node_maker(sorted::node)),
    ]);
    let node = lib.node(Sorting::Sorted.name()).expect("listed");
    let own = |r: &Read| matches!(*r, Read::Input { input, how: Access::AtOwn } if node.inputs[input].name == sorted::In::set.name());
    assert_eq!(node.functions[0].reads.iter().filter(|r| own(r)).count(), 1);
    let pipeline = built(|s| {
        let set = s.add(Sorting::Fed).named("set");
        let table = s.add(Sorting::Table).named("table");
        let sorted = s.add(Sorting::Sorted).named("sorted");
        sorted.read(sorted::In::set, set.out(Out::set));
        sorted.read(sorted::In::table, table.out(once::Out::table));
        for out in [sorted::Out::left, sorted::Out::near, sorted::Out::once, sorted::Out::sum, sorted::Out::odd] {
            s.output(sorted.out(out)).named(out.name());
        }
    });
    let mut near = [None::<(u32, u32)>; 8];
    let (mut once, mut sum, mut odd) = (vec![0; 9], vec![0; 3], vec![]);
    for (i, v) in (0..).zip(SET) {
        let cell = &mut near[(v / 4 % 2 * 4 + v % 4) as usize];
        if cell.is_none_or(|(d, _)| v / 8 < d) {
            *cell = Some((v / 8, i + 1));
        }
        once[i as usize] = 7 * v + 3;
        sum[v as usize % 3] += v;
        odd.extend((v % 2 == 1).then_some([v, i]).into_iter().flatten());
    }
    let near = near.map(|cell| cell.map_or(0, |(_, item)| item)).to_vec();
    let want = [("left", (1..=9).rev().collect()), ("near", near), ("once", once), ("sum", sum), ("odd", odd)];
    for fuse in [false, true] {
        let mut p = CompiledPipeline::compile_with(&pipeline, &lib, Options { fuse, ..Options::default() }).unwrap_or_else(|e| panic!("{e:?}"));
        let built = p.builds().iter().filter(|b| b.how.is_ok()).count();
        assert_eq!(built, fuse as usize, "built together where the table is compiled in");
        let got = mr_testing::stored_words(&mut p);
        for (name, want) in &want {
            assert_eq!(got[*name], *want, "`{name}`, built together: {fuse}");
        }
    }
}
