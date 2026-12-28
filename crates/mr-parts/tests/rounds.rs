//! Rounds of iterated edges, with planted nodes (scalar objects and wgsl code), on the CPU
//! and, where a GPU opens, in wgsl, equal.
//!
//! Each kind of write read after the rounds joins as stated: emitted items one after the
//! other, a unique scatter each index from the round that wrote it, one value at its own index
//! and state the last round's (`tree`: items are ids of a binary tree, each emitting its two
//! children while they fit the grid). A nearest-wins scatter read after the rounds keeps the
//! nearest over all rounds, through the keys its writer hands (`spot`, planted with scalar
//! code: unfused, built by the scalar API, and in wgsl, each equal to a loop by hand); a node
//! that does not hand them when asked fails the run saying so. Its writer split, across the
//! CPU and the GPU or over a work group, in every round or outside any, the grid is the same.
//!
//! A scatter combined as its element's type states (`sum`: planted types summing as `u32` and
//! as `f32`), alone and read after the rounds, unfused and built by the scalar API, equals a
//! plain loop; a type stating a combine the scalar API's extension lacks is refused, naming the
//! type and the API. In wgsl, the rounds joined on the device, it equals the CPU's within the
//! rounding of sums in any order; an ordered combine is refused there by name. Split across
//! the CPU and the GPU, each share scattering into the whole grid, the shares' grids join by the
//! same combine into the grid of one unit. Elements of several words whose combine is word by
//! word (`mix`: colours and pairs of whole numbers) sum in wgsl as on the CPU, one not stated
//! so is refused.
//!
//! Cycles sharing functions run as one block until none of their iterated edges carries
//! items (`step`: an item v emits v / 2 and v / 3, so every cycle shrinks to nothing): two
//! iterated edges closing the same function, one cycle inside another, two cycles partly
//! overlapping; each equal to a hand-rolled loop of the rule. An iterated edge carrying one
//! value per item is a type mismatch.
//!
//! Open functions read after the rounds run over their node's state as the last round left it
//! (`tally`: counts its calls over the rounds; its open count equals its stored total).
use mr_testing::unopened;
use std::collections::HashMap;

use mr_core::{
    Role as _, Access, Combine, Node, Domain, DynInstance, EdgeOf, Extent, FnDecl, GridSize, BuiltPipeline,
    InputRole, Io, MetaField, NodeType, Options, OutputOf, Port, CompiledPipeline, Read, Write, Why,
    Invalid,
};
use mr_testing::planted;
use mr_core::pipeline::{Gate, NodeInstance, Part as _, Pipeline};
use mr_testing::built;

mr_core::roles! {
    in { r#in, first, more, more_first, f, grid, m, size, v }
    out {
        out, root, size, more, total, next, seen, mark, last, near, a, b, count, v, pair, tint,
        weight,
    }
}

mr_core::parts! {
    Planted {
        SumRows = "sum_rows", Seed = "seed", Tree = "tree", Lift = "lift", Spot = "spot",
        Pass = "pass", Ramp = "ramp", PassCounts = "pass_counts", Square = "square",
        RampRows = "ramp_rows", SpotRows = "spot_rows", SpotRowsTied = "spot_rows_tied",
        Step = "step", Tally = "tally",
        Ask = "ask", Filter = "filter", StepBareSeen = "step_bare_seen", StepBareA = "step_bare_a",
        StepOnce = "step_once", Sum = "sum", Lumped = "lumped", Mix = "mix",
        OrderedSum = "ordered_sum", Stray = "stray", TreeNear = "tree_near",
    }
}

/// The grid `tree` scatters into: one row of `N`.
const N: u32 = 64;
/// The items `seed` gives.
const SEEDS: [u32; 3] = [40, 27, 13];

fn apis() -> (&'static str, &'static str) {
    mr_testing::planted::apis(&mr_parts::library())
}

/// A list of words: one `u32` per element.
fn list(name: &'static str) -> Port {
    planted::list(name, apis())
}

/// A list the rounds feed, which starts as the input `start`.
fn fed(name: &'static str, start: impl InputRole) -> Port {
    list(name).starts_as(start)
}

fn node(inputs: Vec<Port>, outputs: Vec<Port>, functions: Vec<FnDecl>, new: fn(&mr_core::Knobs) -> Box<dyn DynInstance>, wgsl: &'static str) -> Node {
    planted::node(inputs, outputs, functions, new, "", wgsl, apis())
}

fn decl(name: &'static str, domain: Domain, reads: Vec<Read>, writes: Vec<Write>) -> FnDecl {
    FnDecl { reads, writes, apis: vec![apis().0, apis().1], ..FnDecl::new(name, domain) }
}

const fn at(input: usize, how: Access) -> Read {
    Read::Input { input, how }
}

const fn out(port: usize, how: mr_core::Out) -> Write {
    Write::Output { port, how }
}

const fn flat(input: usize) -> GridSize {
    Extent { input, shape: &planted::FLAT }
}

/// The seed items, the tree's root, the grid's size and the seed items again.
struct Seed;

impl DynInstance for Seed {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, SEEDS.to_vec());
        io.write(Out::root, vec![2u32]);
        io.write(Out::size, vec![N, 1]);
        io.write(Out::more, SEEDS.to_vec());
    }
}

fn seed() -> Node {
    let mut f = decl("seed", Domain::Once, vec![], vec![out(0, mr_core::Out::One), out(1, mr_core::Out::One), out(2, mr_core::Out::One), out(3, mr_core::Out::One)]);
    f.apis = vec![apis().0];
    node(vec![], vec![list("out"), list("root"), list("size"), list("more")], vec![f], |_| Box::new(Seed), "")
}

/// Items over `in` (tree ids): `next` its children 2v, 2v + 1 while 2v + 1 < the grid's
/// width, `seen` v, `mark[v]` = 7v + 1 (unique), `last` 2v + 1 per item, and calls counted in
/// the state; once: `total` the count.
struct Tree {
    calls: u32,
    nearest: bool,
}

/// What `tree` writes for item `v` in a grid `n` wide: children, mark, last.
fn tree_of(v: u32, n: u32) -> (Vec<u32>, u32, u32) {
    let kids = if 2 * v + 1 < n { vec![2 * v, 2 * v + 1] } else { vec![] };
    (kids, 7 * v + 1, 2 * v + 1)
}

impl DynInstance for Tree {
    fn call(&mut self, function: usize, io: &mut Io) {
        if function == 1 {
            io.write(Out::total, vec![self.calls]);
            return;
        }
        let items: &Vec<u32> = io.read(In::r#in);
        let n = io.extent[0];
        let (mut next, mut seen, mut mark, mut last) = (vec![], vec![], vec![0; n as usize], vec![]);
        let mut near = vec![0; n as usize];
        for &v in items {
            let (kids, m, l) = tree_of(v, n);
            next.extend(kids);
            seen.push(v);
            mark[v as usize] = m;
            last.push(l);
            near[(v % 8) as usize] = v;
            self.calls += 1;
        }
        io.write(Out::next, next);
        io.write(Out::seen, seen);
        io.write(Out::mark, mark);
        io.write(Out::last, last);
        if self.nearest {
            io.write(Out::near, near);
        }
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.calls]]
    }
}

const TREE: &str = "
@group(0) @binding($bind.0) var<storage, read_write> $self.state: array<atomic<u32>>;
fn $self.grow(in: u32) -> u32 {
    let v = in;
    if (2u * v + 1u < $call.extent.x) {
        $emit.next(2u * v);
        $emit.next(2u * v + 1u);
    }
    $emit.seen(v);
    $scatter.mark(v, 0.0, 7u * v + 1u);
    atomicAdd(&$self.state[0], 1u);
    return 2u * v + 1u;
}
fn $self.total() -> u32 {
    return atomicLoad(&$self.state[0]);
}
";

fn tree_decls(nearest: bool) -> (Vec<Port>, Vec<FnDecl>) {
    let mut writes = vec![
        out(3, mr_core::Out::One),
        out(0, mr_core::Out::Emit),
        out(1, mr_core::Out::Emit),
        out(2, mr_core::Out::Scatter(Combine::Unique)),
        Write::State,
    ];
    let mut outputs = vec![list("next").work(), list("seen"), planted::divided::<planted::EveryNth>(list("mark")).sized(flat(1)), list("last"), list("total")];
    if nearest {
        writes.push(out(5, mr_core::Out::Scatter(Combine::Nearest)));
        outputs.push(list("near").sized(flat(1)));
    }
    let grow = decl("grow", Domain::Items { input: 0 }, vec![at(0, Access::AtOwn), Read::State], writes);
    let total = decl("total", Domain::Once, vec![Read::State], vec![out(4, mr_core::Out::One)]);
    (outputs, vec![grow, total])
}

fn tree() -> Node {
    let (outputs, functions) = tree_decls(false);
    node(vec![fed("in", In::first), list("size"), list("first").optional()], outputs, functions, |_| Box::new(Tree { calls: 0, nearest: false }), TREE)
}

/// `tree` with a nearest-wins scatter `near` (v at v % 8, distance v), on the CPU only.
fn tree_near() -> Node {
    let (outputs, mut functions) = tree_decls(true);
    for f in &mut functions {
        f.apis = vec![apis().0];
    }
    node(vec![fed("in", In::first), list("size"), list("first").optional()], outputs, functions, |_| Box::new(Tree { calls: 0, nearest: true }), "")
}

/// Items over `in`, `more` (optional) read at any index (its count m): `a` v / 2 for v >= 2,
/// `b` v / 3 for v >= 3, `seen` 100v + m, `last` v + m per item. It is made with its items' role.
struct Step(In);

/// What `step` writes for item `v` beside `m` more: a, b, seen, last.
fn step_of(v: u32, m: u32) -> (Option<u32>, Option<u32>, u32, u32) {
    ((v >= 2).then_some(v / 2), (v >= 3).then_some(v / 3), 100 * v + m, v + m)
}

impl DynInstance for Step {
    fn call(&mut self, _: usize, io: &mut Io) {
        let items: &Vec<u32> = io.read(self.0);
        let m = io.read_if::<Vec<u32>>(In::more).map_or(0, |b| b.len() as u32);
        let (mut a, mut b, mut seen, mut last) = (vec![], vec![], vec![], vec![]);
        for &v in items {
            let (x, y, s, l) = step_of(v, m);
            a.extend(x);
            b.extend(y);
            seen.push(s);
            last.push(l);
        }
        io.write(Out::a, a);
        io.write(Out::b, b);
        io.write(Out::seen, seen);
        io.write(Out::last, last);
    }
}

const STEP: &str = "
fn $self.step(ITEMS: u32) -> u32 {
    let v = ITEMS;
    let m = $count.more;
    if (v >= 2u) { $emit.a(v / 2u); }
    if (v >= 3u) { $emit.b(v / 3u); }
    $emit.seen(100u * v + m);
    return v + m;
}
";

/// The text of `step`, over the items of `items`.
fn step_text(items: In) -> &'static str {
    String::leak(STEP.replace("ITEMS", items.name()))
}

/// The one function of `step`, over the items of `items`.
fn stepping(items: In) -> FnDecl {
    decl(
        "step",
        items.items(),
        vec![items.read(Access::AtOwn), In::more.read(Access::AtAny)],
        vec![out(3, mr_core::Out::One), out(0, mr_core::Out::Emit), out(1, mr_core::Out::Emit), out(2, mr_core::Out::Emit)],
    )
}

fn step() -> Node {
    node(
        vec![fed("in", In::first), fed("more", In::more_first).optional(), list("first").optional(), list("more_first").optional()],
        vec![list("a").work(), list("b").work(), list("seen"), list("last")],
        vec![stepping(In::r#in)],
        |_| Box::new(Step(In::r#in)),
        step_text(In::r#in),
    )
}

/// The node type of `step` and `step_once`, for the test swapping them: `in` and what starts it
/// are in some of its nodes.
struct Steps;

fn steps() -> NodeType {
    let words = EdgeOf::of::<Vec<u32>>();
    NodeType {
        doc: "Steps items.",
        is: Some(std::any::TypeId::of::<Steps>()),
        input_roles: ["in", "more", "first", "more_first"].map(|name| mr_core::InputOf::new(name, words)).into(),
        outputs: ["a", "b", "seen", "last"].map(|name| OutputOf::new(name, words)).into(),
        fields: &[MetaField::IS_COMPARED],
        ..Default::default()
    }
}

/// `step` of one round: it runs over `first` and has no input fed back.
fn step_once() -> Node {
    let code = vec![(apis().1, step_text(In::first))];
    Node { code, inputs: vec![list("first"), list("more").optional()], functions: vec![stepping(In::first)], new: mr_core::instance_maker(|_| Box::new(Step(In::first))), ..step() }
}

/// `step` with one emitted output of no stored form (the same type, so it binds alike):
/// its `a` (`BARE` 0) or its `seen` (2). Scalar only: a value with no stored form is native.
fn step_bare<const BARE: usize>() -> Node {
    let mut c = step();
    c.outputs[BARE] = Port::of::<Vec<u32>>(c.outputs[BARE].name);
    c.functions[0].apis = vec![apis().0];
    c.code = vec![];
    c
}

fn lift() -> Node {
    let f = decl("lift", Domain::Grid(flat(1)), vec![at(0, Access::AtOwn)], vec![out(0, mr_core::Out::One)]);
    let v = planted::divided::<planted::EveryNth>(list("v"));
    let mut c = node(vec![list("m"), list("size")], vec![v], vec![f], |_| Box::new(planted::Lift), LIFT);
    c.code.push((apis().0, planted::LIFT));
    c
}

const LIFT: &str = "
fn $self.lift(px: vec2<u32>, extent: vec2<u32>, m: u32) -> u32 {
    return m;
}
";

fn spot() -> Node {
    spotting(|_| Box::new(planted::Spot(planted::spot_of)), SPOT)
}

/// `spot` putting every value equally near.
fn spot_tied() -> Node {
    spotting(|_| Box::new(planted::Spot(planted::tied_of)), SPOT_TIED)
}

fn spotting(new: fn(&mr_core::Knobs) -> Box<dyn DynInstance>, wgsl: &'static str) -> Node {
    let f = decl(
        "spot",
        Domain::Grid(flat(1)),
        vec![at(0, Access::AtOwn)],
        vec![out(0, mr_core::Out::Scatter(Combine::Nearest))],
    );
    let mut c = node(vec![list("v"), list("size")], vec![list("near").sized(flat(1))], vec![f], new, wgsl);
    c.code.push((apis().0, planted::SPOT));
    c
}

/// As [`planted::spot`].
const SPOT: &str = "
fn $self.spot(px: vec2<u32>, extent: vec2<u32>, v: u32) {
    if (v != 0u) {
        $scatter.near(v % 8u, f32((v * 37u) % 61u) + f32(v) / 1024.0, v);
    }
}
";

/// `spot`'s code, each value where [`planted::tied_of`] says.
const SPOT_TIED: &str = "
fn $self.spot(px: vec2<u32>, extent: vec2<u32>, v: u32) {
    if (v != 0u) {
        $scatter.near(v % 8u, 1.0, v);
    }
}
";

/// Over the planted grid: `v` = (5 i + 2) % 53, its scalar code [`planted::ramp_grid`].
fn ramp() -> Node {
    let f = decl("ramp_grid", Domain::Grid(flat(0)), vec![], vec![out(0, mr_core::Out::One)]);
    let mut c = node(vec![list("size")], vec![planted::divided::<planted::EveryNth>(list("v"))], vec![f], |_| Box::new(planted::RampGrid), RAMP);
    c.code.push((apis().0, planted::RAMP_GRID));
    c
}

const RAMP: &str = "
fn $self.ramp_grid(px: vec2<u32>, extent: vec2<u32>) -> u32 {
    return ((px.y * extent.x + px.x) * 5u + 2u) % 53u;
}
";

/// As [`planted::sum`]: each v summed into `count` and `weight` as their types state.
fn sum() -> Node {
    let stated = |port| out(port, mr_core::Out::Scatter(Combine::Stated));
    let f = decl("sum", Domain::Grid(flat(1)), vec![at(0, Access::AtOwn)], vec![stated(0), stated(1)]);
    let outputs = vec![planted::elements::<planted::Count>("count", apis(), "u32").sized(flat(1)), planted::elements::<planted::Weight>("weight", apis(), "f32").sized(flat(1))];
    let mut c = node(vec![list("v"), list("size")], outputs, vec![f], |_| Box::new(planted::Sum), SUM);
    c.code.push((apis().0, planted::SUM));
    c
}

/// As [`planted::sum`].
const SUM: &str = "
fn $self.sum(px: vec2<u32>, extent: vec2<u32>, v: u32) {
    $scatter.count(v % 8u, 0.0, v);
    $scatter.weight(v % 8u, 0.0, f32(v) / 4.0);
}
";

/// As [`planted::mix`]: as `sum`, and colours and pairs of whole numbers summed too.
fn mix() -> Node {
    let stated = |port| out(port, mr_core::Out::Scatter(Combine::Stated));
    let f = decl("mix", Domain::Grid(flat(1)), vec![at(0, Access::AtOwn)], vec![stated(0), stated(1), stated(2)]);
    let outputs = vec![
        planted::elements::<planted::Count>("count", apis(), "u32").sized(flat(1)),
        planted::elements::<planted::Tint>("tint", apis(), "Vec3").sized(flat(1)),
        planted::elements::<planted::Pair>("pair", apis(), "vec2<u32>").sized(flat(1)),
    ];
    let mut c = node(vec![list("v"), list("size")], outputs, vec![f], |_| Box::new(planted::Mix), MIX);
    c.code.push((apis().0, planted::MIX));
    c
}

/// As [`planted::mix`].
const MIX: &str = "
fn $self.mix(px: vec2<u32>, extent: vec2<u32>, v: u32) {
    let f = f32(v);
    $scatter.count(v % 8u, 0.0, v);
    $scatter.tint(v % 8u, 0.0, Vec3(f * 0.1, f * 0.7, f * 1.3));
    $scatter.pair(v % 8u, 0.0, vec2<u32>(v, v * v));
}
";

/// `mix` whose `pair` is of a type stating its sum as of the whole element.
fn lumped() -> Node {
    let mut c = mix();
    c.outputs[2] = planted::elements::<planted::Lump>("pair", apis(), "vec2<u32>").sized(flat(1));
    c
}

/// The size of the image `square` gives.
const SQUARE: [u32; 2] = [8, 8];

/// Once: `size` [`SQUARE`].
struct Square;

impl DynInstance for Square {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::size, SQUARE.to_vec());
    }
}

fn square() -> Node {
    let mut f = decl("square", Domain::Once, vec![], vec![out(0, mr_core::Out::One)]);
    f.apis = vec![apis().0];
    node(vec![], vec![list("size")], vec![f], |_| Box::new(Square), "")
}

/// `c` over the image its input `input` sizes, row by row, where it was over the flat grid.
fn over_rows(mut c: Node, input: usize) -> Node {
    c.functions[0].domain = Domain::Grid(Extent { input, shape: &planted::ROWS });
    c
}

/// `sum` whose `count` is of a type stating a combine no API's extension holds.
fn stray() -> Node {
    let mut c = sum();
    c.outputs[0] = planted::elements::<planted::Stray>("count", apis(), "u32").sized(flat(1));
    c
}

/// `sum` whose `count` is of a type stating its combine ordered.
fn ordered_sum() -> Node {
    let mut c = sum();
    c.outputs[0] = planted::elements::<planted::Ordered>("count", apis(), "u32").sized(flat(1));
    c
}

/// `pass` reading `sum`'s counts as its grid.
fn pass_counts() -> Node {
    let mut c = pass();
    c.inputs[1] = planted::elements::<planted::Count>("grid", apis(), "u32");
    c
}

/// Items over `in`, `grid` read at any index (only so that it is read first): `out` each item.
struct Pass;

impl DynInstance for Pass {
    fn call(&mut self, _: usize, io: &mut Io) {
        let items: &Vec<u32> = io.read(In::r#in);
        io.write(Out::out, items.clone());
    }
}

const PASS: &str = "
fn $self.pass(in: u32) {
    if ($count.grid == 0xffffffffu) { return; }
    $emit.out(in);
}
";

/// A filter stating its items as work that ends when fed back: it is fed back only in cycles
/// whose work `tree` ends.
fn pass() -> Node {
    let f = decl("pass", In::r#in.items(), vec![at(0, Access::AtOwn), at(1, Access::AtAny)], vec![out(0, mr_core::Out::Emit)]);
    node(vec![list("in"), list("grid")], vec![list("out").work()], vec![f], |_| Box::new(Pass), PASS)
}

/// `pass` stating plainly emitted items: a filter whose output type equals its input's.
fn filter() -> Node {
    let mut c = pass();
    c.outputs[0].work = false;
    c.inputs[0].starts_as = Some("first");
    c.inputs.push(list("first").optional());
    c
}

/// Open functions of `tally`: its count of calls.
type Counted = std::sync::Arc<dyn Fn(u32) -> u32 + Send + Sync>;

/// Items over `in` (tree ids): `next` their children as `tree`'s in a grid `N` wide, calls
/// counted in the state; once: `total` the count; open: `count` the count (plus its argument).
struct Tally(u32);

impl DynInstance for Tally {
    fn call(&mut self, function: usize, io: &mut Io) {
        match function {
            0 => {
                let items: &Vec<u32> = io.read(In::r#in);
                let next: Vec<u32> = items.iter().flat_map(|&v| tree_of(v, N).0).collect();
                self.0 += items.len() as u32;
                io.write(Out::next, next);
            }
            1 => io.write(Out::total, vec![self.0]),
            _ => {
                let calls = self.0;
                io.write::<Counted>(Out::count, std::sync::Arc::new(move |x| calls + x));
            }
        }
    }
}

fn tally() -> Node {
    let mut grow = decl("grow", In::r#in.items(), vec![at(0, Access::AtOwn), Read::State], vec![out(0, mr_core::Out::Emit), Write::State]);
    let mut total = decl("total", Domain::Once, vec![Read::State], vec![out(1, mr_core::Out::One)]);
    let mut count = decl("count", Domain::Open, vec![Read::State], vec![out(2, mr_core::Out::Callable)]);
    for f in [&mut grow, &mut total, &mut count] {
        f.apis = vec![apis().0];
    }
    node(vec![fed("in", In::first), list("first").optional()], vec![list("next").work(), list("total"), Port::of::<Counted>("count")], vec![grow, total, count], |_| Box::new(Tally(0)), "")
}

/// Hands on what the open functions it takes give for 0.
struct Ask;

impl DynInstance for Ask {
    fn call(&mut self, _: usize, io: &mut Io) {
        let f = io.read::<Counted>(In::f).clone();
        io.write(Out::out, vec![f(0)]);
    }
}

fn ask() -> Node {
    let mut f = decl("ask", Domain::Once, vec![at(0, Access::Calls)], vec![out(0, mr_core::Out::One)]);
    f.apis = vec![apis().0];
    node(vec![Port::of::<Counted>("f")], vec![list("out")], vec![f], |_| Box::new(Ask), "")
}

fn library() -> mr_core::Library {
    let mut lib = mr_parts::library();
    lib.nodes_mut().extend([(Planted::Seed.name(), mr_core::node_maker(seed)), (Planted::Tree.name(), mr_core::node_maker(tree)), ("tree_near", mr_core::node_maker(tree_near)), (Planted::Step.name(), mr_core::node_maker(step)), (Planted::Lift.name(), mr_core::node_maker(lift)), (Planted::Spot.name(), mr_core::node_maker(spot)), (Planted::Pass.name(), mr_core::node_maker(pass)), (Planted::Filter.name(), mr_core::node_maker(filter)), (Planted::Tally.name(), mr_core::node_maker(tally)), (Planted::Ask.name(), mr_core::node_maker(ask)), ("step_bare_a", mr_core::node_maker(step_bare::<0>)), (Planted::StepBareSeen.name(), mr_core::node_maker(step_bare::<2>))]);
    lib.nodes_mut().extend([(Planted::Ramp.name(), mr_core::node_maker(ramp)), ("sum", mr_core::node_maker(sum)), ("stray", mr_core::node_maker(stray)), ("ordered_sum", mr_core::node_maker(ordered_sum)), ("mix", mr_core::node_maker(mix)), ("lumped", mr_core::node_maker(lumped)), (Planted::Square.name(), mr_core::node_maker(square)), (Planted::RampRows.name(), mr_core::node_maker(|| over_rows(ramp(), 0))), (Planted::SumRows.name(), mr_core::node_maker(|| over_rows(sum(), 1))), (Planted::SpotRows.name(), mr_core::node_maker(|| over_rows(spot(), 1))), (Planted::SpotRowsTied.name(), mr_core::node_maker(|| over_rows(spot_tied(), 1))), (Planted::PassCounts.name(), mr_core::node_maker(pass_counts))]);
    lib
}

/// `g` with the planted nodes (all but the seed) in unit `gpu` if `gpu`.
fn pipeline(g: &BuiltPipeline, gpu: bool) -> BuiltPipeline {
    let mut g = g.clone();
    if gpu {
        mr_testing::on_gpu(&mut g, |n| n.node != "seed");
    }
    g
}

/// The node instance `id` of `node`.
fn named<'s>(s: &'s Pipeline, id: &str, node: Planted) -> NodeInstance<'s> {
    s.add(node).named(id)
}

/// The output `port` of `instance` shown under `name`.
fn shows<'s>(s: &'s Pipeline, name: &str, instance: NodeInstance<'s>, port: Out) {
    s.output(instance.out(port)).named(name);
}

/// The seed `s` and the tree `t` of `node` fed its root and size, its `next` fed back.
fn seeded_tree<'s>(s: &'s Pipeline, node: Planted) -> (NodeInstance<'s>, NodeInstance<'s>) {
    let (seed, t) = (named(s, "s", Planted::Seed), named(s, "t", node));
    t.read(In::first, seed.out(Out::root));
    t.read(In::size, seed.out(Out::size));
    t.read(In::r#in, t.out(Out::next)).iterated();
    (seed, t)
}

/// [`seeded_tree`], what it gives after the rounds shown.
fn shown_tree(node: Planted) -> BuiltPipeline {
    built(|s| {
        let (_, t) = seeded_tree(s, node);
        for port in [Out::seen, Out::mark, Out::last, Out::total] {
            shows(s, port.name(), t, port);
        }
    })
}

/// Every output of each of `runs` runs, every list sorted (emitted items land in any order
/// on the GPU), on the CPU and, where a GPU opens, in wgsl: the CPU's, after asserting the
/// GPU's equal.
fn run(g: &BuiltPipeline, runs: usize) -> Vec<HashMap<String, Vec<u32>>> {
    run_with(g, runs, Options::default())
}

/// As [`run`], compiled with `options`.
fn run_with(g: &BuiltPipeline, runs: usize, options: Options) -> Vec<HashMap<String, Vec<u32>>> {
    let lib = library();
    let all = |p: &mut CompiledPipeline| -> Vec<HashMap<String, Vec<u32>>> {
        (0..runs)
            .map(|_| {
                let got = p.next_stored().unwrap_or_else(|f| panic!("{f}"));
                got.into_iter()
                    .map(|(n, w, _)| {
                        let mut w = w.to_vec();
                        if !["mark", "near"].contains(&n.as_str()) {
                            w.sort();
                        }
                        (n, w)
                    })
                    .collect()
            })
            .collect()
    };
    let cpu = all(&mut CompiledPipeline::compile_with(&pipeline(g, false), &lib, options).unwrap_or_else(|e| panic!("{e:?}")));
    match CompiledPipeline::compile_with(&pipeline(g, true), &lib, options) {
        Err(e) if unopened(&e) => eprintln!("no GPU: wgsl skipped"),
        made => {
            let gpu = all(&mut made.unwrap_or_else(|e| panic!("{e:?}")));
            assert_eq!(cpu, gpu, "wgsl differs from the CPU");
        }
    }
    cpu
}

fn sorted(mut v: Vec<u32>) -> Vec<u32> {
    v.sort();
    v
}

#[test]
fn each_write_read_after_the_rounds_joins_by_its_combine() {
    // By hand: rounds of the tree's levels from its root until one emits no children.
    let (mut items, mut seen, mut mark, mut last, mut calls) = (vec![2u32], vec![], vec![0u32; N as usize], vec![], 0);
    loop {
        let mut next = vec![];
        last.clear();
        for &v in &items {
            let (kids, m, l) = tree_of(v, N);
            next.extend(kids);
            seen.push(v);
            mark[v as usize] = m;
            last.push(l);
            calls += 1;
        }
        if next.is_empty() {
            break;
        }
        items = next;
    }
    assert!(last.len() > 1 && seen.len() > last.len() + 2, "several rounds: {seen:?}");
    let runs = run(&shown_tree(Planted::Tree), 2);
    for (k, got) in runs.iter().enumerate() {
        assert_eq!(got["seen"], sorted(seen.clone()), "emitted items: every round's");
        assert_eq!(got["mark"], mark, "a unique scatter: each index from the round writing it");
        assert_eq!(got["last"], sorted(last.clone()), "one value at its own index: the last round's");
        assert_eq!(got["total"], [calls * (k as u32 + 1)], "state: as the last round left it");
    }
    // Each read alone, the others joined over no rounds: the same.
    for port in ["seen", "mark", "last", "total"] {
        let mut one = shown_tree(Planted::Tree);
        one.outputs.retain(|o| o.0 == port);
        for (got, all) in run(&one, 2).iter().zip(&runs) {
            assert_eq!((got.len(), &got[port]), (1, &all[port]), "`{port}` alone");
        }
    }
    // A node not handing its nearest-wins scatter's keys when asked fails the run.
    let mut near = shown_tree(Planted::TreeNear);
    mr_testing::show(&mut near, "near", "t.near");
    let mut p = CompiledPipeline::compile(&pipeline(&near, false), &library()).unwrap_or_else(|e| panic!("{e:?}"));
    let failure = p.next_values().expect_err("failed").to_string();
    assert!(failure.contains("t did not hand the keys of its nearest-wins scatter `near`"), "{failure}");
}

/// Each round's marks of the tree, lifted into a grid, spotted nearest-wins into `near`, which the
/// work fed on reads: `spot` lies in the cycle; the edge from the lifted grid fused or apart.
fn spotted_rounds(fuse: bool) -> BuiltPipeline {
    built(|s| {
        let (seed, t, l) = (named(s, "s", Planted::Seed), named(s, "t", Planted::Tree), named(s, "l", Planted::Lift));
        let (p, g) = (named(s, "p", Planted::Spot), named(s, "g", Planted::Pass));
        t.read(In::first, seed.out(Out::root));
        for instance in [t, l, p] {
            instance.read(In::size, seed.out(Out::size));
        }
        l.read(In::m, t.out(Out::mark));
        let v = p.read(In::v, l.out(Out::v));
        if fuse { v.fuse() } else { v.apart() };
        g.read(In::r#in, t.out(Out::next));
        g.read(In::grid, p.out(Out::near));
        t.read(In::r#in, g.out(Out::out)).iterated();
        shows(s, "near", p, Out::near);
    })
}

/// By hand: every round's marks of [`spotted_rounds`], the nearest at each index over all of them.
fn nearest_by_hand() -> Vec<u32> {
    let (mut items, mut best, mut near) = (vec![2u32], vec![None::<f32>; N as usize], vec![0u32; N as usize]);
    let mut rounds = 0;
    while !items.is_empty() {
        rounds += 1;
        let mut next = vec![];
        for &v in &items {
            let (kids, m, _) = tree_of(v, N);
            next.extend(kids);
            let (i, d) = planted::spot_of(m);
            if best[i as usize].is_none_or(|b| d < b) {
                best[i as usize] = Some(d);
                near[i as usize] = m;
            }
        }
        items = next;
    }
    assert!(rounds > 3);
    near
}

#[test]
fn a_nearest_wins_scatter_read_after_the_rounds_keeps_the_nearest_over_all_rounds() {
    let near = nearest_by_hand();
    assert_eq!(run(&spotted_rounds(false), 2), vec![HashMap::from([("near".to_string(), near.clone())]); 2], "unfused");
    let wait = Options::default();
    let fused = CompiledPipeline::compile_with(&pipeline(&spotted_rounds(true), false), &library(), wait).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(fused.edges().iter().any(|e| e.edge.starts_with("l.v") && e.how == mr_core::EdgeHow::Fused), "{:?}", fused.edges());
    assert_eq!(run_with(&spotted_rounds(true), 2, wait), vec![HashMap::from([("near".to_string(), near)]); 2], "built");
}

/// Each v of a ramp summed by `c` (`sum` or a variant), the edge fused or apart.
fn ramped(c: Planted, fuse: bool) -> BuiltPipeline {
    built(|s| {
        let (seed, r, p) = (named(s, "s", Planted::Seed), named(s, "r", Planted::Ramp), named(s, "p", c));
        r.read(In::size, seed.out(Out::size));
        p.read(In::size, seed.out(Out::size));
        let v = p.read(In::v, r.out(Out::v));
        if fuse { v.fuse() } else { v.apart() };
        for &port in shown(c) {
            shows(s, port.name(), p, port);
        }
    })
}

/// The outputs of the summing node `c`.
fn shown(c: Planted) -> &'static [Out] {
    match c {
        Planted::Mix | Planted::Lumped => &[Out::count, Out::tint, Out::pair],
        _ => &[Out::count, Out::weight],
    }
}

/// Each round's marks of the tree, lifted into a grid, summed in the cycle, which the work fed
/// on reads; the edge from the lifted grid fused or apart.
fn summed_rounds(c: Planted, fuse: bool) -> BuiltPipeline {
    built(|s| {
        let (seed, t, l) = (named(s, "s", Planted::Seed), named(s, "t", Planted::Tree), named(s, "l", Planted::Lift));
        let (p, g) = (named(s, "p", c), named(s, "g", Planted::PassCounts));
        t.read(In::first, seed.out(Out::root));
        for instance in [t, l, p] {
            instance.read(In::size, seed.out(Out::size));
        }
        l.read(In::m, t.out(Out::mark));
        let v = p.read(In::v, l.out(Out::v));
        if fuse { v.fuse() } else { v.apart() };
        g.read(In::r#in, t.out(Out::next));
        g.read(In::grid, p.out(Out::count));
        t.read(In::r#in, g.out(Out::out)).iterated();
        for &port in shown(c) {
            shows(s, port.name(), p, port);
        }
    })
}

/// By hand, a plain loop summing every value at its index: what [`ramped`] and
/// [`summed_rounds`] show, and how many values each sums.
fn sums_by_hand() -> [(HashMap<String, Vec<u32>>, usize); 2] {
    let summed = |values: Vec<u32>| {
        let (mut count, mut weight) = (vec![0u32; N as usize], vec![0f32; N as usize]);
        for &v in &values {
            let (i, c, w) = planted::sum_of(v);
            count[i as usize] += c.0;
            weight[i as usize] += w.0;
        }
        let weight = weight.into_iter().map(f32::to_bits).collect();
        (HashMap::from([("count".to_string(), count), ("weight".to_string(), weight)]), values.len())
    };
    let (mut items, mut marks) = (vec![2u32], vec![]);
    while !items.is_empty() {
        // A round's grid: each item's mark at its index, zero elsewhere.
        marks.extend(std::iter::repeat_n(0, N as usize - items.len()));
        items = items.iter().flat_map(|&v| {
            let (kids, m, _) = tree_of(v, N);
            marks.push(m);
            kids
        }).collect();
    }
    [summed((0..N).map(|i| (5 * i + 2) % 53).collect()), summed(marks)]
}

/// The outputs of the next run of `p`, by name.
fn next_words(p: &mut CompiledPipeline) -> HashMap<String, Vec<u32>> {
    p.next_stored().unwrap_or_else(|f| panic!("{f}")).into_iter().map(|(n, w, _)| (n, w.to_vec())).collect()
}

#[test]
fn a_scatter_combined_as_its_type_states_folds_alone_and_over_the_rounds() {
    let [alone, rounds] = sums_by_hand();
    let wait = Options::default();
    let lib = library();
    for fuse in [false, true] {
        for (pipeline, (expected, _), what) in [(ramped(Planted::Sum, fuse), &alone, "alone"), (summed_rounds(Planted::Sum, fuse), &rounds, "after the rounds")] {
            let mut p = CompiledPipeline::compile_with(&pipeline, &lib, wait).unwrap_or_else(|e| panic!("{e:?}"));
            let fused = p.edges().iter().any(|e| e.edge.contains(".v") && e.how == mr_core::EdgeHow::Fused);
            assert_eq!(fused, fuse, "{what}: {:?}", p.edges());
            for _ in 0..2 {
                assert_eq!(&next_words(&mut p), expected, "{what}, fused {fuse}: equal to a plain loop");
            }
        }
    }
    // A type stating a combine the scalar API's extension lacks is refused, naming both.
    let refused = CompiledPipeline::compile(&ramped(Planted::Stray, false), &lib).map(|_| ()).expect_err("refused");
    let stray = planted::elements::<planted::Stray>("count", apis(), "u32").category_name();
    let named = [format!("`{stray}`"), "`nowhere`".into(), format!("API `{}`", apis().0)];
    assert!(refused.iter().any(|e| e.why == Why::Part && named.iter().all(|n| e.reason.contains(n))), "{refused:?}");
}

#[test]
fn a_scatter_combined_as_its_type_states_on_the_device_is_the_cpu_sum_within_its_bound() {
    // Alone and read after the rounds, these joined on the device (or, asked, on the host),
    // fused or apart, against the CPU's: the whole numbers' sum equal, the floats' within the
    // rounding of sums of `n` values in any order (n - 1 steps of the sum's size each).
    let _keep = mr_core::Keep::new();
    let wait = Options::default();
    let lib = library();
    for fuse in [false, true] {
        for (pipeline, (_, n), what) in [(ramped(Planted::Sum, fuse), sums_by_hand()[0].clone(), "alone"), (summed_rounds(Planted::Sum, fuse), sums_by_hand()[1].clone(), "after the rounds")] {
            let cpu = next_words(&mut CompiledPipeline::compile_with(&pipeline, &lib, wait).unwrap_or_else(|e| panic!("{e:?}")));
            let mut downloaded = vec![];
            for join_on_device in [true, false] {
                let options = Options { join_on_device, ..wait };
                let mut p = match CompiledPipeline::compile_with(&self::pipeline(&pipeline, true), &lib, options) {
                    Err(e) if unopened(&e) => return eprintln!("no GPU: wgsl skipped"),
                    made => made.unwrap_or_else(|e| panic!("{e:?}")),
                };
                for _ in 0..2 {
                    let gpu = next_words(&mut p);
                    assert_eq!(gpu["count"], cpu["count"], "{what}, fused {fuse}: the counts");
                    for (k, (g, c)) in gpu["weight"].iter().zip(&cpu["weight"]).enumerate() {
                        let (g, c) = (f32::from_bits(*g), f32::from_bits(*c));
                        let bound = (n - 1) as f32 * f32::EPSILON * c.abs();
                        assert!((g - c).abs() <= bound, "{what}, fused {fuse}: weight {k}: {g} on the GPU, {c} on the CPU");
                    }
                }
                downloaded.push(p.downloaded());
            }
            if what == "after the rounds" {
                assert!(downloaded[0] < downloaded[1], "{what}: joined on the device, less read back: {downloaded:?}");
            }
        }
    }
    // An ordered combine is refused by wgsl, which lands values in any order, by name.
    let refused = CompiledPipeline::compile(&pipeline(&ramped(Planted::OrderedSum, false), true), &lib).map(|_| ()).expect_err("refused");
    assert!(refused.iter().any(|e| e.why == Why::Unfit && e.reason.contains("`u32 sum` is ordered")), "{refused:?}");
}

#[test]
fn elements_of_several_words_summed_on_the_device_are_the_cpu_sum_word_by_word() {
    // Alone and after the rounds (joined on the device or the host): many colours and pairs of
    // whole numbers added into 8 places of the grid. Whole numbers equal to the bit, each
    // colour's channel within the rounding of a sum of `n` positive values in any order.
    let _keep = mr_core::Keep::new();
    let wait = Options::default();
    let lib = library();
    for fuse in [false, true] {
        let ns = sums_by_hand().map(|(_, n)| n);
        for (pipeline, n, what) in [(ramped(Planted::Mix, fuse), ns[0], "alone"), (summed_rounds(Planted::Mix, fuse), ns[1], "after the rounds")] {
            let cpu = next_words(&mut CompiledPipeline::compile_with(&pipeline, &lib, wait).unwrap_or_else(|e| panic!("{e:?}")));
            assert!(cpu["tint"].iter().filter(|w| **w != 0).count() >= 8 * 3, "{what}: colours landed");
            for join_on_device in [true, false] {
                let options = Options { join_on_device, ..wait };
                let mut p = match CompiledPipeline::compile_with(&self::pipeline(&pipeline, true), &lib, options) {
                    Err(e) if unopened(&e) => return eprintln!("no GPU: wgsl skipped"),
                    made => made.unwrap_or_else(|e| panic!("{e:?}")),
                };
                for _ in 0..2 {
                    let gpu = next_words(&mut p);
                    assert_eq!(gpu["count"], cpu["count"], "{what}, fused {fuse}: the counts");
                    assert_eq!(gpu["pair"], cpu["pair"], "{what}, fused {fuse}: the pairs");
                    assert_eq!(gpu["tint"].len(), cpu["tint"].len());
                    for (k, (g, c)) in gpu["tint"].iter().zip(&cpu["tint"]).enumerate() {
                        let (g, c) = (f32::from_bits(*g), f32::from_bits(*c));
                        let bound = (n - 1) as f32 * f32::EPSILON * c.abs();
                        assert!((g - c).abs() <= bound, "{what}, fused {fuse}: word {k}: {g} on the GPU, {c} on the CPU");
                    }
                }
            }
        }
    }
    // A combine of several words not stated word by word is refused by name.
    let refused = CompiledPipeline::compile(&pipeline(&ramped(Planted::Lumped, false), true), &lib).map(|_| ()).expect_err("refused");
    assert!(refused.iter().any(|e| e.why == Why::Unfit && e.reason.contains("`u32 sum` is not stated word by word")), "{refused:?}");
    // A scatter of one word is the text it was: the word the value's bits, at its index.
    let p = CompiledPipeline::compile_with(&self::pipeline(&ramped(Planted::Sum, false), true), &lib, wait).unwrap_or_else(|e| panic!("{e:?}"));
    let (_, decl) = lib.apis().iter().find(|(n, _)| *n == apis().1).expect("wgsl");
    let backend = (decl.open)((decl.reaches)()[0].device).unwrap_or_else(|e| panic!("{e}"));
    let instance = p.plan().instances.iter().position(|n| n.id == "p").expect("the sum");
    let source = backend.source(p.plan(), instance, 0).expect("wgsl text");
    let head = format!("fn n{instance}_scatter_0(index: u32, distance: f32, e: u32) {{");
    let body = "    let w = bitcast<u32>(e);\natomicAdd(&sys_grid0[index], w);\n}\n";
    let text = source.split_once(&head).expect("its scatter").1;
    let guard = text.trim_start().split_once('\n').expect("the guard").1;
    assert!(guard.starts_with(body), "{source}");
}

#[test]
fn a_scatter_split_across_devices_joins_the_shares_grids_by_its_combine() {
    let _keep = mr_core::Keep::new();
    let lib = library();
    // A ramp over an image of several rows, summed by `sum` over the same run, on one unit and
    // split across the CPU and the GPU (each a share of the cells).
    let one_run = |split: bool| {
        built(|s| {
            let (seed, r) = (named(s, "s", Planted::Square), named(s, "r", Planted::RampRows));
            let mut p = s.add(Planted::SumRows).named("p");
            if split {
                p = p.within(s.unit(&["cpu", "gpu"]).named("k")).on(&["cpu", "gpu"]);
            }
            r.read(In::size, seed.out(Out::size));
            p.read(In::size, seed.out(Out::size));
            p.read(In::v, r.out(Out::v)).apart();
            shows(s, "count", p, Out::count);
            shows(s, "weight", p, Out::weight);
        })
    };
    let one = next_words(&mut CompiledPipeline::compile(&one_run(false), &lib).unwrap_or_else(|e| panic!("{e:?}")));
    let n = SQUARE.iter().product::<u32>() as usize;
    let mut p = match CompiledPipeline::compile(&one_run(true), &lib) {
        Err(e) if unopened(&e) => return eprintln!("no GPU: wgsl skipped"),
        made => made.unwrap_or_else(|e| panic!("{e:?}")),
    };
    for _ in 0..2 {
        let got = next_words(&mut p);
        assert_eq!(got["count"], one["count"], "the counts of both shares");
        for (k, (g, c)) in got["weight"].iter().zip(&one["weight"]).enumerate() {
            let (g, c) = (f32::from_bits(*g), f32::from_bits(*c));
            assert!((g - c).abs() <= (n - 1) as f32 * f32::EPSILON * c.abs(), "weight {k}: {g} split, {c} on one unit");
        }
    }
}

/// `g` with its node instance `instance` split over `devices`: across them, or where they are one,
/// over a work group of a unit on it for each, what the node reads by the edge `read` (from, to)
/// split before it.
fn shared_out(g: &BuiltPipeline, instance: &str, read: [&str; 2], devices: [&str; 2]) -> BuiltPipeline {
    let mut g = g.clone();
    if devices[0] == devices[1] {
        g.topology.units.extend(devices.iter().enumerate().map(|(k, d)| mr_core::UnitSpec::on(&format!("u{k}"), &[*d])));
        let members = vec!["u0".into(), "u1".into()];
        g.topology.units.push(mr_core::UnitSpec { members, ..mr_core::UnitSpec::on("both", &[]) });
        mr_testing::edge_mut(&mut g, read[0], read[1]).from = mr_testing::end("cut.pieces");
        g.instances.push(mr_testing::instance_of("cut", "split"));
        g.edges.push(mr_testing::link(read[0], "cut.whole"));
    } else {
        g.topology.units.push(mr_core::UnitSpec::on("both", &devices));
        mr_testing::instance_mut(&mut g, instance).on = devices.iter().map(|d| d.to_string()).collect();
    }
    mr_testing::instance_mut(&mut g, instance).unit = Some("both".into());
    g
}

/// The pipeline of `g`; none where a device it names does not open.
fn on_devices(g: &BuiltPipeline, lib: &mr_core::Library) -> Option<CompiledPipeline> {
    match CompiledPipeline::compile(g, lib) {
        Err(e) if unopened(&e) => None,
        made => Some(made.unwrap_or_else(|e| panic!("{e:?}\n{g}"))),
    }
}

#[test]
fn a_node_split_by_cells_far_apart_in_every_round_gives_what_the_loop_does() {
    let [_, (expected, _)] = sums_by_hand();
    let lib = library();
    let mut ran = 0;
    for devices in [["cpu", "cpu"], ["cpu", "gpu"], ["gpu", "gpu"]] {
        // The grid each round's marks are lifted into, a share of it each device's or member's.
        let mut across = shared_out(&summed_rounds(Planted::Sum, false), "l", ["t.mark", "l.m"], devices);
        if devices[0] == devices[1] {
            mr_testing::edge_mut(&mut across, "l.v", "p.v").from = mr_testing::end("joined.whole");
            across.instances.push(mr_testing::instance_of("joined", "join"));
            across.edges.push(mr_testing::link("l.v", "joined.pieces"));
        }
        let Some(mut p) = on_devices(&across, &lib) else { continue };
        for _ in 0..2 {
            assert_eq!(next_words(&mut p), expected, "{devices:?}");
            assert!(p.rounds() > 3, "{devices:?}: {} rounds", p.rounds());
        }
        ran += 1;
    }
    assert!(ran > 0, "the host's group runs everywhere");
}

/// A nearest-wins scatter written in shares, across devices or over a work group: read after
/// rounds, which join the joined grids by the keys that won there, and with no round at all.
#[test]
fn a_nearest_wins_scatter_written_in_shares_joins_them_and_the_rounds() {
    let lib = library();
    let once = built(|s| {
        let (seed, r, p) = (named(s, "s", Planted::Square), named(s, "r", Planted::RampRows), named(s, "p", Planted::SpotRows));
        for instance in [r, p] {
            instance.read(In::size, seed.out(Out::size));
        }
        p.read(In::v, r.out(Out::v)).apart();
        shows(s, "near", p, Out::near);
    });
    let one = next_words(&mut CompiledPipeline::compile(&once, &lib).unwrap_or_else(|e| panic!("{e:?}")));
    assert!(one["near"][..8].iter().all(|&v| v > 0), "{one:?}");
    let in_rounds = HashMap::from([("near".to_string(), nearest_by_hand())]);
    let mut ran = 0;
    for devices in [["cpu", "cpu"], ["cpu", "gpu"], ["gpu", "gpu"]] {
        for (g, from, want, least) in [(&once, "r.v", &one, 0), (&spotted_rounds(false), "l.v", &in_rounds, 4)] {
            let Some(mut p) = on_devices(&shared_out(g, "p", [from, "p.v"], devices), &lib) else { continue };
            for _ in 0..2 {
                assert_eq!(&next_words(&mut p), want, "{devices:?}, {from}");
                assert!(p.rounds() >= least, "{devices:?}: {} rounds", p.rounds());
            }
            ran += 1;
        }
    }
    assert!(ran > 0, "the host's group runs everywhere");
}

/// Of equally near values the lowest item's stands, wherever the shares ran: the cells dealt out in
/// turn over a work group, the values of all of them equally near, so that the earlier share's is
/// not always the lowest item's.
#[test]
fn of_equally_near_values_the_lowest_item_s_wins_on_every_division() {
    let _keep = mr_core::Keep::new();
    let lib = library();
    let once = built(|s| {
        let (seed, r, p) = (named(s, "s", Planted::Square), named(s, "r", Planted::RampRows), named(s, "p", Planted::SpotRowsTied));
        for instance in [r, p] {
            instance.read(In::size, seed.out(Out::size));
        }
        p.read(In::v, r.out(Out::v)).apart();
        shows(s, "near", p, Out::near);
    });
    // By hand, of the cells one share holds, and of all.
    let cells = SQUARE.iter().product::<u32>();
    let by_hand = |mine: &dyn Fn(u32) -> bool| {
        let mut near = vec![0u32; cells as usize];
        for v in (0..cells).filter(|&i| mine(i)).map(|i| (i * 5 + 2) % 53).filter(|&v| v != 0) {
            let at = &mut near[planted::tied_of(v).0 as usize];
            *at = if *at == 0 { v } else { *at };
        }
        near
    };
    let (want, first) = (by_hand(&|_| true), by_hand(&|i| i % 2 == 0));
    assert!(want.iter().zip(&first).any(|(w, f)| *f != 0 && w != f), "the earlier share's is the lowest item's: {want:?}");
    let undivided = |g: &BuiltPipeline| next_words(&mut CompiledPipeline::compile(g, &lib).unwrap_or_else(|e| panic!("{e:?}")));
    assert_eq!(undivided(&once)["near"], want);
    let mut ran = 0;
    for devices in [["cpu", "cpu"], ["cpu", "gpu"], ["gpu", "cpu"], ["gpu", "gpu"]] {
        let mut g = shared_out(&once, "p", ["r.v", "p.v"], ["cpu", "cpu"]);
        for (k, d) in devices.iter().enumerate() {
            let name = format!("u{k}");
            let unit = g.topology.units.iter_mut().find(|u| u.name == name).expect("a member");
            *unit = mr_core::UnitSpec::on(&name, &[*d]);
        }
        let Some(mut p) = on_devices(&g, &lib) else { continue };
        for _ in 0..2 {
            assert_eq!(next_words(&mut p)["near"], want, "{devices:?}");
        }
        ran += 1;
    }
    assert!(ran > 0, "the host's group runs everywhere");
}

/// Where an input of the rule's loop comes from: the seed's items or a node's output (node,
/// port: 0 a, 1 b).
#[derive(Clone, Copy)]
enum From {
    Seed,
    NodeInstance(usize, usize),
}

/// A node of the hand-rolled loop: its `in` and `more` (each what it starts as, or is alone, and,
/// iterated, the value of the round before).
struct Hand {
    input: (From, Option<From>),
    more: Option<(From, Option<From>)>,
}

/// The rule by hand: the nodes (in an order after what they read in a round) run in rounds,
/// each fed input taking its first value in the first round and its edge's value of the round
/// before after, until no iterated edge carried items. Per node: every round's `seen`, the
/// last round's `last`.
fn by_hand(instances: &[Hand]) -> Vec<(Vec<u32>, Vec<u32>)> {
    let mut before: Vec<[Vec<u32>; 2]> = vec![[vec![], vec![]]; instances.len()];
    let mut joined: Vec<(Vec<u32>, Vec<u32>)> = vec![(vec![], vec![]); instances.len()];
    for round in 0.. {
        let mut now: Vec<[Vec<u32>; 2]> = vec![[vec![], vec![]]; instances.len()];
        let value = |now: &Vec<[Vec<u32>; 2]>, (first, fed): (From, Option<From>)| match (round, first, fed) {
            (r, _, Some(From::NodeInstance(n, p))) if r > 0 => before[n][p].clone(),
            (_, From::Seed, _) => SEEDS.to_vec(),
            (_, From::NodeInstance(n, p), _) => now[n][p].clone(),
        };
        for (k, instance) in instances.iter().enumerate() {
            let items = value(&now, instance.input);
            let m = instance.more.map_or(0, |more| value(&now, more).len() as u32);
            joined[k].1.clear();
            for v in items {
                let (a, b, s, l) = step_of(v, m);
                now[k][0].extend(a);
                now[k][1].extend(b);
                joined[k].0.push(s);
                joined[k].1.push(l);
            }
        }
        let iterated = instances.iter().flat_map(|n| [Some(n.input), n.more].into_iter().flatten().filter_map(|i| i.1));
        let carried = iterated.into_iter().any(|f| matches!(f, From::NodeInstance(n, p) if !now[n][p].is_empty()));
        before = now;
        if !carried {
            break;
        }
    }
    joined.into_iter().map(|(s, l)| (sorted(s), sorted(l))).collect()
}

/// `g`'s step node instances `ids` read after the rounds (`seen` and `last` of each) equal the loop
/// by hand.
fn blocks_as_by_hand(mut g: BuiltPipeline, ids: &[&str], hand: &[Hand]) {
    for id in ids {
        for port in ["seen", "last"] {
            mr_testing::show(&mut g, &format!("{id}{port}"), &format!("{id}.{port}"));
        }
    }
    let expected = by_hand(hand);
    assert!(expected.iter().all(|(s, _)| s.len() > SEEDS.len()), "several rounds: {expected:?}");
    let got = run(&g, 1).remove(0);
    for (id, (seen, last)) in ids.iter().zip(expected) {
        assert_eq!(got[&format!("{id}seen")], seen, "{id}.seen, every round's");
        assert_eq!(got[&format!("{id}last")], last, "{id}.last, the last round's");
    }
}

#[test]
fn a_late_start_and_its_iterated_edge_are_each_gated_and_observed() {
    use mr_core::EdgeHow::{Iterated, Late};
    // The first round's value of the run before, the later rounds' of the round before.
    for (gates, gated) in [([None, None], false), ([Some(1), Some(2)], true)] {
        // A gate of `latency` ms on an edge, where one is asked.
        let g = built(|s| {
            let step = named(s, "s", Planted::Step);
            let late = step.read(In::first, step.out(Out::a)).late();
            let iterated = step.read(In::r#in, step.out(Out::a)).iterated();
            for (edge, latency) in [late, iterated].into_iter().zip(gates) {
                if let Some(latency) = latency {
                    edge.gate(Gate::default().knob("latency", latency));
                }
            }
            shows(s, "seen", step, Out::seen);
        });
        let text = g.to_string();
        let mut p = CompiledPipeline::compile(&g, &library()).unwrap_or_else(|e| panic!("{text}{e:?}"));
        p.next_values().unwrap_or_else(|f| panic!("{text}{f}"));
        let hows: Vec<_> = p.edges().iter().map(|e| e.how.clone()).collect();
        assert_eq!(hows, [Late, Iterated], "{text}");
        for (k, how) in [Late, Iterated].into_iter().enumerate() {
            let of = p.edge_shown(k).unwrap_or_else(|| panic!("{text}edge {k} not made"));
            assert_eq!(of.how, how, "{text}edge {k}: {of:?}");
            assert_eq!(of.gates.len(), gated as usize, "{text}{of:?}");
            assert!(!gated || of.gates[0].contains(&format!("latency={}", k + 1)), "{text}{of:?}");
        }
        // Each observed by itself on the running pipeline.
        for k in [1, 0] {
            p.observe(k, Some("edge")).unwrap_or_else(|e| panic!("{text}{e}"));
            let seen: Vec<_> = p.edges().iter().map(|e| e.observed.is_some()).collect();
            assert_eq!(seen, [k == 0, k == 1], "{text}");
            p.observe(k, None).unwrap_or_else(|e| panic!("{text}{e}"));
        }
    }
}

#[test]
fn a_fed_input_starting_as_what_another_input_reads_takes_its_own() {
    // `in` and `more` both read the seed items; `in` is fed `a` from the second round on,
    // `more` keeps the seed items (m = 3) in every round.
    let pipeline = built(|s| {
        let (seed, step) = (named(s, "s0", Planted::Seed), named(s, "s", Planted::Step));
        step.read(In::first, seed.out(Out::out));
        step.read(In::more, seed.out(Out::out));
        step.read(In::r#in, step.out(Out::a)).iterated();
        shows(s, "seen", step, Out::seen);
        shows(s, "last", step, Out::last);
    });
    let (mut items, mut seen, mut last) = (SEEDS.to_vec(), vec![], vec![]);
    let m = SEEDS.len() as u32;
    while !items.is_empty() {
        let mut next = vec![];
        for &v in &items {
            let (a, _, s, _) = step_of(v, m);
            next.extend(a);
            seen.push(s);
        }
        // The last round's `last` is what the slot holds after the rounds.
        last = items.iter().map(|&v| step_of(v, m).3).collect();
        items = next;
    }
    for one_run in run(&pipeline, 2) {
        assert_eq!(one_run["seen"], sorted(seen.clone()));
        assert_eq!(one_run["last"], sorted(last.clone()));
    }
}

/// A node lacking the fed input, put where one having it closed a cycle, runs once over
/// what is bound: the iterated edge stands unread there, closes no rounds and is not refused.
#[test]
fn a_node_without_the_fed_input_leaves_the_iterated_edge_unread() {
    let mut lib = library();
    lib.types_mut().push(("steps", steps));
    lib.nodes_mut().retain(|c| c.0 != "step");
    lib.nodes_mut().extend([(Planted::Step.name(), mr_core::node_of::<Steps>(step)), ("step_once", mr_core::node_of::<Steps>(step_once))]);
    let of = |node: Planted| {
        let g = built(|s| {
            let (seed, x) = (named(s, "s", Planted::Seed), named(s, "x", node));
            x.read(In::first, seed.out(Out::out));
            x.read(In::r#in, x.out(Out::a)).iterated();
            shows(s, "seen", x, Out::seen);
        });
        let mut p = CompiledPipeline::compile(&g, &lib).unwrap_or_else(|e| panic!("{e:?}"));
        mr_testing::stored_words(&mut p).remove("seen").expect("shown")
    };
    let once: Vec<u32> = SEEDS.map(|v| step_of(v, 0).2).into();
    assert!(of(Planted::Step).len() > once.len() && of(Planted::Step).starts_with(&once), "several rounds");
    assert_eq!(of(Planted::StepOnce), once);
}

/// A step `x` closing its function twice: `in` and `more` each iterated from its own output,
/// `in` starting as a seed's `out`, `more` as the seed's output `more`.
fn closed_twice<'s>(s: &'s Pipeline, start: Out) -> NodeInstance<'s> {
    let (seed, x) = (named(s, "s", Planted::Seed), named(s, "x", Planted::Step));
    x.read(In::first, seed.out(Out::out));
    x.read(In::more_first, seed.out(start));
    x.read(In::r#in, x.out(Out::a)).iterated();
    x.read(In::more, x.out(Out::b)).iterated();
    x
}

/// q's own cycle inside the cycle through p and q, p fed by a seed: p and q.
fn nested_cycles(s: &Pipeline) -> (NodeInstance<'_>, NodeInstance<'_>) {
        let (seed, p, q) = (named(s, "s", Planted::Seed), named(s, "p", Planted::Step), named(s, "q", Planted::Step));
        p.read(In::first, seed.out(Out::out));
        q.read(In::first, p.out(Out::a));
        q.read(In::r#in, q.out(Out::a)).iterated();
        p.read(In::r#in, q.out(Out::b)).iterated();
    (p, q)
}

/// p and q close one cycle, q and r another (q in both), p fed by a seed: p, q and r.
fn overlapping_cycles(s: &Pipeline) -> (NodeInstance<'_>, NodeInstance<'_>, NodeInstance<'_>) {
    let (seed, p) = (named(s, "s", Planted::Seed), named(s, "p", Planted::Step));
    let (q, r) = (named(s, "q", Planted::Step), named(s, "r", Planted::Step));
    p.read(In::first, seed.out(Out::out));
    q.read(In::first, p.out(Out::a));
    p.read(In::r#in, q.out(Out::a)).iterated();
    r.read(In::r#in, q.out(Out::b));
    q.read(In::r#in, r.out(Out::a)).iterated();
    (p, q, r)
}

#[test]
fn two_iterated_edges_closing_the_same_function_are_one_block() {
    // `more` starting as the seed's `more`, or as the slot `in` starts as.
    let fed_both = |start: Out| built(|s| _ = closed_twice(s, start));
    let x = || Hand { input: (From::Seed, Some(From::NodeInstance(0, 0))), more: Some((From::Seed, Some(From::NodeInstance(0, 1)))) };
    blocks_as_by_hand(fed_both(Out::more), &["x"], &[x()]);
    // Both inputs starting as one slot (the seed items, as `s.more` gives):
    // each still takes its own edge's value from the second round on.
    blocks_as_by_hand(fed_both(Out::out), &["x"], &[x()]);
}

#[test]
fn a_cycle_inside_another_is_one_block() {
    let pipeline = built(|s| _ = nested_cycles(s));
    let p = Hand { input: (From::Seed, Some(From::NodeInstance(1, 1))), more: None };
    let q = Hand { input: (From::NodeInstance(0, 0), Some(From::NodeInstance(1, 0))), more: None };
    blocks_as_by_hand(pipeline, &["p", "q"], &[p, q]);
}

#[test]
fn partly_overlapping_cycles_are_one_block() {
    let pipeline = built(|s| _ = overlapping_cycles(s));
    let p = Hand { input: (From::Seed, Some(From::NodeInstance(1, 0))), more: None };
    let q = Hand { input: (From::NodeInstance(0, 0), Some(From::NodeInstance(2, 0))), more: None };
    let r = Hand { input: (From::NodeInstance(1, 1), None), more: None };
    blocks_as_by_hand(pipeline, &["p", "q", "r"], &[p, q, r]);
}

#[test]
fn open_functions_read_after_the_rounds_run_over_the_last_rounds_state() {
    let tallied = built(|s| {
        let (seed, t, a) = (named(s, "s", Planted::Seed), named(s, "t", Planted::Tally), named(s, "a", Planted::Ask));
        t.read(In::first, seed.out(Out::root));
        t.read(In::r#in, t.out(Out::next)).iterated();
        a.read(In::f, t.out(Out::count));
        shows(s, "total", t, Out::total);
        shows(s, "asked", a, Out::out);
    });
    // By hand: the tree's ids from its root, every round's.
    let (mut items, mut calls) = (vec![2u32], 0);
    while !items.is_empty() {
        calls += items.len() as u32;
        items = items.iter().flat_map(|&v| tree_of(v, N).0).collect();
    }
    assert!(calls > 3, "several rounds: {calls}");
    let mut p = CompiledPipeline::compile(&tallied, &library()).unwrap_or_else(|e| panic!("{e:?}"));
    for k in 1..=3u32 {
        let got = mr_testing::stored_words(&mut p);
        assert_eq!(got["total"], [calls * k], "the stored total: as the last round left the state");
        assert_eq!(got["asked"], got["total"], "the open count equals the stored total");
    }
}

#[test]
fn an_iterated_edge_of_other_than_items_is_a_type_mismatch() {
    let pipeline = built(|s| {
        let (seed, x) = (named(s, "s", Planted::Seed), named(s, "x", Planted::Step));
        x.read(In::first, seed.out(Out::out));
        x.read(In::r#in, x.out(Out::last)).iterated();
        shows(s, "seen", x, Out::seen);
    });
    let r = CompiledPipeline::compile(&pipeline, &library()).err().expect("refused");
    assert_eq!(r, [(Why::TypeMismatch, "x.last -> x.in")]);
}

#[test]
fn an_iterated_edge_from_items_merely_emitted_is_a_type_mismatch() {
    // `filter` emits its items without stating that they end when fed back: bound back to
    // itself, it would never carry nothing.
    let filtered = |fed_back: bool| {
        built(|s| {
            let (seed, x) = (named(s, "s", Planted::Seed), named(s, "x", Planted::Filter));
            x.read(if fed_back { In::first } else { In::r#in }, seed.out(Out::out));
            x.read(In::grid, seed.out(Out::size));
            if fed_back {
                x.read(In::r#in, x.out(Out::out)).iterated();
            }
            shows(s, "out", x, Out::out);
        })
    };
    let r = CompiledPipeline::compile(&filtered(true), &library()).err().expect("refused");
    assert_eq!(r, [(Why::TypeMismatch, "x.out -> x.in")]);
    // Wired between a writer and a reader, it runs.
    CompiledPipeline::compile(&filtered(false), &library()).unwrap_or_else(|e| panic!("{e:?}"));
}

#[test]
fn rounds_over_values_with_no_stored_form_are_type_mismatches() {
    let reasons = |g: &BuiltPipeline| -> Vec<Invalid> {
        CompiledPipeline::compile(g, &library()).err().expect("refused")
    };
    // The iterated edge's own items.
    // The seed's items through the node instance `x` of `node`, its `a` fed back, `last` shown.
    let through = |node: Planted| {
        built(|s| {
            let (seed, x) = (named(s, "s", Planted::Seed), named(s, "x", node));
            x.read(In::first, seed.out(Out::out));
            x.read(In::r#in, x.out(Out::a)).iterated();
            shows(s, "last", x, Out::last);
        })
    };
    let r = reasons(&through(Planted::StepBareA));
    assert_eq!(r, [(Why::TypeMismatch, "x.a -> x.in")]);
    // Items emitted in the rounds and read after them, by another node.
    let read_after = built(|s| {
        let (seed, x, y) = (named(s, "s", Planted::Seed), named(s, "x", Planted::StepBareSeen), named(s, "y", Planted::Pass));
        x.read(In::first, seed.out(Out::out));
        x.read(In::r#in, x.out(Out::a)).iterated();
        y.read(In::r#in, x.out(Out::seen));
        y.read(In::grid, seed.out(Out::size));
        shows(s, "out", y, Out::out);
    });
    let r = reasons(&read_after);
    assert_eq!(r, [(Why::TypeMismatch, "x.seen")]);
    // Not read after the rounds, the same node runs.
    let one_run = |g: &BuiltPipeline| CompiledPipeline::compile(g, &library()).unwrap_or_else(|e| panic!("{e:?}")).next_stored().unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(one_run(&through(Planted::StepBareSeen))[0].1, one_run(&through(Planted::Step))[0].1);
}

#[test]
fn every_edge_of_the_rounds_pipelines_observed() {
    // Its many pipelines find the devices open.
    let _keep = mr_core::Keep::new();
    let pipelines = [
        built(|s| {
            let (_, t) = seeded_tree(s, Planted::Tree);
            shows(s, "seen", t, Out::seen);
            shows(s, "mark", t, Out::mark);
        }),
        built(|s| {
            let x = closed_twice(s, Out::more);
            shows(s, "xseen", x, Out::seen);
        }),
        built(|s| {
            let (_, q) = nested_cycles(s);
            shows(s, "qseen", q, Out::seen);
        }),
        built(|s| {
            let (_, _, r) = overlapping_cycles(s);
            shows(s, "rlast", r, Out::last);
        }),
    ];
    let mut observed = 0;
    for g in pipelines {
        for (k, edge) in g.edges.iter().enumerate() {
            // Observed (the iterated edge's source joined after the rounds) = the same source
            // as an output node, every other output unchanged; on the CPU and in wgsl.
            let line = format!("{} -> {}", edge.from, edge.to);
            let mut marked = g.clone();
            marked.edges[k].observe = Some("obs".into());
            let mut shown = g.clone();
            shown.outputs.push(("obs".into(), edge.from.clone()));
            assert_eq!(run(&marked, 2), run(&shown, 2), "{line} observed");
            observed += 1;
        }
    }
    println!("{observed} edges of the rounds pipelines observed, each = its source as an output node");
}
