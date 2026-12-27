//! The nodes of a program being compiled: made from the structure's, and added by the system.

use std::{cell::RefCell, collections::{HashMap, HashSet}};

use crate::{
    Component, DynNode, GridSize, Knobs, Library, UnitSpec,
    asynchronous::Arrival,
    gate::Gate,
    structure::{BuiltStructure, NodeSpec},
    input::Input,
    model::{Access, Combine, Domain, Out, Read, Write},
};
use super::{
    Call, Node,
    engines::{Devices, Engine, choose, has_place, splits},
    failure::{Invalid, Why, panic_text},
};

/// The nodes of a structure the system stands for, by id: what arrives from another program, gates
/// and input nodes.
#[derive(Clone, Copy)]
pub(super) struct Given<'a> {
    pub(super) arrivals: &'a [Arrival],
    pub(super) gates: &'a [Gate],
    pub(super) inputs: &'a [Input],
}

impl<'a> Given<'a> {
    /// The far machines' runs among them that this program runs: one another program runs, read
    /// here as its values arrive, is an arrival ([`SystemNode::of`]).
    pub(super) fn far_runs(self) -> impl Iterator<Item = &'a crate::far::Run> {
        self.gates.iter().filter_map(|g| g.far()).filter(move |run| !self.arrivals.iter().any(|a| a.node == run.node()))
    }
}

/// What a node of the system's own stands for, by its place in [`Given`]'s list.
#[derive(Clone, Copy)]
pub(super) enum SystemNode {
    Arrival(usize),
    Input(usize),
    Gate(usize),
}

impl SystemNode {
    /// What node `id` stands for, if it is the system's own: on the device the system itself runs
    /// on, whatever the program places where. A gate or an input node another program reads
    /// arrives here as its values: an arrival, whatever else bears its id.
    pub(super) fn of(given: Given, id: &str) -> Option<SystemNode> {
        let Given { arrivals, gates, inputs } = given;
        let arrival = arrivals.iter().position(|a| a.node == id).map(SystemNode::Arrival);
        let input = || inputs.iter().position(|i| i.node == id).map(SystemNode::Input);
        let gate = || gates.iter().position(|g| g.node == id).map(SystemNode::Gate);
        arrival.or_else(input).or_else(gate)
    }

    /// What it declares.
    fn component(self, given: Given, lib: &Library) -> Component {
        match self {
            SystemNode::Arrival(a) => given.arrivals[a].component(lib),
            SystemNode::Input(i) => given.inputs[i].component(lib),
            SystemNode::Gate(g) => given.gates[g].component(lib),
        }
    }
}

/// How a node's object is made, once every check of the program passed ([`Object::make`]) but
/// where a check asks it ([`Object::made`]).
pub(super) enum Object {
    /// By its component, from its knobs as they end (what its inputs offer among them).
    Component,
    /// Made already: a node of the system's own.
    Made(Box<dyn DynNode>),
    /// The receiver of what arrives from another program, the giver of an input node, a gate's
    /// crossing.
    System(SystemNode),
}

impl Object {
    /// The object of `node`. A gate's crossing opens its link, which may fail: compilation's
    /// own failure, found only by making the object.
    pub(super) fn make(self, node: &Node, given: Given) -> Result<Box<dyn DynNode>, Invalid> {
        Ok(match self {
            Object::Component => {
                let object = (node.decl.new)(&node.knobs);
                // Made here for the knobs it reads alone: it is made again as it is first called.
                node.decl.beside.as_ref().inspect(|own| drop(own.1(&node.knobs)));
                match node.knobs.undeclared(&node.decl) {
                    Some(why) => return Err(Invalid::new(Why::Part, &node.id, why)),
                    None => object,
                }
            }
            Object::Made(object) => object,
            Object::System(SystemNode::Arrival(a)) => given.arrivals[a].receiver(),
            Object::System(SystemNode::Input(i)) => given.inputs[i].giver(),
            Object::System(SystemNode::Gate(g)) => given.gates[g].crossing().map_err(|e| Invalid::new(Why::Failed, &node.id, e))?,
        })
    }

    /// The object of `node` made now and kept, for a check only it can answer: made once.
    pub(super) fn made(&mut self, node: &Node, given: Given) -> Result<&dyn DynNode, Invalid> {
        *self = Object::Made(std::mem::replace(self, Object::Component).make(node, given)?);
        let Object::Made(object) = self else { unreachable!("made above") };
        Ok(&**object)
    }
}

/// The nodes of a program being compiled, with how their objects are made and their engines.
pub(super) struct Making<'a> {
    pub(super) lib: &'a Library,
    pub(super) nodes: Vec<Node>,
    /// Per node, how its object is made.
    pub(super) objects: Vec<Object>,
    /// Per node, the engines it runs on.
    pub(super) exec: Vec<Vec<usize>>,
    pub(super) engines: Vec<Engine>,
    /// Those of every section of the structure so far: an API on a device is one engine, opened once,
    /// for all of them, so what one makes there another reads there.
    all: &'a RefCell<Vec<Engine>>,
    pub(super) slot_count: usize,
    /// Per slot that may hold its type's empty value, the node of that value.
    pub(super) empty: HashMap<usize, usize>,
    /// The functions of nodes made without a feature, each with its index among the
    /// component's own (by which the node object is called).
    pub(super) feature_own: Vec<(Call, usize)>,
    /// The nodes of the structure (by id) refused, of which nothing says what they are made of.
    pub(super) unmade: HashSet<String>,
    /// Per node that cannot run as it is placed, why, and those of which nothing more can be said
    /// there ([`Planned`]).
    pub(super) misfits: Vec<(usize, Invalid)>,
    pub(super) homeless: HashSet<usize>,
}

impl Making<'_> {
    /// Adds node `id`, of the component named `component` (empty: the system's own), its inputs not
    /// bound yet; returns it.
    pub(super) fn add(&mut self, (id, component): (String, &str), decl: Component, knobs: Knobs, object: Object, engines: Vec<usize>) -> usize {
        let slots = (self.slot_count..self.slot_count + decl.outputs.len()).collect();
        self.slot_count += decl.outputs.len();
        self.nodes.push(Node { id, component: component.into(), bound: vec![None; decl.inputs.len()], decl, knobs, slots, split: engines.len() > 1 });
        self.objects.push(object);
        self.exec.push(engines);
        self.nodes.len() - 1
    }

    /// The engine where the system's own nodes run ([`Library::system`]).
    pub(super) fn host(&mut self) -> Vec<usize> {
        self.lib.system().map(|(api, device)| self.engine(device, api)).into_iter().collect()
    }

    /// Binds every input bound to slot `from` to `to` instead; returns their nodes, one per
    /// input.
    pub(super) fn rebind(&mut self, from: usize, to: Option<usize>) -> Vec<usize> {
        let mut bound = vec![];
        for (n, node) in self.nodes.iter_mut().enumerate() {
            for b in node.bound.iter_mut().filter(|b| **b == Some(from)) {
                *b = to;
                bound.push(n);
            }
        }
        bound
    }

    /// The engine of API `api` on device `device`, opened once something read runs there.
    fn engine(&mut self, device: &'static str, api: &(&'static str, crate::ApiDecl)) -> usize {
        self.engines.iter().position(|e| (e.device, e.api) == (device, api.0)).unwrap_or_else(|| {
            let mut all = self.all.borrow_mut();
            let same = all.iter().find(|e| (e.device, e.api) == (device, api.0)).cloned();
            self.engines.push(same.unwrap_or_else(|| {
                all.push(Engine::new(device, api));
                all.last().expect("just made").clone()
            }));
            self.engines.len() - 1
        })
    }
}

/// The open functions among `decl`'s, by index.
pub(super) fn open_functions(decl: &Component) -> Vec<usize> {
    (0..decl.functions.len()).filter(|&f| decl.functions[f].domain == Domain::Open).collect()
}

/// `decl`'s knobs at their defaults.
pub(super) fn default_knobs(decl: &Component) -> Knobs {
    Knobs { values: decl.knobs.iter().map(|k| (k.name, k.default_value())).collect(), ..Knobs::default() }
}

/// The devices of each unit by name, those of the default unit under no name; and the host's, where
/// the nodes the system itself makes run.
struct Units<'a> {
    /// A work group's are those of each of its members, apart; any other's are one list. No list
    /// for what is refused with the unit: its devices, or a member, not there.
    by_name: HashMap<Option<&'a str>, Vec<Vec<usize>>>,
    host: Vec<Vec<usize>>,
}

/// Why units of `structure` are not on the devices they state: once for the whole structure,
/// whatever parts it runs as.
pub(super) fn units_refused(structure: &BuiltStructure, lib: &Library) -> Vec<Invalid> {
    units(structure, &Devices::of(lib)).1
}

/// The devices (indices) of the units of `structure`, and what is refused of them.
fn units<'a>(structure: &'a BuiltStructure, devices: &Devices) -> (Units<'a>, Vec<Invalid>) {
    let mut errors = vec![];
    let host: Vec<Vec<usize>> = vec![devices.host.into_iter().collect()];
    let mut by_name: HashMap<Option<&str>, Vec<Vec<usize>>> = HashMap::new();
    // Work groups last: made of the others.
    let (groups, single): (Vec<_>, Vec<_>) = structure.topology.units.iter().partition(|u| u.is_group());
    // A far machine's units are its run's: checked there.
    let single = single.into_iter().filter(|u| u.machine.far().is_none());
    for UnitSpec { name, devices: list, members, .. } in single.chain(groups) {
        let mut ds = vec![];
        for d in list {
            match devices.slots.iter().position(|s| s.name == d) {
                Some(i) if !ds.contains(&i) => ds.push(i),
                Some(_) => errors.push(Invalid::new(Why::Twice, name, format!("device `{d}` given twice"))),
                None => {
                    let names: Vec<_> = devices.slots.iter().map(|d| d.name).collect();
                    errors.push(Invalid::new(Why::Unknown, name, format!("no device `{d}` in this run (there are: {})", names.join(", "))));
                }
            }
        }
        // A member that is not there is refused with the topology.
        let apart = members.iter().filter_map(|m| by_name.get(&Some(m.as_str()))?.first().cloned());
        let all = match members.is_empty() {
            true if ds.is_empty() && !list.is_empty() => vec![],
            true => vec![ds],
            false => apart.collect(),
        };
        if by_name.insert(Some(name), all).is_some() {
            errors.push(Invalid::new(Why::Twice, name, "a second unit with this name"));
        }
    }
    // A default unit that is not there, or is a work group, is refused with the topology.
    let default = structure.topology.default.as_deref().and_then(|d| structure.topology.unit(d)).filter(|u| !u.is_group());
    let default = default.and_then(|u| by_name.get(&Some(u.name.as_str())));
    by_name.insert(None, default.unwrap_or(&host).clone());
    (Units { by_name, host }, errors)
}

/// What a node of a structure is made of, nothing made: its
/// declaration without the features traced off for it, the index of each function left among
/// its component's own, the devices and APIs (indices) it runs on (none where that is refused:
/// what it is bound to is checked all the same), and its knobs.
#[derive(Clone)]
pub(crate) struct Planned {
    decl: Component,
    own: Vec<usize>,
    chosen: Vec<(usize, usize)>,
    /// Why it cannot run as it is placed, a refusal only where something reads what it makes
    /// ([`super::fuse::used`]); and whether nothing more can be said of where it runs: its component
    /// has no code there.
    unfit: Vec<Invalid>,
    homeless: bool,
    knobs: Knobs,
}

/// Every node of `structure` checked, no object made and no engine opened: per node, what it is
/// made of ([`make_nodes`] makes it), none where that is not known (what is bound to it is said
/// nothing of, the other nodes are checked); and every refusal found.
pub(crate) fn plan_nodes(
    structure: &BuiltStructure,
    lib: &Library,
    (arrivals, gates, inputs): (&[Arrival], &[Gate], &[Input]),
) -> (Vec<Option<Planned>>, Vec<Invalid>) {
    let given = Given { arrivals, gates, inputs };
    let devices = Devices::of(lib);
    let mut errors = vec![];
    let (units, _) = units(structure, &devices);
    let mut planned = vec![];
    for (k, spec) in structure.nodes.iter().enumerate() {
        if structure.nodes[..k].iter().any(|n| n.id == spec.id) {
            errors.push(Invalid::new(Why::Twice, &spec.id, "a second node with this id"));
            planned.push(None);
            continue;
        }
        if crate::split::untyped(spec, lib) {
            planned.push(None);
            continue;
        }
        match made_of(structure, lib, given, &units, &devices, spec, &mut errors) {
            Ok((made, left_out)) => {
                let on: Vec<&str> = made.chosen.iter().map(|&(d, _)| devices.slots[d].name).collect();
                let knobs = Knobs { left_out, ..knobs_of(lib, structure, spec, &made.decl, &on, &mut errors) };
                planned.push(Some(Planned { knobs, ..made }));
            }
            Err(e) => {
                errors.push(e);
                planned.push(None);
            }
        }
    }
    let sizes = structure.nodes.iter().zip(&planned).filter_map(|(n, p)| Some((n, p.as_ref()?))).flat_map(|(n, p)| {
        p.decl.functions.iter().flat_map(crate::FnDecl::extents).map(|e| (format!("component `{}`", n.component), &n.id, e))
    });
    let mut ids = HashMap::new();
    let named = sizes.map(|(of, id, e)| {
        ids.entry(of.clone()).or_insert(id);
        (of, e)
    });
    if let Some(([_, later], why)) = crate::model::stated_twice(named) {
        errors.push(Invalid::new(Why::Part, ids[&later], why));
    }
    (planned, errors)
}

/// The nodes of `structure` as `planned` ([`plan_nodes`] of it), with the engines they run on
/// beside those of `reuse`; no object made ([`Object`]) and no engine opened. `all`: [`Making::all`].
pub(super) fn make_nodes<'a>(
    structure: &BuiltStructure,
    lib: &'a Library,
    given: Given,
    (reuse, all): (&[Engine], &'a RefCell<Vec<Engine>>),
    planned: &[Option<Planned>],
) -> Making<'a> {
    let devices = Devices::of(lib);
    let mut m = Making {
        lib,
        nodes: vec![],
        objects: vec![],
        exec: vec![],
        engines: reuse.to_vec(),
        all,
        slot_count: 0,
        empty: HashMap::new(),
        feature_own: vec![],
        unmade: structure.nodes.iter().zip(planned).filter(|(_, p)| p.is_none()).map(|(n, _)| n.id.clone()).collect(),
        misfits: vec![],
        homeless: HashSet::new(),
    };
    let made = structure.nodes.iter().zip(planned).filter_map(|(n, p)| Some((n, p.as_ref()?)));
    for (spec, Planned { decl, own, chosen, unfit, homeless, knobs }) in made {
        let n = m.nodes.len();
        m.misfits.extend(unfit.iter().map(|e| (n, e.clone())));
        m.homeless.extend(homeless.then_some(n));
        m.feature_own.extend(own.iter().enumerate().filter(|&(f, &k)| f != k).map(|(f, &k)| ((n, f), k)));
        let engines = chosen.iter().map(|&(device, api)| m.engine(devices.slots[device].name, &lib.apis()[api])).collect();
        add_node(&mut m, given, spec, decl.clone(), knobs.clone(), engines);
    }
    m
}

/// What a node is made of, its knobs not set yet, and the reads its features left out
/// ([`Knobs::left_out`]).
type MadeOf = (Planned, Vec<(&'static str, usize)>);

/// Where functions of node `spec` that a part of a structure holds, the node's others in another
/// part ([`crate::structure::Half`]), are placed, `decl` the node restricted to them and `unit`
/// the devices of its unit: by the code they have. As the node states its place where that has
/// code for them; else on any device of its unit that has, whatever API or device the node
/// names; else, where the host has, there, as what the system itself places (the last: whether
/// that is so). With code nowhere, as the node states it, which is refused as any node's is. So
/// a function of a node may run on another processor than the node's others, as another part.
fn held_apart<'u>(
    lib: &Library,
    devices: &Devices,
    units: &'u Units,
    unit: &'u Vec<Vec<usize>>,
    spec: &NodeSpec,
    decl: &Component,
) -> (&'u Vec<Vec<usize>>, NodeSpec, bool) {
    let fits = |members: &[Vec<usize>], spec: &NodeSpec| !members.is_empty() && members.iter().all(|m| has_place(lib, devices, m, spec, decl));
    let free = NodeSpec { api: None, on: vec![], ..spec.clone() };
    match (fits(unit, spec), fits(unit, &free), fits(&units.host, &free)) {
        (true, ..) | (_, false, false) => (unit, spec.clone(), false),
        (_, true, _) => (unit, free, false),
        _ => (&units.host, free, true),
    }
}

/// Where the functions the part holding node `spec` of `structure` holds of it run, the node's
/// others in another part ([`crate::structure::Half`]; `spec` under whatever id, the node's being
/// `of`): `the API on the device` of each device, as that part's program will choose them
/// ([`made_of`]). None where the node states no such functions or its place is refused.
pub(crate) fn held_runs_on(structure: &BuiltStructure, lib: &Library, spec: &NodeSpec) -> Option<String> {
    let half = structure.half(&spec.id)?;
    let decl = crate::parts::component(lib, structure, spec)?;
    let (decl, ..) = crate::features::strip(decl, &structure.without(&half.of));
    let (decl, _) = decl.holding(&half.functions);
    let devices = Devices::of(lib);
    let (units, _) = units(structure, &devices);
    let (unit, spec, _) = held_apart(lib, &devices, &units, units.by_name.get(&spec.unit.as_deref())?, spec, &decl);
    let mut on = vec![];
    for member in unit {
        for (d, a) in choose(lib, &devices, member, &spec, &decl, &mut vec![]).ok()? {
            on.push(format!("`{}` on `{}`", lib.apis()[a].0, devices.slots[d].name));
        }
    }
    Some(on.join(", "))
}

/// What node `spec` is made of, or why that is not known; what else is refused of it, used or not, in
/// `errors`.
fn made_of(
    structure: &BuiltStructure,
    lib: &Library,
    given: Given,
    units: &Units,
    devices: &Devices,
    spec: &NodeSpec,
    errors: &mut Vec<Invalid>,
) -> Result<MadeOf, Invalid> {
    let wrong = |why: Why, e: String| Invalid::new(why, &spec.id, e);
    let id = &spec.id;
    let system = SystemNode::of(given, id);
    let decl = system
        .map(|s| s.component(given, lib))
        .or_else(|| crate::parts::component(lib, structure, spec))
        .ok_or_else(|| wrong(Why::Unknown, format!("no component `{}` in the library", spec.component)))?;
    check_declaration(&decl, lib).map_err(|e| wrong(Why::Part, format!("component `{}` declares itself wrongly: {e}", spec.component)))?;
    // As it is declared: the members its ports stand as here state nothing of their own. What the
    // system places itself hands on what is said, and is no receiver.
    let listed = if system.is_none() { lib.component(&spec.component) } else { None };
    if let Some(why) = listed.and_then(|c| crate::model::receiver_misfit(&c)) {
        return Err(wrong(Why::Part, format!("component `{}`: {why}", spec.component)));
    }
    let (mut decl, mut own, left_out) = crate::features::strip(decl, &structure.without(id));
    // The functions of it this part of the structure holds, where another holds the rest.
    if let Some(half) = structure.half(id) {
        let (held, kept) = decl.holding(&half.functions);
        (decl, own) = (held, kept.into_iter().map(|k| own[k]).collect());
        // What is kept on disk is kept and given back by one part: the one writing it.
        let written = |output: &str| decl.outputs.iter().position(|o| o.name == output).is_some_and(|p| decl.functions.iter().any(|f| f.writes_output(p)));
        if let Some((input, output)) = decl.inputs.iter().find_map(|i| Some((i.name, i.kept_as?))).filter(|(_, o)| !written(o)) {
            errors.push(wrong(Why::Conflict, format!(
                "its input `{input}` is given back what `{output}` was kept as on disk, and a function reading it runs apart from the one writing `{output}`, in another part of the structure: what is kept is given back in the part that keeps it"
            )));
        }
    }
    let unit = if system.is_some() { Some(&units.host) } else { units.by_name.get(&spec.unit.as_deref()) };
    if unit.is_none() {
        errors.push(wrong(Why::Unknown, format!("no unit `{}`", spec.unit.as_deref().unwrap_or_default())));
    }
    let apart = if structure.half(id).is_some() || crate::own::is_taking(id) { unit.map(|unit| held_apart(lib, devices, units, unit, spec, &decl)) } else { None };
    let (unit, spec) = apart.as_ref().map_or((unit, spec), |(unit, spec, _)| (Some(*unit), spec));
    let on_host = apart.as_ref().is_some_and(|a| a.2);
    let group = system.is_none() && !on_host && spec.unit.as_deref().and_then(|u| structure.topology.unit(u)).is_some_and(UnitSpec::is_group);
    let (mut chosen, mut unfit) = (vec![], vec![]);
    for member in unit.into_iter().flatten() {
        let on = match choose(lib, devices, member, spec, &decl, &mut unfit) {
            Ok(on) => on,
            Err(e) => {
                errors.push(e);
                chosen.clear();
                break;
            }
        };
        if group && on.len() > 1 {
            errors.push(wrong(Why::Placement, "is on a work group, whose members each run it on one device; it names several".into()));
            chosen.clear();
            break;
        }
        chosen.extend(on);
    }
    let homeless = !unfit.is_empty();
    let before = unfit.len();
    if group || chosen.len() > 1 {
        unfit.extend(splits(&decl, group).err().map(|e| Invalid::new(Why::Unfit, id, e)));
    }
    if group && chosen.len() > 1
        && let Some(f) = decl.functions.iter().find(|f| matches!(f.domain, Domain::Items { .. }))
        && let Some((name, _)) = chosen.iter().map(|&(_, a)| &lib.apis()[a]).find(|(_, a)| !a.facts.native)
    {
        unfit.push(Invalid::new(Why::Unfit, id, format!("is on a work group, and `{}` runs over the items of a piece, which `{name}` has no way to be given", f.name)));
    }
    // Not run in shares, it has nothing to say of where the others would run: the checks after
    // go on with the first.
    if unfit.len() > before {
        chosen.truncate(1);
    }
    Ok((Planned { decl, own, chosen, unfit, homeless, knobs: Knobs::default() }, left_out))
}

/// The knobs of node `spec`, declared as `decl`: each it sets checked (a knob it declares) and
/// taken to its steps ([`crate::model::as_read`]), and the forms of the types it writes, the
/// precision asked of them held against the loss it states on `devices`, those it runs on.
fn knobs_of(
    lib: &Library,
    structure: &BuiltStructure,
    spec: &NodeSpec,
    decl: &Component,
    devices: &[&str],
    errors: &mut Vec<Invalid>,
) -> Knobs {
    let mut knobs = crate::parts::knobs(
        Knobs { without: structure.without(&spec.id), ..default_knobs(decl) },
        decl,
        &structure.held(&spec.id),
    );
    for (name, value) in &spec.knobs {
        match knobs.values.iter_mut().find(|(n, _)| n == name) {
            Some(k) => k.1 = crate::model::as_read(&decl.knobs, name, *value),
            None => errors.push(Invalid::new(Why::Unknown, &spec.id, format!("`{}` has no knob `{name}`", spec.component))),
        }
    }
    let departs = crate::Departs::of(decl, &knobs.values, &knobs.without);
    // The form of a type it writes counts as asked by it: a change of the form's knobs
    // recompiles every writer of the type.
    // Refused in an API it has code in whose extension states no code of the form.
    for (port, form) in decl.outputs.iter().filter_map(|p| Some((p.name, p.form_asked()?))) {
        let values = form.values(&knobs);
        if let Some(why) = (form.lacks)(&values) {
            errors.push(Invalid::new(Why::Value, &spec.id, format!("`{port}` is of `{}`, whose form cannot be made: {why}", form.name)));
        } else if let Some(why) = form.loses(&values, decl.loss, &departs, devices) {
            errors.push(Invalid::new(Why::Value, &spec.id, format!("`{port}` is of `{}`, and {why}", form.name)));
        }
        for (api, a) in lib.apis() {
            if lib.has_code(decl, api) && form.in_api(a.forms).is_none() {
                errors.push(Invalid::new(
                    Why::Part,
                    &spec.id,
                    format!("`{port}` is of `{}`, which states a form; the extension of API `{api}` holds no code of it", form.name),
                ));
            }
        }
    }
    // A scatter combined as its element's type states: refused where the type states none,
    // and in an API it has code in whose extension holds no code of the type's combine.
    for f in &decl.functions {
        for w in &f.writes {
            let Write::Output { port, how: Out::Scatter(Combine::Stated, _) } = *w else { continue };
            let p = &decl.outputs[port];
            let Some(c) = p.stored.and_then(|s| s.combine) else {
                let why = format!("`{}` scatters into `{}` as its type states, and `{}` states no combine", f.name, p.name, p.category_name());
                errors.push(Invalid::new(Why::Part, &spec.id, why));
                continue;
            };
            for (api, a) in lib.apis() {
                if lib.has_code(decl, api) && c.in_api(a.combines).is_none() {
                    errors.push(Invalid::new(
                        Why::Part,
                        &spec.id,
                        format!("`{}` is of `{}`, which combines by `{}`; the extension of API `{api}` holds no code of it", p.name, p.category_name(), c.name),
                    ));
                }
            }
        }
    }
    knobs
}

/// Adds node `spec`, declared as `decl` with `knobs`, on `engines`; its object is made later.
fn add_node(m: &mut Making, given: Given, spec: &NodeSpec, decl: Component, knobs: Knobs, engines: Vec<usize>) {
    let system = SystemNode::of(given, &spec.id);
    let component = if system.is_some() { "" } else { &spec.component };
    let object = system.map_or(Object::Component, Object::System);
    m.add((spec.id.clone(), component), decl, knobs, object, engines);
}

/// Whether the band `f` states fits its other facts and the APIs it has code for: at least one
/// call; above one, over items or a grid (a band is consecutive calls of a domain's order),
/// reading nothing at its own index (a band's calls wait for each other, so none is computed in
/// place of a read), its dynamic form its node's own `call`, and at most each API's band.
fn band(c: &crate::Component, f: &crate::FnDecl, lib: &Library) -> Result<(), String> {
    let name = f.name;
    if f.band == 0 {
        return Err(format!("mismatch of facts: `{name}` runs its calls in bands of 0 calls"));
    }
    if f.band == 1 {
        return Ok(());
    }
    let band = f.band;
    if matches!(f.domain, Domain::Once | Domain::Open) {
        return Err(format!(
            "mismatch of facts: `{name}` runs its calls in bands of {band}, and is over {:?}, which has no order of calls to band (a band is over items or a grid)",
            f.domain
        ));
    }
    if let Some(input) = f.reads.iter().find_map(|r| match *r {
        Read::Input { input, how: Access::AtOwn } => Some(input),
        _ => None,
    }) {
        return Err(format!(
            "mismatch of facts: `{name}` runs its calls in bands of {band} and reads input `{}` at its own index (a band reads its inputs at any index)",
            c.inputs[input].name
        ));
    }
    for api in &f.apis {
        let Some((_, decl)) = lib.apis().iter().find(|(n, _)| n == api) else { continue };
        if band > decl.facts.band {
            return Err(format!(
                "`{name}` runs its calls in bands of {band}, and API `{api}` runs bands of at most {}",
                decl.facts.band
            ));
        }
    }
    Ok(())
}

/// What a component must say of itself for the system to drive it (in `lib`'s APIs).
pub(crate) fn check_declaration(c: &crate::Component, lib: &Library) -> Result<(), String> {
    if let Some(k) = c.knobs.iter().find(|k| crate::model::NODE_KNOBS.iter().any(|d| d.name == k.name)) {
        return Err(format!("it declares a knob `{}`, which the system itself gives a node", k.name));
    }
    // A function names a port by a role the component gave none ([`crate::Role`]).
    if let Some(why) = &c.misnamed {
        return Err(why.clone());
    }
    if let Some(why) = crate::lists::misfit(c).or_else(|| super::kept_data::misfit(c)) {
        return Err(why);
    }
    let sizes = c.functions.iter().flat_map(|f| f.extents().map(move |e| (format!("in `{}`", f.name), e)));
    if let Some((_, why)) = crate::model::stated_twice(sizes) {
        return Err(why);
    }
    for input in &c.inputs {
        let Some(own) = input.reads_own else { continue };
        let output = c.outputs.iter().find(|o| o.name == own);
        // Or what its runs take at an input, handed on in its stored form.
        let Some(output) = output.or_else(|| c.inputs.iter().find(|i| i.name == own && i.reads_own.is_none() && i.stored.is_some())) else {
            return Err(format!("input `{}` reads its node's output `{own}`, which does not exist", input.name));
        };
        if output.ty != input.ty {
            return Err(format!(
                "input `{}` reads its node's output `{own}`, which carries {}, and takes {}",
                input.name, output.category_name(), input.category_name()
            ));
        }
        if input.list || input.kept_as.is_some() || input.starts_as.is_some() {
            return Err(format!("input `{}` reads its node's output `{own}` and states that something else enters it", input.name));
        }
    }
    for (p, port) in c.outputs.iter().enumerate() {
        let writers = c.functions.iter().filter(|f| f.writes_output(p)).count();
        if writers != 1 {
            return Err(format!(
                "output `{}` is written by {writers} functions, not one",
                port.name
            ));
        }
    }
    for f in &c.functions {
        for r in &f.reads {
            if let Read::Input { input, .. } = r
                && *input >= c.inputs.len()
            {
                return Err(format!(
                    "`{}` reads input {input}, which does not exist",
                    f.name
                ));
            }
        }
        for w in &f.writes {
            if let Write::Unread { .. } = w {
                return Err(format!("`{}` states an output unread, which the compiler alone finds", f.name));
            }
            if let Write::Output { port, .. } = w
                && *port >= c.outputs.len()
            {
                return Err(format!(
                    "`{}` writes output {port}, which does not exist",
                    f.name
                ));
            }
        }
        for e in f.extents() {
            let input = match e {
                GridSize::Extent { input, .. } => input,
                GridSize::Knobs(shape) => {
                    let sized = || shape.of(&default_knobs(c));
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(sized)).map_err(|p| {
                        format!("`{}` states a grid's size from its node's knobs, which fails at their defaults: {}", f.name, panic_text(&*p))
                    })?;
                    continue;
                }
            };
            match c.inputs.get(input) {
                None => return Err(format!("`{}` states a grid's extent from input {input}, which does not exist", f.name)),
                Some(p) if p.stored.is_none() => {
                    return Err(format!("`{}` states a grid's extent from input `{}`, whose type has no stored form", f.name, p.name));
                }
                _ => {}
            }
        }
        if f.domain == Domain::Once
            && let Some(input) = f.reads.iter().find_map(|r| match *r {
                Read::Input { input, how: Access::AtOwn } => Some(input),
                _ => None,
            })
        {
            return Err(format!(
                "mismatch of facts: `{}` runs once a run and has no index, but states it reads input `{}` at its own index (it reads the whole of an input: at any index)",
                f.name, c.inputs[input].name
            ));
        }
        if let Some(port) = f.writes.iter().find_map(|w| match *w {
            Write::Output { port, how: Out::Whole(_) } => Some(port),
            _ => None,
        }) {
            let into = format!("mismatch of facts: `{}` writes the whole grid of `{}` by one call", f.name, c.outputs[port].name);
            if f.domain != Domain::Once {
                return Err(format!("{into}, and is over {:?}: a once-a-run function does", f.domain));
            }
            let native = |api: &str| lib.apis().iter().any(|(n, d)| *n == api && d.facts.native);
            if let Some(api) = f.apis.iter().find(|a| !native(a)) {
                return Err(format!("{into}, which its node's own code does, and lists `{api}`, which is not native"));
            }
        }
        band(c, f, lib)?;
        if let Some(chooses) = f.chooses
            && (f.domain != Domain::Once || f.writes != [Write::State] || !(0.0..=1.0).contains(&chooses.spread))
        {
            return Err(format!(
                "mismatch of facts: `{}` states that its state only chooses among equally good samplings, which a once-a-run function writing only state states, with a spread from 0 to 1",
                f.name
            ));
        }
        // A scatter of a combine its API runs the function several times per call for: the
        // function writes nothing but scatters.
        for api in &f.apis {
            let Some((_, decl)) = lib.apis().iter().find(|(n, _)| n == api) else { continue };
            let repeated = f.writes.iter().find_map(|w| match *w {
                Write::Output { port, how: Out::Scatter(k, _) } if decl.facts.repeats.contains(&k) => Some((port, k)),
                _ => None,
            });
            let other = f.writes.iter().find(|w| !matches!(w, Write::Output { how: Out::Scatter(..), .. }));
            if let (Some((port, k)), Some(other)) = (repeated, other) {
                let other = match *other {
                    Write::Output { port, .. } => format!("output `{}`", c.outputs[port].name),
                    _ => "its state".to_string(),
                };
                return Err(format!(
                    "`{}` scatters into `{}` with {k:?} in `{api}`, which runs such a function several times per call, so it writes nothing but scatters; it writes {other} too",
                    f.name, c.outputs[port].name
                ));
            }
        }
        if let Domain::Items { input } = f.domain
            && !f.reads_input(input)
        {
            return Err(format!(
                "`{}` runs over the items of input {input} without reading it",
                f.name
            ));
        }
    }
    // What its code calls and gives over its edges is what their types declare.
    let read = lib.apis().iter().filter(|(api, _)| c.code(api).is_some());
    read.filter_map(|(_, decl)| decl.misfit?(c)).next().map_or(Ok(()), Err)
}
