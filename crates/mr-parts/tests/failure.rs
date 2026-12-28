//! Failure is defined: every kind of failure, injected, is shown and leaves the program (or
//! its caller) running. A crash injected into any node of a structure, on the CPU and on the GPU,
//! fails that frame naming the node (a panic reads `panicked: ...`, a native refusal by
//! `mr_core::refuse` reads `refused: ...` and prints nothing); the program lives on, giving
//! the same failure for every later frame, and the structure compiled again runs. Code that does not
//! build is refused where a structure is compiled: none runs that is not built. A change needing such
//! code, a structure handed or a knob, is refused with it, and what ran before runs on; while a
//! change is being built, every frame is that of before. Through a wrapped API: a fused build that fails or panics, a crash in the
//! compiler, a buffer beyond the device's limits, work beyond its limits at run time, a knob
//! change whose code does not build or crashes the build (refused), a device
//! that does not finish. A node's time limit is given to its calls, and to no other's. Names no
//! component and no API: each node's component and each API of the library is wrapped in turn.
use mr_testing::{frame, frame_stored, structure, unopened};
use mr_parts::Fed;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mr_core::structure::{Part as _, Timing};
use mr_core::{
    ApiDecl, Backend, Bind, Buf, Built, Calls, Component, DynNode, MakeComponent,
    BuiltStructure, Group, InputElement, Invalid, Io, Isolated, Options, Plan, Program, Why,
};
use mr_testing::built;

mr_core::roles! { out { out } }

mr_core::parts! { Planted { Named = "named", Beside = "beside" } }

const SCREEN: [u32; 2] = [64, 48];
const GRAPH_NAMES: [&str; 2] = ["spine", "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu"];

/// Lets the builds of [`Mode::BuildWaits`] go on once dropped, a test's failure included.
struct Held<'a>(&'a Inject);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.0.set_mode(Mode::Nothing);
    }
}

/// The injection's state, one per library: tests run side by side.
#[derive(Default)]
struct Inject {
    /// Set: the wrapped node crashes the next time the system calls into it.
    armed: AtomicBool,
    /// Set: armed, the wrapped node refuses (`mr_core::refuse`) instead of panicking.
    refuses: AtomicBool,
    /// Whether it did.
    crashed: AtomicBool,
    /// The back end's [`Mode`], as its number.
    mode: AtomicU8,
    /// Set: the wrapped API says its code holds knob values (a knob change rebuilds it).
    bakes: AtomicBool,
    /// Set: a build waited ([`Mode::BuildWaits`]).
    waited: AtomicBool,
    /// How many differing builds were made.
    differing: AtomicUsize,
    /// How many times [`Another`] was put.
    misput: AtomicUsize,
    /// How [`Misputting`] puts its value of another type: 0 not, 1 by `Io::write`, 2 by
    /// `Io::write_value`.
    misputting: AtomicU8,
    /// The function each build of the wrapped API is of, by the build's address.
    built: Mutex<HashMap<usize, String>>,
    /// The functions run since the last read.
    unread: Mutex<BTreeSet<String>>,
    /// The limit each function run last was given.
    limits: Mutex<HashMap<String, Option<Duration>>>,
}

/// Where `built` is, which stays while it is held.
fn address(built: &Built) -> usize {
    std::ptr::from_ref(&**built).addr()
}

impl Inject {
    fn crash_if_armed(&self) {
        if self.armed.load(Ordering::SeqCst) {
            self.crashed.store(true, Ordering::SeqCst);
            if self.refuses.load(Ordering::SeqCst) {
                mr_core::refuse("injected refusal");
            }
            panic!("injected crash");
        }
    }

    fn mode(&self) -> Mode {
        const ALL: [Mode; 12] = [
            Mode::Nothing,
            Mode::FusedBuildFails,
            Mode::FusedBuildPanics,
            Mode::BuildFails,
            Mode::BuildPanics,
            Mode::BuildWaits,
            Mode::OffersPanics,
            Mode::BeyondSize,
            Mode::BeyondDispatch,
            Mode::FusedBuildDiffers,
            Mode::BuiltPutsAnother,
            Mode::Stalls,
        ];
        ALL[self.mode.load(Ordering::SeqCst) as usize]
    }

    fn set_mode(&self, m: Mode) {
        self.mode.store(m as u8, Ordering::SeqCst);
    }
}

/// A node passing every call through to its component's own, crashing while armed.
struct Crashing(Box<dyn DynNode>, Arc<Inject>);

impl DynNode for Crashing {
    fn call(&mut self, function: usize, io: &mut Io) {
        self.1.crash_if_armed();
        self.0.call(function, io);
    }
    fn words_version(&self) -> u64 {
        self.1.crash_if_armed();
        self.0.words_version()
    }
    fn words(&self) -> Vec<Vec<u32>> {
        self.1.crash_if_armed();
        self.0.words()
    }
    fn grow(&mut self, read: &mut dyn FnMut(usize) -> Vec<u32>) -> Option<Vec<Vec<u32>>> {
        self.1.crash_if_armed();
        self.0.grow(read)
    }
    fn grow_reads(&self) -> Vec<usize> {
        self.0.grow_reads()
    }
    fn takes_words(&self) -> bool {
        self.0.takes_words()
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        self.1.crash_if_armed();
        self.0.take_words(words);
    }
}

/// Component `make`, each of its nodes `wrap`ped.
fn wrapped(make: &MakeComponent, wrap: impl Fn(Box<dyn DynNode>) -> Box<dyn DynNode> + Clone + Send + Sync + 'static) -> MakeComponent {
    let make = make.clone();
    mr_core::component_maker(move || {
        let c = make();
        let (new, wrap) = (c.new.clone(), wrap.clone());
        Component { new: mr_core::node_maker(move |k| wrap(new(k))), ..c }
    })
}

fn crashing(make: &MakeComponent, inject: &Arc<Inject>) -> MakeComponent {
    let inject = inject.clone();
    wrapped(make, move |n| Box::new(Crashing(n, inject.clone())))
}

/// `g` compiled unfused, every function run in every run (so every native call goes through the nodes), or `None` where its
/// devices cannot be opened.
fn compile(g: &BuiltStructure, lib: &mr_core::Library) -> Option<Fed> {
    let options = Options { fuse: false, ..Options::default() };
    let every_run = mr_testing::without(g, lib, mr_core::compile::SKIP_UNCHANGED.name);
    match Program::compile_with(&every_run, lib, options).map(mr_testing::fed) {
        Ok(p) => Some(p),
        Err(e) if unopened(&e) => {
            eprintln!("SKIPPED: {e:?}");
            None
        }
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn a_crash_in_any_node_leaves_the_program_running() {
    // Its many programs find the devices open.
    let _keep = mr_core::Keep::new();
    let inj = Arc::<Inject>::default();
    for name in GRAPH_NAMES {
        let g = structure(name);
        let mut crashed = 0;
        for (i, node) in g.nodes.iter().enumerate() {
            let mut lib = mr_parts::library();
            let make = &lib.listed(&node.component).unwrap().1.clone();
            lib.components_mut().push(("crashing", crashing(make, &inj)));
            let mut with = g.clone();
            with.nodes[i].component = "crashing".into();
            // A crash, then the same node refusing natively.
            for refuses in [false, true] {
                let Some(mut p) = compile(&with, &lib) else { return };
                inj.refuses.store(refuses, Ordering::SeqCst);
                inj.armed.store(false, Ordering::SeqCst);
                frame(&mut p, SCREEN).unwrap_or_else(|f| panic!("{name}, {}: unarmed: {f}", node.id));
                inj.crashed.store(false, Ordering::SeqCst);
                // A refusal prints nothing: the panic hook is not run.
                let hooked = std::sync::Arc::new(AtomicBool::new(false));
                let flag = hooked.clone();
                let previous = std::panic::take_hook();
                // The hook is the process's: only a panic carrying no text (the refusal's own
                // payload) is counted, not the text panics other tests make meanwhile.
                std::panic::set_hook(Box::new(move |info| {
                    let p = info.payload();
                    if !p.is::<&str>() && !p.is::<String>() {
                        flag.store(true, Ordering::SeqCst);
                    }
                }));
                inj.armed.store(true, Ordering::SeqCst);
                let second = frame(&mut p, SCREEN);
                inj.armed.store(false, Ordering::SeqCst);
                std::panic::set_hook(previous);
                if !inj.crashed.load(Ordering::SeqCst) {
                    // Not called into during a frame (its functions compiled into its callers).
                    second.unwrap_or_else(|f| panic!("{name}, {}: failed uncrashed: {f}", node.id));
                    continue;
                }
                crashed += 1;
                let failure = second.expect_err("a crash gave a frame");
                let kind = if refuses { "refusal" } else { "crash" };
                println!("{name}, {kind} in {}: {failure}", node.id);
                if refuses {
                    assert_eq!(failure.reason, "refused: injected refusal", "{failure}");
                    assert!(!hooked.load(Ordering::SeqCst), "{name}, {}: a refusal ran the panic hook", node.id);
                } else {
                    assert!(failure.reason.starts_with("panicked: ") && failure.reason.contains("injected crash"), "{failure}");
                }
                assert!(failure.at.split(['.', ' ']).next() == Some(node.id.as_str()), "{failure}");
                assert_eq!(frame(&mut p, SCREEN).expect_err("a failed program ran"), failure);
                assert_eq!(p.failure(), Some(&failure));
                let mut again = compile(&g, &mr_parts::library()).unwrap();
                for _ in 0..2 {
                    frame(&mut again, SCREEN).unwrap_or_else(|f| panic!("{name} after a {kind} in {}: {f}", node.id));
                }
            }
        }
        inj.refuses.store(false, Ordering::SeqCst);
        assert!(crashed > 0, "{name}: no node was called into");
    }
}

/// Component `make` with its code text `i` replaced by `text`.
fn broken(make: &MakeComponent, i: usize, text: &'static str) -> MakeComponent {
    let make = make.clone();
    mr_core::component_maker(move || {
        let mut c = make();
        c.code[i].1 = text;
        c
    })
}

/// `code` broken: its first line of code (not a line choosing code: `$if`, `$with`, `$holds`,
/// `$else`, `$end`) prefixed so it names nothing that exists and does not parse; the choices
/// kept, so the code chosen is still broken rather than its choosing.
fn break_code(code: &str) -> String {
    let mut done = false;
    let mut out = String::new();
    for line in code.split_inclusive('\n') {
        let directive = ["$if ", "$with ", "$holds ", "$else", "$end"].iter().any(|d| line.trim_start().starts_with(d));
        if !done && !directive && !line.trim().is_empty() {
            out.push_str("broken_");
            done = true;
        }
        out.push_str(line);
    }
    out
}

/// Each node's code for each API, broken in turn ([`break_code`]): refused at compilation where it is
/// built, the reason a build's, or before any build where what its component declares is held to its
/// code, naming the node; where nothing builds it, the frames are those of the unbroken structure.
#[test]
fn a_program_whose_code_does_not_build_is_refused() {
    let (mut refused, mut by_build) = (BTreeSet::new(), 0);
    let mut skipped = false;
    for name in GRAPH_NAMES {
        let g = structure(name);
        let Ok(mut clean) = Program::compile(&g, &mr_parts::library()).map(mr_testing::fed) else {
            skipped = true;
            continue;
        };
        let expected: Vec<_> = (0..3).map(|_| frame(&mut clean, SCREEN).unwrap()).collect();
        for (n, node) in g.nodes.iter().enumerate() {
            let mut lib = mr_parts::library();
            let make = lib.listed(&node.component).unwrap().1.clone();
            for i in 0..make().code.len() {
                let text: &'static str = break_code(make().code[i].1).leak();
                lib.components_mut().retain(|(c, _)| *c != "broken");
                lib.components_mut().push(("broken", broken(&make, i, text)));
                let mut with = g.clone();
                with.nodes[n].component = "broken".into();
                let api = make().code[i].0;
                let mut p = match Program::compile(&with, &lib).map(mr_testing::fed) {
                    Err(e) => {
                        println!("{name}, {} {api} code broken: refused: {}", node.id, e[0].at);
                        let build = e.iter().all(|e| e.why == Why::Build && !e.at.is_empty());
                        let declared = e.iter().all(|e| e.why == Why::Part && e.at == node.id && e.reason.contains("declares itself wrongly"));
                        assert!(build || declared, "{e:?}");
                        by_build += usize::from(build);
                        refused.insert(api);
                        continue;
                    }
                    Ok(p) => p,
                };
                assert!(p.builds().iter().all(|b| b.how.is_ok()), "{name}, {} {api}: {:?}", node.id, p.builds());
                let got: Vec<_> = (0..3)
                    .map(|_| frame(&mut p, SCREEN).unwrap_or_else(|f| panic!("{name}, {} {api}: {f}", node.id)))
                    .collect();
                assert_eq!(got, expected, "{name}, {} {api}", node.id);
            }
        }
    }
    // Of the API the system runs in, and of one of a device where it opens.
    assert!(refused.len() >= if skipped { 1 } else { 2 }, "broken code refused of {refused:?} alone");
    assert!(by_build > 0, "no build failed");
}

/// What the wrapped API does wrong.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
enum Mode {
    Nothing,
    /// A build of a function with fused reads fails.
    FusedBuildFails,
    /// A build of a function with fused reads panics.
    FusedBuildPanics,
    /// Every build fails.
    BuildFails,
    /// Every build panics.
    BuildPanics,
    /// Every build waits for as long as this is so.
    BuildWaits,
    /// Asking whether it offers a function panics (in the compiler).
    OffersPanics,
    /// Every buffer asked for is beyond any device's size limit.
    BeyondSize,
    /// Every run over pixels or items covers more than a device dispatches.
    BeyondDispatch,
    /// A build of a function with fused reads runs as if the screen lay on its side: a build
    /// that differs, its outputs of the same size.
    FusedBuildDiffers,
    /// What built native code puts, put again as a value of another type.
    BuiltPutsAnother,
    /// A read finds that the device did not finish.
    Stalls,
}

/// A build that differs (see [`Mode::FusedBuildDiffers`]): the wrapped API's own.
struct Differs(Built);

/// A value of a type no port declares.
struct Another;

/// A build of the wrapped API's own (see [`Mode::BuiltPutsAnother`]), with the first output it
/// binds.
struct Misputs(Built, usize);

/// The grid a differing build runs over: on its side, as many cells.
fn turned([w, h]: [u32; 2]) -> [u32; 2] {
    [h, w]
}

/// More words than any device holds in one buffer (2^62 bytes); asking allocates nothing.
const HUGE: usize = 1 << 60;

/// A back end passing everything through to the wrapped API's, going wrong as [`Inject::mode`] says.
struct Injecting(Box<dyn Backend>, Arc<Inject>);

impl Backend for Injecting {
    fn offers(&self, plan: &Plan, n: usize, f: usize) -> Result<(), String> {
        if self.1.mode() == Mode::OffersPanics {
            panic!("injected crash in the compiler");
        }
        self.0.offers(plan, n, f)
    }
    fn can_fuse(&self, plan: &Plan, reader: (usize, usize), writer: (usize, usize)) -> Result<(), String> {
        self.0.can_fuse(plan, reader, writer)
    }
    fn build(&self, plan: &Plan, n: usize, f: usize) -> Result<(Built, Vec<Bind>), Invalid> {
        let fused = plan.inline.iter().any(|&(m, g, _)| (m, g) == (n, f));
        while self.1.mode() == Mode::BuildWaits {
            self.1.waited.store(true, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(1));
        }
        match self.1.mode() {
            Mode::BuildFails | Mode::FusedBuildFails if fused || self.1.mode() == Mode::BuildFails => {
                Err(Invalid::new(Why::Build, plan.name(n, f), "injected build failure"))
            }
            Mode::BuildPanics | Mode::FusedBuildPanics if fused || self.1.mode() == Mode::BuildPanics => {
                panic!("injected crash in a build")
            }
            Mode::FusedBuildDiffers if fused => {
                let (built, binds) = self.0.build(plan, n, f)?;
                self.1.differing.fetch_add(1, Ordering::SeqCst);
                Ok((Box::new(Differs(built)), binds))
            }
            Mode::BuiltPutsAnother => {
                let (built, binds) = self.0.build(plan, n, f)?;
                match binds.iter().position(|b| matches!(b, Bind::Output(_))) {
                    Some(k) => Ok((Box::new(Misputs(built, k)), binds)),
                    None => Ok((built, binds)),
                }
            }
            _ => {
                let (built, binds) = self.0.build(plan, n, f)?;
                self.1.built.lock().unwrap().insert(address(&built), plan.name(n, f));
                Ok((built, binds))
            }
        }
    }
    fn build_note(&self, built: &Built) -> String {
        match built.downcast_ref::<Differs>() {
            Some(Differs(b)) => self.0.build_note(b),
            None => self.0.build_note(built.downcast_ref::<Misputs>().map_or(built, |m| &m.0)),
        }
    }
    fn bakes_knobs(&self, plan: &Plan, n: usize) -> bool {
        self.1.bakes.load(Ordering::SeqCst) || self.0.bakes_knobs(plan, n)
    }
    fn call(&self, node: &mut dyn DynNode, f: usize, io: &mut Io) {
        self.0.call(node, f, io)
    }
    fn call_built(&self, built: &Built, group: &mut Group) {
        if let Some(Differs(b)) = built.downcast_ref::<Differs>() {
            let extent = group.extent;
            group.extent = turned(extent);
            self.0.call_built(b, group);
            group.extent = extent;
            return;
        }
        if let Some(Misputs(b, k)) = built.downcast_ref::<Misputs>() {
            self.0.call_built(b, group);
            self.1.misput.fetch_add(1, Ordering::SeqCst);
            return group.put(*k, Another);
        }
        self.0.call_built(built, group)
    }
    fn run(&self, built: &Built, binds: &[Option<&Buf>], calls: Calls<'_>, screen: [u32; 2], limit: Option<Duration>) {
        let name = self.1.built.lock().unwrap().get(&address(built)).cloned();
        self.1.limits.lock().unwrap().extend(name.clone().map(|n| (n, limit)));
        self.1.unread.lock().unwrap().extend(name);
        if let Some(Differs(b)) = built.downcast_ref::<Differs>() {
            let calls = match calls {
                Calls::Grid { extent, cells } => Calls::Grid { extent: turned(extent), cells },
                calls => calls,
            };
            return self.0.run(b, binds, calls, turned(screen), limit);
        }
        let built = built.downcast_ref::<Misputs>().map_or(built, |m| &m.0);
        match (self.1.mode(), calls) {
            (Mode::BeyondDispatch, Calls::Grid { extent, cells }) => {
                self.0.run(built, binds, Calls::Grid { extent: [1 << 24, extent[1]], cells }, [1 << 24, screen[1]], limit)
            }
            (Mode::BeyondDispatch, Calls::Items(_)) => self.0.run(built, binds, Calls::Items(1 << 40), screen, limit),
            _ => self.0.run(built, binds, calls, screen, limit),
        }
    }
    fn upload(&self, words: &[u32]) -> Buf {
        if self.1.mode() == Mode::BeyondSize {
            return self.0.alloc(HUGE);
        }
        self.0.upload(words)
    }
    fn alloc(&self, words: usize) -> Buf {
        self.0.alloc(if self.1.mode() == Mode::BeyondSize { HUGE } else { words })
    }
    fn copy(&self, buf: &Buf, words: usize, into: Option<Buf>) -> Buf {
        self.0.copy(buf, words, into)
    }
    fn read(&self, bufs: &[(&Buf, usize)], into: &mut [Vec<u32>]) {
        if self.1.mode() == Mode::Stalls {
            mr_core::unfinished("injected stall");
        }
        self.0.read(bufs, into);
        self.1.unread.lock().unwrap().clear();
    }
}

/// The library with API `a` wrapped.
fn with_api_wrapped(a: usize, inject: &Arc<Inject>) -> mr_core::Library {
    let mut lib = mr_parts::library();
    let d = &lib.apis()[a].1;
    let (inner, inject) = (d.open.clone(), inject.clone());
    lib.apis_mut()[a].1 = ApiDecl {
        open: mr_core::opener(move |device| Ok(Box::new(Injecting(inner(device)?, inject.clone())))),
        ..d.clone()
    };
    lib
}

/// Each API of the library wrapped in turn, in each structure: every kind of failure it can
/// inject is shown, and the program (or the caller of the compiler) lives on.
#[test]
fn injected_failures_leave_the_program_running() {
    let inj = Arc::<Inject>::default();
    let mut caught: Vec<Mode> = vec![];
    // Structures with one API wrapped, and those of them whose devices cannot be opened here.
    let (mut cases, mut left) = (0, 0);
    for name in GRAPH_NAMES {
        let g = structure(name);
        for a in 0..mr_parts::library().apis().len() {
            let lib = with_api_wrapped(a, &inj);
            let api = lib.apis()[a].0;
            inj.set_mode(Mode::Nothing);
            cases += 1;
            let Some(mut clean) = compile(&g, &lib) else {
                left += 1;
                continue;
            };
            let expected: Vec<_> = (0..2).map(|_| frame(&mut clean, SCREEN).unwrap()).collect();

            // A crash in the compiler: compilation refused, naming it.
            inj.set_mode(Mode::OffersPanics);
            let crashed = Program::compile(&g, &lib).map(mr_testing::fed);
            inj.set_mode(Mode::Nothing);
            if let Err(e) = crashed {
                println!("{name}, {api}: compiler crash: {}", e[0]);
                assert!(e[0] == (Why::Failed, "the compiler") && e[0].reason.contains("injected"), "{e:?}");
                caught.push(Mode::OffersPanics);
            }

            // A fused build failing or crashing: a first open is refused, saying so.
            for m in [Mode::FusedBuildFails, Mode::FusedBuildPanics] {
                inj.set_mode(m);
                let made = Program::compile(&g, &lib).map(mr_testing::fed);
                inj.set_mode(Mode::Nothing);
                match made {
                    Ok(mut p) => assert_eq!(frame(&mut p, SCREEN).unwrap(), expected[0], "{name}, {api}, {m:?}: nothing fused"),
                    Err(e) => {
                        println!("{name}, {api}, {m:?}: {}", e[0]);
                        assert!(e.iter().any(|f| f.reason.contains("injected")), "{e:?}");
                        caught.push(m);
                    }
                }
            }

            // A knob change whose code does not build, or crashes the build, is refused, the
            // program running on; so is it where the change waits for its builds, a crash then
            // failing the program.
            let knobs: Vec<(String, &str, f64)> = g
                .nodes
                .iter()
                .flat_map(|n| {
                    let decls = lib.component(&n.component).map(|c| c.knobs).unwrap_or_default();
                    decls.into_iter().map(|d| (n.id.clone(), d.name, d.default_value() + 1.0))
                })
                .collect();
            for (node, knob, value) in knobs {
                let mut p = compile(&g, &lib).unwrap();
                frame(&mut p, SCREEN).unwrap();
                let change = |p: &mut Fed, mode| {
                    inj.set_mode(mode);
                    p.set_knob(&node, knob, value).unwrap();
                    p.finish_builds();
                    inj.set_mode(Mode::Nothing);
                    p.unbuilt()
                };
                let refused = change(&mut p, Mode::BuildFails);
                let [(at, e)] = &refused[..] else { continue };
                println!("{name}, {api}: knob change refused: {e}");
                assert!(e.contains("injected") && *at == node, "{at}: {e}");
                assert!(p.failure().is_none() && p.unbuilt().is_empty());
                assert_eq!(frame(&mut p, SCREEN).unwrap(), expected[1], "{name}, {api}: the knob kept");
                caught.push(Mode::BuildFails);
                let crashed = change(&mut p, Mode::BuildPanics);
                assert!(crashed.len() == 1 && crashed[0].1.contains("injected") && p.failure().is_none(), "{crashed:?}");
                frame(&mut p, SCREEN).unwrap();
                let waits = Options { deterministic: true, ..Options::default() };
                let mut p = Program::compile_with(&g, &lib, waits).map(mr_testing::fed).unwrap();
                frame(&mut p, SCREEN).unwrap();
                inj.set_mode(Mode::BuildFails);
                let refused = p.set_knob(&node, knob, value);
                inj.set_mode(Mode::Nothing);
                assert!(refused.is_err_and(|e| e.contains("injected")) && p.failure().is_none());
                inj.set_mode(Mode::BuildPanics);
                let crashed = p.set_knob(&node, knob, value);
                inj.set_mode(Mode::Nothing);
                println!("{name}, {api}: knob change crashed: {crashed:?}");
                let failure = p.failure().expect("a crash in a knob change fails the program").clone();
                assert!(failure.reason.contains("injected") && failure.at == node, "{failure}");
                assert_eq!(frame(&mut p, SCREEN).expect_err("a failed program ran"), failure);
                assert!(p.set_knob(&node, knob, value + 1.0).is_err(), "a failed program took a knob");
                caught.push(Mode::BuildPanics);
                break;
            }

            // The device's limits exceeded while a frame runs: that frame fails, the program
            // stays failed, the structure compiled again runs.
            for m in [Mode::BeyondSize, Mode::BeyondDispatch] {
                let mut p = compile(&g, &lib).unwrap();
                frame(&mut p, SCREEN).unwrap();
                inj.set_mode(m);
                let got = frame(&mut p, SCREEN);
                inj.set_mode(Mode::Nothing);
                let Err(failure) = got else { continue };
                println!("{name}, {api}, {m:?}: {failure}");
                assert_eq!(frame(&mut p, SCREEN).expect_err("a failed program ran"), failure);
                let mut again = compile(&g, &lib).unwrap();
                assert_eq!(frame(&mut again, SCREEN).unwrap(), expected[0], "{name}, {api}, {m:?}: compiled again");
                caught.push(m);
            }
        }
    }
    println!("caught: {caught:?}");
    println!("SKIPPED: {left} of {cases} cases (a structure with one API wrapped)");
    for m in [Mode::FusedBuildFails, Mode::FusedBuildPanics] {
        assert!(caught.contains(&m), "{m:?} never injected");
    }
    // What only a device holding words shows: its API alone is asked what it offers, and its
    // limits alone are exceeded.
    if left == 0 {
        for m in [Mode::OffersPanics, Mode::BeyondSize, Mode::BeyondDispatch, Mode::BuildFails, Mode::BuildPanics] {
            assert!(caught.contains(&m), "{m:?} never injected");
        }
    }
}

/// A change needing code built, a structure handed or a knob whose value code holds, is built beside
/// what runs: while a build of it waits, every frame is what it was, the knob's old value in it; once
/// it is built, every frame is that of the program compiled with the change. Where a build fails, the
/// change is refused naming it, and the frames are what they were.
#[test]
fn what_runs_gives_every_frame_until_a_change_is_built() {
    let _keep = mr_core::Keep::new();
    let inj = Arc::<Inject>::default();
    inj.bakes.store(true, Ordering::SeqCst);
    let mut changed = BTreeSet::new();
    for (place, a) in [("cpu", 0), ("cpu", 1), ("gpu", 0), ("gpu", 1)] {
        let places = ["cam", "store", "walk", "prim", "share", "openness", "shade"].map(|n| format!("{n}.place={place}")).join(" ");
        let of = |reach| structure(&format!("spine view.occlusion=1 {places} openness.reach={reach}"));
        let lib = with_api_wrapped(a, &inj);
        let made = |reach| match Program::compile(&of(reach), &lib).map(mr_testing::fed) {
            Ok(p) => Some(p),
            Err(e) if unopened(&e) => None,
            Err(e) => panic!("{e:?}"),
        };
        let (Some(mut old), Some(mut new)) = (made(2), made(8)) else { continue };
        let [was, will] = [&mut old, &mut new].map(|p| (0..2).map(|_| frame(p, SCREEN).unwrap()).next_back().unwrap());
        assert!(was != will, "{place}: the change shows nothing");
        for by in ["structure", "knob"] {
            let what = format!("{place}, API {a} wrapped, a {by}");
            for fails in [true, false] {
                let mut p = made(2).unwrap();
                (0..2).for_each(|_| _ = frame(&mut p, SCREEN).unwrap());
                inj.waited.store(false, Ordering::SeqCst);
                inj.set_mode(Mode::BuildWaits);
                let held = Held(&inj);
                match by {
                    "structure" => p.take_structure(&of(8)),
                    _ => p.set_knob("openness", "reach", 8.0).unwrap(),
                }
                // Until a build waits, or the change is made without one of this API's.
                while !inj.waited.load(Ordering::SeqCst) && p.took_structure().is_none() && (by == "structure" || !p.building().is_empty()) {
                    frame(&mut p, SCREEN).unwrap();
                }
                // The API wrapped builds nothing of the change.
                if !inj.waited.load(Ordering::SeqCst) {
                    continue;
                }
                for k in 0..5 {
                    assert!(frame(&mut p, SCREEN).unwrap() == was, "{what}: frame {k} while it is built");
                    assert!(p.took_structure().is_none() && p.unbuilt().is_empty(), "{what}");
                }
                assert_eq!(p.knobs_waiting().count(), usize::from(by == "knob"), "{what}");
                inj.set_mode(if fails { Mode::BuildFails } else { Mode::Nothing });
                p.finish_builds();
                drop(held);
                let refused = match by {
                    "structure" => p.took_structure().expect("compiled").err(),
                    _ => p.unbuilt().pop().map(|(node, why)| format!("{node}: {why}")),
                };
                assert_eq!(refused.is_some(), fails, "{what}: {refused:?}");
                assert!(refused.is_none_or(|why| why.contains("injected build failure")), "{what}");
                let now = (0..2).map(|_| frame(&mut p, SCREEN).unwrap()).next_back().unwrap();
                assert!(now == *if fails { &was } else { &will }, "{what}, failing {fails}: another frame after");
                changed.insert((place, by));
            }
        }
    }
    inj.bakes.store(false, Ordering::SeqCst);
    assert!(changed.contains(&("cpu", "structure")) && changed.contains(&("cpu", "knob")), "{changed:?}");
}

/// What is warned of a value given stands while a change is built, whatever comes of the change, and
/// a value set meanwhile is looked at as any other.
#[test]
fn a_warning_stands_while_a_change_is_built() {
    let _keep = mr_core::Keep::new();
    let places = ["cam", "store", "walk", "prim", "share", "openness", "shade"].map(|n| format!("{n}.place=cpu")).join(" ");
    let of = |reach| structure(&format!("spine view.occlusion=1 {places} openness.reach={reach}"));
    let mut waited = BTreeSet::new();
    for a in 0..mr_parts::library().apis().len() {
        let inj = Arc::<Inject>::default();
        inj.bakes.store(true, Ordering::SeqCst);
        let lib = with_api_wrapped(a, &inj);
        for (by, fails) in [("structure", false), ("structure", true), ("knob", false), ("knob", true)] {
            let what = format!("API {a} wrapped, a {by}, failing {fails}");
            let mut p = Program::compile(&of(2), &lib).unwrap_or_else(|e| panic!("{e:?}"));
            let given = mr_testing::sized(&of(2), SCREEN);
            for (name, element, words) in &given {
                p.set_input(name, element, words.to_vec()).unwrap();
            }
            let (name, element, right) = given.iter().find(|i| i.0 == "world.materials.colours").expect("the spine reads them");
            p.next_values().unwrap();
            assert_eq!(p.warned(), [], "{what}");
            p.set_input(name, element, vec![]).unwrap();
            p.next_values().unwrap();
            let warned = p.warned();
            assert!(!warned.is_empty(), "{what}: a world of no material");
            inj.waited.store(false, Ordering::SeqCst);
            inj.set_mode(Mode::BuildWaits);
            let held = Held(&inj);
            match by {
                "structure" => p.take_structure(&of(8)),
                _ => p.set_knob("openness", "reach", 8.0).unwrap(),
            }
            while !inj.waited.load(Ordering::SeqCst) && p.took_structure().is_none() && (by == "structure" || !p.building().is_empty()) {
                p.next_values().unwrap();
            }
            if !inj.waited.load(Ordering::SeqCst) {
                continue;
            }
            p.next_values().unwrap();
            assert_eq!(p.warned(), warned, "{what}: while it is built");
            for (words, now) in [(right.to_vec(), &vec![]), (vec![], &warned)] {
                p.set_input(name, element, words).unwrap();
                p.next_values().unwrap();
                assert_eq!(p.warned(), *now, "{what}: set while it is built");
            }
            inj.set_mode(if fails { Mode::BuildFails } else { Mode::Nothing });
            p.finish_builds();
            drop(held);
            p.next_values().unwrap();
            assert_eq!(p.warned(), warned, "{what}: after");
            waited.insert((by, fails));
        }
    }
    assert_eq!(waited.len(), 4, "{waited:?}");
}

/// A renderer restarted gives the knobs set before from its first frame on, those whose value code
/// holds too.
#[test]
fn a_restarted_renderer_holds_the_knobs_set_from_its_first_frame() {
    let _keep = mr_core::Keep::new();
    let places = ["cam", "store", "walk", "prim", "share", "openness", "shade"].map(|n| format!("{n}.place=cpu")).join(" ");
    let mut built = 0;
    for a in 0..mr_parts::library().apis().len() {
        let inj = Arc::<Inject>::default();
        inj.bakes.store(true, Ordering::SeqCst);
        let (g, lib) = (structure(&format!("spine view.occlusion=1 {places} openness.reach=2")), with_api_wrapped(a, &inj));
        let mut r = mr_core::Renderer::start("restarted", move || Program::compile(&g, &lib));
        let shown = |r: &mr_core::Renderer| r.ask(|p| mr_testing::outputs_at(p, SCREEN)).wait().unwrap().unwrap();
        let was = shown(&r);
        let waited = r.ask(|p| {
            p.set_knob("openness", "reach", 8.0).unwrap();
            let waited = p.knobs_waiting().count();
            p.finish_builds();
            waited
        });
        built += waited.wait().unwrap();
        let set = shown(&r);
        assert!(set != was, "the change shows nothing");
        assert_eq!(r.restart().wait().map(|r| r.refused), Ok(vec![]));
        assert!(shown(&r) == set, "API {a} wrapped: another first frame than with the knob set");
    }
    assert!(built > 0, "no API wrapped holds the knob");
}

/// A device that does not finish (a read of the wrapped API says so: no such work is made)
/// fails the frame, naming exactly the functions run on it since it was last read; the program
/// stays failed and the structure compiled again runs.
#[test]
fn a_device_that_does_not_finish_fails_the_frame_naming_what_was_submitted() {
    let _keep = mr_core::Keep::new();
    let inj = Arc::<Inject>::default();
    let mut stalled = 0;
    for name in GRAPH_NAMES {
        let g = structure(name);
        for a in 0..mr_parts::library().apis().len() {
            let lib = with_api_wrapped(a, &inj);
            inj.unread.lock().unwrap().clear();
            let Some(mut p) = compile(&g, &lib) else { continue };
            let first = frame(&mut p, SCREEN).unwrap();
            inj.set_mode(Mode::Stalls);
            let got = frame(&mut p, SCREEN);
            inj.set_mode(Mode::Nothing);
            // An API whose values are the host's own reads nothing back.
            let Err(failure) = got else { continue };
            println!("{name}, {}: {failure}", lib.apis()[a].0);
            let named: BTreeSet<String> = failure.at.split(", ").map(String::from).collect();
            let unread = std::mem::take(&mut *inj.unread.lock().unwrap());
            assert!(!unread.is_empty() && named == unread, "{failure}: run since the last read: {unread:?}");
            assert!(failure.reason.starts_with("unfinished: injected stall"), "{failure}");
            assert_eq!(frame(&mut p, SCREEN).expect_err("a failed program ran"), failure);
            assert_eq!(frame(&mut compile(&g, &lib).unwrap(), SCREEN).unwrap(), first, "{name}: compiled again");
            stalled += 1;
        }
    }
    // Where a device holding words was opened (`compile` skips without one).
    assert!(stalled > 0 || Program::compile(&structure(GRAPH_NAMES[1]), &mr_parts::library()).is_err());
}

/// The limit a node's calls are given: its `time_limit` in milliseconds.
const LIMIT: &str = "time_limit";

/// The structure whose nodes run on the GPU, `change`d.
fn on_gpu(change: impl FnOnce(&mut BuiltStructure)) -> BuiltStructure {
    let mut g = structure(GRAPH_NAMES[1]);
    change(&mut g);
    g
}

/// Runs `p` until `node` is called, or fails; the limits given to its calls since `inj` was last
/// asked, and those given to every other's.
fn limits_given(inj: &Inject, p: &mut Fed, node: &str) -> (Vec<Option<Duration>>, Vec<Option<Duration>>) {
    let began = std::time::Instant::now();
    loop {
        frame(p, SCREEN).unwrap();
        let given: Vec<(String, Option<Duration>)> = inj.limits.lock().unwrap().drain().collect();
        let (own, others): (Vec<_>, Vec<_>) = given.into_iter().partition(|l| l.0.split('.').next() == Some(node));
        if !own.is_empty() {
            return (own.into_iter().map(|l| l.1).collect(), others.into_iter().map(|l| l.1).collect());
        }
        assert!(began.elapsed() < Duration::from_secs(60), "`{node}` never ran");
    }
}

/// The wrapped APIs holding words, each with structure `g` compiled for it; what reads the hits
/// takes them at another's pace too.
fn on_devices(g: &BuiltStructure, mut check: impl FnMut(&Inject, Fed, &mr_core::Library)) {
    for a in (0..mr_parts::library().apis().len()).filter(|&a| !mr_parts::library().apis()[a].1.facts.native) {
        let inj = Arc::<Inject>::default();
        let mut lib = with_api_wrapped(a, &inj);
        let shade = &g.nodes.iter().find(|n| n.id == "shade").unwrap().component;
        let (_, listed) = lib.components_mut().iter_mut().find(|c| c.0 == *shade).unwrap();
        let make = listed.clone();
        *listed = mr_core::component_maker(move || {
            let mut c = make();
            c.inputs.iter_mut().filter(|p| p.name == "hits").for_each(|p| p.modes = Some(mr_core::asking::Modes::SYNCHRONOUS.or_other()));
            c
        });
        let Some(p) = compile(g, &lib) else { continue };
        check(&inj, p, &lib);
    }
}

/// A node's time limit is given to each of its calls and to no other's, live: nothing is built,
/// and its state goes on; one that is no time is refused, the one before staying.
#[test]
fn a_time_limit_set_live_is_given_to_the_node_s_calls_alone() {
    let _keep = mr_core::Keep::new();
    let ms = |n| Some(Duration::from_millis(n));
    on_devices(&on_gpu(|_| ()), |inj, mut p, lib| {
        let mut plain = compile(&on_gpu(|_| ()), lib).unwrap();
        let expected: Vec<_> = (0..4).map(|_| frame(&mut plain, SCREEN).unwrap()).collect();
        inj.limits.lock().unwrap().clear();
        let (own, others) = limits_given(inj, &mut p, "store");
        assert!(own.iter().chain(&others).all(|l| *l == ms(10000)) && !others.is_empty(), "{own:?} {others:?}");
        let builds = p.builds().len();
        for (at, (value, limit)) in [(50.0, ms(50)), (0.0, None), (7.4, ms(7))].into_iter().enumerate() {
            p.set_knob("store", LIMIT, value).unwrap();
            p.set_knob("prim", LIMIT, value).unwrap();
            assert!([-1.0, f64::NAN, f64::INFINITY].iter().all(|v| p.set_knob("prim", LIMIT, *v).unwrap_err().contains("milliseconds")));
            assert!(p.restarted().is_empty(), "{value}: a state started over");
            assert_eq!(frame(&mut p, SCREEN).unwrap(), expected[at + 1], "{value}");
            let given: HashMap<_, _> = inj.limits.lock().unwrap().drain().collect();
            let of = |n: &str| given.iter().filter(|l| l.0.split('.').next() == Some(n)).map(|l| *l.1).collect::<Vec<_>>();
            assert!(!of("prim").is_empty() && of("prim").iter().chain(&of("store")).all(|l| *l == limit), "{value}: {given:?}");
            assert!(!of("shade").is_empty() && of("shade").iter().all(|l| *l == ms(10000)), "{value}: {given:?}");
        }
        assert_eq!(p.builds().len(), builds, "built for a limit");
    });
}

/// So is that of a node of a producer of its own pace, on its thread; and a structure handed that
/// states another compiles no producer anew, whose state goes on.
#[test]
fn a_time_limit_reaches_the_calls_of_a_producer() {
    let _keep = mr_core::Keep::new();
    let ms = |n| Some(Duration::from_millis(n));
    let apart = |limit: Option<f64>| {
        on_gpu(|g| {
            g.edges.iter_mut().filter(|e| e.from.node == "prim").for_each(|e| e.timing = Timing::asynchronous());
            let prim = g.nodes.iter_mut().find(|n| n.id == "prim").unwrap();
            prim.knobs.extend(limit.map(|v| (LIMIT.to_string(), v)));
        })
    };
    // The run going on when it was set may be given the limit before.
    let settled = |inj: &Inject, p: &mut Fed| {
        let of_two = [(); 2].map(|()| limits_given(inj, p, "prim").0);
        of_two[1].clone()
    };
    let built = |inj: &Inject| inj.built.lock().unwrap().values().filter(|f| f.starts_with("prim.")).count();
    on_devices(&apart(Some(20.0)), |inj, mut p, lib| {
        assert_eq!(settled(inj, &mut p).iter().find(|l| **l != ms(20)), None);
        p.set_knob("prim", LIMIT, 50.0).unwrap();
        assert_eq!(settled(inj, &mut p).iter().find(|l| **l != ms(50)), None);
        let _ = p.restarted();
        let before = built(inj);
        // A knob set stays set over a structure handed; one never set is as the structure says.
        let every_run = |g| mr_testing::without(&g, lib, mr_core::compile::SKIP_UNCHANGED.name);
        p.take_structure(&every_run(apart(Some(30.0))));
        while p.took_structure().is_none_or(|t| t.map_err(|e| panic!("{e}")).is_err()) {
            frame(&mut p, SCREEN).unwrap();
        }
        assert_eq!(settled(inj, &mut p).iter().find(|l| **l != ms(50)), None);
        assert_eq!(built(inj), before, "the producer compiled anew for a limit");
        assert_eq!(p.restarted(), Vec::<String>::new());
    });
}

/// A node's time limit stays as the features asked for are switched.
#[test]
fn a_time_limit_stays_across_a_switch() {
    let _keep = mr_core::Keep::new();
    let g = on_gpu(|g| {
        mr_testing::set_field(g, "view", "lighting", Some(1.0));
        mr_testing::set_field(g, "view", "switchable.lighting", Some(1.0));
    });
    on_devices(&g, |inj, mut p, _| {
        p.set_knob("prim", LIMIT, 50.0).unwrap();
        for lighting in [0.0, 1.0] {
            p.finish_preparing().unwrap();
            p.set_knob("view", "lighting", lighting).unwrap();
            p.finish_preparing().unwrap();
            frame(&mut p, SCREEN).unwrap();
            inj.limits.lock().unwrap().clear();
            let (own, others) = limits_given(inj, &mut p, "prim");
            assert!(own.iter().all(|l| *l == Some(Duration::from_millis(50))), "{lighting}: {own:?}");
            assert!(others.iter().all(|l| *l == Some(Duration::from_secs(10))), "{lighting}: {others:?}");
        }
    });
}

/// `make`, its nodes putting [`Another`] on every output a function writes after its own call,
/// each time it is called while [`Inject::misputting`].
fn misputting(make: &MakeComponent, inject: &Arc<Inject>) -> MakeComponent {
    let (make, inject) = (make.clone(), inject.clone());
    mr_core::component_maker(move || {
        let c = make();
        let written = |f: &mr_core::FnDecl| c.outputs.iter().enumerate().filter(|(p, _)| f.writes_output(*p)).map(|(_, o)| o.role()).collect();
        let writes: Vec<Vec<mr_core::PortRole>> = c.functions.iter().map(written).collect();
        let (new, inject) = (c.new.clone(), inject.clone());
        let new = mr_core::node_maker(move |k| {
            let (writes, inject) = (writes.clone(), inject.clone());
            mr_testing::around::around(new(k), move |inner, function, io| {
                inner.call(function, io);
                let how = inject.misputting.load(Ordering::SeqCst);
                for &p in writes[function].iter().filter(|_| how > 0) {
                    inject.misput.fetch_add(1, Ordering::SeqCst);
                    if how == 1 { io.write(p, Another) } else { io.write_value(p, Box::new(Another)) }
                }
            })
        });
        Component { new, ..c }
    })
}

/// A node's native code putting a value of another type than its output declares fails the
/// frame naming the node and the output: put by the node's own call either way, put by built
/// code, whoever reads it and whether it is read at all; called alone, the call is refused.
#[test]
fn a_value_of_another_type_than_its_output_is_refused_naming_the_output() {
    // Its many programs find the devices open.
    let _keep = mr_core::Keep::new();
    let inj = Arc::<Inject>::default();
    let (mut put, mut built) = (0, 0);
    let names = |name: &str, node: &mr_core::structure::NodeSpec, f: &mr_core::Failure| {
        println!("{name}, {}: {f}", node.id);
        let c = mr_parts::library().component(&node.component).unwrap();
        let output = c.outputs.iter().any(|o| f.reason.contains(&format!("output `{}`", o.name)));
        assert!(f.reason.contains("another type") && output && f.reason.contains(&node.id), "{name}, {}: {f}", node.id);
    };
    for name in GRAPH_NAMES {
        let g = structure(name);
        for (i, node) in g.nodes.iter().enumerate() {
            let mut lib = mr_parts::library();
            let make = &lib.listed(&node.component).unwrap().1.clone();
            lib.components_mut().push(("misputting", misputting(make, &inj)));
            let mut with = g.clone();
            with.nodes[i].component = "misputting".into();
            for how in [1, 2] {
                let Some(mut p) = compile(&with, &lib) else { return };
                inj.misput.store(0, Ordering::SeqCst);
                inj.misputting.store(how, Ordering::SeqCst);
                let got = frame(&mut p, SCREEN);
                inj.misputting.store(0, Ordering::SeqCst);
                if inj.misput.load(Ordering::SeqCst) > 0 {
                    put += 1;
                    names(name, node, &got.expect_err("a value of another type gave a frame"));
                }
            }
        }
        for a in 0..mr_parts::library().apis().len() {
            let lib = with_api_wrapped(a, &inj);
            inj.set_mode(Mode::BuiltPutsAnother);
            inj.misput.store(0, Ordering::SeqCst);
            let options = Options { swap_checks: 0, ..Options::default() };
            let got = Program::compile_with(&g, &lib, options).map(mr_testing::fed).map(|mut p| frame(&mut p, SCREEN));
            inj.set_mode(Mode::Nothing);
            if inj.misput.load(Ordering::SeqCst) > 0 {
                let f = got.expect("compiled").expect_err("built code's value of another type gave a frame");
                let node = g.nodes.iter().find(|n| f.reason.contains(&n.id)).unwrap_or_else(|| panic!("{name}: {f}"));
                names(name, node, &f);
                built += 1;
            }
        }
    }
    assert!(put > 0 && built > 0, "{put} values put by nodes' own code, {built} by built code");
    // Called alone, outside any program.
    let lib = mr_parts::library();
    let (name, make) = lib.components().iter().find(|(_, make)| make().inputs.is_empty() && make().outputs.len() == 1).expect("a component of no inputs");
    inj.misputting.store(1, Ordering::SeqCst);
    let alone = mr_core::known::call(&misputting(make, &inj)(), &[]);
    inj.misputting.store(0, Ordering::SeqCst);
    let e = alone.err().unwrap_or_else(|| panic!("{name}: a value of another type was given"));
    assert!(e.contains("another type") && e.contains(&format!("output `{}`", make().outputs[0].name)), "{e}");
}

/// Built code is compared beside the dynamic form wherever it replaces it: built before the
/// first frame, rebuilt for a knob change (the wrapped API saying
/// its code holds knob values). Each built function is checked, equal when the build is
/// honest; a build that differs is shown as different and the program runs on; with no
/// checks asked, none is made. Each API of the library wrapped in turn, in each structure. The
/// knob changed first is one of a node whose code a function with fused reads computes in
/// place (its own, or a writer fused into it); the one changed next one of a node outside it (in the spine
/// the storage, its state starting over empty): the check is again made against the build
/// now running, and says equal exactly where the frame cannot show the differing build (one
/// colour, however tall the grid it runs over).
#[test]
fn built_code_is_compared_where_it_replaces_the_dynamic_form() {
    // Its many programs find the devices open.
    let _keep = mr_core::Keep::new();
    let inj = Arc::<Inject>::default();
    inj.bakes.store(true, Ordering::SeqCst);
    let mut shown = 0;
    for name in GRAPH_NAMES {
        let g = structure(name);
        for a in 0..mr_parts::library().apis().len() {
            let lib = with_api_wrapped(a, &inj);
            let api = lib.apis()[a].0;
            // The first knob of a node of the structure among `held` (or outside it): the node, the
            // knob, a value other than its default.
            let first_knob = |held: &HashSet<String>, inside: bool| {
                g.nodes.iter().filter(|n| held.contains(&n.id) == inside).find_map(|n| {
                    let decls = lib.component(&n.component).map(|c| c.knobs).unwrap_or_default();
                    decls.first().map(|d| (n.id.clone(), d.name, d.default_value() + 1.0))
                })
            };
            for (differs, checks) in [(false, 1), (true, 1), (false, 0)] {
                {
                    let what = format!("{name}, {api}, differing {differs}, {checks} checks");
                    inj.set_mode(if differs { Mode::FusedBuildDiffers } else { Mode::Nothing });
                    inj.differing.store(0, Ordering::SeqCst);
                    let options = Options { swap_checks: checks, ..Options::default() };
                    let mut p = match Program::compile_with(&g, &lib, options).map(mr_testing::fed) {
                        Ok(p) => p,
                        Err(e) if unopened(&e) => continue,
                        Err(e) => panic!("{what}: {e:?}"),
                    };
                    let built = inj.differing.load(Ordering::SeqCst);
                    let held = computed_in_place(&p);
                    // `seen`: a frame of one colour hides a differing build.
                    let mut assert_checked = |p: &mut Fed, when: &str, seen: bool| {
                        let mut images = vec![];
                        for _ in 0..2 {
                            images = frame(p, SCREEN).unwrap_or_else(|f| panic!("{what}, {when}: {f}"));
                        }
                        let one_colour = images.iter().all(|(_, i)| i.rgb.iter().all(|c| *c == i.rgb[0]));
                        let got: Vec<_> = p.swap_checks().iter().map(|c| (c.function.clone(), c.runs, c.equal.clone())).collect();
                        println!("{what}, {when}: {got:?}");
                        if checks == 0 {
                            assert!(got.is_empty(), "{what}, {when}: {got:?}");
                            return;
                        }
                        assert!(!got.is_empty(), "{what}, {when}: nothing compared");
                        for (f, frames, equal) in got {
                            assert!(p.builds().iter().any(|b| b.function == f), "{what}, {when}: {f} not built");
                            assert_eq!(frames, 1, "{what}, {when}: {f}");
                            match (differs && built > 0 && (seen || !one_colour), equal) {
                                (false, Ok(e)) => assert_eq!(e, 1.0, "{what}, {when}: {f}"),
                                (true, Ok(e)) => {
                                    assert!(e < 1.0, "{what}, {when}: {f} differs, shown {e}");
                                    shown += 1;
                                }
                                (_, Err(why)) => panic!("{what}, {when}: {f} not compared: {why}"),
                            }
                        }
                    };
                    if built == 0 && differs {
                        continue;
                    }
                    assert_checked(&mut p, "built", true);
                    for (inside, when) in [(true, "after a knob change in the built code"), (false, "after a knob change outside it")] {
                        let Some((node, knob, value)) = first_knob(&held, inside) else { continue };
                        let before = inj.differing.load(Ordering::SeqCst);
                        p.set_knob(&node, knob, value).unwrap_or_else(|e| panic!("{what}: {e}"));
                        p.finish_builds();
                        let rebuilt = inj.differing.load(Ordering::SeqCst) > before;
                        assert_eq!(rebuilt, differs, "{what}, {when} ({node}.{knob}): not rebuilt as injected");
                        assert_checked(&mut p, when, inside);
                    }
                }
            }
        }
    }
    inj.set_mode(Mode::Nothing);
    inj.bakes.store(false, Ordering::SeqCst);
    assert!(shown >= 3, "a differing build shown {shown} times");
}

/// The nodes whose code the functions with fused reads compute in place: theirs, and the
/// writers fused into them (the two ends of each fused edge).
fn computed_in_place(p: &Fed) -> HashSet<String> {
    let node = |end: &str| end.trim().split('.').next().unwrap_or_default().to_string();
    let fused = p.edges().iter().filter(|e| e.how == mr_core::EdgeHow::Fused);
    fused.filter_map(|e| e.edge.split_once("->")).flat_map(|(from, to)| [node(from), node(to)]).collect()
}

/// A planted node whose code may mark a refusal, in bindings 0 and 1: the second is not among
/// those it names for the unit's checks, read beside them where `BESIDE`.
struct Marks<const BESIDE: bool>;

impl<const BESIDE: bool> DynNode for Marks<BESIDE> {
    fn call(&mut self, _: usize, _: &mut Io) {}
    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![0], vec![0]]
    }
    fn refusal_reads(&self) -> Vec<usize> {
        vec![0]
    }
    fn refused(&self, read: &mut dyn FnMut(usize) -> Vec<u32>) -> Option<String> {
        let marked = read(0)[0] != 0 || BESIDE && read(1)[0] != 0;
        marked.then(|| "marked".into())
    }
}

fn marks<const BESIDE: bool>() -> Component {
    use mr_core::{Domain, FnDecl, OutputRole, Port, Read, Stored};
    let api = mr_parts::planted::apis(&mr_parts::library()).1;
    static TYPES: std::sync::OnceLock<[mr_core::ApiType; 1]> = std::sync::OnceLock::new();
    let numbers = Port::of::<Vec<u32>>("out").stored(Stored {
        types: TYPES.get_or_init(|| [mr_core::ApiType { api, name: "u32", decls: "" }]),
        ..Stored::new(
            1,
            |v| v.downcast_ref::<Vec<u32>>().expect("numbers").clone(),
            |w, _, _| Box::new(w.to_vec()),
        )
    });
    Component {
        outputs: vec![numbers],
        functions: vec![FnDecl {
            reads: vec![Read::State],
            writes: vec![Out::out.write(mr_core::Out::One)],
            apis: vec![api],
            pure: false,
            ..FnDecl::new("run", Domain::Once)
        }],
        code: vec![(api, "@group(0) @binding($bind.0) var<storage, read_write> $self.a: array<u32>;\n\
             @group(0) @binding($bind.1) var<storage, read_write> $self.b: array<u32>;\n\
             fn $self.run() -> u32 { return 5u + $self.a[0] + $self.b[0]; }\n")],
        ..Component::new("A planted node.", mr_core::node_maker(|_| Box::new(Marks::<BESIDE>)))
    }
}

/// A value set at an input node is refused when it is of another element than the input holds
/// (another type, however its words divide; fewer parts than it holds), naming the input, what
/// it holds and what was given; the program runs on as it was, a change set and not yet received
/// still to be. One a world feeds to it fails the frame.
#[test]
fn a_value_of_another_element_than_its_input_holds_is_refused_naming_the_input() {
    let types = mr_core::input::stored_types(&mr_parts::library());
    let (mut others, mut fewer) = (0, 0);
    // A type of members is held as its members, each listed among the stored types.
    let types: Vec<_> = types.into_iter().filter(|t| !t.1.has_members()).collect();
    for (k, (name, port)) in types.iter().enumerate() {
        // A structure output asks every part its type states but those its input node states (a
        // request by its knobs, no part of the value given).
        let g = built(|s| {
            let i = s.input(name).named("i");
            s.output(i).named("o");
        });
        let Some(mut p) = compile(&g, &mr_parts::library()) else { return };
        let parts = port.parts.as_ref().map_or(vec![], |p| p.names(!p.stated_bits()));
        let held = InputElement::of(name, &parts);
        assert_eq!(p.input_element("i"), Ok(&held));
        // Whole elements of the type held, and of another: the next type.
        let words = |of: &mr_core::Port| vec![1; port.holding(mr_core::PartBits::MAX).stored.unwrap().words * of.stored.unwrap().words];
        p.set_input("i", &held, words(port)).unwrap();
        // The program alone: no world feeds the input anew.
        let before = p.program.next_stored().unwrap()[0].1.clone();
        // Changes are received by one run: the same set again stand while others are refused.
        if port.changes.is_some() {
            assert!(!before.is_empty(), "{name}: the changes set");
            p.set_input("i", &held, words(port)).unwrap();
        }
        let mut refused = |given: InputElement, words: Vec<u32>| {
            let why = p.set_input("i", &given, words).expect_err("a value of another element was taken");
            assert_eq!(why, format!("input node `i` holds {held}, given {given}"));
        };
        let (other, of) = &types[(k + 1) % types.len()];
        refused(InputElement::of(other, &[]), words(of));
        others += 1;
        for k in 0..parts.len() {
            let some: Vec<&str> = parts.iter().copied().enumerate().filter(|(j, _)| *j != k).map(|(_, p)| p).collect();
            refused(InputElement::of(name, &some), words(port));
            fewer += 1;
        }
        assert!(p.program.next_stored().unwrap()[0].1 == before, "{name}: refused, it runs on as it was");
    }
    assert!(others > 0 && fewer > 0);
    // Fed by a world of another type: the first input of a structure a world feeds and one it does
    // not.
    let g = structure(GRAPH_NAMES[0]);
    let Some(mut p) = compile(&g, &mr_parts::library()) else { return };
    let inputs = p.inputs();
    let (_, world) = inputs.iter().find(|(n, _)| p.feeder.feeds(n)).unwrap();
    let (name, ty) = inputs.iter().find(|(n, _)| !p.feeder.feeds(n)).unwrap();
    p.feeder = mr_testing::feeder(&[(name.clone(), world.clone())]);
    let f = p.frame().expect_err("a value of another element gave a frame");
    assert_eq!(f.reason, format!("input node `{name}` holds `{ty}`, given `{world}`"));
}

/// Reading a refusal in a binding beside those read with the unit's checks waits once more.
#[test]
fn a_refusal_read_beside_the_unit_s_checks_is_a_wait_counted() {
    let mut lib = mr_parts::library();
    lib.components_mut().extend([(Planted::Named.name(), mr_core::component_maker(marks::<false>)), (Planted::Beside.name(), mr_core::component_maker(marks::<true>))]);
    let mut waits = vec![];
    for node in [Planted::Named, Planted::Beside] {
        let g = built(|s| {
            let gpu = s.unit(&["gpu"]);
            let m = s.add(node).named("m").within(gpu);
            s.output(m.out(Out::out));
        });
        let Some(mut p) = compile(&g, &lib) else { return };
        assert_eq!(frame_stored(&mut p, SCREEN).unwrap()[0].1[..], [5]);
        waits.push(p.waits());
    }
    assert_eq!(waits, [1, 2]);
}

