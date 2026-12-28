//! A pipeline compiled anew from a running one (an edge observed, or no longer; another pipeline
//! handed to it: [`super::handed`]), taking over what runs.

use std::{
    collections::{HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind},
};

use crate::{Node, DynInstance, Port, backend::{Plan, PlanInstance}, pipeline::{BuiltPipeline, End}, input::InputElement};
use super::{CompiledPipeline, Slot, Source, engines::Engine, failure::{Invalid, Why, panic_text}};

/// Per node instance and per slot of a pipeline compiled anew, the same one of the running compiled
/// pipeline it takes over from ([`CompiledPipeline::mapping`]).
pub(crate) struct Mapping {
    pub(super) instances: Vec<Option<usize>>,
    pub(super) slots: Vec<Option<usize>>,
    /// The node instances of both whose ports carry other types or hold other parts than before
    /// ([`crate::parts`]), or whose code chooses otherwise (by a feature, say): their objects are
    /// made anew, given their state.
    anew: Vec<usize>,
    /// The node instances starting over, made of something now made otherwise
    /// ([`CompiledPipeline::otherwise`]): their values and declared state start as compiled; other
    /// objects are kept, but of a node instance that is of another node now.
    pub(super) fresh: Vec<usize>,
    /// The node instances made otherwise, and all made of them, gates and arriving node instances
    /// too.
    pub(super) otherwise: Vec<usize>,
    /// The node instances the running compiled pipeline had, by id, whatever became of them.
    pub(super) had: HashSet<usize>,
    /// What runs there is another section's, some of whose node instances come here: on engines of
    /// its own, so what they hold crosses as words, but for what their objects hold.
    pub(super) apart: bool,
    /// Per far machine's run of both, its inputs (by index) whose values are made otherwise: told
    /// it as this pipeline is made ready ([`crate::far`]).
    crossing: Vec<(usize, Vec<usize>)>,
}

/// What a pipeline took over of node instances that ran in other sections than the one it goes on
/// from ([`CompiledPipeline::brings`]).
#[derive(Default)]
pub(crate) struct Brought {
    /// The node instances those sections had, whatever became of them.
    had: HashSet<usize>,
    /// Those going on.
    instances: HashSet<usize>,
    /// Those starting over ([`Mapping::fresh`]).
    fresh: Vec<usize>,
}

/// Whether ports `a` and `b` (one port, compiled twice) carry the same: one type, holding the
/// same parts (which one Rust type may hold any set of). What an input node states is a request,
/// no part of the value ([`crate::parts::given_bits`]): who chooses by it is found by its choice.
fn carries_alike(a: &Port, b: &Port) -> bool {
    let given = crate::parts::given_bits;
    a.ty == b.ty && given(a) == given(b)
}

/// Whether an object made for `a` is one made for `b` (a node instance, compiled twice): their
/// ports carry the same and their code chooses the same.
fn made_alike(a: &PlanInstance, b: &PlanInstance) -> bool {
    let alike = |(a, b): (&Port, &Port)| a.name == b.name && carries_alike(a, b);
    let ports = |a: &[Port], b: &[Port]| a.len() == b.len() && a.iter().zip(b).all(alike);
    ports(&a.decl.inputs, &b.decl.inputs) && ports(&a.decl.outputs, &b.decl.outputs) && a.decl.api == b.decl.api && a.knobs.choose_alike(&b.knobs)
}

/// Whether a node instance so declared has a state.
pub(super) fn stateful(decl: &Node) -> bool {
    decl.functions.iter().any(|f| f.writes_state())
}

impl CompiledPipeline {
    /// What slot `s` holds, by names another pipeline of the same node instances has too: the id of
    /// the node instance writing it, the output, and from how many runs before.
    fn wired(&self, s: usize) -> Option<(&str, &str, usize)> {
        let (mut at, mut before) = (s, 0);
        while let Some(&from) = self.plan.late.get(&at).or(self.plan.copies.get(&at)) {
            before += usize::from(self.plan.late.contains_key(&at));
            at = from;
        }
        let instance = &self.plan.instances[self.plan.writer.get(&at)?.0];
        let port = instance.slots.iter().position(|&o| o == at)?;
        Some((&instance.id, instance.decl.outputs[port].name, before))
    }

    /// Whether node instance `n` is of the node that node instance `m` of `old` is of: that of its
    /// name, or, of one a pipeline defines, run again since, the one so made
    /// ([`crate::pipeline::Defined`]): one holding values may hold others; or a sibling keeping its
    /// state in the same layout ([`Node::goes_on_as`]).
    fn same_node(&self, n: usize, old: &CompiledPipeline, m: usize) -> bool {
        let (new, was) = (&self.plan.instances[n], &old.plan.instances[m]);
        match (&new.decl.defined, &was.decl.defined) {
            (Some(a), Some(b)) if self.lib.identity() != old.lib.identity() => a.same(b),
            (Some(_), None) | (None, Some(_)) => false,
            _ => new.node == was.node || new.decl.goes_on_as(&was.decl),
        }
    }

    /// Whether node instance `n`, with a state, has other outputs than node instance `m` of `old`, the
    /// one of its id: a feature switched may bring readers of other parts of what it gives, and its
    /// object is made for those read.
    fn gives_others(&self, n: usize, old: &CompiledPipeline, m: usize) -> bool {
        let (new, was) = (&self.plan.instances[n].decl, &old.plan.instances[m].decl);
        stateful(new) && !new.outputs.iter().map(|p| p.name).eq(was.outputs.iter().map(|p| p.name))
    }

    /// What node instance `n` reads on its input `k`: the node instance, its output, and from how
    /// many runs before; none of an asynchronous edge, whose value another section makes or this
    /// one.
    fn reads(&self, n: usize, k: usize) -> Option<(&str, &str, Option<usize>)> {
        let slot = self.plan.instances[n].bound[k]?;
        let (id, output, before) = self.wired(slot)?;
        let arriving = self.plan.writer.get(&slot).and_then(|w| self.known.stands_for(w.0));
        let asynchronous = arriving.is_some() || self.across.contains(&(n, k));
        Some((arriving.unwrap_or(id), output, (!asynchronous).then_some(before)))
    }

    /// The inputs (by index) node instance `n` reads something else on than node instance `m` of
    /// `old`, the same one, does on its input of that name; none of those only its wishes go by
    /// ([`crate::Node::only_wishes_by`]). An asynchronous edge is the same one whether its ends are
    /// of one section or of two.
    fn rewired(&self, n: usize, old: &CompiledPipeline, m: usize) -> Vec<usize> {
        let (new, was) = (&self.plan.instances[n], &old.plan.instances[m]);
        let other = |&k: &usize| {
            let named = |p: &Port| p.name == new.decl.inputs[k].name;
            let Some(i) = was.decl.inputs.iter().position(named) else { return false };
            match (self.reads(n, k), old.reads(m, i)) {
                (Some((a, o, now)), Some((b, p, before))) => (a, o) != (b, p) || now != before && now.is_some() && before.is_some(),
                (now, before) => now != before,
            }
        };
        (0..new.bound.len()).filter(|&k| !new.decl.only_wishes_by(k)).filter(other).collect()
    }

    /// The node instances whose value, over the edge a node instance reads it by (late ones too),
    /// node instance `n` is made of: none of those only asking it for something
    /// ([`crate::asking`]), or only its wishes go by.
    fn sources_of(&self, n: usize) -> impl Iterator<Item = usize> + '_ {
        self.made_by(n).map(|(_, w)| w)
    }

    /// [`CompiledPipeline::sources_of`], each with the slot it is read in.
    pub(super) fn made_by(&self, n: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        let instance = &self.plan.instances[n];
        let asks = |port: &Port| crate::asking::hears(&End { instance: instance.id.clone(), port: port.name.into() }, &instance.decl);
        let bound = instance.decl.inputs.iter().zip(&instance.bound).enumerate();
        let bound = bound.filter(move |(k, (port, _))| !asks(port) && !instance.decl.only_wishes_by(*k));
        bound.filter_map(|(_, (_, s))| Some(((*s)?, self.plan.writer.get(&self.plan.late_source((*s)?))?.0)))
    }

    /// The node instances made of one of `seeds`, directly or through others, over late edges too,
    /// past gates and through other sections, and in the state a node instance is made again with;
    /// a seed only where it is itself so.
    pub(super) fn made_of(&self, seeds: &[usize]) -> HashSet<usize> {
        let mut readers: HashMap<usize, Vec<usize>> = HashMap::new();
        for n in 0..self.plan.instances.len() {
            self.sources_of(n).for_each(|w| readers.entry(w).or_default().push(n));
        }
        // What a shadow is of, itself made of what its original is.
        let shadows = self.plan.shadow.iter().map(|(&shadow, &of)| (shadow, of));
        let past = self.over_gates.iter().flat_map(|c| c.shadows.iter().copied().zip(c.closure.iter().copied()));
        // What this section gives comes back through others at an arriving node instance.
        for (shadow, of) in shadows.chain(past).chain(self.known.back().map(|(of, n)| (n, of))) {
            readers.entry(of).or_default().push(shadow);
        }
        let mut found = HashSet::new();
        let mut todo = seeds.to_vec();
        while let Some(n) = todo.pop() {
            for &r in readers.get(&n).into_iter().flatten() {
                if found.insert(r) {
                    todo.push(r);
                }
            }
        }
        found
    }

    /// Whether node instance `n` holds a state the runs do not keep up: a function writing it is
    /// left out of them, as nothing reads what is made of it ([`super::fuse::fused_schedule`]).
    pub(super) fn idle(&self, n: usize) -> bool {
        let functions = self.plan.instances[n].decl.functions.iter().enumerate();
        functions.filter(|(_, f)| f.writes_state()).any(|(f, _)| !self.schedule.contains(&(n, f)))
    }

    /// Node instance `n` as a far machine's run, where it is one.
    pub(super) fn far_run(&self, n: usize) -> Option<&crate::far::Running> {
        self.dynamic[n].as_any().downcast_ref()
    }

    /// Of `instances`, this pipeline's node instances' ones in `old`: the node instances of another
    /// node now or reading something else, and with them those without other features. A far
    /// machine's run is one made otherwise where a node instance there is. An arriving node
    /// instance never is: what it stands for is made in another section, and its values say
    /// themselves what they are ([`super::since`]).
    pub(super) fn changed(&self, old: &CompiledPipeline, instances: &[Option<usize>]) -> [Vec<(usize, usize)>; 2] {
        let both = || instances.iter().enumerate().filter_map(|(n, m)| Some((n, (*m)?))).filter(|&(n, _)| !self.known.arrives(n));
        let (new, was) = (&self.plan.instances, &old.plan.instances);
        let node = |n: usize, m: usize| !self.same_node(n, old, m) || self.gives_others(n, old, m);
        let other = |n: usize, m: usize| node(n, m) || !self.rewired(n, old, m).is_empty();
        let there = |n: usize, m: usize| self.far_run(n).zip(old.far_run(m)).is_some_and(|(a, b)| a.made_otherwise(b));
        let others: Vec<(usize, usize)> = both().filter(|&(n, m)| other(n, m)).collect();
        let without = |n: usize, m: usize| new[n].knobs.without != was[m].knobs.without || there(n, m);
        let changed = both().filter(|&(n, m)| without(n, m) || others.contains(&(n, m))).collect();
        [others, changed]
    }

    /// The far machines' runs among its node instances.
    pub(super) fn far_runs(&self) -> impl Iterator<Item = &crate::far::Running> {
        (0..self.plan.instances.len()).filter_map(|n| self.far_run(n))
    }

    /// Of this pipeline taking over from `old`, `instances` its node instances' ones there: the
    /// node instances made otherwise themselves (of another node, without other features, of those
    /// they declare, or reading something else), and those starting over with them: made of one of
    /// those, in either pipeline, or made otherwise in more than their features, or holding a state
    /// `old` did not keep up and this does ([`CompiledPipeline::idle`]). A node instance only one
    /// of the two has is no such: observing an edge may bring input nodes, and a node instance
    /// reading what a feature brings declares it. Then every node instance of either kind, gates
    /// too.
    /// `beside`: node instances made otherwise than in other sections they come from.
    fn otherwise(&self, old: &CompiledPipeline, instances: &[Option<usize>], beside: &[usize]) -> (Vec<usize>, Vec<usize>, HashSet<usize>) {
        let both = || instances.iter().enumerate().filter_map(|(n, m)| Some((n, (*m)?)));
        let (new, was) = (&self.plan.instances, &old.plan.instances);
        let [others, changed] = self.changed(old, instances);
        let bound = |instance: &PlanInstance| -> Vec<bool> { (0..instance.bound.len()).filter(|&k| !instance.decl.only_wishes_by(k)).map(|k| instance.bound[k].is_some()).collect() };
        let rebound = |n: usize, m: usize| changed.contains(&(n, m)) && bound(&new[n]) != bound(&was[m]);
        // With the input nodes a caller on another machine says are.
        let given = |instances: &[PlanInstance]| -> Vec<usize> {
            (0..instances.len()).filter(|&n| old.caller.otherwise.contains(&instances[n].id)).collect()
        };
        let of = self.made_of(&changed.iter().map(|c| c.0).chain(given(new)).chain(beside.iter().copied()).collect::<Vec<_>>());
        let of_old = old.made_of(&changed.iter().map(|c| c.1).chain(given(was)).collect::<Vec<_>>());
        let all = both().filter(|c| of.contains(&c.0) || of_old.contains(&c.1) || changed.contains(c)).map(|c| c.0).collect();
        // A state the runs did not keep up, nothing reading it, is as it was left: read again, it
        // starts over as one made anew, given what is held now.
        let left = |n: usize, m: usize| old.idle(m) && !self.idle(n);
        let fresh = both().filter(|&(n, m)| of.contains(&n) || of_old.contains(&m) || rebound(n, m) || others.contains(&(n, m)) || left(n, m));
        // Never one the caller has a hand on, as a gate: its state is its link.
        let fresh = fresh.map(|(n, _)| n).filter(|n| !self.hands_on.contains(n)).collect();
        (changed.into_iter().map(|c| c.0).collect(), fresh, all)
    }

    /// Whether it runs on `engines`, and any more after them: compiled beside a pipeline on those,
    /// it may have opened more.
    pub(super) fn on_engines(&self, engines: &[Engine]) -> bool {
        let same = |(a, b): (&Engine, &Engine)| (a.api, a.device) == (b.api, b.device);
        engines.len() <= self.engines.len() && engines.iter().zip(&self.engines).all(same)
    }

    /// Whether node instance `m` of `old` only stood there for node instance `n`, which is of this
    /// section now: what ran is another section's.
    fn arrived_there(&self, n: usize, old: &CompiledPipeline, m: usize) -> bool {
        old.known.arrives(m) && !self.known.arrives(n)
    }

    /// Whether node instance `n` goes on from node instance `m` of `old`, the one of its id in a
    /// section it is no more of: as an input node of both, or holding the same functions of its
    /// node, its state's among them if it has one. What the system makes anew each run (an arriving
    /// node instance, one made again) or holds between two calls of one run (a gate) has nothing to
    /// go on with.
    fn comes_from(&self, n: usize, old: &CompiledPipeline, m: usize) -> bool {
        let (new, was) = (&self.plan.instances[n], &old.plan.instances[m]);
        let gives = |p: &CompiledPipeline, n: usize| p.dynamic[n].as_any().is::<crate::input::Giver>();
        let own = |p: &CompiledPipeline, n: usize| !p.plan.shadow.contains_key(&n) && (!p.plan.instances[n].node.is_empty() || p.far_run(n).is_some());
        let far = self.far_run(n).is_some() && old.far_run(m).is_some();
        let shared = || new.decl.functions.iter().any(|f| was.decl.functions.iter().any(|g| g.name == f.name));
        gives(self, n) && gives(old, m)
            || own(self, n) && own(old, m) && (far || !self.same_node(n, old, m) || shared() && stateful(&new.decl) == stateful(&was.decl))
    }

    /// Of the node instances this pipeline has of `old`, a pipeline it brings node instances from
    /// where `apart` ([`CompiledPipeline::mapping`]), those made otherwise.
    pub(crate) fn changed_since(&self, old: &CompiledPipeline, apart: bool) -> Vec<usize> {
        let mut by_id: HashMap<&str, usize> = HashMap::new();
        old.plan.instances.iter().enumerate().for_each(|(m, instance)| _ = by_id.entry(&instance.id).or_insert(m));
        let mut seen = HashSet::new();
        let first = self.plan.instances.iter().enumerate().map(|(n, instance)| {
            let m = by_id.get(&*instance.id).copied().filter(|_| seen.insert(&instance.id));
            m.filter(|&m| if apart { self.comes_from(n, old, m) } else { !self.arrived_there(n, old, m) })
        });
        let [_, changed] = self.changed(old, &first.collect::<Vec<_>>());
        changed.into_iter().map(|c| c.0).collect()
    }

    /// Per node instance and per slot of this pipeline, the same one of `old` (a pipeline compiled
    /// beside it, on its engines and any more), where it has one: node instances by id
    /// (the k-th of an id the k-th), an output's slot by its node instance and port, a late slot or
    /// a copy by the slot it carries: the one the same input read, else, for a reader `old` had
    /// not, the first carrying it (so several may have the same one). A slot whose value holds
    /// other parts than before has none; nor has one of a node instance made otherwise; those
    /// of a node instance starting over ([`CompiledPipeline::otherwise`]) are emptied as it takes
    /// over. A node instance starting over whose state is declared has no node instance, nor has
    /// one of another node now, nor one with a state read in other parts than before
    /// ([`CompiledPipeline::gives_others`]), nor one the pipeline gives other knobs (as one whose
    /// knob is set: its state alone starts over). Refused where engines are missing, or one to be
    /// made anew ([`Mapping`]) keeps its state where it cannot be copied from. `apart`: `old` runs
    /// another section than the one this goes on
    /// from, some of whose node instances come here ([`CompiledPipeline::comes_from`]), on engines
    /// of its own. `beside`: the node instances made otherwise than in the other sections this
    /// pipeline's come from.
    pub(super) fn mapping(&self, old: &CompiledPipeline, apart: bool, beside: &[usize]) -> Result<Mapping, String> {
        if !apart && !self.on_engines(&old.engines) {
            return Err("compiled anew, it has other engines than before".into());
        }
        let mut seen: HashMap<&str, usize> = HashMap::new();
        let mut by_id: HashMap<(&str, usize), usize> = HashMap::new();
        for (m, instance) in old.plan.instances.iter().enumerate() {
            let k = seen.entry(&instance.id).or_default();
            by_id.insert((&instance.id, *k), m);
            *k += 1;
        }
        seen.clear();
        let mut instances = vec![None; self.plan.instances.len()];
        let mut slots = vec![None; self.slots.len()];
        let mut had = HashSet::new();
        // Per slot an input reads, the one the same input of the running compiled pipeline reads.
        let mut read_as: HashMap<usize, usize> = HashMap::new();
        for (n, instance) in self.plan.instances.iter().enumerate() {
            let k = seen.entry(&instance.id).or_default();
            let m = by_id.get(&(instance.id.as_str(), *k)).copied();
            *k += 1;
            let Some(m) = m.filter(|&m| !apart || self.comes_from(n, old, m)) else { continue };
            had.insert(n);
            if self.arrived_there(n, old, m) {
                continue;
            }
            // Its ports by their names: one made otherwise may have others, as a far machine's run
            // whose values are no longer the same, or one read in other parts.
            let was = &old.plan.instances[m];
            instances[n] = Some(m);
            let named = |ports: &[Port], name: &str| ports.iter().position(|p| p.name == name);
            for (port, &s) in instance.decl.outputs.iter().zip(&instance.slots) {
                slots[s] = named(&was.decl.outputs, port.name).map(|p| was.slots[p]);
            }
            for (port, &s) in instance.decl.inputs.iter().zip(&instance.bound) {
                let read = named(&was.decl.inputs, port.name).and_then(|p| was.bound[p]);
                read_as.extend(s.zip(read));
            }
        }
        let (changed, fresh, all) = self.otherwise(old, &instances, beside);
        let runs = (0..instances.len()).filter(|&n| instances[n].is_some() && self.far_run(n).is_some());
        let made_otherwise = |s: usize| self.plan.writer.get(&self.plan.late_source(s)).is_some_and(|w| all.contains(&w.0));
        let crossing = runs.map(|n| {
            let rewired = instances[n].map_or(vec![], |m| self.rewired(n, old, m));
            let bound = self.plan.instances[n].bound.iter().enumerate();
            (n, bound.filter(|(k, s)| s.is_some_and(made_otherwise) || rewired.contains(k)).map(|(k, _)| k).collect())
        });
        let crossing = crossing.collect();
        for &n in changed.iter().filter(|n| !fresh.contains(n)) {
            // Open functions of a node instance keeping its state go on over it.
            let of = self.plan.instances[n].slots.iter();
            of.filter(|&&s| self.plan.ports[s].stored.is_some()).for_each(|&s| slots[s] = None);
        }
        for n in 0..instances.len() {
            let Some(m) = instances[n] else { continue };
            let (instance, was) = (&self.plan.instances[n], &old.plan.instances[m]);
            let over = fresh.contains(&n) && stateful(&instance.decl);
            // A node instance made again takes its knobs with its original's state.
            let given_others = || instance.knobs.values != was.knobs.values && self.made_again_for(n).is_none();
            if over || !self.same_node(n, old, m) || self.gives_others(n, old, m) || given_others() {
                instances[n] = None;
            }
        }
        // Late slots and copies, by what they carry (late ones carrying late ones in turn). Those
        // of one source may differ, one reader's grid fitted: each is its own reader's.
        let carried = [(&self.plan.late, &old.plan.late), (&self.plan.copies, &old.plan.copies)];
        let carried = carried.map(|(new, old)| {
            let mut first: HashMap<usize, usize> = HashMap::new();
            for (&ol, &of) in old {
                first.entry(of).and_modify(|l| *l = ol.min(*l)).or_insert(ol);
            }
            (new, old, first)
        });
        loop {
            let mut more = false;
            for (new, old, first) in &carried {
                for (&l, &from) in *new {
                    let Some(o) = slots[from].filter(|_| slots[l].is_none()) else { continue };
                    let same = read_as.get(&l).filter(|&ol| old.get(ol) == Some(&o));
                    if let Some(&ol) = same.or(first.get(&o)) {
                        slots[l] = Some(ol);
                        more = true;
                    }
                }
            }
            if !more {
                break;
            }
        }
        for (s, o) in slots.iter_mut().enumerate() {
            *o = o.filter(|&o| carries_alike(&self.plan.ports[s], &old.plan.ports[o]));
        }
        let mut anew = vec![];
        for (n, m) in instances.iter().enumerate() {
            let Some(m) = *m else { continue };
            let instance = &self.plan.instances[n];
            // Its state on another engine than before crosses as words too; a far machine's run
            // holds what it asks of it now.
            let (own, was) = (self.states[n].owner, old.states[m].owner);
            let alike = made_alike(instance, &old.plan.instances[m]) && if apart { own.or(was).is_none() } else { own == was };
            // One standing uncalled in a part that ran nothing is no object to go on with.
            let stood = |object: &dyn DynInstance| super::system::is_uncalled(object);
            let alike = alike && (!stood(&*old.dynamic[m]) || stood(&*self.dynamic[n]));
            if alike && self.far_run(n).is_none() {
                continue;
            }
            anew.push(n);
            // A node instance made again is given its words as they cross.
            if stateful(&instance.decl) && !self.plan.shadow.contains_key(&n) && !old.dynamic[m].takes_words() {
                return Err(format!(
                    "`{}` would be made anew, its values holding other parts, its code another or run elsewhere, but it has a state and its node instance object takes no words",
                    instance.id
                ));
            }
        }
        Ok(Mapping { instances, slots, anew, fresh, otherwise: all.into_iter().collect(), had, apart, crossing })
    }

    /// Makes ready to take over what runs in `old` by `map` ([`CompiledPipeline::mapping`]), which
    /// goes on unchanged: everything of it that can fail. A node instance of [`Mapping::anew`] is
    /// made anew and given its state; code is built with the knobs its state was made with; last, a
    /// far machine is told what is asked of it now. Refused where that fails, a crash in it too (a
    /// far machine told already is told by the next run of `old` what that asks).
    pub(super) fn make_ready(&mut self, old: &mut CompiledPipeline, map: &Mapping) -> Result<(), String> {
        let made = catch_unwind(AssertUnwindSafe(|| self.make_anew_with_state(old, map)));
        made.unwrap_or_else(|panic| {
            let instance = old.inside.take().map(|m| &old.plan.instances[m].id).or_else(|| Some(&self.plan.instances[self.inside?].id));
            let what = instance.map_or("taking over what runs".into(), |id| format!("making `{id}` anew with its state"));
            Err(format!("{what} panicked: {}", panic_text(&*panic)))
        })
    }

    /// [`CompiledPipeline::make_ready`], a crash not contained.
    fn make_anew_with_state(&mut self, old: &mut CompiledPipeline, map: &Mapping) -> Result<(), String> {
        let mut words: Vec<(usize, Vec<Vec<u32>>)> = vec![];
        for &n in map.anew.iter().filter(|&&n| stateful(&self.plan.instances[n].decl)) {
            let m = map.instances[n].expect("a node instance of both");
            if old.dynamic[m].takes_words() {
                words.push((n, old.state_words(m)?));
            }
        }
        // Node instances made again whose state was made with other knobs than now set keep them,
        // as their objects do, until given state made with these.
        let of = |p: &Plan, n: usize| -> Vec<f64> { p.instances[n].knobs.values.iter().map(|(_, v)| *v).collect() };
        let shadows = map.instances.iter().enumerate().filter(|(n, _)| self.plan.shadow.contains_key(n));
        let had: Vec<(usize, Vec<f64>)> = shadows
            .filter_map(|(n, m)| Some((n, of(&old.plan, (*m)?))))
            .filter(|(n, knobs)| *knobs != of(&self.plan, *n))
            .collect();
        if !had.is_empty() {
            self.rebuild(&had).map_err(|e| format!("with the knobs it ran with: {e}"))?;
        }
        for (n, _) in had.iter().filter(|(n, _)| map.anew.contains(n)) {
            let instance = &self.plan.instances[*n];
            self.dynamic[*n] = (instance.decl.new)(&instance.knobs);
        }
        for (n, w) in words {
            self.with_instance(n, |d| d.take_words(w));
        }
        let runs = || map.crossing.iter().filter_map(|(n, otherwise)| Some((*n, self.far_run(*n)?, otherwise)));
        for (n, run, _) in runs() {
            map.instances[n].and_then(|m| old.far_run(m)).map_or(Ok(()), |was| run.goes_on_from(was))?;
        }
        runs().try_for_each(|(_, run, otherwise)| run.tell(otherwise))
    }

    /// Takes over the node instances `map` says this pipeline has of `old`, by the one rule for
    /// every section (state goes with its node instance, but for what is made of what is made
    /// otherwise): node instance objects, state copies, slots (late values among them), and which
    /// changes are none for them. What is made otherwise is made since `switch` ([`super::since`]).
    /// Of node instances of another section ([`Mapping::apart`]) what an engine holds crosses as
    /// words, a slot's where a late edge is still to read it; that section keeps what others here
    /// have too, an input node's value.
    fn takes(&mut self, old: &mut CompiledPipeline, map: &Mapping, switch: u64) {
        self.knows_as(old, map, switch);
        let here: HashSet<String> = map.had.iter().map(|&n| self.plan.instances[n].id.clone()).collect();
        self.labels.go_on(&mut old.labels, |id| !map.apart || here.contains(id));
        let back: HashMap<usize, usize> = map.instances.iter().enumerate().filter_map(|(n, m)| Some(((*m)?, n))).collect();
        for (n, m) in map.instances.iter().enumerate() {
            let Some(m) = *m else { continue };
            let anew = map.anew.contains(&n) || self.given_other_knobs(n, &*old.dynamic[m]);
            if map.apart && let Some(was) = old.dynamic[m].as_any().downcast_ref::<crate::input::Giver>() {
                let own = self.dynamic[n].as_any_mut().downcast_mut::<crate::input::Giver>().expect("an input node of both");
                if !anew && own.element == was.element {
                    own.value.clone_from(&was.value);
                }
                continue;
            }
            if !anew {
                crate::asynchronous::arrive_as(&mut *old.dynamic[m], &*self.dynamic[n]);
                crate::input::begin_as(&mut *old.dynamic[m], &*self.dynamic[n]);
                std::mem::swap(&mut self.dynamic[n], &mut old.dynamic[m]);
                if let Some(mut own) = old.beside.remove(&m) {
                    // Its section ran nothing, nobody reading its node instance, and does again.
                    if old.schedule.is_empty() && !self.schedule.is_empty() {
                        own.goes_on_untold();
                        // It asks from nothing again, and is not filled by what it said before.
                        self.void_said(&HashSet::from([self.plan.instances[n].id.clone()]));
                    }
                    self.beside.insert(n, own);
                }
                self.timers.goes_on(n, &old.timers, m);
                self.told.goes_on(n, &old.told, m);
                self.tell_strategy(n);
            }
            if !map.apart && old.states[m].owner == self.states[n].owner {
                std::mem::swap(&mut self.states[n], &mut old.states[m]);
            }
            if anew && self.states[n].owner.is_none() && !self.plan.shadow.contains_key(&n) {
                // Copied from the new object's words, which count their versions anew.
                self.states[n].copies.clear();
            }
        }
        // Per slot of `old`, the first here taking it over; another (a late slot or a copy, both
        // stored) takes the same value from that one. The run before's slots and the memory read
        // back into are only memory by now: those start empty.
        let mut slot_back: HashMap<usize, usize> = HashMap::new();
        let late: HashSet<usize> = self.plan.late.values().copied().collect();
        for (s, o) in map.slots.iter().enumerate() {
            let Some(o) = *o else { continue };
            if map.apart {
                slot_back.entry(o).or_insert(s);
                let holds = old.slots[o].native.is_some() || !old.slots[o].held.is_empty();
                if holds && late.contains(&s) && self.plan.ports[s].stored.is_some() {
                    let words = old.words_of(o);
                    self.slots[s] = Slot { extent: old.slots[o].extent, ..self.slot_of(s, &words) };
                }
                continue;
            }
            if let Some(&first) = slot_back.get(&o) {
                self.copy_slot(first, s);
                continue;
            }
            slot_back.insert(o, s);
            self.slots[s] = std::mem::take(&mut old.slots[o]);
            self.last[s] = std::mem::take(&mut old.last[o]);
            self.scratch[s] = std::mem::take(&mut old.scratch[o]);
        }
        let owed = |id: &str| if map.apart { here.contains(id) } else { self.plan.instances.iter().any(|n| n.id == id) };
        let left = old.goes_on_with_a_run();
        self.told.owed_before(&mut old.told, owed, |m| !left || old.stands.has(m));
        self.stands_as(old, map);
        // Of node instances' outputs alone, each taken over by one slot.
        let slot = |o: &usize| slot_back.get(o).copied();
        self.emit_room.extend(old.emit_room.iter().filter(|_| !map.apart).filter_map(|((o, k), &r)| Some(((slot(o)?, *k), r))));
        self.empty_now.extend(old.empty_now.iter().filter_map(slot));
        for (id, none) in &old.left_out {
            self.left_out.entry(id.clone()).or_default().extend(none.iter().filter_map(slot));
        }
        self.arrived_but.extend(old.arrived_but.iter().filter_map(|(m, but)| Some((*back.get(m)?, but.clone()))));
        // What a node instance is still to take of an input is so of that input here, whatever slot
        // it reads.
        let input = |id: &str, o: &usize| {
            let mut both = map.instances.iter().enumerate().filter_map(|(n, m)| Some((n, (*m)?)));
            let (n, m) = both.find(|&(n, _)| self.plan.instances[n].id == id)?;
            let (new, was) = (&self.plan.instances[n], &old.plan.instances[m]);
            let name = was.decl.inputs[was.bound.iter().position(|b| *b == Some(*o))?].name;
            new.bound[new.decl.inputs.iter().position(|p| p.name == name)?]
        };
        let turns = std::mem::take(&mut self.turns);
        let has = |id: &str| if map.apart { here.contains(id) } else { self.plan.instances.iter().any(|n| n.id == id) };
        self.turns = turns.go_on(&mut old.turns, has, |id, o| input(id, o).or_else(|| slot(o)));
        // Open functions `old` had not, or holding other parts than before: called late, the empty
        // value.
        let outputs = map.had.iter().flat_map(|&n| &self.plan.instances[n].slots);
        self.empty_now.extend(outputs.filter(|&&s| self.plan.ports[s].stored.is_none() && map.slots[s].is_none()));
        if map.apart {
            self.counted.runs_begun = self.counted.runs_begun.max(old.counted.runs_begun);
            return;
        }
        self.given = std::mem::take(&mut old.given).into_iter().filter_map(|(m, w)| Some((*back.get(&m)?, w))).collect();
        self.given_knobs = std::mem::take(&mut old.given_knobs).into_iter().filter_map(|(m, k)| Some((*back.get(&m)?, k))).collect();
        self.kept_instances = old.kept_instances.iter().filter_map(|m| back.get(m).copied()).collect();
    }

    /// Takes over the node instances that come here from `old`, another section than the one this
    /// pipeline goes on from, by `map`, made ready ([`CompiledPipeline::ready`], `apart`), which
    /// then goes on without them: before this takes over what else runs, or, where it goes on from
    /// none, begins ([`CompiledPipeline::begins`]).
    pub(crate) fn brings(&mut self, old: &mut CompiledPipeline, mut map: Mapping, brought: &mut Brought, switch: u64) {
        // An input node of several is the first's.
        let first = |n: &usize| !brought.had.contains(n);
        map.had.retain(first);
        map.instances.iter_mut().enumerate().filter(|(n, _)| brought.had.contains(n)).for_each(|(_, m)| *m = None);
        self.takes(old, &map, switch);
        brought.instances.extend((0..map.instances.len()).filter(|&n| map.instances[n].is_some()));
        brought.had.extend(&map.had);
        brought.fresh.extend(&map.fresh);
    }

    /// Begins what this pipeline has of no other: the node instances neither `had` by the pipeline
    /// it takes over from nor brought. The state starting over, `fresh`, and that of the node
    /// instances `new` holds nothing yet: what fills it is given again.
    fn begins_with(&mut self, had: &HashSet<usize>, (fresh, new): (&[usize], &[usize]), switch: u64) {
        let never: Vec<usize> = (0..self.plan.instances.len()).filter(|n| !had.contains(n)).collect();
        self.knows_new(&never, switch);
        let outputs: Vec<usize> = never.iter().flat_map(|&n| self.plan.instances[n].slots.clone()).collect();
        self.empty_now.extend(outputs.into_iter().filter(|&s| self.plan.ports[s].stored.is_none()));
        self.empty_values(fresh);
        self.caller.switched |= !fresh.is_empty();
        let mut begins = new.iter().filter(|&&n| self.made_again_for(n).is_none()).chain(fresh).copied().collect::<Vec<_>>();
        // What was still to be given again is so here, by whoever makes it now.
        let still = self.told.still();
        begins.extend((0..self.plan.instances.len()).filter(|&n| still.contains(&self.plan.instances[n].id)));
        begins.sort_unstable();
        begins.dedup();
        self.filled_again(&begins);
        // An input node begun with them holds no change from before, to be given again: what it
        // gives in the next run is new to all, as compiled alone.
        let dynamic = &self.dynamic;
        self.arrived_but.retain(|(n, _)| !(never.contains(n) && dynamic[*n].as_any().is::<crate::input::Giver>()));
        // So is what fills the state of a far machine's run begun there with it.
        self.filling_there(new.iter().copied()).into_iter().for_each(|i| self.names_restarted(i));
    }

    /// Begins, going on from no section, with what it `brought` of others.
    pub(crate) fn begins(&mut self, brought: &Brought, switch: u64) {
        let new: Vec<usize> = (0..self.plan.instances.len()).filter(|n| !brought.instances.contains(n)).collect();
        self.begins_with(&brought.had, (&brought.fresh, &new), switch);
    }

    /// Takes over what runs in `old` by `map`, made ready ([`CompiledPipeline::make_ready`]): its
    /// node instances ([`CompiledPipeline::takes`]), beside those `brought` from other sections,
    /// the words node instances made again were given, producers, what the caller set and asked
    /// for, what was counted, failure. A node instance or slot `old` has not starts as compiled; so
    /// does a slot whose value holds other parts than before, and an input node whose value was set
    /// whole of fewer parts than it now holds: no value of those parts is there, unless its type
    /// lets it lack them; one set of all of them, or of more, stays set. A value set at an input
    /// node this has not is kept for a pipeline that has it, and set at one `old` had not.
    /// What is made otherwise is made since `switch` ([`super::since`]). `held`: what each input
    /// node of `old` held, in any section.
    pub(super) fn take_over(&mut self, old: &mut CompiledPipeline, map: &Mapping, brought: &Brought, held: &[(String, InputElement)], switch: u64) {
        self.takes(old, map, switch);
        self.producers = std::mem::take(&mut old.producers);
        self.failed = old.failed.take();
        self.half_changed = old.half_changed;
        let own = std::mem::replace(&mut self.counted, std::mem::take(&mut old.counted));
        self.counted.build_costs.extend(own.build_costs);
        self.counted.runs_begun = self.counted.runs_begun.max(own.runs_begun);
        self.caller = std::mem::take(&mut old.caller);
        // A node instance of it that hears what is asked of it may be another: it hears what
        // stands.
        self.hear_again(false);
        let had: HashSet<usize> = map.had.union(&brought.had).copied().collect();
        let fresh: Vec<usize> = map.fresh.iter().chain(&brought.fresh).copied().collect();
        let new: Vec<usize> = (0..map.instances.len()).filter(|n| map.instances[*n].is_none() && !brought.instances.contains(n)).collect();
        self.begins_with(&had, (&fresh, &new), switch);
        let known = |n: &String| self.outputs.iter().any(|o| o.0 == *n);
        self.caller.wanted.iter_mut().for_each(|w| w.retain(known));
        self.caller.formats.retain(|n, _| known(n));
        for set in std::mem::take(&mut self.caller.inputs) {
            let was = held.iter().find(|(n, _)| *n == set.name).map(|(_, e)| e);
            let now = self.input_element(&set.name).ok();
            if now.is_none() || now == was {
                // Held as it was; or for a pipeline that has the input node again.
                self.caller.inputs.push(set);
            } else if was.is_none() || set.words.as_ref().is_none_or(|(e, _)| !self.takes_changes(e)) {
                // New here, or holding other parts now: fields are set over the value the text
                // gives; a value set whole is given again where it holds the parts now held,
                // changes not (what they changed goes on).
                // What entered is what did, given again.
                let entered = self.caller.entered.get(&set.name).copied();
                let _ = self.set_input_again(&set);
                self.caller.entered.extend(entered.map(|e| (set.name.clone(), e)));
            }
        }
    }

    /// Whether a value of `element` is changes, joined with those before ([`Port::changes`]).
    pub(super) fn takes_changes(&self, element: &InputElement) -> bool {
        crate::input::stored_type(&self.lib, &element.ty).is_ok_and(|p| p.changes.is_some())
    }

    /// Whether node instance `n` is an input node making of its values something else, by its
    /// knobs, than
    /// `was`, the object of the same one.
    fn given_other_knobs(&self, n: usize, was: &dyn DynInstance) -> bool {
        let knobs = |d: &dyn DynInstance| {
            let giver = d.as_any().downcast_ref::<crate::input::Giver>()?;
            Some(giver.knobs.iter().map(|k| k.1).collect::<Vec<_>>())
        };
        knobs(was) != knobs(&*self.dynamic[n])
    }

    /// Made ready to take over what runs in `old`, which goes on unchanged, or, `apart`, those of
    /// its node instances that come here ([`CompiledPipeline::mapping`]); `at` says which pipeline
    /// is refused where it cannot.
    pub(crate) fn ready(&mut self, old: &mut CompiledPipeline, apart: bool, beside: &[usize], at: &str) -> Result<Mapping, Vec<Invalid>> {
        let map = self.maps(old, apart, beside, at)?;
        self.make_ready(old, &map).map_err(|e| vec![Invalid::new(Why::Failed, at, e)])?;
        Ok(map)
    }

    /// How it takes over what runs in `old` ([`CompiledPipeline::mapping`]), or why it cannot,
    /// nothing changed: asked as a combination is prepared ([`super::switch`]), and again as it
    /// takes over ([`CompiledPipeline::ready`]).
    pub(crate) fn maps(&self, old: &CompiledPipeline, apart: bool, beside: &[usize], at: &str) -> Result<Mapping, Vec<Invalid>> {
        self.mapping(old, apart, beside).map_err(|e| vec![Invalid::new(Why::Failed, at, e)])
    }

    /// Becomes `compiled`, made ready by `map` ([`CompiledPipeline::ready`]), which takes over what
    /// runs,
    /// `brought` besides.
    pub(crate) fn become_anew(&mut self, mut compiled: CompiledPipeline, map: &Mapping, brought: &Brought, switch: u64) {
        let held = self.input_elements();
        compiled.take_over(self, map, brought, &held, switch);
        *self = compiled;
    }

    /// As a far machine's pipeline ([`crate::far`]): compiled anew from `pipeline`, the same node
    /// instances told other things of the values crossing, taking over what runs as
    /// [`CompiledPipeline::observe`] does; what is made of the input nodes `otherwise`, whose
    /// values are made otherwise from now on, starts over. Refused, nothing changed, where it
    /// cannot.
    pub(crate) fn told_anew(&mut self, pipeline: &BuiltPipeline, otherwise: Vec<String>) -> Result<(), String> {
        self.caller.otherwise = otherwise;
        let made = self.take_now(pipeline);
        self.caller.otherwise.clear();
        made
    }

    /// Observes edge `edge` of the pipeline (its index) under `name`, or, given
    /// `None`, observes it no longer: its pipeline so changed is taken over as one handed is
    /// ([`super::handed`]), at once. The pipeline is compiled anew where that changes what it
    /// stores (a fused value is then also written for the observer), on the same engines, and
    /// takes over what runs (node instance objects and their state, slots, late values, producers,
    /// knobs set, input values; a producer reading the edge compiled anew between two of its runs and
    /// taking over its own), so runs go on as before. Where it changes the parts an edge's
    /// value holds ([`crate::parts`]: an observed edge holds all its type states), the node
    /// instances at it are made anew with their state, and a value held there with the parts before
    /// is none any more: a late edge's is made empty for a run, those waiting on an asynchronous
    /// edge are dropped, and an input node whose value was set whole has the one the pipeline's
    /// text gives until it is set again ([`CompiledPipeline::input_element`] tells what it now
    /// holds). The outputs asked for stay so ([`CompiledPipeline::want_outputs`],
    /// [`CompiledPipeline::give_as`]): where some are named, what is observed is given once `name`
    /// is among them. The features switched stay so, a switch waiting for its combination made with
    /// it. Refused, nothing changed, where the pipeline has no such edge, the observation cannot
    /// be (as in the pipeline's text), a node instance to be made anew takes its state from no
    /// words, or making it anew fails (in the caller's section or in any producer). A far machine
    /// naming a fallback found lost by it is run without ([`super::diverted`]), and the edge
    /// observed.
    pub fn observe(&mut self, edge: usize, name: Option<&str>) -> Result<(), String> {
        let Source::BuiltPipeline(pipeline) = &self.source else {
            return Err("a producer's pipeline is observed through the pipeline holding the run".into());
        };
        let mut pipeline = pipeline.clone();
        let e = pipeline.edges.get_mut(edge).ok_or_else(|| format!("no edge {edge}"))?;
        e.observe = name.map(str::to_string);
        self.with_none_lost(|p| p.take_now(&pipeline))
    }
}
