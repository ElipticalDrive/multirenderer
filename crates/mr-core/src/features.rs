//! Features: what a pipeline's outputs support, traced from what its node instances declare, and
//! the features each node instance is made with, as the view requests them.
//!
//! The library declares features ([`Feature`]); the core holds no list of them and names none.
//! A port states the features it exists only with ([`Port::only_with`]): an input bound, an
//! output written, only where all of them are on for its node instance; a function writing only
//! such outputs exists only with them too. An output port states the inputs whose features it
//! carries ([`Port::carries`]), whatever they are.
//!
//! An output port supports a feature when it exists only with it, when a function writing it
//! reads an input that declares it ([`Port::features`]: exists only with it, or reads a part
//! given on demand only with it; an optional one only where it is bound: left unconnected, the
//! pipeline does not use the feature) while no optional input of its node instance existing only
//! with it is left unbound ([`supported_by`]; of one existing with several features together, the
//! feature it adds to the others is so lost, not one the node instance does without it; one stated
//! spare, [`Port::spare`](fn@Port::spare), loses none, but one needed while features are requested
//! together, [`Port::needed_while`](fn@Port::needed_while), the one of them that completes them),
//! or when it carries an input whose bound value supports it, again while no optional input of its
//! node instance existing only with it is left unbound: as if the type of the value it gives held a
//! flag per feature. A feature read through a part its type gives by itself ([`crate::Follows`]) is
//! supported only where something on the path gives that part, wherever something could, and a node
//! instance gives it only where what it gives it by is bound ([`ungiven`]). An output node supports
//! what the port it shows supports; two outputs of one pipeline may support different sets.
//!
//! Support is asked by the edge: an output is asked a feature only where the input reading it
//! asks for it, and an input asks for the features requested of it that concern a kind of
//! information its type carries ([`crate::InformationKind`]: the type's category declares the kinds
//! its values carry, a feature the kinds it concerns). A pipeline's output is read by what shows
//! or takes it, of the output's own type, asking as any input does; an output whose type carries no
//! kind a requested feature concerns is asked nothing. An output asked a feature it does not
//! support refuses the pipeline, naming the output, the views asking and the edges into the reader
//! where support is lost (followed back through carried inputs that ask for it, whose writers lack
//! it too). The refusal is gathered with the pipeline's others before any code is made, none hiding
//! another.
//!
//! Inside the pipeline the asking goes backwards along the edges: an input asks for what its
//! node instance's output is asked for, but not for a feature the node instance brings to that kind
//! of information itself (the output carries the kind and supports the feature by the node
//! instance's own work: a node instance adding a feature to the values it reads does not ask it of
//! them, so a chain of such node instances is valid in any order). So a node instance supporting a
//! feature in what it gives still asks it of what it reads of another kind, one carrying two inputs
//! on asks it of both, and an output nobody asks is asked nothing. Of a writer no view requesting
//! the feature feeds, it is not asked. An output supports no feature that turning on would so
//! refuse.
//!
//! Features are requested where the view enters the pipeline: a type states the parts its input
//! node requests by its knobs ([`crate::Parts::stated`], `input view : T lighting=1`), and
//! [`crate::parts::stated`] traces what each edge holds of them. A feature a node instance's ports
//! exist only with is on for the node instance exactly where one of its inputs holds a stated part
//! of that name; otherwise off, and then its ports existing only with it (alone or with others) are
//! not bound, not written, and the functions writing only those are neither built nor called; a
//! node instance read through those inputs alone is not there, nor is what only it reads, input
//! nodes among them (an edge observed is read whatever is off; one from an output that is not there
//! is refused). Code of the functions that remain chooses at compile time (text code: `$with
//! FEATURE`, see [`crate::chosen`]; a node instance object: [`crate::Knobs::with`]), never while
//! running. No node instance is made twice for a feature: a feature wanted both ways in one
//! pipeline is two view inputs, each followed by node instances of its own.
//!
//! What a node makes may use features too, as it states by its knobs ([`Node::uses`]): of each that
//! some node instance's uses, a view saying nothing requests it, supported or not ([`as_used`]), so
//! no pipeline states them by hand; one saying 0 does without.
//!
//! A feature of the set a view states switchable at run time is switched by its knob with no
//! recompilation: each combination near the present one is compiled apart, folded as here
//! ([`crate::compile::Switching`]).
//!
//! Which of the features requested the values shown use is asked of [`used`].
//!
//! A view's knob of the system itself changes no picture and is none of these: [`crate::of_system`].
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

mod ungiven;

use ungiven::Ungiven;
use crate::pipeline::{EdgeSpec, End, BuiltPipeline, GroupSpec, InputSpec};
use crate::{Node, Feature, FnDecl, Invalid, InformationKind, Library, Need, Port, Read, Why, Write};

/// What one output node supports: the features its path gives, those of them the view feeding
/// it does not request, and the features the library parts declare that nothing on its path
/// gives.
#[derive(Clone, Debug, PartialEq, Eq, mr_macros::Wire)]
pub struct Supported {
    /// The output node's name.
    pub output: String,
    /// The features its path gives.
    pub supported: Vec<&'static str>,
    /// The features its path gives that the view feeding it does not request.
    pub left_out: Vec<&'static str>,
    /// The features the library declares that concern no kind of information its type carries:
    /// asked of it by no reader, so neither supported nor lacking.
    pub does_not_apply: Vec<&'static str>,
    /// The features the library declares that apply to it and nothing on its path gives.
    pub unsupported: Vec<&'static str>,
    /// The views feeding it: the input nodes on its path whose type states features, in the
    /// pipeline's order. Their knobs are what requests the features.
    pub views: Vec<String>,
}

impl Supported {
    /// What there is to tell of the features made without: those [`Supported::left_out`] of an
    /// output a view feeds, which its knobs would request. A notice, no refusal.
    pub fn notice(&self) -> Option<String> {
        if self.left_out.is_empty() || self.views.is_empty() {
            return None;
        }
        let quoted = |l: &mut dyn Iterator<Item = &str>| l.map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ");
        Some(format!(
            "output `{}` is made without {}: what makes it has each, and no knob of {} requests it",
            self.output,
            quoted(&mut self.left_out.iter().copied()),
            quoted(&mut self.views.iter().map(String::as_str))
        ))
    }
}

/// Every feature some part of `lib` declares a port exists only with, by name.
pub fn declared(lib: &Library) -> BTreeMap<&'static str, Feature> {
    lib.made()
        .parts
        .iter()
        .flat_map(|p| p.node.inputs.iter().chain(&p.node.outputs).flat_map(Port::all_features).collect::<Vec<_>>())
        .map(|f| (f.name, f))
        .collect()
}

/// Features by name, as said: `a`, `b` and `c`.
pub fn named<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let names: Vec<String> = names.into_iter().map(|f| format!("`{f}`")).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

type PortAt = (usize, usize);

/// The output `e` names, among the node instances made as `comps`.
fn port_at(pipeline: &BuiltPipeline, comps: &[Option<Node>], e: &End) -> Option<PortAt> {
    let n = pipeline.instances.iter().position(|s| s.id == e.instance)?;
    Some((n, comps[n].as_ref()?.outputs.iter().position(|o| o.name == e.port)?))
}

/// Whether an edge of `pipeline` ends at input `input` of node instance `n`.
fn is_bound(pipeline: &BuiltPipeline, n: usize, input: &str) -> bool {
    pipeline.edges.iter().any(|e| e.to.instance == pipeline.instances[n].id && e.to.port == input)
}

/// The outputs writing input `input` of node instance `n`, each with the edge it comes by, and
/// those writing the input it starts as: it holds that one's value in some run or round.
fn writers<'g>(pipeline: &'g BuiltPipeline, comps: &[Option<Node>], n: usize, input: &str) -> Vec<(&'g EdgeSpec, PortAt)> {
    let starts_as = comps[n].as_ref().and_then(|c| c.inputs.iter().find(|i| i.name == input)).and_then(|i| i.starts_as);
    let into = |input| pipeline.edges.iter().filter(move |e: &&EdgeSpec| e.to.instance == pipeline.instances[n].id && e.to.port == input);
    let edges = std::iter::once(input).chain(starts_as).flat_map(into);
    edges.flat_map(|e| pipeline.sources(&e.from).into_iter().filter_map(move |from| Some((e, port_at(pipeline, comps, &from)?)))).collect()
}

/// The features output `p` of node `c` supports by itself, its inputs bound where `bound`
/// says (by name): those it exists only with, and those the inputs a function writing it reads
/// declare ([`Port::features`]; an optional one only where it is bound), but none for which an
/// input existing only with it ([`Port::exists_with`]) is optional and not bound: a feature is
/// supported only where everything existing only with it is fed (of an input existing with several
/// together, the feature it adds to the others).
pub fn supported_by(c: &Node, p: usize, bound: impl Fn(&str) -> bool) -> BTreeSet<&'static str> {
    let fed = |input: &Port| input.need != Need::Optional || bound(input.name);
    let unfed = unfed(c, &bound);
    let mut own: BTreeSet<&'static str> = c.outputs[p].only_with.iter().map(|f| f.name).collect();
    for f in c.functions.iter().filter(|f| f.writes_output(p)) {
        let read = c.inputs.iter().enumerate().filter(|&(i, input)| f.reads_input(&c.outputs, i) && fed(input));
        own.extend(read.flat_map(|(_, i)| i.features()).map(|f| f.name).filter(|f| !unfed.contains(f)));
    }
    own
}

/// The features an optional input of `c` exists only with, left unbound (`bound`, by name): its
/// node instance would do them in part at most. Of one existing with several, those it adds to the
/// others: not one that another input exists with while asking fewer of them, which the node
/// instance does without it (light alone, where the input is of a feature refining it); all of them
/// where none is so. None of an input the node instance does its features without too
/// ([`Port::spare`](field@Port::spare)).
fn unfed(c: &Node, bound: impl Fn(&str) -> bool) -> BTreeSet<&'static str> {
    unfed_by(c, bound).into_iter().flat_map(|(_, features)| features).collect()
}

/// [`unfed`], per input left unbound.
fn unfed_by(c: &Node, bound: impl Fn(&str) -> bool) -> Vec<(&Port, BTreeSet<&'static str>)> {
    let with = |i: &Port| i.exists_with().into_iter().map(|f| f.name).collect::<BTreeSet<_>>();
    let each: Vec<BTreeSet<&'static str>> = c.inputs.iter().map(with).collect();
    let left = c.inputs.iter().zip(&each).filter(|(i, _)| i.need == Need::Optional && !i.spare && !bound(i.name));
    left.map(|(i, all)| {
        let without = |f: &&&'static str| each.iter().any(|e| e.contains(**f) && e.len() < all.len() && e.is_subset(all));
        let adds: Vec<&'static str> = all.iter().filter(|f| !without(f)).copied().collect();
        (i, if adds.is_empty() { all.clone() } else { adds.into_iter().collect() })
    }).collect()
}

/// What the node instances of `pipeline` lose of the features they declare ([`ungiven`]), `stated`
/// what is requested of each.
fn lost(pipeline: &BuiltPipeline, comps: &[Option<Node>], lib: &Library, stated: &HashMap<String, crate::parts::Held>) -> Vec<Ungiven> {
    [ungiven::ungiven(pipeline, comps, lib), ungiven::unmet(pipeline, comps, stated)].concat()
}

/// The features of `ungiven` lost at node instance `n`: it does none of them ([`ungiven`]).
fn lost_at(ungiven: &[Ungiven], n: usize) -> BTreeSet<&'static str> {
    ungiven.iter().filter(|u| u.instance == n).map(|u| u.feature).collect()
}

/// Per (node instance, output) of `pipeline`, the features it supports (see the module's text),
/// `ungiven` the reads of it no node instance gives the part of.
fn supports(pipeline: &BuiltPipeline, comps: &[Option<Node>], ungiven: &[Ungiven]) -> HashMap<PortAt, BTreeSet<&'static str>> {
    let mut supports: HashMap<PortAt, BTreeSet<&'static str>> = HashMap::new();
    let mut carried: HashMap<PortAt, Vec<PortAt>> = HashMap::new();
    for (n, c) in comps.iter().enumerate() {
        let Some(c) = c else { continue };
        let lost = lost_at(ungiven, n);
        for (p, out) in c.outputs.iter().enumerate() {
            supports.insert((n, p), &supported_by(c, p, |input| is_bound(pipeline, n, input)) - &lost);
            let sources = out.carries.iter().flat_map(|input| writers(pipeline, comps, n, input));
            carried.insert((n, p), sources.map(|(_, writer)| writer).collect());
        }
    }
    // What a port carries, to a fixed point (cycles included).
    loop {
        let mut changed = false;
        for (at, sources) in &carried {
            let c = comps[at.0].as_ref().expect("known");
            let unfed = &unfed(c, |input| is_bound(pipeline, at.0, input)) | &lost_at(ungiven, at.0);
            let carried = sources.iter().flat_map(|s| supports[s].iter().copied());
            let add: BTreeSet<&'static str> = carried.filter(|f| !unfed.contains(f)).collect();
            let set = supports.get_mut(at).expect("every port");
            let before = set.len();
            set.extend(add);
            changed |= set.len() != before;
        }
        if !changed {
            break;
        }
    }
    supports
}

/// Says of each of `apart`, two inputs of a node instance of the pipeline given, the features
/// concerning what each carries that the other's value supports and its own does not
/// ([`crate::identity::Given::lacks`]), requested or not; none where an input node gives either,
/// which holds whatever is requested of it.
pub(crate) fn told_lacking((pipeline, lib): (&BuiltPipeline, &Library), apart: &mut [crate::identity::Apart]) {
    // With no feature left out yet: what is not requested is supported all the same.
    let (pipeline, _) = crate::meta::taken(pipeline, lib);
    let (pipeline, listed, _) = crate::lists::listed(pipeline, lib);
    let ((pipeline, lib), _) = crate::split::typed(&pipeline, &listed);
    let pipeline = &*crate::groups::direct(&pipeline);
    let comps: Vec<Option<Node>> = pipeline.instances.iter().map(|n| lib.node(&n.node)).collect();
    let (stated, _) = crate::parts::stated(pipeline, &lib);
    let (supports, library) = (supports(pipeline, &comps, &lost(pipeline, &comps, &lib, &stated)), declared(&lib));
    let given = |instance: &str, input: &str| {
        let into = pipeline.edges.iter().filter(|e| e.to.instance == instance && e.to.port == input);
        let mut from = into.flat_map(|e| pipeline.sources(&e.from)).map(|e| supports.get(&port_at(pipeline, &comps, &e)?));
        from.next().flatten()
    };
    for a in apart {
        let at = pipeline.instances.iter().position(|n| n.id == a.instance).and_then(|n| comps[n].as_ref());
        let (Some(c), Some(one), Some(other)) = (at, given(&a.instance, &a.one.input), given(&a.instance, &a.other.input)) else { continue };
        for (side, own, others) in [(&mut a.one, one, other), (&mut a.other, other, one)] {
            let port = c.inputs.iter().find(|p| p.name == side.input);
            side.lacks = others.difference(own).filter(|f| port.is_some_and(|p| asked_of(&library, p, f))).copied().collect();
        }
    }
}

/// An input asking a feature of an output that does not support it (see the module's text).
struct Unanswered<'g> {
    edge: &'g EdgeSpec,
    /// The output asked.
    writer: PortAt,
}

/// What the edges of a pipeline are asked, over its node instances as made.
struct Asking<'g, 'a> {
    pipeline: &'g BuiltPipeline,
    comps: &'a [Option<Node>],
    /// Every feature declared ([`declared`]).
    library: &'a BTreeMap<&'static str, Feature>,
    /// What each output supports ([`supports`]).
    accounted: &'a HashMap<PortAt, BTreeSet<&'static str>>,
    /// The features each node instance is made with.
    on: &'a [HashSet<&'static str>],
    /// The features read through a part nothing on the path gives.
    ungiven: &'a [Ungiven],
}

impl<'g> Asking<'g, '_> {
    /// Every input asking `feature`, were it requested, of an output that does not support it,
    /// where a reader of the output `shown` asks for it: one walk backwards from there.
    fn unanswered(&self, shown: PortAt, feature: &'static str) -> Vec<Unanswered<'g>> {
        let comp = |n: usize| self.comps[n].as_ref().expect("an output's node instance is known");
        // Whether a port of node instance `n` exists with `feature` on.
        let exists = |p: &Port, n: usize| p.exists(|g| g == feature || self.on[n].contains(g));
        let carries = |p: &Port, k: &InformationKind| p.category.is_some_and(|c| c.carries(k));
        let kinds = self.library.get(feature).map_or(&[][..], |f| f.concerns);
        let mut out = vec![];
        let (mut todo, mut seen) = (vec![shown], HashSet::from([shown]));
        while let Some((n, p)) = todo.pop() {
            let (c, id) = (comp(n), &self.pipeline.instances[n].id);
            let given = &c.outputs[p];
            if !asked_of(self.library, given, feature) {
                continue;
            }
            let own = supported_by(c, p, |i| is_bound(self.pipeline, n, i)).contains(feature) && !lost_at(self.ungiven, n).contains(feature);
            for edge in self.pipeline.edges.iter().filter(|e| e.to.instance == *id) {
                let Some(input) = c.inputs.iter().find(|i| i.name == edge.to.port) else { continue };
                // Brought to kind `k` by the node instance's own work.
                let brought = |k: &InformationKind| own && carries(given, k);
                if !exists(input, n) || !kinds.iter().any(|k| carries(input, k) && !brought(k)) {
                    continue;
                }
                let writers = self.pipeline.sources(&edge.from).into_iter();
                let writers = writers.filter_map(|from| port_at(self.pipeline, self.comps, &from));
                for writer in writers.filter(|&(m, o)| exists(&comp(m).outputs[o], m)) {
                    if !self.accounted[&writer].contains(feature) {
                        out.push(Unanswered { edge, writer });
                    }
                    if seen.insert(writer) {
                        todo.push(writer);
                    }
                }
            }
        }
        out
    }
}

/// The node instances and input nodes one of `instances` is reached from, over any edges,
/// themselves among them.
fn feeding(pipeline: &BuiltPipeline, instances: impl IntoIterator<Item = String>) -> HashSet<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut todo: Vec<String> = instances.into_iter().collect();
    while let Some(at) = todo.pop() {
        if !seen.insert(at.clone()) {
            continue;
        }
        let into = pipeline.edges.iter().filter(|e| e.to.instance == at);
        todo.extend(into.flat_map(|e| pipeline.sources(&e.from)).map(|from| from.instance));
    }
    seen
}

/// The node instances and input nodes of `pipeline` that something reads: an output, an observed
/// edge (with the node instance it goes into), or a node instance that runs whether read or not
/// (`runs`, by index), itself or through others. Of these node instances the compiler then says, by
/// the same rule, which functions run (`compile::fuse`).
fn read(pipeline: &BuiltPipeline, runs: impl Fn(usize) -> bool) -> HashSet<String> {
    let shown = pipeline.outputs.iter().flat_map(|(_, end)| pipeline.sources(end)).map(|from| from.instance);
    let observed = pipeline.edges.iter().filter(|e| e.observe.is_some()).map(|e| e.to.instance.clone());
    let running = pipeline.instances.iter().enumerate().filter(|(n, _)| runs(*n)).map(|(_, s)| s.id.clone());
    feeding(pipeline, shown.chain(observed).chain(running))
}

/// The features an input node of the type named `ty` requests by its knobs
/// ([`crate::Parts::stated`]); none of a type stating none, or of no known one.
pub(crate) fn stated_by(lib: &Library, ty: &str) -> &'static [&'static str] {
    crate::input::stored_type(lib, ty).ok().and_then(|p| p.parts).map_or(&[], |p| p.stated)
}

/// The input nodes feeding `instance` whose type states features (the views), each with those
/// features, in the pipeline's order.
fn views<'g>(pipeline: &'g BuiltPipeline, lib: &Library, instance: &str) -> Vec<(&'g InputSpec, &'static [&'static str])> {
    let seen = feeding(pipeline, [instance.to_string()]);
    let fed = pipeline.inputs.iter().filter(|i| seen.contains(i.name.as_str()));
    fed.map(|i| (i, stated_by(lib, &i.ty))).filter(|(_, s)| !s.is_empty()).collect()
}

/// The features used by the values of each node instance of `pipeline` that states them
/// ([`Node::uses`]), at the knobs the pipeline states, by the node's name.
pub fn used_inside(pipeline: &BuiltPipeline, lib: &Library) -> Vec<(&'static str, BTreeSet<&'static str>)> {
    let of = |n: &crate::pipeline::InstanceSpec| {
        let c = lib.node(&n.node)?;
        let said = |k: &crate::KnobDecl| n.knobs.iter().rev().find(|(name, _)| name == k.name).map_or(k.default_value(), |s| k.rounded(s.1));
        let uses = c.uses.as_ref()?(&crate::Knobs { values: c.knobs.iter().map(|k| (k.name, said(k))).collect(), ..crate::Knobs::default() });
        Some((c.listed?, uses.into_iter().collect()))
    };
    pipeline.instances.iter().filter_map(of).collect()
}

/// `pipeline`, each of its views requesting the features it says nothing of that a node instance's
/// values use ([`Node::uses`]), at the knobs the pipeline states: what is compiled. Given what it
/// gave, the same.
pub(crate) fn as_used<'g>(pipeline: &'g BuiltPipeline, lib: &Library) -> Cow<'g, BuiltPipeline> {
    let unsaid = |i: &InputSpec| -> Vec<&'static str> {
        stated_by(lib, &i.ty).iter().copied().filter(|f| !i.fields.iter().any(|(name, _)| name == f)).collect()
    };
    let unsaid: Vec<Vec<&'static str>> = pipeline.inputs.iter().map(unsaid).collect();
    let mut out = Cow::Borrowed(pipeline);
    // Said all there is, no node is asked: what it answers may cost making its values.
    if unsaid.iter().all(Vec::is_empty) {
        return out;
    }
    let used: BTreeSet<&'static str> = used_inside(pipeline, lib).into_iter().flat_map(|u| u.1).collect();
    for (k, features) in unsaid.iter().enumerate() {
        let features = features.iter().filter(|f| used.contains(*f));
        for f in features {
            out.to_mut().inputs[k].fields.push((f.to_string(), 1.0));
        }
    }
    out
}

/// Whether the view `i` requests `feature`: its knob, as set last, is 1.
fn asks(i: &InputSpec, feature: &str) -> bool {
    i.fields.iter().rev().find(|f| f.0 == feature).is_some_and(|f| f.1 == 1.0)
}

/// The features requested that the values `shown` use, each with the view requesting it, in the
/// order of the pipeline's inputs and what their types state; any other could be switched off
/// with no value of `shown` changed. Used is a feature on for a node instance feeding one of them,
/// by every view feeding that node instance that requests it: on where the node instance declares
/// it ([`Port::features`]) and is made with it, or reads it as a part of the view. A value shown
/// that holds the part itself uses it too. `None` where that cannot be told: the pipeline is
/// refused as far as its features are traced, or `shown` names what is not in it.
pub fn used(pipeline: &BuiltPipeline, lib: &Library, shown: &[End]) -> Option<Vec<(String, &'static str)>> {
    let made = crate::compile::featured(pipeline, lib, &[]);
    if !made.refused.is_empty() {
        return None;
    }
    let (g, lib) = (&made.featured, &*made.lib);
    // Per node instance looked at, the features it uses where they are requested of it.
    let mut uses: Vec<(String, BTreeSet<&'static str>)> = vec![];
    let mut seen: HashSet<String> = HashSet::new();
    for end in shown.iter().flat_map(|e| g.sources(e)) {
        let port = crate::groups::output(g, lib, &end).ok()?;
        uses.push((end.instance.clone(), port.parts.map_or(&[][..], |p| p.stated).iter().copied().collect()));
        seen.extend(feeding(g, [end.instance.clone()]));
    }
    for n in g.instances.iter().filter(|n| seen.contains(&n.id)) {
        let c = lib.node(&n.node)?;
        let without = g.without(&n.id);
        let declared = c.inputs.iter().chain(&c.outputs).flat_map(Port::features).map(|f| f.name);
        let read = c.inputs.iter().flat_map(|p| &p.reads).map(|(part, _)| *part);
        uses.push((n.id.clone(), declared.filter(|f| !without.contains(f)).chain(read).collect()));
    }
    let mut used: HashSet<(&str, &str)> = HashSet::new();
    for (instance, features) in &uses {
        for (i, stated) in views(g, lib, instance) {
            used.extend(stated.iter().filter(|f| features.contains(*f) && asks(i, f)).map(|f| (i.name.as_str(), *f)));
        }
    }
    let stated = g.inputs.iter().flat_map(|i| stated_by(lib, &i.ty).iter().map(move |f| (i.name.as_str(), *f)));
    Some(stated.filter(|u| used.contains(u)).map(|(i, f)| (i.to_string(), f)).collect())
}

/// The features the views feeding `instance` request (their stated parts with knob 1), and the
/// views' names, in the pipeline's order.
fn requested(pipeline: &BuiltPipeline, lib: &Library, instance: &str) -> (BTreeSet<&'static str>, Vec<String>) {
    let views = views(pipeline, lib, instance);
    let out = views.iter().flat_map(|&(i, stated)| stated.iter().copied().filter(move |s| asks(i, s)));
    (out.collect(), views.iter().map(|(i, _)| i.name.clone()).collect())
}

/// `pipeline` as compiled: each node instance made with the features its view input holds
/// ([`BuiltPipeline::without`](field@BuiltPipeline::without) the others), edges into inputs and
/// out of outputs that exist only with a feature off for their node instance dropped, and with them
/// the node instances nothing reads any more; with what each output supports.
pub fn apply(pipeline: &BuiltPipeline, lib: &Library) -> Result<(BuiltPipeline, Vec<Supported>), Vec<Invalid>> {
    apply_with_origins(pipeline, lib).map(|(g, s, _, _)| (g, s))
}

/// What [`apply_with_origins`] gives: the pipeline, what each output supports, per edge the edge
/// (index) of the pipeline given it is kept of, and the refusals of support per output (see the
/// module's text), for the compiler to give where no other refusal of the pipeline masks them.
type Applied = (BuiltPipeline, Vec<Supported>, Vec<usize>, Vec<Invalid>);

/// [`apply`], with per edge kept its index in `pipeline`.
pub fn apply_with_origins(pipeline: &BuiltPipeline, lib: &Library) -> Result<Applied, Vec<Invalid>> {
    crate::compile::unrefused(gathered(&as_used(pipeline, lib), lib))
}

/// [`apply_with_origins`], and what is refused, the checks after it going on: an edge refused stays,
/// marked ([`BuiltPipeline::refused`](field@BuiltPipeline::refused)), as does one from or to what
/// is of no known type (refused itself where it is made a node instance).
pub(crate) fn gathered(pipeline: &BuiltPipeline, lib: &Library) -> (Applied, Vec<Invalid>) {
    let pipeline = &*crate::groups::direct(pipeline);
    let comps: Vec<Option<Node>> = pipeline.instances.iter().map(|n| lib.node(&n.node)).collect();
    let (stated, _) = crate::parts::stated(pipeline, lib);
    let ungiven = lost(pipeline, &comps, lib, &stated);
    let supports = supports(pipeline, &comps, &ungiven);
    let library = declared(lib);
    let instance_of = |e: &End| pipeline.instances.iter().position(|s| s.id == e.instance);
    let port_of = |e: &End| port_at(pipeline, &comps, e);
    // A feature one of a node instance's inputs states the parts of (its value requested at an
    // input node, `crate::parts::stated`) is on where that input holds it; every other feature off.
    let on: Vec<HashSet<&'static str>> = pipeline
        .instances
        .iter()
        .zip(&comps)
        .map(|(spec, c)| {
            let Some(c) = c else { return HashSet::new() };
            let held = stated.get(&spec.id).cloned().unwrap_or_default();
            let own = |name: &str| c.inputs.iter().chain(&c.outputs).flat_map(Port::features).any(|f| f.name == name);
            c.inputs
                .iter()
                .filter_map(|p| Some((p, p.parts.as_ref()?)))
                .flat_map(|(p, parts)| parts.stated.iter().filter(|&&n| own(n) && held.input(p.name) & parts.bits([n]) != 0))
                .copied()
                .collect()
        })
        .collect();
    let asking = Asking { pipeline, comps: &comps, library: &library, accounted: &supports, on: &on, ungiven: &ungiven };
    let outputs = crate::groups::outputs(pipeline);
    let report = outputs
        .iter()
        .map(|(name, end)| {
            let mut given: BTreeSet<&'static str> = port_of(end).map(|a| supports[&a].clone()).unwrap_or_default();
            // Not those an input would ask in vain of what a view stating them feeds.
            let stated = |u: &Unanswered, f: &'static str| {
                views(pipeline, lib, &pipeline.instances[u.writer.0].id).iter().any(|(_, s)| s.contains(&f))
            };
            if let Some(at) = port_of(end) {
                given.retain(|&f| !asking.unanswered(at, f).iter().any(|u| stated(u, f)));
            }
            let (asked, views) = requested(pipeline, lib, &end.instance);
            let port = port_of(end).map(|(n, o)| &comps[n].as_ref().expect("known").outputs[o]);
            let applies = |f: &&'static str| port.is_some_and(|p| asked_of(&library, p, f));
            let missing = || library.keys().copied().filter(|f| !given.contains(f));
            Supported {
                output: name.clone(),
                supported: given.iter().copied().collect(),
                left_out: given.iter().copied().filter(|f| !asked.contains(f)).collect(),
                does_not_apply: missing().filter(|f| !applies(f)).collect(),
                unsupported: missing().filter(applies).collect(),
                views,
            }
        })
        .collect();
    let mut out = pipeline.clone();
    out.without = out
        .instances
        .iter()
        .enumerate()
        .filter_map(|(n, s)| {
            let c = comps[n].as_ref()?;
            let named = c.inputs.iter().chain(&c.outputs).flat_map(Port::features).map(|f| f.name);
            let mut w: Vec<&'static str> = named.filter(|f| !on[n].contains(f)).collect();
            w.sort();
            w.dedup();
            (!w.is_empty()).then(|| (s.id.clone(), w))
        })
        .collect();
    // A group is given no member by an output that exists only with a feature off.
    for g in &mut out.groups {
        g.members.retain(|(_, from)| {
            port_of(from).is_none_or(|(m, p)| comps[m].as_ref().expect("known").outputs[p].exists(|f| on[m].contains(f)))
        });
    }
    let twice = |name: &str| pipeline.inputs.iter().filter(|i| i.name == name).count() > 1;
    let unknown: HashSet<&String> = pipeline
        .instances
        .iter()
        .zip(&comps)
        .filter_map(|(n, c)| c.is_none().then_some(&n.id))
        .chain(pipeline.inputs.iter().filter(|i| twice(&i.name) || !crate::input::typed(pipeline, lib, i)).map(|i| &i.name))
        .collect();
    let untyped = pipeline.edges.iter().filter(|e| unknown.contains(&e.from.instance) || unknown.contains(&e.to.instance));
    let mut refused: Vec<End> = untyped.map(|e| e.to.clone()).collect();
    let mut origins = vec![];
    // The refusals of the edges, each with the node instance it goes into.
    let mut wrong: Vec<(&str, Invalid)> = vec![];
    let mut k = 0..;
    out.edges.retain(|_| {
        let origin = k.next().expect("unbounded");
        let e = &pipeline.edges[origin];
        if let Some(n) = instance_of(&e.to)
            && let Some(input) = comps[n].as_ref().and_then(|c| c.inputs.iter().find(|i| i.name == e.to.port))
            && !input.exists(|f| on[n].contains(f))
            // Observed, it is read all the same.
            && e.observe.is_none()
        {
            return false;
        }
        if let Some((m, p)) = port_of(&e.from) {
            let port = &comps[m].as_ref().expect("known").outputs[p];
            if !port.exists(|f| on[m].contains(f)) {
                let input = |n: usize| Some((n, comps[n].as_ref()?.inputs.iter().find(|i| i.name == e.to.port)?));
                let reader = instance_of(&e.to).and_then(input);
                let needed = reader.is_some_and(|(n, i)| i.need == Need::Always && i.exists(|f| on[n].contains(f)));
                if needed || e.observe.is_some() {
                    let only = named(port.only_with.iter().map(|f| f.name));
                    let off = named(port.only_with.iter().map(|f| f.name).filter(|f| !on[m].contains(f)));
                    let why = format!("`{}`, which exists only with {only}, and `{}` is made without {off}", e.from, e.from.instance);
                    let refusal = match &e.observe {
                        Some(name) if !needed => Invalid::new(Why::Unknown, pipeline.edge_said(e), format!("observed as `{name}`, it carries {why}")),
                        _ => Invalid::new(Why::Unknown, &e.to, format!("reads {why}")),
                    };
                    wrong.push((&e.to.instance, refusal));
                    refused.push(e.to.clone());
                    origins.push(origin);
                    return true;
                }
                return false;
            }
        }
        origins.push(origin);
        true
    });
    out.refused.extend(refused);
    // What was read before those edges were dropped, and is no more, is not there. What nothing read
    // as the pipeline was given stands, checked as any; so does a node instance of no known node,
    // to be refused. One on a far machine is left out of the pipeline there too ([`crate::far`]).
    let runs = |n: usize| {
        let Some(c) = &comps[n] else { return true };
        let spec = &pipeline.instances[n];
        let made = || strip(c.clone(), &out.without(&spec.id)).0;
        made().functions.iter().any(FnDecl::runs_unread)
    };
    let runs: Vec<bool> = (0..comps.len()).map(runs).collect();
    let before = read(pipeline, |n| runs[n]);
    let after = read(&out, |n| runs[n] || !before.contains(&pipeline.instances[n].id));
    let gone = |instance: &str| before.contains(instance) && !after.contains(instance);
    if before.iter().any(|instance| gone(instance)) {
        wrong.retain(|(instance, _)| !gone(instance));
        let stays: Vec<bool> = out.edges.iter().map(|e| !gone(&e.to.instance)).collect();
        let mut kept = stays.iter();
        out.edges.retain(|_| *kept.next().expect("one each"));
        let mut kept = stays.iter();
        origins.retain(|_| *kept.next().expect("one each"));
        let whole = |g: &GroupSpec| g.members.iter().all(|(_, m)| pipeline.sources(m).iter().all(|from| !gone(&from.instance)));
        out.groups.retain(whole);
        out.instances.retain(|n| !gone(&n.id));
        out.without.retain(|(instance, _)| !gone(instance));
    }
    let errors = wrong.into_iter().map(|(_, e)| e).collect();
    // Of a far machine's part, the readers its outputs have are the rest's, where the whole
    // pipeline was judged.
    let lacking = if pipeline.given.is_some() { vec![] } else { lacking(&asking, lib) };
    ((out, report, origins, lacking), errors)
}

/// Whether a reader of `port`'s type asks for the feature `f`: the type carries a kind of
/// information `f` concerns. The one place support is judged to apply or not.
fn asked_of(library: &BTreeMap<&'static str, Feature>, port: &Port, f: &str) -> bool {
    let concerns = library.get(f).map_or(&[][..], |f| f.concerns);
    port.category.is_some_and(|c| concerns.iter().any(|k| c.carries(k)))
}

/// The refusals of support: a pipeline's output asked a feature it does not support, asked by its
/// reader, of the output's type, as any input asks (see the module's text), and an input asking
/// one its writer does not support ([`Asking::unanswered`]); of one loss, the first alone.
fn lacking(asking: &Asking, lib: &Library) -> Vec<Invalid> {
    let Asking { pipeline, comps, library, accounted, ungiven, .. } = *asking;
    // Whether a reader of `port`'s type asks for `f`: the type carries a kind `f` concerns.
    let asks = |port: &Port, f: &str| asked_of(library, port, f);
    let port_of = |e: &End| port_at(pipeline, comps, e);
    let request = |views: &[String]| match views {
        [view] => format!("view `{view}` requests"),
        _ => format!("views {} request", named(views.iter().map(String::as_str))),
    };
    // The output where `at`'s support of `f` is lost, the edges into its node instance, or the node
    // instance, as said, and why where its node instance reads a part nothing gives (then the edge
    // that part is not given on): followed back through a carried input asking for it whose writer
    // the request reaches and lacks it too.
    let lost = |mut at: PortAt, f: &str| -> (PortAt, String, Option<&str>) {
        let mut seen = HashSet::from([at]);
        'back: loop {
            let id = &pipeline.instances[at.0].id;
            let reached = |e: &End| pipeline.sources(e).iter().any(|s| requested(pipeline, lib, &s.instance).0.contains(f));
            let into = |input: Option<&str>| -> Vec<&crate::pipeline::EdgeSpec> {
                let to = |e: &&crate::pipeline::EdgeSpec| e.to.instance == *id && input.is_none_or(|i| e.to.port == i);
                pipeline.edges.iter().filter(to).filter(|e| reached(&e.from)).collect()
            };
            let c = comps[at.0].as_ref().expect("known");
            let asking = |input: &&&str| c.inputs.iter().find(|i| i.name == **input).is_some_and(|i| asks(i, f));
            for input in c.outputs[at.1].carries.iter().filter(asking) {
                for e in into(Some(input)) {
                    for s in pipeline.sources(&e.from).iter().filter_map(port_of) {
                        if !accounted[&s].contains(f) && seen.insert(s) {
                            at = s;
                            continue 'back;
                        }
                    }
                }
            }
            if let Some(u) = ungiven.iter().find(|u| u.instance == at.0 && u.feature == f) {
                return (at, format!("`{}`", u.at), Some(&u.why));
            }
            let edges: Vec<String> = into(None).into_iter().map(|e| format!("`{} -> {}`", e.from, e.to)).collect();
            return (at, if edges.is_empty() { format!("`{id}`") } else { edges.join(", ") }, None);
        }
    };
    let mut errors = vec![];
    let (mut said, mut inner) = (HashSet::new(), vec![]);
    for (name, end) in &crate::groups::outputs(pipeline) {
        let Some(at) = port_of(end) else { continue };
        let (requested, views) = requested(pipeline, lib, &end.instance);
        let port = &comps[at.0].as_ref().expect("known").outputs[at.1];
        inner.extend(requested.iter().flat_map(|&f| asking.unanswered(at, f).into_iter().map(move |u| (u, f))));
        for f in requested.iter().filter(|f| asks(port, f) && !accounted[&at].contains(*f)) {
            let (root, edges, why) = lost(at, f);
            let why = why.unwrap_or("a reader neither supporting it nor carrying it on");
            said.insert((root, *f));
            // Said where the output is and where each view asks for it, which its knob takes back.
            let at = std::iter::once(name).chain(&views).map(String::as_str).collect::<Vec<_>>().join(", ");
            errors.push(Invalid::new(
                Why::Unsupported,
                at,
                format!(
                    "its {} `{f}`, which this output does not support: support is lost at {edges}, {why} \
                     (its reader, of the output's type, asks for it: the type carries a kind of information the \
                     feature concerns)",
                    request(&views),
                ),
            ));
        }
    }
    for (u, f) in inner {
        let (requested, views) = requested(pipeline, lib, &pipeline.instances[u.writer.0].id);
        if !requested.contains(f) {
            continue;
        }
        let (root, edges, why) = lost(u.writer, f);
        let why = why.map_or(String::new(), |w| format!(", {w}"));
        if said.insert((root, f)) {
            errors.push(Invalid::new(
                Why::Unsupported,
                &u.edge.to,
                format!(
                    "reads `{}`, whose {} `{f}`, which that output does not support: support is lost at {edges}{why} \
                     (this input asks for it: what its node instance gives is asked for it, and its type carries a kind of \
                     information the feature concerns, to which its own node instance does not bring it)",
                    u.edge.from,
                    request(&views),
                ),
            ));
        }
    }
    errors
}

/// `decl` as a node instance made without the features `without` declares it: its inputs existing
/// only with one of them (alone or with others) optional and read by nothing, its outputs so
/// written by nothing, and the functions writing only those left out; with each remaining
/// function's index among the node's own (by which its node instance object is called), and the
/// reads it took out, each its function's name and the input
/// ([`Knobs::left_out`](crate::Knobs::left_out)).
pub fn strip(mut decl: Node, without: &[&'static str]) -> (Node, Vec<usize>, Vec<(&'static str, usize)>) {
    let gone = |p: &Port| !p.exists(|f| !without.contains(&f));
    let inputs: Vec<usize> = (0..decl.inputs.len()).filter(|&i| gone(&decl.inputs[i])).collect();
    let outputs: Vec<usize> = (0..decl.outputs.len()).filter(|&p| gone(&decl.outputs[p])).collect();
    for &i in &inputs {
        decl.inputs[i].need = Need::Optional;
    }
    let (mut own, mut left) = (vec![], vec![]);
    let functions = std::mem::take(&mut decl.functions);
    for (k, mut f) in functions.into_iter().enumerate() {
        let wrote = f.writes.iter().any(|w| matches!(w, Write::Output { .. }));
        let name = f.name;
        let stated = f.inputs_read();
        f.reads.retain(|r| match r {
            Read::Input { input, .. } if inputs.contains(input) => {
                left.push((name, *input));
                false
            }
            _ => true,
        });
        if stated.len() != f.inputs_read().len() {
            f.stated = f.stated.or(Some(stated));
        }
        f.writes.retain(|w| !matches!(w, Write::Output { port, .. } if outputs.contains(port)));
        if wrote && f.writes.is_empty() {
            continue;
        }
        own.push(k);
        decl.functions.push(f);
    }
    (decl, own, left)
}
