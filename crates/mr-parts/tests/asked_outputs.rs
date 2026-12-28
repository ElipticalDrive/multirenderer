//! An output not asked for is not read back from the device: the plain pipeline on the GPU with its
//! primary hits given as a second output beside the shaded one, both written by the GPU unit.
//! Two pipelines make the same runs, one asked for both outputs, one for the shaded one alone
//! (`CompiledPipeline::want_outputs`): the second reads one value a run and the bytes of the hits
//! fewer (`CompiledPipeline::outputs_read`, `CompiledPipeline::downloaded`), its shaded value the
//! same bit for bit; asked for the hits again after runs that wrote them, it gives their newest
//! value, not the one it read before leaving them out; asked for all again (`None`), both.
//!
//! An output asked for where it lives is not read back: the plain pipeline on the GPU with its
//! primary hits (written by the GPU unit) and its view (an input, on the host) given beside the
//! shaded output. Two pipelines make the same runs, one handing every output out as words, one
//! asked for the shaded output and the view where they live (`CompiledPipeline::give_as`,
//! `Format::Here`): the second downloads the shaded output's bytes fewer
//! (`CompiledPipeline::downloaded`), names its buffer instead (`Output::lives`), which holds the
//! words the first got in the same run (`CompiledPipeline::read_lives`, after the counts); the
//! view, living on the host, comes as its words all the same (the view, a pipeline output, holds
//! the view's number, so its words change each run). The hits left out as well
//! (`CompiledPipeline::want_outputs`), their bytes are not downloaded either. Asked for in memory
//! shared between processes (`Format::Shared`), the shaded output is not downloaded either; the
//! memory given, opened as another pipeline opens it, holds its words, and those of the run before
//! while that is held. Read back in a run before and not made again, it is given in either way all
//! the same.
//!
//! An output not asked for is not computed: asked for the hits alone, the pipeline is compiled
//! anew without the calls the shaded output alone reads, once, and gives the hits of the pipeline
//! computing both, bit for bit; the running pipeline gives the hits each
//! run until the new one takes over (`CompiledPipeline::asking`).
//!
//! Outputs no edge joins, each made by a part of its own: one not asked for, its part runs nothing,
//! nor does what that part alone reads; a part reading the same source goes on at its pace, and the
//! changes the source made meanwhile reach the part left out once it is asked for again, each once;
//! how many values arrived from the source goes on being counted by the part that reads it.
//!
//! What a part gives that nothing reads is not made, though the part runs for something else: of a
//! producer, by a node or by one of a node's functions, and of the caller's section alike. Read
//! again, it is made from then on, and the state made of it starts over.
use std::sync::{Arc, atomic::{AtomicU64, Ordering}};
use std::time::Instant;

use mr_core::compile::{Format, Output, Shared};
use mr_core::{Access, BuiltPipeline, Node, Domain, DynInstance, FnDecl, Io, KnobDecl, Library, Merge, Options, Port, CompiledPipeline, Read, Stored, Value, Write};
use mr_testing::{Runs as _, built, opened, pipeline, show, unopened};
use mr_core::pipeline::Part as _;

mr_core::roles! { in { r#in, with } out { out, more } }

mr_core::parts! {
    Planted {
        Step = "step", Gather = "gather", Beside = "beside", Relay = "relay", Total = "total",
        Relays = "relays",
    }
}

/// The pipeline's shaded output and the two given beside it.
const SHOWN: &str = "image";
const SECOND: &str = "hits";
const VIEW: &str = "seen";

/// The shipped pipeline with `prim.hits` given as a second output, and the view as a third where
/// `view`.
fn outputs(view: bool) -> BuiltPipeline {
    let mut g = pipeline("plain walk.place=gpu prim.place=gpu shade.place=gpu");
    show(&mut g, SECOND, "prim.hits");
    if view {
        show(&mut g, VIEW, "view");
    }
    g
}

/// The pipeline compiled and fed with the tests' world; `None` where no device opens.
fn compiled_pipeline(g: &BuiltPipeline) -> Option<mr_testing::Running> {
    compiled(g, Options::default())
}

/// The pipeline compiled with `options` and fed with the tests' world; `None` where no device
/// opens.
fn compiled(g: &BuiltPipeline, options: Options) -> Option<mr_testing::Running> {
    match CompiledPipeline::compile_with(g, &mr_parts::library(), options) {
        Ok(p) => Some(mr_testing::running(p)),
        Err(e) if unopened(&e) => {
            eprintln!("SKIPPED: {e:?}");
            None
        }
        Err(e) => panic!("{e:?}"),
    }
}

/// One run with the view moved to `shift` (nothing moved when `None`): the outputs given,
/// the values read back and the bytes downloaded.
fn outputs_of(p: &mut mr_testing::Running, shift: Option<f64>) -> (Vec<Output>, usize, usize) {
    if let Some(s) = shift {
        p.compiled().set_input_field("view", "shift", s).unwrap();
    }
    let o = p.outputs().unwrap();
    (o, p.compiled().outputs_read(), p.compiled().downloaded())
}

/// [`outputs_of`], the outputs as their words by name, in their order.
fn one_run(p: &mut mr_testing::Running, shift: Option<f64>) -> (Vec<(String, Vec<u32>)>, usize, usize) {
    let (o, read, bytes) = outputs_of(p, shift);
    (o.iter().map(|o| (o.name.clone(), o.words.to_vec())).collect(), read, bytes)
}

/// The words of output `name` among `o`.
fn of<'a>(o: &'a [(String, Vec<u32>)], name: &str) -> &'a [u32] {
    &o.iter().find(|o| o.0 == name).unwrap_or_else(|| panic!("no output {name}")).1
}

/// Output `name` among `o`.
fn output<'a>(o: &'a [Output], name: &str) -> &'a Output {
    o.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no output {name}"))
}

#[test]
fn an_output_not_asked_for_is_not_read_back_from_the_device() {
    let g = outputs(false);
    let (Some(mut all), Some(mut one)) = (compiled_pipeline(&g), compiled_pipeline(&g)) else { return };
    let names = |o: &[(String, Vec<u32>)]| o.iter().map(|o| o.0.clone()).collect::<Vec<_>>();
    // (1) Both asked for (as a pipeline starts): both read back.
    let first = one_run(&mut all, None);
    assert_eq!(names(&first.0), [SHOWN, SECOND]);
    assert_eq!(first.1, 2);
    assert_eq!(one_run(&mut one, None).0, first.0, "the same first run");
    // (2) One asked for: per run that one alone is read, the hits' bytes not downloaded,
    // its value that of the run asking for both, bit for bit.
    one.compiled().want_outputs(Some(&[SHOWN])).unwrap();
    let shifts = [-0.6, -0.4, -0.2];
    let mut last = first.0.clone();
    for s in shifts {
        let (a, a_read, a_bytes) = one_run(&mut all, Some(s));
        let (b, b_read, b_bytes) = one_run(&mut one, Some(s));
        assert_eq!((a_read, b_read), (2, 1), "shift {s}");
        assert_eq!(names(&b), [SHOWN], "shift {s}");
        assert_eq!(of(&b, SHOWN), of(&a, SHOWN), "shift {s}: the shaded output, bit for bit");
        let hits = 4 * of(&a, SECOND).len();
        assert_eq!(b_bytes + hits, a_bytes, "shift {s}: the hits not downloaded");
        last = a;
    }
    assert_ne!(of(&last, SECOND), of(&first.0, SECOND), "the runs between moved the hits");
    // (3) The hits asked for again after runs that wrote them: their newest value, not the
    // one read before they were left out.
    one.compiled().want_outputs(Some(&[SECOND])).unwrap();
    let (b, b_read, _) = one_run(&mut one, None);
    assert_eq!(b, [(SECOND.to_string(), of(&last, SECOND).to_vec())]);
    assert_eq!(b_read, 1);
    // (4) None: all again, as the run asking for both.
    one.compiled().want_outputs(None).unwrap();
    let (a, _, _) = one_run(&mut all, Some(0.0));
    let (b, b_read, _) = one_run(&mut one, Some(0.0));
    assert_eq!(b, a, "all asked for again: both, as the run asking for both");
    assert_eq!(b_read, 2);
}

#[test]
fn an_output_asked_for_where_it_lives_is_not_read_back() {
    let g = outputs(true);
    let (Some(mut words), Some(mut lives)) = (compiled_pipeline(&g), compiled_pipeline(&g)) else { return };
    assert!(lives.compiled().give_as(&[(SHOWN, Format::Here), ("none", Format::Here)]).unwrap_err().contains("none"));
    lives.compiled().give_as(&[(SHOWN, Format::Here), (VIEW, Format::Here)]).unwrap();
    for s in [None, Some(-0.6), None, Some(-0.4)] {
        let (a, _, a_bytes) = outputs_of(&mut words, s);
        let (b, _, b_bytes) = outputs_of(&mut lives, s);
        let (shown, place) = (output(&a, SHOWN), output(&b, SHOWN));
        assert!(shown.lives.is_none(), "{s:?}: handed out as words unless asked");
        let place = place.lives.clone().unwrap_or_else(|| panic!("{s:?}: the shaded output lives"));
        assert!(output(&b, SHOWN).words.is_empty(), "{s:?}: no words where it lives");
        assert_eq!(place.words, shown.words.len(), "{s:?}: its buffer as long as the words");
        assert_eq!(b_bytes + 4 * shown.words.len(), a_bytes, "{s:?}: the shaded one not read");
        assert_eq!(output(&b, SECOND), output(&a, SECOND), "{s:?}: the hits as words, alike");
        let view = output(&b, VIEW);
        assert!(view.lives.is_none() && !view.words.is_empty(), "{s:?}: on the host: words");
        assert!(view.instead.as_ref().is_some_and(|why| why.contains("on the host")), "{s:?}: why, said: {:?}", view.instead);
        assert_eq!(view.words, output(&a, VIEW).words, "{s:?}: the view's words");
        let held = lives.compiled().read_lives(&place).unwrap();
        assert_eq!(held, &shown.words[..], "{s:?}: its buffer holds the words of the other run");
    }
    // The hits not asked for either: neither they nor the shaded output downloaded.
    lives.compiled().want_outputs(Some(&[SHOWN, VIEW])).unwrap();
    let (a, _, a_bytes) = outputs_of(&mut words, Some(-0.2));
    let (b, _, b_bytes) = outputs_of(&mut lives, Some(-0.2));
    let bytes = |name: &str| 4 * output(&a, name).words.len();
    assert_eq!(b.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), [SHOWN, VIEW]);
    assert_eq!(b_bytes + bytes(SHOWN) + bytes(SECOND), a_bytes, "neither the hits nor the shaded");
    let held = lives.compiled().read_lives(output(&b, SHOWN).lives.as_ref().unwrap()).unwrap();
    assert_eq!(held, &output(&a, SHOWN).words[..]);
}

#[test]
fn an_output_asked_for_shared_is_not_read_back() {
    let g = outputs(true);
    let (Some(mut words), Some(mut shared)) = (compiled_pipeline(&g), compiled_pipeline(&g)) else { return };
    shared.compiled().give_as(&[(SHOWN, Format::Shared), (VIEW, Format::Shared)]).unwrap();
    let mut before: Option<(Shared, Vec<u32>)> = None;
    for s in [None, Some(-0.6), None, Some(-0.4)] {
        let (a, _, a_bytes) = outputs_of(&mut words, s);
        let (b, _, b_bytes) = outputs_of(&mut shared, s);
        let (shown, given) = (output(&a, SHOWN), output(&b, SHOWN));
        if let Some(why) = &given.instead {
            assert_eq!(given.words, shown.words, "refused, it comes as words");
            return eprintln!("SKIPPED: not shared here: {why}");
        }
        assert!(given.words.is_empty(), "{s:?}: no words");
        assert_eq!(b_bytes + 4 * shown.words.len(), a_bytes, "{s:?}: the shaded one not read");
        assert_eq!(output(&b, SECOND), output(&a, SECOND), "{s:?}: the hits as words, alike");
        let view = output(&b, VIEW);
        assert!(view.shared.is_none() && view.words == output(&a, VIEW).words, "{s:?}: on the host: words");
        assert!(view.instead.as_ref().is_some_and(|why| why.contains("on the host")), "{s:?}: why, said: {:?}", view.instead);
        let given = given.shared.clone().expect("shared, or why not");
        assert_eq!(opened(&given).unwrap().words(), shown.words[..], "{s:?}: it holds the words of the other run");
        if let Some((held, was)) = before {
            assert_eq!(opened(&held).unwrap().words(), was, "{s:?}: the one before, still held, as it was");
        }
        before = Some((given, shown.words.to_vec()));
    }
}

/// Read back once and not made again since, a value still lives on its device: asked for there, or
/// in shared memory, after its words, it is given so though nothing runs anew.
#[test]
fn an_output_read_back_before_is_given_where_it_lives_though_nothing_changed() {
    let Some(mut p) = compiled_pipeline(&outputs(false)) else { return };
    for format in [Format::Here, Format::Shared] {
        p.compiled().give_as(&[]).unwrap();
        let words = output(&outputs_of(&mut p, None).0, SHOWN).words.to_vec();
        p.compiled().give_as(&[(SHOWN, format)]).unwrap();
        let given = output(&outputs_of(&mut p, None).0, SHOWN).clone();
        assert!(!given.instead.as_ref().is_some_and(|why| why.contains("on the host")), "{format:?}: {:?}", given.instead);
        let held = match (&given.lives, &given.shared) {
            (Some(lives), _) => p.compiled().read_lives(lives).unwrap(),
            (_, Some(shared)) => opened(shared).unwrap().words().to_vec(),
            _ => return eprintln!("SKIPPED: not shared here: {:?}", given.instead),
        };
        assert!(given.words.is_empty() && held == words, "{format:?}: what was read before");
    }
}

#[test]
fn an_output_not_asked_for_is_not_computed() {
    let g = outputs(false);
    let background = Options { narrow_after: 0, ..Options::default() };
    let (Some(mut all), Some(mut one)) = (compiled_pipeline(&g), compiled(&g, background)) else {
        return;
    };
    let before = one.compiled().calls();
    one_run(&mut all, None);
    one_run(&mut one, None);
    let asked = Instant::now();
    one.compiled().want_outputs(Some(&[SECOND])).unwrap();
    let asking_took = asked.elapsed();
    // The old pipeline runs on until the new one is ready: every run gives the hits.
    let mut all_runs = 0;
    while one.compiled().asking().switches == 0 {
        let (b, _, _) = one_run(&mut one, None);
        assert_eq!(b.iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), [SECOND]);
        all_runs += 1;
        assert!(asked.elapsed().as_secs() < 600, "never taken over");
    }
    let asking = one.compiled().asking();
    let after = one.compiled().calls();
    eprintln!(
        "asked in {asking_took:?}; compiled in {:?}; {all_runs} runs ran meanwhile; calls {} -> {}",
        asking.compiles,
        before.len(),
        after.len()
    );
    assert_eq!((asking.switches, asking.compiles.len()), (1, 1));
    assert_eq!(asking.computes, Some(vec![SECOND.to_string()]));
    let fewer = after.len() < before.len() && after.iter().all(|c| before.contains(c));
    assert!(fewer, "{before:?} -> {after:?}");
    for s in [-0.6, -0.4] {
        let (a, _, _) = one_run(&mut all, Some(s));
        let (b, _, _) = one_run(&mut one, Some(s));
        assert_eq!(of(&b, SECOND), of(&a, SECOND), "shift {s}: the hits, bit for bit");
    }
}

/// A planted list of steps, a type whose values are changes, joined end to end.
struct Steps(Vec<u32>);

fn steps(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Steps>().expect("steps").0.clone();
    Port::of::<Steps>(name).stored(Stored::new(1, upload, |w, _, _| Box::new(Steps(w.to_vec())))).changes(mr_core::end_to_end)
}

/// Every step taken so far.
fn taken(name: &'static str) -> Port {
    let upload = |v: &Value| v.downcast_ref::<Vec<u32>>().expect("numbers").clone();
    Port::of::<Vec<u32>>(name).stored(Stored::new(1, upload, |w, _, _| Box::new(w.to_vec())))
}

/// How many runs each planted node made, by its knob `at`.
type Runs = Arc<[AtomicU64; 5]>;

/// Gives `[n]` in its nth run.
struct Step(Runs, usize);
impl DynInstance for Step {
    fn call(&mut self, _: usize, io: &mut Io) {
        let n = self.0[self.1].fetch_add(1, Ordering::SeqCst) + 1;
        io.write(Out::out, Steps(vec![n as u32]));
    }
}

/// Gives every step it took so far, in the order taken.
struct Gather(Runs, usize, Vec<u32>);
impl DynInstance for Gather {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0[self.1].fetch_add(1, Ordering::SeqCst);
        self.2.extend(&io.read::<Steps>(In::r#in).0);
        io.write(Out::out, self.2.clone());
    }
}

/// The library with the planted `step` and `gather`, counting their runs in `runs`.
fn counting(runs: &Runs) -> Library {
    let mut lib = mr_parts::library();
    let native: Vec<&'static str> = lib.native_apis();
    let planted = |inputs: Vec<Port>, output: Port, new: fn(Runs, usize) -> Box<dyn DynInstance>| {
        let (runs, apis) = (runs.clone(), native.clone());
        mr_core::node_maker(move || {
            let runs = runs.clone();
            Node {
                functions: vec![FnDecl {
                    reads: (0..inputs.len()).map(|input| Read::Input { input, how: Access::AtAny }).collect(),
                    writes: vec![Write::Output { port: 0, how: mr_core::Out::One }],
                    apis: apis.clone(),
                    pure: false,
                    ..FnDecl::new("run", Domain::Once)
                }],
                inputs: inputs.clone(),
                outputs: vec![output.clone()],
                knobs: vec![KnobDecl { name: "at", ..Default::default() }],
                doc: "A planted node instance.",
                ..Node::new(mr_core::instance_maker(move |k| new(runs.clone(), k.get("at") as usize)))
            }
        })
    };
    let step = planted(vec![], steps("out"), |runs, at| Box::new(Step(runs, at)));
    let gather = planted(vec![steps("in")], taken("out"), |runs, at| Box::new(Gather(runs, at, vec![])));
    lib.nodes_mut().extend([("step", step), ("gather", gather)]);
    lib
}

#[test]
fn an_output_a_part_of_its_own_makes_costs_nothing_while_not_asked_for() {
    // `both` is read by `a` and `b`, `alone` by `c`: five parts, three making an output.
    let [both, a, b, alone, c] = [0, 1, 2, 3, 4];
    let g = built(|s| {
        let source = |name, at: usize| s.add(Planted::Step).named(name).knob("at", at as i32);
        let (shared, own) = (source("both", both), source("alone", alone));
        for (name, at, from) in [("a", a, shared), ("b", b, shared), ("c", c, own)] {
            let n = s.add(Planted::Gather).named(name).knob("at", at as i32);
            n.read(In::r#in, from.out(Out::out)).asynchronous();
            s.output(n.out(Out::out)).named(name);
        }
    });
    let runs: Runs = Arc::default();
    // Its producers run once at most after each run of the caller's section.
    let options = Options { narrow_after: 0, deterministic: true, merge: Merge::Off, ..Options::default() };
    let mut p = CompiledPipeline::compile_with(&g, &counting(&runs), options).unwrap_or_else(|e| panic!("{e:?}"));
    let count = || [both, a, b, alone, c].map(|k| runs[k].load(Ordering::SeqCst));
    // One run of the caller's section: the steps `name` gave, each once and in order.
    let one_run = |p: &mut CompiledPipeline, name: &str| -> u64 {
        let out = p.next_values().unwrap();
        let got = out.iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no output {name}")).words.to_vec();
        assert!(got.iter().copied().eq(1..=got.len() as u32), "{name}: {got:?}");
        got.len() as u64
    };
    (0..5).for_each(|_| _ = one_run(&mut p, "b"));
    p.want_outputs(Some(&["a"])).unwrap();
    assert_eq!(p.asking().switches, 1);
    let left = count();
    assert!(left.iter().all(|&n| n > 0), "every part ran while asked for: {left:?}");
    let arrived = |p: &CompiledPipeline| p.arrived().iter().find(|(instance, _)| instance == "both").expect("arriving").1;
    let before = arrived(&p);
    let shown: Vec<u64> = (0..20).map(|_| one_run(&mut p, "a")).collect();
    assert_eq!(arrived(&p), before + 20, "counted by the part that reads them");
    let hidden = count();
    assert_eq!([b, alone, c].map(|k| hidden[k]), [b, alone, c].map(|k| left[k]), "left out, they run nothing: {left:?} -> {hidden:?}");
    assert_eq!([both, a].map(|k| hidden[k]), [both, a].map(|k| left[k] + 20), "asked for, each runs in every run");
    assert!(shown[19] >= shown[0] + 19, "what is asked for goes on at its pace: {shown:?}");
    // Asked for again: they go on, `b` taking every step made meanwhile.
    p.want_outputs(None).unwrap();
    let took = (0..5).map(|_| one_run(&mut p, "b")).last().unwrap();
    assert!(took >= hidden[both], "{took} of the {} steps made while it was left out", hidden[both]);
    let again = count();
    assert!([b, alone, c].iter().all(|&k| again[k] > hidden[k]), "{hidden:?} -> {again:?}");
}

/// Hands on the steps of its input, a function of its own per output, each counted from `at` on.
struct Relay(Runs, usize);
impl DynInstance for Relay {
    fn call(&mut self, f: usize, io: &mut Io) {
        self.0[self.1 + f].fetch_add(1, Ordering::SeqCst);
        io.write([Out::out, Out::more][f], Steps(io.read::<Steps>(In::r#in).0.clone()));
    }
}

/// Gives every step it took since its state began, and hands on what else it reads.
struct Total(Runs, usize, Vec<u32>);
impl DynInstance for Total {
    fn call(&mut self, _: usize, io: &mut Io) {
        self.0[self.1].fetch_add(1, Ordering::SeqCst);
        self.2.extend(&io.read::<Steps>(In::r#in).0);
        io.write(Out::out, self.2.clone());
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![self.2.clone()]
    }
}

/// Hands on its input `in`, and reads `with`, which so is of its part.
struct Beside;
impl DynInstance for Beside {
    fn call(&mut self, _: usize, io: &mut Io) {
        io.write(Out::out, io.read::<Vec<u32>>(In::r#in).clone());
    }
}

/// [`counting`] with `relay` (one output), `relays` (two), `total` and `beside`.
fn relaying(runs: &Runs) -> Library {
    let mut lib = counting(runs);
    let native: Vec<&'static str> = lib.apis().iter().filter(|(_, a)| a.facts.native).map(|(n, _)| *n).collect();
    let function = move |name, reads: usize, port| FnDecl {
        reads: (0..reads).map(|input| Read::Input { input, how: Access::AtAny }).collect(),
        writes: vec![Write::Output { port, how: mr_core::Out::One }],
        apis: native.clone(),
        ..FnDecl::new(name, Domain::Once)
    };
    let at = || vec![KnobDecl { name: "at", ..Default::default() }];
    for (name, outputs) in [("relay", &["out"][..]), ("relays", &["out", "more"])] {
        let (runs, function) = (runs.clone(), function.clone());
        lib.nodes_mut().push((name, mr_core::node_maker(move || {
            let runs = runs.clone();
            Node {
                inputs: vec![steps("in")],
                outputs: outputs.iter().map(|o| steps(o)).collect(),
                functions: (0..outputs.len()).map(|k| function(outputs[k], 1, k)).collect(),
                knobs: at(),
                doc: "A planted node instance.",
                ..Node::new(mr_core::instance_maker(move |k| Box::new(Relay(runs.clone(), k.get("at") as usize))))
            }
        })));
    }
    let (runs, once) = (runs.clone(), function.clone());
    lib.nodes_mut().push((Planted::Total.name(), mr_core::node_maker(move || {
        let (runs, mut run) = (runs.clone(), once("run", 1, 0));
        run.reads.push(Read::State);
        run.writes.push(Write::State);
        Node {
            inputs: vec![steps("in")],
            outputs: vec![taken("out")],
            functions: vec![run],
            knobs: at(),
            doc: "A planted node instance.",
            ..Node::new(mr_core::instance_maker(move |k| Box::new(Total(runs.clone(), k.get("at") as usize, vec![]))))
        }
    })));
    lib.nodes_mut().push((Planted::Beside.name(), mr_core::node_maker(move || Node {
        inputs: vec![taken("in"), steps("with")],
        outputs: vec![taken("out")],
        functions: vec![function("run", 2, 0)],
        doc: "A planted node instance.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(Beside)))
    })));
    lib
}

/// `made` gives its steps on twice, by two nodes or by two functions of one (`one_instance`), each
/// read asynchronously: the first shown as `a`, the second totalled by a part of its own and shown
/// as
/// `b`. What gives them is a producer, or (`callers`) the caller's section, which shows `b` too.
fn given_twice(one_instance: bool, callers: bool) -> BuiltPipeline {
    built(|s| {
        let instance = |node: Planted, name: &'static str, at: usize| s.add(node).named(name).knob("at", at as i32);
        let made = instance(Planted::Step, "made", 0);
        let x = instance(if one_instance { Planted::Relays } else { Planted::Relay }, "x", 1);
        x.read(In::r#in, made.out(Out::out));
        let second = match one_instance {
            true => x.out(Out::more),
            false => {
                let y = instance(Planted::Relay, "y", 2);
                y.read(In::r#in, made.out(Out::out));
                y.out(Out::out)
            }
        };
        let (a, b) = (instance(Planted::Total, "a", 3), instance(Planted::Total, "b", 4));
        a.read(In::r#in, x.out(Out::out)).asynchronous();
        b.read(In::r#in, second).asynchronous();
        for (name, total) in [("a", a), ("b", b)] {
            let shown = match callers {
                false => total.out(Out::out),
                true => {
                    let beside = s.add(Planted::Beside).named(if name == "a" { "beside_a" } else { "beside_b" });
                    beside.read(In::r#in, total.out(Out::out)).asynchronous();
                    beside.read(In::with, made.out(Out::out));
                    beside.out(Out::out)
                }
            };
            s.output(shown).named(name);
        }
    })
}

#[test]
fn what_a_producer_gives_that_nothing_reads_is_not_made() {
    given_twice_one_is_made(false);
}

#[test]
fn what_the_callers_part_gives_that_nothing_reads_is_not_made() {
    given_twice_one_is_made(true);
}

/// [`given_twice`], `b` left out and asked for again, twice.
fn given_twice_one_is_made(callers: bool) {
    for one_instance in [false, true] {
        let case = format!("{} of {}", if one_instance { "one node instance" } else { "two node instances" }, if callers { "the caller's section" } else { "a producer" });
        let runs: Runs = Arc::default();
        let options = Options { narrow_after: 0, deterministic: true, merge: Merge::Off, ..Options::default() };
        let mut p = CompiledPipeline::compile_with(&given_twice(one_instance, callers), &relaying(&runs), options).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let count = || [0, 1, 2, 3, 4].map(|k| runs[k].load(Ordering::SeqCst));
        let one_run = |p: &mut CompiledPipeline, name: &str| {
            p.next_values().unwrap().iter().find(|o| o.name == name).unwrap_or_else(|| panic!("{case}: no output {name}")).words.to_vec()
        };
        let follow = |of: &[u32]| of.windows(2).all(|w| w[1] == w[0] + 1);
        let mut early = (0..6).map(|_| one_run(&mut p, "b")).last().unwrap();
        assert!(early.len() >= 2 && early[0] == 1 && follow(&early), "{case}: {early:?}");
        for round in 0..2 {
            p.want_outputs(Some(&["a"])).unwrap();
            assert_eq!(p.asking().switches, 2 * round + 1, "{case}");
            let left = count();
            let shown = (0..20).map(|_| one_run(&mut p, "a")).last().unwrap();
            let hidden = count();
            assert_eq!([2, 4].map(|k| hidden[k]), [2, 4].map(|k| left[k]), "{case}: nothing reads what they make: {left:?} -> {hidden:?}");
            assert_eq!([0, 1, 3].map(|k| hidden[k]), [0, 1, 3].map(|k| left[k] + 20), "{case}: read, each runs in every run");
            assert!(shown[0] == 1 && follow(&shown), "{case}: what is read goes on: {shown:?}");
            // Read again: first the value finished before it was left out, then what is made from
            // now on, in state that starts over.
            p.want_outputs(None).unwrap();
            let got: Vec<Vec<u32>> = (0..8).map(|_| one_run(&mut p, "b")).collect();
            assert!(got[0].starts_with(&early) && follow(&got[0]) && u64::from(*got[0].last().unwrap()) <= left[0], "{case}: after {early:?}: {got:?}");
            let last = got.last().unwrap();
            assert!(last.len() >= 4 && u64::from(last[0]) > hidden[0] && follow(last), "{case}: after {hidden:?}: {got:?}");
            early = last.clone();
            let shown = one_run(&mut p, "a");
            assert!(shown[0] == 1 && follow(&shown), "{case}: beside it, all goes on: {shown:?}");
        }
    }
}
