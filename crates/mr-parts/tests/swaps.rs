//! Every node of a node type that shipped pipelines hold, in the place of that type's
//! context (`holders`: the node instance of that type in the shipped pipeline of the fewest node
//! instances, the first such in the pipelines' and the node instances' order), or, where that
//! pipeline cannot show it, of the smallest other pipeline that can (one no pipeline shows is named
//! with why, and fails only where its whole type is shown nowhere), placed where that pipeline
//! places the node instance and at every placement the node's code offers
//! (`mr_core::scoring::placements`): each compiles and runs, or lacks only code for its place. What
//! the pipeline then shows is given no score: a node is held to its type's reference on its own
//! inputs (nodes.rs), never in a pipeline. A generator makes values to check by and is put in
//! no node's place. One pipeline per node, not every node instance of every pipeline: a node's swaps
//! are its own, a new pipeline adds none unless it shows what no other does. (Every shipped
//! pipeline run as a whole: pipelines.rs.) Names no node and no node instance: they are found by
//! their types and meanings, but in the test of an edge left out, whose pipeline is its own.
use mr_core::scoring::Place;
use mr_core::{BuiltPipeline, Node, DynInstance, Io, Library, Meaning, Options, CompiledPipeline, Why};
use mr_testing::holders::{Holder, holders, placed, standing, swapped};
use mr_core::pipeline::Part as _;
use mr_parts::parts::{ChangesVolume, ViewCamera, ViewReaches, VolumeQuery};

mr_core::roles! { in { camera, planted_view, query, view, view_reach } out { hits } }

mr_core::parts! { Planted { PlantedMore = "planted_more" } }

const SIZE: [u32; 2] = [64, 40];
const RUNS: usize = 2;

/// Where node instance `instance` of `g` ran (`API on DEVICE`, as a score's key shows it), [`RUNS`]
/// runs of every output of `g` run, or why it did not compile or run.
fn runs(g: &BuiltPipeline, lib: &Library, instance: &str) -> Result<String, Vec<Failed>> {
    let p = CompiledPipeline::compile_with(g, lib, Options { fuse: false, ..Options::default() }).map_err(|e| e.iter().map(|e| Failed { why: Some(e.why), text: e.to_string() }).collect::<Vec<_>>())?;
    let place = p.placement().into_iter().find(|(id, _)| id == instance).map_or("nowhere".into(), |(_, on)| on.join(", "));
    let mut p = mr_testing::running(p);
    mr_parts::set_size(&mut p, SIZE).map_err(|e| vec![Failed::running(e)])?;
    for _ in 0..RUNS {
        p.run_stored().map_err(|f| vec![Failed::running(f.to_string())])?;
    }
    Ok(place)
}

/// Why a swap did not compile or run: the text, and the kind of the refusal where it is one.
#[derive(Debug)]
struct Failed {
    why: Option<Why>,
    text: String,
}

impl Failed {
    /// A failure of the run, no refusal.
    fn running(text: impl Into<String>) -> Failed {
        Failed { why: None, text: text.into() }
    }
}

/// The texts of `e`, joined.
fn said(e: &[Failed]) -> String {
    e.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join("; ")
}

/// Why a swap may not compile in its place: the way does not fit (it lacks code for its back
/// end, carries a type with no stored form across back ends, a state its node cannot
/// rebuild there), or what it needs cannot be reached here; by the refusal's kind, not its
/// words.
fn lacking(e: &Failed) -> bool {
    e.why.is_some_and(|w| w == Why::Unreachable || w.unfit())
}

/// A refusal is classed unreachable or unfit by its kind alone: one of such a kind in any words is
/// lacking, one saying "cannot be opened" or "has no `wgsl` code" of no such kind is not.
#[test]
fn a_refusal_is_unreachable_or_unfit_by_its_kind_not_its_words() {
    assert!(lacking(&Failed { why: Some(Why::Unreachable), text: "planted: anything at all".into() }));
    assert!(lacking(&Failed { why: Some(Why::Unfit), text: "planted: anything at all".into() }));
    assert!(!lacking(&Failed::running("planted: the device cannot be opened")));
    assert!(!lacking(&Failed::running("n.f: runs on `gpu` and has no `wgsl` code")));
}

/// What the swaps gave, each at each of its placements.
#[derive(Default, Debug)]
struct Tally {
    /// Swaps that ran.
    ran: usize,
    /// Swaps that lack only code for their place, or a part or device there.
    lacking: usize,
    /// Why those did not run.
    refusals: std::collections::BTreeSet<String>,
    /// What failed.
    failed: Vec<String>,
}

impl Tally {
    /// Whether something was shown: a swap ran, or failed.
    fn shows(&self) -> bool {
        self.ran + self.failed.len() > 0
    }
    /// Adds what `of` gave.
    fn add(&mut self, of: Tally) {
        self.ran += of.ran;
        self.lacking += of.lacking;
        self.refusals.extend(of.refusals);
        self.failed.extend(of.failed);
    }
}

/// The swaps of node `q` in its type's context, or where nothing of it is shown there in the
/// first of the others `held` that shows it: what they gave, and the pipelines tried, the last
/// the one showing it if any did.
fn node_swaps<'a>(lib: &Library, held: &[Holder<'a>], q: &mr_core::meta::MadeNode) -> (Tally, Vec<&'a str>) {
    let (mut all, mut tried) = (Tally::default(), vec![]);
    for h in held {
        let mut t = Tally::default();
        instance_swaps(lib, *h, q, &mut t);
        tried.push(h.0);
        if t.shows() {
            return (t, tried);
        }
        all.add(t);
    }
    (all, tried)
}

/// The line naming node `name`, shown in none of the pipelines `tried`, with why (`t`).
fn nowhere(name: &str, tried: &[&str], t: &Tally) -> String {
    let why = t.refusals.iter().map(|r| format!("\n  {r}")).collect::<String>();
    format!("{name}: shown in no shipped pipeline (tried: {}){why}", tried.join(", "))
}

/// Every swap of `lib`'s nodes of each node type `pipelines` hold ([`node_swaps`]),
/// where the pipeline places the node instance and at every other placement the node's code offers;
/// and the nodes shown nowhere, each with why ([`nowhere`]).
fn swaps(lib: &Library, pipelines: &[(String, BuiltPipeline)]) -> (Tally, Vec<String>) {
    let _keep = mr_core::Keep::new();
    let made = lib.made();
    let (mut t, mut unshown) = (Tally::default(), vec![]);
    for (ty, held) in holders(&made, pipelines) {
        let mut of = Tally::default();
        for q in standing(&made, ty) {
            let (one, tried) = node_swaps(lib, &held, q);
            if !one.shows() {
                unshown.push(nowhere(q.name, &tried, &one));
            }
            of.add(one);
        }
        t.failed.extend(stranded(ty, &held.iter().map(|h| h.0).collect::<Vec<_>>(), &of));
        t.add(of);
    }
    (t, unshown)
}

/// A failure naming the type and the pipelines holding it when every swap of `ty` lacks code for
/// its place (`t`, the swaps tried) in all of them: its swaps are shown nowhere.
fn stranded(ty: &str, held: &[&str], t: &Tally) -> Option<String> {
    if t.lacking == 0 || t.shows() {
        return None;
    }
    let pipelines = held.iter().map(|g| format!("`{g}`")).collect::<Vec<_>>().join(", ");
    Some(format!("node type `{ty}`: every swap lacks code for its place in each pipeline holding the type ({pipelines}): none is shown anywhere"))
}

/// The swaps of node instance `at` of `g` (named `file`) by node `q` into `t`.
fn instance_swaps(lib: &Library, (file, g, at): Holder, q: &mr_core::meta::MadeNode, t: &mut Tally) {
    let mut seen = vec![];
    one(lib, (file, g, at), q, t, &mut seen);
    for place in mr_core::scoring::placements(lib, &q.node) {
        if !seen.contains(&place.shown) {
            one(lib, (file, &placed(g, at, &place), at), q, t, &mut seen);
        }
    }
}

/// One swap at the placement `g` gives node instance `at`, unless it ran there already (`seen`, the
/// placements it ran at).
fn one(lib: &Library, (file, g, at): Holder, q: &mr_core::meta::MadeNode, t: &mut Tally, seen: &mut Vec<String>) {
    let id = &g.instances[at].id;
    match runs(&swapped(g, at, (q.name, &q.node)), lib, id) {
        Ok(place) if seen.contains(&place) => {}
        Ok(place) => {
            seen.push(place);
            t.ran += 1;
        }
        Err(e) if e.iter().all(lacking) => {
            t.lacking += 1;
            t.refusals.insert(format!("{file}: {}", said(&e)));
        }
        Err(e) => t.failed.push(format!("{file}: node instance `{id}` as `{}` placed {:?} {:?}: {}", q.name, g.instances[at].unit, g.instances[at].api, said(&e))),
    }
}

/// Where nodes are swapped in: the shipped pipelines, first with their worlds handed in, which show
/// a world from their first run, then as they are, holding the nodes of the world and the day too.
fn contexts() -> Vec<(String, BuiltPipeline)> {
    [mr_testing::shipped(), mr_testing::shipped()].concat()
}

/// Every swap into the shipped pipelines compiles where it has code, and runs; the nodes
/// shown nowhere are printed.
#[test]
fn every_node_of_a_node_instances_type_stands_in_its_place() {
    let lib = mr_parts::library();
    let pipelines = contexts();
    let n = holders(&lib.made(), &pipelines).len();
    let (t, unshown) = swaps(&lib, &pipelines);
    println!("{n} node types: {} ran, {} lacking code for their place", t.ran, t.lacking);
    println!("{} nodes shown in no shipped pipeline:\n{}", unshown.len(), unshown.join("\n"));
    assert!(t.failed.is_empty(), "{:#?}", t.failed);
    assert!(t.ran > 0, "{t:?}");
}

/// A node lacking an optional input that a pipeline binds for another node of its type
/// stands there with that edge left out: it is the pipeline without it, and runs; an edge into an
/// input its type does not name is refused, naming it. The pipeline is this test's own: a
/// node instance of a planted node, a library's one with an optional input more, its type naming
/// it.
#[test]
fn a_node_without_an_optional_input_stands_there_without_its_edge() {
    let _keep = mr_core::Keep::new();
    let mut lib = mr_parts::library();
    let plain = lib.node("primary").expect("in the library");
    let made = plain.clone();
    let more = move || {
        let mut c = made.clone();
        let view = c.inputs.iter().find(|i| i.name == "view").expect("a view").clone();
        c.inputs.push(mr_core::Port { name: "planted_view", ..view }.optional());
        c
    };
    lib.nodes_mut().push((Planted::PlantedMore.name(), mr_core::node_maker(more)));
    mr_testing::retyped(&mut lib, "query_hits", || mr_testing::naming("query_hits", "planted_view", "view"));
    let bound = mr_testing::built(|s| {
        let view = s.input("camera data").named("view");
        let cam = s.add(ViewCamera::PinholeCamera).named("cam");
        cam.view(view);
        let store = s.add(ChangesVolume::DenseGrid).named("store");
        store.changes(s.input("world").named("world"));
        let walk = s.add(VolumeQuery::Dda).named("walk");
        walk.volume(store.volume);
        let hits = s.add(Planted::PlantedMore).named("hits");
        hits.read(In::camera, cam.camera);
        hits.read(In::query, walk.query);
        hits.read(In::view, view);
        hits.read(In::planted_view, view);
        let reach = s.add(ViewReaches::FarthestSeen).named("view_reach");
        hits.read(In::view_reach, reach.view_reach);
        s.output(hits.out(Out::hits)).named("hits");
    });
    let bound = mr_testing::holding(&bound, &lib, mr_testing::tests_world());
    let k = bound.edges.iter().position(|e| e.to.port == "planted_view").expect("the edge");
    // The node having the input takes the edge.
    assert_eq!(mr_core::meta::taken(&bound, &lib).0.edges, bound.edges);
    runs(&bound, &lib, "hits").unwrap_or_else(|e| panic!("{}", said(&e)));
    let at = bound.instances.iter().position(|n| n.id == "hits").expect("the node instance");
    let g = swapped(&bound, at, ("primary", &plain));
    let mut without = g.clone();
    without.edges.remove(k);
    let (left, of) = mr_core::meta::taken(&g, &lib);
    assert!(left.edges == without.edges && !of.contains(&k), "{left}");
    runs(&g, &lib, "hits").unwrap_or_else(|e| panic!("{}", said(&e)));
    let mut misspelt = g.clone();
    misspelt.edges[k].to.port = "planted_port".into();
    let e = runs(&misspelt, &lib, "hits").expect_err("no input of that name");
    assert!(e.iter().any(|e| e.why == Some(Why::Unknown) && e.text.contains("`planted_port`")), "{e:?}");
}

/// A type whose context pipeline moved to one where all its swaps lack code, as they do in every
/// other holding it, fails, naming the type and the pipelines.
#[test]
fn a_type_whose_swaps_all_lack_code_in_every_pipeline_fails() {
    let lib = mr_parts::library();
    let made = lib.made();
    let pipelines = contexts();
    let (ty, held) = holders(&made, &pipelines).into_iter().next().expect("a type");
    let (file, g, at) = held[0];
    let mut small = g.clone();
    small.instances = vec![g.instances[at].clone()];
    small.edges.clear();
    let moved = vec![(file.to_string(), g.clone()), ("planted_small".to_string(), small)];
    let (_, now) = holders(&made, &moved).into_iter().find(|(t, _)| *t == ty).unwrap();
    let now: Vec<&str> = now.iter().map(|h| h.0).collect();
    assert_eq!(now, ["planted_small", file]);
    let lacking = Tally { lacking: 3, ..Tally::default() };
    let said = stranded(ty, &now, &lacking).expect("a failure");
    assert!(said.contains(ty) && said.contains("planted_small") && said.contains(file), "{said}");
    // Not when something ran, nor when nothing lacked.
    assert!(stranded(ty, &now, &Tally { lacking: 3, ran: 1, ..Tally::default() }).is_none());
    assert!(stranded(ty, &now, &Tally::default()).is_none());
}

/// The swaps of node `name` alone, as the whole run's test makes them, and the line said of
/// them.
fn one_node(lib: &Library, pipelines: &[(String, BuiltPipeline)], name: &str) -> (Tally, String) {
    let _keep = mr_core::Keep::new();
    let made = lib.made();
    let q = made.part(name).unwrap_or_else(|| panic!("`{name}` is no node"));
    let ty = made.type_name(q);
    let held = holders(&made, pipelines).into_iter().find(|(t, _)| Some(*t) == ty).map_or(vec![], |h| h.1);
    if held.is_empty() || !standing(&made, ty.unwrap()).any(|p| p.name == name) {
        let why = if held.is_empty() { "none holds its type" } else { "a generator, put in no node's place" };
        return (Tally::default(), format!("shown in no shipped pipeline: {why}"));
    }
    let (t, tried) = node_swaps(lib, &held, q);
    if !t.shows() {
        let said = nowhere(name, &tried, &t).replace("\n ", ";");
        return (t, said);
    }
    let (file, g, at) = held[tried.len() - 1];
    let said = format!(
        "in the place of node instance `{}` of {file}; {} ran, {} lacking code for their place, {} failed",
        g.instances[at].id,
        t.ran,
        t.lacking,
        t.failed.len()
    );
    (t, said)
}

/// The swaps of the one node `MR_CHECK_NODE` names (`scripts/check.py node NAME`;
/// the whole run's test above swaps every one).
#[test]
#[ignore = "run by `scripts/check.py node NAME`"]
fn one_node_stands_in_its_place() {
    let name = std::env::var("MR_CHECK_NODE").expect("MR_CHECK_NODE names a node");
    let (t, said) = one_node(&mr_parts::library(), &contexts(), &name);
    println!("one node: {said}");
    assert!(t.failed.is_empty(), "{name}: {:#?}", t.failed);
}

/// Planted: two pipelines holding one type, the producer of the smaller (its type's context) not
/// giving a part one technique of the type reads, another technique reading none. The first is
/// shown in the larger pipeline, by the whole run and alone; without the larger it is named, with
/// the part and the pipeline, and nothing fails.
#[test]
fn a_node_its_types_context_cannot_show_is_shown_in_another_pipeline() {
    let _keep = mr_core::Keep::new();
    let lib = mr_parts::library();
    let made = lib.made();
    // A technique of a shipped pipeline reading a part of an input only with a feature, so running
    // without it, and the node giving it: (pipeline, reader, its input, the part, giver, its
    // output).
    // The first that opens here: what is shown needs no device.
    let (g, at, input, part, from, output) = contexts()
        .into_iter()
        .filter(|(_, g)| mr_testing::compiled(g, &lib, Options::default()).is_some())
        .find_map(|(_, g)| {
            let found = g.edges.iter().find_map(|e| {
                let instance = |id: &str| g.instances.iter().position(|n| n.id == id);
                let (at, from) = (instance(&e.to.instance)?, instance(&e.from.instance)?);
                let reader = made.part(&g.instances[at].node).filter(|p| p.meaning == Some(Meaning::Compared))?;
                let input = reader.node.inputs.iter().position(|p| p.name == e.to.port)?;
                let giver = made.part(&g.instances[from].node)?;
                let output = giver.node.outputs.iter().position(|p| p.name == e.from.port)?;
                // One the giver makes itself, not one it carries on from an input.
                let gives = &giver.node.outputs[output].gives;
                let part = reader.node.inputs[input].reads.iter().find(|(p, with)| with.is_some() && gives.contains(p))?.0;
                Some((at, input, part, from, output))
            })?;
            Some((g, found.0, found.1, found.2, found.3, found.4))
        })
        .expect("a technique reading a part with a feature");
    let (reader, giver) = (g.instances[at].node.clone(), g.instances[from].node.clone());
    let mut wants = lib.node(&reader).unwrap();
    wants.inputs[input] = wants.inputs[input].clone().reads(part);
    let mut bare = lib.node(&giver).unwrap();
    bare.outputs[output].gives.retain(|p| *p != part);
    let mut planted = lib.clone();
    planted.nodes_mut().push(("planted_wants", mr_core::node_maker(move || wants.clone())));
    planted.nodes_mut().push(("planted_bare", mr_core::node_maker(move || bare.clone())));
    let mut small = g.clone();
    small.instances[from].node = "planted_bare".into();
    // One node more, read by nothing.
    let mut large = g.clone();
    large.instances.push(mr_core::pipeline::InstanceSpec { id: "planted_more".into(), ..g.instances[at].clone() });
    for e in g.edges.iter().filter(|e| e.to.instance == g.instances[at].id) {
        let mut e = e.clone();
        e.to.instance = "planted_more".into();
        large.edges.push(e);
    }
    let pipelines = [("large".to_string(), large), ("small".to_string(), small)];
    let made = planted.made();
    let ty = made.type_name(made.part(&reader).unwrap()).unwrap();
    let (_, held) = holders(&made, &pipelines).into_iter().find(|(t, _)| *t == ty).unwrap();
    assert_eq!(held.iter().map(|h| h.0).collect::<Vec<_>>(), ["small", "large"]);
    // The other technique is shown in the context, this one is not, only lacking there.
    let (t, tried) = node_swaps(&planted, &held[..1], made.part(&reader).unwrap());
    assert!(t.ran > 0 && tried == ["small"], "{t:#?}");
    let q = made.part("planted_wants").unwrap();
    let (t, tried) = node_swaps(&planted, &held[..1], q);
    assert!(!t.shows() && t.lacking > 0 && tried == ["small"], "{t:?}");
    let (t, tried) = node_swaps(&planted, &held, q);
    assert!(t.ran > 0 && t.failed.is_empty() && tried == ["small", "large"], "{t:?}");
    let (t, said) = one_node(&planted, &pipelines, "planted_wants");
    assert!(t.ran > 0 && said.contains("of large;"), "{said}");
    // Without the larger pipeline: named with why, nothing failed.
    let (t, said) = one_node(&planted, &pipelines[1..], "planted_wants");
    println!("{said}");
    assert!(t.failed.is_empty() && said.starts_with("planted_wants: shown in no shipped pipeline (tried: small)") && said.contains(part), "{said}");
}

/// A node failing at every call.
struct Failing;

impl DynInstance for Failing {
    fn call(&mut self, _: usize, _: &mut Io) {
        panic!("planted: it fails");
    }
}

/// Planted: a technique failing where it runs, with no code but its own node's, its node placed
/// on a device it has no code for: the pipeline's own placement only lacks code, yet the swaps
/// try the placement it offers and find it.
#[test]
fn a_technique_that_fails_is_found_at_a_placement_its_pipeline_does_not_give() {
    let lib = mr_parts::library();
    let made = lib.made();
    // A technique with code for the host and for a device, its functions run where its node is and
    // not in its readers, in a pipeline all of whose nodes run on the host: that, its node, and
    // that placement.
    let hosted = |n: &mr_core::pipeline::InstanceSpec| made.part(&n.node).is_some_and(|p| mr_core::scoring::placements(&lib, &p.node).iter().any(|p| p.unit.is_none()));
    let called = |c: &Node| c.functions.iter().all(|f| f.domain != mr_core::Domain::Open);
    let on_both = |g: &BuiltPipeline, at: usize| {
        let p = made.part(&g.instances[at].node).filter(|p| p.meaning == Some(Meaning::Compared) && !p.node.inputs.is_empty() && called(&p.node))?;
        let (device, host): (Vec<Place>, Vec<Place>) = mr_core::scoring::placements(&lib, &p.node).into_iter().partition(|p| p.unit.is_some());
        device.into_iter().next().filter(|_| !host.is_empty())
    };
    let (file, g, at) = contexts()
        .into_iter()
        .filter(|(_, g)| g.instances.iter().all(hosted))
        .find_map(|(f, g)| (0..g.instances.len()).find_map(|at| Some((f.clone(), placed(&g, at, &on_both(&g, at)?), at))))
        .expect("a technique with code for both");
    let name = g.instances[at].node.clone();
    let mut planted = lib.clone();
    let c = lib.node(&name).unwrap();
    let failing = move || Node { new: mr_core::instance_maker(|_| Box::new(Failing)), code: vec![], ..c.clone() };
    mr_testing::remade(&mut planted, &name, mr_core::node_maker(failing));
    let made = planted.made();
    let _keep = mr_core::Keep::new();
    let (t, _) = node_swaps(&planted, &[(&file, &g, at)], made.part(&name).unwrap());
    assert!(t.lacking > 0 && t.ran == 0, "its own placement lacks code: {t:?}");
    assert!(t.failed.iter().any(|f| f.contains(&format!("as `{name}`"))), "{t:?}");
}
