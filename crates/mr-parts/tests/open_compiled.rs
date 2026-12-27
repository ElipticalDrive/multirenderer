//! Open functions compiled into native callers: in every structure of the library whose dynamic
//! form calls open functions through their values (per pixel, per step, per item), the built
//! form calls none so, every caller built with its providers in place, whatever its domain,
//! and both give the same images. And every native component offering or calling open
//! functions states the element function a build needs. With planted parts: open functions that
//! may be missing are compiled in where given, and where not (left unbound, or their feature off)
//! their caller, generic over them, is built too.
use mr_testing::shipped_and;

use mr_core::{
    Access, Builds, Component, Domain, Feature, FnDecl, BuiltStructure, Options, OutputRole, Port,
    Program, Read,
};
use mr_parts::image::Image;
use mr_parts::planted::{self, once};
use mr_core::feed::Generated;
use mr_testing::{built, edge_mut, end, fed_by, link};
use mr_core::structure::Part as _;
use mr_parts::parts::{ChangesVolume, LightShares, LitShading, QueryHits, ViewCamera, VolumeQuery};

mr_core::roles! { in { p, q, transmission, view } out { table, out } }

mr_core::parts! { Planted { Table = "table", Maybe = "maybe" } }

const SCREEN: [u32; 2] = [64, 40];

/// The images of the third frame of `g` (each taken settled, the world in it; the third runs after
/// any frame that checks a build), and the calls made through dynamic forms in it; `None` where
/// its devices cannot be opened here.
fn counted(g: &Generated, options: Options) -> Option<(Vec<(String, Image)>, u64)> {
    let mut p = match Program::compile_fed(g, &mr_parts::library(), options) {
        Err(e) if mr_testing::unopened(&e) => return None,
        made => made.map(mr_testing::fed).unwrap_or_else(|e| panic!("{e:?}")),
    };
    mr_parts::set_size(&mut p, SCREEN).unwrap();
    p.frame_settled().unwrap();
    p.frame_settled().unwrap();
    p.program.settle();
    let open = p.program.open_calls();
    open.counting(true);
    let out = p.frame().unwrap();
    let calls = open.calls();
    open.counting(false);
    Some((mr_parts::images(&out, Some(SCREEN)), calls))
}

#[test]
fn native_callers_make_no_indirect_call_of_open_functions_compiled_in() {
    let _keep = mr_core::Keep::new();
    let mut seen = 0;
    // Beside the shipped programs, the native callers of open functions a setting chooses.
    for (name, g) in shipped_and(&["spine walk=brute_walk", "spine view.extent=1"]) {
        let g = Generated::new(g);
        let Some((dynamic, through)) = counted(&g, Options { fuse: false, ..Options::default() }) else {
            eprintln!("SKIPPED: {name}: its devices cannot be opened here");
            continue;
        };
        if through == 0 {
            // No open function called natively (on a device, or none at all).
            continue;
        }
        seen += 1;
        let built = Options { builds: Builds::Wait, swap_checks: 0, ..Options::default() };
        let (compiled, left) = counted(&g, built).expect("opened above");
        eprintln!("{name}: {through} calls through dynamic forms unfused, {left} built");
        assert_eq!(left, 0, "{name}: calls through dynamic forms in the built form");
        assert!(dynamic == compiled, "{name}: the built form gives the dynamic form's image");
    }
    assert!(seen > 0, "some structure calls open functions natively");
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
fn every_native_component_with_open_functions_states_its_element_functions() {
    let lib = mr_parts::library();
    // The native APIs that build code together, each component's code for them naming its
    // element functions (`MODULE::{a, b}`).
    let builds = |a: &&(&str, mr_core::ApiDecl)| a.1.facts.native && a.1.facts.fuses;
    let native: Vec<&str> = lib.apis().iter().filter(builds).map(|(n, _)| *n).collect();
    assert!(!native.is_empty(), "a native API builds code together");
    let mut lacking = vec![];
    let mut checked = 0;
    for (name, make) in lib.components() {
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
    assert!(checked > 0, "no native component offers or calls open functions");
    assert!(lacking.is_empty(), "with open functions, no element function: {lacking:?}");
}

/// The spine seeing through what lets light through, its shading asking what lies behind of its
/// query `query` (`walk` the primary rays' own; `plain` another, holding no part the hits do), its
/// shadow rays cast through it, by the lights of its input `light` ([`lit`]).
fn shadowed(query: &str) -> BuiltStructure {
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
        let light = s.input("light list").named("light");
        store.changes(world);
        walk.volume(store.volume);
        plain.volume(store.volume);
        prim.camera(cam.camera);
        prim.query(walk.query);
        shade.hits(prim.hits);
        shade.materials(world);
        shade.sky(world);
        shade.lights(light);
        shade.camera(cam.camera);
        let caster = if query == "walk" { walk } else { plain };
        shade.query(caster.query);
        shade.transmission(world);
        mr_testing::shared(s, LightShares::LightRays, None, view, light, (cam, caster, prim, shade)).read(In::transmission, world);
        prim.view(view);
        shade.view(view);
        s.output(shade.colour).named("image");
    })
}

/// `g`, of [`shadowed`], its light a direction light.
fn lit(g: &BuiltStructure) -> Generated {
    fed_by(&mr_parts::library(), g, &[("light", "random_direction_light", &[])])
}

/// A caller reading hits apart from the query it calls is built for each holding of both: its
/// hits holding a part its query's do not (`widened`), and both holding it (`held`).
#[test]
fn a_caller_of_a_query_holding_fewer_parts_than_its_hits_is_built() {
    let _keep = mr_core::Keep::new();
    for query in ["plain", "walk"] {
        let g = lit(&shadowed(query));
        let (dynamic, through) = counted(&g, Options { fuse: false, ..Options::default() }).expect("on the CPU");
        assert!(through > 0, "{query}: the shading calls its query through its dynamic form");
        let built = Options { builds: Builds::Wait, swap_checks: 0, ..Options::default() };
        let (compiled, left) = counted(&g, built).expect("opened above");
        assert_eq!(left, 0, "{query}: calls through dynamic forms in the built form");
        assert!(dynamic == compiled, "{query}: the built form gives the dynamic form's image");
    }
}

/// Every open read called at run time where its caller's API compiles code together says why it
/// is not compiled in: here a join of two queries observed on its way to the primary rays is made
/// at run time, so the queries it calls, though fit to be compiled into it, are called at run time too.
#[test]
fn an_open_read_called_at_run_time_by_a_fusing_caller_says_why() {
    let mut g = shadowed("walk");
    g.nodes.push(mr_testing::node_of("join", "nearest_of"));
    let into = edge_mut(&mut g, "walk.query", "prim.query");
    (into.from, into.observe) = (end("join.query"), Some("joined".into()));
    let at = g.edges.iter().position(|e| e.from == end("join.query")).unwrap();
    let joined = [link("walk.query", "join.first"), link("plain.query", "join.second")];
    g.edges.splice(at..at, joined);
    let p = Program::compile_fed(&lit(&g), &mr_parts::library(), Options::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let called: Vec<_> = p.edges().iter().filter(|e| matches!(e.how, mr_core::EdgeHow::Called(_))).collect();
    let joined = called.iter().find(|e| e.edge == "walk.query -> join.first").expect("the join's call of the walk at run time");
    assert!(joined.to_string().contains("made at run time"), "{joined}");
    for e in called {
        assert!(matches!(&e.how, mr_core::EdgeHow::Called(Some(_))), "called without its reason: {e}");
    }
}

/// A planted caller of a table and of a second one, which may be left unbound and exists only
/// with a planted feature: bound, left unbound, and bound with its feature off, it is built, the
/// tables given compiled in, and gives what the dynamic form gives.
#[test]
fn a_caller_of_open_functions_that_may_be_missing_is_built_with_and_without_them() {
    const SHINE: Feature = Feature { name: "shine", doc: "planted", concerns: &[] };
    let _keep = mr_core::Keep::new();
    let mut lib = mr_parts::library();
    let apis = planted::apis(&lib);
    let table = move |name| Port::of::<once::Value>(name).code(apis.0, once::OPEN);
    let gives = move || Component {
        outputs: vec![table("table")],
        functions: vec![FnDecl { writes: vec![Out::table.write(mr_core::Out::Callable)], apis: vec![apis.0], ..FnDecl::new("table", Domain::Open) }],
        code: vec![(apis.0, once::GIVE)],
        ..Component::new("A planted part.", mr_core::node_maker(|_| Box::new(once::Giver)))
    };
    let maybe = move || Component {
        inputs: vec![table("p"), table("q").only_with(SHINE).optional(), planted::sight::sight("view", apis.0, apis.1).reads("shine")],
        outputs: vec![planted::list("out", apis)],
        functions: vec![FnDecl {
            reads: [0, 1].map(|input| Read::Input { input, how: Access::Calls }).to_vec(),
            writes: vec![Out::out.write(mr_core::Out::One)],
            apis: vec![apis.0],
            ..FnDecl::new("maybe", Domain::Once)
        }],
        code: vec![(apis.0, once::MAYBE)],
        ..Component::new("A planted part.", mr_core::node_maker(|_| Box::new(once::Maybe)))
    };
    lib.components_mut().extend([(Planted::Table.name(), mr_core::component_maker(gives)), (Planted::Maybe.name(), mr_core::component_maker(maybe))]);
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
            let options = Options { fuse, builds: Builds::Wait, swap_checks: 0, ..Options::default() };
            let mut p = Program::compile_with(&g, &lib, options).unwrap_or_else(|e| panic!("{e:?}"));
            let open = p.open_calls();
            open.counting(true);
            let out = p.next_values().unwrap();
            let calls = open.calls();
            open.counting(false);
            let what = format!("bound {bound}, shine {shine}, fuse {fuse}");
            assert_eq!(out[0].words[..], [want], "{what}");
            assert_eq!(calls == 0, fuse, "{what}: {calls} calls through dynamic forms");
        }
    }
}
