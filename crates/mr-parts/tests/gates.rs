//! Gates on edges. Every edge of the plain program (on the CPU and all on the GPU) and faces gated
//! in turn with no latency gives the plain structure's frames (marked late too: the late
//! structure's frames), or is refused as a type mismatch, saying why. On the first edge of the
//! plain program that takes a gate (found by trying, none named): latency L makes every frame take
//! at least L with the same frames, two gates add up, bandwidth B makes every frame take at least
//! the bytes the relay passed over B (the relay's sockets are real: it passes bytes every frame).
//! The world's edge into the plain program's storage, any number waiting, gated: the first frame runs before any value
//! arrives, which takes at least the latency, and each frame shows the plain structure's world
//! after some number of its values, never fewer than before and never more than arrived, each value
//! set once the one before is shown. With the option to make gated edges asynchronous, every
//! in-frame edge gated is either made so (and streams) or reported with why not, the world's edge
//! made so. The iterated edge of discover on the CPU and on the GPU gated: it stays
//! iterated, frames equal the ungated ones (on the CPU the rounds' joined items too), and each
//! frame takes at least each gate's latency once per round, a round's values crossing it, the
//! empty one ending the rounds among them. A structure states gates and their knobs; a knob a gate lacks is refused.
//! Loss: the edge out of the plain program's node `prim` led through a planted pass-through whose
//! output is shown in its stored form: at loss 0 the plain frames; at loss 1 without resending
//! the reader gets zeros of the value's length and the frame runs; at loss 0.5 with a seed the
//! same holes every run, each piece's words either the plain run's or zeros, some of each;
//! resending, the plain frames, later (at least three latencies a frame: pieces, notice, pieces
//! again), the relays counting drops. Every edge of the plain program gated at loss 0.3, in its
//! frame and late, the world's edge any number waits on too, runs or fails contained;
//! the iterated edge of discover resending gives its plain frames. Every edge carrying
//! open functions of the plain program (on the CPU, its walk on the GPU, all on the GPU) and
//! spine-mesh gated (latency 0 and 5 ms): the state they run over crosses (the relay passes bytes),
//! with the stored value they read where they read one (the triangles of spine-mesh), and the
//! frames are the plain ones; late, the
//! late structure's (or the same mismatch); at loss 1 the frame runs or fails contained. A problem
//! of a gated edge names the edge, quoting names as given. Values set on an input led through a
//! gate to a planted node taking an asynchronous edge each arrive once, in order, however many
//! are set between frames, none again once frames run on; as many as the edge lets wait at the
//! gate (before any frame: the newest replacing the oldest, counted). An asynchronous gated
//! edge from a planted counting node or planted open functions, in the frame or in a producer:
//! the source's part never waits for the gate (decided by the order of events: three frames run
//! while the first value crosses, a producer runs again before it arrives); each value arrives
//! once, in order, what is neither arrived nor replaced at most what may wait on each side of
//! the gate. An edge observed in a producer (in its frame or asynchronous) is an output: the
//! arrivals reported are the edges' as drawn, no name the system gave. A program dropped while
//! a value crosses a gate of any latency is gone at once. Structures are configured only by node
//! ids; no component is named.
use mr_testing::{compiled, frame, frame_stored, structure};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mr_parts::{Fed, image::Image};
use mr_core::structure::{
    Edge, EdgeSpec, End, Gate, GateSpec, NodeSpec, Part as _, Structure, Timing,
};
use mr_testing::built;
use mr_core::{
    Access, Component, Domain, DynNode, EdgeHow, FnDecl, BuiltStructure, InputRole, Io,
    Library, MakeComponent, Options, OutputRole, Port, Program, Read, Write, Why,
};

mr_core::roles! { in { r#in } out { out } }

mr_core::parts! { Planted { Shown = "shown", Count = "count", Opens = "opens", Asks = "asks" } }

const SCREEN: [u32; 2] = [80, 50];
const FRAMES: usize = 3;
/// The world's values the asynchronous edge is seen to show.
const VALUES: usize = 4;

/// `p` fed the test world with 24 edits a frame.
fn edited(mut p: Fed) -> Fed {
    p.feeder.set("world", "edits", 24.0).unwrap();
    p
}

fn options() -> Options {
    Options::default()
}

/// `g` compiled; `None` where its devices cannot be opened here.
fn compile_with(g: &BuiltStructure, lib: &Library, o: Options) -> Option<Result<Fed, Vec<mr_core::Invalid>>> {
    compiled(g, lib, o).map(|made| made.map(mr_testing::fed).map(edited))
}

fn compile(g: &BuiltStructure, lib: &Library) -> Option<Result<Fed, Vec<mr_core::Invalid>>> {
    compile_with(g, lib, options())
}

fn shot(p: &mut Fed) -> Vec<Image> {
    frame(p, SCREEN)
        .unwrap_or_else(|f| panic!("{f}"))
        .into_iter()
        .map(|(_, i)| i)
        .collect()
}

/// [`shot`], settled.
fn settled(p: &mut Fed) -> Vec<Image> {
    let frame = mr_testing::settled_frame(p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
    frame.into_iter().map(|(_, i)| i).collect()
}

fn frames(p: &mut Fed) -> Vec<Vec<Image>> {
    (0..FRAMES).map(|_| settled(p)).collect()
}

/// Whether `p`, one of whose edges holds its values back by a gate, which runs from the first frame
/// on, comes to show each of the frames `want` before the value of the next is set.
fn comes_to(p: &mut Fed, want: &[Vec<Image>]) -> bool {
    want.iter().all(|want| {
        let (start, mut shown) = (Instant::now(), settled(p));
        while !same(std::slice::from_ref(&shown), std::slice::from_ref(want)) && start.elapsed() < Duration::from_secs(20) {
            let next = p.program.next_values().unwrap_or_else(|f| panic!("{f}"));
            shown = mr_parts::images(&next, Some(SCREEN)).into_iter().map(|(_, i)| i).collect();
        }
        same(&[shown], std::slice::from_ref(want))
    })
}

fn same(a: &[Vec<Image>], b: &[Vec<Image>]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x.len() == y.len() && x.iter().zip(y).all(|(i, j)| i.rgb == j.rgb))
}

fn gate(knobs: &[(&str, f64)]) -> GateSpec {
    GateSpec {
        knobs: knobs.iter().map(|(n, v)| (n.to_string(), *v)).collect(),
        ..Default::default()
    }
}

/// Its mark `fuse` or `apart` taken off, if it has one.
fn unfused(e: &mut EdgeSpec) {
    if let Timing::InRun { fuse, .. } = &mut e.timing {
        *fuse = None;
    }
}

fn gated(g: &BuiltStructure, k: usize, gates: Vec<GateSpec>) -> BuiltStructure {
    let mut with = g.clone();
    with.edges[k].gates = gates;
    unfused(&mut with.edges[k]);
    with
}

fn shown(e: &mr_core::structure::EdgeSpec) -> String {
    format!("{} -> {}", e.from, e.to)
}

/// A refusal of a gate on a type with nothing to send (no stored form, not open).
fn unsendable(e: &[mr_core::Invalid]) -> bool {
    e.iter().all(|e| e.why == Why::TypeMismatch)
}

#[test]
fn every_edge_gated_without_latency_gives_the_plain_frames() {
    // Its many programs find the devices open.
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    for name in ["plain", "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu", "faces.rs"] {
        let g = structure(name);
        let Some(plain) = compile(&g, &lib) else {
            eprintln!("SKIPPED: {name}");
            continue;
        };
        let want = frames(&mut plain.unwrap());
        let mut crossed = 0;
        for k in 0..g.edges.len() {
            let edge = shown(&g.edges[k]);
            let with = gated(&g, k, vec![gate(&[])]);
            let mut p = match compile(&with, &lib).unwrap() {
                Ok(p) => p,
                Err(e) => {
                    assert!(unsendable(&e), "{name}, {edge} gated: {e:?}");
                    continue;
                }
            };
            let report = p.edge_shown(k).unwrap().clone();
            assert_eq!(report.gates.len(), 1, "{name}, {edge}: {report}");
            assert!(report.to_string().contains("through gate"), "{report}");
            let only = mr_testing::only_asynchronous(&lib, &g, k);
            let shows = if only { comes_to(&mut p, &want) } else { same(&frames(&mut p), &want) };
            assert!(shows, "{name}, {edge} gated: frames differ");
            if only {
                crossed += 1;
                continue;
            }
            // From the previous frame, through the gate: the late structure's frames.
            let mut late = g.clone();
            late.edges[k].timing = Timing::Late;
            let late_want = match compile(&late, &lib).unwrap() {
                Ok(mut p) => frames(&mut p),
                Err(_) => continue,
            };
            let mut late_gated = gated(&late, k, vec![gate(&[])]);
            late_gated.edges[k].timing = Timing::Late;
            let mut p = compile(&late_gated, &lib).unwrap().unwrap();
            let report = p.edge_shown(k).unwrap();
            assert_eq!(report.how, EdgeHow::Late, "{name}, {edge}");
            assert!(same(&frames(&mut p), &late_want), "{name}, {edge} late, gated: frames differ");
            println!("{name}, {edge}: crosses a gate, in this frame and late");
            crossed += 1;
        }
        assert!(crossed > 0, "{name}: no edge takes a gate");
    }
}

/// The plain program and the first of its edges that takes a gate.
fn spine() -> (BuiltStructure, usize, Vec<Vec<Image>>) {
    let lib = mr_parts::library();
    let g = structure("plain");
    let want = frames(&mut compile(&g, &lib).unwrap().unwrap());
    let k = (0..g.edges.len())
        .find(|&k| compile(&gated(&g, k, vec![gate(&[])]), &lib).unwrap().is_ok())
        .expect("an edge that takes a gate");
    (g, k, want)
}

/// Each frame's time and the bytes the relays passed in it.
fn timed(p: &mut Fed) -> (Vec<Vec<Image>>, Vec<(Duration, u64)>) {
    let mut out = vec![];
    let mut times = vec![];
    for _ in 0..FRAMES {
        let (start, bytes) = (Instant::now(), p.traffic().relayed());
        out.push(shot(p));
        times.push((start.elapsed(), p.traffic().relayed() - bytes));
    }
    (out, times)
}

#[test]
fn latency_is_added_to_every_frame_and_gates_add_up() {
    let lib = mr_parts::library();
    let (g, k, want) = spine();
    let edge = shown(&g.edges[k]);
    for latencies in [vec![40.0], vec![25.0, 30.0]] {
        let gates = latencies.iter().map(|&l| gate(&[("latency", l)])).collect();
        let mut p = compile(&gated(&g, k, gates), &lib).unwrap().unwrap();
        let report = p.edge_shown(k).unwrap();
        assert_eq!(report.gates.len(), latencies.len(), "{edge}");
        let (out, times) = timed(&mut p);
        assert!(same(&out, &want), "{edge} {latencies:?}: frames differ");
        let least = Duration::from_secs_f64(latencies.iter().sum::<f64>() / 1e3);
        for (t, bytes) in &times {
            assert!(*t >= least, "{edge} {latencies:?}: a frame took {t:?}");
            assert!(*bytes > 0, "{edge}: the relay passed nothing");
        }
        println!("{edge}, latencies {latencies:?} ms: frames took {times:?}");
    }
}

#[test]
fn bandwidth_paces_the_bytes() {
    let lib = mr_parts::library();
    let (g, k, want) = spine();
    let edge = shown(&g.edges[k]);
    let mb = 1.0;
    let mut p = compile(&gated(&g, k, vec![gate(&[("bandwidth", mb)])]), &lib)
        .unwrap()
        .unwrap();
    let (out, times) = timed(&mut p);
    assert!(same(&out, &want), "{edge}: frames differ");
    for (t, bytes) in &times {
        assert!(*bytes > 0, "{edge}: the relay passed nothing");
        let least = Duration::from_secs_f64(*bytes as f64 / (mb * 1e6));
        assert!(*t >= least, "{edge}: {bytes} bytes in {t:?} at {mb} MB/s");
    }
    println!("{edge} at {mb} MB/s: (frame time, bytes) {times:?}");
}

/// The values that arrived at the reader of the asynchronous edge `e`, reported under the
/// source it was drawn from whatever stands on it; no other node is reported.
fn arrived(p: &Program, e: &mr_core::structure::EdgeSpec) -> u64 {
    let all = p.arrived();
    assert!(all.iter().all(|(n, _)| *n == e.from.node || n.starts_with(&format!("{}.", e.from.node))), "{}: arrivals reported as {all:?}", shown(e));
    // Of a world, every member arrives by an edge of its own: the one the edge's port reads.
    let member = e.to.port.split_once('.').map_or(e.to.port.as_str(), |p| p.1);
    let of_edge = |n: &str| n == e.from.node || !n.contains('.') || n.ends_with(&format!(".{member}")) || member == "changes" && n.ends_with(".geometry");
    all.iter().filter(|a| of_edge(&a.0)).map(|a| a.1).sum()
}

/// The plain program, the edge of its world into its storage stating any number of values waiting,
/// and that edge.
fn streamed() -> (BuiltStructure, usize) {
    let mut g = structure("plain");
    let (world, store) = (mr_testing::world(&g).to_string(), mr_testing::storage(&g).id.clone());
    let k = g.edges.iter().position(|e| e.from.node == world && e.to.node == store).expect("the world's edge");
    g.edges[k].timing = Timing::Asynchronous { knobs: vec![("waiting".into(), f64::INFINITY)] };
    (g, k)
}

#[test]
fn a_gated_asynchronous_edge_never_holds_the_frame() {
    let lib = mr_parts::library();
    let (g, k) = streamed();
    let edge = shown(&g.edges[k]);
    let mut plain = compile(&g, &lib).unwrap().unwrap();
    let plain: Vec<Vec<Image>> = (0..VALUES).map(|_| settled(&mut plain)).collect();
    let empty = settled(&mut compile(&mr_testing::before_its_world(&g, &g.edges[k].from.node), &lib).unwrap().unwrap());
    let latency = 150.0;
    let start = Instant::now();
    let mut p = compile(&gated(&g, k, vec![gate(&[("latency", latency)])]), &lib)
        .unwrap()
        .unwrap();
    let report = p.edge_shown(k).unwrap();
    assert!(matches!(report.how, EdgeHow::Asynchronous { .. }), "{report}");
    assert_eq!(report.gates.len(), 1, "{report}");
    // Decided by the order of events, whatever the latency (0 alike): the world's value is
    // given before the first frame, the gates run from that frame on, and it takes what waited
    // at its start: a value in it was waited for. Only the gates may have taken a value (from
    // the edge's source), none the frame.
    let first = shot(&mut p);
    assert!(
        same(&[first], std::slice::from_ref(&empty)) && arrived(&p, &g.edges[k]) == 0,
        "{edge}: the frame waited for the gate: {:?}",
        p.arrived()
    );
    // The world's values a frame shows: never fewer than before, never more than arrived at the
    // frame (from the gates). Each value set crosses once; the next is set once the last is
    // shown, and the frames between are run without setting any.
    let (mut shows, mut set, mut first) = (0, 1, None);
    while shows < VALUES {
        assert!(start.elapsed() < Duration::from_secs(60), "{edge}: values stopped arriving");
        if shows == set {
            p.feeder.feed(&mut p.program).unwrap();
            set += 1;
        }
        let shown: Vec<Image> = match p.program.next_values() {
            Ok(o) => mr_parts::images(&o, Some(SCREEN)).into_iter().map(|(_, i)| i).collect(),
            Err(f) => panic!("{f}"),
        };
        let at_frame = arrived(&p, &g.edges[k]);
        let most = (at_frame as usize).min(set);
        shows = (shows..=most)
            .find(|&m| same(std::slice::from_ref(&shown), std::slice::from_ref(if m == 0 { &empty } else { &plain[m - 1] })))
            .unwrap_or_else(|| panic!("{edge}: the frame shows none of {shows}..={most} values"));
        if most > 0 {
            first.get_or_insert(start.elapsed());
        }
    }
    let first = first.unwrap();
    assert!(first >= Duration::from_secs_f64(latency / 1e3), "{edge}: arrived after {first:?}");
    println!("{edge} gated, {latency} ms: the first value after {first:?}");
}

/// Component `make`, its nodes counting in `rounds` the calls of its functions reading its
/// input `input` (a call a round where an iterated edge feeds it); without the code that would run
/// in place of its nodes' own.
fn counted(make: MakeComponent, rounds: Arc<AtomicU64>, input: String) -> MakeComponent {
    mr_core::component_maker(move || {
        let c = make();
        let i = c.inputs.iter().position(|p| p.name == input).expect("the input counted");
        let marked: Vec<bool> = c.functions.iter().map(|f| f.reads_input(i)).collect();
        let (new, rounds) = (c.new.clone(), rounds.clone());
        let new = mr_core::node_maker(move |k| {
            let (rounds, marked) = (rounds.clone(), marked.clone());
            mr_testing::around::around(new(k), move |inner, function, io| {
                if marked[function] {
                    rounds.fetch_add(1, Ordering::SeqCst);
                }
                inner.call(function, io);
            })
        });
        let native = mr_parts::library().native_apis();
        let code = c.code.iter().filter(|(api, _)| !native.contains(api)).cloned().collect();
        Component { new, code, ..c }
    })
}

/// Every output of each frame, in its stored form.
fn stored_frames(p: &mut Fed) -> Vec<Vec<(String, Vec<u32>)>> {
    (0..FRAMES)
        .map(|_| {
            mr_testing::words(frame_stored(p, SCREEN).unwrap_or_else(|f| panic!("{f}")))
        })
        .collect()
}

#[test]
fn a_gate_on_an_iterated_edge_is_crossed_once_a_round() {
    // Its many programs find the devices open.
    let _keep = mr_core::Keep::new();
    let mut lib = mr_parts::library();
    let g = structure("discover");
    let k = g.edges.iter().position(|e| e.timing == Timing::Iterated).expect("an iterated edge");
    let (edge, node) = (shown(&g.edges[k]), g.edges[k].to.node.clone());
    // The same structure, the calls of the node taking the rounds counted, the items fed back
    // read after the rounds too.
    let mut with_items = g.clone();
    with_items.outputs.push(("fed".into(), g.edges[k].from.clone()));
    let mut count = with_items.clone();
    let n = count.nodes.iter().position(|n| n.id == node).unwrap();
    let make = lib.listed(&count.nodes[n].component).unwrap().1.clone();
    let calls = Arc::new(AtomicU64::new(0));
    let port = g.edges[k].to.port.clone();
    lib.components_mut().push(("counted", counted(make, calls.clone(), port)));
    count.nodes[n].component = "counted".into();
    let mut plain = compile(&count, &lib).unwrap().unwrap();
    let mut rounds = vec![];
    let want: Vec<_> = (0..FRAMES)
        .map(|_| {
            calls.store(0, Ordering::SeqCst);
            let out = frame_stored(&mut plain, SCREEN).unwrap();
            rounds.push(calls.load(Ordering::SeqCst) as u32);
            mr_testing::words::<Vec<_>>(out)
        })
        .collect();
    assert!(rounds.iter().all(|&r| r >= 3), "rounds: {rounds:?}");
    assert!(want[0].iter().any(|(n, w)| n == "fed" && !w.is_empty()));
    // Without latency, then with it, once and twice on the edge.
    for latencies in [vec![0.0], vec![30.0], vec![15.0, 20.0]] {
        let gates: Vec<_> = latencies.iter().map(|&l| gate(&[("latency", l)])).collect();
        let with = gated(&with_items, k, gates.clone());
        let mut p = compile(&with, &lib).unwrap().unwrap();
        let report = p.edge_shown(k).unwrap();
        assert_eq!(report.how, EdgeHow::Iterated, "{report}");
        assert_eq!(report.gates.len(), latencies.len(), "{report}");
        assert_eq!(stored_frames(&mut p), want, "{edge} {latencies:?}: frames differ");
        let latency = Duration::from_secs_f64(latencies.iter().sum::<f64>() / 1e3);
        for name in ["discover", "discover store.place=gpu walk.place=gpu disc.place=gpu shade.place=gpu"] {
            let g = structure(name);
            let Some(plain) = compile(&g, &lib) else {
                eprintln!("SKIPPED: {name}");
                continue;
            };
            let images = frames(&mut plain.unwrap());
            let k = g.edges.iter().position(|e| e.timing == Timing::Iterated).expect("an iterated edge");
            let mut p = compile(&gated(&g, k, gates.clone()), &lib).unwrap().unwrap();
            let (out, times) = timed(&mut p);
            assert!(same(&out, &images), "{name} {latencies:?}: frames differ");
            for ((t, bytes), &r) in times.iter().zip(&rounds) {
                assert!(*t >= latency * r, "{name} {latencies:?}: {r} rounds in {t:?}");
                assert!(*bytes > 0, "{name}: the relay passed nothing");
            }
            println!("{name}, latencies {latencies:?} ms, rounds {rounds:?}: frames took {times:?}");
        }
    }
}

#[test]
fn gates_are_written_on_edges() {
    // The renderer's asynchronous edge, as `state` states it anew.
    let edged = |state: &dyn Fn(&mut EdgeSpec)| {
        let (mut g, a) = streamed();
        g.edges[a].timing = Timing::asynchronous();
        state(&mut g.edges[a]);
        (g, a)
    };
    let (g, a) = edged(&|e| {
        e.timing = Timing::Asynchronous { knobs: vec![("waiting".into(), 2.0)] };
        e.gates = vec![gate(&[("latency", 5.0)]), gate(&[("bandwidth", 3.0), ("piece", 500.0)])];
    });
    assert_eq!(g.edges[a].gates[0].knob("bandwidth"), Some(0.0), "the default");
    let lib = mr_parts::library();
    let p = Program::compile_with(&g, &lib, options()).map(mr_testing::fed).unwrap();
    let report = p.edge_shown(a).unwrap().to_string();
    assert!(
        report.contains("waiting=2")
            && report.contains("through gate latency=5 ms bandwidth=unlimited")
            && report.contains("through gate latency=0 ms bandwidth=3 MB/s piece=500 bytes loss=0 seed=0 resend=0"),
        "{report}"
    );
    for (bad, why, named) in [
        (&[("speed", 3.0)][..], Why::Unknown, "`speed`"),
        (&[("latency", -1.0)], Why::Value, "`latency`"),
        (&[("piece", 0.4)], Why::Value, "`piece`"),
        (&[("loss", 2.0)], Why::Value, "`loss`"),
        (&[("resend", 0.5)], Why::Value, "`resend`"),
        (&[("loss", 1.0), ("resend", 1.0)], Why::Value, "`loss=1`"),
    ] {
        let (g, _) = edged(&|e| e.gates = vec![gate(bad)]);
        let e = Program::compile_with(&g, &lib, options()).map(mr_testing::fed).err().unwrap();
        let at = "world.geometry.value -> store.changes.geometry";
        assert!(e.iter().any(|e| *e == (why, at) && e.reason.contains(named)), "{bad:?}: {e:?}");
    }
    // On an edge of the frame marked `fuse`: the gate stands between what would be one function.
    let (mut g, _) = streamed();
    let k = g.edges.iter().position(|e| matches!(e.timing, Timing::InRun { .. })).expect("an edge of the frame");
    g.edges[k].timing = Timing::InRun { fuse: Some(true), said: false };
    g.edges[k].gates = vec![gate(&[])];
    let e = Program::refused(&g, &lib, options());
    assert!(e.iter().any(|e| *e == (Why::Conflict, shown(&g.edges[k]).as_str())), "{e:?}");
}

/// A planted node reading its input whole and writing it again through the stored form of the
/// element its port (of the type it passes) holds (the bits of the parts held,
/// [`mr_core::Parts`]).
struct Pass(mr_core::PartBits, Port);

impl DynNode for Pass {
    fn call(&mut self, _: usize, io: &mut Io) {
        let stored = self.1.holding(self.0).stored.unwrap();
        let words = (stored.upload)(io.read_value(In::r#in).expect("connected"));
        io.write_value(Out::out, (stored.download)(&words, None, stored.held));
    }
}

/// The planted pass-through of type `ty`: input `in`, output `out` carrying it.
fn pass(ty: Port) -> Component {
    let port = |name| Port { name, within: vec![], carries: vec![], gives: vec![], ..ty.clone() };
    Component {
        inputs: vec![port("in")],
        outputs: vec![port("out").carries(In::r#in)],
        functions: vec![FnDecl {
            reads: vec![In::r#in.read(Access::AtAny)],
            writes: vec![Out::out.write(mr_core::Out::One)],
            apis: mr_parts::library().native_apis(),
            ..FnDecl::new("pass", Domain::Once)
        }],
        ..Component::new(
            "Passes its input on.",
            mr_core::node_maker(move |k| {
                let parts = ty.parts.as_ref().map_or(&[][..], |p| p.parts);
                Box::new(Pass((0..parts.len()).filter(|&b| k.gives(Out::out, parts[b].name)).fold(0, |m, b| m | 1 << b), ty.clone()))
            }),
        )
    }
}

/// The plain program with the edge out of `prim` led through a planted pass-through (`pass`), its
/// first part gated by `gates` and the pass-through's output shown as `crossed`; the library
/// with the pass-through.
fn through_pass(gates: Vec<GateSpec>) -> (BuiltStructure, Library) {
    let mut lib = mr_parts::library();
    let mut g = structure("plain");
    let k = g.edges.iter().position(|e| e.from.node == "prim").expect("an edge out of prim");
    let from = g.edges[k].from.clone();
    let spec = g.nodes.iter().find(|n| n.id == from.node).unwrap();
    let ty = lib.component(&spec.component).unwrap().outputs.into_iter().find(|p| p.name == from.port).unwrap();
    lib.components_mut().push(("planted_pass", mr_core::component_maker(move || pass(ty.clone()))));
    g.nodes.push(NodeSpec {
        id: "pass".into(),
        component: "planted_pass".into(),
        knobs: vec![],
        unit: None,
        api: None,
        on: vec![],
        by: None,
        of: None,
        choices: vec![],
        places: Default::default(),
    });
    let mut out = g.edges[k].clone();
    out.from = End { node: "pass".into(), port: "out".into() };
    g.edges[k].to = End { node: "pass".into(), port: "in".into() };
    g.edges[k].gates = gates;
    unfused(&mut g.edges[k]);
    g.edges.push(out);
    g.outputs.push(("crossed".into(), End { node: "pass".into(), port: "out".into() }));
    (g, lib)
}

/// Each frame's words of the output `crossed`, the image's words, and the frame's time.
fn crossed(p: &mut Fed) -> Vec<(Vec<u32>, Vec<u32>, Duration)> {
    (0..FRAMES)
        .map(|_| {
            let start = Instant::now();
            let out = frame_stored(p, SCREEN).unwrap_or_else(|f| panic!("{f}"));
            let t = start.elapsed();
            let get = |want: bool| out.iter().find(|(n, ..)| (n == "crossed") == want).unwrap().1.to_vec();
            (get(true), get(false), t)
        })
        .collect()
}

/// Per frame, what [`crossed`] gives.
type Crossed = Vec<(Vec<u32>, Vec<u32>, Duration)>;

fn run_through(gates: Vec<GateSpec>) -> Crossed {
    run_dropping(gates).0
}

/// [`run_through`], and how many pieces its gates dropped.
fn run_dropping(gates: Vec<GateSpec>) -> (Crossed, u64) {
    let (g, lib) = through_pass(gates);
    let mut p = compile(&g, &lib).unwrap().unwrap();
    (crossed(&mut p), p.traffic().dropped())
}

#[test]
fn a_lossy_gate_leaves_zeros_where_pieces_were_lost() {
    let plain = run_through(vec![]);
    assert!(plain.iter().all(|(w, ..)| w.iter().any(|&x| x != 0)), "plain values hold something");
    let same_as_plain = |got: &[(Vec<u32>, Vec<u32>, Duration)]| {
        got.iter().zip(&plain).all(|(a, b)| a.0 == b.0 && a.1 == b.1)
    };
    // No loss: today's frames.
    assert!(same_as_plain(&run_through(vec![gate(&[("loss", 0.0)])])), "loss 0");
    // All lost: zeros of the value's length, and the frame runs on them.
    let (all, dropped) = run_dropping(vec![gate(&[("loss", 1.0)])]);
    assert!(dropped > 0, "nothing dropped");
    for ((w, image, _), (pw, pimage, _)) in all.iter().zip(&plain) {
        assert_eq!(w.len(), pw.len(), "the length travels");
        assert!(w.iter().all(|&x| x == 0), "loss 1: not all zeros");
        assert_ne!(image, pimage, "loss 1: the image as the plain one");
    }
    // Half lost, seeded: the same holes every run; each piece the plain run's or zeros.
    let piece = 400;
    let half = || run_through(vec![gate(&[("loss", 0.5), ("seed", 7.0), ("piece", piece as f64)])]);
    let (one, two) = (half(), half());
    assert!(one.iter().zip(&two).all(|(a, b)| a.0 == b.0 && a.1 == b.1), "holes differ between runs");
    let (mut kept, mut lost) = (0, 0);
    for ((w, ..), (pw, ..)) in one.iter().zip(&plain) {
        assert_eq!(w.len(), pw.len());
        for (got, want) in w.chunks(piece / 4).zip(pw.chunks(piece / 4)) {
            if got.iter().all(|&x| x == 0) && want.iter().any(|&x| x != 0) {
                lost += 1;
            } else {
                assert_eq!(got, want, "a piece neither arrived nor lost");
                kept += 1;
            }
        }
    }
    assert!(kept > 0 && lost > 0, "pieces kept {kept}, lost {lost}");
    println!("loss 0.5, seed 7: {kept} pieces kept, {lost} lost over {FRAMES} frames");
    // Resending: complete, late.
    let latency = 20.0;
    let base = run_through(vec![gate(&[("latency", latency)])]);
    let (resent, dropped) = run_dropping(vec![gate(&[("latency", latency), ("loss", 0.5), ("resend", 1.0)])]);
    assert!(dropped > 0, "resending: nothing dropped");
    assert!(same_as_plain(&resent), "resending: frames differ");
    for (r, b) in resent.iter().zip(&base) {
        assert!(r.2 >= Duration::from_secs_f64(3.0 * latency / 1e3), "resent in {:?}", r.2);
        assert!(b.2 >= Duration::from_secs_f64(latency / 1e3), "without loss in {:?}", b.2);
    }
    let times = |v: &[(Vec<u32>, Vec<u32>, Duration)]| v.iter().map(|x| x.2).collect::<Vec<_>>();
    println!("{latency} ms: without loss {:?}, resending at 0.5 {:?}", times(&base), times(&resent));
}

#[test]
fn every_edge_at_loss_runs_or_fails_contained() {
    let lib = mr_parts::library();
    let lossy = || vec![gate(&[("loss", 0.3), ("seed", 3.0), ("piece", 64.0)])];
    let g = structure("plain");
    let (mut ran, mut failed) = (0, vec![]);
    for k in 0..g.edges.len() {
        for late in [false, true] {
            let edge = shown(&g.edges[k]);
            let mut with = gated(&g, k, lossy());
            if late {
                with.edges[k].timing = Timing::Late;
            }
            let mut p = match compile(&with, &lib).unwrap() {
                Ok(p) => p,
                Err(e) => {
                    assert!(late || unsendable(&e), "{edge}: {e:?}");
                    continue;
                }
            };
            for _ in 0..FRAMES {
                match frame(&mut p, SCREEN) {
                    Ok(_) => ran += 1,
                    Err(f) => {
                        println!("{edge} (late {late}) at loss 0.3 failed, contained: {f}");
                        failed.push(edge.clone());
                        break;
                    }
                }
            }
        }
    }
    println!("plain at loss 0.3: {ran} frames ran; failed contained: {failed:?}");
    assert!(ran > 0);
    // The world's asynchronous edge: frames run while values arrive with holes.
    let (g, k) = streamed();
    let mut p = compile(&gated(&g, k, lossy()), &lib).unwrap().unwrap();
    let start = Instant::now();
    while arrived(&p, &g.edges[k]) < 2 {
        assert!(start.elapsed() < Duration::from_secs(60), "values stopped arriving");
        if let Err(f) = frame(&mut p, SCREEN) {
            println!("the world's edge at loss 0.3 failed, contained: {f}");
            break;
        }
    }
    // The iterated edge, resending: its plain frames.
    let g = structure("discover");
    let k = g.edges.iter().position(|e| e.timing == Timing::Iterated).expect("an iterated edge");
    let want = frames(&mut compile(&g, &lib).unwrap().unwrap());
    let resend = vec![gate(&[("loss", 0.5), ("resend", 1.0), ("piece", 64.0)])];
    let mut p = compile(&gated(&g, k, resend), &lib).unwrap().unwrap();
    assert!(same(&frames(&mut p), &want), "discover's iterated edge resending: frames differ");
}

/// Whether `e` (an output of a node of `g`) carries open functions.
fn open(lib: &Library, g: &BuiltStructure, e: &End) -> bool {
    let Some(node) = g.nodes.iter().find(|n| n.id == e.node) else { return false };
    let Some(c) = lib.component(&node.component) else { return false };
    let Some(port) = c.outputs.iter().position(|p| p.name == e.port) else { return false };
    c.functions.iter().any(|f| f.writes.contains(&Write::Output { port, how: mr_core::Out::Callable }))
}

#[test]
fn every_open_edge_gated_carries_the_state_its_functions_run_over() {
    // Its many programs find the devices open.
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let mut crossed = 0;
    for name in ["plain", "plain walk.place=gpu prim.place=gpu shade.place=gpu", "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu", "spine-mesh"] {
        let g = structure(name);
        let Some(plain) = compile(&g, &lib) else {
            eprintln!("SKIPPED: {name}");
            continue;
        };
        let want = frames(&mut plain.unwrap());
        for k in (0..g.edges.len()).filter(|&k| open(&lib, &g, &g.edges[k].from)) {
            let edge = shown(&g.edges[k]);
            for latency in [0.0, 5.0] {
                // In the frame: the state crosses, the far side's nodes made again over it are
                // called, and the frames are the plain ones.
                let with = gated(&g, k, vec![gate(&[("latency", latency)])]);
                let mut p = compile(&with, &lib).unwrap().unwrap_or_else(|e| panic!("{name}, {edge} gated: {e:?}"));
                let report = p.edge_shown(k).unwrap().clone();
                assert_eq!(report.gates.len(), 1, "{name}, {edge}: {report}");
                assert!(matches!(report.how, EdgeHow::Called(_) | EdgeHow::CompiledIn), "{name}, {edge}: {report}");
                assert!(same(&frames(&mut p), &want), "{name}, {edge} gated at {latency} ms: frames differ");
                assert!(p.traffic().relayed() > 0, "{name}, {edge}: the relay passed nothing");
                // From the frame before, through the gate: as the late edge ungated, or refused
                // as it is (a type stating no empty value).
                let mut late = g.clone();
                late.edges[k].timing = Timing::Late;
                let mut late_gated = with.clone();
                late_gated.edges[k].timing = Timing::Late;
                match (compile(&late, &lib).unwrap(), compile(&late_gated, &lib).unwrap()) {
                    (Ok(mut l), Ok(mut lg)) => {
                        assert!(same(&frames(&mut lg), &frames(&mut l)), "{name}, {edge} late, gated at {latency} ms: frames differ");
                    }
                    (Err(a), Err(b)) => {
                        // Said of the edge and its source, gated or not.
                        let said = |e: &[mr_core::Invalid]| {
                            e.iter().map(|e| (e.why, e.at.clone())).collect::<Vec<_>>()
                        };
                        assert_eq!(said(&a), said(&b), "{name}, {edge} late");
                        assert!(b[0].why == Why::TypeMismatch && b[0].reason.contains(&format!("{} (through gate 1)", g.edges[k].from)), "{b:?}");
                    }
                    (l, lg) => panic!("{name}, {edge} late: ungated {:?}, gated {:?}", l.err(), lg.err()),
                }
            }
            // Every piece lost: the far side's nodes take all-zero words; the frame runs or
            // fails contained.
            let mut p = compile(&gated(&g, k, vec![gate(&[("loss", 1.0)])]), &lib).unwrap().unwrap();
            for _ in 0..FRAMES {
                if let Err(f) = frame(&mut p, SCREEN) {
                    println!("{name}, {edge} at loss 1 failed, contained: {f}");
                    break;
                }
            }
            println!("{name}, {edge}: its state crosses a gate, in this frame and late");
            crossed += 1;
        }
    }
    assert!(crossed > 0, "no open edge crossed a gate");
}

/// The open edges whose functions those of edge `k`'s source call, at any depth.
fn called_edges(lib: &Library, g: &BuiltStructure, k: usize) -> Vec<usize> {
    let (mut found, mut nodes) = (vec![], vec![g.edges[k].from.node.clone()]);
    while let Some(n) = nodes.pop() {
        for (j, e) in g.edges.iter().enumerate() {
            if e.to.node == n && j != k && !found.contains(&j) && open(lib, g, &e.from) {
                found.push(j);
                nodes.push(e.from.node.clone());
            }
        }
    }
    found
}

#[test]
fn open_functions_crossing_a_gate_call_late_ones_as_ungated() {
    // Its many programs find the devices open.
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let mut crossed = 0;
    for name in ["plain", "plain walk.place=gpu prim.place=gpu shade.place=gpu", "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu", "spine-mesh"] {
        let g = structure(name);
        if compile(&g, &lib).is_none() {
            eprintln!("SKIPPED: {name}");
            continue;
        }
        for k in (0..g.edges.len()).filter(|&k| open(&lib, &g, &g.edges[k].from)) {
            for j in called_edges(&lib, &g, k) {
                // The called edge late: the crossing functions call what it held as the frame
                // before ended (its type's empty value in the first frame), as ungated.
                let mut late = g.clone();
                late.edges[j].timing = Timing::Late;
                let want = match compile(&late, &lib).unwrap() {
                    Ok(mut p) => frames(&mut p),
                    Err(e) => {
                        println!("{name}, {} late: refused ungated: {e:?}", shown(&g.edges[j]));
                        continue;
                    }
                };
                let what = format!("{name}, {} gated calling {} late", shown(&g.edges[k]), shown(&g.edges[j]));
                for latency in [0.0, 5.0] {
                    let with = gated(&late, k, vec![gate(&[("latency", latency)])]);
                    let mut p = compile(&with, &lib).unwrap().unwrap_or_else(|e| panic!("{what}: {e:?}"));
                    assert!(same(&frames(&mut p), &want), "{what} at {latency} ms: frames differ");
                }
                println!("{what}: as ungated");
                crossed += 1;
            }
        }
    }
    assert!(crossed > 0, "no gated open edge called a late one");
}

#[test]
fn a_problem_of_a_gated_edge_is_said_of_the_edge_and_quotes_names_as_given() {
    let (mut g, lib) = through_pass(vec![gate(&[])]);
    let k = g.edges.iter().position(|e| !e.gates.is_empty()).expect("gated");
    let edge = shown(&g.edges[k]);
    // Two outputs of one name; the name reads as what the system calls the gate's end.
    let name = format!("gate 1 of {edge}.{}", g.edges[k].from.port);
    g.edges[k].observe = Some(name.clone());
    g.outputs[0].0 = name.clone();
    let e = compile(&g, &lib).expect("a CPU").err().expect("refused");
    assert!(e == [(Why::Twice, edge.as_str())] && e[0].reason.contains(&format!("`{name}`")), "{e:?}");
}

/// Numbers, one word each.
fn numbers(name: &'static str) -> Port {
    Port::of::<Vec<u32>>(name).stored(mr_core::Stored {
        ..mr_core::Stored::new(
            1,
            |v| v.downcast_ref::<Vec<u32>>().expect("numbers").clone(),
            |w, _, _| Box::new(w.to_vec()),
        )
    })
}

/// A planted node giving on what it read: in a frame where no value arrived, no numbers.
struct Shown;

impl DynNode for Shown {
    fn call(&mut self, _: usize, io: &mut Io) {
        let value = io.read::<Vec<u32>>(In::r#in).clone();
        io.write_value(Out::out, Box::new(value));
    }
}

/// Input `in` taking an asynchronous edge, output `out` giving on what it read.
fn shown_node() -> Component {
    Component {
        inputs: vec![numbers("in")],
        outputs: vec![numbers("out")],
        functions: vec![FnDecl {
            reads: vec![In::r#in.read(Access::AtAny)],
            writes: vec![Out::out.write(mr_core::Out::One)],
            apis: mr_parts::library().native_apis(),
            pure: false,
            ..FnDecl::new("run", Domain::Once)
        }],
        ..Component::new("Gives on what it read.", mr_core::node_maker(|_| Box::new(Shown)))
    }
}

/// Input `k` led to the planted `f` over an asynchronous edge on which `waiting` may wait,
/// through a gate of 5 ms; `f`'s value the output.
fn set_through_a_gate(waiting: f64) -> Program {
    let mut lib = mr_parts::library();
    lib.components_mut().push((Planted::Shown.name(), mr_core::component_maker(shown_node)));
    let g = built(|s| {
        let k = s.input("Vec<u32>").named("k");
        let f = s.add(Planted::Shown).named("f");
        let gate = Gate::default().knob("latency", 5);
        f.read(In::r#in, k).asynchronous().knob("waiting", waiting).gate(gate);
        s.output(f.out(Out::out)).named("f");
    });
    Program::compile_with(&g, &lib, options()).unwrap_or_else(|e| panic!("{e:?}"))
}

fn set(p: &mut Program, value: u32) {
    p.set_input("k", &mr_core::InputElement::of("Vec<u32>", &[]), vec![value]).unwrap();
}

/// Runs frames of `p` until `done` holds of the numbers that arrived so far, adding those of
/// each frame to `got`.
fn arrive(p: &mut Program, got: &mut Vec<u32>, done: impl Fn(&[u32]) -> bool) {
    let start = Instant::now();
    while !done(got) {
        assert!(start.elapsed() < Duration::from_secs(30), "arrived {got:?}");
        got.extend(p.next_stored().unwrap_or_else(|f| panic!("{f}")).remove(0).1.iter());
        got.dedup();
    }
}

/// Values the caller sets on an input led through a gate to a node taking an asynchronous edge
/// wait as they would ungated: set before any frame, between frames, several between two, each
/// arrives once, in order, none lost; frames run on after the last, the gate is never passed
/// again with one.
#[test]
fn every_value_set_through_a_gate_arrives_once_in_order() {
    let mut p = set_through_a_gate(f64::INFINITY);
    let mut got = vec![];
    (1..=5).for_each(|v| set(&mut p, v));
    for v in 6..=20 {
        set(&mut p, v);
        if v % 3 == 0 {
            got.extend(p.next_stored().unwrap_or_else(|f| panic!("{f}")).remove(0).1.iter());
        got.dedup();
        }
    }
    arrive(&mut p, &mut got, |got| got.len() >= 20);
    for _ in 0..20 {
        got.extend(p.next_stored().unwrap_or_else(|f| panic!("{f}")).remove(0).1.iter());
        got.dedup();
    }
    assert_eq!(got, (1..=20).collect::<Vec<u32>>());
    assert_eq!(p.replaced(), []);
}

/// As many values as `waiting` lets wait for the gate: set before any frame, the newest replace
/// the oldest, counted, and the rest arrive in order. Set while frames run, every value either
/// arrives or is counted replaced, those arriving in order: at most the values waiting at each
/// side of the gate.
#[test]
fn values_set_through_a_gate_wait_as_many_as_the_edge_lets() {
    let mut p = set_through_a_gate(2.0);
    let mut got = vec![];
    (1..=10).for_each(|v| set(&mut p, v));
    assert_eq!(p.replaced(), [("k".to_string(), 8)]);
    arrive(&mut p, &mut got, |got| got.len() >= 2);
    for _ in 0..20 {
        got.extend(p.next_stored().unwrap_or_else(|f| panic!("{f}")).remove(0).1.iter());
        got.dedup();
    }
    assert_eq!(got, [9, 10]);
    (11..=30).for_each(|v| set(&mut p, v));
    let replaced = |p: &Program| p.replaced().iter().map(|r| r.1).sum::<u64>() as usize;
    let start = Instant::now();
    while got.len() + replaced(&p) < 30 {
        assert!(start.elapsed() < Duration::from_secs(30), "arrived {got:?}, replaced {}", replaced(&p));
        got.extend(p.next_stored().unwrap_or_else(|f| panic!("{f}")).remove(0).1.iter());
        got.dedup();
    }
    let late = &got[2..];
    assert!(late.windows(2).all(|w| w[0] < w[1]) && late.last() == Some(&30), "{got:?}");
    assert!((2..=4).contains(&late.len()), "{got:?}");
}

/// Runs of the planted counting sources so far, one count to a test.
type Counts = Arc<AtomicU64>;

/// Gives [1], [2], [3], ... one a run, counting its runs in its [`Counts`].
struct Count(Counts);

impl DynNode for Count {
    fn call(&mut self, _: usize, io: &mut Io) {
        let n = self.0.fetch_add(1, Ordering::SeqCst) as u32 + 1;
        io.write_value(Out::out, Box::new(vec![n]));
    }
}

fn native() -> Vec<&'static str> {
    mr_parts::library().native_apis()
}

/// No input; output `out` giving the next number each run.
fn count_node(counts: Counts) -> Component {
    Component {
        outputs: vec![numbers("out")],
        functions: vec![FnDecl {
            writes: vec![Out::out.write(mr_core::Out::One)],
            apis: native(),
            pure: false,
            ..FnDecl::new("run", Domain::Once)
        }],
        ..Component::new(
            "Counts its runs.",
            mr_core::node_maker(move |_| Box::new(Count(counts.clone()))),
        )
    }
}

/// A planted type of open functions (a function of a number), its empty value giving 0.
type Opened = std::sync::Arc<dyn Fn(u32) -> u32 + Send + Sync>;

fn opened(name: &'static str) -> Port {
    Port::of::<Opened>(name).empty(mr_core::Empty {
        native: || Box::new(std::sync::Arc::new(|_: u32| 0u32) as Opened),
        code: &[],
        offers: &[],
    })
}

/// A count as its state, raised each run (counted in its [`Counts`]); its open functions add it.
struct Opens(u32, Counts);

impl DynNode for Opens {
    fn call(&mut self, f: usize, io: &mut Io) {
        if f == 0 {
            self.0 = self.1.fetch_add(1, Ordering::SeqCst) as u32 + 1;
            return;
        }
        let count = self.0;
        io.write::<Opened>(Out::out, std::sync::Arc::new(move |x: u32| x + count));
    }
    fn words_version(&self) -> u64 {
        self.0 as u64
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0]]
    }
    fn takes_words(&self) -> bool {
        true
    }
    fn take_words(&mut self, words: Vec<Vec<u32>>) {
        self.0 = words[0][0];
    }
}

/// No input; output `out` of open functions adding the count of its runs.
fn opens_node(counts: Counts) -> Component {
    Component {
        outputs: vec![opened("out")],
        functions: vec![
            FnDecl { reads: vec![Read::State], writes: vec![Write::State], apis: native(), pure: false, ..FnDecl::new("tick", Domain::Once) },
            FnDecl {
                reads: vec![Read::State],
                writes: vec![Out::out.write(mr_core::Out::Callable)],
                apis: native(),
                ..FnDecl::new("f", Domain::Open)
            },
        ],
        ..Component::new(
            "Counts its runs; its open functions add the count.",
            mr_core::node_maker(move |_| Box::new(Opens(0, counts.clone()))),
        )
    }
}

/// Gives what the open functions it takes give for 0, where nonzero.
struct Asks;

impl DynNode for Asks {
    fn call(&mut self, _: usize, io: &mut Io) {
        let v = io.read::<Opened>(In::r#in)(0);
        io.write_value(Out::out, Box::new(if v == 0 { vec![] } else { vec![v] }));
    }
}

/// Input `in` taking open functions asynchronously, output `out` what they give for 0.
fn asks_node() -> Component {
    Component {
        inputs: vec![opened("in")],
        outputs: vec![numbers("out")],
        functions: vec![FnDecl {
            reads: vec![In::r#in.read(Access::Calls)],
            writes: vec![Out::out.write(mr_core::Out::One)],
            apis: native(),
            pure: false,
            ..FnDecl::new("run", Domain::Once)
        }],
        ..Component::new(
            "Asks the open functions it takes.",
            mr_core::node_maker(|_| Box::new(Asks)),
        )
    }
}

/// The kinds of source an asynchronous gated edge can leave from (beside an input node): what
/// it is, whether it is in the frame, and what builds it, the reader's output `f`, giving the
/// edge `src.out -> f.in`.
const SOURCES: [(&str, bool, Source); 4] = [
    ("the frame", true, |s| {
        let (src, f) = (s.add(Planted::Count).named("src"), s.add(Planted::Shown).named("f"));
        let edge = f.read(In::r#in, src.out(Out::out));
        s.output(src.out(Out::out)).named("src");
        s.output(f.out(Out::out)).named("f");
        edge
    }),
    ("a producer", false, |s| {
        let (src, f) = (s.add(Planted::Count).named("src"), s.add(Planted::Shown).named("f"));
        s.output(f.out(Out::out)).named("f");
        f.read(In::r#in, src.out(Out::out))
    }),
    ("open functions of the frame", true, |s| {
        let src = s.add(Planted::Opens).named("src");
        let (f, h) = (s.add(Planted::Asks).named("f"), s.add(Planted::Asks).named("h"));
        h.read(In::r#in, src.out(Out::out));
        s.output(f.out(Out::out)).named("f");
        s.output(h.out(Out::out)).named("h");
        f.read(In::r#in, src.out(Out::out))
    }),
    ("open functions of a producer", false, |s| {
        let (src, f) = (s.add(Planted::Opens).named("src"), s.add(Planted::Asks).named("f"));
        s.output(f.out(Out::out)).named("f");
        f.read(In::r#in, src.out(Out::out))
    }),
];

/// Builds a source and its reader, giving the edge between them.
type Source = for<'s> fn(&'s Structure) -> Edge<'s>;

/// `source` with its edge asynchronous on which `waiting` may wait, gated at `latency` ms.
fn gated_source(counts: &Counts, source: Source, waiting: f64, latency: u32) -> Program {
    let mut lib = mr_parts::library();
    lib.components_mut().extend([
        (Planted::Shown.name(), mr_core::component_maker(shown_node)),
        ("count", { let counts = counts.clone(); mr_core::component_maker(move || count_node(counts.clone())) }),
        ("opens", { let counts = counts.clone(); mr_core::component_maker(move || opens_node(counts.clone())) }),
        (Planted::Asks.name(), mr_core::component_maker(asks_node)),
    ]);
    let mut g = built(|s| {
        let gate = Gate::default().knob("latency", f64::from(latency));
        source(s).asynchronous().knob("waiting", waiting).gate(gate);
    });
    // The frame's outputs arrive together: one part, the frame (outputs `o.NAME`).
    mr_testing::together(&mut g, &mut lib);
    counts.store(0, Ordering::SeqCst);
    Program::compile_with(&g, &lib, options()).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The numbers the reader `f` gave in a frame of `p`.
fn at_f(p: &mut Program) -> Vec<u32> {
    let out = p.next_stored().unwrap_or_else(|f| panic!("{f}"));
    out.into_iter().find(|o| o.0 == "o.f").expect("an output f").1.to_vec()
}

/// Whatever the edge leaves from, its source's part never waits for the gate, decided by the
/// order of events: the frame runs three times while the first value crosses (none arrived);
/// a producer runs again before its first value arrived (frames run meanwhile, none showing
/// it). The latency only holds the value: no deadline is raced (30 s bound a hang).
#[test]
fn the_source_of_a_gated_asynchronous_edge_never_waits_for_the_gate() {
    let counts = Counts::default();
    for (kind, framed, source) in SOURCES {
        let mut p = gated_source(&counts, source, 1.0, 2000);
        for _ in 0..3 {
            assert!(at_f(&mut p).is_empty(), "{kind}: a value arrived before the source ran on");
        }
        let start = Instant::now();
        while !framed && counts.load(Ordering::SeqCst) < 2 {
            assert!(start.elapsed() < Duration::from_secs(30), "{kind}: the producer never ran again");
            assert!(at_f(&mut p).is_empty(), "{kind}: the producer waited for the gate");
        }
    }
}

/// Whatever the edge leaves from, each value arrives once, in order, as many waiting as the
/// edge's knob lets: what the source gave and neither arrived nor was replaced is at most what
/// waits at each side of the gate (`waiting` each), crosses it and is held by each part; with
/// nothing replaced (a producer waits for room; the frame with `inf`), every value arrives.
#[test]
fn every_value_through_a_gated_asynchronous_edge_arrives_once_in_order() {
    let counts = Counts::default();
    for (kind, framed, source) in SOURCES {
        for waiting in [1.0, 2.0, f64::INFINITY] {
            if !framed && waiting == f64::INFINITY {
                // A producer would run without end.
                continue;
            }
            let mut p = gated_source(&counts, source, waiting, 3);
            let (mut got, start) = (vec![], Instant::now());
            while got.len() < 12 {
                assert!(start.elapsed() < Duration::from_secs(30), "{kind}, waiting={waiting}: arrived {got:?}");
                got.extend(at_f(&mut p));
                got.dedup();
                let replaced = p.replaced().iter().map(|r| r.1).sum::<u64>();
                let given = counts.load(Ordering::SeqCst);
                assert!(got.windows(2).all(|w| w[0] < w[1]), "{kind}, waiting={waiting}: {got:?}");
                if !framed || waiting == f64::INFINITY {
                    assert_eq!(replaced, 0, "{kind}, waiting={waiting}");
                    assert!(got.iter().copied().eq(1..=got.len() as u32), "{kind}, waiting={waiting}: {got:?}");
                }
                if waiting != f64::INFINITY {
                    let most = 2 * waiting as u64 + 3;
                    let away = given - got.len() as u64 - replaced;
                    assert!(away <= most, "{kind}, waiting={waiting}: {given} given, {got:?} arrived, {replaced} replaced");
                }
            }
        }
    }
}

/// Arrivals and replaced values are reported by the edge as drawn, whatever the system stood on
/// it: under its source node alone, the arrivals being the values its reader took (an input
/// node's and the other kinds of source).
#[test]
fn arrivals_through_gates_are_reported_by_the_edge_drawn() {
    let counts = Counts::default();
    let mut p = set_through_a_gate(2.0);
    (1..=10).for_each(|v| set(&mut p, v));
    let mut got = vec![];
    arrive(&mut p, &mut got, |got| got.len() >= 2);
    for _ in 0..5 {
        got.extend(p.next_stored().unwrap_or_else(|f| panic!("{f}")).remove(0).1.iter());
        got.dedup();
    }
    assert_eq!(got, [9, 10]);
    let k = |n: u64| vec![("k".to_string(), n)];
    assert_eq!((p.arrived(), p.replaced()), (k(2), k(8)));
    for (kind, _, source) in SOURCES {
        let mut p = gated_source(&counts, source, 2.0, 3);
        let (mut got, start) = (vec![], Instant::now());
        while got.len() < 5 {
            assert!(start.elapsed() < Duration::from_secs(30), "{kind}: arrived {got:?}");
            got.extend(at_f(&mut p));
            got.dedup();
        }
        assert_eq!(p.arrived(), [("src".to_string(), got.len() as u64)], "{kind}");
        assert!(p.replaced().iter().all(|(n, _)| n == "src"), "{kind}: {:?}", p.replaced());
    }
}

/// An observation of an edge a producer runs is an output of the frame, no asynchronous edge:
/// its values reach the frame's caller, and the arrivals are only those of the edges as drawn,
/// under their source nodes (`src`'s edge to `m` observed in the producer, in its frame and
/// asynchronous, read by another producer; `m`'s edge to the frame's `f`).
#[test]
fn an_observation_in_a_producer_is_no_arrival() {
    let counts = Counts::default();
    let mut lib = mr_parts::library();
    lib.components_mut().extend([(Planted::Shown.name(), mr_core::component_maker(shown_node)), ("count", { let counts = counts.clone(); mr_core::component_maker(move || count_node(counts.clone())) })]);
    for (timing, asynchronous, sources) in
        [("", false, ["m"].as_slice()), (" async", true, ["m", "src"].as_slice())]
    {
        let g = built(|s| {
            let src = s.add(Planted::Count).named("src");
            let (m, f) = (s.add(Planted::Shown).named("m"), s.add(Planted::Shown).named("f"));
            let edge = m.read(In::r#in, src.out(Out::out)).observe("seen");
            if asynchronous {
                edge.asynchronous();
            }
            f.read(In::r#in, m.out(Out::out)).asynchronous();
            s.output(f.out(Out::out)).named("f");
        });
        counts.store(0, Ordering::SeqCst);
        let mut p = Program::compile_with(&g, &lib, options()).unwrap_or_else(|e| panic!("{e:?}"));
        let (mut seen, mut got, start) = (0, 0, Instant::now());
        while seen < 3 || got < 3 {
            assert!(start.elapsed() < Duration::from_secs(30), "{timing}: seen {seen}, arrived {got}");
            let out = p.next_stored().unwrap_or_else(|f| panic!("{f}"));
            let of = |name: &str| out.iter().find(|o| o.0 == name).unwrap_or_else(|| panic!("an output {name}")).1.len();
            seen += of("seen").min(1);
            got += of("f").min(1);
        }
        let named: Vec<String> = p.arrived().into_iter().map(|a| a.0).collect();
        assert_eq!(named, sources, "{timing}");
        assert!(p.replaced().iter().all(|(n, _)| sources.contains(&n.as_str())), "{timing}: {:?}", p.replaced());
    }
}

/// Dropping a program while a value crosses a gate ends at once, whatever its latency: the
/// relay's waits wake and end, the crossing under way is owed to no one, and the producer
/// running it ends. Decided by events: the value entered the relay (`Traffic::taken`), then
/// the drop returns, while the latency (49 days) would hold it past any run (30 s bound the
/// drop failing, not a hang).
#[test]
fn a_drop_never_waits_for_what_a_gate_holds() {
    let counts = Counts::default();
    for (kind, _, source) in SOURCES {
        let mut p = gated_source(&counts, source, 1.0, u32::MAX);
        let (traffic, start) = (p.traffic(), Instant::now());
        while traffic.taken() == 0 {
            assert!(start.elapsed() < Duration::from_secs(30), "{kind}: no value entered the gate");
            assert!(at_f(&mut p).is_empty(), "{kind}: a value crossed");
        }
        let (done, dropped) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            drop(p);
            let _ = done.send(());
        });
        assert!(dropped.recv_timeout(Duration::from_secs(30)).is_ok(), "{kind}: the drop waited for the gate");
    }
}
