//! The library, however few its parts, shows every kind of thing the system is made of: each way a
//! function may be stated ([`WAYS`]: over what it runs, how it reads and writes, how it keeps
//! state), by a technique or a reference, no generator and nothing planted; each API and each
//! device's unit, by a technique with code for it; each feature of the view, by a technique
//! taking an input only with it; each meaning a component may have; each timing of an edge, by a
//! program kept. Held over what the parts declare: the last part showing one going is named here.
//! A way added to the model does not compile until it is named, nor pass until a part shows it.
use std::collections::BTreeSet;

use mr_core::structure::{Build, EdgeSpec, Timing};
use mr_core::{Access, BuiltStructure, Combine, Component, Domain, FnDecl, Meaning, Out, Read, Receiver, Write};

#[path = "../../../graphs/path-traced.rs"]
mod path_traced;

/// Every way, by the words the test names it with.
const WAYS: &[&str] = &[
    "a function run once",
    "a function run over items",
    "a function run over a grid",
    "a function called by others",
    "an input read at its own index",
    "an input read at any index",
    "an input whose functions are called",
    "one value written at its own index",
    "work emitted that is fed back",
    "a value of functions given",
    "values scattered, the nearest kept",
    "state written by a function of its own",
    "state folding changes in",
    "state made of a value given whole",
    "state that only chooses among samplings",
    "state built up over frames",
    "state asked of its node from elsewhere",
];

/// The way `domain` is.
fn over(domain: Domain) -> &'static str {
    match domain {
        Domain::Once => "a function run once",
        Domain::Items { .. } => "a function run over items",
        Domain::Grid(_) => "a function run over a grid",
        Domain::Open => "a function called by others",
    }
}

/// The way `access` is.
fn read(access: Access) -> &'static str {
    match access {
        Access::AtOwn => "an input read at its own index",
        Access::AtAny => "an input read at any index",
        Access::Calls => "an input whose functions are called",
    }
}

/// The way `how` is; `None` of one the tests of shapes alone hold, by planted parts.
fn written(how: Out) -> Option<&'static str> {
    match how {
        Out::One => Some("one value written at its own index"),
        Out::Work => Some("work emitted that is fed back"),
        Out::Callable => Some("a value of functions given"),
        Out::Scatter(Combine::Nearest, _) => Some("values scattered, the nearest kept"),
        Out::Emit | Out::Whole(_) | Out::Scatter(Combine::Unique | Combine::Stated, _) => None,
    }
}

/// The ways of keeping state that function `f` of `c` shows.
fn kept(c: &Component, f: &FnDecl) -> Vec<&'static str> {
    if !f.writes_state() {
        return vec![];
    }
    let inputs = f.reads.iter().filter_map(|r| match r {
        Read::Input { input, .. } => Some(&c.inputs[*input]),
        Read::State => None,
    });
    let changes = |p: &mr_core::Port| p.standing().as_ref().unwrap_or(p).changes.is_some();
    let mut ways = vec!["state written by a function of its own"];
    ways.extend(inputs.map(|p| if changes(p) { "state folding changes in" } else { "state made of a value given whole" }));
    ways.extend(f.chooses.map(|_| "state that only chooses among samplings"));
    ways
}

/// The ways `c` shows.
fn ways(c: &Component) -> Vec<&'static str> {
    let mut ways = vec![];
    for f in &c.functions {
        ways.push(over(f.domain));
        ways.extend(f.reads.iter().filter_map(|r| match r {
            Read::Input { how, .. } => Some(read(*how)),
            Read::State => None,
        }));
        ways.extend(f.writes.iter().filter_map(|w| match w {
            Write::Output { how, .. } | Write::Unread { how, .. } => written(*how),
            Write::State => None,
        }));
        ways.extend(kept(c, f));
    }
    ways.extend(c.settles.map(|_| "state built up over frames"));
    ways.extend(c.asks.as_ref().map(|_| "state asked of its node from elsewhere"));
    ways
}

/// How edge `e` of `g` is timed: one marked nothing as the type its reader states is by default.
fn timed(g: &BuiltStructure, e: &EdgeSpec) -> &'static str {
    let reader = g.nodes.iter().find(|n| n.id == e.to.node).and_then(|n| mr_parts::library().component(&n.component));
    let at = |name: &str| e.to.port.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
    let modes = reader.and_then(|c| c.inputs.iter().find(|p| at(p.name)).and_then(|p| p.modes));
    match &e.timing {
        Timing::InRun { fuse: None, said: false } if modes.is_some_and(|m| m.asynchronous) => "asynchronous",
        Timing::InRun { .. } => "in its run",
        Timing::Iterated => "iterated",
        Timing::Late => "late",
        Timing::Asynchronous { .. } => "asynchronous",
    }
}

#[test]
fn the_library_shows_every_way_a_part_may_be() {
    let lib = mr_parts::library();
    let made = lib.made();
    let of = |m: &[Meaning]| made.parts.iter().filter(|p| p.meaning.is_some_and(|n| m.contains(&n))).map(|p| &p.component).collect::<Vec<_>>();
    let shown: BTreeSet<&str> = of(&[Meaning::Compared, Meaning::Reference]).into_iter().flat_map(ways).collect();
    let missing: Vec<_> = WAYS.iter().filter(|w| !shown.contains(*w)).collect();
    assert!(missing.is_empty(), "no part shows: {missing:?}");
    assert!(shown.iter().all(|w| WAYS.contains(w)), "not listed: {shown:?}");
    let techniques = of(&[Meaning::Compared]);
    for (api, _) in lib.apis() {
        assert!(techniques.iter().any(|c| c.functions.iter().any(|f| f.apis.contains(api))), "no technique has code for `{api}`");
    }
    for feature in mr_core::features::declared(&lib).keys() {
        let takes = |c: &&&Component| c.inputs.iter().any(|p| p.exists_with().iter().chain(&p.read_with()).any(|f| f.name == *feature));
        assert!(techniques.iter().any(|c| takes(&c)), "no technique takes an input only with `{feature}`");
    }
    let programs = mr_parts::programs().into_iter().map(|p| p.built().unwrap());
    let graph = mr_parts::assembled(|s| path_traced::Renderer.build(s)).unwrap().structure;
    let timings: BTreeSet<_> = programs.chain([graph]).flat_map(|g| g.edges.iter().map(|e| timed(&g, e)).collect::<Vec<_>>()).collect();
    assert_eq!(timings.len(), 4, "the timings of edges programs have: {timings:?}");
}

/// Whatever a node type names, an input or an output that only some of its components have among
/// them, one of its components has.
#[test]
fn each_port_a_node_type_names_is_had_by_a_component_of_it() {
    let made = mr_parts::library().made();
    let mut had_by_none = vec![];
    for (name, ty) in &made.types {
        let of: Vec<&Component> = made.of_type(name).map(|p| &p.component).collect();
        // An input's strategies bring inputs of their own.
        let brought = |c: &Component, port: &str| c.inputs.iter().any(|p| match &p.receiver {
            Some(Receiver::Strategies(all)) => all.iter().any(|s| s.inputs().any(|i| i.name == port)),
            _ => false,
        });
        let has = |port: &str| of.iter().any(|c| brought(c, port) || c.inputs.iter().chain(&c.outputs).any(|p| p.name == port));
        let named = ty.inputs.iter().map(|i| i.name).chain(ty.outputs.iter().map(|o| o.name));
        had_by_none.extend(named.filter(|n| !has(n)).map(|n| format!("{name}.{n}")));
    }
    assert!(had_by_none.is_empty(), "{had_by_none:#?}");
}
