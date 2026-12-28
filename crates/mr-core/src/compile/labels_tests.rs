//! Labels of planted node instances: `store` folds changes into its state and states its value
//! labelled,
//! `times` hands changes on multiplied, `show` reads a number, over an asynchronous edge too.
use std::process::Command;

use super::*;
use crate::{
    Node, Domain, DynInstance, FnDecl, Io, KnobDecl, Out, Port, Read, Value, Write, far::Code, input::InputElement,
    label::Label, model::Access, pipeline::Pipeline,
};

crate::parts! {
    Planted {
        Times = "times", Store = "store", Show = "show", Shown = "shown",
        ShowsItself = "shows_itself", Counts = "counts",
    }
}

struct Steps(Vec<u32>);

fn steps(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Steps>().expect("steps").0.clone();
    let stored = crate::Stored::new(1, upload, |w, _, _| Box::new(Steps(w.to_vec())));
    Port::of::<Steps>(name).stored(stored).changes(crate::end_to_end)
}

fn num(name: &'static str) -> Port {
    let upload = |v: &Value| vec![*v.downcast_ref::<u32>().expect("a number")];
    Port::of::<u32>(name).stored(crate::Stored::new(1, upload, |w, _, _| Box::new(w.first().copied().unwrap_or(0))))
}

struct Store(u32);
impl DynInstance for Store {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0 += io.input::<Steps>(0).0.iter().sum::<u32>();
        io.put(0, self.0);
    }
}

struct ShowsItself(Store);
impl DynInstance for ShowsItself {
    fn call(&mut self, f: usize, io: &mut Io) {
        match f {
            0 => self.0.call(f, io),
            _ => {
                let v = *io.input::<u32>(1);
                io.put(1, v);
            }
        }
    }
}

struct Times(u32);
impl DynInstance for Times {
    fn call(&mut self, _: usize, io: &mut Io) {
        let all = io.input::<Steps>(0).0.iter().map(|v| v * self.0).collect();
        io.put(0, Steps(all));
    }
}

struct Show;
impl DynInstance for Show {
    fn call(&mut self, _: usize, io: &mut Io) {
        let v = *io.input::<u32>(0);
        io.put(0, v);
    }
}

fn apis() -> Vec<(&'static str, crate::ApiDecl)> {
    super::tests::apis().into_iter().filter(|a| a.0 == "native").collect()
}

const BY: KnobDecl = KnobDecl { name: "by", default: Some(1.0), doc: "how many times", range: Some((0.0, 9.0)), step: 1.0, ..KnobDecl::NONE };

/// The planted library; `labelled`: whether `store` and `shown` ask; `digest`: that of `store`'s
/// code.
fn library(labelled: bool, digest: &str) -> Library {
    let read = |input| Read::Input { input, how: Access::AtAny };
    let one = Write::Output { port: 0, how: Out::One };
    let once = |reads: Vec<Read>, writes: Vec<Write>| {
        vec![FnDecl { reads, writes, apis: vec!["native"], ..FnDecl::new("f", Domain::Once) }]
    };
    let out = |p: Port| if labelled { p.labelled() } else { p };
    let store = Node {
        inputs: vec![steps("changes")],
        outputs: vec![out(num("out"))],
        functions: once(vec![read(0), Read::State], vec![Write::State, one]),
        knobs: vec![BY],
        doc: "",
        ..Node::new(crate::instance_maker(|_| Box::new(Store(0))))
    };
    let times = Node {
        inputs: vec![steps("in")],
        outputs: vec![steps("out")],
        functions: once(vec![read(0)], vec![one]),
        knobs: vec![BY],
        doc: "",
        ..Node::new(crate::instance_maker(|k| Box::new(Times(k.get("by") as u32))))
    };
    let shows = |labelled: bool| Node {
        inputs: vec![num("in")],
        outputs: vec![if labelled { out(num("out")) } else { num("out") }],
        functions: vec![FnDecl { pure: true, ..once(vec![read(0)], vec![one]).remove(0) }],
        doc: "",
        ..Node::new(crate::instance_maker(|_| Box::new(Show)))
    };
    // Its state goes on by a number that is no change.
    let mut counts = shows(true);
    counts.functions = once(vec![read(0), Read::State], vec![Write::State, one]);
    // `store`, with a function showing what it reads of the node instance's own output, touching no
    // state: it runs apart from the node instance's other.
    let mut shows_itself = store.clone();
    shows_itself.inputs.push(num("seen").reads_own(crate::PortRole::of("out")));
    shows_itself.outputs.push(out(num("shown")));
    let show = FnDecl { reads: vec![read(1)], writes: vec![Write::Output { port: 1, how: Out::One }], pure: true, apis: vec!["native"], ..FnDecl::new("show", Domain::Once) };
    shows_itself.functions.push(show);
    shows_itself.new = crate::instance_maker(|_| Box::new(ShowsItself(Store(0))));
    let all = [("store", store), ("times", times), ("show", shows(false)), ("shown", shows(true)), ("counts", counts), ("shows_itself", shows_itself)];
    let names: Vec<&str> = all.iter().map(|c| c.0).collect();
    let digests: Vec<(&str, &str)> = names.iter().map(|n| (*n, if *n == "store" { digest } else { "d" })).chain([("core", "c")]).collect();
    let own: Vec<[&str; 1]> = names.iter().map(|n| [*n]).collect();
    let runs: Vec<(&str, &[&str])> = names.iter().zip(&own).map(|(n, o)| (*n, &o[..])).collect();
    let code = Code::of(&digests, &runs, &["core"], &[]);
    let made = all.into_iter().map(|(n, c)| (n, crate::node_maker(move || c.clone()))).collect();
    Library::new(made, vec![], apis()).with_code(code)
}

fn built(compiled_pipeline: impl FnOnce(&Pipeline)) -> BuiltPipeline {
    let s = Pipeline::default();
    compiled_pipeline(&s);
    s.built().unwrap_or_else(|e| panic!("{e}"))
}

/// `k` -> `times` -> `store` -> `show`, the last edge asynchronous if so said.
fn stored(asynchronous: bool, by: i32) -> BuiltPipeline {
    built(|s| {
        let t = s.add(Planted::Times).named("t").knob("by", by);
        t.read("in", s.input("Steps").named("k"));
        let store = s.add(Planted::Store).named("store");
        store.read("changes", t.out("out"));
        let show = s.add(Planted::Show).named("show");
        let read = show.read("in", store.out("out"));
        if asynchronous {
            read.asynchronous();
        }
        s.output(show.out("out")).named("out");
    })
}

fn compiled(g: &BuiltPipeline, lib: &Library) -> CompiledPipeline {
    let options = Options { deterministic: true, ..Options::default() };
    CompiledPipeline::compile_with(g, lib, options).unwrap_or_else(|e| panic!("{e:?}"))
}

fn set(p: &mut CompiledPipeline, words: &[u32]) {
    p.set_input("k", &InputElement::of("Steps", &[]), words.to_vec()).unwrap();
}

/// The one label of `p` after a run, or after enough that what was set came through.
fn label(p: &mut CompiledPipeline) -> Result<Label, String> {
    for _ in 0..4 {
        p.next_values().unwrap();
    }
    let all = p.labels();
    assert_eq!(all.len(), 1, "{all:?}");
    all[0].2.clone()
}

/// The label of `store` in a pipeline of its own given `changes`, one after another.
fn of(asynchronous: bool, by: i32, digest: &str, changes: &[&[u32]]) -> Label {
    let mut p = compiled(&stored(asynchronous, by), &library(true, digest));
    changes.iter().for_each(|c| set(&mut p, c));
    label(&mut p).unwrap()
}

const CHILD: &str = "MR_LABELS_CHILD";

#[test]
fn the_same_world_gives_the_same_label_in_two_processes() {
    let here = [false, true].map(|a| of(a, 2, "d", &[&[1, 2, 3], &[4]]).to_string()).join(" ");
    if std::env::var_os(CHILD).is_some() {
        println!("labels: {here}.");
        return;
    }
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "compile::labels_tests::the_same_world_gives_the_same_label_in_two_processes", "--nocapture"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    let said = String::from_utf8(out.stdout).unwrap();
    assert!(said.contains(&format!("labels: {here}.")), "{here}, there: {said}");
}

#[test]
fn one_changed_cell_knob_or_source_digest_gives_another_label() {
    for a in [false, true] {
        let all = [
            of(a, 2, "d", &[&[1, 2, 3], &[4]]),
            of(a, 2, "d", &[&[1, 2, 7], &[4]]),
            of(a, 2, "d", &[&[1, 2, 3], &[5]]),
            of(a, 2, "d", &[&[1, 2, 3]]),
            of(a, 2, "d", &[]),
            of(a, 3, "d", &[&[1, 2, 3], &[4]]),
            of(a, 2, "e", &[&[1, 2, 3], &[4]]),
        ];
        let apart: std::collections::HashSet<_> = all.iter().collect();
        assert_eq!(apart.len(), all.len(), "{all:?}");
    }
}

/// However many runs take the changes, joined or one by one, and whatever empty ones come between,
/// the label is the same.
#[test]
fn a_label_does_not_tell_how_runs_found_the_changes() {
    for a in [false, true] {
        let mut p = compiled(&stored(a, 2), &library(true, "d"));
        for c in [&[1, 2, 3][..], &[], &[4], &[]] {
            set(&mut p, c);
            p.next_values().unwrap();
        }
        assert_eq!(label(&mut p), Ok(of(a, 2, "d", &[&[1, 2, 3], &[4]])));
    }
}

#[test]
fn what_depends_on_history_has_no_label() {
    let why = |g: &BuiltPipeline| {
        let mut p = compiled(g, &library(true, "d"));
        label(&mut p).unwrap_err()
    };
    let read_by = |reader: Planted, late: bool| built(|s| {
        let store = s.add(Planted::Times).named("t");
        store.read("in", s.input("Steps").named("k"));
        let sum = s.add(reader).named("sum");
        let e = sum.read("in", s.input("u32").named("n"));
        if late {
            e.late();
        }
        s.output(sum.out("out")).named("out");
    });
    assert!(why(&read_by(Planted::Shown, true)).contains("late edge"));
    assert!(why(&read_by(Planted::Counts, false)).contains("goes on from its own state"));
    let mut plain = compiled(&read_by(Planted::Shown, false), &library(true, "d"));
    assert!(label(&mut plain).is_ok());
    // Its own value, read a run late.
    let ring = built(|s| {
        let sum = s.add(Planted::Shown).named("sum");
        sum.read("in", sum.out("out")).late();
        s.output(sum.out("out")).named("out");
    });
    assert!(why(&ring).contains("late edge"));
    // The same through another part, no edge of it late.
    let ring = built(|s| {
        let (sum, back) = (s.add(Planted::Shown).named("sum"), s.add(Planted::Show).named("back"));
        back.read("in", sum.out("out")).asynchronous();
        sum.read("in", back.out("out")).asynchronous();
        s.output(sum.out("out")).named("out");
    });
    let said = why(&ring);
    assert!(said.contains("on a cycle"), "{said}");
}

#[test]
fn code_of_no_known_digest_has_no_label() {
    let lib = library(true, "d");
    let bare = Library::new(lib.nodes().to_vec(), vec![], apis());
    let mut p = compiled(&stored(false, 1), &bare);
    assert!(label(&mut p).unwrap_err().contains("no digest of the code"));
}

/// A state that started over has no label until its input is given whole, and then the one a
/// pipeline begun with that value has.
#[test]
fn a_state_started_over_is_labelled_once_given_whole() {
    for a in [false, true] {
        let mut p = compiled(&stored(a, 2), &library(true, "d"));
        set(&mut p, &[1, 2]);
        set(&mut p, &[3]);
        let before = label(&mut p).unwrap();
        p.start_over("store").unwrap();
        assert!(label(&mut p).unwrap_err().contains("given whole"), "asynchronous: {a}");
        assert_eq!(p.restarted(), ["k"]);
        set(&mut p, &[1, 2, 3]);
        let after = label(&mut p).unwrap();
        assert_eq!(after, of(a, 2, "d", &[&[1, 2, 3]]));
        assert_ne!(after, before, "joined, it is told apart from what it was given piece by piece");
    }
}

/// A knob set before a state that goes on leaves in it what was made with both values.
#[test]
fn a_knob_set_behind_a_state_leaves_it_no_label_until_it_starts_over() {
    for a in [false, true] {
        let mut p = compiled(&stored(a, 2), &library(true, "d"));
        set(&mut p, &[1]);
        label(&mut p).unwrap();
        p.set_knob("t", "by", 3.0).unwrap();
        set(&mut p, &[4]);
        assert!(label(&mut p).unwrap_err().contains("made otherwise"), "asynchronous: {a}");
        p.start_over("store").unwrap();
        p.restarted();
        set(&mut p, &[1, 4]);
        assert_eq!(label(&mut p), Ok(of(a, 3, "d", &[&[1, 4]])));
    }
}

/// A label asked for since is that of a value a section gave before it was, and stands on.
#[test]
fn a_label_asked_for_since_is_that_of_a_value_given_before() {
    let shown = |asked: bool| {
        built(|s| {
            let (first, last) = (s.add(Planted::Show).named("first"), s.add(Planted::Show).named("last"));
            first.read("in", s.input(&num("").category_name()).named("n"));
            last.read("in", first.out("out")).asynchronous();
            s.output(last.out("out")).named("out");
            if asked {
                let shown = s.add(Planted::Shown).named("shown");
                shown.read("in", last.out("out"));
                s.output(shown.out("out")).named("labelled");
            }
        })
    };
    let begun = |asked: bool| {
        let mut p = compiled(&shown(asked), &library(true, "d"));
        p.set_input("n", &InputElement::of(&num("").category_name(), &[]), vec![5]).unwrap();
        (0..4).for_each(|_| _ = p.next_values().unwrap());
        p
    };
    let mut p = begun(false);
    p.take_pipeline(&shown(true));
    // Taken over by the first run after its pipelines are built.
    let began = std::time::Instant::now();
    while p.took_pipeline().is_none() {
        assert!(began.elapsed().as_secs() < 20, "never taken over");
        p.next_values().unwrap();
    }
    let since = label(&mut p);
    assert_eq!((since.is_ok(), &since), (true, &label(&mut begun(true))));
}

/// How many values were digested on this thread is counted by [`crate::label::digested`].
#[test]
fn nothing_is_digested_where_no_node_asks() {
    for a in [false, true] {
        let count = |labelled: bool| {
            let before = crate::label::digested();
            let mut p = compiled(&stored(a, 2), &library(labelled, "d"));
            set(&mut p, &[1, 2, 3]);
            (0..4).for_each(|_| _ = p.next_values().unwrap());
            assert_eq!(p.labels().is_empty(), !labelled);
            crate::label::digested() - before
        };
        assert_eq!(count(false), 0);
        assert!(count(true) > 0);
    }
}

/// Another pipeline taken over by the running compiled pipeline: what goes on keeps its label.
#[test]
fn a_pipeline_compiled_anew_goes_on_with_its_labels() {
    for a in [false, true] {
        let mut p = compiled(&stored(a, 2), &library(true, "d"));
        set(&mut p, &[1, 2]);
        let before = label(&mut p).unwrap();
        p.observe(1, Some("seen")).unwrap();
        assert_eq!(label(&mut p), Ok(before));
        set(&mut p, &[3]);
        assert_eq!(label(&mut p), Ok(of(a, 2, "d", &[&[1, 2], &[3]])));
    }
}

/// A node instance two parts hold, a function of it running apart from its other, has each of its
/// labelled outputs labelled once, by the part writing it, and as where the two parts are one
/// (in lockstep, merged): the label tells what a value is made of, not which part made it.
#[test]
fn a_node_two_parts_hold_labels_each_output_once() {
    let g = built(|s| {
        let t = s.add(Planted::Times).named("t").knob("by", 2);
        t.read("in", s.input("Steps").named("k"));
        let n = s.add(Planted::ShowsItself).named("n");
        n.read("changes", t.out("out"));
        let show = s.add(Planted::Show).named("show");
        show.read("in", n.out("shown")).asynchronous();
        s.output(show.out("out")).named("out");
    });
    let labels = |merge: crate::Merge| {
        let options = Options { deterministic: true, merge, ..Options::default() };
        let mut p = CompiledPipeline::compile_with(&g, &library(true, "d"), options).unwrap_or_else(|e| panic!("{e:?}"));
        set(&mut p, &[1, 2]);
        for _ in 0..6 {
            p.next_values().unwrap();
        }
        let mut all = p.labels();
        all.sort_by(|a, b| a.1.cmp(&b.1));
        (p.producers.len(), all)
    };
    let (apart, two) = labels(crate::Merge::Off);
    let (merged, one) = labels(Options::default().merge);
    assert_eq!((apart, merged), (2, 1), "two parts hold the node instance, or one");
    let named: Vec<(&str, &str, bool)> = two.iter().map(|l| (l.0.as_str(), l.1.as_str(), l.2.is_ok())).collect();
    assert_eq!(named, [("n", "out", true), ("n", "shown", true)], "{two:?}");
    assert_eq!(two, one);
}

