//! The split type: a type whose pieces are of another type than itself (a run of numbers that
//! knows where it starts), split for a work group, each member given its own piece, and the
//! bundle the members write joined by the join it carries, the split's; a pipeline's own join in
//! its place, checked to take that piece and give that whole; a whole given where a piece is
//! taken, and the other way about, refused by name. And every type of the library stating a
//! split, found by itself, gives back the values its providers give split and joined, word for
//! word; a split planted wrong is caught.
use std::sync::Arc;

use mr_core::pipeline::{BuildsIn as _, Part as _, Pipeline, Unit, generic};
use mr_core::{
    Access, Across, Cells, Node, Domain, DynInstance, FnDecl, BuiltPipeline, InputRole, Io, Joins,
    Library, Options, Port, CompiledPipeline, Why, Invalid,
};
use mr_core::{Read, Split, Stored, Write, split::joined};

mr_core::roles! { in { run, whole, a, b, numbers, pieces } out { numbers, placed, beside, sums, whole } }

mr_core::parts! {
    Planted {
        Counted = "counted", Placed = "placed", Summed = "summed", Beside = "beside",
        Given = "given", Paired = "paired",
    }
}

/// The type split: numbers.
type Numbers = Arc<Vec<u32>>;

/// Its split type: a run of the numbers, knowing where it starts.
struct Run {
    first: u32,
    numbers: Vec<u32>,
}

/// Numbers divide into runs, joined in order.
struct Runs;

impl Split for Runs {
    const NAME: &'static str = "placed runs";
    type Value = Numbers;
    type Piece = Run;
    const REACH: Across = Across::Never;
    fn count(v: &Numbers) -> usize {
        v.len()
    }
    fn piece(v: &Numbers, cells: &Cells) -> Run {
        Run { first: cells.runs().first().map_or(0, |r| r.start), numbers: cells.of(v, 1).collect::<Vec<_>>().concat() }
    }
    fn join(pieces: Vec<(Cells, Run)>, _: Option<Numbers>) -> Numbers {
        Arc::new(joined(pieces.into_iter().map(|(cells, r)| (cells, r.numbers)).collect(), 1))
    }
}

/// A pipeline's own join: the runs in the other order.
struct Reversed;

impl Joins for Reversed {
    type Piece = Run;
    type Whole = Numbers;
    fn join(pieces: Vec<Run>, _: Option<Numbers>) -> Numbers {
        Arc::new(pieces.into_iter().rev().flat_map(|r| r.numbers).collect())
    }
}

/// A join giving another whole than the bundle's.
struct Elsewhere;

impl Joins for Elsewhere {
    type Piece = Run;
    type Whole = Vec<f32>;
    fn join(_: Vec<Run>, _: Option<Vec<f32>>) -> Vec<f32> {
        vec![]
    }
}

const COUNT: u32 = 10;

fn numbers(name: &'static str) -> Port {
    let up = |v: &mr_core::Value| v.downcast_ref::<Numbers>().expect("numbers").to_vec();
    let down = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| Box::new(Arc::new(w.to_vec()) as Numbers) as mr_core::Value;
    Port::of::<Numbers>(name).stored(Stored::new(1, up, down)).splits::<Runs>()
}

/// Gives the numbers 0..COUNT.
struct Counted;

impl DynInstance for Counted {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write_value(Out::numbers, Box::new(Arc::new((0..COUNT).collect::<Vec<u32>>()) as Numbers));
    }
}

/// Each number of its run plus 1000 times where the run starts.
struct Placed;

impl DynInstance for Placed {
    fn call(&mut self, _: usize, io: &mut Io) {
        let run = io.read_value(In::run).expect("a run").downcast_ref::<Run>().expect("a run, not the numbers");
        let numbers = run.numbers.iter().map(|n| n + 1000 * run.first).collect();
        io.write_value(Out::placed, Box::new(Run { first: run.first, numbers }));
    }
}

/// Each number of its run plus the number at its place in the whole beside it.
struct Beside;

impl DynInstance for Beside {
    fn call(&mut self, _: usize, io: &mut Io) {
        let whole = io.read_value(In::whole).expect("the whole").downcast_ref::<Numbers>().expect("the numbers").clone();
        let run = io.read_value(In::run).expect("a run").downcast_ref::<Run>().expect("a run, not the numbers");
        let at = |k: usize| whole[run.first as usize + k];
        let numbers = run.numbers.iter().enumerate().map(|(k, n)| n + at(k)).collect();
        io.write_value(Out::beside, Box::new(Run { first: run.first, numbers }));
    }
}

/// Each number, plus 1000 times where its run starts.
fn placed(numbers: &[u32], members: usize) -> Vec<u32> {
    let at = |k: usize| (numbers.len() * k / members) as u32;
    (0..members).flat_map(|k| numbers[at(k) as usize..at(k + 1) as usize].iter().map(move |n| n + 1000 * at(k))).collect()
}

fn library() -> Library {
    let mut lib = mr_parts::library();
    let f = |domain, reads| FnDecl { reads, writes: vec![Write::Output { port: 0, how: mr_core::Out::One }], apis: vec!["scalar"], ..FnDecl::new("f", domain) };
    let counted = Node {
        outputs: vec![numbers("numbers")],
        functions: vec![f(Domain::Once, vec![])],
        doc: "The numbers to COUNT.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Counted)))
    };
    let placed = Node {
        inputs: vec![Port::of::<Run>("run")],
        outputs: vec![Port::of::<Run>("placed")],
        functions: vec![f(In::run.items(), vec![In::run.read(Access::AtOwn)])],
        doc: "A run placed by where it starts.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Placed)))
    };
    let summed = Node { inputs: vec![numbers("numbers")], ..counted.clone() };
    let reads = vec![Read::Input { input: 0, how: Access::AtOwn }, In::whole.read(Access::AtAny)];
    let beside = Node {
        inputs: vec![Port::of::<Run>("run"), numbers("whole")],
        outputs: vec![Port::of::<Run>("beside")],
        functions: vec![f(In::run.items(), reads)],
        doc: "A run beside the whole.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Beside)))
    };
    lib.nodes_mut().extend([
        (Planted::Counted.name(), mr_core::node_maker(move || counted.clone())),
        (Planted::Placed.name(), mr_core::node_maker(move || placed.clone())),
        (Planted::Summed.name(), mr_core::node_maker(move || summed.clone())),
        (Planted::Beside.name(), mr_core::node_maker(move || beside.clone())),
    ]);
    lib
}

/// A work group of `n` units of one core each.
fn all(s: &Pipeline, n: usize) -> Unit<'_> {
    let units: Vec<_> = (0..n).map(|k| s.unit(&["cpu"]).cores(1).named(&format!("u{k}"))).collect();
    s.work_group(&units).named("all")
}

/// A node of the pipeline's own: its name, and what makes it.
type Own = (&'static str, fn() -> Node);

/// The numbers split over `members`, placed by each member, joined by the generic join, or by
/// `own`, the pipeline's own `Joins` named so.
fn compiled(members: usize, own: Option<Own>) -> (BuiltPipeline, Library) {
    let s = Pipeline::default();
    let cut = s.add(generic::Split).named("cut");
    cut.whole(s.add(Planted::Counted).named("source").out(Out::numbers));
    let placed = s.add(Planted::Placed).named("placed").within(all(&s, members));
    placed.read(In::run, cut.pieces);
    let joined = match own {
        Some((name, make)) => s.own_instance(name, make),
        None => s.add(generic::Join).instance(),
    };
    joined.named("joined").read(In::pieces, placed.out(Out::placed));
    s.output(joined.out(Out::whole)).named("o");
    let made = s.assembled(library()).unwrap_or_else(|e| panic!("{e}"));
    (made.pipeline, made.library)
}

fn run((g, lib): &(BuiltPipeline, Library)) -> Vec<u32> {
    let mut p = CompiledPipeline::compile_with(g, lib, Options::default()).unwrap_or_else(|e| panic!("{e:?}\n{g}"));
    p.next_stored().unwrap_or_else(|f| panic!("{f}")).remove(0).1.to_vec()
}

fn refused((g, lib): &(BuiltPipeline, Library)) -> Vec<Invalid> {
    CompiledPipeline::refused(g, lib, Options::default())
}

/// That `e` has a refusal of kind `why` at `at`, naming each of `named`.
fn assert_among(e: &[Invalid], why: Why, at: &str, named: &[&str]) {
    let one = |e: &Invalid| *e == (why, at) && named.iter().all(|n| e.reason.contains(n));
    assert!(e.iter().any(one), "{why:?} at {at}, {named:?}: {e:?}");
}

/// That `e` is one refusal, of kind `why` at `at`, naming each of `named`.
fn assert_one(e: &[Invalid], why: Why, at: &str, named: &[&str]) {
    assert!(*e == [(why, at)] && named.iter().all(|n| e[0].reason.contains(n)), "{why:?} at {at}, {named:?}: {e:?}");
}

#[test]
fn each_member_is_given_its_own_piece_and_the_bundle_joins_by_the_split() {
    let numbers: Vec<u32> = (0..COUNT).collect();
    for members in [1, 2, 3, 12] {
        assert_eq!(run(&compiled(members, None)), placed(&numbers, members), "{members} members");
    }
}

#[test]
fn a_pipeline_joins_by_its_own_join_checked_to_take_the_piece_and_give_the_whole() {
    let numbers: Vec<u32> = (0..COUNT).collect();
    let reversed = compiled(3, Some(("reversed", mr_core::joining::<Reversed>)));
    let runs = placed(&numbers, 3);
    let want: Vec<u32> = [&runs[6..], &runs[3..6], &runs[..3]].concat();
    assert_eq!(run(&reversed), want);
    let elsewhere = refused(&compiled(3, Some(("elsewhere", mr_core::joining::<Elsewhere>))));
    assert_one(&elsewhere, Why::TypeMismatch, "joined", &["`alloc::vec::Vec<f32>`"]);
}

#[test]
fn a_whole_given_for_a_piece_and_a_piece_for_a_whole_are_refused_by_name() {
    let whole = {
        let s = Pipeline::default();
        let placed = s.add(Planted::Placed).named("placed").within(all(&s, 2));
        placed.read(In::run, s.add(Planted::Counted).named("source").out(Out::numbers));
        let joined = s.add(generic::Join).named("joined");
        joined.pieces(placed.out(Out::placed));
        s.output(joined.whole).named("o");
        let lib = library();
        (s.built_in(&lib).unwrap(), lib)
    };
    assert_among(&refused(&whole), Why::TypeMismatch, "source.numbers -> placed.run", &["put a `split` between"]);
    let piece = {
        let s = Pipeline::default();
        let cut = s.add(generic::Split).named("cut");
        cut.whole(s.add(Planted::Counted).named("source").out(Out::numbers));
        let group = all(&s, 2);
        let placed = s.add(Planted::Placed).named("placed").within(group);
        placed.read(In::run, cut.pieces);
        let summed = s.add(Planted::Summed).named("summed").within(group);
        summed.read(In::numbers, placed.out(Out::placed));
        s.output(summed.out(Out::numbers)).named("o");
        let lib = library();
        (s.built_in(&lib).unwrap(), lib)
    };
    assert_among(&refused(&piece), Why::TypeMismatch, "placed.placed -> summed.numbers", &["put a `join` between"]);
}

/// The stored form of the type planted wrong ([`dropping`]).
static FORM: std::sync::OnceLock<Stored> = std::sync::OnceLock::new();

/// The value of `words` but its last element: a split by it loses an element at each piece and
/// at the join.
fn dropping(words: &[u32], reuse: Option<mr_core::Value>, held: mr_core::PartBits) -> mr_core::Value {
    let form = FORM.get().expect("the form planted");
    let end = if words.len() > form.words { words.len() - form.words } else { words.len() };
    (form.download)(&words[..end], reuse, held)
}

#[test]
fn every_type_stating_a_split_gives_its_values_back_word_for_word() {
    let lib = mr_testing::library();
    let all = mr_core::scoring::split_round_trips(&lib);
    let failed: Vec<_> = all.iter().filter(|(_, _, r)| !matches!(r, Ok(n) if *n > 0)).collect();
    assert!(all.len() > 1 && failed.is_empty(), "{} splits; failed: {failed:#?}", all.len());
    // Each of the algorithms of a type stating several.
    assert!(all.iter().any(|(ty, by, _)| all.iter().any(|(other, another, _)| ty == other && by != another)), "{all:?}");
    // Planted: the first type found splits by a stored form losing an element.
    let ports = lib.made().edges.clone();
    // The lists are among them.
    let split = |list: &str| ports.iter().any(|p| p.category_name() == list && !p.splittings.is_empty());
    let unsplit: Vec<_> = ["faces", "triangles", "tiles", "instances"].into_iter().filter(|list| !split(list)).collect();
    assert!(unsplit.is_empty(), "{unsplit:?} state no split");
    let first = ports.iter().find(|p| p.ty_name == all[0].0).expect("the type found");
    FORM.set(first.stored_form().expect("a stored form")).ok();
    let mut planted = lib.clone();
    let fault = |p: &mut Port| {
        let wrong = Port { stored: Some(Stored { download: dropping, ..*FORM.get().unwrap() }), splittings: vec![], ..p.clone() };
        p.splittings = wrong.splits_as_stored(Across::Anywhere).splittings;
    };
    planted.edges_mut().iter_mut().flat_map(|e| &mut e.1).filter(|p| p.ty == first.ty).for_each(fault);
    for (_, make) in planted.nodes_mut().iter_mut() {
        let mut c = make();
        c.inputs.iter_mut().chain(c.outputs.iter_mut()).filter(|p| p.ty == first.ty).for_each(fault);
        *make = mr_core::node_maker(move || c.clone());
    }
    let caught = mr_core::scoring::split_round_trips(&planted);
    let wrong: Vec<_> = caught.iter().filter(|(_, _, r)| r.is_err()).collect();
    assert!(wrong.len() == 1 && wrong[0].0 == all[0].0, "{wrong:?}");
    assert!(wrong[0].2.as_ref().unwrap_err().contains("a piece holds one value per cell of its share"), "{wrong:?}");
}

/// The numbers split over the `members` first of units `u0`.., placed by a node on that work
/// group, and placed again by one on the work group of the `other` first, given what the first
/// wrote (the same group where `other` is none), joined.
fn twice(members: usize, other: Option<usize>) -> (BuiltPipeline, Library) {
    let s = Pipeline::default();
    let units: Vec<_> = (0..members.max(other.unwrap_or(0))).map(|k| s.unit(&["cpu"]).cores(1).named(&format!("u{k}"))).collect();
    let first = s.work_group(&units[..members]).named("all");
    let second = other.map_or(first, |m| s.work_group(&units[..m]).named("other"));
    let cut = s.add(generic::Split).named("cut");
    cut.whole(s.add(Planted::Counted).named("source").out(Out::numbers));
    let placed = s.add(Planted::Placed).named("placed").within(first);
    placed.read(In::run, cut.pieces);
    let again = s.add(Planted::Placed).named("again").within(second);
    again.read(In::run, placed.out(Out::placed));
    let joined = s.add(generic::Join).named("joined");
    joined.pieces(again.out(Out::placed));
    s.output(joined.whole).named("o");
    let lib = library();
    (s.built_in(&lib).unwrap_or_else(|e| panic!("{e}")), lib)
}

/// A node on a work group given the pieces another node of the same members wrote takes piece k
/// on member k: no join between and no split asked of the runs, which state none. On a work
/// group of other members the pieces would be joined and divided anew: refused, saying which type
/// lacks what.
#[test]
fn a_member_is_given_the_piece_its_own_member_wrote_of_a_type_stating_no_split() {
    let numbers: Vec<u32> = (0..COUNT).collect();
    for members in [1, 2, 3] {
        let want: Vec<u32> = placed(&numbers, members).iter().zip(&numbers).map(|(p, n)| 2 * p - n).collect();
        assert_eq!(run(&twice(members, None)), want, "{members} members");
        assert_eq!(run(&twice(members, Some(members))), want, "{members} members, another group of them");
    }
    // The pieces the first wrote joined too, by a join said before the second: the second is
    // given them all the same, the join taking them after.
    let s = Pipeline::default();
    let group = all(&s, 3);
    let cut = s.add(generic::Split).named("cut");
    cut.whole(s.add(Planted::Counted).named("source").out(Out::numbers));
    let first = s.add(Planted::Placed).named("placed").within(group);
    first.read(In::run, cut.pieces);
    let early = s.add(generic::Join).named("early");
    early.pieces(first.out(Out::placed));
    s.output(early.whole).named("first");
    let again = s.add(Planted::Placed).named("again").within(group);
    again.read(In::run, first.out(Out::placed));
    let joined = s.add(generic::Join).named("joined");
    joined.pieces(again.out(Out::placed));
    s.output(joined.whole).named("o");
    let lib = library();
    let g = s.built_in(&lib).unwrap_or_else(|e| panic!("{e}"));
    let mut p = CompiledPipeline::compile_with(&g, &lib, Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let out = p.next_stored().unwrap_or_else(|f| panic!("{f}"));
    let of = |name: &str| out.iter().find(|o| o.0 == name).map(|o| o.1.to_vec());
    let once = placed(&numbers, 3);
    assert_eq!(of("first"), Some(once.clone()));
    assert_eq!(of("o"), Some(once.iter().zip(&numbers).map(|(p, n)| 2 * p - n).collect()));
    let e = refused(&twice(2, Some(3)));
    assert!(e.iter().any(|e| e.why == Why::TypeMismatch && e.reason.contains("`all`") && e.reason.contains("`other`")), "{e:?}");
}

/// A member reading both the piece its own member wrote and those pieces joined whole: the join
/// takes the pieces once every member read its own, so the member cannot be given what comes of
/// it; refused, naming both reads. `apart`: the member reads the pieces a second node of the
/// group made of them, which the join does not take: ordered, and run.
fn beside(members: usize, apart: bool) -> (BuiltPipeline, Library) {
    let s = Pipeline::default();
    let group = all(&s, members);
    let cut = s.add(generic::Split).named("cut");
    cut.whole(s.add(Planted::Counted).named("source").out(Out::numbers));
    let first = s.add(Planted::Placed).named("placed").within(group);
    first.read(In::run, cut.pieces);
    let early = s.add(generic::Join).named("early");
    early.pieces(first.out(Out::placed));
    let mut pieces = first.out(Out::placed);
    if apart {
        let again = s.add(Planted::Placed).named("again").within(group);
        again.read(In::run, first.out(Out::placed));
        pieces = again.out(Out::placed);
    }
    let next = s.add(Planted::Beside).named("beside").within(group);
    next.read(In::run, pieces);
    next.read(In::whole, early.whole);
    let joined = s.add(generic::Join).named("joined");
    joined.pieces(next.out(Out::beside));
    s.output(joined.whole).named("o");
    let lib = library();
    (s.built_in(&lib).unwrap_or_else(|e| panic!("{e}")), lib)
}

#[test]
fn a_member_reading_its_own_piece_and_their_join_is_refused_naming_both_reads() {
    let numbers: Vec<u32> = (0..COUNT).collect();
    for members in [1, 2, 3] {
        assert_one(&refused(&beside(members, false)), Why::Conflict, "beside", &["`run`", "`placed`", "`whole`", "`early`"]);
        let once = placed(&numbers, members);
        let apart: Vec<u32> = once.iter().zip(&numbers).map(|(p, n)| 3 * p - n).collect();
        assert_eq!(run(&beside(members, true)), apart, "{members} members, apart");
    }
}

/// Numbers divide so that member k holds every n-th from the k-th on, a piece numbers itself.
struct Dealt;

impl Split for Dealt {
    const NAME: &'static str = "dealt";
    type Value = Numbers;
    type Piece = Numbers;
    const REACH: Across = Across::Never;
    fn count(v: &Numbers) -> usize {
        v.len()
    }
    fn shares([w, h]: [u32; 2], members: usize) -> Vec<Cells> {
        (0..members).map(|k| Cells::new((k as u32..w * h).step_by(members).map(|i| i..i + 1))).collect()
    }
    fn piece(v: &Numbers, cells: &Cells) -> Numbers {
        Arc::new(cells.of(v, 1).collect::<Vec<_>>().concat())
    }
    fn join(pieces: Vec<(Cells, Numbers)>, _: Option<Numbers>) -> Numbers {
        Arc::new(joined(pieces.into_iter().map(|(cells, p)| (cells, p.to_vec())).collect(), 1))
    }
}

/// Each pair of numbers of its two inputs summed.
struct Paired;

impl DynInstance for Paired {
    fn call(&mut self, _: usize, io: &mut Io) {
        let of = |input| io.read_value(input).expect("numbers").downcast_ref::<Numbers>().expect("the numbers").clone();
        let sums: Vec<u32> = of(In::a).iter().zip(of(In::b).iter()).map(|(a, b)| a + b).collect();
        io.write_value(Out::sums, Box::new(Arc::new(sums) as Numbers));
    }
}

/// The numbers, stating two ways to divide, split twice, by `first` and by `second` (none: the
/// type's default), summed pair by pair by a node on a work group of two; `source`: the way the
/// source is said to divide by, which divides nothing.
fn paired(first: Option<&str>, second: Option<&str>, source: Option<&str>) -> (BuiltPipeline, Library) {
    let port = |name| {
        let up = |v: &mr_core::Value| v.downcast_ref::<Numbers>().expect("numbers").to_vec();
        let down = |w: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits| Box::new(Arc::new(w.to_vec()) as Numbers) as mr_core::Value;
        Port::of::<Numbers>(name).stored(Stored::new(1, up, down)).splits_as_stored(Across::Never).splits::<Dealt>()
    };
    let writes = vec![Write::Output { port: 0, how: mr_core::Out::One }];
    let given = Node {
        outputs: vec![port("numbers")],
        functions: vec![FnDecl { writes: writes.clone(), apis: vec!["scalar"], ..FnDecl::new("f", Domain::Once) }],
        doc: "The numbers to COUNT.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Counted)))
    };
    let reads = vec![In::a.read(Access::AtOwn), In::b.read(Access::AtOwn)];
    let paired = Node {
        inputs: vec![port("a"), port("b")],
        outputs: vec![port("sums")],
        functions: vec![FnDecl { reads, writes, apis: vec!["scalar"], ..FnDecl::new("f", In::a.items()) }],
        doc: "Numbers summed pair by pair.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Paired)))
    };
    let mut lib = mr_parts::library();
    lib.nodes_mut().extend([
        (Planted::Given.name(), mr_core::node_maker(move || given.clone())),
        (Planted::Paired.name(), mr_core::node_maker(move || paired.clone())),
    ]);
    let s = Pipeline::default();
    let by = |instance: mr_core::pipeline::NodeInstance<'_>, by: Option<&str>| { by.map(|b| instance.by(b)); };
    let given = s.add(Planted::Given).named("source");
    by(given, source);
    let sum = s.add(Planted::Paired).named("sum").within(all(&s, 2));
    for (name, port, way) in [("one", In::a, first), ("two", In::b, second)] {
        let cut = s.add(generic::Split).named(name);
        by(cut.instance(), way);
        cut.whole(given.out(Out::numbers));
        sum.read(port, cut.pieces);
    }
    let joined = s.add(generic::Join).named("joined");
    joined.pieces(sum.out(Out::sums));
    s.output(joined.whole).named("o");
    (s.built_in(&lib).unwrap_or_else(|e| panic!("{e}")), lib)
}

/// A split names one of the algorithms its type states, or none for the first; whichever, the
/// values are the same.
#[test]
fn a_split_divides_by_any_algorithm_of_its_type() {
    let twice: Vec<u32> = (0..COUNT).map(|n| 2 * n).collect();
    for (first, second) in [(None, None), (Some("runs"), Some("runs")), (Some("dealt"), Some("dealt")), (None, Some("runs"))] {
        assert_eq!(run(&paired(first, second, None)), twice, "by {first:?} and {second:?}");
    }
}

#[test]
fn a_split_by_an_algorithm_its_type_does_not_state_is_refused_listing_those_it_does() {
    assert_one(&refused(&paired(Some("diagonal"), None, None)), Why::Unknown, "one", &["`diagonal`", "`runs`, `dealt`"]);
}

#[test]
fn an_algorithm_named_by_a_node_that_splits_nothing_is_refused() {
    assert_one(&refused(&paired(None, None, Some("dealt"))), Why::Conflict, "source", &["`dealt`"]);
}

#[test]
fn a_node_reading_the_pieces_of_two_algorithms_is_refused_naming_both() {
    assert_one(&refused(&paired(None, Some("dealt"), None)), Why::Unfit, "sum", &["`one`, by `runs`", "`two`, by `dealt`"]);
}
