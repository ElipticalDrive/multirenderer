//! The two forms a node's function is written in (`mr_macros::functions`), held to what they
//! promise. A function called one at a time, read by two node instances, runs once a run, and
//! both read its finished result: a planted counter. One keeping what it is given takes it in once,
//! whichever of its outputs are read: a planted keeper. And of each node of the library written so,
//! the stand-alone form and the code built together, which calls the function its author wrote,
//! give the same words: a shipped pipeline of the three run both ways. The stand-alone forms
//! written by hand in the library are counted, and their number may only fall; no node writes one.
use mr_core::{BuiltPipeline, CompiledPipeline, Library, Node, Options};
use mr_core::pipeline::{Builder, chain::{Chain, Effect}};
use mr_parts::image::Image;
use mr_testing::planted;
use mr_testing::built;
use mr_core::{Role as _, pipeline::Part as _};
use std::sync::atomic::{AtomicU32, Ordering};

mr_core::roles! { in { count } out { count, out, total, last } }

impl mr_core::GivesEdge<{ Out::count as usize }> for Out {
    type Edge = Vec<u32>;
}

impl mr_core::GivesEdge<{ Out::out as usize }> for Out {
    type Edge = Vec<u32>;
}

impl mr_core::GivesEdge<{ Out::total as usize }> for Out {
    type Edge = Vec<u32>;
}

impl mr_core::GivesEdge<{ Out::last as usize }> for Out {
    type Edge = Vec<u32>;
}

mr_core::parts! {
    Planted { Counter = "counter", Reader = "reader", Beats = "beats", Keeper = "keeper" }
}

/// Gives 1, 2, 3, .., one a run.
struct Beats(u32);

#[mr_macros::functions]
impl Beats {
    #[function(gives = Out::count)]
    pub fn beat(&mut self) -> Vec<u32> {
        self.0 += 1;
        vec![self.0]
    }
}

/// Keeps the sum of what it was given and the last of it, as a storage keeps what changes make: one
/// function takes it in and gives nothing, two give what is kept, standing before it in the text.
#[derive(Default)]
struct Keeper {
    total: u32,
    last: u32,
}

#[mr_macros::functions]
impl Keeper {
    #[function(gives = Out::total)]
    pub fn total(&self) -> Vec<u32> {
        vec![self.total]
    }
    #[function(gives = Out::last)]
    pub fn last(&self) -> Vec<u32> {
        vec![self.last]
    }
    #[function]
    #[allow(clippy::ptr_arg)]
    pub fn update(&mut self, count: &Vec<u32>) {
        (self.total, self.last) = (self.total + count[0], count[0]);
    }
}

/// How often the counter was called, by every instance of it.
static CALLS: AtomicU32 = AtomicU32::new(0);

/// Counts its calls and gives the count.
struct Counter(u32);

#[mr_macros::functions]
impl Counter {
    #[function(gives = Out::count)]
    pub fn count(&mut self) -> Vec<u32> {
        CALLS.fetch_add(1, Ordering::SeqCst);
        self.0 += 1;
        vec![self.0]
    }
}

/// Gives what it reads.
struct Reader;

#[mr_macros::functions]
impl Reader {
    #[function(gives = Out::out)]
    #[allow(clippy::ptr_arg)]
    pub fn read(&mut self, count: &Vec<u32>) -> Vec<u32> {
        count.clone()
    }
}

fn library() -> Library {
    let mut lib = mr_parts::library();
    let apis = planted::apis(&lib);
    let list = move |name| planted::list(name, apis);
    let counter = move || {
        let node = Node { outputs: vec![list("count")], doc: "A planted counter.", ..Node::new(mr_core::instance_maker(|_| Box::new(Counter(0)))) };
        node.formed(Counter::forms(), apis.0, None)
    };
    let reader = move || {
        let node = Node {
            inputs: vec![list("count")],
            outputs: vec![list("out")],
            doc: "A planted reader.",
            ..Node::new(mr_core::instance_maker(|_| Box::new(Reader)))
        };
        node.formed(Reader::forms(), apis.0, None)
    };
    let beats = move || {
        let node = Node { outputs: vec![list("count")], doc: "Planted beats.", ..Node::new(mr_core::instance_maker(|_| Box::new(Beats(0)))) };
        node.formed(Beats::forms(), apis.0, None)
    };
    let keeper = move || {
        let node = Node {
            inputs: vec![list("count")],
            outputs: vec![list("total"), list("last")],
            doc: "A planted keeper.",
            ..Node::new(mr_core::instance_maker(|_| Box::<Keeper>::default()))
        };
        node.formed(Keeper::forms(), apis.0, None)
    };
    lib.nodes_mut().extend([(Planted::Beats.name(), mr_core::node_maker(beats)), (Planted::Keeper.name(), mr_core::node_maker(keeper))]);
    lib.nodes_mut().extend([(Planted::Counter.name(), mr_core::node_maker(counter)), (Planted::Reader.name(), mr_core::node_maker(reader))]);
    lib
}

/// One counter read by two readers: each run it is called once, and both give its one count.
#[test]
fn a_function_called_one_at_a_time_runs_once_a_run_for_two_readers() {
    let pipeline = built(|s| {
        let n = s.add(Planted::Counter).named("n");
        for reader in ["a", "b"] {
            let r = s.add(Planted::Reader).named(reader);
            r.read(In::count, n.out(Out::count));
            s.output(r.out(Out::out)).named(reader);
        }
    });
    let mut p = CompiledPipeline::compile_with(&pipeline, &library(), Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let out = p.next_stored().unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(CALLS.load(Ordering::SeqCst), 1, "one call for two readers");
    let of = |name: &str| out.iter().find(|(n, _, _)| n == name).map(|(_, words, _)| words.to_vec());
    assert_eq!(of("a"), Some(vec![1]));
    assert_eq!(of("b"), Some(vec![1]));
}

/// What a node instance keeping something is given it takes in once, before either of what it keeps
/// is given, whichever of the two is read, or both.
#[test]
fn a_keeper_takes_in_what_it_is_given_once_whichever_output_is_read() {
    for read in [vec![Out::total], vec![Out::last], vec![Out::last, Out::total]] {
        let pipeline = built(|s| {
            let beats = s.add(Planted::Beats).named("beats");
            let keeper = s.add(Planted::Keeper).named("keeper");
            keeper.read(In::count, beats.out(Out::count));
            for &of in &read {
                s.output(keeper.out(of)).named(of.name());
            }
        });
        let mut p = CompiledPipeline::compile_with(&pipeline, &library(), Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
        for (total, last) in [(1, 1), (3, 2), (6, 3), (10, 4)] {
            let given = p.next_stored().unwrap_or_else(|f| panic!("{f}"));
            let given: Vec<(String, Vec<u32>)> = given.iter().map(|(n, words, _)| (n.to_string(), words.to_vec())).collect();
            let kept = |of: &Out| (of.name().to_string(), vec![if *of == Out::total { total } else { last }]);
            assert_eq!(given, read.iter().map(kept).collect::<Vec<_>>());
        }
    }
}

const SCREEN: [u32; 2] = [64, 40];

/// The images of a run, and the sources of the builds it ran by.
type Ran = (Vec<(String, Image)>, Vec<String>);

/// The images of the second run of `g` (each run settled), and the sources of the builds it made
/// and runs; `None` where its devices cannot be opened here.
fn run(g: &BuiltPipeline, lib: &Library, options: Options) -> Option<Ran> {
    let mut p = match CompiledPipeline::compile_with(g, lib, options) {
        Err(e) if mr_testing::unopened(&e) => return None,
        made => made.map(mr_testing::running).unwrap_or_else(|e| panic!("{e:?}")),
    };
    mr_parts::set_size(&mut p, SCREEN).unwrap();
    p.run_settled().unwrap();
    let out = p.run_settled().unwrap();
    let backend = mr_testing::fusing_backend(lib).expect("a native API that fuses");
    let plan = p.compiled.plan();
    let made: Vec<&str> = p.compiled.builds().iter().filter(|b| b.how.is_ok()).map(|b| b.function.as_str()).collect();
    let sources = plan.instances.iter().flat_map(|n| backend.sources_of(plan, &n.id).0);
    let sources = sources.filter(|(function, _)| made.contains(&function.as_str())).map(|(_, text)| text).collect();
    Some((mr_parts::images(&out, Some(SCREEN)), sources))
}

/// The nodes of the library whose functions are written in the two forms, each with the call of
/// its function as built code writes it.
const FORMED: [(&str, &str); 3] = [("tone_curve", "NodeInstance::toned("), ("dda", "NodeInstance::cast("), ("lit_shade", "NodeInstance::colour(")];

/// The shipped pipeline walking by `dda` and shading by `lit_shade`, two of `tone_curve` behind it: run
/// stand-alone and built together it gives the same picture, and the builds it then runs call
/// the function of each.
#[test]
fn the_stand_alone_form_and_the_code_built_together_give_the_same_words() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    for (name, _) in FORMED {
        let node = lib.node(name).expect("listed");
        assert_eq!(node.functions.len(), 1, "`{name}`: one function, written in one of the two forms");
    }
    let spine = mr_testing::pipeline("spine");
    for (name, _) in &FORMED[1..] {
        assert!(spine.instances.iter().any(|n| n.node == *name), "the pipeline runs `{name}`");
    }
    // Two of them: the second reads the first at its own cell, so the two are built together.
    let curve = Effect::new(FORMED[0].0, &[]);
    let chain = Chain { effects: vec![curve.clone(), curve], ..Chain::default() };
    let toned = Builder::of(spine, lib.clone()).build(&Default::default(), Some(&chain)).unwrap();
    assert_eq!((toned.chained.len(), toned.unchained), (2, None));
    let g = toned.pipeline;
    let Some((apart, none)) = run(&g, &lib, Options { fuse: false, ..Options::default() }) else {
        eprintln!("SKIPPED: its devices cannot be opened here");
        return;
    };
    let (together, built) = run(&g, &lib, Options::default()).expect("opened above");
    assert!(none.iter().all(|text| FORMED.iter().all(|(_, call)| !text.contains(call))), "unfused, none of the three is built");
    for (name, call) in FORMED {
        assert!(built.iter().any(|text| text.contains(call)), "`{name}`: no build the pipeline runs calls `{call}`");
    }
    assert!(!apart.is_empty(), "the pipeline gives a picture");
    assert!(apart == together, "the code built together gives the stand-alone forms' picture");
}

/// The files of Rust under `dir`, to any depth.
fn sources(dir: &std::path::Path, into: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).map(|e| e.expect("an entry").path()) {
        match entry.is_dir() {
            true => sources(&entry, into),
            false if entry.extension().is_some_and(|x| x == "rs") => into.push(entry),
            false => {}
        }
    }
}

/// The files of Rust of the library's own code under each of `dirs`; what a node type's `tests/`
/// plant is no node of the library.
fn own_code(dirs: &[&str]) -> Vec<std::path::PathBuf> {
    let parts = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![];
    dirs.iter().for_each(|dir| sources(&parts.join(dir), &mut files));
    let nodes = parts.join("nodes");
    files.retain(|f| !f.strip_prefix(&nodes).is_ok_and(|f| f.iter().any(|c| c == "tests")));
    files
}

/// Whether `line` begins a stand-alone form written by hand: an `impl` of `DynInstance`.
fn by_hand(line: &str) -> bool {
    line.strip_prefix("impl").is_some_and(|rest| rest.contains("DynInstance for ") && rest.starts_with(['<', ' ']))
}

/// No node of the library writes its stand-alone form by hand, at any depth of its text: the
/// attribute writes it from the signatures the code built together is called by, so the two cannot
/// state differently what a node does. ([`by_hand`] finds those there are elsewhere: the test
/// below.)
#[test]
fn no_node_writes_its_stand_alone_form_by_hand() {
    let files = own_code(&["nodes"]);
    assert!(!files.is_empty(), "no node's code found");
    let writes = |f: &std::path::PathBuf| std::fs::read_to_string(f).expect("read").lines().any(|l| by_hand(l.trim_start()));
    let written: Vec<_> = files.iter().filter(|f| writes(f)).collect();
    assert!(written.is_empty(), "written by hand, not by `mr_macros::functions`: {written:#?}");
}

/// How many stand-alone forms the library's own code writes by hand ([`by_hand`]). The attribute
/// writes those of the functions it reads.
const BY_HAND: usize = 8;

#[test]
fn the_stand_alone_forms_written_by_hand_only_become_fewer() {
    let files = own_code(&["nodes", "src", "edges", "apis"]);
    let count: usize = files.iter().map(|f| std::fs::read_to_string(f).expect("read").lines().filter(|l| by_hand(l)).count()).sum();
    assert!(count <= BY_HAND, "{count} stand-alone forms are written by hand, {BY_HAND} before: a function is written in one of the two forms");
    assert_eq!(count, BY_HAND, "fewer are written by hand: lower `BY_HAND` to {count}");
}
