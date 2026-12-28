//! Open functions compiled into native callers: in every pipeline of the library whose dynamic
//! form calls open functions through their values (per pixel, per step, per item), the built
//! form calls none so, every caller built with its providers in place, whatever its domain,
//! and both give the same images. And every native node offering or calling open
//! functions states the element function a build needs. With planted parts: open functions that
//! may be missing are compiled in where given, and where not (left unbound, or their feature off)
//! their caller, generic over them, is built too. What a node instance calls and gives over its
//! edges is what their types declare, else it is refused before anything is built, as is one whose
//! functions that others call write.
use mr_testing::shipped_and;

use mr_core::{
    Access, Called, Node, Domain, EdgeFn, Feature, FnDecl, BuiltPipeline, Options, OutputRole, Passed, Port,
    CompiledPipeline, Read,
};
use mr_parts::image::Image;
use mr_testing::planted::{self, once};
use mr_testing::{built, edge_mut, end, link};
use mr_core::pipeline::Part as _;
use mr_parts::parts::{ChangesVolume, LightListSource, LightShares, LitShading, QueryHits, ViewCamera, VolumeQuery};

mr_core::roles! { in { p, q, transmission, view } out { table, out } }

mr_core::parts! { Planted { Table = "table", Maybe = "maybe" } }

const SCREEN: [u32; 2] = [64, 40];

/// The images of the third run of `g` (each taken settled, the world in it), and the calls made
/// through dynamic code in it; `None` where its devices cannot be opened here.
fn counted(g: &BuiltPipeline, options: Options) -> Option<(Vec<(String, Image)>, u64)> {
    let lib = mr_parts::library();
    let mut p = match CompiledPipeline::compile_with(&mr_testing::holding(g, &lib, mr_testing::tests_world()), &lib, options) {
        Err(e) if mr_testing::unopened(&e) => return None,
        made => made.map(mr_testing::running).unwrap_or_else(|e| panic!("{e:?}")),
    };
    mr_parts::set_size(&mut p, SCREEN).unwrap();
    p.run_settled().unwrap();
    p.run_settled().unwrap();
    p.compiled.settle();
    let open = p.compiled.open_calls();
    open.counting(true);
    let out = p.run_once().unwrap();
    let calls = open.calls();
    open.counting(false);
    Some((mr_parts::images(&out, Some(SCREEN)), calls))
}

#[test]
fn native_callers_make_no_indirect_call_of_open_functions_compiled_in() {
    let _keep = mr_core::Keep::new();
    let mut seen = 0;
    // Beside the shipped pipelines, the native callers of open functions a setting chooses.
    for (name, g) in shipped_and(&["spine walk=brute_walk", "spine view.extent=1"]) {
        let Some((dynamic, through)) = counted(&g, Options { fuse: false, ..Options::default() }) else {
            eprintln!("SKIPPED: {name}: its devices cannot be opened here");
            continue;
        };
        if through == 0 {
            // No open function called natively (on a device, or none at all).
            continue;
        }
        seen += 1;
        let built = Options::default();
        let (compiled, left) = counted(&g, built).expect("opened above");
        eprintln!("{name}: {through} calls through dynamic code unfused, {left} built");
        assert_eq!(left, 0, "{name}: calls through dynamic code in the built code");
        assert!(dynamic == compiled, "{name}: the built code gives the dynamic code's image");
    }
    assert!(seen > 0, "some pipeline calls open functions natively");
}

/// The names each choice of `code` (`MODULE::{a, b}` between `$` lines, a name maybe a path
/// ending in it) names, per choice.
fn named(code: &str) -> Vec<Vec<String>> {
    let lines = code.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('$'));
    let text: String = lines.collect();
    let names = text.split("::{").skip(1).map(|c| c.split_once('}').map_or("", |(n, _)| n));
    let last = |n: &str| n.rsplit("::").next().unwrap_or("").trim().to_string();
    names.map(|n| n.split(',').map(last).collect()).collect()
}

#[test]
fn every_native_node_with_open_functions_states_its_element_functions() {
    let lib = mr_parts::library();
    // The native APIs that build code together, each node's code for them naming its
    // element functions (`MODULE::{a, b}`).
    let builds = |a: &&(&str, mr_core::ApiDecl)| a.1.facts.native && a.1.facts.fuses;
    let native: Vec<&str> = lib.apis().iter().filter(builds).map(|(n, _)| *n).collect();
    assert!(!native.is_empty(), "a native API builds code together");
    let mut lacking = vec![];
    let mut checked = 0;
    for (name, make) in lib.nodes() {
        let c = make();
        for f in &c.functions {
            let calls = f.reads.iter().any(|r| matches!(r, Read::Input { how: Access::Calls, .. }));
            let open = f.domain == Domain::Open || calls;
            for api in native.iter().filter(|a| open && f.apis.contains(a)) {
                checked += 1;
                let choices = c.code.iter().find(|(a, _)| a == api).map(|(_, code)| named(code));
                let names = |ch: Vec<Vec<String>>| {
                    !ch.is_empty() && ch.iter().all(|n| n.iter().any(|n| n == f.name))
                };
                if !choices.is_some_and(names) {
                    lacking.push(format!("{name}.{} ({api})", f.name));
                }
            }
        }
    }
    assert!(checked > 0, "no native node offers or calls open functions");
    assert!(lacking.is_empty(), "with open functions, no element function: {lacking:?}");
}

/// The spine seeing through what lets light through, its shading asking what lies behind of its
/// query `query` (`walk` the primary rays' own; `plain` another, holding no part the hits do), its
/// shadow rays cast through it, by a direction light.
fn shadowed(query: &str) -> BuiltPipeline {
    built(|s| {
        let view = s.input("camera data").named("view").field("w", 320).field("h", 200).field("lighting", 1).field("transparency", 1);
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        cam.view(view);
        let world = s.input("world").named("world");
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        let walk = s.add(VolumeQuery::Dda).named("walk");
        let plain = s.add(VolumeQuery::BruteWalk).named("plain");
        let prim = s.add(QueryHits::Primary).named("prim");
        let shade = s.add(LitShading::LitShade).named("shade");
        let light = s.add(LightListSource::RandomDirectionLight).named("light");
        store.changes(world);
        walk.volume(store.volume);
        plain.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        shade.hits(prim.hits);
        shade.sky(world);
        shade.camera(cam.camera);
        let caster = if query == "walk" { walk } else { plain };
        shade.query(caster.query);
        shade.transmission(world);
        let [_, direct, _] = mr_testing::lit(s, crate::LIT, None, view, (world, world.into(), light.lights.into()), &[shade.instance()]);
        mr_testing::shared(s, LightShares::LightRays, None, view, light.lights, (cam, caster, prim, direct)).read(In::transmission, world);
        prim.view(view);
        shade.view(view);
        s.output(shade.colour).named("image");
    })
}

/// A caller reading hits apart from the query it calls is built for each holding of both: its
/// hits holding a part its query's do not (`widened`), and both holding it (`held`).
#[test]
fn a_caller_of_a_query_holding_fewer_parts_than_its_hits_is_built() {
    let _keep = mr_core::Keep::new();
    for query in ["plain", "walk"] {
        let g = shadowed(query);
        let (dynamic, through) = counted(&g, Options { fuse: false, ..Options::default() }).expect("on the CPU");
        assert!(through > 0, "{query}: the shading calls its query through its dynamic code");
        let built = Options::default();
        let (compiled, left) = counted(&g, built).expect("opened above");
        assert_eq!(left, 0, "{query}: calls through dynamic code in the built code");
        assert!(dynamic == compiled, "{query}: the built code gives the dynamic code's image");
    }
}

/// Every open read called at run time where its caller's API compiles code together says why it
/// is not compiled in: here a join of two queries observed on its way to the primary rays is made
/// at run time, so the queries it calls, though fit to be compiled into it, are called at run time too.
#[test]
fn an_open_read_called_at_run_time_by_a_fusing_caller_says_why() {
    let mut g = shadowed("walk");
    g.instances.push(mr_testing::instance_of("join", "nearest_of"));
    let into = edge_mut(&mut g, "walk.query", "prim.query");
    (into.from, into.observe) = (end("join.query"), Some("joined".into()));
    let at = g.edges.iter().position(|e| e.from == end("join.query")).unwrap();
    let joined = [link("walk.query", "join.query.0"), link("plain.query", "join.query.1")];
    g.edges.splice(at..at, joined);
    let p = CompiledPipeline::compile(&g, &mr_parts::library()).unwrap_or_else(|e| panic!("{e:?}"));
    let called: Vec<_> = p.edges().iter().filter(|e| matches!(e.how, mr_core::EdgeHow::Called(_))).collect();
    let joined = called.iter().find(|e| e.edge == "walk.query -> join.query.0").expect("the join's call of the walk at run time");
    assert!(joined.to_string().contains("made at run time"), "{joined}");
    for e in called {
        assert!(matches!(&e.how, mr_core::EdgeHow::Called(Some(_))), "called without its reason: {e}");
    }
}

/// A planted caller of a table and of a second one, which may be left unbound and exists only
/// with a planted feature: bound, left unbound, and bound with its feature off, it is built, the
/// tables given compiled in, and gives what the dynamic code gives.
#[test]
fn a_caller_of_open_functions_that_may_be_missing_is_built_with_and_without_them() {
    const SHINE: Feature = Feature { name: "shine", doc: "planted", concerns: &[] };
    let _keep = mr_core::Keep::new();
    let mut lib = mr_parts::library();
    let apis = planted::apis(&lib);
    let table = move |name| Port::of::<once::Value>(name).code(apis.0, once::OPEN);
    let gives = move || Node {
        outputs: vec![table("table")],
        functions: vec![FnDecl { writes: vec![Out::table.write(mr_core::Out::Callable)], apis: vec![apis.0], ..FnDecl::new("table", Domain::Open) }],
        code: vec![(apis.0, once::GIVE)],
        doc: "A planted part.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(once::Giver)))
    };
    let maybe = move || Node {
        inputs: vec![table("p"), table("q").only_with(SHINE).optional(), planted::sight::sight("view", apis.0, apis.1).reads("shine")],
        outputs: vec![planted::list("out", apis)],
        functions: vec![FnDecl {
            reads: [0, 1].map(|input| Read::Input { input, how: Access::Calls }).to_vec(),
            writes: vec![Out::out.write(mr_core::Out::One)],
            apis: vec![apis.0],
            ..FnDecl::new("maybe", Domain::Once)
        }],
        code: vec![(apis.0, once::MAYBE)],
        doc: "A planted part.",
        ..Node::new(mr_core::instance_maker(|_| Box::new(once::Maybe)))
    };
    lib.nodes_mut().extend([(Planted::Table.name(), mr_core::node_maker(gives)), (Planted::Maybe.name(), mr_core::node_maker(maybe))]);
    for (bound, shine, want) in [(true, 1, 38 + 52), (false, 1, 38 + 1), (true, 0, 38 + 1)] {
        let g = built(|s| {
            let view = s.input("Vec<Sight<0>>").named("v").field("shine", shine);
            let [p, q] = ["p", "q"].map(|n| s.add(Planted::Table).named(n));
            let m = s.add(Planted::Maybe).named("m");
            m.read(In::p, p.out(Out::table));
            if bound {
                m.read(In::q, q.out(Out::table));
            }
            m.read(In::view, view);
            s.output(m.out(Out::out)).named("out");
        });
        for fuse in [false, true] {
            let options = Options { fuse, ..Options::default() };
            let mut p = CompiledPipeline::compile_with(&g, &lib, options).unwrap_or_else(|e| panic!("{e:?}"));
            let open = p.open_calls();
            open.counting(true);
            let out = p.next_values().unwrap();
            let calls = open.calls();
            open.counting(false);
            let what = format!("bound {bound}, shine {shine}, fuse {fuse}");
            assert_eq!(out[0].words[..], [want], "{what}");
            assert_eq!(calls == 0, fuse, "{what}: {calls} calls through dynamic code");
        }
    }
}

/// Node `name` of the library, `from` in its text code replaced by `to`, and changed by `with`.
fn changed(lib: &mr_core::Library, name: &str, from: &str, to: &str, with: impl FnOnce(&mut Node)) -> Node {
    let mut c = lib.node(name).expect("of the library");
    let text = planted::apis(lib).1;
    let code = c.code.iter_mut().find(|(api, _)| *api == text).expect("it has code as text");
    assert!(code.1.contains(from), "{name}: no `{from}`");
    code.1 = String::leak(code.1.replace(from, to));
    with(&mut c);
    c
}

/// The text of a function over items takes the inputs it reads at its own index by their roles, and
/// asks the rest of its call by `$call`: the item's index, their number and the grid's extent as
/// leading parameters, an input left out and a name `$call` has not are refused by name before
/// anything is built, the raster form's two functions alike; and `$call` in a node none of whose
/// functions runs over items.
#[test]
fn a_text_over_items_naming_no_input_it_reads_is_refused_by_name() {
    let lib = mr_parts::library();
    let (one, drawn) = ("face_raster", "hardware_face_raster");
    let same = |_: &mut Node| {};
    let hits = "fn $self.hits(faces: Face) {";
    let at = "fn $self.hits_at(faces: Face, px: vec2<u32>) {";
    let cover = "fn $self.hits_cover(faces: Face)";
    let cases = [
        (one, hits, "fn $self.hits(i: u32, count: u32, screen: vec2<u32>, faces: Face) {", "`$self.hits` takes `i`: over items it takes the inputs it reads at its own index by their roles (`faces`)"),
        (one, hits, "fn $self.hits(face: Face) {", "`$self.hits` takes `face`"),
        (one, hits, "fn $self.hits() {", "`$self.hits` does not take `faces`"),
        (one, hits, "fn $self.hits(faces: Face, px: vec2<u32>) {", "`$self.hits` takes `px`"),
        (one, "$call.extent", "$call.area", "names `$call.area`, and `$call.index`, `$call.count` and `$call.extent` are"),
        (drawn, at, "fn $self.hits_at(count: u32, faces: Face, px: vec2<u32>) {", "`$self.hits_at` takes `count`"),
        (drawn, cover, "fn $self.hits_cover(px: vec2<u32>, faces: Face)", "`$self.hits_cover` takes `px`"),
        (drawn, at, "fn $self.hits_at(px: vec2<u32>, faces: Face) {", ""),
        ("edge_outline", "fn $self.outlined(", "fn $self.first() -> u32 { return $call.index; }\nfn $self.outlined(", "names `$call.index`, and no function of it runs over items"),
    ];
    for (name, from, to, said) in cases {
        let why = mr_core::meta::refusal(&lib, name, &changed(&lib, name, from, to, same)).unwrap_or_default();
        assert!(if said.is_empty() { why.is_empty() } else { why.contains(said) }, "`{name}`, `{to}`: {why}");
    }
}

/// What a node's text calls over its edges, and gives on them, is what their types declare, else it
/// is refused by its name before anything is built: a function the type of an input has not, an input
/// that is none, a function given that is none of its output's type or takes or answers otherwise;
/// and a function called one at a time, named by one that is called at once or by a helper it calls.
#[test]
fn a_node_calling_or_giving_what_no_edge_type_declares_is_refused_by_name() {
    let lib = mr_parts::library();
    let (shade, open) = (LitShading::LitShade.name(), mr_parts::parts::SkyOpennesses::AmbientOcclusion.name());
    let same = |_: &mut Node| {};
    let plain = |c: &mut Node| {
        const CAST: &[EdgeFn] = &[EdgeFn { form: Called::Plain, ..EdgeFn::closure("cast", &[], Passed::Element) }];
        c.inputs.iter_mut().find(|p| p.name == "query").expect("it asks a query").functions = CAST;
    };
    let through = |c: &mut Node| {
        plain(c);
        let code = c.code.iter_mut().find(|(api, _)| *api == planted::apis(&lib).1).expect("it has code as text");
        code.1 = String::leak(format!("{}\nfn $self.seen(ray: Ray, a: f32, b: f32) -> $type.query {{ return $query.cast(ray, a, b); }}\n", code.1));
    };
    let gives = "fn $self.openness.open(p: vec3<f32>, n: vec3<f32>, px: vec2<u32>) -> f32 {";
    let called = |inside: &str| format!("{gives} {inside}");
    let cases = [
        (changed(&lib, shade, "$arriving.arriving(", "$arriving.nosuch(", same), "declares no function `nosuch` (it declares: `arriving`)"),
        (changed(&lib, shade, "$arriving.arriving(", "$absent.arriving(", same), "it has no input `absent`"),
        (changed(&lib, open, gives, "fn $self.openness.shut(p: vec3<f32>) -> f32 {", same), "declares no function `shut` (it declares: `open`)"),
        (changed(&lib, open, gives, "fn $self.absent.open(p: vec3<f32>) -> f32 {", same), "it has no output `absent`"),
        (changed(&lib, open, gives, &gives.replace("p: vec3<f32>, ", ""), same), "declares `(p: vec3<f32>, n: vec3<f32>, px: vec2<u32>) -> f32`"),
        (changed(&lib, open, gives, &gives.replace("px: vec2<u32>", "px: vec2i"), same), "declares `(p: vec3<f32>, n: vec3<f32>, px: vec2<u32>) -> f32`"),
        (changed(&lib, open, gives, &gives.replace("-> f32", "-> u32"), same), "declares `(p: vec3<f32>, n: vec3<f32>, px: vec2<u32>) -> f32`"),
        (changed(&lib, open, gives, &called("let hit = $query.cast(ray, 0.0, 1.0);"), plain), "is called one at a time, inside `$self.openness.open`, which"),
        (changed(&lib, open, "$query.cast(", "$self.seen(", through), "is called one at a time, inside `$self.openness.open`, through `$self.seen`"),
        (changed(&lib, open, gives, &gives.replace("vec2<u32>", "vec2u"), same), ""),
        (changed(&lib, open, gives, &format!("// $query.nosuch\n{gives}"), same), ""),
    ];
    for (k, (c, said)) in cases.iter().enumerate() {
        let name = if k < 2 { shade } else { open };
        let why = mr_core::meta::refusal(&lib, name, c).unwrap_or_default();
        assert!(why.contains(said) && why.is_empty() == said.is_empty() && (why.is_empty() || why.contains(name)), "{k}: `{why}`, not `{said}`");
    }
    // And a node a pipeline brings, as the pipeline is compiled.
    let mut own = lib.clone();
    let c = cases[0].0.clone();
    own.nodes_mut().iter_mut().find(|(name, _)| *name == shade).expect("of the library").1 = mr_core::node_maker(move || c.clone());
    let (_, g) = shipped_and(&[]).into_iter().find(|(_, g)| g.instances.iter().any(|n| n.node == shade)).expect("one shades so");
    let refused = CompiledPipeline::compile_with(&g, &own, Options::default()).err().expect("refused");
    assert!(refused.iter().any(|e| e.to_string().contains(cases[0].1)), "{refused:?}");
}

/// The functions of a node that others call only read, else it is refused by its name before anything
/// is built, naming the function and what it writes: one that stores to what the node binds, itself,
/// through a helper (written `$self.NAME` or not), or only where the value holds a part or does not; one that writes by an atomic; and one that puts, emits or scatters.
/// Not one that stores to its own variables or loads by an atomic, nor a node others call one function
/// of while another, run by the system, stores.
#[test]
fn a_node_whose_function_others_call_writes_is_refused_by_name() {
    use mr_parts::parts::{ChangesQuery, ChangesVolume};
    let lib = mr_parts::library();
    let (bricks, grid, boxes) = (ChangesVolume::BrickMap.name(), ChangesVolume::DenseGrid.name(), ChangesQuery::HardwareCellQuery.name());
    let same = |_: &mut Node| {};
    let and = |more: &'static str| {
        let text = planted::apis(&lib).1;
        move |c: &mut Node| {
            let code = c.code.iter_mut().find(|(api, _)| *api == text).expect("it has code as text");
            code.1 = String::leak(format!("{}\n{more}\n", code.1));
        }
    };
    let given = "fn $self.volume.material(cell: vec3<i32>) -> u32 {";
    let called = |inside: &str| format!("{given} {inside}");
    let cast = "fn $self.query.cast(ray: Ray, tmin: f32, tmax: f32) -> $type.query {";
    let within = |more: &str| format!("{cast}\n{more}\n");
    let pool = "writes `$self.pool` inside `$self.volume.material`";
    let material = "inside `$self.volume.material`, which is called at once: a function others call only reads";
    let scene = "@group(0) @binding($boxes.0)";
    let kept = |at: &str| format!("@group(0) @binding($bind.7) var<storage, read_write> $self.kept: array<u32>;\n{at}");
    // The query keeps a word of its own, and its `cast` stores to it as `inside` says.
    let keeping = |inside: &str| {
        let mut c = changed(&lib, boxes, scene, &kept(scene), same);
        let text = planted::apis(&lib).1;
        let code = c.code.iter_mut().find(|(api, _)| *api == text).expect("it has code as text");
        assert!(code.1.contains(cast), "{boxes}: no `{cast}`");
        code.1 = String::leak(code.1.replace(cast, &within(inside)));
        c
    };
    let cases = [
        (bricks, changed(&lib, bricks, given, &called("$self.pool[0] = 1u;"), same), pool),
        (bricks, changed(&lib, bricks, given, &called("$self.bump(3u);"), and("fn $self.bump(k: u32) { $self.pool[k] += 1u; }")), "`$self.volume.material`, through `$self.bump`"),
        (bricks, changed(&lib, bricks, given, &called("bump(3u);"), and("fn bump(k: u32) { $self.pool[k] += 1u; }")), "`$self.volume.material`, through `bump`"),
        (bricks, changed(&lib, bricks, given, &called("var x = 1u; x += 1u;"), same), ""),
        (bricks, changed(&lib, bricks, given, given, and("fn $self.bump(k: u32) { $self.pool[k] += 1u; }")), ""),
        (grid, changed(&lib, grid, given, &called("atomicAdd(&$self.bricks[0], 1u);"), same), "writes `$self.bricks` by `atomicAdd` inside `$self.volume.material`"),
        (grid, changed(&lib, grid, given, &called("atomicStore(&$self.bricks[0], 1u);"), same), "writes `$self.bricks` by `atomicStore`"),
        (grid, changed(&lib, grid, given, &called("$self.bump();"), and("fn $self.bump() { atomicMax(&$self.need[1], 1); }")), "by `atomicMax` inside `$self.volume.material`, through `$self.bump`"),
        (grid, changed(&lib, grid, given, &called("$put.volume(1u);"), same), "writes `$put.volume` inside"),
        (grid, changed(&lib, grid, given, &called("$emit.volume(1u);"), same), "writes `$emit.volume` inside"),
        (grid, changed(&lib, grid, given, &called("$scatter.volume(0u, 0.0, 1u);"), same), material),
        (grid, changed(&lib, grid, given, given, same), ""),
        (boxes, keeping("$holds query.orientation\n$self.kept[0] = 1u;\n$end"), "writes `$self.kept` inside `$self.query.cast`"),
        (boxes, keeping("$holds query.orientation\n$else\n$self.kept[0] = 1u;\n$end"), "writes `$self.kept` inside `$self.query.cast`"),
        (boxes, keeping("let kept = $self.kept[0];"), ""),
    ];
    let wrong = cases.iter().enumerate().filter_map(|(k, (name, c, said))| {
        let why = mr_core::meta::refusal(&lib, name, c).unwrap_or_default();
        let right = why.contains(said) && why.is_empty() == said.is_empty() && (why.is_empty() || why.contains(name));
        (!right).then(|| format!("{k}: `{why}`, not `{said}`"))
    });
    let wrong: Vec<String> = wrong.collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // And a node a pipeline brings, as the pipeline is compiled.
    let mut own = lib.clone();
    let c = changed(&lib, grid, given, &called("$self.cells[0] = 1u;"), same);
    own.nodes_mut().iter_mut().find(|(name, _)| *name == grid).expect("of the library").1 = mr_core::node_maker(move || c.clone());
    let (_, g) = shipped_and(&[]).into_iter().find(|(_, g)| g.instances.iter().any(|n| n.node == grid)).expect("one stores so");
    let refused = CompiledPipeline::compile_with(&g, &own, Options::default()).err().expect("refused");
    assert!(refused.iter().any(|e| e.to_string().contains("writes `$self.cells` inside `$self.volume.material`")), "{refused:?}");
}
