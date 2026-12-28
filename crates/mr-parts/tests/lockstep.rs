//! Lockstep: two producers of which the reading one has work only when the writing one finished a
//! value are one part, the asynchronous edges between them ordinary ones inside it. A chain of
//! three planted producers is one task of the scheduler, each value of its first passing through
//! all three before the next is made; the free and the deterministic schedule give the values
//! they give with the chain kept apart (two values let wait on its edges), matched by what they
//! were made from: every one, once, in order. A chain over a grid is fused across its
//! asynchronous edge by the rules of fusion, and stored with fusion off, giving the values of the
//! same chain with ordinary edges, its grid of another size in every run. Kept apart, the report
//! of the edge naming why: an edge from or to the caller's section, a gate, a value the caller
//! sets, a cycle, more than one value let wait, a reader of two writers, a writer of two readers, a
//! reader taking an input node, one keeping a value of its own from run to run, one stating no
//! purity (a joined group: tests/groups.rs). An edge inside a chain is observed, from the start or
//! while it runs, the chain staying one part and losing no value; it counts what arrived there.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mr_core::{
    Access, Node, Domain, DynInstance, EdgeHow, Extent, FnDecl, BuiltPipeline, Io,
    KnobDecl, Library, Options, OutputRole, Port, CompiledPipeline, Read, Stored,
};
use mr_testing::planted;
use mr_core::pipeline::{Gate, Input, NodeInstance, Output, Part as _, Pipeline};
use mr_testing::built;

mr_core::roles! { in { r#in, size, too, m } out { out, v } }

mr_core::parts! {
    Planted {
        Count = "count", Size = "size", Ramp = "ramp", Lift = "lift", Add = "add",
        AddTwo = "add_two", AddKeeping = "add_keeping",
    }
}

/// The knob `id` of each planted node that ran on a value, in the order of the runs.
type Runs = Arc<Mutex<Vec<u32>>>;

fn native() -> Vec<&'static str> {
    mr_parts::library().native_apis()
}

fn numbers(name: &'static str) -> Port {
    let words = |v: &mr_core::Value| v.downcast_ref::<Vec<u32>>().expect("numbers").clone();
    Port::of::<Vec<u32>>(name).stored(Stored::new(1, words, |w, _, _| Box::new(w.to_vec()))).code(native()[0], planted::grid::CODE)
}

/// Gives which of its runs this is: once, or as the size (that many, 1) of a grid.
struct Count {
    size: bool,
    count: u32,
    runs: Runs,
}

impl DynInstance for Count {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.count += 1;
        self.runs.lock().unwrap().push(0);
        io.write(Out::out, if self.size { vec![self.count, 1] } else { vec![self.count] });
    }
}

/// Gives ten times what it reads first and its `id`; nothing where nothing came.
struct Add(u32, Runs);

impl DynInstance for Add {
    fn call(&mut self, _: usize, io: &mut Io) {
        let gives: Vec<u32> = io.read::<Vec<u32>>(In::r#in).iter().map(|v| v * 10 + self.0).collect();
        if !gives.is_empty() {
            self.1.lock().unwrap().push(self.0);
        }
        io.write(Out::out, gives);
    }
}

/// A planted node taking `inputs`, each asynchronously or not, run once a run.
fn instance(inputs: &[&'static str], pure: bool, new: impl Fn(&mr_core::Knobs) -> Box<dyn DynInstance> + Send + Sync + 'static) -> Node {
    Node {
        inputs: inputs.iter().map(|n| numbers(n)).collect(),
        outputs: vec![numbers("out")],
        knobs: vec![KnobDecl { name: "id", ..Default::default() }],
        functions: vec![FnDecl {
            reads: (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect(),
            writes: vec![Out::out.write(mr_core::Out::One)],
            pure,
            apis: native(),
            ..FnDecl::new("run", Domain::Once)
        }],
        doc: "A planted node instance.",
        ..Node::new(mr_core::instance_maker(new))
    }
}

/// A planted node over the grid its input `size` states.
fn over_grid(name: &'static str, inputs: Vec<Port>, reads: Vec<Read>, code: &'static str, new: fn() -> Box<dyn DynInstance>) -> Node {
    let size = inputs.iter().position(|p| p.name == "size").expect("a size");
    Node {
        inputs,
        outputs: vec![numbers("v")],
        functions: vec![FnDecl {
            reads,
            writes: vec![Out::v.write(mr_core::Out::One)],
            apis: vec![native()[0]],
            ..FnDecl::new(name, Domain::Grid(Extent { input: size, shape: &planted::FLAT }))
        }],
        code: vec![(native()[0], code)],
        doc: "A planted node instance over a grid.",
        ..Node::new(mr_core::instance_maker(move |_| new()))
    }
}

fn library(runs: &Runs) -> Library {
    let mut lib = mr_parts::library();
    let count = |size| {
        let runs = runs.clone();
        mr_core::node_maker(move || {
            let runs = runs.clone();
            instance(&[], false, move |_| Box::new(Count { size, count: 0, runs: runs.clone() }))
        })
    };
    let add = |inputs: &'static [&'static str], pure| {
        let runs = runs.clone();
        mr_core::node_maker(move || {
            let runs = runs.clone();
            instance(inputs, pure, move |k| Box::new(Add(k.get("id") as u32, runs.clone())))
        })
    };
    lib.nodes_mut().extend([
        ("count", count(false)),
        ("size", count(true)),
        ("add", add(&["in"], true)),
        ("add_two", add(&["in", "too"], true)),
        ("add_keeping", add(&["in"], false)),
        (Planted::Ramp.name(), mr_core::node_maker(|| over_grid("ramp_grid", vec![numbers("size")], vec![], planted::RAMP_GRID, || Box::new(planted::RampGrid)))),
        (Planted::Lift.name(), mr_core::node_maker(|| {
            let inputs = vec![numbers("m"), numbers("size")];
            over_grid("lift", inputs, vec![Read::Input { input: 0, how: Access::AtOwn }], planted::LIFT, || Box::new(planted::Lift))
        })),
    ]);
    lib
}

fn compiled(pipeline: &BuiltPipeline, options: Options) -> (CompiledPipeline, Runs) {
    let runs = Runs::default();
    let options = Options { ..options };
    let p = CompiledPipeline::compile_with(pipeline, &library(&runs), options).unwrap_or_else(|e| panic!("{pipeline}: {e:?}"));
    (p, runs)
}

/// The values of output `name` that came, each once, asking until there are `n` (60 s bound a
/// hang).
fn came(p: &mut CompiledPipeline, name: &str, n: usize) -> Vec<Vec<u32>> {
    let (mut got, start) = (vec![], Instant::now());
    while got.len() < n {
        assert!(start.elapsed() < Duration::from_secs(60), "values stopped coming: {got:?}");
        let out = p.next_stored().unwrap_or_else(|f| panic!("{f}"));
        got.extend(out.into_iter().filter(|o| o.0 == name && !o.1.is_empty()).map(|o| o.1.to_vec()));
        // A run nothing arrived in holds the last again.
        got.dedup();
    }
    got
}

/// The node instance `name` of `node`, its knob `id` as given.
fn part<'s>(s: &'s Pipeline, name: &str, node: Planted, id: i32) -> NodeInstance<'s> {
    s.add(node).named(name).knob("id", id)
}

/// A chain of three producers read by the caller's section; `waiting` values let wait on the
/// edges inside it, where stated.
fn chain(waiting: Option<i32>) -> BuiltPipeline {
    built(|s| {
        let a = s.add(Planted::Count).named("a");
        let (b, c, r) = (part(s, "b", Planted::Add, 1), part(s, "c", Planted::Add, 2), part(s, "r", Planted::Add, 3));
        for (from, to) in [(a, b), (b, c)] {
            let edge = to.read(In::r#in, from.out(Out::out)).asynchronous();
            if let Some(waiting) = waiting {
                edge.knob("waiting", waiting);
            }
        }
        r.read(In::r#in, c.out(Out::out)).asynchronous();
        s.output(r.out(Out::out)).named("r");
    })
}

/// The report of edge `edge` of `p`.
fn report(p: &CompiledPipeline, edge: &str) -> mr_core::EdgeShown {
    p.edges().iter().find(|e| e.edge == edge).unwrap_or_else(|| panic!("{edge} in {:?}", p.edges())).clone()
}

#[test]
fn a_chain_in_lockstep_is_one_task_giving_the_values_it_gives_apart() {
    // What came through a, b, c and r of a's n-th value.
    let want: Vec<Vec<u32>> = (1..=20).map(|n| vec![n * 1000 + 123]).collect();
    for deterministic in [false, true] {
        let options = Options { deterministic, ..Options::default() };
        let (mut apart, _) = compiled(&chain(Some(2)), options);
        assert_eq!(apart.tasks(), 3);
        assert_eq!(came(&mut apart, "r", 20), want, "apart, deterministic {deterministic}");
        let (mut p, runs) = compiled(&chain(None), options);
        assert_eq!(p.tasks(), 1);
        assert_eq!(came(&mut p, "r", 20), want, "one part, deterministic {deterministic}");
        for edge in ["a.out -> b.in", "b.out -> c.in"] {
            let shown = report(&p, edge);
            assert_eq!(shown.how, EdgeHow::Asynchronous { waiting: Some(1) });
            assert!(matches!(shown.lockstep, Some(Ok(EdgeHow::Stored(_)))), "{shown}");
            assert!(shown.to_string().contains("in lockstep, one part with its writer: stored"), "{shown}");
        }
        // Each run's values taken where they were made: one a run.
        let arrived = p.arrived();
        let of = |instance: &str| arrived.iter().find(|a| a.0 == instance).expect("counted").1;
        assert!(of("a") >= 20 && of("b") >= 20 && of("c") == 20, "{arrived:?}");
        drop(p);
        let inside: Vec<u32> = runs.lock().unwrap().iter().copied().filter(|&id| id != 3).collect();
        assert!(inside.chunks(3).all(|run| run == [0, 1, 2]), "{inside:?}");
    }
}

#[test]
fn a_chain_in_lockstep_is_fused_by_the_rules_of_fusion() {
    // The edges into `w`: asynchronous or not, and the values they let wait.
    let text = |asynchronous: bool, waiting: Option<i32>| {
        built(|s| {
            let size = s.add(Planted::Size).named("s");
            let (v, w) = (s.add(Planted::Ramp).named("v"), s.add(Planted::Lift).named("w"));
            let r = part(s, "r", Planted::Add, 3);
            v.read(In::size, size.out(Out::out));
            for (port, from) in [(In::m, v.out(Out::v)), (In::size, size.out(Out::out))] {
                let mut edge = w.read(port, from);
                if asynchronous {
                    edge = edge.asynchronous();
                }
                if let Some(waiting) = waiting {
                    edge.knob("waiting", waiting);
                }
            }
            r.read(In::r#in, w.out(Out::v)).asynchronous();
            s.output(r.out(Out::out)).named("r");
        })
    };
    let want: Vec<Vec<u32>> = (1..=10).map(|n| (0..n).map(|i| (i * 5 + 2) % 53 * 10 + 3).collect()).collect();
    let cases = [(true, None, true, 1), (true, None, false, 1), (true, Some(2), true, 2), (false, None, true, 1), (false, None, false, 1)];
    for (asynchronous, waiting, fuse, tasks) in cases {
        let (mut p, _) = compiled(&text(asynchronous, waiting), Options { fuse, ..Options::default() });
        assert_eq!(p.tasks(), tasks);
        let shown = report(&p, "v.v -> w.m");
        match (tasks, fuse) {
            _ if !asynchronous => assert_eq!((shown.lockstep.clone(), shown.how == EdgeHow::Fused), (None, fuse)),
            (1, true) => assert_eq!(shown.lockstep, Some(Ok(EdgeHow::Fused))),
            (1, false) => assert_eq!(shown.lockstep, Some(Ok(EdgeHow::Stored("fusion is off".into())))),
            _ => assert!(matches!(shown.lockstep, Some(Err(_))), "{shown}"),
        }
        assert_eq!(came(&mut p, "r", 10), want, "{shown}");
    }
}

#[test]
fn parts_not_provably_in_lockstep_stay_apart_saying_why() {
    // The nodes, the edges into the caller's `r` last; the tasks there are; an edge and why its
    // parts are apart.
    // What is added to the caller's node instance `r`.
    type Added = for<'s> fn(&'s Pipeline, NodeInstance<'s>);
    fn a<'s>(s: &'s Pipeline) -> NodeInstance<'s> {
        s.add(Planted::Count).named("a")
    }
    fn b<'s>(s: &'s Pipeline) -> NodeInstance<'s> {
        s.add(Planted::Add).named("b")
    }
    fn x<'s>(s: &'s Pipeline) -> Input<'s> {
        s.input("Vec<u32>").named("x")
    }
    // `b` reading `from` as it arrives and read so by `r`.
    fn through<'s>(b: NodeInstance<'s>, from: impl Into<Output<'s>>, r: NodeInstance<'s>) {
        b.read(In::r#in, from).asynchronous();
        r.read(In::r#in, b.out(Out::out)).asynchronous();
    }
    let cases: [(&str, Added, usize, &str, &str); 11] = [
        ("the caller asks", |s, r| {
            r.read(In::r#in, a(s).out(Out::out)).asynchronous();
        }, 1, "a.out -> r.in", "the caller asks for its part's values at its own pace"),
        ("a gate", |s, r| {
            let (a, b) = (a(s), b(s));
            b.read(In::r#in, a.out(Out::out)).asynchronous().gate(Gate::default().knob("latency", 0));
            r.read(In::r#in, b.out(Out::out)).asynchronous();
        }, 3, "a.out -> b.in", "it passes a gate"),
        ("the caller sets", |s, r| {
            let x = x(s);
            through(b(s), x, r);
        }, 1, "x.value -> b.in", "the caller sets `x` at its own pace"),
        ("a cycle", |s, r| {
            let (a, b) = (s.add(Planted::Add).named("a"), b(s));
            b.read(In::r#in, a.out(Out::out)).asynchronous();
            a.read(In::r#in, b.out(Out::out)).asynchronous();
            r.read(In::r#in, a.out(Out::out)).asynchronous();
        }, 2, "a.out -> b.in", "on a cycle"),
        ("several may wait", |s, r| {
            let (a, b) = (a(s), b(s));
            b.read(In::r#in, a.out(Out::out)).asynchronous().knob("waiting", 3);
            r.read(In::r#in, b.out(Out::out)).asynchronous();
        }, 2, "a.out -> b.in", "3 of the values of `a` may wait"),
        ("any number may wait", |s, r| {
            let (a, b) = (a(s), b(s));
            b.read(In::r#in, a.out(Out::out)).asynchronous().knob("waiting", f64::INFINITY);
            r.read(In::r#in, b.out(Out::out)).asynchronous();
        }, 2, "a.out -> b.in", "any number of the values of `a` may wait"),
        ("two writers", |s, r| {
            let (a, d) = (a(s), s.add(Planted::Count).named("d"));
            let b = s.add(Planted::AddTwo).named("b");
            b.read(In::r#in, a.out(Out::out)).asynchronous();
            b.read(In::too, d.out(Out::out)).asynchronous();
            r.read(In::r#in, b.out(Out::out)).asynchronous();
        }, 3, "a.out -> b.in", "also reads `d`, made at another pace"),
        ("two readers", |s, r| {
            let (a, b, e) = (a(s), b(s), s.add(Planted::Add).named("e"));
            s.output(e.out(Out::out)).named("e");
            b.read(In::r#in, a.out(Out::out)).asynchronous();
            e.read(In::r#in, a.out(Out::out)).asynchronous();
            r.read(In::r#in, b.out(Out::out)).asynchronous();
        // `e` makes an output in no group with `r`'s: a producer of its own.
        }, 3, "a.out -> b.in", "also read by `e`, at another pace"),
        ("an input of the reader", |s, r| {
            let (x, a, b) = (x(s), a(s), s.add(Planted::AddTwo).named("b"));
            b.read(In::r#in, a.out(Out::out)).asynchronous();
            b.read(In::too, x);
            r.read(In::r#in, b.out(Out::out)).asynchronous();
        }, 2, "a.out -> b.in", "reads `x`, which the caller sets"),
        ("the previous value", |s, r| {
            let (a, b) = (a(s), s.add(Planted::AddTwo).named("b"));
            b.read(In::r#in, a.out(Out::out)).asynchronous();
            b.read(In::too, b.out(Out::out)).late();
            r.read(In::r#in, b.out(Out::out)).asynchronous();
        }, 2, "a.out -> b.in", "keeps the value of `b` from run to run"),
        ("no purity stated", |s, r| {
            let (a, b) = (a(s), s.add(Planted::AddKeeping).named("b"));
            through(b, a.out(Out::out), r);
        }, 2, "a.out -> b.in", "`b.run` states no purity"),
    ];
    for (what, added, tasks, edge, why) in cases {
        // The caller's node instance `r`, shown, and what the case adds.
        let pipeline = built(|s| {
            let r = part(s, "r", Planted::Add, 3);
            s.output(r.out(Out::out)).named("r");
            added(s, r);
        });
        let (mut p, _) = compiled(&pipeline, Options::default());
        let shown = report(&p, edge);
        assert!(matches!(&shown.lockstep, Some(Err(said)) if said.contains(why)), "{what}: {shown}");
        assert!(shown.to_string().contains(why), "{what}: {shown}");
        assert_eq!(p.tasks(), tasks, "{what}");
        for _ in 0..3 {
            p.next_values().unwrap_or_else(|f| panic!("{what}: {f}"));
        }
    }
    // The value of the run before is no asynchronous edge: nothing is said of it.
    let pipeline = built(|s| {
        let (a, r) = (s.add(Planted::Count).named("a"), part(s, "r", Planted::Add, 3));
        r.read(In::r#in, a.out(Out::out)).late();
        s.output(r.out(Out::out)).named("r");
    });
    let (p, _) = compiled(&pipeline, Options::default());
    assert_eq!((report(&p, "a.out -> r.in").lockstep, p.tasks()), (None, 0));
}

#[test]
fn an_edge_inside_a_chain_is_observed() {
    // From the start.
    let mut observed = chain(None);
    observed.edges[0].observe = Some("seen".into());
    let (mut p, _) = compiled(&observed, Options { deterministic: true, ..Options::default() });
    assert_eq!(p.tasks(), 1);
    assert_eq!(came(&mut p, "seen", 5), (1..=5).map(|n| vec![n]).collect::<Vec<_>>());
    assert!(report(&p, "a.out -> b.in").to_string().ends_with("observed as `seen`"));
    // While it runs: the chain goes on where it was.
    for deterministic in [false, true] {
        let (mut p, _) = compiled(&chain(None), Options { deterministic, ..Options::default() });
        let mut got = came(&mut p, "r", 5);
        p.observe(1, Some("seen")).unwrap();
        assert_eq!(p.tasks(), 1);
        let seen = came(&mut p, "seen", 1)[0][0];
        assert!(seen % 10 == 1 && seen > 51, "b's value of a's {seen}");
        p.observe(1, None).unwrap();
        let from = came(&mut p, "r", 5);
        assert!(from[0][0] > got[4][0], "{got:?} then {from:?}");
        got = from;
        assert!(got.windows(2).all(|w| w[1][0] == w[0][0] + 1000), "a value was lost: {got:?}");
    }
}
