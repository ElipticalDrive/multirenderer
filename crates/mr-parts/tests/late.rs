//! Edges from the previous run (`late`). Any one edge of a pipeline, marked late, makes the
//! pipeline show each run what it showed the run before where the edge's source depends on the
//! world input (fed changed cells every run, nothing else changing), and the same run where it
//! does not or the parts it hands its reader do not change (an input node's edge, whose value
//! is the same every run; the world's materials): on the CPU, the GPU and
//! across them, fused or not, CPU and GPU forms of a pipeline alike. An edge carrying open
//! functions carries them over its node instance's state as the run before ended (a volume, a walk:
//! the world's edits seen a run late). The first run takes the empty value of the type (no
//! items, a grid of empty elements; open functions: every ray misses, a camera sees nothing, so one
//! colour; a type stating no empty value, as a number held for all who ask it, is refused late), a
//! grid also the first after its grid changes size (the image's size set anew; shown on
//! the CPU and the GPU, fused and not); a value with no grid extent of its own (a set of items, open
//! functions, an input value) is carried across a change of size. A cycle is invalid unless a
//! timing breaks it: the iterated edge of a pipeline replaced by a plain edge is refused, by a late
//! one runs. Pipelines are configured only by knobs on node instance ids; no node is named. In a
//! shipped pipeline, whose receivers want all of the world, nothing is there for what receivers may
//! say back over edges of the system's own.
use mr_testing::{compiled, run_stored, unopened};

use mr_parts::image::Image;
use mr_core::pipeline::{Part as _, Timing};
use mr_core::{EdgeHow, BuiltPipeline, InputRole, Options, CompiledPipeline, UnitSpec, Why};
use mr_testing::built;

mr_core::roles! { in { b, f, x, last, r#in, size } out { out, v, f, size } }

mr_core::parts! {
    Planted {
        Sized = "sized", Ramp = "ramp", Link = "link", Take = "take", Base = "base", Tens = "tens",
        TensUndeclared = "tens_undeclared",
    }
}

const SCREEN: [u32; 2] = [80, 50];
const RUNS: usize = 4;
const NAMES: [&str; 5] = [
    "plain",
    "plain walk.place=gpu prim.place=gpu shade.place=gpu",
    "plain cam.place=gpu store.place=gpu walk.place=gpu prim.place=gpu shade.place=gpu",
    "faces.rs",
    "faces raster.place=gpu shade.place=gpu",
];

fn options(fuse: bool) -> Options {
    Options {
        fuse,
        ..Options::default()
    }
}

/// `g` compiled; `None` where its devices cannot be opened here.
fn compile(g: &BuiltPipeline, fuse: bool) -> Option<Result<mr_testing::Running, Vec<mr_core::Invalid>>> {
    compile_of(&mr_parts::library(), g, fuse)
}

/// [`compile`] with the parts of `lib`.
fn compile_of(lib: &mr_core::Library, g: &BuiltPipeline, fuse: bool) -> Option<Result<mr_testing::Running, Vec<mr_core::Invalid>>> {
    compiled(g, lib, options(fuse)).map(|made| made.map(|p| mr_testing::Running::by_parts(p, 24.0)))
}

fn runs(p: &mut mr_testing::Running, screen: [u32; 2], n: usize) -> Vec<Image> {
    (0..n).map(|_| mr_testing::settled_run(p, screen).unwrap().remove(0).1).collect()
}

/// The name a late edge is observed by.
const SEEN: &str = "late";

/// An observed value written over a grid: its name, words and grid.
type Grid = (String, Vec<u32>, [u32; 2]);

/// One run of `p` at `screen`: the image, and the late edge observed where it holds a grid
/// (each member, of a type of members).
fn in_run(p: &mut mr_testing::Running, screen: [u32; 2]) -> (Image, Vec<Grid>) {
    let all = mr_testing::settled_at(p, screen).unwrap();
    let ours = |n: &str| n == SEEN || n.starts_with(&format!("{SEEN}."));
    let grids = all.iter().filter(|o| ours(&o.name)).filter_map(|o| Some((o.name.clone(), o.words.to_vec(), o.extent?))).collect();
    let shown: Vec<_> = all.into_iter().filter(|o| !ours(&o.name)).collect();
    (mr_parts::images(&shown, Some(screen)).remove(0).1, grids)
}

/// Whether node instance `to` depends on node instance `from` in `g` (through edges, any timing).
fn depends(g: &BuiltPipeline, from: &str, to: &str) -> bool {
    let (mut seen, mut todo) = (vec![from.to_string()], vec![from.to_string()]);
    while let Some(n) = todo.pop() {
        for e in g.edges.iter().filter(|e| e.from.instance == n) {
            if !seen.contains(&e.to.instance) {
                seen.push(e.to.instance.clone());
                todo.push(e.to.instance.clone());
            }
        }
    }
    seen.iter().any(|n| n == to)
}

/// Whether the value edge `k` of `g` hands its reader changes from run to run: the edge
/// observed, the parts its reader's port reads (all where it names none; an edge of a type of
/// members observed as each member, `seen.PART`). `None` where it is observed as no output (open
/// functions, observed as a handle).
fn changes(g: &BuiltPipeline, k: usize) -> Option<bool> {
    let mut seen = g.clone();
    seen.edges[k].observe = Some("seen".into());
    let mut p = compile(&seen, false)?.unwrap_or_else(|e| panic!("{e:?}"));
    let spec = g.instances.iter().find(|n| n.id == g.edges[k].to.instance)?;
    let port = mr_parts::library().node(&spec.node)?.inputs.into_iter().find(|i| i.name == g.edges[k].to.port)?;
    let near = |a: &str, b: &str| a == b || a.starts_with(&format!("{b}.")) || b.starts_with(&format!("{a}."));
    let read = |name: &str| match name.strip_prefix("seen.") {
        Some(part) => port.reads.is_empty() || port.reads.iter().any(|r| near(part, r.0)),
        None => name == "seen",
    };
    let values: Vec<Vec<mr_core::compile::Output>> = (0..RUNS)
        .map(|_| {
            mr_parts::set_size(&mut p, SCREEN).unwrap();
            p.run_once().unwrap_or_else(|f| panic!("{f}")).into_iter().filter(|o| read(&o.name)).collect()
        })
        .collect();
    (!values[0].is_empty()).then(|| values.windows(2).any(|w| w[0] != w[1]))
}

#[test]
fn a_late_edge_carries_the_previous_run() {
    // Per (pipeline family, edge, fuse), the runs of its first pipeline: the others equal them.
    let mut families: std::collections::HashMap<(String, String, bool), Vec<Image>> = Default::default();
    for name in NAMES {
        let g = mr_testing::by_parts(&mr_testing::pipeline(name));
        let family = name.trim_end_matches(".rs").split('-').next().unwrap().to_string();
        for fuse in [true, false] {
            let Some(plain) = compile(&g, fuse) else {
                eprintln!("SKIPPED: {name}");
                break;
            };
            let mut plain = plain.unwrap();
            // The edges carrying open functions: called or compiled into their callers.
            let opens: Vec<usize> = (0..g.edges.len())
                .filter(|&k| plain.edge_shown(k).is_some_and(|e| matches!(e.how, EdgeHow::Called(_) | EdgeHow::CompiledIn)))
                .collect();
            let plain = runs(&mut plain, SCREEN, RUNS);
            let (mut carried, mut opened, mut grids) = (0, 0, 0);
            for k in (0..g.edges.len()).filter(|&k| mr_testing::may_be_late(&mr_parts::library(), &g, k)) {
                let mut late = g.clone();
                late.edges[k].timing = Timing::Late;
                late.edges[k].observe = Some(SEEN.into());
                let edge = format!("{} -> {}", g.edges[k].from, g.edges[k].to);
                let mut p = match compile(&late, fuse).unwrap() {
                    Ok(p) => p,
                    Err(e) => panic!("{name}, {edge} late: {e:?}"),
                };
                let shown = p.edge_shown(k).unwrap();
                assert_eq!(shown.how, EdgeHow::Late, "{name}, {edge}");
                carried += 1;
                let (got, seen): (Vec<Image>, Vec<Vec<Grid>>) = (0..RUNS).map(|_| in_run(&mut p, SCREEN)).unzip();
                // A value not depending on the world is the same every run, as is one whose
                // parts read do not change (the world's materials): carried a run late it
                // changes nothing after the first.
                let depending = depends(&g, mr_testing::CELLS, &g.edges[k].from.instance);
                let same = !depending || changes(&g, k) == Some(false);
                if opens.contains(&k) {
                    opened += 1;
                    let one = got[0].rgb.iter().all(|&c| c == got[0].rgb[0]);
                    assert!(one, "{name} (fuse {fuse}), {edge} late: the first run is not one colour (the empty value)");
                }
                match families.get(&(family.clone(), edge.clone(), fuse)) {
                    Some(first) => {
                        for i in 0..RUNS {
                            let (a, b) = (&got[i], &first[i]);
                            let equal = if a.rgb.is_empty() && b.rgb.is_empty() { 1.0 } else { a.matching(b) };
                            assert!(equal == 1.0, "{name} (fuse {fuse}), {edge} late, run {i}: {:.4} % as its family's first pipeline", 100.0 * equal);
                        }
                    }
                    None => {
                        families.insert((family.clone(), edge.clone(), fuse), got.clone());
                    }
                }
                for i in 1..RUNS {
                    let equal = got[i].matching(&plain[if same { i } else { i - 1 }]);
                    assert!(equal == 1.0, "{name} (fuse {fuse}), {edge} late, run {i}: {:.4} % as the run before", 100.0 * equal);
                }
                // The image's size changed: a late grid starts over empty, at the new size: as
                // the edge gave it in its first run, of the new size's elements. Also to the
                // same number of elements, other rows.
                for size in [[SCREEN[1], SCREEN[0]], [40, 30], SCREEN] {
                    let (_, now) = in_run(&mut p, size);
                    for (seen, first, at) in &seen[0] {
                        let one = &first[..first.len() / (at[0] * at[1]) as usize];
                        assert!(first.chunks(one.len()).all(|e| e == one), "{name} (fuse {fuse}), {edge} late: {seen} in the first run is not one element over");
                        let got = now.iter().find(|g| g.0 == *seen).unwrap_or_else(|| panic!("{name}: {seen} gone"));
                        assert_eq!(got.2, size, "{name} (fuse {fuse}), {edge} late: {seen}'s grid at {size:?}");
                        let want = one.repeat((size[0] * size[1]) as usize);
                        assert!(got.1 == want, "{name} (fuse {fuse}), {edge} late: {seen} at {size:?} is not empty in its first run there");
                    }
                    grids += seen[0].len();
                }
            }
            assert!(carried > 0, "{name}: no edge could be late");
            assert!(opens.len() < 2 || opened > 0, "{name}: no edge carrying open functions could be late");
            assert!(grids > 0, "{name}: no late edge carried a grid");
            println!("{name} (fuse {fuse}): {carried} of {} edges late ({opened} of them open), in each run what the run before held; {grids} grids empty after a change of size", g.edges.len());
        }
    }
}

#[test]
fn late_edges_from_one_output_each_carry_its_value() {
    let _keep = mr_core::Keep::new();
    for name in NAMES {
        let g = mr_testing::by_parts(&mr_testing::pipeline(name));
        let Some(plain) = compile(&g, true) else {
            eprintln!("SKIPPED: {name}");
            continue;
        };
        let plain = runs(&mut plain.unwrap(), SCREEN, RUNS);
        // Every output read by several edges: all of them late at once.
        let mut shared = 0;
        let mut sources: Vec<String> = g.edges.iter().map(|e| e.from.to_string()).collect();
        sources.dedup();
        sources.sort();
        sources.dedup();
        for from in sources {
            let all: Vec<usize> = (0..g.edges.len()).filter(|&k| g.edges[k].from.to_string() == from).collect();
            if all.len() < 2 || !mr_testing::may_be_late(&mr_parts::library(), &g, all[0]) {
                continue;
            }
            let e = &g.edges[all[0]];
            let mut late = g.clone();
            for &k in &all {
                late.edges[k].timing = Timing::Late;
            }
            let mut p = compile(&late, true).unwrap().unwrap_or_else(|e| panic!("{name}, {from} late: {e:?}"));
            let got = runs(&mut p, SCREEN, RUNS);
            let same = !depends(&g, mr_testing::CELLS, &e.from.instance);
            for i in 1..RUNS {
                let equal = got[i].matching(&plain[if same { i } else { i - 1 }]);
                assert!(equal == 1.0, "{name}, every edge from {from} late, run {i}: {:.4} %", 100.0 * equal);
            }
            shared += 1;
        }
        assert!(shared > 0, "{name}: no output read by several edges");
        println!("{name}: {shared} outputs read by several late edges, each edge its value");
    }
}

/// A value carried late into a writer compiled into its reader (the plain pipeline with a planted
/// effect, halving each colour, shown and a second behind it, reading it fused): run by run, as the
/// size changes (to no pixels and back), what the pipeline shows unfused, on the CPU and on the
/// GPU (skipped where `gpu` cannot be opened); the first run and each first one of another size
/// show the empty value.
#[test]
fn a_late_value_read_by_a_writer_compiled_into_its_reader() {
    let lib = mr_testing::planted::bare::library();
    let one = mr_testing::behind_the_output(&lib, &mr_testing::by_parts(&mr_testing::pipeline("plain")), mr_testing::planted::bare::HALVED);
    let (post_id, node) = (mr_testing::shown(&one).id.as_str(), mr_testing::shown(&one).node.as_str());
    let out = one.outputs[0].1.to_string();
    // The edges into the shown node, again into the second; the one from a node, from the first.
    let mut colour_in = String::new();
    let mut g = one.clone();
    g.topology.units.push(UnitSpec::on("gpu", &["gpu"]));
    g.instances.push(mr_testing::instance_of("again", node));
    for e in one.edges.iter().filter(|e| e.to.instance == post_id) {
        let from = if one.instances.iter().any(|n| n.id == e.from.instance) {
            colour_in = e.to.to_string();
            out.clone()
        } else {
            e.from.to_string()
        };
        g.edges.push(mr_testing::link(&from, &format!("again.{}", e.to.port)));
    }
    let port = out.rsplit('.').next().unwrap();
    g.outputs = vec![("image".into(), mr_testing::end(&format!("again.{port}")))];
    g.edges.iter_mut().find(|e| e.to.to_string() == colour_in).unwrap().timing = Timing::Late;
    let made = lib.listed(node).unwrap().1();
    for &api in &made.functions[0].apis {
        let native = lib.apis().iter().find(|(n, _)| *n == api).unwrap().1.facts.native;
        for n in g.instances.iter_mut().filter(|n| [post_id, "again"].contains(&n.id.as_str())) {
            n.api = Some(api.into());
            n.unit = (!native).then(|| "gpu".into());
        }
        let (Some(fused), Some(apart)) = (compile_of(&lib, &g, true), compile_of(&lib, &g, false)) else {
            eprintln!("SKIPPED: {api}");
            continue;
        };
        let (mut fused, mut apart) = (fused.unwrap(), apart.unwrap());
        let mut none = None;
        let into = fused.edges().iter().find(|e| e.edge.contains(&format!("-> again.{}", colour_in.rsplit('.').next().unwrap()))).unwrap().how.clone();
        assert_eq!(into, EdgeHow::Fused, "{api}");
        for (k, size) in [[80, 50], [80, 50], [50, 80], [40, 0], [40, 30], [40, 30]].into_iter().enumerate() {
            let (a, b) = (runs(&mut fused, size, 1).remove(0), runs(&mut apart, size, 1).remove(0));
            assert_eq!(a.rgb, b.rgb, "{api}, run {k}: fused and apart");
            // Whether it shows the grid of empty elements: one colour, the first run's.
            let one = *none.get_or_insert_with(|| a.rgb[0]);
            let empty = a.rgb.iter().all(|&c| c == one);
            assert_eq!(empty, k != 1 && k != 5, "{api}, run {k}: the empty value where the size is new, else the run before's");
        }
        println!("{api}: fused as apart");
    }
}

#[test]
fn a_cycle_needs_a_timing() {
    for name in ["discover", "discover store.place=gpu walk.place=gpu disc.place=gpu shade.place=gpu"] {
        let g = mr_testing::by_parts(&mr_testing::pipeline(name));
        let k = g.edges.iter().position(|e| e.timing == Timing::Iterated).expect("an iterated edge");
        // The cycle closed by a plain edge, the input's other edge removed.
        let mut plain = g.clone();
        plain.edges[k].timing = Timing::default();
        let to = plain.edges[k].to.clone();
        plain.edges.retain(|e| e.to != to || e.from == g.edges[k].from);
        let Some(refused) = compile(&plain, true) else {
            eprintln!("SKIPPED: {name}");
            continue;
        };
        let refused = refused.err().expect("a cycle with no timing compiled");
        println!("{name}, plain: {refused:?}");
        assert!(refused.iter().any(|e| e.why == Why::Cycle), "{refused:?}");
        let mut late = plain.clone();
        let k = late.edges.iter().position(|e| e.to == to).unwrap();
        late.edges[k].timing = Timing::Late;
        // Its refusal is judged above; what runs needs its devices.
        let Some(made) = compile(&late, true) else {
            eprintln!("SKIPPED: {name}, late: its run left out, 1 of its 2 cases");
            continue;
        };
        let mut p = made.unwrap_or_else(|e| panic!("{name}, late: {e:?}"));
        runs(&mut p, SCREEN, RUNS);
        println!("{name}, late: runs");
    }
}

type Opened = std::sync::Arc<dyn Fn(u32) -> u32 + Send + Sync>;

/// Gives open functions adding 1 to what the open functions it takes (if it does) give.
struct Link(bool);

impl mr_core::DynInstance for Link {
    fn call(&mut self, _: usize, io: &mut mr_core::Io) {
        let called: Option<Opened> = self.0.then(|| io.read::<Opened>(In::b).clone());
        io.write::<Opened>(Out::f, std::sync::Arc::new(move |x: u32| x + 1 + called.as_ref().map_or(0, |c| c(0))));
    }
}

/// Hands on what the open functions it takes give for 0.
struct Ask;

impl mr_core::DynInstance for Ask {
    fn call(&mut self, _: usize, io: &mut mr_core::Io) {
        let f = io.read::<Opened>(In::f).clone();
        io.write(Out::out, vec![f(0)]);
    }
}

/// Planted `link` (takes open functions late, gives open functions calling them), `base`
/// (gives open functions, taking none) and `take` (reads open functions late, gives their value
/// for 0), native only.
fn linked() -> mr_core::Library {
    use mr_core::{Access, Node, Domain, FnDecl, Port, Read, Write, Out};
    fn part(inputs: Vec<Port>, outputs: Vec<Port>, domain: Domain, out: Out, calls: bool, new: fn(&mr_core::Knobs) -> Box<dyn mr_core::DynInstance>) -> Node {
        let native = mr_parts::library().native_apis();
        Node {
            inputs,
            outputs,
            functions: vec![FnDecl {
                reads: if calls { vec![Read::Input { input: 0, how: Access::Calls }] } else { vec![] },
                writes: vec![Write::Output { port: 0, how: out }],
                apis: native,
                pure: false,
                ..FnDecl::new("f", domain)
            }],
            doc: "A planted node instance.",
            ..Node::new(mr_core::instance_maker(new))
        }
    }
    fn open(name: &'static str) -> Port {
        Port::of::<Opened>(name).empty(mr_core::Empty { native: || Box::new(std::sync::Arc::new(|_: u32| 0u32) as Opened), code: &[], offers: &[] })
    }
    let mut lib = mr_parts::library();
    lib.nodes_mut().extend([
        (Planted::Link.name(), mr_core::node_maker(|| part(vec![open("b")], vec![open("f")], Domain::Open, Out::Callable, true, |_| Box::new(Link(true))))),
        (Planted::Base.name(), mr_core::node_maker(|| part(vec![], vec![open("f")], Domain::Open, Out::Callable, false, |_| Box::new(Link(false))))),
        (Planted::Take.name(), mr_core::node_maker(|| part(vec![open("f")], vec![numbers("out")], Domain::Once, Out::One, true, |_| Box::new(Ask)))),
    ]);
    lib
}

/// Planted: `sized` (an image's size, its knobs `w` and `h`), `ramp` (over that image) and over it
/// too ten times `last` plus `x` ([`mr_testing::planted::tens`]), `last` stating that it starts as
/// `x` (`tens`) or nothing (`tens_undeclared`).
fn starting() -> mr_core::Library {
    use mr_core::{Access, Node, DynInstance, KnobDecl, Knobs};
    use mr_testing::planted::{self, tens};
    const RAMP: &str = "
fn $self.ramp(px: vec2<u32>, extent: vec2<u32>) -> u32 {
    return ((px.y * extent.x + px.x) * 7u + 3u) % 61u;
}
";
    let mut lib = mr_parts::library();
    let apis = planted::apis(&lib);
    let part = move |inputs: &[&'static str], run, code: [&'static str; 2], new: fn(&Knobs) -> Box<dyn DynInstance>| Node {
        inputs: inputs.iter().map(|n| planted::list(n, apis)).collect(),
        outputs: vec![planted::list("v", apis)],
        functions: vec![run],
        code: vec![(apis.0, code[0]), (apis.1, code[1])],
        doc: "A planted node instance.",
        ..Node::new(mr_core::instance_maker(new))
    };
    let tens = move |starts: Option<&'static str>| {
        let run = planted::over_rows("tens", vec![In::x.read(Access::AtOwn), In::last.read(Access::AtOwn)], Out::v, apis);
        let mut c = part(&["size", "x", "last"], run, [tens::CODE, tens::TEXT], |_| Box::new(tens::Tens));
        c.inputs[2].starts_as = starts;
        c
    };
    let sized = move || Node {
        knobs: ["w", "h"].map(|name| KnobDecl { name, doc: "planted", default: Some(4.0), ..KnobDecl::NONE }).to_vec(),
        new: mr_core::instance_maker(|k| Box::new(planted::Given(["w", "h"].map(|n| k.get(n) as u32).to_vec()))),
        ..planted::size(&[], apis)
    };
    lib.nodes_mut().extend([
        (Planted::Sized.name(), mr_core::node_maker(sized)),
        (Planted::Ramp.name(), mr_core::node_maker(move || part(&["size"], planted::over_rows("ramp", vec![], Out::v, apis), [planted::RAMP, RAMP], |_| Box::new(planted::Ramp)))),
        (Planted::Tens.name(), mr_core::node_maker(move || tens(Some("x")))),
        (Planted::TensUndeclared.name(), mr_core::node_maker(move || tens(None))),
    ]);
    lib
}

/// An input stating what it starts as ([`mr_core::Port::starts_as`]) holds over a late edge, where
/// no value came before (the first run, the first of another size), that input's value of the same
/// run, not the empty one: on the CPU and the GPU, fused or not, what it starts as written just
/// before it (on the GPU in its run of calls in every other run). That value is stored, the edge
/// saying why; one stating none begins empty and has it fused.
#[test]
fn a_late_input_starts_as_the_value_it_states() {
    let lib = starting();
    for (node, declared) in [(Planted::Tens, true), (Planted::TensUndeclared, false)] {
        for (gpu, fuse) in [(false, true), (false, false), (true, true), (true, false)] {
            let g = built(|s| {
                let unit = gpu.then(|| s.unit(&["gpu"]));
                let z = s.add(Planted::Sized).named("z");
                let x = mr_testing::placed(s.add(Planted::Ramp).named("x"), unit);
                let t = mr_testing::placed(s.add(node).named("t"), unit);
                x.read(In::size, z.out(Out::size));
                t.read(In::size, z.out(Out::size));
                t.read(In::x, x.out(Out::v));
                t.read(In::last, t.out(Out::v)).late();
                s.output(t.out(Out::v)).named("t");
            });
            let said = format!("{node:?}, gpu {gpu}, fuse {fuse}");
            let Some(mut p) = mr_testing::made(&g, &lib, options(fuse)) else {
                eprintln!("SKIPPED: {said}");
                continue;
            };
            let how = p.edges().iter().find(|e| e.edge.contains("t.x")).unwrap().how.clone();
            match (&how, fuse) {
                (EdgeHow::Fused, true) => assert!(!declared, "{said}"),
                (EdgeHow::Stored(why), true) => assert!(declared && why.contains("`last`, bound late, starts as this value"), "{said}: {why}"),
                (how, _) => assert!(matches!(how, EdgeHow::Stored(_)), "{said}: {how:?}"),
            }
            for [w, h] in [[4, 4], [5, 3], [3, 5]] {
                p.set_knob("z", "w", f64::from(w)).unwrap();
                p.set_knob("z", "h", f64::from(h)).unwrap();
                for by in if declared { [11, 111, 1111] } else { [1, 11, 111] } {
                    let want: Vec<u32> = (0..w * h).map(|i| (i * 7 + 3) % 61 * by).collect();
                    assert_eq!(mr_testing::stored_words(&mut p)["t"], want, "{said}, {w} x {h}, {by} times x");
                }
            }
        }
    }
}

/// A grid read late by what does not read its size is fitted to this run's size, made before it,
/// wherever the nodes run: on a GPU it is made in a run of calls before the reader's. Declared in
/// either order, one of another size than the run before's is empty.
#[test]
fn a_late_grid_is_fitted_to_a_size_made_on_a_device_in_the_same_run() {
    let lib = starting();
    for (gpu, back) in [(false, false), (false, true), (true, false), (true, true)] {
        let g = built(|s| {
            let unit = gpu.then(|| s.unit(&["gpu"]));
            let instance = |node: Planted, id: &str| mr_testing::placed(s.add(node).named(id), unit);
            let sized = |id: &str, w: i32, h: i32| s.add(Planted::Sized).named(id).knob("w", w).knob("h", h);
            let (two, z, none) = (sized("two", 2, 1), sized("z", 4, 4), sized("none", 0, 0));
            let (four, ones) = (sized("four", 2, 2), sized("ones", 1, 1));
            // `size`, two words, is what `z` gives, made where the grid is.
            let mut made = if back { ["seen", "size"] } else { ["size", "seen"] }.map(|id| instance(Planted::TensUndeclared, id));
            if back {
                made.reverse();
            }
            let ([size, seen], grid) = (made, instance(Planted::Ramp, "grid"));
            size.read(In::size, two.out(Out::size));
            size.read(In::x, z.out(Out::size));
            size.read(In::last, none.out(Out::size));
            grid.read(In::size, size.out(Out::v));
            seen.read(In::size, four.out(Out::size));
            seen.read(In::x, ones.out(Out::size));
            seen.read(In::last, grid.out(Out::v)).late();
            s.output(seen.out(Out::v)).named("seen");
        });
        let said = format!("gpu {gpu}, back {back}");
        let Some(mut p) = mr_testing::made(&g, &lib, options(true)) else {
            eprintln!("SKIPPED: {said}");
            continue;
        };
        // Ten times what it reads late, plus 1, 1, 0, 0: the ramp's 3, 10, 17, 24, or nothing.
        let mut run = |w: u32| {
            p.set_knob("z", "w", f64::from(w)).unwrap();
            mr_testing::stored_words(&mut p)["seen"].clone()
        };
        let (none, ramp) = ([1, 1, 0, 0], [31, 101, 170, 240]);
        assert_eq!([4, 4, 3, 3, 5, 4, 4].map(&mut run), [none, ramp, none, ramp, none, none, ramp], "{said}");
    }
}

/// A port of numbers, each a word: native only.
fn numbers(name: &'static str) -> mr_core::Port {
    mr_core::Port::of::<Vec<u32>>(name).stored(mr_core::Stored {
        ..mr_core::Stored::new(
            1,
            |v| v.downcast_ref::<Vec<u32>>().expect("numbers").clone(),
            |w, _, _| Box::new(w.to_vec()),
        )
    })
}

/// Late edges whose open functions call each other in a cycle are a self-reference error, of
/// its own kind (not a type mismatch): each call around the cycle asks for a run further
/// back. A chain of late edges is no cycle, and runs.
#[test]
fn late_edges_calling_each_other_in_a_cycle_are_a_self_reference() {
    let run = |g: BuiltPipeline| -> Result<Vec<u32>, Vec<mr_core::Invalid>> {
        let mut p = CompiledPipeline::compile_with(&g, &linked(), options(false))?;
        Ok((0..3).map(|_| p.next_stored().unwrap().iter().find(|o| o.0 == "t").unwrap().1[0]).collect())
    };
    let cycle = built(|s| {
        let (g, h) = (s.add(Planted::Link).named("g"), s.add(Planted::Link).named("h"));
        let t = s.add(Planted::Take).named("t");
        s.output(t.out(Out::out)).named("t");
        h.read(In::b, g.out(Out::f)).late();
        g.read(In::b, h.out(Out::f)).late();
        t.read(In::f, h.out(Out::f)).late();
    });
    let e = run(cycle).expect_err("refused");
    assert!(!e.is_empty() && e.iter().all(|e| e.why == Why::SelfReference), "{e:?}");
    assert!(e.iter().all(|e| e.at.starts_with("g.b") || e.at.starts_with("h.b")), "{e:?}");
    let chain = built(|s| {
        let (b, h) = (s.add(Planted::Base).named("b"), s.add(Planted::Link).named("h"));
        let t = s.add(Planted::Take).named("t");
        s.output(t.out(Out::out)).named("t");
        h.read(In::b, b.out(Out::f)).late();
        t.read(In::f, h.out(Out::f)).late();
    });
    let got = run(chain).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(got.len(), 3, "{got:?}");
}

/// Emits the view's number, from 1, as one item.
struct Count(u32);

impl mr_core::DynInstance for Count {
    fn call(&mut self, _: usize, io: &mut mr_core::Io) {
        self.0 += 1;
        io.write(Out::out, vec![self.0]);
    }
    fn words(&self) -> Vec<Vec<u32>> {
        vec![vec![self.0]]
    }
}

/// Gives open functions answering the first item it reads (0 where none).
struct Answer;

impl mr_core::DynInstance for Answer {
    fn call(&mut self, _: usize, io: &mut mr_core::Io) {
        let first = io.read::<Vec<u32>>(In::r#in).first().copied().unwrap_or(0);
        io.write::<Opened>(Out::f, std::sync::Arc::new(move |_| first));
    }
}

/// Hands on the words of the value it reads, by the stored form of its input's type.
struct Words(fn(&mr_core::Value) -> Vec<u32>);

impl mr_core::DynInstance for Words {
    fn call(&mut self, _: usize, io: &mut mr_core::Io) {
        let words = (self.0)(io.read_value(In::r#in).expect("a value"));
        io.write(Out::out, words);
    }
}

/// [`linked`] with planted `count` (a set of one item, the view's number), `answer` (open
/// functions answering the item it reads), `item_words` (hands on the items it reads) and
/// `input_words` (hands on the words of a value of type `ty`), native only.
fn counted(ty: &str) -> mr_core::Library {
    use mr_core::{Access, Node, Domain, FnDecl, Port, Read, Write, Out};
    fn part(inputs: Vec<Port>, output: Port, domain: Domain, how: Access, writes: Vec<Write>, new: impl Fn(&mr_core::Knobs) -> Box<dyn mr_core::DynInstance> + Send + Sync + 'static) -> Node {
        let native = mr_parts::library().native_apis();
        let reads = if inputs.is_empty() { vec![Read::State] } else { vec![Read::Input { input: 0, how }] };
        Node {
            inputs,
            outputs: vec![output],
            functions: vec![FnDecl { reads, writes, apis: native, pure: false, ..FnDecl::new("f", domain) }],
            doc: "A planted node instance.",
            ..Node::new(mr_core::instance_maker(new))
        }
    }
    fn input(ty: &str) -> Port {
        Port { name: "in", ..mr_core::input::stored_type(&mr_parts::library(), ty).unwrap() }
    }
    fn open() -> Port {
        Port::of::<Opened>("f").empty(mr_core::Empty { native: || Box::new(std::sync::Arc::new(|_: u32| 0u32) as Opened), code: &[], offers: &[] })
    }
    fn one() -> Vec<Write> {
        vec![Write::Output { port: 0, how: Out::One }]
    }
    let ty = ty.to_string();
    let mut lib = linked();
    lib.nodes_mut().extend([
        ("count", mr_core::node_maker(|| part(vec![], numbers("out"), Domain::Once, Access::AtAny, vec![Write::State, Write::Output { port: 0, how: Out::Emit }], |_| Box::new(Count(0))))),
        ("answer", mr_core::node_maker(|| part(vec![numbers("in")], open(), Domain::Open, Access::AtAny, vec![Write::Output { port: 0, how: Out::Callable }], |_| Box::new(Answer)))),
        ("item_words", mr_core::node_maker(|| part(vec![numbers("in")], numbers("out"), Domain::Once, Access::AtAny, one(), |_| Box::new(Words(|v| v.downcast_ref::<Vec<u32>>().expect("numbers").clone()))))),
        ("input_words", mr_core::node_maker(move || {
            let upload = input(&ty).stored.expect("a stored form").upload;
            part(vec![input(&ty)], numbers("out"), Domain::Once, Access::AtAny, one(), move |_| Box::new(Words(upload))).passive()
        })),
    ]);
    lib
}

/// A run's outputs: name, words.
type Run = Vec<(String, Vec<u32>)>;

/// Values with no grid extent of their own are carried across a change of the image's size: a
/// late set of items, late open functions and a late input value hold in each run what they
/// held at the end of the run before (the first run: the empty value), also in the first
/// run of another size, in which the pipeline's grids change extent. Planted nodes, natively, on
/// the spine pipelines (their image's grids changing size), compared with the same pipeline with
/// no edge late; the input is the one whose value holds the image's size.
#[test]
fn values_with_no_grid_extent_are_carried_across_a_change_of_size() {
    let _keep = mr_core::Keep::new();
    for name in ["plain", "plain walk.place=gpu prim.place=gpu shade.place=gpu"] {
        let g = mr_testing::by_parts(&mr_testing::pipeline(name));
        let sized = mr_parts::inputs_of(&g);
        let size = g.inputs.iter().find(|i| mr_parts::dimensioned(&sized).iter().any(|(n, _)| *n == i.name)).expect("an input holding the size");
        let lib = counted(&size.ty);
        let mut late = mr_testing::by_parts(&mr_testing::pipeline(name));
        for (id, node) in [("c", "count"), ("a", "answer"), ("t", "take"), ("i", "item_words"), ("v", "input_words")] {
            late.instances.push(mr_testing::instance_of(id, node));
        }
        for (from, to, is_late) in [("c.out", "a.in", false), ("c.out", "i.in", true), ("a.f", "t.f", true), (size.name.as_str(), "v.in", true)] {
            let mut edge = mr_testing::link(from, to);
            if is_late {
                edge.timing = Timing::Late;
            }
            late.edges.push(edge);
        }
        for (name, at) in [("items", "i.out"), ("open", "t.out"), ("input", "v.out")] {
            mr_testing::show(&mut late, name, at);
        }
        let mut plain = late.clone();
        plain.edges.iter_mut().filter(|e| e.timing == Timing::Late).for_each(|e| e.timing = Timing::default());
        // The image and the planted outputs arrive together: one part, the run.
        let run = |g: &BuiltPipeline| -> Option<Vec<Run>> {
            let (mut g, mut lib) = (g.clone(), lib.clone());
            mr_testing::together(&mut g, &mut lib);
            let g = &g;
            let mut p = match CompiledPipeline::compile_with(g, &lib, options(true)).map(|p| mr_testing::Running::by_parts(p, 24.0)) {
                Err(e) if unopened(&e) => return None,
                made => made.unwrap_or_else(|e| panic!("{name}: {e:?}")),
            };
            let sizes = [[80, 50], [80, 50], [40, 30], [40, 30], [80, 50]];
            Some(sizes.into_iter().map(|s| mr_testing::words(run_stored(&mut p, s).unwrap())).collect())
        };
        let (Some(late), Some(plain)) = (run(&late), run(&plain)) else {
            eprintln!("SKIPPED: {name}");
            continue;
        };
        let of = |f: &Run, n: &str| f.iter().find(|o| o.0 == format!("o.{n}")).unwrap().1.clone();
        // The image's grids change extent in runs 2 and 4.
        let pixels: Vec<usize> = plain.iter().map(|f| of(f, "image").len()).collect();
        assert!(pixels[1] != pixels[2] && pixels[3] != pixels[4], "{name}: {pixels:?}");
        assert!(of(&plain[1], "input") != of(&plain[2], "input"), "{name}: the input does not change with the size");
        assert_eq!((of(&late[0], "items"), of(&late[0], "open")), (vec![], vec![0]), "{name}: the first run");
        for k in 1..late.len() {
            for out in ["items", "open", "input"] {
                assert_eq!(of(&late[k], out), of(&plain[k - 1], out), "{name}, run {k}, {out}: not the run before's");
            }
        }
        println!("{name}: a late set of items, open functions and input carried across each change of size");
    }
}

/// Every shipped pipeline, whose receivers want all of the world, is compiled with nothing added
/// for what might be said back: the pipeline and the parts are those without that stage of the
/// compiler.
#[test]
fn a_world_wholly_wanted_compiles_as_before() {
    use mr_core::members::{Through, through};
    let compiled = |g: &BuiltPipeline, lib: &mr_core::Library, stage| {
        let made = through(g, lib, stage).unwrap_or_else(|e| panic!("{e:?}"));
        let parts: Vec<&str> = made.library.nodes().iter().map(|c| c.0).collect();
        (made.pipeline, parts.join(" "))
    };
    let mut receivers = 0;
    for p in mr_parts::pipelines() {
        let mr_core::pipeline::Assembled { pipeline: g, library: lib, .. } = p.assembled().unwrap();
        let (before, after) = (compiled(&g, &lib, Through::Members), compiled(&g, &lib, Through::Back));
        assert_eq!(after.0, before.0, "{}", p.name);
        assert_eq!(after.1, before.1, "{}", p.name);
        let strategic = |n: &&mr_core::pipeline::InstanceSpec| {
            lib.node(&n.node).is_some_and(|c| c.inputs.iter().any(|i| matches!(i.receiver, Some(mr_core::Receiver::Strategies(_)))))
        };
        receivers += g.instances.iter().filter(strategic).count();
    }
    assert!(receivers > 0, "no shipped pipeline has a receiver that might ask for less");
}
