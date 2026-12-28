//! A chain of post effects: ordinary nodes the builder inserts before the output they refine
//! ([`Builder::build`](super::Builder::build)), in the order chosen, each with its knobs and its
//! place. The chain is a setting given to the builder, as knobs are; no pipeline's code states it.
//! What the effects read stays where it was made. Every effect's input that its output
//! carries (the value it refines) takes the effect before's output, the first effect's what was
//! given to the output the chain refines: the one it names, or else the only output of that type (a
//! reference's truth of its output is no value of the chain); an input of the type its output
//! gives, other than that one, is its history, its own output of the run before over a late edge
//! (so the pipeline holds it, one per effect); every other input takes the value of its type among
//! the pipeline's outputs and the inputs feeding the output it refines (traced by the pipeline's
//! edges), and where none is of it the chain is refused, naming the type. Nothing depends on which
//! effects these are.
//!
//! What an effect writes is in the form the view asks, as what the pipeline's other nodes write is:
//! it reads what is made of the view, or the view.
//!
//! One step closes every chain, whatever it holds: a post effect like any, bringing the picture to
//! the size of the view handed in. The nodes that can stand there are found by what
//! they declare ([`closing`]): one of a node type stating the value refined to be of the same data
//! as a view, its output over the grid of another view. The first view is the one whose grid the
//! pipeline wrote the output over, followed back through its edges; every effect before the step
//! reads that one too, and no value over the grid of another. Where it is the view handed in, the
//! picture has its size already, and no node instance is added.
use super::{Assembled, BuiltPipeline, EdgeSpec, End, INPUT_PORT, InstanceSpec, Timing};
use crate::{Library, Node, Port};

/// A chain of post effects, the setting [`Builder::build`](super::Builder::build) takes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chain {
    /// Its effects, in order.
    pub effects: Vec<Effect>,
    /// The step closing it; `None`: the first node that can ([`closing`]), its knobs at their
    /// defaults.
    pub closing: Option<Effect>,
    /// The pipeline output it refines, by name; `None`: the only one of the type its first effect
    /// refines.
    pub refines: Option<String>,
}

/// The chain holding no effect.
static NONE: Chain = Chain { effects: Vec::new(), closing: None, refines: None };

impl Default for &Chain {
    fn default() -> Self {
        &NONE
    }
}

impl Chain {
    /// The step closing it: the one chosen, or else the first of `lib` that can.
    pub fn last(&self, lib: &Library) -> Option<Effect> {
        self.closing.clone().or_else(|| closing(lib).first().map(|n| Effect::new(n, &[])))
    }

    /// Inserts it in what `made` holds ([`inserted`]); where it is refused, the step closing it
    /// alone, and where that is refused too, nothing. The node instances added and why it was
    /// refused are kept in `made`.
    pub(super) fn insert(&self, made: &mut Assembled) {
        let own = made.pipeline.instances.len();
        let with = |effects: &[Effect]| inserted(&made.pipeline, &made.library, effects, self.last(&made.library), self.refines.as_deref());
        let whole = with(&self.effects);
        let unchained = whole.as_ref().err().cloned();
        let taken = whole.or_else(|why| if self.effects.is_empty() { Err(why) } else { with(&[]) });
        if let Ok(pipeline) = taken {
            made.chained = pipeline.instances[own..].iter().map(|n| n.id.clone()).collect();
            made.pipeline = pipeline;
        }
        made.unchained = unchained;
    }
}

/// One post effect of a chain: a library node by its name, its knobs, and its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    /// The node, by name.
    pub node: String,
    /// Its knobs set, by name; the others are at their defaults.
    pub knobs: Vec<(String, f64)>,
    /// The unit it runs on, one of the pipeline's by name; `None`: that of the node writing the
    /// output the chain refines, where the effect has code there, else the default unit.
    pub place: Option<String>,
}

impl Effect {
    /// The node `node` at its knobs' defaults but `knobs`, its place not chosen.
    pub fn new(node: &str, knobs: &[(&str, f64)]) -> Effect {
        Effect { node: node.into(), knobs: knobs.iter().map(|(k, v)| (k.to_string(), *v)).collect(), place: None }
    }
}

/// The outputs of `pipeline`, by name, each with the name of its type (those of nothing `lib`
/// and the pipeline know left out).
pub fn outputs(pipeline: &BuiltPipeline, lib: &Library) -> Vec<(String, String)> {
    let ty = |end: &End| {
        if let Some(n) = pipeline.instances.iter().find(|n| n.id == end.instance) {
            return lib.node(&n.node)?.outputs.iter().find(|o| o.name == end.port).map(|o| o.category_name());
        }
        let input = pipeline.inputs.iter().find(|i| i.name == end.instance).map(|i| &i.ty);
        let whole = input.or_else(|| pipeline.groups.iter().find(|g| g.name == end.instance).map(|g| &g.ty));
        whole.filter(|_| end.port == INPUT_PORT).cloned()
    };
    pipeline.outputs.iter().filter_map(|(name, end)| Some((name.clone(), ty(end)?))).collect()
}

/// What a node closing a chain declares ([`closes`]).
struct Closes {
    /// The type of the value it refines, and of the two views, by name.
    refines: String,
    view: String,
    /// Its input taking the view whose grid its output is over; its other is of the value refined.
    to: &'static str,
}

/// What `c` declares as a node closing a chain: its output carrying an input is over a grid
/// one of its inputs states, and it or its node type states the value carried to be of the same data as
/// another input of that input's type, not as that one. `None`: it closes none.
fn closes(lib: &Library, c: &Node) -> Option<Closes> {
    let out = carried(c)?;
    let refined = c.inputs.iter().find(|i| i.name == out.carries[0])?;
    let port = c.outputs.iter().position(|o| o.name == out.name)?;
    let to = &c.inputs[c.functions.iter().find_map(|f| f.grid_written(&c.outputs, port))?.input()?];
    let (_, ty) = crate::meta::type_of(lib, c)?;
    let same = c.same(&ty).find(|g| g.contains(&refined.name) && !g.contains(&to.name))?;
    let viewed = c.inputs.iter().any(|i| i.name != refined.name && i.typed() == to.typed() && same.contains(&i.name));
    viewed.then(|| Closes { refines: refined.category_name(), view: to.category_name(), to: to.name })
}

/// The nodes of `lib` that can close a chain, references left out, by name; the first closes
/// one naming none.
pub fn closing(lib: &Library) -> Vec<&'static str> {
    let made = lib.made();
    let technique = |m: Option<crate::Meaning>| m == Some(crate::Meaning::Compared);
    made.parts.iter().filter(|p| technique(p.meaning) && closes(lib, &p.node).is_some()).map(|p| p.name).collect()
}

/// The value the grid of what `end` gives is stated by, and its type's name: that feeding the
/// input the writer states its grid from; of a writer stating none, that of the value its output
/// carries. `None`: no value states it.
fn stated_by(pipeline: &BuiltPipeline, lib: &Library, end: &End) -> Option<(String, End)> {
    let (mut seen, mut todo) = (vec![], pipeline.sources(end));
    while let Some(end) = todo.pop() {
        if seen.contains(&end) {
            continue;
        }
        if let Some(instance) = pipeline.instances.iter().find(|n| n.id == end.instance)
            && let Some(c) = lib.node(&instance.node)
            && let Some(port) = c.outputs.iter().position(|o| o.name == end.port)
        {
            let fed = |input: &str| pipeline.edges.iter().find(|e| e.to.instance == instance.id && e.to.port == input).map(|e| pipeline.sources(&e.from));
            match c.functions.iter().find_map(|f| f.grid_written(&c.outputs, port)) {
                Some(grid) => {
                    let input = &c.inputs[grid.input()?];
                    return Some((input.category_name(), fed(input.name)?.into_iter().next()?));
                }
                None => todo.extend(c.outputs[port].carries.iter().filter_map(|i| fed(i)).flatten()),
            }
        }
        seen.push(end);
    }
    None
}

/// The view an output over the grid of `view`, of type `ty`, is brought to: the input node of the
/// type that view is made of; `None` where the view is one handed in itself. Refused where it is
/// made of none, or of several.
fn brought_to(pipeline: &BuiltPipeline, view: &End, ty: &str) -> Result<Option<End>, String> {
    let handed = |name: &String| pipeline.inputs.iter().any(|i| i.name == *name && i.ty == ty);
    if handed(&view.instance) {
        return Ok(None);
    }
    let of: Vec<String> = reaching(pipeline, view.instance.clone()).into_iter().filter(handed).collect();
    match &of[..] {
        [one] => Ok(Some(End { instance: one.clone(), port: INPUT_PORT.into() })),
        [] => Err(format!("the view `{view}` is made of no `{ty}` handed in, whose size its picture could be brought to")),
        _ => Err(format!("the view `{view}` is made of several `{ty}` handed in ({}): which one's size its picture is brought to is not known", of.join(", "))),
    }
}

/// Which of `outputs` (name, type) a chain of `effects` refines: the one `named`, or else the only
/// one of the type its first effect refines; refused, saying why, where it holds no effect, the
/// one named is not among them or not of that type, or not one or several are of that type (named).
pub fn refined(effects: &[Effect], lib: &Library, outputs: &[(String, String)], named: Option<&str>) -> Result<usize, String> {
    let first = &effects.first().ok_or("the chain holds no effect")?.node;
    let c = lib.node(first).ok_or(format!("no node `{first}`"))?;
    let ty = carried(&c)
        .and_then(|out| c.inputs.iter().find(|i| i.name == out.carries[0]))
        .map(|i| i.category_name())
        .ok_or(format!("`{first}` gives no one output carrying an input"))?;
    if let Some(name) = named {
        let k = outputs.iter().position(|o| o.0 == name).ok_or(format!("the pipeline gives no output `{name}`"))?;
        return match &outputs[k].1 {
            t if *t == ty => Ok(k),
            t => Err(format!("its output `{name}` is a `{t}`, not the `{ty}` `{first}` refines")),
        };
    }
    let at: Vec<usize> = (0..outputs.len()).filter(|&k| outputs[k].1 == ty).collect();
    match at[..] {
        [k] => Ok(k),
        [] => Err(format!("no output of the pipeline is a `{ty}`, which `{first}` refines")),
        _ => {
            let names: Vec<String> = at.iter().map(|&k| format!("`{}`", outputs[k].0)).collect();
            Err(format!("several outputs of the pipeline are a `{ty}` ({}): name the one it refines", names.join(", ")))
        }
    }
}

/// The name of the output giving what output `name` gave before a chain refined it
/// ([`Chain`]).
pub fn bare(name: &str) -> String {
    format!("{name} bare")
}

/// The node instances `effects` are in `pipeline` ([`Chain`]), in order: the node's name and
/// which of its node it is in the chain, from 1, so one keeps its name as others come and go; none
/// a name the pipeline has.
pub fn names(pipeline: &BuiltPipeline, effects: &[Effect]) -> Vec<String> {
    let of_it = pipeline.instances.iter().map(|n| &n.id).chain(pipeline.inputs.iter().map(|i| &i.name));
    let taken: Vec<&String> = of_it.chain(pipeline.groups.iter().map(|g| &g.name)).collect();
    let occurrence = |k: usize| effects[..=k].iter().filter(|e| e.node == effects[k].node).count();
    (0..effects.len())
        .map(|k| {
            let mut name = format!("{}_{}", effects[k].node, occurrence(k));
            while taken.contains(&&name) {
                name.push('_');
            }
            name
        })
        .collect()
}

/// Whether node `c` has code for unit `unit` of `pipeline` (`None`: the default one, the
/// whole CPU where none is stated): of a work group, for each of its units.
fn has_code_on(pipeline: &BuiltPipeline, lib: &Library, c: &Node, unit: Option<&str>) -> bool {
    let unit = unit.or(pipeline.topology.default.as_deref());
    let reached = |on: &dyn Fn(&crate::Reach) -> bool| lib.apis().iter().any(|(api, a)| (a.reaches)().iter().any(on) && lib.has_code(c, api));
    let Some(name) = unit else { return lib.system().is_some_and(|(_, on)| reached(&|r| r.device == on)) };
    match pipeline.topology.unit(name) {
        Some(u) if u.is_group() => u.members.iter().all(|m| has_code_on(pipeline, lib, c, Some(m))),
        Some(u) => reached(&|r| u.devices.iter().any(|d| d == r.device)),
        None => false,
    }
}

/// The units of `pipeline` node `c` has code for, by name: those an effect of it may be
/// given.
pub fn places<'a>(pipeline: &'a BuiltPipeline, lib: &Library, c: &Node) -> Vec<&'a str> {
    let units = pipeline.topology.units.iter().map(|u| u.name.as_str());
    units.filter(|u| has_code_on(pipeline, lib, c, Some(u))).collect()
}

/// The output a chain of no effects is for: of those of `closes`' type over a grid of another size
/// than the view's, the one `named`, or else the only one; `None` where there is none. Refused where
/// several are and none of them is named.
fn unsized_output(pipeline: &BuiltPipeline, lib: &Library, given: &[(String, String)], closes: &Closes, named: Option<&str>) -> Result<Option<usize>, String> {
    let mut at = vec![];
    for (k, (name, _)) in given.iter().enumerate().filter(|(_, g)| g.1 == closes.refines) {
        let view = stated_by(pipeline, lib, end_of(pipeline, name)).filter(|v| v.0 == closes.view);
        if let Some((ty, view)) = view
            && brought_to(pipeline, &view, &ty)?.is_some()
        {
            at.push(k);
        }
    }
    let of_name = at.iter().copied().find(|&k| Some(given[k].0.as_str()) == named);
    match (of_name, &at[..]) {
        (None, [_, _, ..]) => {
            let names: Vec<String> = at.iter().map(|&k| format!("`{}`", given[k].0)).collect();
            Err(format!("several outputs of the pipeline are of another size than the view ({}): name the one brought to it", names.join(", ")))
        }
        (of_name, _) => Ok(of_name.or(at.first().copied())),
    }
}

/// Where output `name` of `pipeline`, which it has, comes from.
fn end_of<'a>(pipeline: &'a BuiltPipeline, name: &str) -> &'a End {
    &pipeline.outputs.iter().find(|o| o.0 == name).expect("one of its outputs").1
}

/// `pipeline` with the chain of `effects` inserted before the output it refines ([`refined`]),
/// closed by the step `last`. Each effect is a node instance ([`names`]) on the
/// unit it is given; the input its output carries reads the effect before's output, the first
/// effect's what the output refined was given; an input of the type its output gives, other than
/// that one, is its history, its own output of the run before; an input of a view's type reads the
/// view whose grid the output refined is over; every other input reads the value of its type among
/// the pipeline's outputs over that grid (or over none) and the input nodes feeding the output
/// refined. The closing step brings the last effect's output from that view's size to that of the
/// view handed in; it is no node instance where the two are one view. What is made so is given to
/// the output refined; what that was given before is an output more, [`bare`]. No effects: the step
/// alone, before the output of another size than the view's; the pipeline as it is, where there is
/// none. Refused where a node is not in `lib` or carries no input to its output, where nothing or more than one value is of a
/// type an effect needs, where an effect has no code for its unit, and where no step can close it,
/// each named.
fn inserted(pipeline: &BuiltPipeline, lib: &Library, effects: &[Effect], last: Option<Effect>, refines: Option<&str>) -> Result<BuiltPipeline, String> {
    let step = match &last {
        Some(e) => {
            let c = lib.node(&e.node).ok_or(format!("no node `{}`", e.node))?;
            Some(closes(lib, &c).ok_or(format!("`{}` brings no picture from one view's size to another's", e.node))?)
        }
        None => None,
    };
    let mut made = pipeline.clone();
    let given = outputs(pipeline, lib);
    let which = match (effects, &step) {
        ([], None) => None,
        ([], Some(step)) => unsized_output(pipeline, lib, &given, step, refines)?,
        _ => Some(refined(effects, lib, &given, refines)?),
    };
    let Some(which) = which else { return Ok(made) };
    let (name, mut ty) = given[which].clone();
    let (shown, kept) = (end_of(pipeline, &name).clone(), bare(&name));
    if given.iter().any(|g| g.0 == kept) {
        return Err(format!("the pipeline gives an output `{kept}`, which is what `{name}` gives before the chain"));
    }
    // The view whose grid an output is over, and the one the output refined is brought to.
    let view_of = |end: &End| stated_by(pipeline, lib, end).filter(|v| step.as_ref().is_some_and(|s| s.view == v.0));
    let view = view_of(&shown);
    let to = match &view {
        Some((ty, view)) => brought_to(pipeline, view, ty)?,
        None => None,
    };
    // What its effects may read besides the value refined, by type, each once.
    let mut values: Vec<(String, End)> = vec![];
    let over_it = |end: &End| view.is_none() || view_of(end).is_none_or(|v| Some(v) == view);
    let of_outputs = given.iter().map(|(name, ty)| (ty.clone(), end_of(pipeline, name).clone())).filter(|v| over_it(&v.1));
    let of_inputs = feeding(pipeline, &name).into_iter().filter_map(|n| {
        let i = pipeline.inputs.iter().find(|i| i.name == n)?;
        Some((i.ty.clone(), End { instance: n, port: INPUT_PORT.into() }))
    });
    let is_view = |v: &(String, End)| view.as_ref().is_some_and(|w| w.0 == v.0);
    for value in of_outputs.chain(of_inputs).filter(|v| !is_view(v)).chain(view.clone()) {
        if !values.contains(&value) {
            values.push(value);
        }
    }
    let of_type = |effect: &Effect, ty: &str| {
        let at: Vec<&End> = values.iter().filter(|v| v.0 == ty).map(|v| &v.1).collect();
        match at[..] {
            [end] => Ok(end.clone()),
            [] => Err(format!("`{}` needs a `{ty}`, which nothing given is", effect.node)),
            _ => Err(format!("`{}` needs a `{ty}`, which several given values are", effect.node)),
        }
    };
    let writer = pipeline.sources(&shown).into_iter().find_map(|e| pipeline.instances.iter().find(|n| n.id == e.instance));
    let mut all = effects.to_vec();
    all.extend(last.filter(|_| to.is_some()));
    let mut end = shown.clone();
    for (k, (effect, id)) in all.iter().zip(names(pipeline, &all)).enumerate() {
        let c = lib.node(&effect.node).ok_or(format!("no node `{}`", effect.node))?;
        let out = carried(&c).ok_or(format!("`{}` gives no one output carrying an input", effect.node))?;
        // The view the closing step brings the picture to.
        let brought = |input: &str| to.as_ref().filter(|_| k == effects.len() && step.as_ref().is_some_and(|s| s.to == input));
        for input in &c.inputs {
            let wanted = input.category_name();
            let own = input.name != out.carries[0] && input.ty == out.ty;
            let from = match input.name == out.carries[0] {
                true if wanted == ty => end.clone(),
                true => return Err(format!("`{}` refines a `{wanted}`, given a `{ty}`", effect.node)),
                false if own => End { instance: id.clone(), port: out.name.into() },
                false => match brought(input.name) {
                    Some(to) => to.clone(),
                    None => of_type(effect, &wanted)?,
                },
            };
            let to = End { instance: id.clone(), port: input.name.into() };
            let (observe, gates, places) = Default::default();
            let timing = if own { Timing::Late } else { Timing::default() };
            made.edges.push(EdgeSpec { from, to, timing, gates, observe, places });
        }
        made.instances.push(placed(pipeline, lib, effect, &c, id.clone(), writer)?);
        (end, ty) = (End { instance: id, port: out.name.into() }, out.category_name());
    }
    made.outputs.iter_mut().filter(|o| o.0 == name).for_each(|o| o.1 = end.clone());
    made.outputs.push((kept, shown));
    Ok(made)
}

/// The node instance `id` running `effect`, of node `c`, on the unit it is given, or on that of
/// `writer`, the node instance writing what the chain refines, where it has code there; on that
/// unit, in the API and on the device the writer states, where it has code in it. Refused, the unit
/// named, where it has no code for it.
fn placed(pipeline: &BuiltPipeline, lib: &Library, effect: &Effect, c: &Node, id: String, writer: Option<&InstanceSpec>) -> Result<InstanceSpec, String> {
    let fits = |unit: Option<&str>| has_code_on(pipeline, lib, c, unit);
    let beside = writer.and_then(|w| w.unit.as_deref()).filter(|u| fits(Some(u)));
    let unit = effect.place.as_deref().or(beside);
    if let Some(u) = unit.filter(|u| pipeline.topology.unit(u).is_none()) {
        return Err(format!("`{}` is given unit `{u}`, which the pipeline has not", effect.node));
    }
    if !fits(unit) {
        let named = unit.or(pipeline.topology.default.as_deref()).map_or("the whole CPU".into(), |u| format!("unit `{u}`"));
        return Err(format!("`{}` has no code for {named}", effect.node));
    }
    let like = writer.filter(|w| w.unit.as_deref() == unit);
    let api = like.and_then(|w| w.api.clone()).filter(|a| lib.has_code(c, a));
    let on = like.map(|w| w.on.clone()).filter(|on| on.len() == 1).unwrap_or_default();
    Ok(InstanceSpec { id, node: effect.node.clone(), knobs: effect.knobs.clone(), unit: unit.map(Into::into), api, on, by: None, of: None, choices: vec![], places: Default::default() })
}

/// The output of `c` a chain takes as the effect's: its one output carrying an input, a
/// reference's truth of an output left out; `None` where it has none or several.
pub fn carried(c: &Node) -> Option<&Port> {
    let carrying: Vec<_> = c.outputs.iter().filter(|o| !o.carries.is_empty() && o.truth_of.is_none()).collect();
    match carrying[..] {
        [out] => Some(out),
        _ => None,
    }
}

/// The input nodes of `pipeline` whose values reach its output `output`, traced back by its edges
/// (through groups to their members); none where it has no such output.
pub fn feeding(pipeline: &BuiltPipeline, output: &str) -> Vec<String> {
    pipeline.outputs.iter().find(|(n, _)| n == output).map_or(vec![], |(_, e)| reaching(pipeline, e.instance.clone()))
}

/// The input nodes that make the view whose grid output `output` of `pipeline` is over
/// ([`stated_by`]); all those feeding it where no value states its grid.
pub fn viewed(pipeline: &BuiltPipeline, lib: &Library, output: &str) -> Vec<String> {
    let Some((_, end)) = pipeline.outputs.iter().find(|o| o.0 == output) else { return vec![] };
    let instance = stated_by(pipeline, lib, end).map_or_else(|| end.instance.clone(), |v| v.1.instance);
    reaching(pipeline, instance)
}

/// The input nodes whose values reach node instance `instance` of `pipeline` (itself, where it is
/// one).
fn reaching(pipeline: &BuiltPipeline, instance: String) -> Vec<String> {
    let mut seen = vec![instance];
    let mut at = 0;
    while let Some(name) = seen.get(at).cloned() {
        at += 1;
        let from_edges = pipeline.edges.iter().filter(|e| e.to.instance == name).map(|e| &e.from.instance);
        let members = pipeline.groups.iter().filter(|g| g.name == name).flat_map(|g| g.members.iter().map(|(_, e)| &e.instance));
        for n in from_edges.chain(members) {
            if !seen.contains(n) {
                seen.push(n.clone());
            }
        }
    }
    seen.retain(|n| pipeline.inputs.iter().any(|i| i.name == *n));
    seen
}
