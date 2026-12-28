//! Validity from declarations alone, with stand-in nodes (a number source, a doubler,
//! and a sink of another type) and stand-in APIs: `native` on the host's device `host`, and
//! `text` (holding words) on a device `dev`.
use super::{node_instances::check_declaration, *};
use crate::{Io, Knobs, backend::{ApiFacts, Backend}, pipeline::{End, BuiltPipeline}, model::{Read, Write}};
use crate::pipeline::{Gate, NodeInstance, Pipeline};
use crate::{ApiDecl, Cache, Node, FnDecl, Out, Port, Reach, model::Access};

crate::parts! {
    Planted {
        Counts = "counts", A = "a", Taking = "taking", TakingBeside = "taking beside",
        Source = "source", Sum = "sum", Double = "double", Seeds = "seeds", Halve = "halve",
        Count = "count", Gives = "gives", Other = "other", Bare = "bare",
        TextSource = "text_source", Slow = "slow", Grow = "grow", Dial = "dial", Folds = "folds",
        HandsOn = "hands_on", B = "b", Knobbed = "knobbed", Sevens = "sevens",
        Measured = "measured", Opens = "opens", Relays = "relays", Asks = "asks", Sets = "sets",
        OnlyOpen = "only_open", Makes = "makes", Calls = "calls", Takes = "takes", Reads = "reads",
        Turns = "turns", AsksUndeclared = "asks_undeclared", AsksDeclared = "asks_declared",
        Beside = "beside", Poked = "poked", Regardless = "regardless", Declares = "declares",
        Viewed = "viewed", Passes = "passes", ReadsList = "reads_list", KeepsList = "keeps_list",
        Writes = "writes", Copies = "copies", Length = "length", Grows = "grows",
    }
}

struct NativeBackend;
impl Backend for NativeBackend {
    fn call(&self, instance: &mut dyn DynInstance, f: usize, io: &mut Io) {
        instance.call(f, io);
    }
}
struct TextBackend;
impl Backend for TextBackend {}

pub(super) fn apis() -> Vec<(&'static str, ApiDecl)> {
    vec![
        (
            "native",
            ApiDecl {
                facts: ApiFacts {
                    native: true,
                    shader: false,
                    fuses: false,
                    ties: &[],
                    repeats: &[],
                    band: u32::MAX,
                },
                reaches: || {
                    vec![Reach {
                        device: "host",
                        host: true,
                    }]
                },
                open: crate::opener(|_| Ok(Box::new(NativeBackend))),
                cache: Cache::None("a test's"),
                forms: &[],
                combines: &[],
                misfit: None,
            },
        ),
        (
            "text",
            ApiDecl {
                facts: ApiFacts {
                    native: false,
                    shader: false,
                    fuses: true,
                    ties: &[],
                    repeats: &[],
                    band: u32::MAX,
                },
                reaches: || {
                    vec![Reach {
                        device: "dev",
                        host: false,
                    }]
                },
                open: crate::opener(|_| Ok(Box::new(TextBackend))),
                cache: Cache::None("a test's"),
                forms: &[],
                combines: &[],
                misfit: None,
            },
        ),
    ]
}

struct Num(u32);
impl DynInstance for Num {
    fn call(&mut self, _: usize, io: &mut Io) {
        let v = io.inputs.first().map_or(1, |_| *io.input::<u32>(0) * 2);
        io.put(0, v + self.0);
    }
}

/// A number, with its stored form (one word), so that it can be an output.
pub(super) fn num(name: &'static str) -> Port {
    let upload = |v: &Value| vec![*v.downcast_ref::<u32>().expect("a number")];
    Port::of::<u32>(name).stored(crate::Stored::new(1, upload, |w, _, _| Box::new(w.first().copied().unwrap_or(0))))
}

fn node(input: bool, out: Port) -> Node {
    Node {
        inputs: if input {
            vec![Port::of::<u32>("in")]
        } else {
            vec![]
        },
        outputs: vec![out],
        functions: vec![FnDecl {
            reads: if input {
                vec![Read::Input {
                    input: 0,
                    how: Access::AtAny,
                }]
            } else {
                vec![]
            },
            writes: vec![Write::Output {
                port: 0,
                how: Out::One,
            }],
            apis: vec!["native"],
            ..FnDecl::new("f", crate::Domain::Once)
        }],
        doc: "",
        ..Node::new(crate::instance_maker(|_| Box::new(Num(0))))
    }
}

const PLANTED: crate::Feature = crate::Feature { name: "planted_feature", doc: "", concerns: &[] };

/// A node whose node instance object asks whether it is made with `PLANTED`, which a port of it
/// declares if `declared`.
fn asking(declared: bool) -> Node {
    let extra = Port::of::<u32>("extra").optional();
    Node {
        inputs: vec![Port::of::<u32>("in"), if declared { extra.only_with(PLANTED) } else { extra }],
        new: crate::instance_maker(|k| {
            k.with("planted_feature");
            Box::new(Num(0))
        }),
        ..node(true, num("out"))
    }
}

/// Adds what is connected: one of `a` and `b` (alternatives), and `bias` if there.
struct Sum;
impl DynInstance for Sum {
    fn call(&mut self, _: usize, io: &mut Io) {
        let v: u32 = (0..3).filter_map(|i| io.input_if::<u32>(i)).sum();
        io.put(0, v);
    }
}

fn sum() -> Node {
    let read = |input| Read::Input {
        input,
        how: Access::AtAny,
    };
    Node {
        inputs: vec![
            Port::of::<u32>("a").one_of("operand"),
            Port::of::<u32>("b").one_of("operand"),
            Port::of::<u32>("bias").optional(),
        ],
        outputs: vec![num("out")],
        functions: vec![FnDecl {
            reads: vec![read(0), read(1), read(2)],
            writes: vec![Write::Output {
                port: 0,
                how: Out::One,
            }],
            apis: vec!["native"],
            ..FnDecl::new("f", crate::Domain::Once)
        }],
        doc: "",
        ..Node::new(crate::instance_maker(|_| Box::new(Sum)))
    }
}

/// Doubles its input, taking 30 ms over it.
struct Slow;
impl DynInstance for Slow {
    fn call(&mut self, _: usize, io: &mut Io) {
        std::thread::sleep(std::time::Duration::from_millis(30));
        io.put(0, *io.input::<u32>(0) * 2);
    }
}

/// Sets of numbers, stored one word each.
type Set = Vec<u32>;
fn set_port(name: &'static str) -> Port {
    fn upload(v: &Value) -> Vec<u32> {
        v.downcast_ref::<Set>().unwrap().clone()
    }
    fn download(w: &[u32], _: Option<Value>, _: crate::PartBits) -> Value {
        Box::new(w.to_vec())
    }
    Port::of::<Set>(name).stored(crate::Stored {
        ..crate::Stored::new(1, upload, download)
    })
}

/// Work creating work: each number above 1 is split into two halves for the next round;
/// ones are done.
struct Halve;
impl DynInstance for Halve {
    fn call(&mut self, _: usize, io: &mut Io) {
        let (mut next, mut done) = (vec![], vec![]);
        for &n in io.input::<Set>(0) {
            if n > 1 {
                next.extend([n / 2, n - n / 2]);
            } else {
                done.push(n);
            }
        }
        io.put(0, next);
        io.put(1, done);
    }
}

fn halve() -> Node {
    Node {
        inputs: vec![set_port("in").starts_as(crate::PortRole::of("first")), set_port("first").optional()],
        outputs: vec![set_port("next").work(), set_port("done")],
        functions: vec![FnDecl {
            reads: vec![Read::Input {
                input: 0,
                how: Access::AtOwn,
            }],
            writes: vec![
                Write::Output {
                    port: 0,
                    how: Out::Emit,
                },
                Write::Output {
                    port: 1,
                    how: Out::Emit,
                },
            ],
            apis: vec!["native"],
            ..FnDecl::new("f", crate::Domain::Items { input: 0 })
        }],
        doc: "",
        ..Node::new(crate::instance_maker(|_| Box::new(Halve)))
    }
}

struct Seeds;
impl DynInstance for Seeds {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.put::<Set>(0, vec![5, 3]);
    }
}

/// A set of one value, its knob `k` plus one.
struct Dial(u32);
impl DynInstance for Dial {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.put::<Set>(0, vec![self.0 + 1]);
    }
}

struct Count;
impl DynInstance for Count {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.put(0, io.input::<Set>(0).len() as u32);
    }
}

fn set_instance(input: bool, new: fn(&Knobs) -> Box<dyn DynInstance>) -> Node {
    Node {
        inputs: if input { vec![set_port("in")] } else { vec![] },
        outputs: vec![if input {
            num("out")
        } else {
            set_port("out")
        }],
        functions: vec![FnDecl {
            reads: if input {
                vec![Read::Input {
                    input: 0,
                    how: Access::AtAny,
                }]
            } else {
                vec![]
            },
            writes: vec![Write::Output {
                port: 0,
                how: if input { Out::One } else { Out::Emit },
            }],
            apis: vec!["native"],
            ..FnDecl::new("f", crate::Domain::Once)
        }],
        doc: "",
        ..Node::new(crate::instance_maker(new))
    }
}

/// A planted view: one word, stating the feature `lit`.
struct Look;

/// A port of the planted view.
fn look() -> Port {
    const PARTS: &[crate::TypePart] = &[crate::TypePart { name: "lit", doc: "", needs: &[] }];
    let view = |_| Port::of::<Look>("view").stored(crate::Stored::new(1, |_| vec![0], |_, _, _| Box::new(Look)));
    let port = view(0).parts(crate::Parts { parts: PARTS, variant: crate::variant(view), stated: &["lit"], members: false, input_knobs: &[] });
    Port { name: "view", ..port }
}

/// A node reading a planted view: what makes its type one of the library's.
fn viewed() -> Node {
    Node { inputs: vec![look()], ..node(true, num("out")) }
}

/// The view `v`, read by nothing, its knob [`SKIP_UNCHANGED`] at `value`.
fn asking_view(value: f64) -> crate::pipeline::InputSpec {
    crate::pipeline::InputSpec { name: "v".into(), ty: "Look".into(), fields: vec![(SKIP_UNCHANGED.name.into(), value)], knobs: vec![], places: Default::default() }
}

/// `pipeline` not requesting that what did not change is skipped.
fn running_all(pipeline: &BuiltPipeline) -> BuiltPipeline {
    let mut g = pipeline.clone();
    g.inputs.push(asking_view(0.0));
    g
}

fn lib() -> Library {
    Library::new(
        vec![
            ("viewed", crate::node_maker(viewed)),
            ("halve", crate::node_maker(halve)),
            ("seeds", crate::node_maker(|| set_instance(false, |_| Box::new(Seeds)))),
            ("count", crate::node_maker(|| set_instance(true, |_| Box::new(Count)))),
            ("sum", crate::node_maker(sum)),
            ("source", crate::node_maker(|| node(false, num("out")))),
            ("bare", crate::node_maker(|| node(false, Port::of::<u32>("out")))),
            ("text_source", crate::node_maker(|| {
                let mut c = node(false, Port::of::<u32>("out"));
                c.functions[0].apis = vec!["text"];
                c.code = vec![("text", "")];
                c
            })),
            ("double", crate::node_maker(|| node(true, num("out")))),
            ("asks_undeclared", crate::node_maker(|| asking(false))),
            ("asks_declared", crate::node_maker(|| asking(true))),
            ("slow", crate::node_maker(|| Node {
                new: crate::instance_maker(|_| Box::new(Slow)),
                ..node(true, num("out"))
            })),
            ("grow", crate::node_maker(|| Node {
                outputs: vec![Port::of::<List>("out")],
                new: crate::instance_maker(|_| Box::new(Grow::default())),
                ..set_instance(false, |_| Box::new(Seeds))
            })),
            ("reads_list", crate::node_maker(|| Node {
                inputs: vec![Port::of::<List>("in")],
                ..set_instance(true, |_| Box::new(Held(false, List::default())))
            })),
            ("keeps_list", crate::node_maker(|| Node {
                inputs: vec![Port::of::<List>("in")],
                ..set_instance(true, |_| Box::new(Held(true, List::default())))
            })),
            ("other", crate::node_maker(|| node(false, Port::of::<f32>("out")))),
            ("dial", crate::node_maker(|| Node {
                knobs: vec![crate::KnobDecl {
                    name: "k",
                    default: Some(0.0),
                    doc: "its value",
                    step: 1.0,
                    ..crate::KnobDecl::NONE
                }],
                new: crate::instance_maker(|k| Box::new(Dial(k.get("k") as u32))),
                ..set_instance(false, |_| Box::new(Seeds))
            })),
        ],
        vec![],
        apis(),
    )
}

/// A node a library beside [`lib`] lists, which that one has not: `nothing`.
fn of_another_library() -> crate::pipeline::Listed {
    let mut other = lib();
    other.nodes_mut().push(("nothing", crate::node_maker(|| node(false, num("out")))));
    other.listing("nothing").expect("listed there")
}

/// A list kept from call to call, each call adding to it whether it was held elsewhere.
type List = std::sync::Arc<Vec<u32>>;
#[derive(Default)]
struct Grow(List);
impl DynInstance for Grow {
    fn call(&mut self, _: usize, io: &mut Io) {
        let held = std::sync::Arc::get_mut(&mut self.0).is_none();
        std::sync::Arc::make_mut(&mut self.0).push(u32::from(held));
        io.put(0, self.0.clone());
    }
}

/// How often the list was held elsewhere; keeps it itself with its field set.
struct Held(bool, List);
impl DynInstance for Held {
    fn call(&mut self, _: usize, io: &mut Io) {
        let list: &List = io.input(0);
        if self.0 {
            self.1 = list.clone();
        }
        io.put(0, list.iter().sum::<u32>());
    }
}

/// The pipeline `compiled_pipeline` builds.
fn built(compiled_pipeline: impl FnOnce(&Pipeline)) -> BuiltPipeline {
    let s = Pipeline::default();
    compiled_pipeline(&s);
    s.built().unwrap_or_else(|e| panic!("{e}"))
}

fn compile(compiled_pipeline: impl FnOnce(&Pipeline)) -> Result<CompiledPipeline, Vec<Invalid>> {
    CompiledPipeline::compile(&built(compiled_pipeline), &lib())
}

fn reasons(compiled_pipeline: impl FnOnce(&Pipeline)) -> Vec<Invalid> {
    compile(compiled_pipeline).err().expect("expected invalid")
}

/// How [`counts_apart`] is shaped: a second function apart, `too`; `count` reading the input
/// `back`; `count` and `show` both reading the input `x`, steps; `show` pure.
#[derive(Clone, Copy, Default)]
struct Shaped {
    too: bool,
    back: bool,
    beside: bool,
    pure: bool,
}

/// What the functions of [`counts_apart`] did, a call each: the function, what it gave, and
/// what it read beside: `count` its inputs' sum, the others the count of the object called.
type Called = std::sync::Arc<std::sync::Mutex<Vec<(&'static str, u32, u32)>>>;

/// A node instance counting its runs, by its knob `by` each: `count` holds the state and gives it
/// as `n`;
/// `show` gives as `out` what it reads of `n` ([`Port::reads_own`]) plus 1000 `by`, touching no
/// state, and so does `too`, as `again`, where there is one ([`Shaped`]).
fn counts_apart(shaped: Shaped, log: &Called) -> Node {
    struct Counts {
        by: u32,
        count: u32,
        /// Per function, the inputs it reads beside: numbers, then steps.
        reads: [(Vec<usize>, Vec<usize>); 3],
        log: Called,
    }
    impl DynInstance for Counts {
        fn call(&mut self, f: usize, io: &mut Io) {
            let (numbers, steps) = &self.reads[f];
            let read: u32 = numbers.iter().map(|&i| *io.input::<u32>(i)).sum::<u32>() + steps.iter().flat_map(|&i| &io.input::<Steps>(i).0).sum::<u32>();
            let (name, gave, beside) = match f {
                0 => {
                    self.count += self.by;
                    ("count", self.count, read)
                }
                _ => ([" ", "show", "too"][f], read + 1000 * self.by, self.count),
            };
            io.put(f, gave);
            self.log.lock().unwrap().push((name, gave, beside));
        }
    }
    let log = log.clone();
    let mut inputs = vec![num("seen").reads_own(crate::PortRole::of("n"))];
    let mut reads: [(Vec<usize>, Vec<usize>); 3] = [(vec![], vec![]), (vec![0], vec![]), (vec![], vec![])];
    if shaped.too {
        reads[2].0.push(inputs.len());
        inputs.push(num("seen too").reads_own(crate::PortRole::of("n")));
    }
    if shaped.back {
        reads[0].0.push(inputs.len());
        inputs.push(num("back"));
    }
    if shaped.beside {
        reads[0].1.push(inputs.len());
        reads[1].1.push(inputs.len());
        inputs.push(steps("x"));
    }
    let function = |f: usize, name| {
        let all = reads[f].0.iter().chain(&reads[f].1).map(|&input| Read::Input { input, how: Access::AtAny });
        let state = if f == 0 { vec![Read::State] } else { vec![] };
        let mut writes = vec![Write::Output { port: f, how: Out::One }];
        writes.extend((f == 0).then_some(Write::State));
        FnDecl { reads: all.chain(state).collect(), writes, pure: f > 0 && shaped.pure, apis: vec!["native"], ..FnDecl::new(name, crate::Domain::Once) }
    };
    let mut functions = vec![function(0, "count"), function(1, "show")];
    functions.extend(shaped.too.then(|| function(2, "too")));
    let mut outputs = vec![num("n"), num("out")];
    outputs.extend(shaped.too.then(|| num("again")));
    Node {
        inputs,
        outputs,
        functions,
        knobs: vec![crate::KnobDecl { name: "by", default: Some(1.0), doc: "its step", ..crate::KnobDecl::NONE }],
        doc: "",
        ..Node::new(crate::instance_maker(move |k| Box::new(Counts { by: k.get("by") as u32, count: 0, reads: reads.clone(), log: log.clone() })))
    }
}

/// `pipeline` compiled, deterministic, with [`counts_apart`] so `shaped` as `counts`; and what
/// its functions did.
fn apart(shaped: Shaped, merge: crate::Merge, pipeline: &BuiltPipeline) -> (CompiledPipeline, Called) {
    let log = Called::default();
    let mut lib = knobbed();
    let c = counts_apart(shaped, &log);
    lib.nodes_mut().push(("counts", crate::node_maker(move || c.clone())));
    // `taking`, joined to what it reads as `with` by an ordinary edge.
    let beside = || Node { inputs: vec![Port::of::<u32>("in"), Port::of::<u32>("with")], ..node(true, num("out")) };
    lib.nodes_mut().push(("taking beside", crate::node_maker(beside)));
    let options = Options { deterministic: true, merge, ..Options::default() };
    (CompiledPipeline::compile_with(pipeline, &lib, options).unwrap_or_else(|e| panic!("{e:?}")), log)
}

/// What `function` gave so far, and what it read beside, a call each.
fn called(log: &Called, function: &str) -> (Vec<u32>, Vec<u32>) {
    log.lock().unwrap().iter().filter(|c| c.0 == function).map(|c| (c.1, c.2)).unzip()
}

fn asked(p: &mut CompiledPipeline, times: usize) -> Vec<Vec<u32>> {
    (0..times).map(|_| p.next_values().unwrap_or_else(|f| panic!("{f}")).iter().map(|v| v.words[0]).collect()).collect()
}

/// Two functions of one node instance run apart from its others and from each other: three
/// sections, the node instance one in each. One of them held, the other goes on with the node
/// instance; neither is called on an object that counted.
#[test]
fn two_functions_of_a_node_run_apart_each_at_its_own_pace() {
    let pipeline = built(|s| {
        let n = s.add(Planted::Counts).named("n");
        s.output(n.out("n")).named("n");
        s.output(n.out("out")).named("seen");
        s.output(n.out("again")).named("again");
    });
    let (mut p, log) = apart(Shaped { too: true, ..Shaped::default() }, crate::Merge::Off, &pipeline);
    assert_eq!(p.producers.len(), 3, "the node instance's own section and one for each function apart");
    let held = crate::asynchronous::Paused::new(&p.producers[2..]);
    let given = asked(&mut p, 5);
    assert_eq!(called(&log, "count").0, [1, 2, 3, 4, 5]);
    assert_eq!(called(&log, "show").0, [1001, 1002, 1003, 1004, 1005], "{given:?}");
    assert_eq!(called(&log, "too").0, [0u32; 0], "held: {given:?}");
    drop(held);
    let given = asked(&mut p, 2);
    assert_eq!(called(&log, "too").0, [1006, 1007], "{given:?}");
    assert_eq!(called(&log, "show").0.len(), 7);
    let on_others: Vec<u32> = ["show", "too"].iter().flat_map(|f| called(&log, f).1).collect();
    assert!(on_others.iter().all(|count| *count == 0), "called on objects that never counted: {on_others:?}");
}

/// A function that would run apart, whose output its node instance's others read by an ordinary
/// edge, is joined back to them: one part, the node instance whole in it on one object, its own
/// edge a late one.
#[test]
fn a_function_apart_joined_back_to_its_node_by_an_ordinary_edge_is_its_parts() {
    let pipeline = built(|s| {
        let n = s.add(Planted::Counts).named("n");
        n.read("back", n.out("out"));
        s.output(n.out("n")).named("n");
    });
    let (mut p, log) = apart(Shaped { back: true, ..Shaped::default() }, crate::Merge::Off, &pipeline);
    assert!(p.producers.is_empty(), "one part");
    assert_eq!(asked(&mut p, 3), [[1], [2], [3]]);
    // `show` runs first each run, on the count of the run before, on the object that counts.
    assert_eq!(called(&log, "show"), (vec![1000, 1001, 1002], vec![0, 1, 2]));
    assert_eq!(called(&log, "count"), (vec![1, 2, 3], vec![1000, 1001, 1002]));
}

/// An input read by a function apart and by its node instance's others reaches both. From an input
/// node, which is in every part reading it, the two stay apart and each is given what the caller
/// set, the edge shown once; from a node instance, whose every value both are to read of one run,
/// they are one part.
#[test]
fn an_input_read_by_a_function_apart_and_its_nodes_others_reaches_both() {
    let shaped = Shaped { beside: true, ..Shaped::default() };
    let fed = built(|s| {
        let n = s.add(Planted::Counts).named("n");
        n.read("x", s.input("Steps").named("k"));
        s.output(n.out("n")).named("n");
        s.output(n.out("out")).named("seen");
    });
    let (mut p, log) = apart(shaped, crate::Merge::Off, &fed);
    assert_eq!(p.producers.len(), 2);
    p.set_input("k", &crate::InputElement::of("Steps", &[]), vec![3, 4]).unwrap();
    let given = asked(&mut p, 4);
    assert_eq!(called(&log, "count").1, [7, 0, 0, 0], "the change reaches the node instance's others, once: {given:?}");
    let shown = called(&log, "show").0;
    assert_eq!(shown.iter().filter(|v| **v % 1000 > 6).count(), 1, "and the function apart, once: {shown:?}");
    assert!(called(&log, "show").1.iter().all(|count| *count == 0));
    let edges: Vec<&String> = p.edges().iter().map(|e| &e.edge).filter(|e| e.contains("n.x")).collect();
    assert_eq!(edges, ["k.value -> n.x"], "one edge of the pipeline, shown once");
    let made = built(|s| {
        let n = s.add(Planted::Counts).named("n");
        n.read("x", s.add(Planted::A).named("a").out("out"));
        s.output(n.out("n")).named("n");
        s.output(n.out("out")).named("seen");
    });
    let log = Called::default();
    let mut lib = folding(&Told::default(), &Told::default());
    let c = counts_apart(shaped, &log);
    lib.nodes_mut().push(("counts", crate::node_maker(move || c.clone())));
    let options = Options { deterministic: true, merge: crate::Merge::Off, ..Options::default() };
    let p = CompiledPipeline::compile_with(&made, &lib, options).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(p.producers.is_empty(), "both read each value of `a` in one run");
}

/// The edge by which a node instance reads its own output is one like any other: where its two
/// parts are provably in lockstep they are one, the node instance whole in it, the edge an ordinary
/// one, and each count is shown in the run that made it; with merging off they are two.
#[test]
fn a_nodes_own_edge_is_collapsed_where_its_parts_are_in_lockstep() {
    let pipeline = built(|s| {
        let n = s.add(Planted::Counts).named("n");
        let t = s.add(Planted::Taking).named("t");
        t.read("in", n.out("out")).asynchronous();
        s.output(t.out("out")).named("o");
    });
    let shaped = Shaped { pure: true, ..Shaped::default() };
    let own = |p: &CompiledPipeline| p.edges().iter().find(|e| e.edge == "n.n -> n.seen").and_then(|e| e.lockstep_said()).expect("said of the node instance's own edge");
    let (mut one, log) = apart(shaped, Options::default().merge, &pipeline);
    assert_eq!(one.producers.len(), 1, "{}", own(&one));
    assert!(own(&one).starts_with("in lockstep"), "{}", own(&one));
    asked(&mut one, 4);
    let (counts, shown) = (called(&log, "count").0, called(&log, "show"));
    assert!(counts.len() >= 3 && counts.len() == shown.0.len(), "{counts:?} {shown:?}");
    assert!(counts.iter().zip(&shown.0).all(|(n, out)| n + 1000 == *out), "each count shown in its run: {counts:?} {shown:?}");
    assert_eq!(shown.1, counts, "on the object that counts");
    let (mut two, log) = apart(shaped, crate::Merge::Off, &pipeline);
    assert_eq!(two.producers.len(), 2);
    assert!(own(&two).contains("the option `merge` is off"), "{}", own(&two));
    asked(&mut two, 4);
    let (counts, shown) = (called(&log, "count").0, called(&log, "show"));
    // The first may be of the empty value: the function ran before a count was there.
    assert!(shown.0.iter().all(|out| *out == 1000 || counts.contains(&(out - 1000))) && shown.1.iter().all(|count| *count == 0), "{counts:?} {shown:?}");
}

/// A knob set at run time reaches every part holding the node instance, and so does starting it
/// over: the section the node instance is of and that of a function apart, the caller's section
/// where that holds the one or the other.
#[test]
fn a_knob_set_at_run_time_reaches_every_part_holding_the_node() {
    // Which part is the caller's: none of the node instance's, that of its function apart, its own.
    for (outputs, producers) in [(&["n", "out"][..], 2), (&["out"], 1), (&[], 1)] {
        let pipeline = built(|s| {
            let n = s.add(Planted::Counts).named("n");
            outputs.iter().for_each(|o| _ = s.output(n.out(*o)).named(o));
            if outputs.is_empty() {
                let t = s.add(Planted::TakingBeside).named("t");
                t.read("in", n.out("out")).asynchronous();
                t.read("with", n.out("n"));
                s.output(t.out("out")).named("o");
            }
        });
        let (mut p, log) = apart(Shaped::default(), crate::Merge::Off, &pipeline);
        assert_eq!(p.producers.len(), producers, "{outputs:?}");
        asked(&mut p, 3);
        p.set_knob("n", "by", 3.0).unwrap_or_else(|e| panic!("{outputs:?}: {e}"));
        let before = (called(&log, "count").0.len(), called(&log, "show").0.len());
        asked(&mut p, 3);
        let (counts, shown) = (called(&log, "count").0[before.0..].to_vec(), called(&log, "show").0[before.1..].to_vec());
        assert!(!counts.is_empty() && counts.iter().all(|n| n % 3 == 0), "{outputs:?}: the node instance's others count by it: {counts:?}");
        assert!(!shown.is_empty() && shown.iter().all(|out| *out >= 3000), "{outputs:?}: the function apart shows by it: {shown:?}");
        assert!(p.set_knob("n", "no", 1.0).is_err());
        p.start_over("n").unwrap_or_else(|e| panic!("{outputs:?}: {e}"));
        let before = called(&log, "count").0.len();
        asked(&mut p, 2);
        assert_eq!(called(&log, "count").0[before..].first(), Some(&3), "{outputs:?}: started over");
    }
}

/// A pipeline compiled anew takes over a node instance two parts hold: its state goes on where it
/// was, and each part is the section it was (an observation made compiles every part anew).
#[test]
fn a_pipeline_compiled_anew_takes_over_a_node_two_parts_hold() {
    let pipeline = built(|s| {
        let n = s.add(Planted::Counts).named("n");
        let t = s.add(Planted::Taking).named("t");
        t.read("in", n.out("n")).asynchronous();
        s.output(t.out("out")).named("o");
        s.output(n.out("out")).named("seen");
    });
    let (mut p, log) = apart(Shaped::default(), crate::Merge::Off, &pipeline);
    let sections = p.producers.len();
    asked(&mut p, 3);
    let before = (called(&log, "count").0, called(&log, "show").0);
    p.observe(0, Some("watched")).unwrap();
    assert_eq!(p.producers.len(), sections);
    asked(&mut p, 3);
    let (counts, shown) = (called(&log, "count").0, called(&log, "show"));
    let (last, next) = (before.0.last().copied().unwrap(), counts[before.0.len()]);
    assert_eq!(next, last + 1, "the count goes on: {counts:?}");
    assert!(shown.0.len() > before.1.len() && shown.0.windows(2).all(|w| w[0] <= w[1]), "and so does what is shown of it: {shown:?}");
    assert!(shown.1.iter().all(|count| *count == 0), "on an object that never counted: {shown:?}");
}

/// The value of node instance `id`'s first output, shown, after one run (what nothing reads does
/// not run).
fn run(compiled_pipeline: impl FnOnce(&Pipeline), id: &str) -> u32 {
    let mut pipeline = built(compiled_pipeline);
    let instance = pipeline.instances.iter().find(|n| n.id == id).expect("the node instance");
    let first = lib().node(&instance.node).expect("known").outputs[0].name;
    pipeline.outputs.push(("shown".into(), End { instance: id.into(), port: first.into() }));
    let mut p = CompiledPipeline::compile(&pipeline, &lib()).unwrap_or_else(|e| panic!("{e:?}"));
    p.next_values().unwrap();
    let n = p.plan.instances.iter().position(|n| n.id == id).unwrap();
    let slot = p.plan.instances[n].slots[0];
    *p.slots[slot]
        .native
        .as_ref()
        .unwrap()
        .downcast_ref()
        .unwrap()
}

/// A source `x` feeding the ports `ports` of a sum `s`.
fn fed_sum<'s>(s: &'s Pipeline, ports: &[&'static str]) -> (NodeInstance<'s>, NodeInstance<'s>) {
    let (x, sum) = (s.add(Planted::Source).named("x"), s.add(Planted::Sum).named("s"));
    for port in ports {
        sum.read(*port, x.out("out"));
    }
    (x, sum)
}

#[test]
fn a_node_needs_only_the_inputs_it_says_it_needs() {
    assert_eq!(run(|s| { fed_sum(s, &["a"]); }, "s"), 1);
    assert_eq!(run(|s| { fed_sum(s, &["b"]); }, "s"), 1);
    let both = |s: &Pipeline| {
        let (_, sum) = fed_sum(s, &["a"]);
        let y = s.add(Planted::Source).named("y");
        sum.read("b", y.out("out"));
        sum.read("bias", y.out("out"));
    };
    assert_eq!(run(both, "s"), 3);
    assert_eq!(
        reasons(|s| { fed_sum(s, &["bias"]); }),
        [(Why::MissingInput, "s")]
    );
}

#[test]
fn a_chain_runs_in_dependency_order_whatever_the_file_order() {
    let p = compile(|s: &Pipeline| {
        let b = s.add(Planted::Double).named("b");
        let a = s.add(Planted::Source).named("a");
        b.read("in", a.out("out"));
        s.output(b.out("out")).named("o");
    }).unwrap();
    assert_eq!(p.schedule, vec![(1, 0), (0, 0)]);
}

/// Seeds `s`, halved by `h`, whose done are counted by `c`.
fn halved(s: &Pipeline) -> (NodeInstance<'_>, NodeInstance<'_>, NodeInstance<'_>) {
    halved_at(s, "in")
}

/// [`halved`], the seeds being what `h`'s input starts as: it is still to be bound.
fn begun(s: &Pipeline) -> (NodeInstance<'_>, NodeInstance<'_>, NodeInstance<'_>) {
    halved_at(s, "first")
}

fn halved_at<'s>(s: &'s Pipeline, port: &'static str) -> (NodeInstance<'s>, NodeInstance<'s>, NodeInstance<'s>) {
    let (seeds, h, c) = (s.add(Planted::Seeds).named("s"), s.add(Planted::Halve).named("h"), s.add(Planted::Count).named("c"));
    h.read(port, seeds.out("out"));
    c.read("in", h.out("done"));
    (seeds, h, c)
}

#[test]
fn an_iterated_edge_runs_its_cycle_in_rounds_until_it_carries_nothing() {
    let rounds = |s: &Pipeline| {
        let (_, h, _) = begun(s);
        h.read("in", h.out("next")).iterated();
    };
    // 5 and 3 split down to ones: eight, gathered over the rounds.
    assert_eq!(run(rounds, "c"), 8);
    // Without the iterated edge, one round: nothing is done yet.
    assert_eq!(run(|s| { halved(s); }, "c"), 0);
    // Read after the rounds, the fed value joins them too (the last round's is empty).
    let fed = |s: &Pipeline| {
        let (_, h, _) = begun(s);
        h.read("in", h.out("next")).iterated();
        s.add(Planted::Count).named("d").read("in", h.out("next"));
    };
    assert_eq!(run(fed, "d"), 4 + 6 + 2);
    assert_eq!(
        reasons(|s: &Pipeline| {
            let h = s.add(Planted::Halve).named("h");
            let c = s.add(Planted::Count).named("c");
            c.read("in", h.out("done"));
            h.read("in", h.out("next")).iterated();
        }),
        [(Why::MissingInput, "h.next -> h.in")]
    );
    let r = reasons(|s| {
        let h = begun(s).1;
        h.read("in", s.add(Planted::Seeds).named("t").out("out")).iterated();
    });
    assert_eq!(r, [(Why::TypeMismatch, "t.out -> h.in")]);
    // The only way back is a late edge: the iterated edge closes no cycle of the run.
    let late = |s: &Pipeline| {
        let s_2 = s.add(Planted::Seeds).named("s");
        let t = s.add(Planted::Halve).named("t");
        let h = s.add(Planted::Halve).named("h");
        t.read("first", s_2.out("out"));
        h.read("in", t.out("next")).late();
        t.read("in", h.out("next")).iterated();
    };
    let r = reasons(late);
    assert_eq!(r, [(Why::TypeMismatch, "h.next -> t.in")]);
    // (That an iterated edge carries items is refused of a planted type that states a start:
    // `an_iterated_edge_of_other_than_items_is_a_type_mismatch`.)
    let r = reasons(|s: &Pipeline| {
        let b = s.add(Planted::Double).named("b");
        b.read("in", b.out("out")).iterated();
    });
    assert_eq!(r, [(Why::TypeMismatch, "b.out -> b.in")]);
}

/// Whatever the timings of the two, a second edge into an input is refused, naming the first.
#[test]
fn a_second_edge_into_an_input_is_refused_naming_both() {
    let marks: [fn(crate::pipeline::Edge<'_>); 3] = [|_| {}, |e| _ = e.late(), |e| _ = e.iterated()];
    for first in marks {
        for second in marks {
            let r = reasons(|s| {
                let (seeds, h, _) = begun(s);
                first(h.read("in", seeds.out("out")));
                second(h.read("in", h.out("next")));
            });
            assert_eq!(r, [(Why::Twice, "h.next -> h.in")]);
            assert!(r[0].reason.contains("`s.out -> h.in`"), "{}", r[0]);
        }
    }
}

/// That nothing reads an output is found by the compiler, of the pipeline: no node states it.
#[test]
fn a_node_stating_an_output_unread_is_refused() {
    let mut c = node(false, num("out"));
    c.functions[0].writes.push(Write::Unread { port: 0, how: Out::One });
    let e = check_declaration(&c, &lib()).expect_err("refused");
    assert_eq!(e, "`f` states an output unread, which the compiler alone finds");
}

#[test]
fn a_scatter_its_api_runs_several_times_per_call_writes_nothing_but_scatters() {
    const FOUR: crate::Shape = crate::Shape::new("four", |_| [4, 1]);
    // A planted API running a unique scatter's function several times per call.
    let mut lib = lib();
    let mut twice = lib.apis().iter().find(|(n, _)| *n == "text").expect("text").1.clone();
    twice.facts.repeats = &[crate::Combine::Unique];
    lib.apis_mut().push(("twice", twice));
    let instance = |apis: Vec<&'static str>, beside: Option<Write>| {
        let mut writes = vec![Write::Output { port: 0, how: Out::Scatter(crate::Combine::Unique) }];
        writes.extend(beside);
        let mut c = node(false, set_port("grid").sized(crate::Extent { input: 0, shape: &FOUR }));
        c.inputs = vec![set_port("in")];
        if matches!(beside, Some(Write::Output { .. })) {
            c.outputs.push(Port::of::<u32>("one"));
        }
        c.functions[0].reads = vec![Read::Input { input: 0, how: Access::AtAny }];
        c.functions[0].writes = writes;
        c.functions[0].apis = apis;
        c
    };
    let one = Some(Write::Output { port: 1, how: Out::One });
    let e = check_declaration(&instance(vec!["native", "twice"], one), &lib).expect_err("refused");
    assert_eq!(
        e,
        "`f` scatters into `grid` with Unique in `twice`, which runs such a function several times per call, so it writes nothing but scatters; it writes output `one` too"
    );
    let e = check_declaration(&instance(vec!["twice"], Some(Write::State)), &lib).expect_err("refused");
    assert!(e.ends_with("it writes its state too"), "{e}");
    // Beside other writes in an API running it once per call, or alone in one repeating it:
    // valid.
    assert_eq!(check_declaration(&instance(vec!["native", "text"], one), &lib), Ok(()));
    assert_eq!(check_declaration(&instance(vec!["twice"], None), &lib), Ok(()));
}

#[test]
fn only_a_once_function_writing_only_state_chooses_among_samplings() {
    let lib = lib();
    let with = |domain, writes: Vec<Write>, spread| {
        let mut c = node(false, Port::of::<u32>("out"));
        c.functions.push(FnDecl {
            reads: vec![Read::State],
            writes,
            apis: vec!["native"],
            chooses: Some(crate::Samplings { spread }),
            pure: false,
            ..FnDecl::new("advance", domain)
        });
        check_declaration(&c, &lib)
    };
    let once = crate::Domain::Once;
    assert_eq!(with(once, vec![Write::State], 0.01), Ok(()));
    let open = crate::Domain::Open;
    for refused in [with(open, vec![Write::State], 0.0), with(once, vec![], 0.0), with(once, vec![Write::State], 1.5)] {
        let e = refused.expect_err("refused");
        assert!(e.starts_with("mismatch of facts: `advance` states that its state only chooses"), "{e}");
    }
}

/// A node instance whose code asks for a feature none of its node's ports declares is refused,
/// naming the node instance and the feature; one whose node declares it is made.
#[test]
fn a_feature_no_port_declares_is_refused_by_name() {
    let with = |node: Planted| {
        compile(|s: &Pipeline| {
            let a = s.add(Planted::Source).named("a");
            s.add(node).named("b").read("in", a.out("out"));
        })
    };
    let e = with(Planted::AsksUndeclared).err().expect("refused");
    assert_eq!(e, [(Why::Part, "b")]);
    assert!(e[0].reason.contains("`planted_feature`") && e[0].reason.contains("`only_with`"), "{e:?}");
    with(Planted::AsksDeclared).unwrap_or_else(|e| panic!("{e:?}"));
}

/// The features used by what is shown, by view: one on for a node instance the value shown is made
/// through, though its output carries nothing on and says so of no feature; one read as a part of
/// the view; one held by the view itself, shown as it enters or passed on. Not used: one no node
/// instance on the way declares, one of a view that does not feed what is shown, one not requested.
/// A pipeline whose features are refused, a node not known and an output there is none of
/// tell nothing.
#[test]
fn the_features_used_are_those_on_for_what_feeds_the_values_shown() {
    const LIT: crate::Feature = crate::Feature { name: "lit", doc: "", concerns: &[] };
    let mut lib = lib();
    let declares = || Node { inputs: vec![look(), Port::of::<u32>("extra").optional().only_with(LIT)], ..node(true, num("out")) };
    let reads = || Node { inputs: vec![look().reads("lit")], ..node(true, num("out")) };
    let passes = || node(true, look().carries(crate::PortRole::of("view")));
    let passes = move || Node { inputs: vec![look()], ..passes() };
    let gives = || Node { inputs: vec![look()], ..node(true, num("out").only_with(LIT)) };
    lib.nodes_mut().push(("declares", crate::node_maker(declares)));
    lib.nodes_mut().push(("reads", crate::node_maker(reads)));
    lib.nodes_mut().push(("passes", crate::node_maker(passes)));
    lib.nodes_mut().push(("gives", crate::node_maker(gives)));
    let of = |lit: f64, more: &dyn Fn(&Pipeline)| {
        built(|s| {
            let v = s.input("Look").named("v").field("lit", lit);
            let w = s.input("Look").named("w").field("lit", 1.0);
            let on = |node: Planted, name: &str, view| {
                let n = s.add(node).named(name);
                n.read("view", view);
                n
            };
            let through = s.add(Planted::Double).named("through");
            through.read("in", on(Planted::Declares, "a", v).out("out"));
            on(Planted::Viewed, "beside", v);
            on(Planted::Declares, "other", w);
            on(Planted::Reads, "part", v);
            on(Planted::Passes, "passed", v);
            more(s);
        })
    };
    let used = |g: &BuiltPipeline, shown: &[(&str, &str)]| {
        let shown: Vec<End> = shown.iter().map(|&(instance, port)| End { instance: instance.into(), port: port.into() }).collect();
        crate::features::used(g, &lib, &shown)
    };
    let (v, w) = (("v".to_string(), "lit"), ("w".to_string(), "lit"));
    let g = of(1.0, &|_| {});
    let supported = crate::features::apply(&{
        let mut g = g.clone();
        g.outputs.push(("o".into(), End { instance: "through".into(), port: "out".into() }));
        g
    }, &lib).unwrap().1;
    assert!(supported[0].supported.is_empty(), "the output says it supports it: {supported:?}");
    for (shown, uses) in [
        (&[][..], vec![]),
        (&[("through", "out")], vec![v.clone()]),
        (&[("beside", "out")], vec![]),
        (&[("other", "out")], vec![w.clone()]),
        (&[("other", "out"), ("beside", "out"), ("through", "out")], vec![v.clone(), w.clone()]),
        (&[("part", "out")], vec![v.clone()]),
        (&[("passed", "view")], vec![v.clone()]),
        (&[("v", crate::pipeline::INPUT_PORT)], vec![v.clone()]),
    ] {
        assert_eq!(used(&g, shown), Some(uses), "{shown:?}");
    }
    let off = of(0.0, &|_| {});
    assert_eq!(used(&off, &[("through", "out"), ("part", "out"), ("passed", "view")]), Some(vec![]), "not requested");
    assert_eq!(used(&g, &[("through", "nothing")]), None);
    let unknown = of(1.0, &|s| {
        s.add(of_another_library()).named("unknown");
    });
    assert_eq!(used(&unknown, &[("unknown", "out")]), None);
    let refused = of(0.0, &|s| {
        let gives = s.add(Planted::Gives).named("gives");
        gives.read("view", s.input("Look").named("x"));
        s.add(Planted::Double).named("reader").read("in", gives.out("out"));
    });
    assert_eq!(used(&refused, &[("beside", "out")]), None);
}

#[test]
fn invalid_pipelines_say_why_where() {
    let r = reasons(|s: &Pipeline| {
        let a = s.add(Planted::Other).named("a");
        let b = s.add(Planted::Double).named("b");
        b.read("in", a.out("out"));
    });
    assert_eq!(r, [(Why::TypeMismatch, "a.out -> b.in")]);
    let r = reasons(|s: &Pipeline| {
        let a = s.add(Planted::Source).named("a");
        s.add(Planted::Double).named("b").read("in", a.out("nothing"));
    });
    assert_eq!(r, [(Why::Unknown, "a.nothing")]);
    // Into no input, the one it needs is not connected: both are so.
    let r = reasons(|s: &Pipeline| {
        let a = s.add(Planted::Source).named("a");
        s.add(Planted::Double).named("b").read("nothing", a.out("out"));
    });
    assert_eq!(r, [(Why::Unknown, "b.nothing"), (Why::MissingInput, "b")]);
    assert_eq!(
        reasons(|s: &Pipeline| {
            s.add(Planted::Double).named("b");
        }),
        [(Why::MissingInput, "b")]
    );
    assert_eq!(
        reasons(|s: &Pipeline| {
            s.add(Planted::Source).named("a").knob("k", 1);
        }),
        [(Why::Unknown, "a")]
    );
    assert_eq!(
        reasons(|s: &Pipeline| {
            s.add(of_another_library()).named("a");
        }),
        [(Why::Unknown, "a")]
    );
    let r =
        reasons(|s: &Pipeline| {
            let a = s.add(Planted::Double).named("a");
            let b = s.add(Planted::Double).named("b");
            b.read("in", a.out("out"));
            a.read("in", b.out("out"));
        });
    assert_eq!(r, [(Why::Cycle, "a.f, b.f")]);
    let r = reasons(|s: &Pipeline| {
        let a = s.add(Planted::Bare).named("a");
        let b = s.add(Planted::Double).named("b");
        b.read("in", a.out("out")).gate(Gate::default().knob("latency", 0));
    });
    assert_eq!(r, [(Why::TypeMismatch, "a.out -> b.in")]);
    let r = reasons(|s: &Pipeline| {
        let a = s.add(Planted::Bare).named("a");
        s.output(a.out("out")).named("shown");
    });
    assert_eq!(r, [(Why::TypeMismatch, "a.out")]);
    // So too where the API holds words: one reason for one fault.
    let r = reasons(|s: &Pipeline| {
        let k = s.unit(&["dev"]).named("k");
        let a = s.add(Planted::TextSource).named("a").within(k);
        s.output(a.out("out")).named("shown");
    });
    assert_eq!(r, [(Why::TypeMismatch, "a.out")]);
}

#[test]
fn devices_apis_and_units_are_chosen_or_refused_generically() {
    // The default unit lives on the host's device, whose only API is `native`.
    assert_eq!(run(|s: &Pipeline| {
        s.add(Planted::Source).named("a").api("native");
    }, "a"), 1);
    // An API is refused only for want of a device of the unit supporting it.
    assert_eq!(
        reasons(|s: &Pipeline| {
            s.add(Planted::Source).named("a").api("text");
        }),
        [(Why::Placement, "a")]
    );
    // On a device supporting it, what is missing is the node's code.
    assert_eq!(
        reasons(|s: &Pipeline| {
            let k = s.unit(&["dev"]).named("k");
            s.output(s.add(Planted::Source).named("a").within(k).out("out")).named("shown");
        }),
        [(Why::Unfit, "a.f")]
    );
    // A unit of two devices: the API decides the device where only one supports it.
    let both = |on: &'static [&'static str]| {
        move |s: &Pipeline| {
            let k = s.unit(&["host", "dev"]).named("k");
            s.output(s.add(Planted::Source).named("a").within(k).on(on).out("out")).named("read");
        }
    };
    assert_eq!(run(both(&[]), "a"), 1);
    assert_eq!(run(both(&["host"]), "a"), 1);
    assert_eq!(
        reasons(both(&["dev"])),
        [(Why::Unfit, "a.f")]
    );
    // Splitting across devices: only per-index work over a grid without state splits.
    assert_eq!(
        reasons(both(&["host", "dev"])),
        [(Why::Unfit, "a")]
    );
    assert_eq!(
        reasons(both(&["host", "host"])),
        [(Why::Twice, "a")]
    );
    assert_eq!(
        reasons(|s: &Pipeline| {
            s.unit(&["elsewhere"]).named("k");
        }),
        [(Why::Unknown, "k")]
    );
}

/// What nothing reads is not asked whether it can run where it stands: a node instance with no code
/// there, or split where it cannot be, is refused once an output takes what it makes, itself or
/// through another node instance, also while that output is not asked for.
#[test]
fn what_nothing_reads_is_not_refused_for_where_it_stands() {
    let mut lib = lib();
    let apart = crate::ApiDecl { reaches: || vec![crate::Reach { device: "dev", host: false }], ..lib.apis()[1].1.clone() };
    lib.apis_mut().push(("apart", apart));
    // Per way to stand: the node instance's devices, those it names, and why it cannot.
    let ways: [(&[&str], &[&str], &str); 2] = [
        (&["dev"], &[], "`source` has code in none of the APIs of its unit's devices"),
        (&["host", "dev"], &["host", "dev"], "is split across devices, and `f` is not a function over a grid"),
    ];
    for (devices, on, why) in ways {
        let made = |shown: Option<&str>| {
            let g = built(|s: &Pipeline| {
                let k = s.unit(devices).named("k");
                let here = s.add(Planted::Source).named("here");
                let there = s.add(Planted::Source).named("there").within(k).on(on);
                let after = s.add(Planted::Double).named("after");
                after.read("in", there.out("out"));
                s.output(here.out("out")).named("here");
                match shown {
                    Some("there") => s.output(there.out("out")).named("shown"),
                    Some(_) => s.output(after.out("out")).named("shown"),
                    None => return,
                };
            });
            CompiledPipeline::compile(&g, &lib)
        };
        let mut p = made(None).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(p.next_values().unwrap()[0].words[..], [1], "{why}");
        for shown in ["there", "after"] {
            let e = made(Some(shown)).err().expect("refused");
            assert!(e.iter().any(|e| *e == (Why::Unfit, "there")), "{why}, {shown}: {e:?}");
        }
    }
}

#[test]
fn the_time_of_each_function_is_measured_when_asked_and_only_then() {
    let pipeline = built(|s| {
        let x = s.add(Planted::Source).named("x");
        let (h, l) = (s.add(Planted::Slow).named("h"), s.add(Planted::Double).named("l"));
        h.read("in", x.out("out"));
        l.read("in", x.out("out"));
        s.output(h.out("out")).named("h");
        s.output(l.out("out")).named("l");
    });
    let mut off = CompiledPipeline::compile(&pipeline, &lib()).unwrap();
    off.next_values().unwrap();
    assert!(off.times().is_empty() && crate::Status::of(&off).instance_times().is_empty());
    let on = Options { time_functions: true, ..Options::default() };
    let mut p = CompiledPipeline::compile_with(&pipeline, &lib(), on).unwrap();
    let start = std::time::Instant::now();
    p.next_values().unwrap();
    let whole = start.elapsed();
    let times = p.times();
    let names: Vec<&str> = times.iter().map(|t| t.0.as_str()).collect();
    assert_eq!(names, p.ran(), "every function run, once each");
    let instances = crate::Status::of(&p).instance_times();
    let took = |id: &str| instances.iter().find(|n| n.0 == id).map(|n| n.1).unwrap();
    assert!(instances.iter().all(|n| n.1.unmeasured == 0), "{instances:?}");
    assert!(took("h").took >= std::time::Duration::from_millis(30), "{instances:?}");
    assert!(took("h").took > took("l").took * 10, "{instances:?}");
    let sum: std::time::Duration = instances.iter().map(|n| n.1.took).sum();
    assert!(sum <= whole, "{sum:?} of a run of {whole:?}");
}

/// A shot taking a run with the times measured: its parts outside the functions are named and
/// timed, and they with the functions' times fit in the shot's own; off, none of them.
#[test]
fn the_parts_of_a_shot_are_measured_when_asked_and_only_then() {
    let pipeline = built(|s| {
        let x = s.add(Planted::Source).named("x");
        let h = s.add(Planted::Slow).named("h");
        h.read("in", x.out("out"));
    });
    let mut off = CompiledPipeline::compile(&pipeline, &lib()).unwrap();
    crate::renderer::shoot(&mut off, vec![], vec![], true);
    assert!(off.parts().is_empty() && off.shot_time().is_none());
    let on = Options { time_functions: true, ..Options::default() };
    let mut p = CompiledPipeline::compile_with(&pipeline, &lib(), on).unwrap();
    crate::renderer::shoot(&mut p, vec![], vec![], true);
    let parts = p.parts();
    let names: Vec<&str> = parts.iter().map(|t| t.0.as_str()).collect();
    for part in ["set knobs and inputs", "feed the producers", "read the outputs back"] {
        assert!(names.contains(&part), "{names:?}");
    }
    let shot = p.shot_time().unwrap();
    let functions: std::time::Duration = p.times().iter().filter_map(|t| t.1).sum();
    let outside: std::time::Duration = parts.iter().map(|t| t.1).sum();
    assert!(functions + outside <= shot, "{functions:?} + {outside:?} of a shot of {shot:?}");
}

/// A node instance keeping the value it gave owns it alone when it is called again, unless a reader
/// keeps it too.
#[test]
fn a_value_given_is_let_go_before_its_writer_is_called_again() {
    for (reader, held) in [(Planted::ReadsList, 0), (Planted::KeepsList, 3)] {
        let pipeline = built(|s| {
            let list = s.add(Planted::Grow).named("g");
            let read = s.add(reader).named("r");
            read.read("in", list.out("out"));
            s.output(read.out("out")).named("o");
        });
        let mut p = CompiledPipeline::compile(&running_all(&pipeline), &lib()).unwrap();
        let last = (0..4).map(|_| p.next_values().unwrap().remove(0).words).last();
        assert_eq!(last.unwrap()[..], [held], "{reader:?}");
    }
}

/// An output nothing wrote since it was last read is not read back again: a run in which no
/// function ran reads none and hands the reader the very words it got before (the same shared
/// buffer, no word copied); a run whose writers ran reads them, copying each word once, and
/// with [`SKIP_UNCHANGED`] off every run does.
#[test]
fn an_output_nothing_wrote_since_it_was_read_is_not_read_again() {
    let pipeline = built(|s| {
        let s_2 = s.add(Planted::Seeds).named("s");
        s.output(s_2.out("out")).named("o");
    });
    let mut p = CompiledPipeline::compile(&pipeline, &lib()).unwrap();
    let first = p.next_values().unwrap();
    assert_eq!((p.ran().len(), p.outputs_read()), (1, 1));
    assert!(!first[0].words.is_empty());
    assert_eq!(p.words_copied(), first[0].words.len());
    for _ in 0..3 {
        let again = p.next_values().unwrap();
        assert_eq!(again, first);
        assert!(std::sync::Arc::ptr_eq(&again[0].words, &first[0].words));
        assert_eq!((p.ran().len(), p.outputs_read(), p.words_copied()), (0, 0, 0));
        let stored = p.next_stored().unwrap();
        let words: Vec<_> = stored.iter().map(|o| (&o.0, &o.1)).collect();
        assert_eq!(words, vec![(&first[0].name, &first[0].words)]);
        assert!(std::sync::Arc::ptr_eq(&stored[0].1, &first[0].words));
        assert_eq!((p.outputs_read(), p.words_copied()), (0, 0));
    }
    let mut p = CompiledPipeline::compile(&running_all(&pipeline), &lib()).unwrap();
    for _ in 0..3 {
        assert_eq!(p.next_values().unwrap(), first);
        assert_eq!((p.ran().len(), p.outputs_read()), (1, 1));
        assert_eq!(p.words_copied(), first[0].words.len());
    }
}

/// [`SKIP_UNCHANGED`] off, nothing is counted or marked for it, from the next run on; what was
/// read before counts begun anew is not taken for a run's of theirs. On at any view is
/// enough; a value but 0 and 1 is refused, set and stated, and so is a knob of its name at no view.
#[test]
fn what_did_not_change_is_skipped_while_the_knob_is_on_at_a_view() {
    let pipeline = built(|s| {
        s.output(s.add(Planted::Dial).named("a").out("out")).named("o");
    });
    let run = |p: &mut CompiledPipeline| (p.next_values().unwrap().remove(0).words[0], p.ran().len(), p.unchanged.counts());
    let mut p = CompiledPipeline::compile(&running_all(&pipeline), &lib()).unwrap();
    for _ in 0..3 {
        assert_eq!(run(&mut p), (1, 1, false));
    }
    p.set_knob("v", SKIP_UNCHANGED.name, 1.0).unwrap();
    assert_eq!(run(&mut p), (1, 1, true), "the first run runs everything");
    assert_eq!(run(&mut p), (1, 0, true));
    p.set_knob("v", SKIP_UNCHANGED.name, 0.0).unwrap();
    assert_eq!(run(&mut p), (1, 1, false));
    // Read at the first count of the one before; not asked for while a run changes it.
    p.set_knob("v", SKIP_UNCHANGED.name, 1.0).unwrap();
    assert_eq!(run(&mut p), (1, 1, true));
    p.set_knob("v", SKIP_UNCHANGED.name, 0.0).unwrap();
    p.want_outputs(Some(&[])).unwrap();
    p.next_values().unwrap();
    p.set_knob("a", "k", 4.0).unwrap();
    p.set_knob("v", SKIP_UNCHANGED.name, 1.0).unwrap();
    p.next_values().unwrap();
    p.want_outputs(None).unwrap();
    assert_eq!(run(&mut p), (5, 0, true), "the words the last run left");
    let mut two = running_all(&pipeline);
    two.inputs.push(crate::pipeline::InputSpec { name: "w".into(), ..asking_view(1.0) });
    let mut p = CompiledPipeline::compile(&two, &lib()).unwrap();
    assert!(run(&mut p).2);
    p.set_knob("w", SKIP_UNCHANGED.name, 0.0).unwrap();
    assert!(!run(&mut p).2);
    assert!(p.set_knob("w", SKIP_UNCHANGED.name, 0.5).unwrap_err().contains("not 0.5"));
    assert!(p.set_knob("a", SKIP_UNCHANGED.name, 0.0).is_err());
    let mut wrong = pipeline.clone();
    wrong.inputs.push(asking_view(2.0));
    let e = CompiledPipeline::compile(&wrong, &lib()).err().expect("refused");
    assert_eq!(e, [(Why::Value, "v")]);
}

/// A planted set of changes, each a number to add.
struct Steps(Vec<u32>);

fn steps(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Steps>().expect("steps").0.clone();
    let stored = crate::Stored::new(1, upload, |w, _, _| Box::new(Steps(w.to_vec())));
    Port::of::<Steps>(name).stored(stored).changes(crate::end_to_end)
}

/// The changes a test tells a source to give.
type Told = std::sync::Arc<std::sync::Mutex<Vec<u32>>>;

/// Gives the changes it is told, at each of its runs.
struct Tells(Told);
impl DynInstance for Tells {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.put(0, Steps(self.0.lock().unwrap().clone()));
    }
}

/// Adds the changes it reads to its state and gives the sum, its input `base` added where it has
/// one; its second function adds 100.
struct Folds(u32);
impl DynInstance for Folds {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 1 {
            self.0 += 100;
            return;
        }
        self.0 += io.input::<Steps>(0).0.iter().sum::<u32>();
        let base = if io.inputs.len() > 1 { *io.input::<u32>(1) } else { 0 };
        io.put(0, self.0 + base);
    }
}

/// Keeps the changes it reads and hands them on, all of them to who begins over.
struct HandsOn(Vec<u32>);
impl DynInstance for HandsOn {
    fn call(&mut self, _: usize, io: &mut Io) {
        if io.anew().is() {
            return io.put(0, Steps(self.0.clone()));
        }
        let all = io.input::<Steps>(0).0.clone();
        self.0.extend(&all);
        io.put(0, Steps(all));
    }
}

/// The sources `a` and `b`, telling what is told, and the functions folding changes.
fn folding(a: &Told, b: &Told) -> Library {
    let once = |name, reads: Vec<Read>, writes: Vec<Write>| FnDecl { reads, writes, apis: vec!["native"], ..FnDecl::new(name, crate::Domain::Once) };
    let read = |input| Read::Input { input, how: Access::AtAny };
    let one = Write::Output { port: 0, how: Out::One };
    let tells = |told: &Told| {
        let told = told.clone();
        Node {
            outputs: vec![steps("out")],
            functions: vec![FnDecl { pure: false, ..once("tell", vec![], vec![one]) }],
            doc: "",
            ..Node::new(crate::instance_maker(move |_| Box::new(Tells(told.clone()))))
        }
    };
    let folds = Node {
        inputs: vec![steps("changes")],
        outputs: vec![num("out")],
        functions: vec![once("fold", vec![read(0), Read::State], vec![Write::State, one])],
        doc: "",
        ..Node::new(crate::instance_maker(|_| Box::new(Folds(0))))
    };
    let mut beside = folds.clone();
    beside.inputs.push(Port::of::<u32>("base"));
    beside.functions[0].reads.push(read(1));
    let mut poked = folds.clone();
    poked.functions.push(FnDecl { pure: false, ..once("poke", vec![], vec![Write::State]) });
    let mut regardless = folds.clone();
    regardless.functions[0].pure = false;
    let mut hands_on = Node { outputs: vec![steps("out")], new: crate::instance_maker(|_| Box::new(HandsOn(vec![]))), ..folds.clone() };
    hands_on.functions[0].anew = true;
    let all = [("a", tells(a)), ("b", tells(b)), ("folds", folds), ("beside", beside), ("poked", poked), ("regardless", regardless), ("hands_on", hands_on), ("viewed", viewed())];
    let made = all.into_iter().map(|(name, c)| (name, crate::node_maker(move || c.clone()))).collect();
    Library::new(made, vec![], apis())
}

/// A change set at an input node is received by one run: left standing, it is folded by no
/// second, whether what did not change is skipped or every function runs each time.
#[test]
fn a_change_set_once_is_received_once() {
    let pipeline = built(|s| {
        let folds = s.add(Planted::Folds).named("folds");
        folds.read("changes", s.input("Steps").named("k"));
        s.output(folds.out("out")).named("sum");
    });
    let lib = folding(&Told::default(), &Told::default());
    let element = crate::InputElement::of("Steps", &[]);
    for g in [pipeline.clone(), running_all(&pipeline)] {
        let mut p = CompiledPipeline::compile(&g, &lib).unwrap();
        p.set_input("k", &element, vec![1, 2]).unwrap();
        let sums: Vec<u32> = (0..3).map(|_| p.next_values().unwrap()[0].words[0]).collect();
        assert_eq!(sums, [3, 3, 3]);
        p.set_input("k", &element, vec![4]).unwrap();
        assert_eq!(p.next_values().unwrap()[0].words[0], 7);
    }
}

/// Changes set one after another before a run are all received by it, oldest first and each
/// once, a field set between them of the one before; the value given whole once the input was
/// named as filling a state begun again replaces what waits, and those set after it join it.
#[test]
fn changes_set_before_a_run_are_all_received_by_it() {
    let pipeline = built(|s| {
        let folds = s.add(Planted::HandsOn).named("folds");
        folds.read("changes", s.input("Steps").named("k"));
        s.output(folds.out("out")).named("steps");
    });
    let lib = folding(&Told::default(), &Told::default());
    let element = crate::InputElement::of("Steps", &[]);
    for g in [pipeline.clone(), running_all(&pipeline)] {
        let mut p = CompiledPipeline::compile(&g, &lib).unwrap();
        let received = |p: &mut CompiledPipeline, set: &[&[u32]]| {
            set.iter().for_each(|v| p.set_input("k", &element, v.to_vec()).unwrap());
            p.next_values().unwrap()[0].words.to_vec()
        };
        assert_eq!(received(&mut p, &[&[1], &[2, 3], &[], &[4]]), [1, 2, 3, 4]);
        assert_eq!(received(&mut p, &[]), []);
        assert_eq!(received(&mut p, &[&[5]]), [5]);
        // More than are kept apart.
        let many: Vec<Vec<u32>> = (0..5).map(|k| vec![k; crate::PILE_FLOOR]).collect();
        assert_eq!(received(&mut p, &many.iter().map(|v| &v[..]).collect::<Vec<_>>()), many.concat());
        p.set_input("k", &element, vec![6]).unwrap();
        p.start_over("folds").unwrap();
        p.set_input("k", &element, vec![7]).unwrap();
        assert_eq!(p.restarted(), ["k"]);
        assert_eq!(received(&mut p, &[&[6, 7], &[8]]), [6, 7, 8]);
        // What is kept for a pipeline made anew is what this one received last.
        assert_eq!(p.inputs_set()[0].words.as_ref().unwrap().1.one()[..], [6, 7, 8]);
    }
}

/// A pure function folding changes into its state runs in no run in which every change it reads
/// is empty and nothing else it reads differs, its output kept: its changes' source runs each
/// time all the same. It runs where another input was written or another function wrote its
/// state, each time where it states itself not pure or gives changes itself (none is given
/// twice), and at the next change.
#[test]
fn an_empty_change_runs_no_function_folding_changes() {
    let (a, b) = (Told::default(), Told::default());
    let pipeline = built(|s| {
        let (a, b) = (s.add(Planted::A).named("a"), s.add(Planted::B).named("b"));
        let fold = |node: Planted, id: &str, from: &NodeInstance| {
            let n = s.add(node).named(id);
            n.read("changes", from.out("out"));
            s.output(n.out("out")).named(id);
            n
        };
        let base = fold(Planted::Folds, "base", &b);
        fold(Planted::Folds, "folds", &a);
        fold(Planted::Beside, "beside", &a).read("base", base.out("out"));
        fold(Planted::Poked, "poked", &a);
        fold(Planted::Regardless, "regardless", &a);
        fold(Planted::Folds, "after", &fold(Planted::HandsOn, "hands_on", &a));
    });
    let tell = |p: &mut CompiledPipeline, to_a: &[u32], to_b: &[u32]| {
        (*a.lock().unwrap(), *b.lock().unwrap()) = (to_a.to_vec(), to_b.to_vec());
        let out = p.next_values().unwrap();
        let of = |name: &str| out.iter().find(|o| o.name == name).expect("an output").words.to_vec();
        let sums = ["folds", "base", "beside", "after"].map(|name| of(name)[0]);
        let mut ran: Vec<String> = p.ran().into_iter().filter(|f| !f.ends_with(".tell")).collect();
        ran.sort();
        (sums, of("hands_on"), ran)
    };
    let always = ["hands_on.fold", "poked.fold", "poked.poke", "regardless.fold"];
    let and = |more: &[&str]| {
        let mut all: Vec<String> = always.iter().chain(more).map(|f| f.to_string()).collect();
        all.sort();
        all
    };
    let every = and(&["after.fold", "base.fold", "beside.fold", "folds.fold"]);
    let lib = folding(&a, &b);
    let mut p = CompiledPipeline::compile(&pipeline, &lib).unwrap();
    assert_eq!(tell(&mut p, &[1, 2], &[5]), ([3, 5, 8, 3], vec![1, 2], every.clone()));
    for _ in 0..3 {
        assert_eq!(tell(&mut p, &[], &[]), ([3, 5, 8, 3], vec![], and(&[])));
    }
    assert_eq!(tell(&mut p, &[], &[7]), ([3, 12, 15, 3], vec![], and(&["base.fold", "beside.fold"])));
    assert_eq!(tell(&mut p, &[], &[]), ([3, 12, 15, 3], vec![], and(&[])));
    assert_eq!(tell(&mut p, &[3], &[]), ([6, 12, 18, 6], vec![3], and(&["after.fold", "beside.fold", "folds.fold"])));
    assert_eq!(tell(&mut p, &[], &[]), ([6, 12, 18, 6], vec![], and(&[])));
    let mut p = CompiledPipeline::compile(&running_all(&pipeline), &lib).unwrap();
    assert_eq!(tell(&mut p, &[1, 2], &[5]).2, every);
    assert_eq!(tell(&mut p, &[], &[]), ([3, 5, 8, 3], vec![], every));
}

/// An output kept from run to run is handed out shared: two runs in which nothing changed
/// give the very words of the run before (the same allocation, also by
/// [`CompiledPipeline::next_stored`]); a run after a change gives other words, then shared again.
#[test]
fn an_unchanged_output_is_handed_out_as_the_same_words() {
    let pipeline = built(|s| {
        let a = s.add(Planted::Dial).named("a");
        s.output(a.out("out")).named("o");
    });
    let mut p = CompiledPipeline::compile(&pipeline, &lib()).unwrap();
    let mut before = p.next_values().unwrap().remove(0).words;
    for v in 2..4 {
        let same = p.next_values().unwrap().remove(0).words;
        assert!(std::sync::Arc::ptr_eq(&same, &before));
        assert!(std::sync::Arc::ptr_eq(&p.next_stored().unwrap().remove(0).1, &before));
        p.set_knob("a", "k", f64::from(v)).unwrap();
        let changed = p.next_values().unwrap().remove(0).words;
        assert!(!std::sync::Arc::ptr_eq(&changed, &before));
        assert_eq!((&*changed, before.as_ref() != changed.as_ref()), (&[1 + v][..], true));
        before = changed;
    }
}

/// A value between a knob's steps is read as its nearest step, compiled and set live alike, and
/// never refused: `k` (step 1) at 2.4 reads 2, set live to 6.6 reads 7, then to 7.2 the same 7.
#[test]
fn a_value_between_steps_reads_as_its_nearest_step() {
    let pipeline = built(|s| {
        s.output(s.add(Planted::Dial).named("a").knob("k", 2.4).out("out")).named("o");
    });
    let mut p = CompiledPipeline::compile(&pipeline, &lib()).unwrap();
    assert_eq!(&*p.next_values().unwrap().remove(0).words, &[3][..]);
    p.set_knob("a", "k", 6.6).unwrap();
    assert_eq!(&*p.next_values().unwrap().remove(0).words, &[8][..]);
    p.set_knob("a", "k", 7.2).unwrap();
    assert_eq!(&*p.next_values().unwrap().remove(0).words, &[8][..]);
    assert_eq!(p.plan.instances.iter().find(|n| n.id == "a").unwrap().knobs.get("k"), 7.0);
}

/// An output not asked for is not read back: with two outputs and one asked for, a run
/// changing both reads one; a run changing none reads none; the other asked for later is
/// read once, with the value the last run writing it wrote (not the one read before it was
/// left out), and then not again while nothing writes it. Asking for no output by name is
/// refused.
#[test]
fn an_output_not_asked_for_is_not_read_back() {
    // The two outputs arrive together, one group's: one part, the caller's.
    let text = |s: &Pipeline| {
        let a = s.add(Planted::Dial).named("a");
        let b = s.add(Planted::Dial).named("b");
        s.output(s.group("two numbers").member("a", a.out("out")).member("b", b.out("out"))).named("o");
    };
    let mut lib = lib();
    lib.nodes_mut().push(("two", crate::node_maker(|| Node { inputs: vec![two_numbers()], ..node(false, num("out")) })));
    let mut p = CompiledPipeline::compile(&built(text), &lib).unwrap();
    let words =
        |o: &[Output]| o.iter().map(|o| (o.name.clone(), o.words.to_vec())).collect::<Vec<_>>();
    let pair = |n: &str, v: u32| (n.to_string(), vec![v]);
    assert_eq!(words(&p.next_values().unwrap()), vec![pair("o.a", 1), pair("o.b", 1)]);
    assert_eq!(p.outputs_read(), 2);
    assert!(p.want_outputs(Some(&["o.a", "oc"])).unwrap_err().contains("oc"));
    p.want_outputs(Some(&["o.a"])).unwrap();
    for v in 2..5 {
        p.set_knob("a", "k", f64::from(v)).unwrap();
        p.set_knob("b", "k", f64::from(10 * v)).unwrap();
        assert_eq!(words(&p.next_values().unwrap()), vec![pair("o.a", 1 + v)]);
        assert_eq!((p.ran().len(), p.outputs_read()), (2, 1));
        assert_eq!(words(&p.next_values().unwrap()), vec![pair("o.a", 1 + v)]);
        assert_eq!((p.ran().len(), p.outputs_read()), (0, 0));
    }
    p.want_outputs(None).unwrap();
    assert_eq!(words(&p.next_values().unwrap()), vec![pair("o.a", 5), pair("o.b", 41)]);
    assert_eq!((p.ran().len(), p.outputs_read()), (0, 1));
    assert_eq!(words(&p.next_values().unwrap()), vec![pair("o.a", 5), pair("o.b", 41)]);
    assert_eq!(p.outputs_read(), 0);
    p.want_outputs(Some(&["o.b"])).unwrap();
    p.set_knob("b", "k", 7.0).unwrap();
    assert_eq!(words(&p.next_values().unwrap()), vec![pair("o.b", 8)]);
    assert_eq!(p.outputs_read(), 1);
}

/// An output not asked for is not computed: two outputs from two node instances, one asked for, the
/// pipeline compiled anew holds no call of the other's node instance; the other asked for again, it
/// is compiled for once more and gives its value with the knob set on its node instance while it
/// was left out. One compile per switch. Asked for fewer outputs a moment only (fewer runs than
/// `narrow_after`), nothing is compiled; built in the background, the pipeline running gives
/// the outputs it computes until the one compiled takes over between two runs.
#[test]
fn an_output_not_asked_for_is_not_computed() {
    // The two outputs arrive together, one group's: one part, the caller's.
    let pipeline = built(|s| {
        let a = s.add(Planted::Dial).named("a");
        let b = s.add(Planted::Dial).named("b");
        s.output(s.group("two numbers").member("a", a.out("out")).member("b", b.out("out"))).named("o");
    });
    let mut lib = lib();
    lib.nodes_mut().push(("two", crate::node_maker(|| Node { inputs: vec![two_numbers()], ..node(false, num("out")) })));
    let at_once = Options { narrow_after: 0, deterministic: true, ..Options::default() };
    let mut p = CompiledPipeline::compile_with(&pipeline, &lib, at_once).unwrap();
    let words =
        |o: &[Output]| o.iter().map(|o| (o.name.clone(), o.words.to_vec())).collect::<Vec<_>>();
    let pair = |n: &str, v: u32| (n.to_string(), vec![v]);
    let of = |p: &CompiledPipeline, instance: &str| {
        p.calls().iter().filter(|c| c.starts_with(&format!("{instance}."))).count()
    };
    assert_eq!(words(&p.next_values().unwrap()), vec![pair("o.a", 1), pair("o.b", 1)]);
    assert_eq!((of(&p, "a"), of(&p, "b"), p.asking().computes), (1, 1, None));
    p.want_outputs(Some(&["o.a"])).unwrap();
    let asking = p.asking();
    let counts = (asking.computes, asking.switches, asking.compiles.len());
    assert_eq!(counts, (Some(vec!["o.a".into()]), 1, 1));
    assert_eq!((of(&p, "a"), of(&p, "b")), (1, 0), "{:?}", p.calls());
    p.set_knob("a", "k", 3.0).unwrap();
    p.set_knob("b", "k", 6.0).unwrap();
    assert_eq!(words(&p.next_values().unwrap()), vec![pair("o.a", 4)]);
    p.want_outputs(Some(&["o.a", "o.b"])).unwrap();
    assert_eq!((p.asking().switches, p.asking().compiles.len()), (2, 2));
    assert_eq!(words(&p.next_values().unwrap()), vec![pair("o.a", 4), pair("o.b", 7)]);
    assert_eq!((of(&p, "a"), of(&p, "b")), (1, 1));

    // Built in the background and asked for fewer a moment only: nothing compiled.
    let later = Options { narrow_after: 3, ..Options::default() };
    let mut p = CompiledPipeline::compile_with(&pipeline, &lib, later).unwrap();
    p.next_values().unwrap();
    p.want_outputs(Some(&["o.b"])).unwrap();
    p.next_values().unwrap();
    p.want_outputs(None).unwrap();
    (0..5).for_each(|_| drop(p.next_values().unwrap()));
    assert!(p.asking().compiles.is_empty());
    // Asked for long enough: compiled once, the outputs asked for given all the while.
    p.want_outputs(Some(&["o.b"])).unwrap();
    let mut runs = 0;
    while p.asking().switches == 0 {
        assert_eq!(words(&p.next_values().unwrap()), vec![pair("o.b", 1)]);
        runs += 1;
        assert!(runs < 10_000, "never taken over");
        std::thread::yield_now();
    }
    assert_eq!((of(&p, "a"), p.asking().compiles.len()), (0, 1));
    assert_eq!(words(&p.next_values().unwrap()), vec![pair("o.b", 1)]);
}

/// A type of members, two sets of numbers `a` and `b`: what must arrive together of two outputs.
struct TwoNumbers;

/// The library with `knobbed` (a number, its knob `k` plus one), `taking` (`double` taking
/// an asynchronous edge) and the group `two counts`, two numbers arriving together: one part.
fn knobbed() -> Library {
    let mut lib = lib();
    let make = || Node {
        knobs: vec![crate::KnobDecl { name: "k", default: Some(0.0), doc: "its value", ..crate::KnobDecl::NONE }],
        new: crate::instance_maker(|k| Box::new(Num(k.get("k") as u32))),
        ..node(false, num("out"))
    };
    lib.nodes_mut().push(("knobbed", crate::node_maker(make)));
    let taking = || Node { inputs: vec![Port::of::<u32>("in")], ..node(true, num("out")) };
    lib.nodes_mut().push(("taking", crate::node_maker(taking)));
    let two = || Node { inputs: vec![two_counts()], ..node(false, num("out")) };
    lib.nodes_mut().push(("two counts", crate::node_maker(two)));
    lib
}

/// Narrowed at once, compiled before the first run, producers run after each run of the
/// caller's section, no parts merged.
fn narrowed_at_once() -> Options {
    Options { narrow_after: 0, deterministic: true, merge: Merge::Off, ..Options::default() }
}

/// What the caller's section gives its producers is computed whatever outputs are asked for: a
/// pure node instance of the caller's section (`plan`) read asynchronously by a producer (`load`)
/// whose value the output asked for reads asynchronously in turn still runs with the other output
/// left out, so the knob set on its source after the narrowing reaches the output asked for.
#[test]
fn what_the_callers_part_gives_a_producer_is_computed_whatever_is_asked() {
    let pipeline = built(|s| {
        let a = s.add(Planted::Knobbed).named("a");
        let plan = s.add(Planted::Double).named("plan");
        plan.read("in", a.out("out"));
        let load = s.add(Planted::Taking).named("load");
        load.read("in", plan.out("out")).asynchronous();
        let walk = s.add(Planted::Taking).named("walk");
        walk.read("in", load.out("out")).asynchronous();
        s.output(s.group("two counts").member("a", walk.out("out")).member("b", a.out("out"))).named("o");
    });
    let mut p = CompiledPipeline::compile_with(&pipeline, &knobbed(), narrowed_at_once()).unwrap();
    let given = |p: &mut CompiledPipeline| p.next_values().unwrap().iter().find(|o| o.name == "o.a").unwrap().words[0];
    let values: Vec<u32> = (0..4).map(|_| given(&mut p)).collect();
    assert_eq!(values.last(), Some(&8), "{values:?}");
    p.want_outputs(Some(&["o.a"])).unwrap();
    assert_eq!(p.asking().switches, 1);
    p.set_knob("a", "k", 4.0).unwrap();
    let values: Vec<u32> = (0..4).map(|_| given(&mut p)).collect();
    assert_eq!(values.last(), Some(&40), "the plan given the producer as the knob set: {values:?}");
    assert!(p.calls().iter().any(|c| c.starts_with("plan.")), "{:?}", p.calls());
}

/// A late edge whose reader was left out reads, asked for again, the value of the run before
/// or, where its source did not run then, the empty value as at a first run, never an older
/// one: `r` reads `d` late; with `debug` left out neither runs; asked for again, `r` reads
/// nothing (0 doubled) in the first run, then the depth of the knob set while it was out.
#[test]
fn a_late_edge_asked_for_again_reads_no_value_older_than_the_run_before() {
    let pipeline = built(|s| {
        let a = s.add(Planted::Knobbed).named("a");
        let d = s.add(Planted::Double).named("d");
        d.read("in", a.out("out"));
        let r = s.add(Planted::Double).named("r");
        r.read("in", d.out("out")).late();
        let b = s.add(Planted::Source).named("b");
        s.output(s.group("two counts").member("a", r.out("out")).member("b", b.out("out"))).named("o");
    });
    let mut p = CompiledPipeline::compile_with(&pipeline, &knobbed(), narrowed_at_once()).unwrap();
    let debug = |p: &mut CompiledPipeline| p.next_values().unwrap().iter().find(|o| o.name == "o.a").map(|o| o.words[0]);
    assert_eq!([debug(&mut p), debug(&mut p)], [Some(0), Some(4)]);
    p.want_outputs(Some(&["o.b"])).unwrap();
    p.set_knob("a", "k", 2.0).unwrap();
    for _ in 0..3 {
        assert_eq!(debug(&mut p), None);
        assert!(!p.calls().iter().any(|c| c.starts_with("d.") || c.starts_with("r.")), "{:?}", p.calls());
    }
    p.want_outputs(None).unwrap();
    assert_eq!(p.asking().switches, 2);
    assert_eq!([debug(&mut p), debug(&mut p)], [Some(0), Some(12)], "the empty value, then the run before's");
}

/// A set of as many sevens as its input says, written whole by one call, and the size of a set
/// read late times 100 plus its sum, read with the number it is as large as.
struct Sevens;
impl DynInstance for Sevens {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.put::<Set>(0, vec![7; *io.input::<u32>(0) as usize]);
    }
}
struct Measured;
impl DynInstance for Measured {
    fn call(&mut self, _: usize, io: &mut Io) {
        let set: &Set = io.input(1);
        io.put(0, 100 * set.len() as u32 + set.iter().sum::<u32>());
    }
}

/// The grid of one row as wide as the number at input 0.
const ROW: crate::Shape = crate::Shape::new("row", |w| [w[0], 1]);
const WIDE: crate::GridSize = crate::Extent { input: 0, shape: &ROW };

/// `Sevens`, its once-a-run function writing its output as `how`.
fn sevens(how: Out) -> Node {
    let mut c = node(true, set_port("out"));
    c.inputs = vec![num("size")];
    c.functions[0].writes = vec![Write::Output { port: 0, how }];
    Node { new: crate::instance_maker(|_| Box::new(Sevens)), ..c }
}

/// `knobbed`, `sevens` over the grid its input states, and `measured`, reading it.
fn grids() -> Library {
    let mut lib = knobbed();
    lib.nodes_mut().push(("sevens", crate::node_maker(|| sevens(Out::Whole(WIDE)))));
    lib.nodes_mut().push(("measured", crate::node_maker(|| {
        let mut c = node(true, num("out"));
        c.inputs = vec![num("size"), set_port("in")];
        c.functions[0].reads.push(Read::Input { input: 1, how: Access::AtAny });
        Node { new: crate::instance_maker(|_| Box::new(Measured)), ..c }
    })));
    lib
}

/// A grid one call writes whole, read late at any index: the empty grid of the size its
/// writer states now where the size is another than the run before's, as at a first run.
#[test]
fn a_grid_written_whole_by_one_call_is_fitted_where_it_is_read_late() {
    let lib = grids();
    let pipeline = built(|s| {
        let size = s.add(Planted::Knobbed).named("size");
        let grid = s.add(Planted::Sevens).named("grid");
        grid.read("size", size.out("out"));
        let seen = s.add(Planted::Measured).named("seen");
        seen.read("size", size.out("out"));
        seen.read("in", grid.out("out")).late();
        s.output(seen.out("out")).named("o");
    });
    let mut p = CompiledPipeline::compile(&pipeline, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let mut runs = |k: f64| {
        p.set_knob("size", "k", k).unwrap();
        [0, 1].map(|_| p.next_values().unwrap()[0].words[0])
    };
    assert_eq!([runs(2.0), runs(4.0)], [[300, 321], [500, 535]]);
}

/// How many numbers the set it reads holds.
fn length() -> Node {
    struct Length;
    impl DynInstance for Length {
        fn call(&mut self, _: usize, io: &mut Io) {
            io.put(0, io.input::<Set>(0).len() as u32);
        }
    }
    let mut c = node(true, num("out"));
    c.inputs = vec![set_port("in")];
    Node { new: crate::instance_maker(|_| Box::new(Length)), ..c }
}

/// The order node instances are declared in changes no value of a grid read late by what does not
/// read its size: it is fitted to this run's, made before it, but where the size is made of the
/// reader. So too where of two such readers each makes the size of the grid the other reads.
#[test]
fn the_order_of_declaration_does_not_decide_what_a_late_grid_is_fitted_to() {
    let mut lib = grids();
    lib.nodes_mut().push(("length", crate::node_maker(length)));
    lib.nodes_mut().push(("grows", crate::node_maker(|| {
        struct Grows;
        impl DynInstance for Grows {
            fn call(&mut self, _: usize, io: &mut Io) {
                io.put(0, (2 * io.input::<Set>(0).len() as u32 + 1) % 11);
            }
        }
        Node { new: crate::instance_maker(|_| Box::new(Grows)), ..length() }
    })));
    // Per pipeline its node instances, and the edges: from, to, whether late.
    type Drawn = (&'static [(&'static str, Planted)], &'static [(&'static str, &'static str, &'static str, bool)]);
    let stated: Drawn = (
        &[("size", Planted::Knobbed), ("grid", Planted::Sevens), ("seen", Planted::Length)],
        &[("size", "grid", "size", false), ("grid", "seen", "in", true)],
    );
    let of_reader: Drawn = (
        &[("grid", Planted::Sevens), ("seen", Planted::Grows)],
        &[("seen", "grid", "size", false), ("grid", "seen", "in", true)],
    );
    let crossed: Drawn = (
        &[("a", Planted::Sevens), ("b", Planted::Sevens), ("seen", Planted::Grows), ("other", Planted::Grows)],
        &[("other", "a", "size", false), ("a", "seen", "in", true), ("seen", "b", "size", false), ("b", "other", "in", true)],
    );
    let given = |(instances, edges): Drawn, turned: usize, back: bool| -> Vec<u32> {
        let pipeline = built(|s| {
            let mut order = instances.to_vec();
            order.rotate_left(turned);
            if back {
                order.reverse();
            }
            let made: HashMap<&str, _> = order.into_iter().map(|(id, c)| (id, s.add(c).named(id))).collect();
            for (from, to, port, late) in edges {
                let e = made[to].read(*port, made[from].out("out"));
                if *late {
                    e.late();
                }
            }
            s.output(made["seen"].out("out")).named("o");
        });
        let mut p = CompiledPipeline::compile(&pipeline, &lib).unwrap_or_else(|e| panic!("{e:?}"));
        let mut run = |k: u32| {
            if instances[0].0 == "size" {
                p.set_knob("size", "k", k.into()).unwrap();
            }
            p.next_values().unwrap()[0].words[0]
        };
        [2, 2, 4, 1, 1, 6, 3].map(&mut run).to_vec()
    };
    assert_eq!(given(stated, 0, false), [3, 3, 5, 2, 2, 7, 4]);
    for (name, drawn) in [("stated", stated), ("of its reader", of_reader), ("crossed", crossed)] {
        let first = given(drawn, 0, false);
        for turned in 0..drawn.0.len() {
            for back in [false, true] {
                assert_eq!(given(drawn, turned, back), first, "{name}, turned by {turned}, back: {back}");
            }
        }
    }
}

/// Open functions giving the sum of the set they read, those handed on by open functions
/// calling them, and what open functions give.
type Opened = std::sync::Arc<dyn Fn() -> u32 + Send + Sync>;
struct Opens;
impl DynInstance for Opens {
    fn call(&mut self, _: usize, io: &mut Io) {
        let sum = io.input::<Set>(0).iter().sum::<u32>();
        io.put::<Opened>(0, std::sync::Arc::new(move || sum));
    }
}
struct Relays;
impl DynInstance for Relays {
    fn call(&mut self, _: usize, io: &mut Io) {
        let called = io.input::<Opened>(0).clone();
        io.put::<Opened>(0, std::sync::Arc::new(move || called()));
    }
}
struct Asks;
impl DynInstance for Asks {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.put(0, io.input::<Opened>(0)());
    }
}
fn opened(name: &'static str) -> Port {
    let none = || Box::new(std::sync::Arc::new(|| 0u32) as Opened) as Value;
    Port::of::<Opened>(name).empty(crate::Empty { native: none, code: &[], offers: &[] })
}

/// Late readers of one grid as wide as knob `k` of `size` plus one, drawn in `order`, each an
/// output: `m` measures it; any other gives its sum by open functions read late in turn, called
/// by ones that cross a gate, so of the grid two runs before.
fn late_readers(order: &[&str]) -> (Library, BuiltPipeline) {
    let mut lib = grids();
    lib.nodes_mut().push(("opens", crate::node_maker(|| {
        let mut c = node(true, opened("out"));
        c.inputs = vec![set_port("in")];
        c.functions[0].domain = crate::Domain::Open;
        c.functions[0].writes = vec![Write::Output { port: 0, how: Out::Callable }];
        Node { new: crate::instance_maker(|_| Box::new(Opens)), ..c }
    })));
    lib.nodes_mut().push(("relays", crate::node_maker(|| {
        let mut c = node(true, opened("out"));
        c.inputs = vec![opened("in")];
        c.functions[0].domain = crate::Domain::Open;
        c.functions[0].reads = vec![Read::Input { input: 0, how: Access::Calls }];
        c.functions[0].writes = vec![Write::Output { port: 0, how: Out::Callable }];
        Node { new: crate::instance_maker(|_| Box::new(Relays)), ..c }
    })));
    lib.nodes_mut().push(("asks", crate::node_maker(|| {
        let mut c = node(true, num("out"));
        c.inputs = vec![opened("in")];
        c.functions[0].reads = vec![Read::Input { input: 0, how: Access::Calls }];
        Node { new: crate::instance_maker(|_| Box::new(Asks)), ..c }
    })));
    let pipeline = built(|s| {
        let size = s.add(Planted::Knobbed).named("size");
        let grid = s.add(Planted::Sevens).named("grid");
        grid.read("size", size.out("out"));
        for &id in order {
            let shown = if id == "m" {
                let m = s.add(Planted::Measured).named(id);
                m.read("size", size.out("out"));
                m.read("in", grid.out("out")).late();
                m
            } else {
                let opens = s.add(Planted::Opens).named(id);
                let relays = s.add(Planted::Relays).named(&format!("relays_{id}"));
                let asks = s.add(Planted::Asks).named(&format!("asks_{id}"));
                opens.read("in", grid.out("out")).late();
                relays.read("in", opens.out("out")).late();
                asks.read("in", relays.out("out")).gate(Gate::default().knob("latency", 0));
                asks
            };
            s.output(shown.out("out")).named(id);
        }
    });
    (lib, pipeline)
}

/// Late readers of one output, one read late itself (its open functions, called by ones that
/// cross a gate, run over the value of two runs before), each hold after a takeover what they
/// held before it: every run gives what the pipeline never observed gives, whichever reader is
/// drawn first, as the grid read changes its size from run to run (so one reader holds it
/// fitted, the other as it was written).
#[test]
fn late_readers_of_one_output_each_keep_its_value_as_an_edge_is_observed() {
    let sizes = [1.0, 4.0, 2.0, 2.0, 5.0, 3.0, 7.0, 6.0, 6.0, 6.0];
    for order in [["m", "a", "b"], ["a", "m", "b"], ["b", "a", "m"]] {
        let (lib, pipeline) = late_readers(&order);
        let runs = |observed: Option<usize>| -> Vec<Vec<(String, u32)>> {
            let mut p = CompiledPipeline::compile(&pipeline, &lib).unwrap_or_else(|e| panic!("{e:?}"));
            let run = |k: usize| {
                match observed {
                    Some(edge) if k == 3 => p.observe(edge, Some("seen")).unwrap(),
                    Some(edge) if k == 6 => p.observe(edge, None).unwrap(),
                    _ => {}
                }
                p.set_knob("size", "k", sizes[k]).unwrap();
                let given = p.next_values().unwrap().into_iter().filter(|o| o.name != "seen");
                given.map(|o| (o.name.clone(), o.words[0])).collect()
            };
            (0..sizes.len()).map(run).collect()
        };
        let plain = runs(None);
        let a = |k: usize| plain[k].iter().find(|o| o.0 == "a").unwrap().1;
        // The sum of the grid two runs before.
        assert_eq!([2, 3, 4, 5, 6, 7].map(a), [14, 35, 21, 21, 42, 28], "{order:?}");
        for (k, edge) in pipeline.edges.iter().enumerate().filter(|(_, e)| e.from.instance == "grid") {
            assert_eq!(runs(Some(k)), plain, "{order:?}, {} -> {} observed", edge.from, edge.to);
        }
    }
}

/// A reader the running compiled pipeline had not holds, asked for again, what the reader it kept
/// holds: the grid two runs before from the first run on.
#[test]
fn a_late_reader_asked_for_again_takes_the_value_another_kept() {
    for order in [["a", "b"], ["b", "a"]] {
        let (lib, pipeline) = late_readers(&order);
        let mut p = CompiledPipeline::compile_with(&pipeline, &lib, narrowed_at_once()).unwrap();
        let mut given = |k: usize, asked: Option<&[&str]>| {
            p.want_outputs(asked).unwrap();
            p.set_knob("size", "k", k as f64).unwrap();
            let given = p.next_values().unwrap().into_iter();
            given.map(|o| (o.name.clone(), o.words[0])).collect::<HashMap<_, _>>()
        };
        for k in 0..6 {
            given(k, Some(&["a"]));
        }
        for k in 6..9 {
            let sum = 7 * (k as u32 - 1);
            let both = HashMap::from([("a".into(), sum), ("b".into(), sum)]);
            assert_eq!(given(k, None), both, "{order:?}, run {k}");
        }
        assert_eq!(p.asking().switches, 2);
    }
}

/// A write of a whole grid stated by a function over a grid, from an input there is not, or in
/// an API that is not native is refused.
#[test]
fn a_whole_grid_is_written_by_a_once_a_run_function_in_a_native_api() {
    let lib = lib();
    let refused = |change: &dyn Fn(&mut FnDecl)| {
        let mut c = sevens(Out::Whole(WIDE));
        change(&mut c.functions[0]);
        check_declaration(&c, &lib).err().unwrap_or_default()
    };
    assert_eq!(refused(&|_| {}), "");
    let over = refused(&|f| f.domain = crate::Domain::Grid(WIDE));
    assert!(over.starts_with("mismatch of facts: `f` writes the whole grid of `out` by one call, and is over Grid"), "{over}");
    let text = refused(&|f| f.apis.push("text"));
    assert!(text.ends_with("lists `text`, which is not native"), "{text}");
    let far = refused(&|f| f.writes = vec![Write::Output { port: 0, how: Out::Whole(crate::Extent { input: 1, shape: &ROW }) }]);
    assert_eq!(far, "`f` states a grid's extent from input 1, which does not exist");
}

/// Two functions of one node instance writing its state, the second over what the first left: each
/// run gives what every function run gives, though nothing they read changed.
#[test]
fn a_state_writer_runs_again_once_another_function_wrote_its_state() {
    struct Sets(u32);
    impl DynInstance for Sets {
        fn call(&mut self, f: usize, io: &mut Io) {
            match f {
                0 => self.0 = *io.input::<u32>(0),
                1 => self.0 += *io.input::<u32>(1),
                _ => io.put(0, self.0),
            }
        }
    }
    let of = |name, reads: Vec<Read>, writes: Vec<Write>| FnDecl { reads, writes, apis: vec!["native"], ..FnDecl::new(name, crate::Domain::Once) };
    let read = |input| Read::Input { input, how: Access::AtAny };
    let sets = Node {
        inputs: vec![Port::of::<u32>("x"), Port::of::<u32>("y")],
        outputs: vec![num("out")],
        functions: vec![
            of("reset", vec![read(0)], vec![Write::State]),
            of("add", vec![read(1), Read::State], vec![Write::State]),
            of("show", vec![Read::State], vec![Write::Output { port: 0, how: Out::One }]),
        ],
        doc: "",
        ..Node::new(crate::instance_maker(|_| Box::new(Sets(0))))
    };
    let mut lib = knobbed();
    lib.nodes_mut().push(("sets", crate::node_maker(move || sets.clone())));
    let pipeline = built(|s| {
        let n = s.add(Planted::Sets).named("n");
        n.read("x", s.add(Planted::Knobbed).named("a").knob("k", 3.0).out("out"));
        n.read("y", s.add(Planted::Knobbed).named("b").knob("k", 4.0).out("out"));
        s.output(n.out("out")).named("o");
    });
    for g in [running_all(&pipeline), pipeline] {
        let mut p = CompiledPipeline::compile(&g, &lib).unwrap();
        let given: Vec<u32> = (0..3).map(|_| p.next_values().unwrap()[0].words[0]).collect();
        assert_eq!(given, [4 + 5; 3]);
    }
}

/// A node instance counting its runs, with an input reading its own count ([`Port::reads_own`]):
/// `count` holds the state and gives it as `n`; `show` gives as `out` what it reads of `n`,
/// touching the state as well where `with_state`. Each logs what it gave, a call each, in `log`.
fn counts_and_reads_itself(with_state: bool, log: &Gave) -> Node {
    struct Counts(u32, Gave);
    impl DynInstance for Counts {
        fn call(&mut self, f: usize, io: &mut Io) {
            if f == 0 {
                self.0 += 1;
                io.put(0, self.0);
                self.1.lock().unwrap()[0].push(self.0);
            } else {
                let seen = *io.input::<u32>(0);
                io.put(1, seen);
                // The count of the object it is called on: it touches none.
                self.1.lock().unwrap()[1].push(seen + 100 * self.0);
            }
        }
    }
    let log = log.clone();
    let of = |name, reads: Vec<Read>, writes: Vec<Write>| FnDecl { reads, writes, apis: vec!["native"], ..FnDecl::new(name, crate::Domain::Once) };
    let out = |port| Write::Output { port, how: Out::One };
    let seen = Read::Input { input: 0, how: Access::AtAny };
    Node {
        inputs: vec![num("seen").reads_own(crate::PortRole::of("n"))],
        outputs: vec![num("n"), num("out")],
        functions: vec![
            of("count", vec![Read::State], vec![Write::State, out(0)]),
            of("show", if with_state { vec![seen, Read::State] } else { vec![seen] }, vec![out(1)]),
        ],
        doc: "",
        ..Node::new(crate::instance_maker(move |_| Box::new(Counts(0, log.clone()))))
    }
}

/// What `count` and `show` of [`counts_and_reads_itself`] gave, a call each.
type Gave = std::sync::Arc<std::sync::Mutex<[Vec<u32>; 2]>>;

/// A function that declares it reads its own node instance asynchronously and touches no state runs
/// apart from the node instance's others: its section held for five runs, it holds nothing, the
/// node instance counting on; let go, it takes the newest count in the run that made it, those it
/// missed counted, and the caller has what it made of it the next time it asks. It is called on an
/// object of the node instance that never counted: no state reaches it. A node instance of the same
/// functions whose reader touches the state is one section's, as before.
#[test]
fn a_function_reading_no_state_is_held_and_its_node_runs_on() {
    let options = Options { deterministic: true, merge: crate::Merge::Off, ..Options::default() };
    let pipeline = built(|s| {
        let n = s.add(Planted::Counts).named("n");
        s.output(n.out("n")).named("n");
        s.output(n.out("out")).named("seen");
    });
    let compiled = |with_state: bool| {
        let gave = Gave::default();
        let mut lib = knobbed();
        let c = counts_and_reads_itself(with_state, &gave);
        lib.nodes_mut().push(("counts", crate::node_maker(move || c.clone())));
        (CompiledPipeline::compile_with(&pipeline, &lib, options).unwrap_or_else(|e| panic!("{e:?}")), gave)
    };
    let (whole, _) = compiled(true);
    assert!(whole.producers.is_empty(), "a reader touching the state is its node instance's section's");
    let (mut p, gave) = compiled(false);
    assert_eq!(p.producers.len(), 2, "the node instance's own section and that of the function apart");
    let ask = |p: &mut CompiledPipeline| p.next_values().unwrap_or_else(|f| panic!("{f}")).iter().map(|v| v.words[0]).collect::<Vec<u32>>();
    let held = crate::asynchronous::Paused::new(&p.producers[1..]);
    let asked: Vec<Vec<u32>> = (0..5).map(|_| ask(&mut p)).collect();
    assert_eq!(gave.lock().unwrap().clone(), [vec![1, 2, 3, 4, 5], vec![]], "the node instance ran on: {asked:?}");
    assert!(asked.iter().all(|v| v[1] == 0), "nothing of the function held: {asked:?}");
    // An output another section makes reaches the caller the next time it asks.
    assert_eq!(asked[4][0], 4, "{asked:?}");
    drop(held);
    let after: Vec<Vec<u32>> = (0..2).map(|_| ask(&mut p)).collect();
    // Each of them takes the newest count, in the run it was made in, on an object of the node
    // instance that never counted (a count there would show in the hundreds).
    assert_eq!(gave.lock().unwrap()[1], [6, 7], "{after:?}");
    assert_eq!(after, [[5, 0], [6, 6]], "what it made reaches the caller the next time it asks");
    assert_eq!(p.replaced(), [("n".to_string(), 5)], "the counts it missed while held are counted");
}

/// An input stating that it reads its own node instance's output is bound by the system, by an
/// asynchronous edge: read by a function holding the node instance's state it is the node
/// instance's own part's, so each value arrives in the next run and the empty value in the first.
/// An edge of the pipeline entering it is refused, and so is a declaration naming no output, or one
/// of another type.
#[test]
fn an_input_reading_its_own_nodes_output_is_bound_by_the_system() {
    let mut lib = knobbed();
    let counts = counts_and_reads_itself(true, &Gave::default());
    let planted = counts.clone();
    lib.nodes_mut().push(("counts", crate::node_maker(move || planted.clone())));
    let pipeline = built(|s| {
        let n = s.add(Planted::Counts).named("n");
        s.output(n.out("n")).named("n");
        s.output(n.out("out")).named("seen");
    });
    let mut p = CompiledPipeline::compile(&pipeline, &lib).unwrap();
    let given: Vec<[u32; 2]> = (0..3).map(|_| p.next_values().unwrap()).map(|v| [v[0].words[0], v[1].words[0]]).collect();
    assert_eq!(given, [[1, 0], [2, 1], [3, 2]]);
    let wired = built(|s| {
        let n = s.add(Planted::Counts).named("n");
        n.read("seen", s.add(Planted::Knobbed).named("a").out("out"));
        s.output(n.out("out")).named("seen");
    });
    let refused = CompiledPipeline::compile(&wired, &lib).err().expect("refused");
    assert!(refused.iter().any(|e| e.to_string().contains("reads `n.n`, its own node instance's, by the system alone: leave it unconnected")), "{refused:?}");
    let declared = |change: &dyn Fn(&mut Node)| {
        let mut c = counts.clone();
        change(&mut c);
        check_declaration(&c, &lib).err().unwrap_or_default()
    };
    assert_eq!(declared(&|_| {}), "");
    assert_eq!(declared(&|c| c.inputs[0].reads_own = Some("absent")), "input `seen` reads its node instance's output `absent`, which does not exist");
    let other = declared(&|c| c.outputs[0] = Port::of::<f32>("n"));
    assert!(other.starts_with("input `seen` reads its node instance's output `n`, which carries "), "{other}");
}

/// A compiled pipeline dropped while code a knob needs is being built, or a pipeline handed is
/// compiled, is let go at once where another is alive: what takes over from it waits for no build
/// of the pipeline before. The build under way ends, and no other is begun.
#[test]
fn who_drops_a_pipeline_does_not_wait_for_its_build_nor_has_more_begun() {
    static HELD: (std::sync::Mutex<bool>, std::sync::Condvar) = (std::sync::Mutex::new(false), std::sync::Condvar::new());
    static BEGUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    use std::{sync::atomic::Ordering::SeqCst, time::{Duration, Instant}};
    struct Slow;
    impl Backend for Slow {
        fn call(&self, instance: &mut dyn DynInstance, f: usize, io: &mut Io) {
            instance.call(f, io);
        }
        fn bakes_knobs(&self, _: &Plan, _: usize) -> bool {
            true
        }
        fn build(&self, _: &Plan, _: usize, _: usize) -> Result<(crate::Built, Vec<crate::Bind>), Invalid> {
            BEGUN.fetch_add(1, SeqCst);
            drop(HELD.1.wait_while(HELD.0.lock().unwrap(), |held| *held).unwrap());
            Ok((Box::new(()), vec![]))
        }
        fn call_built(&self, _: &crate::Built, _: &mut crate::Group) {}
    }
    struct Copies;
    impl DynInstance for Copies {
        fn call(&mut self, _: usize, io: &mut Io) {
            let all = io.input::<Set>(1).clone();
            io.put(0, all);
        }
    }
    let mut lib = knobbed();
    let knobs = lib.node("knobbed").unwrap().knobs;
    let api = &mut lib.apis_mut()[0].1;
    (api.facts.fuses, api.open) = (true, crate::opener(|_| Ok(Box::new(Slow))));
    let over = |c: Node, reads: Vec<Read>| {
        let f = FnDecl { domain: crate::Domain::Grid(WIDE), reads, ..c.functions[0].clone() };
        Node { functions: vec![f], ..c }
    };
    let writes = over(sevens(Out::One), vec![]);
    let copies = Node { knobs, inputs: vec![num("size"), set_port("in")], new: crate::instance_maker(|_| Box::new(Copies)), ..writes.clone() };
    let copies = over(copies, vec![Read::Input { input: 1, how: Access::AtOwn }]);
    lib.nodes_mut().push(("writes", crate::node_maker(move || writes.clone())));
    lib.nodes_mut().push(("copies", crate::node_maker(move || copies.clone())));
    let copying = |copies: &[&str]| built(|s| {
        let size = s.add(Planted::Knobbed).named("size").knob("k", 4.0);
        for name in copies {
            let [w, c] = [(Planted::Writes, &*format!("{name}_from")), (Planted::Copies, name)].map(|(c, n)| s.add(c).named(n));
            w.read("size", size.out("out"));
            c.read("size", size.out("out"));
            c.read("in", w.out("out"));
            s.output(c.out("out")).named(name);
        }
    });
    let pipeline = copying(&["copies"]);
    let compiled = || CompiledPipeline::compile(&pipeline, &lib).unwrap_or_else(|e| panic!("{e:?}"));
    let (mut p, mut q, _other) = (compiled(), compiled(), compiled());
    let hold = |held| {
        *HELD.0.lock().unwrap() = held;
        HELD.1.notify_all();
    };
    hold(true);
    p.set_knob("copies", "k", 5.0).unwrap();
    let building = p.building();
    // Dropped with its build held: whether that was waited for.
    let dropped = |p: CompiledPipeline| {
        let (tell, told) = std::sync::mpsc::channel();
        let drops = std::thread::spawn(move || {
            drop(p);
            let _ = tell.send(());
        });
        let dropped = told.recv_timeout(Duration::from_secs(20));
        hold(false);
        drops.join().unwrap();
        dropped
    };
    assert_eq!(dropped(p), Ok(()), "it waited for the build");
    assert_eq!(building, ["copies.f"]);
    // The library of the pipeline handed goes with the thread compiling it.
    let (held, handed) = (Arc::new(()), copying(&["copies", "more"]));
    let (mut its, holds, like) = (lib.clone(), held.clone(), lib.node("writes").unwrap());
    its.nodes_mut().push(("holding", crate::node_maker(move || {
        let _ = &holds;
        like.clone()
    })));
    let until = |what: &str, is: &dyn Fn() -> bool| {
        let begun = Instant::now();
        while !is() {
            assert!(begun.elapsed() < Duration::from_secs(60), "{what}");
            std::thread::yield_now();
        }
    };
    hold(true);
    let before = BEGUN.load(SeqCst);
    q.take_pipeline_in(&handed, &its);
    drop(its);
    until("no build begun", &|| BEGUN.load(SeqCst) > before);
    assert_eq!(dropped(q), Ok(()), "it waited for the compile");
    until("the compile has not ended", &|| Arc::strong_count(&held) == 1);
    assert_eq!(BEGUN.load(SeqCst) - before, 1, "builds begun of two");
}

/// A pipeline's back end goes with it whoever holds a keep beside it: one another thread took holds
/// only what is opened for that thread. That is what it opens itself and what the threads doing work
/// of its do, a piece of it or all they were started for; what they open goes with the keep.
#[test]
fn a_keep_holds_what_is_opened_for_whoever_took_it_alone() {
    struct Counted(#[allow(dead_code)] Arc<()>);
    impl Backend for Counted {
        fn call(&self, instance: &mut dyn DynInstance, f: usize, io: &mut Io) {
            instance.call(f, io);
        }
    }
    // Per back end alive one hold on `open`; on a device of its own, which no other test opens.
    let open = Arc::new(());
    let mut lib = lib();
    let (api, to) = (&mut lib.apis_mut()[0].1, open.clone());
    api.reaches = || vec![Reach { device: "kept_alone", host: true }];
    api.open = crate::opener(move |_| Ok(Box::new(Counted(to.clone()))));
    let pipeline = built(|s| _ = s.output(s.add(Planted::Source).out("out")).named("o"));
    let runs = || {
        let mut p = CompiledPipeline::compile(&pipeline, &lib).unwrap_or_else(|e| panic!("{e:?}"));
        p.next_values().unwrap_or_else(|e| panic!("{e}"));
    };
    // Beside the opener's own hold and the one here.
    let kept = || Arc::strong_count(&open) - 2;
    let (taken, let_go) = (std::sync::Barrier::new(2), std::sync::Barrier::new(2));
    let beside = std::thread::scope(|s| {
        s.spawn(|| {
            let _keep = crate::Keep::new();
            taken.wait();
            let_go.wait();
        });
        taken.wait();
        runs();
        let beside = kept();
        let_go.wait();
        beside
    });
    assert_eq!(beside, 0, "held by a keep another thread took");
    let keep = crate::Keep::new();
    runs();
    assert_eq!(kept(), 1, "opened by who took it");
    drop(keep);
    assert_eq!(kept(), 0, "gone with it");
    // Each piece waits for the other to begin: two threads do them, one of them not this one.
    let share = crate::scheduler::Share::of(&crate::scheduler::Group::new("kept", 2));
    let (both, keep) = (std::sync::Barrier::new(2), crate::Keep::new());
    let here = std::thread::current().id();
    let pieces = crate::scheduler::at_once(vec![(share.clone(), 0), (share, 1)], 2, |_| {
        both.wait();
        let elsewhere = std::thread::current().id() != here;
        if elsewhere {
            runs();
        }
        elsewhere
    });
    assert!(pieces.contains(&true), "a piece on another thread");
    assert_eq!(kept(), 1, "opened by a piece of its work");
    drop(keep);
    assert_eq!(kept(), 0, "gone with it");
    let keep = crate::Keep::new();
    std::thread::scope(|s| s.spawn(Keeps::following(runs)).join().unwrap());
    assert_eq!(kept(), 1, "opened by a thread doing its work");
    drop(keep);
    assert_eq!(kept(), 0, "gone with it");
}

/// A knob the system itself gives a node instance is no node's to declare: its value would never
/// reach the node's code.
#[test]
fn a_node_declaring_a_knob_of_the_system_s_is_refused() {
    let mut c = sevens(Out::Whole(WIDE));
    c.knobs = vec![crate::KnobDecl { name: "limit", ..crate::KnobDecl::NONE }];
    assert_eq!(check_declaration(&c, &lib()), Ok(()));
    c.knobs[0].name = crate::model::NODE_KNOBS[0].name;
    assert!(check_declaration(&c, &lib()).unwrap_err().contains("which the system itself gives a node instance"));
}

/// What the caller asked for stays asked for as an edge is observed and as it is observed no
/// longer: the outputs named are the ones given, each in the format asked for.
#[test]
fn an_edge_observed_the_outputs_asked_for_stay_asked_for() {
    let pipeline = built(|s| {
        let d = s.add(Planted::Double).named("d");
        d.read("in", s.add(Planted::Knobbed).named("a").out("out"));
        let b = s.add(Planted::Knobbed).named("b");
        s.output(s.group("two counts").member("a", d.out("out")).member("b", b.out("out"))).named("o");
    });
    let mut p = CompiledPipeline::compile_with(&pipeline, &knobbed(), narrowed_at_once()).unwrap();
    let edge = pipeline.edges.iter().position(|e| e.from.instance == "a").expect("the edge from `a`");
    let given = |p: &mut CompiledPipeline| p.next_values().unwrap().into_iter().map(|o| o.name).collect::<Vec<_>>();
    p.want_outputs(Some(&["o.b"])).unwrap();
    p.give_as(&[("o.b", Format::Here)]).unwrap();
    assert_eq!(given(&mut p), ["o.b"]);
    for name in [Some("seen"), None] {
        p.observe(edge, name).unwrap();
        assert_eq!((p.format("o.b"), p.format("o.a")), (Format::Here, Format::Words), "observed as {name:?}");
        assert_eq!(given(&mut p), ["o.b"], "observed as {name:?}");
    }
    // An observation is given where it is asked for, as every output is.
    p.observe(edge, Some("seen")).unwrap();
    p.want_outputs(Some(&["o.b", "seen"])).unwrap();
    assert_eq!(given(&mut p), ["o.b", "seen"]);
    p.observe(edge, None).unwrap();
    assert_eq!(given(&mut p), ["o.b"], "a name no output has any more is asked for no more");
}

struct TwoCounts;

/// Two numbers arriving together, `a` and `b`.
fn two_counts() -> Port {
    const PARTS: &[crate::TypePart] = &[
        crate::TypePart { name: "a", doc: "a number", needs: &[] },
        crate::TypePart { name: "b", doc: "a number", needs: &[] },
    ];
    let variant = |held: crate::PartBits| match held {
        1 | 2 => num(""),
        _ => Port::of::<TwoCounts>("").category(crate::Category::new("two counts", "two numbers")),
    };
    let parts = crate::Parts { parts: PARTS, variant: crate::variant(variant), stated: &[], members: true, input_knobs: &[] };
    Port { name: "in", ..variant(0) }.parts(parts)
}

fn two_numbers() -> Port {
    const PARTS: &[crate::TypePart] = &[
        crate::TypePart { name: "a", doc: "a number", needs: &[] },
        crate::TypePart { name: "b", doc: "a number", needs: &[] },
    ];
    let variant = |held: crate::PartBits| match held {
        1 | 2 => set_port(""),
        _ => Port::of::<TwoNumbers>("").category(crate::Category::new("two numbers", "two sets of numbers")),
    };
    let parts = crate::Parts { parts: PARTS, variant: crate::variant(variant), stated: &[], members: true, input_knobs: &[] };
    Port { name: "in", ..variant(0) }.parts(parts)
}

/// A node building its state in `built` and read through an open function listing
/// `queried`, with code text in `text`.
fn built_and_queried(built: &[&'static str], queried: &[&'static str]) -> Node {
    Node {
        outputs: vec![Port::of::<u32>("out")],
        functions: vec![
            FnDecl {
                writes: vec![Write::State],
                apis: built.to_vec(),
                pure: false,
                ..FnDecl::new("build", crate::Domain::Once)
            },
            FnDecl {
                reads: vec![Read::State],
                writes: vec![Write::Output { port: 0, how: Out::Callable }],
                apis: queried.to_vec(),
                ..FnDecl::new("query", crate::Domain::Open)
            },
        ],
        code: vec![("text", "")],
        doc: "",
        ..Node::new(crate::instance_maker(|_| Box::new(Num(0))))
    }
}

#[test]
fn a_node_has_code_where_it_runs_its_functions_and_its_open_ones_run_where_callers_do() {
    let mut lib = lib();
    let only_open = || built_and_queried(&["native"], &["native", "text"]);
    lib.nodes_mut().push(("only_open", crate::node_maker(only_open)));
    let (open, half) = (only_open(), built_and_queried(&["native", "text"], &["native"]));
    // Its only code in `text` is its open function: the node instance cannot be put there whole,
    // callers there may call it, and a check places it there (only the open function running
    // there).
    assert!(lib.has_code(&open, "native") && !lib.has_code(&open, "text"));
    assert!(lib.open_in(&open, "text"));
    let apis =
        |c: &Node| crate::scoring::placements(&lib, c).iter().map(|p| p.api).collect::<Vec<_>>();
    assert_eq!(apis(&open), ["native", "text"]);
    // The compiler refuses the node instance put there whole by the same decision.
    let text = |s: &Pipeline| {
        let k = s.unit(&["dev"]).named("k");
        s.add(Planted::OnlyOpen).named("a").within(k);
    };
    let r = CompiledPipeline::compile(&built(text), &lib);
    let r = r.err().expect("refused");
    assert!(r.iter().any(|e| *e == (Why::Unfit, "a.build")), "{r:?}");
    // Built in `text` but its open function not: the node instance may be put there, its callers
    // not.
    assert!(lib.has_code(&half, "text") && !lib.open_in(&half, "text"));
    assert_eq!(apis(&half), ["native"]);
}

/// A library of planted open functions (`Opened`): `gives` them, over nothing; `calls` gives them over
/// those it calls; `takes` calls them; `makes` writes them as one stored value; `reads` reads
/// them as one, as does `turns`, which feeds that input from round to round, from `first` on.
fn opened_or_stored() -> Library {
    fn port(name: &'static str) -> Port {
        let types = &[crate::ApiType { api: "text", name: "u32", decls: "" }];
        let stored = crate::Stored { types, ..crate::Stored::new(1, |_| vec![0], |_, _, _| Box::new(0u32)) };
        let empty = crate::Empty { native: || Box::new(0u32), code: &[("text", "")], offers: &[] };
        Port::of::<u32>(name).stored(stored).empty(empty)
    }
    let part = |reads: Option<Access>, out: Out| Node {
        inputs: reads.map(|_| port("in")).into_iter().collect(),
        outputs: vec![port("out")],
        functions: vec![FnDecl {
            reads: reads.map(|how| Read::Input { input: 0, how }).into_iter().collect(),
            writes: vec![Write::Output { port: 0, how: out }],
            apis: vec!["native", "text"],
            ..FnDecl::new("f", if out == Out::Callable { crate::Domain::Open } else { crate::Domain::Once })
        }],
        code: vec![("text", "")],
        ..node(false, num("out"))
    };
    let turns = move || Node {
        inputs: vec![port("in").starts_as(crate::PortRole::of("first")), port("first")],
        outputs: vec![port("out").work()],
        ..part(Some(Access::AtAny), Out::Emit)
    };
    let mut lib = lib();
    lib.nodes_mut().extend([
        ("gives", crate::node_maker(move || part(None, Out::Callable))),
        ("calls", crate::node_maker(move || part(Some(Access::Calls), Out::Callable))),
        ("takes", crate::node_maker(move || part(Some(Access::Calls), Out::One))),
        ("makes", crate::node_maker(move || part(None, Out::One))),
        ("reads", crate::node_maker(move || part(Some(Access::AtAny), Out::One))),
        ("turns", crate::node_maker(turns)),
    ]);
    lib
}

/// An input called and bound to a stored value, or read as stored and bound to open functions, is
/// refused once, however the edge into it is marked and however what is made over it is read: in
/// the run, as the run before ended, from another pipeline or across a gate, where the node
/// instance's open functions are made again.
#[test]
fn a_value_of_the_other_kind_is_refused_however_it_is_read() {
    let _keep = crate::Keep::new();
    type Mark = fn(crate::pipeline::Edge<'_>);
    let marks: [(&str, Mark); 4] =
        [("in the run", |_| {}), ("late", |e| _ = e.late()), ("asynchronous", |e| _ = e.asynchronous()), ("gated", |e| _ = e.gate(Gate::default()))];
    let lib = opened_or_stored();
    let refused = |g: &BuiltPipeline| -> Vec<Invalid> { CompiledPipeline::compile(g, &lib).err().unwrap_or_default() };
    // One refusal, at the input, saying what to bind it to instead.
    let one = |e: &[Invalid], at: &str, cure: &str| *e == [(Why::TypeMismatch, at)] && e[0].reason.contains(cure);
    let (gives_open, is_stored) = ("bind it to an output that gives open functions", "bind it to an output that is a stored value");
    let mut wrong = vec![];
    for (into, bind) in marks {
        // Called natively, and by code holding words.
        for ((from, read), device) in marks.into_iter().flat_map(|m| [(m, "host"), (m, "dev")]) {
            let called = built(|s| {
                let (m, c, t) = (s.add(Planted::Makes).named("m"), s.add(Planted::Calls).named("c"), s.add(Planted::Takes).named("t"));
                let t = t.within(s.unit(&[device]).named("k"));
                bind(c.read("in", m.out("out")));
                read(t.read("in", c.out("out")));
                s.output(t.out("out")).named("shown");
            });
            let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| refused(&called)));
            if !got.as_ref().is_ok_and(|r| one(r, "c.in", gives_open)) {
                wrong.push(format!("called {into}, read {from} on {device}: {:?}", got.map_err(|_| "panicked")));
            }
        }
        let stored = built(|s| {
            let (g, r) = (s.add(Planted::Gives).named("g"), s.add(Planted::Reads).named("r"));
            bind(r.read("in", g.out("out")));
            s.output(r.out("out")).named("shown");
        });
        let got = refused(&stored);
        if !one(&got, "r.in", is_stored) {
            wrong.push(format!("read as stored {into}: {got:?}"));
        }
    }
    let fed = built(|s| {
        let (g, t) = (s.add(Planted::Gives).named("g"), s.add(Planted::Turns).named("t"));
        t.read("first", g.out("out"));
        t.read("in", t.out("out")).iterated();
        s.output(t.out("out")).named("shown");
    });
    let got = refused(&fed);
    if !one(&got, "t.in", is_stored) {
        wrong.push(format!("fed from round to round: {got:?}"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A node is checked once per API its code is in, on the first slot the API reaches: a run
/// with more devices of a kind multiplies no check.
#[test]
fn a_check_places_a_node_once_per_api_whatever_slots_it_reaches() {
    let mut lib = lib();
    lib.apis_mut()[1].1.reaches = || ["dev", "dev2"].map(|device| Reach { device, host: false }).into();
    let c = built_and_queried(&["native", "text"], &["native", "text"]);
    let shown: Vec<String> = crate::scoring::placements(&lib, &c).into_iter().map(|p| p.shown).collect();
    assert_eq!(shown, ["native on host", "text on dev"]);
}

#[path = "members_tests.rs"]
mod members;

#[path = "opened_tests.rs"]
mod opened;
