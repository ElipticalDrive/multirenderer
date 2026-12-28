//! What planted node instances keep on disk and are given back: `store` adds up the changes it
//! takes in and says how often it had to; `tens`, of the same ports, keeps only whole tens;
//! `square` holds no state. Each scene runs in processes of its own (this test run again), so that
//! what they share is the directory alone, one of the scene's own.
use std::{
    path::{Path, PathBuf},
    process::Command,
};

use super::*;
use crate::{
    Node, Domain, DynInstance, FnDecl, Io, KnobDecl, Out, Port, Read, Stored, Value, Write,
    far::Code,
    input::InputElement,
    known::{Expect, KnownRun, Known, given},
    model::Access,
    on_disk::{DATA_DIR, written},
    pipeline::Pipeline,
};

crate::parts! {
    Planted {
        Show = "show", Store = "store", ShowsKept = "shows_kept", Square = "square", Tens = "tens",
    }
}

struct Steps(Vec<u32>);

fn steps(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Steps>().expect("steps").0.clone();
    Port::of::<Steps>(name).stored(Stored::new(1, upload, |w, _, _| Box::new(Steps(w.to_vec())))).changes(crate::end_to_end)
}

/// A sum, or none: the empty value.
struct Sum(Vec<u32>);

fn sum(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Sum>().expect("a sum").0.clone();
    Port::of::<Sum>(name).stored(Stored::new(1, upload, |w, _, _| Box::new(Sum(w.to_vec()))))
}

fn num(name: &'static str) -> Port {
    let upload = |v: &Value| vec![*v.downcast_ref::<u32>().expect("a number")];
    Port::of::<u32>(name).stored(Stored::new(1, upload, |w, _, _| Box::new(w.first().copied().unwrap_or(0))))
}

/// Its sum and how often it added; it keeps every `whole` of the sum, times `by`.
struct Store {
    sum: u32,
    built: u32,
    whole: u32,
    by: u32,
    /// It takes in what it kept beside what it is given, not in its place.
    beside: bool,
}

impl DynInstance for Store {
    fn call(&mut self, _: usize, io: &mut Io) {
        let kept = io.input_if::<Sum>(1).and_then(|k| k.0.first().copied());
        if let Some(kept) = kept {
            self.sum = kept;
        }
        let steps = &io.input::<Steps>(0).0;
        if (kept.is_none() || self.beside) && !steps.is_empty() {
            self.sum = (self.sum + steps.iter().sum::<u32>() * self.by) / self.whole * self.whole;
            self.built += 1;
        }
        io.put(0, Sum(vec![self.sum]));
        io.put(1, self.built);
    }
}

/// Its number squared; how often it was not given that.
struct Square;
static SQUARED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
impl DynInstance for Square {
    fn call(&mut self, _: usize, io: &mut Io) {
        use std::sync::atomic::Ordering::Relaxed;
        let n = *io.input::<u32>(0);
        let square = io.input_if::<Sum>(1).and_then(|k| k.0.first().copied()).unwrap_or_else(|| {
            SQUARED.fetch_add(1, Relaxed);
            n * n
        });
        io.put(0, Sum(vec![square]));
        io.put(1, SQUARED.load(Relaxed));
    }
}

struct Show;
impl DynInstance for Show {
    fn call(&mut self, _: usize, io: &mut Io) {
        let v = io.input::<Sum>(0).0.clone();
        io.put(0, Sum(v));
        let v = *io.input::<u32>(1);
        io.put(1, v);
    }
}

const BY: KnobDecl = KnobDecl { name: "by", default: Some(1.0), doc: "how many times", range: Some((1.0, 9.0)), step: 1.0, ..KnobDecl::NONE };

fn read(input: usize) -> Read {
    Read::Input { input, how: Access::AtAny }
}

/// A node reading `inputs` and writing `outputs`, holding state or not.
fn node(inputs: Vec<Port>, outputs: Vec<Port>, state: bool, new: impl Fn(&crate::Knobs) -> Box<dyn DynInstance> + Send + Sync + 'static) -> Node {
    let reads = (0..inputs.len()).map(read).chain(state.then_some(Read::State)).collect();
    let writes = (0..outputs.len()).map(|port| Write::Output { port, how: Out::One }).chain(state.then_some(Write::State)).collect();
    let f = FnDecl { reads, writes, apis: vec!["native"], ..FnDecl::new("f", Domain::Once) };
    Node { inputs, outputs, functions: vec![f], doc: "", ..Node::new(crate::instance_maker(new)) }
}

fn keeps(whole: u32, beside: bool) -> Node {
    let new = move |k: &crate::Knobs| Box::new(Store { sum: 0, built: 0, whole, by: k.get("by") as u32, beside }) as Box<dyn DynInstance>;
    let kept = sum("kept").optional().kept_as(crate::PortRole::of("out"));
    Node { knobs: vec![BY], ..node(vec![steps("changes"), kept], vec![sum("out"), num("built")], true, new) }
}

/// [`Store`] with a function `show` giving as `shown` what it reads as `seen`: called on an object
/// of its own where it runs apart.
struct ShowsKept(Box<dyn DynInstance>);
impl DynInstance for ShowsKept {
    fn call(&mut self, f: usize, io: &mut Io) {
        match f {
            0 => self.0.call(f, io),
            _ => {
                let v = *io.input::<u32>(2);
                io.put(2, v);
            }
        }
    }
}

/// `store` with a function showing what it reads of the node instance's own `built`, touching no
/// state: it runs apart from the one that keeps. `kept`: it reads what was kept too.
fn shows_kept(kept: bool) -> Node {
    let mut c = keeps(1, false);
    c.inputs.push(num("seen").reads_own(crate::PortRole::of("built")));
    c.outputs.push(num("shown"));
    let reads = std::iter::once(read(2)).chain(kept.then(|| read(1))).collect();
    c.functions.push(FnDecl { reads, writes: vec![Write::Output { port: 2, how: Out::One }], apis: vec!["native"], ..FnDecl::new("show", Domain::Once) });
    let new = c.new.clone();
    c.new = crate::instance_maker(move |k| Box::new(ShowsKept(new(k))));
    c
}

fn library() -> Library {
    let square = node(vec![num("n"), sum("kept").optional().kept_as(crate::PortRole::of("out"))], vec![sum("out"), num("built")], false, |_| Box::new(Square));
    let shown = node(vec![sum("in"), num("built")], vec![sum("out"), num("built")], false, |_| Box::new(Show));
    of(vec![("store", keeps(1, false)), ("tens", keeps(10, false)), ("square", square), ("show", shown), ("shows_kept", shows_kept(false))])
}

/// The library of `all`, the code of each of a digest of its own.
fn of(all: Vec<(&'static str, Node)>) -> Library {
    let names: Vec<&str> = all.iter().map(|c| c.0).collect();
    let digests: Vec<(&str, &str)> = names.iter().map(|n| (*n, *n)).chain([("core", "c")]).collect();
    let own: Vec<[&str; 1]> = names.iter().map(|n| [*n]).collect();
    let runs: Vec<(&str, &[&str])> = names.iter().zip(&own).map(|(n, o)| (*n, &o[..])).collect();
    let code = Code::of(&digests, &runs, &["core"], &[]);
    let made = all.into_iter().map(|(n, c)| (n, crate::node_maker(move || c.clone()))).collect();
    let apis = super::tests::apis().into_iter().filter(|a| a.0 == "native").collect();
    Library::new(made, vec![], apis).with_code(code)
}

/// `k` -> `keeper`, a `node` -> `show`, over asynchronous edges if so said.
fn shown(node: Planted, asynchronous: bool) -> BuiltPipeline {
    let s = Pipeline::default();
    let keeper = s.add(node).named("keeper");
    match node {
        Planted::Square => keeper.read("n", s.input("u32").named("k")),
        _ => keeper.read("changes", s.input("Steps").named("k")),
    };
    let show = s.add(Planted::Show).named("show");
    for (to, from) in [("in", "out"), ("built", "built")] {
        let read = show.read(to, keeper.out(from));
        if asynchronous {
            read.asynchronous();
        }
        s.output(show.out(if to == "in" { "out" } else { to })).named(from);
    }
    if node == Planted::ShowsKept {
        s.output(keeper.out("shown")).named("shown");
    }
    s.built().unwrap_or_else(|e| panic!("{e}"))
}

fn options() -> Options {
    Options { deterministic: true, ..Options::default() }
}

fn compiled(node: Planted) -> CompiledPipeline {
    CompiledPipeline::compile_with(&shown(node, true), &library(), options()).unwrap_or_else(|e| panic!("{e:?}"))
}

fn set(p: &mut CompiledPipeline, words: &[u32]) {
    let ty = p.inputs()[0].1.clone();
    p.set_input("k", &InputElement::of(&ty, &[]), words.to_vec()).unwrap();
}

/// What `p` shows once what was set came through and what it keeps is written: the sum, and how
/// often the node instance made it itself.
fn seen(p: &mut CompiledPipeline) -> [u32; 2] {
    let mut out = vec![];
    for _ in 0..4 {
        out = p.next_values().unwrap_or_else(|e| panic!("{e}"));
    }
    written();
    let of = |name: &str| out.iter().find(|o| o.name == name).unwrap().words[0];
    [of("out"), of("built")]
}

/// A pipeline of `node` given `changes` one after another, each seen.
fn given_each(node: Planted, changes: &[&[u32]]) -> Vec<[u32; 2]> {
    let mut p = compiled(node);
    changes.iter().map(|c| {
        set(&mut p, c);
        seen(&mut p)
    }).collect()
}

const CHILD: &str = "MR_KEPT_CHILD";

/// A directory of the scene's own, removed as it ends.
struct Dir(mr_seeded::Scratch);

impl Dir {
    fn new(name: &str) -> Dir {
        Dir(mr_seeded::Scratch::new(&format!("kept-{name}")))
    }
    fn files(&self) -> Vec<PathBuf> {
        files(&self.0)
    }
}

/// The files kept under `dir`.
fn files(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir.join("mr-data")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort();
    all
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs act `act` of the scene `test` in a process of its own, its data under `dir`: what it said
/// ([`act`]), and on its error stream.
fn process(test: &str, act: &str, dir: &Path) -> (String, String) {
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("compile::kept_data_tests::{test}"), "--nocapture"])
        .envs([(CHILD, act.as_ref()), (DATA_DIR, dir.as_os_str())])
        .output()
        .unwrap();
    let (said, errors) = (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned());
    let said = said.lines().find_map(|l| l.split_once("said: ")).map(|s| s.1.to_string());
    (said.unwrap_or_else(|| panic!("{act} said nothing: {errors}")), errors)
}

/// In a process of a scene, the act it is to do.
fn act() -> Option<String> {
    std::env::var(CHILD).ok()
}

fn say(what: impl std::fmt::Debug) {
    println!("\nsaid: {what:?}");
}

/// The counting node instance builds once over two processes, which each give it the same data;
/// what changes after, or was joined to it before anything ran, is in what it answers.
#[test]
fn what_was_kept_is_made_once_over_two_processes_and_no_change_is_lost() {
    match act().as_deref() {
        Some("each") => return say(given_each(Planted::Store, &[&[1, 2], &[4]])),
        Some("other") => return say(given_each(Planted::Store, &[&[1, 2], &[5]])),
        Some("at once") => {
            let mut p = compiled(Planted::Store);
            [&[1, 2][..], &[4], &[8]].iter().for_each(|c| set(&mut p, c));
            return say(seen(&mut p));
        }
        _ => {}
    }
    let dir = Dir::new("twice");
    let run = |act: &str| process("what_was_kept_is_made_once_over_two_processes_and_no_change_is_lost", act, &dir.0).0;
    assert_eq!(run("each"), "[[3, 1], [7, 2]]");
    assert_eq!(dir.files().len(), 2);
    assert_eq!(run("each"), "[[3, 0], [7, 1]]", "given back what it began with, and the change after added to it");
    assert_eq!(run("other"), "[[3, 0], [8, 1]]");
    assert_eq!(run("at once"), "[15, 1]", "data nothing was kept of");
    assert_eq!(run("at once"), "[15, 0]", "and now it is");
}

/// A node instance two parts hold, a function of it running apart from the one that keeps, keeps
/// and is given back once, in the part writing what is kept: as the node instance with no such
/// function.
#[test]
fn a_node_two_parts_hold_keeps_and_is_given_back_once() {
    if act().is_some() {
        let p = compiled(Planted::ShowsKept);
        assert_eq!(p.producers.len(), 3, "the node instance's part, its function's, and the one showing");
        return say(given_each(Planted::ShowsKept, &[&[1, 2], &[4]]));
    }
    let dir = Dir::new("two-parts");
    let run = || process("a_node_two_parts_hold_keeps_and_is_given_back_once", "each", &dir.0).0;
    assert_eq!(run(), "[[3, 1], [7, 2]]");
    assert_eq!(dir.files().len(), 2);
    assert_eq!(run(), "[[3, 0], [7, 1]]", "given back what it began with, and the change after added to it");
    // A function reading what was kept apart from the one writing it: refused, by name.
    let all = refused(true, |c| *c = shows_kept(true));
    assert!(all.iter().any(|e| e.starts_with("keeper: ") && e.contains("runs apart from the one writing `out`")), "{all:?}");
}

/// However many changes come, a node instance keeps what it began with and what it holds last.
#[test]
fn a_later_value_takes_the_place_of_the_one_before_it_but_not_of_the_first() {
    if act().is_some() {
        return say(given_each(Planted::Store, &[&[1], &[2], &[3], &[4], &[5]]).len());
    }
    let dir = Dir::new("later");
    process("a_later_value_takes_the_place_of_the_one_before_it_but_not_of_the_first", "", &dir.0);
    let mut sums: Vec<u8> = dir.files().iter().map(|f| std::fs::read(f).unwrap()).map(|b| b[b.len() - 4]).collect();
    sums.sort();
    assert_eq!(sums, [1, 15]);
}

/// The node `to` in the place of the one that runs, given the data again as it asks.
fn swapped(p: &mut CompiledPipeline, to: Planted, data: &[u32]) -> [u32; 2] {
    p.take_pipeline(&shown(to, true));
    p.next_values().unwrap();
    assert_eq!(p.took_pipeline(), Some(Ok(())));
    assert_eq!(p.restarted(), ["k"]);
    set(p, data);
    seen(p)
}

/// Swapped away and back a node instance reads its own file; the node between reads it too, though
/// it would make another value itself, and leaves none under its own name for it.
#[test]
fn swapped_away_and_back_a_node_instance_reads_its_file_and_another_node_reads_it_too() {
    match act().as_deref() {
        Some("swap") => {
            let mut p = compiled(Planted::Store);
            set(&mut p, &[6, 7]);
            let first = seen(&mut p);
            let between = swapped(&mut p, Planted::Tens, &[6, 7]);
            return say([first, between, swapped(&mut p, Planted::Store, &[6, 7])]);
        }
        Some("at once") => {
            let mut p = compiled(Planted::Store);
            [&[6, 7][..], &[4]].iter().for_each(|c| set(&mut p, c));
            return say(seen(&mut p));
        }
        Some(node) => return say(given_each(if node == "tens" { Planted::Tens } else { Planted::Store }, &[&[6, 7], &[4]])),
        None => {}
    }
    let test = "swapped_away_and_back_a_node_instance_reads_its_file_and_another_node_reads_it_too";
    let dir = Dir::new("swap");
    assert_eq!(process(test, "swap", &dir.0).0, "[[13, 1], [13, 0], [13, 0]]");
    assert_eq!(dir.files().len(), 1, "one value of one data");
    // A lossy maker's file is read by one that would lose nothing, and what that makes from it is
    // not kept as what it makes from the data.
    let dir = Dir::new("lossy");
    assert_eq!(process(test, "tens", &dir.0).0, "[[10, 1], [10, 2]]");
    assert_eq!(process(test, "store", &dir.0).0, "[[10, 0], [14, 1]]");
    dir.files().iter().filter(|f| std::fs::read(f).unwrap().windows(10).any(|w| w == b"maker tens")).for_each(|f| std::fs::remove_file(f).unwrap());
    assert_eq!(dir.files().len(), 1, "what `store` made of it with the change");
    assert_eq!(process(test, "store", &dir.0).0, "[[13, 1], [17, 2]]", "nothing of it is given back for the data");
    let dir = Dir::new("begun");
    process(test, "tens", &dir.0);
    process(test, "store", &dir.0);
    dir.files().iter().filter(|f| std::fs::read(f).unwrap().windows(10).any(|w| w == b"maker tens")).for_each(|f| std::fs::remove_file(f).unwrap());
    assert_eq!(process(test, "at once", &dir.0).0, "[17, 1]", "nor for the data with the change");
}

/// A node instance at another setting of a knob of its own makes its value anew: the knob does
/// something.
#[test]
fn a_node_reads_no_file_of_its_own_at_other_settings() {
    if act().is_some() {
        let mut p = compiled(Planted::Store);
        let mut at = |by: f64| {
            p.set_knob("keeper", "by", by).unwrap();
            p.restarted();
            set(&mut p, &[1, 2]);
            seen(&mut p)
        };
        return say([at(2.0), at(3.0), at(2.0)]);
    }
    let dir = Dir::new("settings");
    let (said, _) = process("a_node_reads_no_file_of_its_own_at_other_settings", "", &dir.0);
    assert_eq!(said, "[[6, 1], [9, 1], [6, 0]]");
}

/// A node instance without state is given back the value of its data as often as that is another,
/// and holds it while it stands.
#[test]
fn a_node_without_state_is_given_back_each_value_it_kept() {
    match act().as_deref() {
        Some("each") => return say(given_each(Planted::Square, &[&[3], &[4], &[3], &[4]])),
        Some(_) => {
            let mut p = compiled(Planted::Square);
            set(&mut p, &[3]);
            let first = seen(&mut p);
            // Read again, these would fail it.
            files(Path::new(&std::env::var_os(DATA_DIR).unwrap())).iter().for_each(|f| std::fs::write(f, "damaged").unwrap());
            set(&mut p, &[3]);
            return say([first, seen(&mut p)]);
        }
        None => {}
    }
    let dir = Dir::new("stateless");
    let run = || process("a_node_without_state_is_given_back_each_value_it_kept", "each", &dir.0).0;
    assert_eq!(run(), "[[9, 1], [16, 2], [9, 2], [16, 2]]");
    assert_eq!(run(), "[[9, 0], [16, 0], [9, 0], [16, 0]]");
    let dir = Dir::new("standing");
    assert_eq!(process("a_node_without_state_is_given_back_each_value_it_kept", "standing", &dir.0).0, "[[9, 1], [9, 1]]");
}

/// What cannot be written is said and the pipeline goes on; a file that is damaged fails it,
/// naming the file and its maker.
#[test]
fn a_failed_write_is_a_warning_and_a_damaged_file_a_failure() {
    match act().as_deref() {
        Some("run") => return say(given_each(Planted::Store, &[&[1, 2]])),
        Some(_) => {
            let mut p = compiled(Planted::Store);
            set(&mut p, &[1, 2]);
            let failed = (0..4).find_map(|_| p.next_values().err()).expect("a damaged file");
            return say(failed.to_string());
        }
        None => {}
    }
    let test = "a_failed_write_is_a_warning_and_a_damaged_file_a_failure";
    let dir = Dir::new("damaged");
    let none = dir.0.join("a file");
    std::fs::write(&none, "").unwrap();
    let (said, errors) = process(test, "run", &none);
    assert_eq!(said, "[[3, 1]]");
    assert!(errors.contains("warning: what `store` made is not kept on disk"), "{errors}");
    process(test, "run", &dir.0);
    let file = dir.files().remove(0);
    let mut bytes = std::fs::read(&file).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    std::fs::write(&file, bytes).unwrap();
    let (said, _) = process(test, "damaged", &dir.0);
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!([&name[..], "keeper", "`store`", "damaged"].iter().all(|w| said.contains(w)), "{said}");
}

/// Why a pipeline of `keeper` is refused, `change` made to the node.
fn refused(asynchronous: bool, change: impl Fn(&mut Node)) -> Vec<String> {
    let mut store = keeps(1, false);
    change(&mut store);
    let lib = library();
    let others = lib.nodes().iter().filter(|c| c.0 != "store").map(|(n, make)| (*n, make()));
    let lib = of(others.chain([("store", store)]).collect());
    let refused = CompiledPipeline::compile_with(&shown(Planted::Store, asynchronous), &lib, options()).err().unwrap_or_default();
    refused.iter().map(|e| format!("{}: {}", e.at, e.reason)).collect()
}

/// Each refusal names the node instance and says what to do.
#[test]
fn a_node_that_cannot_be_given_back_what_it_kept_is_refused() {
    let one = |all: Vec<String>, said: [&str; 2]| {
        assert!(all.iter().any(|e| e.starts_with("keeper: ") && said.iter().all(|s| e.contains(s))), "{said:?}: {all:?}");
    };
    assert_eq!(refused(true, |_| ()), Vec::<String>::new());
    one(refused(false, |_| ()), ["waits for the disk", "over an asynchronous edge"]);
    one(refused(true, |c| c.inputs[1] = num("kept").optional().kept_as(crate::PortRole::of("out"))), ["another type", "declare it of the output's"]);
    one(refused(true, |c| c.inputs[1] = sum("kept").optional().kept_as(crate::PortRole::of("none"))), ["no output of it", "name the output"]);
    one(refused(true, |c| c.inputs[1] = sum("kept").kept_as(crate::PortRole::of("out"))), ["is empty where nothing was", "declare it optional"]);
    let bare = |name| Port::of::<Sum>(name);
    let unstored = |c: &mut Node| (c.inputs[1], c.outputs[0]) = (bare("kept").optional().kept_as(crate::PortRole::of("out")), bare("out"));
    one(refused(true, unstored), ["no stored form", "state one"]);
    // An edge into it, which is the system's to give.
    let s = Pipeline::default();
    let store = s.add(Planted::Store).named("keeper");
    store.read("changes", s.input("Steps").named("k"));
    store.read("kept", s.input("Sum").named("mine"));
    s.output(store.out("out")).named("out");
    let e = CompiledPipeline::compile_with(&s.built().unwrap(), &library(), options()).err().expect("refused");
    assert!(e.iter().any(|e| e.reason.contains("leave it unconnected")), "{e:?}");
}

/// The one check of every node that keeps: given back what it kept, it answers as when it
/// makes that anew. One taking it in beside what it stands for, one leaving out part of it, and one
/// of which nothing can be compared are caught.
#[test]
fn a_node_ignoring_part_of_what_it_kept_is_caught() {
    let one_run = |changes: &[u32], out: u32| KnownRun { inputs: vec![given(Steps(changes.to_vec())), None], expect: vec![Some(Expect::stored(Sum(vec![out]))), None] };
    let known = crate::known::known_maker(move || vec![Known { name: "added up", at: vec![], runs: vec![one_run(&[1, 20], 21), one_run(&[], 21), one_run(&[4], 25)] }]);
    // How often it made its value itself is no answer.
    let checked = |c: Node| {
        let c = Node { outputs: vec![sum("out")], new: alone(c.new.clone()), functions: vec![FnDecl { writes: vec![Write::State, Write::Output { port: 0, how: Out::One }], ..c.functions[0].clone() }], ..c };
        let known = known.clone();
        crate::scoring::given_back(&crate::scoring::Bench::from(of(vec![("store", c.clone())])).knowing("store", move || known()), "store", &c)
    };
    assert_eq!(checked(keeps(1, false)), Ok(6), "of run 0, 1 and 2: those from there on");
    let why = checked(keeps(1, true)).expect_err("caught");
    assert!(["`store`", "`out`", "`kept`", "in that run"].iter().all(|w| why.contains(w)), "{why}");
    // It reads its own file as `tens` would have made it.
    let part = |_: &crate::Knobs| Box::new(Part(Store { sum: 0, built: 0, whole: 1, by: 1, beside: false })) as Box<dyn DynInstance>;
    let why = checked(Node { new: crate::instance_maker(part), ..keeps(1, false) }).expect_err("caught");
    assert!(why.contains("in that run"), "{why}");
    assert!(crate::scoring::given_back(&library().into(), "store", &keeps(1, false)).expect_err("not compared").contains("known answers"));
}

/// A maker of the node instance without its second output.
fn alone(new: crate::MakeInstance) -> crate::MakeInstance {
    crate::instance_maker(move |k| Box::new(Alone(new(k))))
}

struct Alone(Box<dyn DynInstance>);
impl DynInstance for Alone {
    fn call(&mut self, f: usize, io: &mut Io) {
        io.outputs.push(None);
        self.0.call(f, io);
        io.outputs.pop();
    }
}

/// Of what it is given back it takes in the tens alone.
struct Part(Store);
impl DynInstance for Part {
    fn call(&mut self, f: usize, io: &mut Io) {
        let back = io.input_if::<Sum>(1).is_some_and(|k| !k.0.is_empty());
        self.0.call(f, io);
        if back {
            self.0.sum = self.0.sum / 10 * 10;
            io.put(0, Sum(vec![self.0.sum]));
        }
    }
}
