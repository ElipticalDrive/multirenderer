//! Placement checked: code for the engine each function runs on, values able to cross.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::{DynInstance, backend::Plan, model::{Access, Domain, Read, Use, Write}};
use super::{
    Call, NodeInstance, InstanceState,
    bind::open_function,
    engines::Engine,
    failure::{Invalid, Why},
    node_instances::{Given, Object, open_functions},
    rounds::Rounds,
};

/// The open functions whose callable value a native caller reads, with that caller's engine,
/// per shadow the engines holding words code calling it runs on, and what is refused unless
/// its node instance's object takes words ([`words_refused`]).
type Placed = (HashMap<Call, usize>, HashMap<usize, HashSet<usize>>, Vec<(usize, Invalid)>);

/// The refusals of placement only a node instance's object can give: each of `wanted` whose node
/// instance's object does not take words ([`DynInstance::takes_words`]). Those objects alone are
/// made for it, and kept in `objects` for the pipeline.
pub(super) fn words_refused(wanted: Vec<(usize, Invalid)>, objects: &mut [Object], instances: &[NodeInstance], given: Given) -> Vec<(usize, Invalid)> {
    let refused = |(n, refusal): (usize, Invalid)| match objects[n].made(&instances[n], given) {
        Ok(object) => (!object.takes_words()).then_some((n, refusal)),
        Err(e) => Some((n, e)),
    };
    wanted.into_iter().filter_map(refused).collect()
}

/// Checks that every function of `used` (what nothing reads never runs: [`super::fuse::used`]) has
/// code for the engine it runs on, that the engine offers what it does, that every optional function
/// required is offered or has a default there, and that every value read on another engine can
/// cross; returns the open functions whose callable value a native caller reads, with that caller's
/// engine, and the engines shadows are called on, and what it refuses, each with its node instance.
/// Where only a node instance's object can say whether it takes words, placement goes on as if it
/// did, the refusal kept for [`words_refused`]. What a node instance of `unsure` does or runs on is
/// not known: its functions are not placed, nor what it writes.
pub(super) fn place(
    plan: &Plan,
    engines: &[Engine],
    exec: &[Vec<usize>],
    states: &[InstanceState],
    unsure: &HashSet<usize>,
    used: &HashSet<Call>,
) -> (Placed, Vec<(usize, Invalid)>) {
    let mut p = Placing {
        plan,
        engines,
        exec,
        states,
        words: vec![],
        todo: vec![],
        native_open: HashMap::new(),
        shadow_engines: HashMap::new(),
        errors: vec![],
        lacking: HashSet::new(),
    };
    for (n, instance) in plan.instances.iter().enumerate().filter(|(n, _)| !unsure.contains(n)) {
        for (f, decl) in instance.decl.functions.iter().enumerate() {
            if decl.domain != Domain::Open && used.contains(&(n, f)) {
                p.todo.extend(exec[n].iter().map(|&e| (n, f, e)));
            }
        }
    }
    let mut seen = HashSet::new();
    while let Some((n, f, e)) = p.todo.pop() {
        if seen.insert((n, f, e)) && p.shadow(n, f, e) && p.function(n, f, e) {
            for r in &plan.instances[n].decl.functions[f].reads {
                if let Read::Input { input, how } = *r {
                    p.read(n, e, input, how);
                }
            }
        }
    }
    given_along(plan, &mut p.shadow_engines);
    p.errors.extend(ungiven(plan, engines, exec, &seen, used));
    ((p.native_open, p.shadow_engines, p.words), p.errors)
}

/// Refuses each input requiring an optional function its provider (or its type's empty value,
/// where it holds that in some runs) lacks where its type states no
/// default in an API the code calling it runs in, the first such API named: open functions run
/// where their callers run, whatever unit their own node instance is in (`placed`: each function
/// placed, with its engine); of an input no function placed calls, the APIs of its node instance's
/// own unit; of a node instance not `used`, which runs nowhere, any API at all.
fn ungiven(plan: &Plan, engines: &[Engine], exec: &[Vec<usize>], placed: &HashSet<(usize, usize, usize)>, used: &HashSet<Call>) -> Vec<(usize, Invalid)> {
    let mut refused = vec![];
    for (n, instance) in plan.instances.iter().enumerate() {
        let runs = used.iter().any(|c| c.0 == n);
        for (i, inp) in instance.decl.inputs.iter().enumerate() {
            let Some(slot) = instance.bound[i] else { continue };
            let empty = plan.empty.get(&slot).map(|&z| &plan.instances[z].decl.outputs[0].offers);
            let offered = |name: &'static str| instance.knobs.offered.contains(&(i, name));
            let lacks = |name: &'static str| !offered(name) || empty.is_some_and(|held| !held.contains(&name));
            let required = inp.uses.iter().filter(|(name, how)| *how == Use::Requires && lacks(name));
            let required: Vec<_> = required.filter_map(|(name, _)| inp.type_fn_named(name)).collect();
            if required.is_empty() {
                continue;
            }
            let calls = |f: usize| instance.decl.functions[f].reads.contains(&Read::Input { input: i, how: Access::Calls });
            let mut on: BTreeSet<usize> = placed.iter().filter(|x| x.0 == n && calls(x.1)).map(|x| x.2).collect();
            if on.is_empty() {
                on.extend(&exec[n]);
            }
            for f in required {
                let without = |e: &&usize| match &engines[**e] {
                    engine if runs && !engine.facts.native => !f.default.iter().any(|(a, _)| *a == engine.api),
                    _ => f.default.is_empty(),
                };
                if let Some(&e) = on.iter().find(without) {
                    let (name, id) = (f.name, &instance.id);
                    let provider = plan.writer.get(&plan.late_source(slot)).map_or(String::new(), |w| format!(" `{}`", plan.instances[w.0].id));
                    let who = match offered(name) {
                        true => format!("its type's empty value, held until a value of its provider{provider} comes,"),
                        false => format!("its provider{provider}"),
                    };
                    refused.push((n, Invalid::new(
                        Why::TypeMismatch,
                        id,
                        format!(
                            "requires `{name}` of {id}.{}, which {who} does not offer and its type has no default for in {}",
                            inp.name, engines[e].api
                        ),
                    )));
                }
            }
        }
    }
    refused
}

/// [`place`] under way.
struct Placing<'a> {
    plan: &'a Plan,
    engines: &'a [Engine],
    exec: &'a [Vec<usize>],
    states: &'a [InstanceState],
    /// Per node instance whose object must take words, the refusal if it does not.
    words: Vec<(usize, Invalid)>,
    /// (node instance, function, engine it runs on) still to visit: every non-open function, then
    /// the open functions they call, on their callers' engines.
    todo: Vec<(usize, usize, usize)>,
    native_open: HashMap<Call, usize>,
    shadow_engines: HashMap<usize, HashSet<usize>>,
    errors: Vec<(usize, Invalid)>,
    /// (node instance, engine) refused for features its code there lacks: refused once, not per
    /// function.
    lacking: HashSet<(usize, usize)>,
}

impl Placing<'_> {
    /// What function `f` of node instance `n` called on engine `e` asks for where `n` is a shadow;
    /// whether it runs there (it is none, or it does itself).
    fn shadow(&mut self, n: usize, f: usize, e: usize) -> bool {
        let (plan, instance, native) = (self.plan, &self.plan.instances[n], self.engines[e].facts.native);
        let Some(&o) = plan.shadow.get(&n) else { return true };
        let decl = &instance.decl.functions[f];
        // A shadow called by code holding words: its state is given on the caller's engine, and
        // the empty value's code is compiled in beside it. Called natively, its value is its
        // original's of the run before (a native value of open functions holds the state it
        // was made over), so the original's function runs.
        let empty = (0..instance.slots.len())
            .filter(|&p| decl.writes_output(p))
            .find_map(|p| plan.empty.get(&instance.slots[p]));
        // A shadow of what arrived from another pipeline is called natively as any node instance.
        if native && o != n {
            if empty.is_some() {
                self.todo.push((o, open_functions(&plan.instances[o].decl)[f], e));
            }
            return false;
        }
        let reads_state = instance.decl.functions.iter().any(|g| g.reads_state());
        // A state not read is not given. Else its open functions run where their caller runs,
        // over its state in a form its node gives: natively, from those words.
        if native && reads_state {
            let api = self.engines[e].api;
            self.words.push((n, Invalid::new(
                Why::Unfit,
                plan.name(n, f),
                format!("invalid in {api}: this node instance's functions are asked to run here, called natively by the node instance using them, but they arrive from another pipeline together with the node instance's state, which its node keeps in a layout only the node knows, and the node has no code to rebuild that state here; so this connection is invalid"),
            )));
        }
        if !native {
            self.shadow_engines.entry(n).or_default().insert(e);
            if let Some(&z) = empty {
                self.todo.push((z, 0, e));
            }
        }
        true
    }

    /// Checks that function `f` of node instance `n` can run on engine `e`: whether what it reads
    /// is left to check.
    fn function(&mut self, n: usize, f: usize, e: usize) -> bool {
        let (plan, instance, engine) = (self.plan, &self.plan.instances[n], &self.engines[e]);
        let decl = &instance.decl.functions[f];
        let (api, native) = (engine.api, engine.facts.native);
        if !instance.decl.runs_in(f, api, native) {
            self.errors.push((n, Invalid::new(Why::Unfit, plan.name(n, f), format!("runs on `{}` and has no `{api}` code", engine.device))));
            return false;
        }
        let lacks: Vec<&str> = instance.decl.lacks(api).into_iter().filter(|f| !instance.knobs.without.contains(f)).collect();
        if !lacks.is_empty() && self.lacking.insert((n, e)) {
            self.errors.push((n, Invalid::new(
                Why::Unfit,
                plan.name(n, f),
                format!(
                    "runs on `{}`, and its node's `{api}` code lacks {} that `{}` is made with: it would run as if without it",
                    engine.device,
                    match lacks.len() {
                        1 => format!("the feature {}", crate::features::named(lacks)),
                        _ => format!("the features {}", crate::features::named(lacks)),
                    },
                    instance.id,
                ),
            )));
            return false;
        }
        if decl.domain == Domain::Open {
            // It runs where its caller does, by a sibling's code if need be: its node instance stands
            // where its own does all the same.
            let elsewhere = |own: &str| self.exec[n].iter().map(|&at| &self.engines[at]).find(|at| at.api != own);
            if let Some((own, at)) = instance.decl.api.and_then(|own| Some((own, elsewhere(own)?))) {
                let node = instance.decl.listed.unwrap_or_default();
                let why = format!("stands on `{}` in `{}`, and `{node}` is written for `{own}` alone", at.device, at.api);
                if !self.errors.iter().any(|(of, e)| *of == n && e.reason == why) {
                    self.errors.push((n, Invalid::new(Why::Unfit, &instance.id, why)));
                }
                return false;
            }
            if native {
                self.native_open.insert((n, f), e);
            }
            // Called elsewhere than where its state lives: a caller holding words gets the
            // owner's words through the host (see `CompiledPipeline::state_on`), a native caller
            // gets them back as the node instance's state when the node instance can take them.
            if let Some(owner) = self.states[n].owner
                && owner != e
                && native
            {
                self.words.push((n, Invalid::new(
                    Why::Unfit,
                    plan.name(n, f),
                    format!(
                        "invalid in {api}: this node instance's functions are asked to run in {}, called natively by the node instance using them, but its state lives in {}, kept in a layout only its node knows, and the node has no code to rebuild that state here; so this connection is invalid",
                        engine.on(),
                        self.engines[owner].on()
                    ),
                )));
            }
        } else if !native {
            // Not open, it is asked once something read runs there.
            if let Some(Err(reason)) = engine.opened().map(|b| b.offers(plan, n, f)) {
                self.errors.push((n, Invalid::new(Why::Unfit, plan.name(n, f), reason)));
                return false;
            }
            for w in &decl.writes {
                if let Write::Output { port, .. } = *w {
                    let p = &instance.decl.outputs[port];
                    // A port of members is given no value (its members are).
                    if !p.has_members() && p.stored.and_then(|s| s.element(api)).is_none() {
                        self.errors.push((n, Invalid::new(
                            Why::Unfit,
                            plan.name(n, f),
                            format!("its output {} has no stored form in `{api}`", p.category_name()),
                        )));
                    }
                }
            }
        }
        true
    }

    /// Checks that a function of node instance `n` on engine `e` can read input `input` as `how`
    /// says: an open value called, a stored one read, and able to cross from where it is written.
    fn read(&mut self, n: usize, e: usize, input: usize, how: Access) {
        let (plan, instance, engine) = (self.plan, &self.plan.instances[n], &self.engines[e]);
        // An unconnected input is not read: the node instance sees it is not there.
        let Some(slot) = instance.bound[input] else { return };
        let (p, g) = plan.writer[&slot];
        match how {
            Access::Calls => self.todo.push((p, g, e)),
            // Written nowhere known, whether it crosses is not known.
            _ if self.exec[p].is_empty() => {}
            _ => {
                // Rust values pass between native engines as they are; anything else crosses as
                // words, which code holding words also needs a type for.
                let stored = instance.decl.inputs[input].stored;
                let ok = if engine.facts.native {
                    self.exec[p].iter().all(|&x| self.engines[x].facts.native) || stored.is_some()
                } else {
                    stored.and_then(|s| s.element(engine.api)).is_some()
                };
                if !ok {
                    self.errors.push((n, Invalid::new(
                        Why::Unfit,
                        format!("{}.{}", instance.id, instance.decl.inputs[input].name),
                        format!(
                            "{} is written in {}, read in {}, and has no stored form to cross: {}",
                            instance.decl.inputs[input].category_name(),
                            self.engines[self.exec[p][0]].on(),
                            engine.on(),
                            instance.decl.inputs[input].unsent().unwrap_or("none in an API here")
                        ),
                    )));
                }
            }
        }
    }
}

/// A shadow of a node instance made again for what crossed or arrived, or of another shadow, takes
/// its words on the engines it is called on: that node instance is given them there too (along a
/// chain of shadows, each).
fn given_along(plan: &Plan, shadow_engines: &mut HashMap<usize, HashSet<usize>>) {
    loop {
        let mut grew = false;
        for (s, es) in shadow_engines.clone() {
            let o = plan.shadow[&s];
            if o != s && plan.shadow.contains_key(&o) {
                let to = shadow_engines.entry(o).or_default();
                let before = to.len();
                to.extend(es);
                grew |= to.len() > before;
            }
        }
        if !grew {
            return;
        }
    }
}

/// Observed open functions: each called on a native engine its node instance runs on, every run,
/// its callable value handed out; or why it cannot be, from the facts.
pub(super) fn handles(
    plan: &Plan,
    engines: &[Engine],
    exec: &[Vec<usize>],
    states: &[InstanceState],
    dynamic: &[Box<dyn DynInstance>],
    native_open: &mut HashMap<(usize, usize), usize>,
    observed: Vec<(String, (usize, usize), usize)>,
) -> Vec<(String, Result<usize, String>)> {
    observed
        .into_iter()
        .map(|(name, (n, p), slot)| {
            let g = open_function(&plan.instances[n], p).expect("an open output has its function");
            let native = exec[n].iter().copied().find(|&e| engines[e].facts.native);
            let handle = match (native, states[n].owner) {
                (None, _) => Err(format!(
                    "`{}` runs in {}, which holds words: there an open function is code compiled into its callers, with no value to hand out",
                    plan.name(n, g),
                    engines[exec[n][0]].on()
                )),
                (Some(e), Some(owner)) if owner != e && !dynamic[n].takes_words() => Err(format!(
                    "`{}` is asked to be called in {}, called natively by the node instance using it, but its state lives in {}, kept in a layout only its node knows, and the node has no code to rebuild its state there; so this connection is invalid",
                    plan.name(n, g),
                    engines[e].on(),
                    engines[owner].on()
                )),
                // Made again over words given to it, its state known from them alone.
                (Some(e), _)
                    if plan.shadow.get(&n) == Some(&n)
                        && plan.instances[n].decl.functions.iter().any(|f| f.reads_state())
                        && !dynamic[n].takes_words() =>
                {
                    Err(format!(
                        "`{}` is asked to be called in {}, natively, over a state that crossed to it, kept in a layout only its node knows, and the node has no code to rebuild its state there; so this connection is invalid",
                        plan.name(n, g),
                        engines[e].on()
                    ))
                }
                (Some(e), _) => {
                    native_open.entry((n, g)).or_insert(e);
                    Ok(slot)
                }
            };
            (name, handle)
        })
        .collect()
}

/// The slots whose value the host reads when `schedule` runs: the outputs, and what native
/// or split functions read stored.
#[allow(clippy::too_many_arguments)]
pub(super) fn host_reads(
    plan: &Plan,
    exec: &[Vec<usize>],
    engines: &[Engine],
    schedule: &[(usize, usize)],
    native_open: &HashMap<(usize, usize), usize>,
    outputs: &[(String, usize)],
    rounds: &[Rounds],
    join_on_device: bool,
) -> HashSet<usize> {
    let mut reads: HashSet<usize> = outputs.iter().map(|o| o.1).collect();
    // Joined after each round: through the stored form on the host, unless written on one
    // engine whose back end joins rounds on its device, where the joined value is read only
    // after the rounds, if at all (where the options let rounds join on the device).
    let mut on_device = HashSet::new();
    for &(slot, _) in rounds.iter().flat_map(|r| &r.collect) {
        match exec[plan.writer[&slot].0][..] {
            [e] if join_on_device && !engines[e].facts.native && engines[e].opened().is_some_and(|b| b.joins()) => on_device.insert(slot),
            _ => reads.insert(slot),
        };
    }
    for &(n, f) in schedule.iter().chain(native_open.keys()) {
        if exec[n].len() > 1 || exec[n].iter().any(|&e| engines[e].facts.native) {
            let node = &plan.instances[n].decl;
            let decl = &node.functions[f];
            for r in &decl.reads {
                if let Read::Input { input, how } = *r
                    && how != Access::Calls
                    && let Some(slot) = plan.instances[n].bound[input]
                {
                    reads.insert(slot);
                }
            }
            // The values grids' extents are stated from, read on the host.
            reads.extend(decl.extents(&node.outputs).filter_map(|e| plan.instances[n].bound[e.input()?]));
        }
    }
    reads.retain(|s| !on_device.contains(s));
    reads
}
