//! What the crates' tests share: the library with what checks its parts ([`library`]), the shapes
//! planted ([`planting`]), the shipped renderers' pipelines, a pipeline's runs at a size. A library of its
//! own beside the parts', which the code built at run time may call too.
//!
//! What checks a part lies beside it and is found there (`build.rs`); its text is of the parts'
//! crate, so what that crate has stands here by its name too.

// Not by its file's name, which is an edge type's too: a path through it would read as naming that.
#[path = "contract.rs"]
pub mod kinds;
pub use mr_seeded::{Scratch, shared_dir};
pub mod around;
pub mod divided;
pub mod drawn;
pub mod exact;
pub mod holders;
pub mod hosted;
pub mod losing;
pub mod numbered;
// The library's own text over a list of its own: every node, the probes among them.
#[path = "../../mr-parts/src/parts.rs"]
pub mod parts;
pub mod plain;
pub mod planted;
pub mod ports;
pub mod recorded;
pub mod running;
pub mod scaled;

use std::collections::BTreeSet;

use mr_core::pipeline::{AppliesTo as _, BuildsIn as _};
use mr_core::compile::{Output, Shared};
use mr_core::scoring::Bench;
use mr_core::pipeline::{
    EdgeSpec, End, GateSpec, GroupSpec, INPUT_PORT, Input, InputSpec, NodeInstance, InstanceSpec, PLACE, Part,
    Placed, Settings, Pipeline, Timing, Unit,
};
use mr_core::{
    Backend, Buf, Failure, BuiltPipeline, InputValue, Invalid, Library, Options, OutputRole,
    CompiledPipeline, compile::StoredOutput, Why,
};
use mr_parts::{Fed, Feeder, image::Image};
pub use running::{Running, SettledShot};

#[allow(unused_imports)]
use mr_parts::*;

include!(concat!(env!("OUT_DIR"), "/checking.rs"));
// What the tests beside a probe say of it, whose crate it is else.
#[cfg(test)]
use crate as checks;

/// The library with what checks its parts: their known answers, the cases of their own, what feeds
/// each edge type, and the probes among its nodes.
pub fn library() -> Bench {
    static CODE: std::sync::OnceLock<std::sync::Arc<mr_core::far::Code>> = std::sync::OnceLock::new();
    let on = mr_parts::library().with_code(CODE.get_or_init(|| std::sync::Arc::new(code())).clone());
    checked(on.into())
}

/// [`mr_parts::typed`], of the probes too.
pub fn typed(library: &Library, node: &str) -> Option<mr_core::pipeline::Typed> {
    parts::typed(node, &mr_core::meta::type_of(library, &library.node(node)?)?.1)
}

/// A test procedure, as its JSON states it: one of a node type (`nodes/TYPE/tests/`), or one every type
/// shares (at the root of `nodes/`), which those of the types call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Procedure {
    /// Its path in the library, without the extension.
    pub at: &'static str,
    /// What it does.
    pub does: &'static str,
    /// What it judges: a node against its reference, or either alone.
    pub judges: &'static str,
    /// The gate it runs in.
    pub gate: &'static str,
    /// The nodes whose JSON names it: none of a shared one.
    pub of: &'static [&'static str],
}

mr_core::roles! {
    in { camera, changes, direct, hits, lights, materials, query, share, side, sky, surface, view, volume }
    out { out, camera, colour, direct, hits, query, share, side, surface, volume }
}

/// The pipelines the tests state for themselves, beside the shipped ones: [`plain`].
fn own() -> [mr_parts::Written; 1] {
    use mr_core::pipeline::Build;
    [mr_parts::Written { name: "plain", text: include_str!("plain.rs"), pipeline: |s| plain::Renderer.build(s) }]
}

/// The shipped renderer (`mr_parts::all_pipelines`) `name`, or the one of the tests' own of that
/// name ([`own`]); also said as its pipeline's file (`NAME.rs`): what code calls one whose bare
/// name is a part's too, which only that part may say.
pub fn pipeline_code(name: &str) -> mr_parts::Written {
    let name = name.strip_suffix(".rs").unwrap_or(name);
    let own = own().into_iter().find(|p| p.name == name);
    own.or_else(|| mr_parts::pipeline(name)).unwrap_or_else(|| panic!("no renderer, shipped or the tests' own, is named {name}"))
}

/// The pipelines of the shipped renderers, by name, in its order.
pub fn shipped() -> Vec<(String, BuiltPipeline)> {
    mr_parts::pipelines().iter().map(|p| (p.name.to_string(), pipeline(p.name))).collect()
}

/// [`shipped`], and after them the runs `set` says ([`pipeline`]: `NAME SETTING...`), each by
/// those words.
pub fn shipped_and(set: &[&str]) -> Vec<(String, BuiltPipeline)> {
    let mut all = shipped();
    all.extend(set.iter().map(|s| (s.to_string(), pipeline(s))));
    all
}

/// Whether `g`, made with the features its views request ([`mr_core::members::Through`]), has
/// a node reading the part `part` (its last word, at any depth: `pictures` of
/// `materials.pictures`) or a port of the stored type of that name.
pub fn reads_part(lib: &Library, g: &BuiltPipeline, part: &str) -> bool {
    let Ok(mr_core::members::AsCompiled { pipeline: g, library: lib }) = mr_core::members::through(g, lib, mr_core::members::Through::Features) else { return false };
    let lib = &lib;
    let ty = mr_core::input::stored_type(lib, part).ok().map(|p| p.ty);
    g.edges.iter().any(|e| {
        let Some(n) = g.instances.iter().find(|n| n.id == e.to.instance) else { return false };
        let Some(c) = mr_core::parts::node(lib, &g, n) else { return false };
        c.inputs.iter().filter(|p| p.name == e.to.port).any(|p| {
            Some(p.ty) == ty || p.reads.iter().any(|r| r.0.rsplit('.').next() == Some(part))
        })
    })
}

/// The pipeline `pipeline_code` builds, as a renderer's pipeline's code does ([`Pipeline`]): how a
/// test states its pipeline.
pub fn built(pipeline_code: impl FnOnce(&Pipeline)) -> BuiltPipeline {
    let s = Pipeline::default();
    pipeline_code(&s);
    held(s.built().unwrap_or_else(|e| panic!("{e}")))
}

/// The nodes each holding one value for all who ask it.
const HOLDERS: &[&str] = &["least_light", "farthest_seen", "farthest_shadow", "farthest_media"];

/// `g`, each input nobody connects that asks a value such a node holds ([`HOLDERS`]) fed from one
/// instance of it, named as its output: a test's pipeline states one only where it is about it.
fn held(mut g: BuiltPipeline) -> BuiltPipeline {
    let lib = mr_parts::library();
    for holder in HOLDERS {
        let given = lib.node(holder).expect("a holder of the library").outputs.remove(0);
        let asks = |n: &InstanceSpec| lib.node(&n.node)?.inputs.into_iter().find(|i| i.typed() == given.typed()).map(|i| End { instance: n.id.clone(), port: i.name.into() });
        let open: Vec<End> = g.instances.iter().filter_map(asks).filter(|to| !g.edges.iter().any(|e| e.to == *to)).collect();
        if open.is_empty() {
            continue;
        }
        if !g.instances.iter().any(|n| n.id == given.name) {
            g.instances.push(instance_of(given.name, holder));
        }
        g.edges.extend(open.iter().map(|to| link(&format!("{}.{}", given.name, given.name), &format!("{}.{}", to.instance, to.port))));
    }
    g
}

/// [`built`], a knob's value also given as the name of one of its modes, as `lib`'s nodes
/// declare them.
pub fn built_in(lib: &Library, pipeline_code: impl FnOnce(&Pipeline)) -> BuiltPipeline {
    let s = Pipeline::default();
    pipeline_code(&s);
    held(s.built_in(lib).unwrap_or_else(|e| panic!("{e}")))
}

/// `instance` put in `unit`, where there is one.
pub fn placed<'s, P: Placed<'s>>(instance: P, unit: Option<Unit<'s>>) -> P {
    P::over(match unit {
        Some(k) => instance.instance().within(k),
        None => instance.instance(),
    })
}

/// Puts the nodes of `g` that `which` picks in a unit `gpu` of the device `gpu`, added to it
/// where it has none, as the settings `INSTANCE.place=gpu` put them ([`Settings`]).
pub fn on_gpu(g: &mut BuiltPipeline, which: impl Fn(&mr_core::pipeline::InstanceSpec) -> bool) {
    let words: Vec<String> = g.instances.iter().filter(|n| which(n)).map(|n| format!("{}.{PLACE}=gpu", n.id)).collect();
    let settings = Settings::parse(words.iter().map(String::as_str)).expect("settings of node instances by name");
    settings.apply(g, &library(), &[]).unwrap_or_else(|e| panic!("{e}"));
}

/// Puts on the device every node instance of `g` whose node has code for one ([`on_gpu`]); the
/// others, which could not run there, stay.
pub fn all_on_gpu(g: &mut BuiltPipeline) {
    let lib = library();
    let native = |api: &str| lib.apis().iter().any(|(n, d)| *n == api && d.facts.native);
    on_gpu(g, |n| lib.node(&n.node).is_some_and(|c| c.code.iter().any(|(api, _)| !native(api))));
}

/// The shipped node type `name`, naming a role `more` of an input too, of the edge type of its
/// `like`: what a test's own node of it may have.
pub fn naming(name: &str, more: &'static str, like: &str) -> mr_core::NodeType {
    let lib = mr_parts::library();
    let mut ty = lib.types().iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no node type `{name}`")).1();
    let edge = ty.input_edge(like).unwrap_or_else(|| panic!("`{name}` names no input `{like}`"));
    ty.input_roles.push(mr_core::InputOf::new(more, edge));
    ty
}

/// Puts `make` in the place of the node `name` of `lib`.
pub fn remade(lib: &mut Library, name: &str, make: mr_core::MakeNode) {
    lib.nodes_mut().iter_mut().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no node `{name}`")).1 = make;
}

/// Puts `make` in the place of the node type `name` of `lib`.
pub fn retyped(lib: &mut Library, name: &str, make: mr_core::MakeNodeType) {
    lib.types_mut().iter_mut().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no node type `{name}`")).1 = make;
}

/// The node instance `id` of `node` as a pipeline holds one, no knob set, in the default unit.
pub fn instance_of(id: &str, node: &str) -> InstanceSpec {
    InstanceSpec { id: id.into(), node: node.into(), knobs: vec![], unit: None, api: None, on: vec![], by: None, of: None, choices: vec![], places: Default::default() }
}

/// The edge `from -> to` ([`end`]) as a pipeline holds one, unmarked.
pub fn link(from: &str, to: &str) -> EdgeSpec {
    let (from, to) = (end(from), end(to));
    EdgeSpec { from, to, timing: Default::default(), gates: vec![], observe: None, places: Default::default() }
}

/// The input node `name` of type `ty` as a pipeline holds one, given `fields`.
pub fn input_instance(name: &str, ty: &str, fields: &[(&str, f64)]) -> InputSpec {
    InputSpec { name: name.into(), ty: ty.into(), fields: values(fields), knobs: vec![], places: Default::default() }
}

/// The group `name` of type `ty` as a pipeline holds one, given `members` by name, each an
/// [`end`].
pub fn group_of(name: &str, ty: &str, members: &[(&str, &str)]) -> GroupSpec {
    let members = members.iter().map(|(m, from)| (m.to_string(), end(from))).collect();
    GroupSpec { name: name.into(), ty: ty.into(), members, places: Default::default() }
}

/// A gate as a pipeline holds one, its `knobs` set.
pub fn gated(knobs: &[(&str, f64)]) -> GateSpec {
    GateSpec { knobs: values(knobs), ..Default::default() }
}

fn values(set: &[(&str, f64)]) -> Vec<(String, f64)> {
    set.iter().map(|(n, v)| (n.to_string(), *v)).collect()
}

/// A pipeline stated as its data, so also one no pipeline's code can state: `instances`
/// ([`instance_of`]) and
/// `edges` ([`link`]), then `more` done to it.
pub fn wired(instances: &[(&str, &str)], edges: &[(&str, &str)], more: impl FnOnce(&mut BuiltPipeline)) -> BuiltPipeline {
    let instances = instances.iter().map(|(id, node)| instance_of(id, node)).collect();
    let edges = edges.iter().map(|(from, to)| link(from, to)).collect();
    let mut g = BuiltPipeline { instances, edges, ..BuiltPipeline::default() };
    more(&mut g);
    g
}

/// The stages of a spine, wired: `cam` sees from `view`, `store` holds the world `cells`,
/// `walk` casts `prim`'s rays through it and `shade` colours their hits, shown as `image`; what it
/// asks beside the sky is the caller's to wire (its materials and lights, or [`lit`]).
pub fn spine<'s>(
    s: &'s Pipeline, view: Input<'s>, cells: Input<'s>,
    (cam, store, walk, prim, shade): (impl Placed<'s>, impl Placed<'s>, impl Placed<'s>, impl Placed<'s>, impl Placed<'s>),
) {
    let (cam, store, walk, prim, shade) = (cam.instance(), store.instance(), walk.instance(), prim.instance(), shade.instance());
    cam.read(In::view, view);
    store.read(In::changes, cells);
    walk.read(In::volume, store.out(Out::volume));
    prim.read(In::camera, cam.out(Out::camera));
    prim.read(In::query, walk.out(Out::query));
    prim.read(In::view, view);
    shade.read(In::hits, prim.out(Out::hits));
    shade.read(In::sky, cells);
    shade.read(In::view, view);
    s.output(shade.out(Out::colour)).named("image");
}

/// Adds to `s` who says the colour of a surface, the light the world's lights bring straight there and
/// that of its side, as `parts` say them (node instances `surface`, `direct` and `side` in `unit`) of
/// the materials, the sky and the lights of `world`, and hands them to each of `askers`. The share of
/// each light is the caller's to hand to `direct` ([`shared`]).
pub fn lit<'s>(
    s: &'s Pipeline, parts: (impl Part, impl Part, impl Part), unit: Option<Unit<'s>>, view: Input<'s>,
    world: (Input<'s>, mr_core::pipeline::Output<'s>, mr_core::pipeline::Output<'s>), askers: &[NodeInstance<'s>],
) -> [NodeInstance<'s>; 3] {
    let (materials, sky, lights) = world;
    let surface = placed(s.add(parts.0).instance().named("surface"), unit);
    let direct = placed(s.add(parts.1).instance().named("direct"), unit);
    let side = placed(s.add(parts.2).instance().named("side"), unit);
    surface.read(In::materials, materials);
    direct.read(In::lights, lights.clone());
    side.read(In::sky, sky);
    side.read(In::lights, lights);
    for instance in [surface, direct, side] {
        instance.read(In::view, view);
    }
    for asker in askers {
        asker.read(In::surface, surface.out(Out::surface));
        asker.read(In::direct, direct.out(Out::direct));
        asker.read(In::side, side.out(Out::side));
    }
    [surface, direct, side]
}

/// Hands `asker`, who sums the lights' light, the share of each of `lights` seen from a point, as `node`
/// (a node instance `share` in `unit`) finds them for the hits of `prim` among what `walk` answers.
pub fn shared<'s>(
    s: &'s Pipeline, node: impl Part, unit: Option<Unit<'s>>, view: Input<'s>, lights: impl Into<mr_core::pipeline::Output<'s>>,
    (cam, walk, prim, asker): (impl Placed<'s>, impl Placed<'s>, impl Placed<'s>, impl Placed<'s>),
) -> NodeInstance<'s> {
    let (cam, walk, prim, asker) = (cam.instance(), walk.instance(), prim.instance(), asker.instance());
    let share = placed(s.add(node).instance().named("share"), unit);
    share.read(In::hits, prim.out(Out::hits));
    share.read(In::view, view);
    share.read(In::camera, cam.out(Out::camera));
    share.read(In::lights, lights);
    share.read(In::query, walk.out(Out::query));
    asker.read(In::share, share.out(Out::share));
    share
}

/// The node instance `id` of `g`, to change.
pub fn instance_mut<'g>(g: &'g mut BuiltPipeline, id: &str) -> &'g mut InstanceSpec {
    g.instances.iter_mut().find(|n| n.id == id).unwrap_or_else(|| panic!("no node instance {id}"))
}

/// Gives the input node `input` of `g` the field `field` at `value`, or takes it away (`None`).
pub fn set_field(g: &mut BuiltPipeline, input: &str, field: &str, value: Option<f64>) {
    let found = g.inputs.iter_mut().find(|i| i.name == input);
    let fields = &mut found.unwrap_or_else(|| panic!("no input node {input}")).fields;
    fields.retain(|f| f.0 != field);
    fields.extend(value.map(|v| (field.to_string(), v)));
}

/// `g`, of `lib`, the knob `knob` of the system itself ([`mr_core::of_system`]) off at its views;
/// where it has no view, given one nothing reads, which has it as any.
pub fn without(g: &BuiltPipeline, lib: &Library, knob: &str) -> BuiltPipeline {
    let types = mr_core::input::stored_types(lib);
    let views: Vec<&String> = types.iter().filter(|(_, p)| p.parts.as_ref().is_some_and(|p| !p.stated.is_empty())).map(|t| &t.0).collect();
    let mut out = g.clone();
    if !out.inputs.iter().any(|i| views.contains(&&i.ty)) {
        out.inputs.push(input_instance("the asking view", views.first().expect("a type of views"), &[]));
    }
    for i in out.inputs.iter_mut().filter(|i| views.contains(&&i.ty)) {
        i.fields.retain(|f| f.0 != knob);
        i.fields.push((knob.into(), 0.0));
    }
    out
}

/// The end `at` of a pipeline: `instance.port`, or an input node or a group by its name alone.
pub fn end(at: &str) -> End {
    let (instance, port) = at.split_once('.').unwrap_or((at, INPUT_PORT));
    End { instance: instance.into(), port: port.into() }
}

/// Gives `g` (a shipped renderer's, say) the output `name`, showing `at` ([`end`]).
pub fn show(g: &mut BuiltPipeline, name: &str, at: &str) {
    g.outputs.push((name.into(), end(at)));
}

/// The edge `from -> to` ([`end`]) of `g`, to mark or change.
pub fn edge_mut<'g>(g: &'g mut BuiltPipeline, from: &str, to: &str) -> &'g mut EdgeSpec {
    let (a, b) = (end(from), end(to));
    let found = g.edges.iter_mut().find(|e| e.from == a && e.to == b);
    found.unwrap_or_else(|| panic!("no edge {from} -> {to}"))
}

/// The pipeline of the renderer `name` ([`pipeline_code`]); said `NAME SETTING...` (as the editor's
/// `open` takes it), given those settings ([`Settings`]), its views asking for what the tests' world uses
/// and it supports where they say nothing ([`asking`]).
/// Where it holds a world of its own and `name` sets nothing at that, the world is the tests'.
pub fn pipeline(name: &str) -> BuiltPipeline {
    let sets = |id: &str| name.split_whitespace().skip(1).any(|s| s.split(['.', '=']).next() == Some(id));
    let mut g = unasked(name);
    let made = made_by(&g, &world_makers());
    g.instances.iter_mut().filter(|n| made.contains(&n.id) && !sets(&n.id)).for_each(|n| {
        n.node = tests_world().into();
        n.knobs.clear();
    });
    asking(&g, &world_uses()).0
}

/// The nodes making a world that may be handed in too: by the names both have.
fn world_makers() -> Vec<&'static str> {
    mr_parts::worlds().into_iter().map(|w| w.0).collect()
}

/// The node instances of `g` of one of `nodes`.
fn made_by(g: &BuiltPipeline, nodes: &[&str]) -> Vec<String> {
    g.instances.iter().filter(|n| nodes.contains(&n.node.as_str())).map(|n| n.id.clone()).collect()
}

/// [`pipeline`] as its pipeline and the settings say it, nothing asked for beyond.
pub fn unasked(name: &str) -> BuiltPipeline {
    let mut words = name.split_whitespace();
    let at = words.next().unwrap_or_else(|| panic!("no renderer named in `{name}`"));
    let settings = Settings::parse(words).unwrap_or_else(|e| panic!("{name}: {e}"));
    pipeline_code(at).built_with(&settings).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The features the tests' world uses, at its default settings.
pub fn world_uses() -> BTreeSet<&'static str> {
    let world = mr_parts::worlds().into_iter().find(|w| w.0 == tests_world());
    world.expect("listed").1.features(&[])
}

/// `g` with every feature its views say nothing of said: asked for (1) where `uses` holds it and
/// every output it concerns supports it, else not (0); and the features `uses` holds that some
/// output lacks. (Whoever runs a pipeline asks for all its world uses and is refused where one is
/// lacking, [`Feeder::asked`]: a test of many pipelines under one world leaves those out.)
pub fn asking(g: &BuiltPipeline, uses: &BTreeSet<&'static str>) -> (BuiltPipeline, Vec<&'static str>) {
    let lib = library();
    let (_, outputs) = mr_core::features::apply(g, &lib).unwrap_or_else(|e| panic!("{}", mr_core::compile::said(&e)));
    let lacks = |f: &str| outputs.iter().any(|o| o.unsupported.contains(&f)) || !outputs.iter().any(|o| o.supported.contains(&f));
    let mut made = g.clone();
    for i in &mut made.inputs {
        let parts = mr_core::input::stored_type(&lib, &i.ty).ok().and_then(|p| p.parts);
        for &f in parts.map_or(&[][..], |p| p.stated) {
            if !i.fields.iter().any(|g| g.0 == f) {
                i.fields.push((f.into(), f64::from(u8::from(uses.contains(f) && !lacks(f)))));
            }
        }
    }
    (made, uses.iter().copied().filter(|f| lacks(f)).collect())
}

/// The world the tests feed: a small one of a floor, pillars, a ball and an overhang, at its
/// default settings.
pub fn tests_world() -> &'static str {
    "test_world"
}

/// The world whose textures differ from face to face of a material (every other world maps a
/// material's faces all to one texture, made by a rule from its colour): the world of known
/// pictures the tests of textures look at.
pub fn pictured_by_side() -> &'static str {
    "textured"
}

/// The node instance making the world of a pipeline, shipped or a test's.
pub const WORLD: &str = "world";

/// `compiled`, run by a test ([`Running`]).
pub fn running(compiled: CompiledPipeline) -> Running {
    Running::of(compiled)
}

/// `g`, the world it holds changing `edits` cells with each of its values, one at each run of a
/// deterministic schedule ([`Running::going_on`]).
pub fn going_on(g: &BuiltPipeline, edits: f64) -> BuiltPipeline {
    knobbed(g, &[(WORLD, "edits", edits), (WORLD, "every", 0.001)])
}

/// `g`, of `lib`, its world made by the node `maker` alone: each node instance making one is of that
/// node, no knob set, and each input of the world's type such an instance, of the same name, every
/// reader given the part of a world it reads; a view asks for what it says alone. So a test states
/// a pipeline by the world alone, not by its parts.
pub fn holding(g: &BuiltPipeline, lib: &Library, maker: &str) -> BuiltPipeline {
    let mut g = g.clone();
    let made = made_by(&g, &world_makers());
    for n in g.instances.iter_mut().filter(|n| made.contains(&n.id)) {
        (n.node, n.knobs) = (maker.into(), vec![]);
    }
    let inputs: Vec<String> = g.inputs.iter().filter(|i| i.ty == "world").map(|i| i.name.clone()).collect();
    let whole = |from: &End| from.port == INPUT_PORT && (made.contains(&from.instance) || inputs.contains(&from.instance));
    let world = mr_core::input::stored_type(lib, "world").expect("a type of the library");
    let of_a_part: Vec<(&str, String)> = world.parts.iter().flat_map(|p| p.parts.iter().enumerate().map(|(k, m)| (m.name, world.member(k).category_name()))).collect();
    let part = |to: &End| {
        let node = g.instances.iter().find(|n| n.id == to.instance).and_then(|n| lib.node(&n.node)).unwrap_or_else(|| panic!("no node reads at `{to}`"));
        let port = node.inputs.into_iter().find(|p| p.name == to.port).unwrap_or_else(|| panic!("no input `{to}`"));
        // One of a part's own type reads all of it.
        let own = || of_a_part.iter().find(|m| m.1 == port.category_name()).map(|m| m.0);
        let part = port.reads.first().map(|r| r.0).or_else(own).unwrap_or_else(|| panic!("`{to}` reads no part of a world"));
        if part == "volume" { "cells" } else { part.rsplit('.').next().expect("a name") }
    };
    let parts: Vec<Option<&str>> = g.edges.iter().map(|e| whole(&e.from).then(|| part(&e.to))).collect();
    for (e, part) in g.edges.iter_mut().zip(parts) {
        e.from.port = part.map_or_else(|| e.from.port.clone(), String::from);
    }
    g.inputs.retain(|i| i.ty != "world");
    g.instances.extend(inputs.iter().map(|w| instance_of(w, maker)));
    unasking(&mut g, lib);
    g
}

/// Says in the views of `g`, of `lib`, that every feature they say nothing of is not requested: what
/// the world made uses would else be asked for, and refused where the pipeline lacks it.
fn unasking(g: &mut BuiltPipeline, lib: &Library) {
    for i in &mut g.inputs {
        let parts = mr_core::input::stored_type(lib, &i.ty).ok().and_then(|p| p.parts);
        for &f in parts.map_or(&[][..], |p| p.stated) {
            if !i.fields.iter().any(|g| g.0 == f) {
                i.fields.push((f.into(), 0.0));
            }
        }
    }
}

/// The name of the node [`planting`] adds.
const PLANTED: &str = "planted_world";

/// `g`, its world made by a node of its own making `world`, which `lib` is given ([`holding`]).
pub fn planting(g: &BuiltPipeline, lib: &mut Library, world: mr_parts::World) -> BuiltPipeline {
    lib.nodes_mut().push((PLANTED, mr_core::node_maker(move || mr_core::Node::from(world.clone()))));
    holding(g, lib, PLANTED)
}

/// `g`, what its node instance gives at `from` (`world.cells`, `day.lights`) an input named `name`
/// instead, whose values the test sets by hand: a part of a world.
pub fn by_hand(g: &BuiltPipeline, from: &str, name: &str) -> BuiltPipeline {
    let (mut g, from) = (g.clone(), end(from));
    let part = if from.port == "cells" { "volume" } else { &from.port };
    let members = world_members();
    let (_, port) = members.into_iter().find(|m| m.0.rsplit('.').next() == Some(part)).unwrap_or_else(|| panic!("no part of a world is at `{from}`"));
    g.inputs.push(input_instance(name, &port.category_name(), &[]));
    let read: Vec<_> = g.edges.iter_mut().filter(|e| e.from == from).map(|e| e.from = end(name)).collect();
    assert!(!read.is_empty(), "nobody reads `{from}`");
    g
}

/// What the name of an input of [`by_parts`] begins with; the part's name follows.
const PART: &str = "world_";
/// The input of the world's cells in a pipeline of [`by_parts`].
pub const CELLS: &str = "world_cells";

/// `g`, each part of its world an input the test gives values ([`Running::by_parts`], [`by_hand`]),
/// named `world_PART`, in place of the nodes making the world and its day.
pub fn by_parts(g: &BuiltPipeline) -> BuiltPipeline {
    let mut making = made_by(g, &world_makers());
    making.extend(g.edges.iter().filter(|e| making.contains(&e.from.instance) && e.from.port == "lights" && e.to.port == "lights")
        .filter(|e| g.edges.iter().any(|f| f.from.instance == e.to.instance && f.from.port == "lights")).map(|e| e.to.instance.clone()).collect::<Vec<_>>());
    let mut out = g.clone();
    out.edges.retain(|e| !making.contains(&e.to.instance));
    let given: BTreeSet<(String, String)> = out.edges.iter().filter(|e| making.contains(&e.from.instance)).map(|e| (e.from.to_string(), e.from.port.clone())).collect();
    out = given.iter().fold(out, |g, (from, part)| by_hand(&g, from, &format!("{PART}{part}")));
    out.instances.retain(|n| !making.contains(&n.id));
    out
}

/// What makes the values of the part of the tests' world given at the input `name` of [`by_parts`],
/// `edits` cells changing with each.
pub fn values_of(name: &str, edits: f64) -> mr_parts::Feed {
    let part = name.strip_prefix(PART).expect("a part of the world");
    let (_, world) = mr_parts::worlds().into_iter().find(|w| w.0 == tests_world()).expect("listed");
    let mut values = world.defaults();
    values[world.settings.iter().position(|s| s.name == "edits").expect("its cells change")] = edits;
    let part = if part == "cells" { "volume" } else { part };
    let (_, _, new) = world.members().into_iter().find(|m| m.0.rsplit('.').next() == Some(part)).expect("a part it holds");
    new(&values)
}

/// Every part of a world: its path, its port.
fn world_members() -> Vec<(String, mr_core::Port)> {
    let all = mr_parts::worlds().into_iter().flat_map(|w| w.1.members()).map(|m| (m.0, m.1));
    all.collect()
}

/// Sets the value of the input `name` of `p`.
pub fn give(p: &mut CompiledPipeline, name: &str, words: Vec<u32>) {
    let element = p.input_element(name).unwrap_or_else(|e| panic!("{e}: {:?}", p.inputs())).clone();
    p.set_input(name, &element, words).unwrap_or_else(|e| panic!("{e}"));
}

/// The world `name` of the library, its values given by `feed` where it says any.
pub fn world_of(name: &str, feed: Option<fn(&str) -> Option<mr_parts::NewFeed>>) -> mr_parts::World {
    let (_, world) = mr_parts::worlds().into_iter().find(|w| w.0 == name).unwrap_or_else(|| panic!("no world `{name}`"));
    mr_parts::World { feed: feed.unwrap_or(world.feed), ..world }
}

/// The first value of the part of the tests' world at the path `part` (`volume`,
/// `materials.colours`), at the world's defaults: what a test gives an input of [`by_hand`].
pub fn part_of_the_world(part: &str) -> Vec<u32> {
    let world = world_of(tests_world(), None);
    let part = (world.feed)(part).unwrap_or_else(|| panic!("the tests' world holds no `{part}`"));
    part(&world.defaults())()
}

/// The feeder of the tests' world (at its default settings) for `inputs` (name, type).
pub fn feeder(inputs: &[(String, String)]) -> Feeder {
    Feeder::of_world(inputs, tests_world()).unwrap_or_else(|e| panic!("{e}"))
}

/// `pipeline_code` fed the tests' world at its default settings.
pub fn fed(pipeline_code: CompiledPipeline) -> Fed {
    Fed::with(pipeline_code, tests_world()).unwrap_or_else(|e| panic!("{e}"))
}

/// The first run of `p` made of everything it holds
/// ([`CompiledPipeline::settled_values`]): what a node makes of a world comes over an asynchronous
/// edge, so a run not waiting for it may show the world without it.
pub fn first_settled(p: &mut impl Runs) -> Vec<Output> {
    p.settled().unwrap_or_else(|e| panic!("{e}"))
}

/// Whether edge `k` of `g` carries what may cross asynchronously alone, as a world does: marked
/// late or synchronous it is refused, which is asserted here.
pub fn only_asynchronous(lib: &Library, g: &BuiltPipeline, k: usize) -> bool {
    let to = &g.edges[k].to;
    let port = g.instances.iter().find(|n| n.id == to.instance).and_then(|n| lib.node(&n.node));
    let port = port.and_then(|c| c.inputs.into_iter().find(|p| p.name == to.port));
    let only = port.and_then(|p| p.modes).is_some_and(|m| !m.takes(false));
    for (timing, mark) in [(Timing::Late, "late"), (Timing::InRun { fuse: None, said: true }, "synchronous")].into_iter().filter(|_| only) {
        let mut marked = g.clone();
        marked.edges[k].timing = timing;
        let edge = format!("{} -> {}", g.edges[k].from, to);
        let refused = CompiledPipeline::refused(&marked, lib, Options::default());
        assert!(refused.iter().any(|e| e.why == Why::TypeMismatch && e.reason.contains(mark)), "{edge} marked {mark}: {refused:?}");
    }
    only
}

/// Whether edge `k` of `g` may be marked late: not one that may cross asynchronously alone
/// ([`only_asynchronous`]), nor one of open functions whose type states no empty value, as a number
/// one node instance holds for all who ask it: it never changes, so what a run before held of it
/// says nothing, and before the first run there is none. Marked late that is refused, which is
/// asserted here.
pub fn may_be_late(lib: &Library, g: &BuiltPipeline, k: usize) -> bool {
    if only_asynchronous(lib, g, k) {
        return false;
    }
    let to = &g.edges[k].to;
    let node = g.instances.iter().find(|n| n.id == to.instance).and_then(|n| lib.node(&n.node));
    let port = node.and_then(|c| c.inputs.into_iter().find(|p| p.name == to.port));
    let without = port.is_some_and(|p| p.stored_form().is_none() && !p.has_members() && p.empty.is_none());
    if without {
        let mut marked = g.clone();
        marked.edges[k].timing = Timing::Late;
        let refused = CompiledPipeline::refused(&marked, lib, Options::default());
        assert!(refused.iter().any(|e| e.why == Why::TypeMismatch && e.reason.contains("empty value")), "{} -> {to} late: {refused:?}", g.edges[k].from);
    }
    !without
}

/// `g` showing, in its first run, its world before any value of it: what the readers of the
/// changes `world` gives make of them is read late.
pub fn before_its_world(g: &BuiltPipeline, world: &str) -> BuiltPipeline {
    let mut late = g.clone();
    let takes = |instance: &str| g.edges.iter().any(|e| e.from.instance == world && e.to.instance == instance && e.to.port.starts_with("changes"));
    late.edges.iter_mut().filter(|e| takes(&e.from.instance)).for_each(|e| e.timing = Timing::Late);
    late
}

/// A pipeline a test asks for runs, its world in the first: a [`Running`], or a bare
/// [`CompiledPipeline`], each of whose runs is waited for.
pub trait Runs {
    /// The pipeline.
    fn compiled(&mut self) -> &mut CompiledPipeline;
    /// One run.
    fn outputs(&mut self) -> Result<Vec<Output>, Failure>;
    /// One run made of all it holds, whatever the pace of its sections
    /// ([`CompiledPipeline::settled_values`]).
    fn settled(&mut self) -> Result<Vec<Output>, Failure>;
    /// One run's words of every output.
    fn stored(&mut self) -> Result<Vec<StoredOutput>, Failure>;
}

impl Runs for Fed {
    fn compiled(&mut self) -> &mut CompiledPipeline {
        &mut self.compiled
    }
    fn outputs(&mut self) -> Result<Vec<Output>, Failure> {
        self.run_once()
    }
    fn settled(&mut self) -> Result<Vec<Output>, Failure> {
        self.run_settled()
    }
    fn stored(&mut self) -> Result<Vec<StoredOutput>, Failure> {
        self.run_stored()
    }
}

/// One run of `p` at the image size `s` (its size inputs set first): every output.
pub fn outputs_at(p: &mut impl Runs, s: [u32; 2]) -> Result<Vec<Output>, Failure> {
    // A failed pipeline refuses inputs; its run says why.
    let _ = mr_parts::set_size(p.compiled(), s);
    p.outputs()
}

/// One run of `p` at the image size `s` (its size inputs set first): the outputs an observer
/// shows, as images.
pub fn run_at(p: &mut impl Runs, s: [u32; 2]) -> Result<Vec<(String, Image)>, Failure> {
    outputs_at(p, s).map(|o| mr_parts::images(&o, Some(s)))
}

/// [`outputs_at`], settled ([`Runs::settled`]).
pub fn settled_at(p: &mut impl Runs, s: [u32; 2]) -> Result<Vec<Output>, Failure> {
    let _ = mr_parts::set_size(p.compiled(), s);
    p.settled()
}

/// [`run`], settled ([`Runs::settled`]).
pub fn settled_run(p: &mut impl Runs, s: [u32; 2]) -> Result<Vec<(String, Image)>, Failure> {
    settled_at(p, s).map(|o| mr_parts::images(&o, Some(s)))
}

/// One run of `p` at the image size `s` (its size inputs set first): every output's words.
pub fn run_stored(p: &mut impl Runs, s: [u32; 2]) -> Result<Vec<StoredOutput>, Failure> {
    let _ = mr_parts::set_size(p.compiled(), s);
    p.stored()
}

/// [`run_stored`], settled ([`Running::settled_stored`]).
pub fn settled_stored(p: &mut Running, s: [u32; 2]) -> Result<Vec<StoredOutput>, Failure> {
    let _ = mr_parts::set_size(p.compiled(), s);
    p.settled_stored()
}

/// The image size `s` given to the camera data of pipeline `g`, and the whole world to its world
/// inputs at their default settings, as a pipeline's code compiled anew is given first.
pub fn sized(g: &BuiltPipeline, s: [u32; 2]) -> Vec<InputValue> {
    // An input of a type of members is fed as the members its readers read, as compiled.
    let mut all = mr_parts::sized(g, s).unwrap();
    all.extend(feeder(&mr_parts::inputs_of(g)).values(&[]));
    all
}

/// The memory `shared` names, opened by its API's back end on the first device this process
/// reaches, as another pipeline would.
pub fn opened(shared: &Shared) -> Result<Opened, String> {
    let library = mr_parts::library();
    let (_, api) = library.apis().iter().find(|(n, _)| *n == shared.api).expect("an API of the library");
    let device = (api.reaches)().first().expect("a device").device;
    let backend = (api.open)(device)?;
    let buffer = backend.open_shared(shared)?;
    Ok(Opened { backend, buffer, words: shared.words })
}

/// Shared memory opened here ([`opened`]).
pub struct Opened {
    backend: Box<dyn Backend>,
    buffer: Buf,
    words: usize,
}

impl Opened {
    /// The words it holds now, read back.
    pub fn words(&self) -> Vec<u32> {
        self.backend.download(&self.buffer, self.words)
    }
}

/// Whether every reason a pipeline failed to compile is a device that cannot be opened here: the
/// pipeline is not wrong, the machine lacks what it asks.
pub fn unopened(e: &[Invalid]) -> bool {
    mr_core::compile::unreachable(e)
}

/// `g` compiled with `lib` and `options`; `None` where its devices cannot be opened here.
pub fn compiled(g: &BuiltPipeline, lib: &Library, options: Options) -> Option<Result<CompiledPipeline, Vec<Invalid>>> {
    match CompiledPipeline::compile_with(g, lib, options) {
        Err(e) if unopened(&e) => None,
        made => Some(made),
    }
}

/// `g` compiled with `lib` and `options`; `None` where its devices cannot be opened here, a
/// panic with the reasons and the pipeline where it is refused.
pub fn made(g: &BuiltPipeline, lib: &Library, options: Options) -> Option<CompiledPipeline> {
    compiled(g, lib, options).map(|m| m.unwrap_or_else(|e| panic!("{}\n{g}", mr_core::compile::said(&e))))
}

/// Each of `pipelines` (by name) compiled and run three times, the world it holds changing every
/// run: whether it ran (else its devices cannot be opened here), or what failed: a
/// run, or an output missing or holding nothing.
pub fn run_changing(pipelines: &[(String, BuiltPipeline)]) -> Vec<Result<bool, String>> {
    const RUNS: usize = 3;
    let _keep = mr_core::Keep::new();
    let lib = library();
    mr_core::scoring::each_at_once(pipelines, |(name, g)| -> Result<bool, String> {
        let changes = g.instances.iter().any(|n| n.id == WORLD);
        let changing = if changes { going_on(g, 24.0) } else { g.clone() };
        let Some(made) = compiled(&changing, &lib, Options { deterministic: changes, ..Options::default() }) else {
            println!("{name}: its devices cannot be opened here");
            return Ok(false);
        };
        let made = made.map_err(|e| format!("{name}: {}", mr_core::compile::said(&e)))?;
        let mut p = if changes { Running::going_on(made) } else { running(made) };
        for f in 0..RUNS {
            let out = run_stored(&mut p, [64, 40]).map_err(|e| format!("{name}, run {f}: {e}"))?;
            if out.len() != g.outputs.len() || out.iter().any(|o| o.1.is_empty()) {
                return Err(format!("{name}, run {f}: an output is missing or holds nothing"));
            }
        }
        Ok(true)
    })
}

/// The pairs of `pipelines` (by name) that are one pipeline: the same node instances, by name and
/// node type, joined by the same edges with the same marks, whatever nodes run them, where, and
/// at what knobs and fields.
pub fn same_pipelines(pipelines: &[(String, BuiltPipeline)]) -> Vec<String> {
    let lib = library();
    let made = lib.made();
    let mut stands = std::collections::BTreeMap::new();
    let mut same = vec![];
    for (name, g) in pipelines {
        let of = |node: &str| made.part(node).and_then(|c| made.type_name(c)).unwrap_or_else(|| panic!("{name}: `{node}` is of no type"));
        let mut instances: Vec<(String, String)> = g.instances.iter().map(|n| (n.id.clone(), of(&n.node).to_string())).collect();
        instances.extend(g.inputs.iter().map(|i| (i.name.clone(), i.ty.clone())));
        instances.extend(g.groups.iter().map(|x| (x.name.clone(), x.ty.clone())));
        let mut edges: Vec<_> = g.edges.iter().map(|e| (e.from.to_string(), e.to.to_string(), Some((e.timing.word(), e.timing.fuse() == Some(false))))).collect();
        edges.extend(g.outputs.iter().map(|(name, from)| (from.to_string(), name.clone(), None)));
        edges.extend(g.groups.iter().flat_map(|x| x.members.iter().map(|(m, from)| (from.to_string(), format!("{}.{m}", x.name), None))));
        instances.sort();
        edges.sort();
        if let Some(other) = stands.insert((instances, edges), name) {
            same.push(format!("{other} and {name}"));
        }
    }
    same
}

/// Each output's words as `out` gives them, by name, in the collection the caller wants (a
/// map, or a list in the order given).
pub fn words<C: FromIterator<(String, Vec<u32>)>>(out: Vec<StoredOutput>) -> C {
    out.into_iter().map(|(n, w, _)| (n, w.to_vec())).collect()
}

/// Each output's words of one run of `p` ([`CompiledPipeline::next_stored`]), by name.
pub fn stored_words(p: &mut CompiledPipeline) -> std::collections::HashMap<String, Vec<u32>> {
    words(p.next_stored().unwrap_or_else(|f| panic!("{f}")))
}

/// Each output's words of one run of `p` ([`CompiledPipeline::next_values`]), sorted by name.
pub fn sorted_words(p: &mut CompiledPipeline) -> Vec<(String, Vec<u32>)> {
    let values = p.next_values().unwrap_or_else(|e| panic!("{e}"));
    let mut out: Vec<_> = values.into_iter().map(|o| (o.name, o.words.to_vec())).collect();
    out.sort();
    out
}

/// Whether nothing feeds node instance `instance`: it holds a value it is asked for.
pub fn holds(g: &BuiltPipeline, instance: &str) -> bool {
    !g.edges.iter().any(|e| e.to.instance == instance)
}

/// The nodes whose outputs feed `instance`, in the order of the pipeline's edges, each once, but
/// those holding a value alone ([`holds`]).
pub fn feeders<'a>(g: &'a BuiltPipeline, instance: &str) -> Vec<&'a mr_core::pipeline::InstanceSpec> {
    let mut found: Vec<&mr_core::pipeline::InstanceSpec> = Vec::new();
    for e in g.edges.iter().filter(|e| e.to.instance == instance) {
        if let Some(n) = g.instances.iter().find(|n| n.id == e.from.instance)
            && !holds(g, &n.id)
            && !found.iter().any(|f| f.id == n.id)
        {
            found.push(n);
        }
    }
    found
}

/// The node the pipeline's one output shows.
pub fn shown(g: &BuiltPipeline) -> &mr_core::pipeline::InstanceSpec {
    assert_eq!(g.outputs.len(), 1, "one output");
    g.instances.iter().find(|n| n.id == g.outputs[0].1.instance).expect("a node instance shown")
}

/// The rays of a spine-shaped pipeline: of the node instances the output is made of, the nearest
/// to it whose node is of the type giving a query's hits seen through a camera.
pub fn rays(g: &BuiltPipeline) -> &mr_core::pipeline::InstanceSpec {
    let lib = mr_parts::library();
    let casts = |n: &InstanceSpec| {
        let node = lib.node(&n.node)?;
        mr_core::meta::type_of(&lib, &node).filter(|(name, _)| *name == RAYS)
    };
    let mut at = vec![shown(g)];
    let mut next = 0;
    while let Some(&n) = at.get(next) {
        if casts(n).is_some() {
            return n;
        }
        let more: Vec<_> = feeders(g, &n.id).into_iter().filter(|f| at.iter().all(|a| a.id != f.id)).collect();
        at.extend(more);
        next += 1;
    }
    panic!("no rays below the node instance shown")
}

/// The node type of rays: a query's hits seen through a camera.
const RAYS: &str = "query_hits";

/// The walk of a spine-shaped pipeline: the rays' feeder that is itself fed by a node.
pub fn walk(g: &BuiltPipeline) -> &mr_core::pipeline::InstanceSpec {
    feeders(g, &rays(g).id)
        .into_iter()
        .find(|n| !feeders(g, &n.id).is_empty())
        .expect("a walk feeding the rays")
}

/// The unfed feeder (the camera) of a spine-shaped pipeline: the rays' feeder that nothing feeds.
pub fn unfed(g: &BuiltPipeline) -> &mr_core::pipeline::InstanceSpec {
    feeders(g, &rays(g).id)
        .into_iter()
        .find(|n| feeders(g, &n.id).is_empty())
        .expect("a camera feeding the rays")
}

/// The values other than its default a test sets knob `k` to: each mode other than its default;
/// a magnitude: twice its default, or 1.
pub fn other_values(k: &mr_core::KnobDecl) -> Vec<f64> {
    match k.modes {
        [] => vec![if k.default_value() == 0.0 { 1.0 } else { k.default_value() * 2.0 }],
        modes => modes.iter().map(|m| m.value).filter(|&v| v != k.default_value()).collect(),
    }
}

/// The storage of a spine-shaped pipeline: the feeder of the walk.
pub fn storage(g: &BuiltPipeline) -> &mr_core::pipeline::InstanceSpec {
    feeders(g, &walk(g).id).into_iter().next().expect("a storage feeding the walk")
}

/// Of the storages that may stand for the one of a spine-shaped pipeline (techniques of its node
/// type whose open functions run in every API of `apis`), the first offering its optional function
/// `function` and the first not: what a test of the choice the compiler makes needs, however
/// many there are.
pub fn storages_with_and_without(lib: &Library, g: &BuiltPipeline, function: &str, apis: &[&str]) -> [&'static str; 2] {
    let made = lib.made();
    let ty = made.type_name(made.part(&storage(g).node).expect("listed")).expect("typed");
    [true, false].map(|offered| {
        let fits = |p: &&mr_core::meta::MadeNode| {
            let c = &p.node;
            p.meaning == Some(mr_core::Meaning::Compared)
                && c.functions.iter().filter(|f| f.domain == mr_core::Domain::Open).all(|f| apis.iter().all(|a| f.apis.contains(a)))
                && c.outputs.iter().any(|o| o.offers.contains(&function)) == offered
        };
        made.of_type(ty).find(fits).unwrap_or_else(|| panic!("a storage, offering `{function}`: {offered}")).name
    })
}

/// The input of the type `ty` (the only one): found by its type where the type says it.
pub fn input_of<'a>(g: &'a BuiltPipeline, ty: &str) -> &'a str {
    let mut all = g.inputs.iter().filter(|i| i.ty == ty);
    let input = all.next().unwrap_or_else(|| panic!("an input of type `{ty}`"));
    assert!(all.next().is_none(), "one input of type `{ty}`");
    &input.name
}

/// The edge from a port of node instance `from` into one of node instance `to` (the only one
/// between them).
pub fn edge_between<'a>(g: &'a BuiltPipeline, from: &str, to: &str) -> &'a mr_core::pipeline::EdgeSpec {
    let mut all = g.edges.iter().filter(|e| e.from.instance == from && e.to.instance == to);
    let edge = all.next().unwrap_or_else(|| panic!("an edge from `{from}` to `{to}`"));
    assert!(all.next().is_none(), "one edge from `{from}` to `{to}`");
    edge
}

/// The `count` hits in `words`, a pipeline output's (which holds every part its type states), as
/// eight words each: t, the cell, the orientation and the material; the words of parts stated
/// after the orientation (a planted one) dropped.
pub fn hits8(words: &[u32], count: usize) -> Vec<[u32; 8]> {
    let stride = words.len() / count.max(1);
    let hit = |h: &[u32]| std::array::from_fn(|k| if k < 7 { h[k] } else { h[stride - 1] });
    words.chunks(stride).map(hit).collect()
}

/// Planted: technique `name` of `lib`, with code for an API that is not native, that code made not to
/// build (its native form sound): that API, the library planted and the library with it mended.
pub fn unbuildable(lib: &Bench, name: &str) -> (&'static str, Bench, Bench) {
    let native = |a: &str| lib.apis().iter().any(|(n, d)| *n == a && d.facts.native);
    let c = lib.node(name).expect("listed");
    let api = c.code.iter().map(|(a, _)| *a).find(|a| !native(a)).expect("code for an API not native");
    let mut broken = c.clone();
    for (a, code) in broken.code.iter_mut().filter(|(a, _)| *a == api) {
        *code = Box::leak(format!("{code}\nthis is not {a} code;\n").into_boxed_str());
    }
    (api, with(lib, name, broken), with(lib, name, c))
}

/// `lib` with node `name` replaced by `c`.
fn with(lib: &Bench, name: &str, c: mr_core::Node) -> Bench {
    let mut l = lib.clone();
    remade(&mut l, name, mr_core::node_maker(move || c.clone()));
    l
}

/// Planted: the library's first technique (compared with a reference) whose code for an API that
/// is not native chooses by a line `$if INPUT.NAME` outside any other choice, where one part of
/// the library with code there gives INPUT's type offering `NAME` and another gives it without:
/// the line after it made not to build ([`Branch`]).
pub fn unbuildable_branch(lib: &Library) -> Branch {
    let made = lib.made();
    let native = |a: &str| lib.apis().iter().any(|(n, d)| *n == a && d.facts.native);
    // The `$if` lines of `code` outside any other choice: (line, input, name).
    let choices = |code: &'static str| {
        let mut depth = 0usize;
        let mut found = vec![];
        for (i, line) in code.lines().enumerate() {
            let t = line.trim();
            if depth == 0
                && let Some((input, name)) = t.strip_prefix("$if ").and_then(|c| c.trim().split_once('.'))
            {
                found.push((i, input, name));
            }
            if ["$if ", "$with ", "$holds "].iter().any(|m| t.starts_with(m)) {
                depth += 1;
            } else if t == "$end" {
                depth = depth.saturating_sub(1);
            }
        }
        found
    };
    made.parts
        .iter()
        .filter(|p| p.meaning == Some(mr_core::Meaning::Compared))
        .find_map(|p| {
            let c = &p.node;
            let (api, code) = c.code.iter().copied().find(|(a, _)| !native(a))?;
            choices(code).into_iter().find_map(|(line, input, name)| {
                let ty = c.inputs.iter().find(|i| i.name == input)?.ty;
                let gives = |q: &mr_core::meta::MadeNode, offering: bool| {
                    q.name != p.name
                        && lib.has_code(&q.node, api)
                        && q.node.outputs.iter().any(|o| o.ty == ty)
                        && q.node.outputs.iter().filter(|o| o.ty == ty).any(|o| o.offers.contains(&name)) == offering
                };
                let offering = made.parts.iter().find(|q| gives(q, true))?.name;
                let plain = made.parts.iter().find(|q| gives(q, false))?.name;
                let mut broken = c.clone();
                for (a, code) in broken.code.iter_mut().filter(|(a, _)| *a == api) {
                    let mut lines: Vec<String> = code.lines().map(String::from).collect();
                    lines.insert(line + 1, format!("this is not {a} code;"));
                    *code = Box::leak(lines.join("\n").into_boxed_str());
                }
                Some(Branch { name: p.name, api, ty, input, offered: name, offering, plain, broken, mended: c.clone() })
            })
        })
        .expect("a technique choosing its code by what a provider offers, and providers both ways")
}

/// What [`unbuildable_branch`] planted.
pub struct Branch {
    /// The technique's name.
    pub name: &'static str,
    /// The API whose code chooses.
    pub api: &'static str,
    /// The type of the input it chooses by.
    pub ty: std::any::TypeId,
    /// That input's name.
    pub input: &'static str,
    /// The name of the function it chooses by.
    pub offered: &'static str,
    /// A part giving that type offering the name the line asks.
    pub offering: &'static str,
    /// A part giving that type without offering it.
    pub plain: &'static str,
    /// The technique with the chosen branch made not to build.
    pub broken: mr_core::Node,
    /// The technique as it is.
    pub mended: mr_core::Node,
}

impl Branch {
    /// `lib` with the technique broken or mended, and of the parts giving the type only the
    /// two, made generators feeding its input, the one offering first or second.
    pub fn library(&self, lib: &Bench, broken: bool, offering_first: bool) -> Bench {
        let c = if broken { self.broken.clone() } else { self.mended.clone() };
        let order = if offering_first { [self.offering, self.plain] } else { [self.plain, self.offering] };
        let mut l = lib.clone();
        for input in c.inputs.iter().filter(|i| i.name == self.input) {
            l = l.feeding(input, &order);
        }
        l = with(&l, self.name, c);
        let ty = self.ty;
        l.nodes_mut().retain(|(n, m)| *n == self.offering || *n == self.plain || *n == self.name || !m().outputs.iter().any(|o| o.ty == ty));
        for (_, m) in l.nodes_mut().iter_mut().filter(|(n, _)| order.contains(n)) {
            let made = mr_core::Node { meta: &[("is", "generator")], tested: None, ..m() };
            *m = mr_core::node_maker(move || made.clone());
        }
        l
    }
}

/// `c`, its node where `stale` says, given its knobs (as a native node chooses its code by them),
/// giving each output of a function the value it gave at the call of it before (stale; at its
/// first call, that of a second call): wrong wherever what it reads changes between runs.
fn stale_where(c: &mr_core::Node, stale: impl Fn(&mr_core::Knobs) -> bool + Send + Sync + 'static) -> mr_core::Node {
    let (new, outputs) = (c.new.clone(), c.outputs.iter().map(mr_core::Port::role).collect::<Vec<_>>());
    let new = mr_core::instance_maker(move |k| {
        if !stale(k) {
            return new(k);
        }
        let mut last = std::collections::HashMap::new();
        let outputs = outputs.clone();
        around::around(new(k), move |inner, function, io| {
            inner.call(function, io);
            for &o in &outputs {
                let Some(now) = io.take_written(o) else { continue };
                let before = match last.insert((function, o), now) {
                    Some(before) => before,
                    // At its first call, a second call's value.
                    None => {
                        inner.call(function, io);
                        io.take_written(o).expect("given at the first call")
                    }
                };
                io.write_value(o, before);
            }
        })
    });
    mr_core::Node { new, ..c.clone() }
}

/// The APIs `c` is placed in that are native.
fn native_places(lib: &Library, c: &mr_core::Node) -> Vec<&'static str> {
    let native = |a: &str| lib.apis().iter().any(|(n, d)| *n == a && d.facts.native);
    mr_core::scoring::placements(lib, c).into_iter().map(|q| q.api).filter(|a| native(a)).collect()
}

/// Planted: the library's first technique (compared with a reference) placed in a native API
/// with an input that one part with code there gives offering a function and another gives
/// without: its node stale ([`stale_where`]) only where the input's provider offers it, the choice made as a
/// native node makes it ([`mr_core::Knobs::offers`]) ([`Branch`]; its API the native one).
pub fn stale_branch(lib: &Library) -> Branch {
    let made = lib.made();
    made.parts
        .iter()
        .filter(|p| p.meaning == Some(mr_core::Meaning::Compared))
        .find_map(|p| {
            let c = &p.node;
            let api = *native_places(lib, c).first()?;
            c.inputs.iter().find_map(|input| {
                // Only what the input uses is offered to it ([`mr_core::Knobs::offers`]).
                let used = |n: &&str| input.uses.iter().any(|(u, _)| u == n);
                let of_type = |q: &mr_core::meta::MadeNode| q.node.outputs.iter().filter(|o| o.ty == input.ty).flat_map(|o| o.offers.clone()).filter(used).collect::<Vec<_>>();
                let gives = |q: &&mr_core::meta::MadeNode| q.name != p.name && lib.has_code(&q.node, api) && q.node.outputs.iter().any(|o| o.ty == input.ty);
                let (offering, name) = made.parts.iter().filter(gives).find_map(|q| of_type(q).first().map(|&n| (q.name, n)))?;
                let plain = made.parts.iter().filter(gives).find(|q| !of_type(q).contains(&name))?.name;
                let from = input.role();
                let broken = stale_where(c, move |k| k.offers(from, name));
                Some(Branch { name: p.name, api, ty: input.ty, input: input.name, offered: name, offering, plain, broken, mended: c.clone() })
            })
        })
        .expect("a technique placed natively whose input is given by providers offering a function and not")
}

/// Planted: the library's first technique (compared with a reference, with inputs, giving values
/// and no function its readers call) placed in a native API with an output whose type states parts:
/// its node stale ([`stale_where`]) only where the value on that output does not hold the type's
/// first part, the choice made as a native node makes it ([`mr_core::Knobs::gives`]).
pub fn stale_unheld(lib: &Library) -> Unheld {
    let made = lib.made();
    made.parts
        .iter()
        .filter(|p| p.meaning == Some(mr_core::Meaning::Compared) && !p.node.inputs.is_empty())
        .filter(|p| p.node.functions.iter().all(|f| f.domain != mr_core::Domain::Open))
        .find_map(|p| {
            let c = &p.node;
            let api = *native_places(lib, c).first()?;
            let port = c.outputs.iter().find(|o| o.parts.as_ref().is_some_and(|t| !t.parts.is_empty()))?;
            let part = port.parts.as_ref()?.parts[0].name;
            let to = port.role();
            let broken = stale_where(c, move |k| !k.gives(to, part));
            Some(Unheld { name: p.name, api, output: port.name, part, broken, mended: c.clone() })
        })
        .expect("a technique placed natively with an output stating parts")
}

/// What [`stale_unheld`] planted.
pub struct Unheld {
    /// The technique's name.
    pub name: &'static str,
    /// The native API it is placed in.
    pub api: &'static str,
    /// The output whose parts it chooses by.
    pub output: &'static str,
    /// The part it chooses by.
    pub part: &'static str,
    /// The technique made stale where the output does not hold the part.
    pub broken: mr_core::Node,
    /// The technique as it is.
    pub mended: mr_core::Node,
}

impl Unheld {
    /// `lib` with the technique broken or mended.
    pub fn library(&self, lib: &Bench, broken: bool) -> Bench {
        with(lib, self.name, if broken { self.broken.clone() } else { self.mended.clone() })
    }
}

/// `lib` with technique `name` given one open function more, listing no API to run in, so its code
/// offers no placement (an open function runs where its callers do: no API has code for all of
/// them).
pub fn unplaceable(lib: &Bench, name: &str) -> Bench {
    let mut c = lib.node(name).expect("listed");
    c.functions.push(mr_core::FnDecl { pure: false, ..mr_core::FnDecl::new("planted_nowhere", mr_core::Domain::Open) });
    with(lib, name, c)
}

/// Planted: an API `unopenable` with the facts of the native API the system runs in and on its
/// device, which cannot be opened (`planted: no such device`): a node running in it alone,
/// left to the compiler, is refused for what cannot be reached here.
pub fn unopenable(lib: &Library) -> (&'static str, mr_core::ApiDecl) {
    let (_, native) = lib.system().expect("an API the system runs in").0;
    let decl = mr_core::ApiDecl {
        facts: mr_core::ApiFacts { fuses: false, ..native.facts },
        reaches: beside_the_system,
        open: mr_core::opener(|_| Err("planted: no such device".into())),
        cache: mr_core::Cache::None("it opens nothing"),
        forms: native.forms,
        combines: native.combines,
        misfit: native.misfit,
    };
    ("unopenable", decl)
}

/// Planted: an API `another` as native as the one the system runs in and on the same device, which
/// no node names.
pub fn another_native(lib: &Library) -> (&'static str, mr_core::ApiDecl) {
    struct Calls;
    impl Backend for Calls {
        fn call(&self, instance: &mut dyn mr_core::DynInstance, f: usize, io: &mut mr_core::Io) {
            instance.call(f, io);
        }
    }
    let (_, system) = lib.system().expect("an API the system runs in").0;
    let decl = mr_core::ApiDecl {
        facts: mr_core::ApiFacts { fuses: false, ..system.facts },
        reaches: beside_the_system,
        open: mr_core::opener(|_| Ok(Box::new(Calls))),
        cache: mr_core::Cache::None("it builds nothing"),
        forms: system.forms,
        combines: system.combines,
        misfit: system.misfit,
    };
    ("another", decl)
}

/// The device the system runs on, reached by an API it does not run in.
fn beside_the_system() -> Vec<mr_core::Reach> {
    static ON: std::sync::OnceLock<&str> = std::sync::OnceLock::new();
    let device = ON.get_or_init(|| mr_parts::library().system().expect("an API the system runs in").1);
    vec![mr_core::Reach { device, host: false }]
}

/// Node `make` with the code it has for API `from` as its code for `to` too.
fn alias(make: mr_core::MakeNode, from: &'static str, to: &'static str) -> mr_core::MakeNode {
    mr_core::node_maker(move || {
        let mut c = make();
        if let Some(&(_, x)) = c.code.iter().find(|(a, _)| *a == from) {
            c.code.push((to, x));
        }
        for f in &mut c.functions {
            if f.apis.contains(&from) {
                f.apis.push(to);
            }
        }
        for p in c.inputs.iter_mut().chain(&mut c.outputs) {
            alias_port(p, from, to);
        }
        c
    })
}

/// Port `p` with its code and stored form for API `from` given for `to` too; the variants of a
/// type stating parts ([`mr_core::Parts`]) alike.
fn alias_port(p: &mut mr_core::Port, from: &'static str, to: &'static str) {
    if let Some(&(_, x)) = p.code.iter().find(|(a, _)| *a == from) {
        p.code.push((to, x));
    }
    if let Some(stored) = &mut p.stored
        && let Some(t) = stored.types.iter().find(|t| t.api == from)
    {
        let mut types = stored.types.to_vec();
        types.push(mr_core::ApiType { api: to, ..*t });
        stored.types = Box::leak(types.into_boxed_slice());
    }
    if let Some(parts) = &mut p.parts {
        let variant = parts.variant.clone();
        parts.variant = mr_core::variant(move |held| {
            let mut p = variant(held);
            alias_port(&mut p, from, to);
            p
        });
    }
}

/// The library with its API of shader text given a second time under another name, every
/// part's code for the one being its code for the other: a device it reaches then has two
/// engines holding words. With the API's own name and that of the copy.
pub fn twice() -> (Library, &'static str, &'static str) {
    let mut lib = mr_parts::library();
    let from = planted::apis(&lib).1;
    let decl = lib.apis().iter().find(|(n, _)| *n == from).expect("listed").1.clone();
    let to: &'static str = Box::leak(format!("{from}-again").into_boxed_str());
    for c in lib.nodes_mut().iter_mut() {
        c.1 = alias(c.1.clone(), from, to);
    }
    lib.apis_mut().push((to, decl));
    (lib, from, to)
}

/// Faults, each a pipeline (of names no other has) with the kind and the place of every refusal of
/// it, are refused alone as they say, and all in one pipeline as each is alone: none hides another
/// or says more beside it. No code of any is made.
pub fn refused_beside_each_other(lib: &Library, faults: &[(BuiltPipeline, &[(Why, &str)])]) {
    let said = |g: &BuiltPipeline| -> Vec<Invalid> {
        let mut said = CompiledPipeline::refused(g, lib, Options::default());
        said.sort_by_key(ToString::to_string);
        said
    };
    let (mut alone, mut all) = (vec![], BuiltPipeline::default());
    for (g, stated) in faults {
        let own = said(g);
        let as_stated = own.len() == stated.len() && stated.iter().all(|s| own.iter().any(|e| e == s));
        assert!(as_stated, "{g}{stated:?}: {own:#?}");
        alone.extend(own);
        let BuiltPipeline { topology, inputs, instances, groups, edges, outputs, .. } = g.clone();
        all.topology.units.extend(topology.units);
        all.inputs.extend(inputs);
        all.instances.extend(instances);
        all.groups.extend(groups);
        all.edges.extend(edges);
        all.outputs.extend(outputs);
    }
    alone.sort_by_key(ToString::to_string);
    assert_eq!(said(&all), alone);
}

/// The edge type the node type planted by [`formless`] gives.
struct Formless;

/// Planted: a node type `planted_formless` giving [`Formless`], its form left as `Default` gives
/// it (empty), and a node `planted_unformed` of it, sound and naming no reference, beside
/// `lib`'s: the type's name, the node's, the library planted, and the library with the type's
/// form stated (a field `is` offering `reference`).
pub fn formless(lib: &Library) -> (&'static str, &'static str, Library, Library) {
    fn ty() -> mr_core::NodeType {
        mr_core::NodeType {
            doc: "planted",
            is: Some(std::any::TypeId::of::<Formless>()),
            outputs: vec![mr_core::OutputOf::new("out", mr_core::EdgeOf::of::<Formless>())],
            ..Default::default()
        }
    }
    fn stated() -> mr_core::NodeType {
        mr_core::NodeType { fields: &[mr_core::MetaField::IS_REFERENCE], ..ty() }
    }
    let native = planted::apis(lib).0;
    let node = || {
        let new = mr_core::instance_maker(|_| -> Box<dyn mr_core::DynInstance> { panic!("planted: never made") });
        let give = mr_core::FnDecl {
            writes: vec![Out::out.write(mr_core::Out::One)],
            apis: vec![native],
            ..mr_core::FnDecl::new("give", mr_core::Domain::Once)
        };
        let outputs = vec![mr_core::Port::of::<Formless>("out").modes(mr_core::asking::Modes::SYNCHRONOUS.or_other())];
        let c = mr_core::Node { outputs, functions: vec![give], doc: "planted", ..mr_core::Node::new(new) };
        mr_core::node_of::<Formless>(move || c.clone())
    };
    let with = |t: mr_core::MakeNodeType, c: mr_core::MakeNode| {
        let mut l = lib.clone();
        l.types_mut().push(("planted_formless", t));
        l.nodes_mut().push(("planted_unformed", c));
        l
    };
    ("planted_formless", "planted_unformed", with(ty, node()), with(stated, node()))
}

/// The pipeline `g` with a node instance `post` of `node` of `lib` behind its first output: its
/// carried input from that output, each other input from the pipeline's input of its type; its
/// output the pipeline's, under the same name.
pub fn behind_the_output(lib: &Library, g: &BuiltPipeline, node: &str) -> BuiltPipeline {
    let c = lib.node(node).unwrap();
    let out = &c.outputs[0];
    let mut made = g.clone();
    let (name, shown) = g.outputs[0].clone();
    made.instances.push(instance_of("post", node));
    let mut feed = |from: End, port: &str| {
        let mut edge = link("post", &format!("post.{port}"));
        edge.from = from;
        made.edges.push(edge);
    };
    feed(shown, out.carries[0]);
    for i in c.inputs.iter().filter(|i| i.name != out.carries[0]) {
        let from = g.inputs.iter().find(|x| x.ty.starts_with(&i.category_name())).unwrap();
        feed(end(&from.name), i.name);
    }
    made.outputs = vec![(name, end(&format!("post.{}", out.name)))];
    made
}

/// The difference `g` on its devices is allowed from itself on others, in rounding steps: the
/// largest bound its nodes state ([`mr_core::Loss::bound_on`], at any value) for the device
/// each node instance runs on (its unit's devices, else the CPU); 0, exact, where none states one.
pub fn rounding_bound(lib: &Library, g: &BuiltPipeline) -> u64 {
    let devices = |n: &mr_core::pipeline::InstanceSpec| -> Vec<&str> {
        match &n.unit {
            Some(k) => g.topology.unit(k).map_or(vec![], |u| u.devices.iter().map(String::as_str).collect()),
            None => vec!["cpu"],
        }
    };
    let bound = |n: &mr_core::pipeline::InstanceSpec| {
        let loss = lib.node(&n.node)?.loss;
        devices(n).into_iter().filter_map(|d| loss.bound_on(d)).max()
    };
    g.instances.iter().filter_map(bound).max().unwrap_or(0)
}

/// The back end of the API the system runs in, opened where it does, if that builds functions
/// together (native code from sources); or why there is none.
pub fn fusing_backend(lib: &mr_core::Library) -> Result<Box<dyn mr_core::Backend>, String> {
    let ((_, decl), on) = lib.system().filter(|(a, _)| a.1.facts.fuses).ok_or("the system runs in no API that fuses")?;
    (decl.open)(on)
}

/// `g` with each `(instance, knob, value)` set: a knob of the node of that id, else a field of the
/// input node of that name; one naming neither is left out.
pub fn knobbed(g: &BuiltPipeline, knobs: &[(&str, &str, f64)]) -> BuiltPipeline {
    let mut g = g.clone();
    for &(instance, knob, value) in knobs {
        if let Some(n) = g.instances.iter_mut().find(|n| n.id == instance) {
            n.knobs.push((knob.into(), value));
        } else if let Some(i) = g.inputs.iter_mut().find(|i| i.name == instance) {
            i.fields.push((knob.into(), value));
        }
    }
    g
}

/// `count` runs of the output `image` of `g` at the image size `s`, each `(instance, knob, value)` of
/// `settings` set first; with `edits` of its world set, each run after the first is of the world
/// changed by so many cells more. `None` where a device `g` needs cannot be opened.
pub fn images(g: &BuiltPipeline, settings: &[(&str, &str, f64)], s: [u32; 2], count: usize) -> Option<Vec<Image>> {
    let edits = settings.iter().find(|k| (k.0, k.1) == (WORLD, "edits")).map(|k| k.2);
    let g = edits.map_or_else(|| knobbed(g, settings), |edits| going_on(&knobbed(g, settings), edits));
    let options = Options { deterministic: edits.is_some(), ..Options::default() };
    let p = match CompiledPipeline::compile_with(&g, &library(), options) {
        Ok(p) => p,
        Err(e) if unopened(&e) => {
            eprintln!("SKIPPED: {e:?}");
            return None;
        }
        Err(e) => panic!("{e:?}"),
    };
    let mut p = if edits.is_some() { Running::going_on(p) } else { running(p) };
    Some((0..count).map(|_| run_at(&mut p, s).unwrap().into_iter().find(|(n, _)| n == "image").unwrap().1).collect())
}

/// Values that must arrive together, for a test whose outputs are of no type of members:
/// outputs in no group are made apart, each at its own pace
/// ([`mr_core::CompiledPipeline::next_values`]).
struct Together;

/// The name of the type [`together`] adds.
pub const TOGETHER: &str = "outputs together";

/// `g` with its outputs made one group, read by one output `o`, so they arrive together, as
/// output `o.NAME` each (the members named as the outputs were); and `lib` holding its type
/// `outputs together` (one per library: its members those outputs, each of the type its output
/// shows), stated by a node `together` reading it, never made.
pub fn together(g: &mut BuiltPipeline, lib: &mut Library) {
    use mr_core::{Category, Parts, Port, TypePart};
    let port = |e: &End| -> Port {
        if let Some(i) = g.inputs.iter().find(|i| i.name == e.instance) {
            return mr_core::input::stored_type(lib, &i.ty).unwrap_or_else(|e| panic!("{e}"));
        }
        let instance = g.instances.iter().find(|n| n.id == e.instance).unwrap_or_else(|| panic!("no node instance `{}`", e.instance));
        let c = lib.node(&instance.node).unwrap_or_else(|| panic!("no node `{}`", instance.node));
        c.outputs.into_iter().find(|p| p.name == e.port).unwrap_or_else(|| panic!("no output `{e}`"))
    };
    let ports: Vec<Port> = g.outputs.iter().map(|(_, e)| Port { name: "", ..port(e) }).collect();
    let parts: Vec<TypePart> = g.outputs.iter().map(|(n, _)| TypePart { name: n.clone().leak(), doc: "a member", needs: &[] }).collect();
    let parts: &'static [TypePart] = parts.leak();
    let bare = || Port::of::<Together>("").modes(mr_core::asking::Modes::SYNCHRONOUS.or_other()).category(Category::new(TOGETHER, "values arriving together"));
    let variant = move |held: mr_core::PartBits| match held.is_power_of_two() {
        true => ports.get(held.trailing_zeros() as usize).cloned().unwrap_or_else(bare),
        false => bare(),
    };
    let whole = Port { name: "in", ..bare() }.parts(Parts { parts, variant: mr_core::variant(variant), stated: &[], members: true, input_knobs: &[] });
    let node = move || {
        let never = |_: &mr_core::Knobs| -> Box<dyn mr_core::DynInstance> { unreachable!("the type's holder is never made") };
        mr_core::Node { inputs: vec![whole.clone()], doc: "Holds the type of values arriving together.", ..mr_core::Node::new(mr_core::instance_maker(never)) }
    };
    lib.nodes_mut().push(("together", mr_core::node_maker(node)));
    let members = std::mem::take(&mut g.outputs);
    g.groups.push(GroupSpec { name: "together".into(), ty: TOGETHER.into(), members, places: Default::default() });
    g.outputs = vec![("o".into(), End { instance: "together".into(), port: INPUT_PORT.into() })];
}

/// The binary `multirenderer` the test build made (`cargo test --workspace` builds it with the
/// libraries the tests run, and puts it, with them, in the profile's directory, which holds this
/// test binary's build directory): the first directory above this test binary holding it;
/// `None`: none does (a test build without the workspace's binary).
pub fn binary() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = format!("multirenderer{}", std::env::consts::EXE_SUFFIX);
    exe.ancestors().skip(1).map(|d| d.join(&name)).find(|b| b.is_file())
}

/// The harness's name of test `name` of the module `module` (`module_path!()` there), as
/// `--exact` takes it: the module's path below the test crate, then the name. A test starting
/// its own test binary again names the child test so.
pub fn test_name(module: &str, name: &str) -> String {
    match module.split_once("::") {
        Some((_, below)) => format!("{below}::{name}"),
        None => name.into(),
    }
}
