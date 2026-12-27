//! A program compiled anew from a running one (an edge observed, or no longer; another structure
//! handed to it: [`super::handed`]), taking over what runs.

use std::{
    collections::{HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind},
};

use crate::{Component, DynNode, Port, backend::{Plan, PlanNode}, structure::{BuiltStructure, End}, input::InputElement};
use super::{Program, Slot, Source, engines::Engine, failure::{Invalid, Why, panic_text}};

/// Per node and per slot of a program compiled anew, the same one of the running program it
/// takes over from ([`Program::mapping`]).
pub(crate) struct Mapping {
    pub(super) nodes: Vec<Option<usize>>,
    pub(super) slots: Vec<Option<usize>>,
    /// The nodes of both whose ports carry other types or hold other parts than before
    /// ([`crate::parts`]), or whose code chooses otherwise (by a feature, say): their objects are
    /// made anew, given their state.
    anew: Vec<usize>,
    /// The nodes starting over, made of something now made otherwise ([`Program::otherwise`]):
    /// their values and declared state start as compiled; other objects are kept, but of a node
    /// that is of another component now.
    pub(super) fresh: Vec<usize>,
    /// The nodes made otherwise, and all made of them, gates and arriving nodes too.
    pub(super) otherwise: Vec<usize>,
    /// The nodes the running program had, by id, whatever became of them.
    pub(super) had: HashSet<usize>,
    /// What runs there is another section's, some of whose nodes come here: on engines of its own,
    /// so what they hold crosses as words, but for what their objects hold.
    pub(super) apart: bool,
    /// Per far machine's run of both, its inputs (by index) whose values are made otherwise: told
    /// it as this program is made ready ([`crate::far`]).
    crossing: Vec<(usize, Vec<usize>)>,
}

/// What a program took over of nodes that ran in other sections than the one it goes on from
/// ([`Program::brings`]).
#[derive(Default)]
pub(crate) struct Brought {
    /// The nodes those sections had, whatever became of them.
    had: HashSet<usize>,
    /// Those going on.
    nodes: HashSet<usize>,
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

/// Whether an object made for `a` is one made for `b` (a node, compiled twice): their ports carry
/// the same and their code chooses the same.
fn made_alike(a: &PlanNode, b: &PlanNode) -> bool {
    let alike = |(a, b): (&Port, &Port)| a.name == b.name && carries_alike(a, b);
    let ports = |a: &[Port], b: &[Port]| a.len() == b.len() && a.iter().zip(b).all(alike);
    ports(&a.decl.inputs, &b.decl.inputs) && ports(&a.decl.outputs, &b.decl.outputs) && a.knobs.choose_alike(&b.knobs)
}

/// Whether a node so declared has a state.
pub(super) fn stateful(decl: &Component) -> bool {
    decl.functions.iter().any(|f| f.writes_state())
}

impl Program {
    /// What slot `s` holds, by names another program of the same nodes has too: the id of the
    /// node writing it, the output, and from how many runs before.
    fn wired(&self, s: usize) -> Option<(&str, &str, usize)> {
        let (mut at, mut before) = (s, 0);
        while let Some(&from) = self.plan.late.get(&at).or(self.plan.copies.get(&at)) {
            before += usize::from(self.plan.late.contains_key(&at));
            at = from;
        }
        let node = &self.plan.nodes[self.plan.writer.get(&at)?.0];
        let port = node.slots.iter().position(|&o| o == at)?;
        Some((&node.id, node.decl.outputs[port].name, before))
    }

    /// Whether node `n` is of the component node `m` of `old` is of: that of its name, or, of one a
    /// program defines, run again since, the one so made ([`crate::structure::Defined`]): one holding
    /// values may hold others.
    fn same_component(&self, n: usize, old: &Program, m: usize) -> bool {
        let (new, was) = (&self.plan.nodes[n], &old.plan.nodes[m]);
        match (&new.decl.defined, &was.decl.defined) {
            (Some(a), Some(b)) if self.lib.identity() != old.lib.identity() => a.same(b),
            (Some(_), None) | (None, Some(_)) => false,
            _ => new.component == was.component,
        }
    }

    /// What node `n` reads on its input `k`: the node, its output, and from how many runs before;
    /// none of an asynchronous edge, whose value another section makes or this one.
    fn reads(&self, n: usize, k: usize) -> Option<(&str, &str, Option<usize>)> {
        let slot = self.plan.nodes[n].bound[k]?;
        let (id, output, before) = self.wired(slot)?;
        let arriving = self.plan.writer.get(&slot).and_then(|w| self.known.stands_for(w.0));
        let asynchronous = arriving.is_some() || self.across.contains(&(n, k));
        Some((arriving.unwrap_or(id), output, (!asynchronous).then_some(before)))
    }

    /// The inputs (by index) node `n` reads something else on than node `m` of `old`, the same
    /// one, does on its input of that name; none of those only its wishes go by
    /// ([`crate::Component::only_wishes_by`]). An asynchronous edge is the same one whether its ends are
    /// of one section or of two.
    fn rewired(&self, n: usize, old: &Program, m: usize) -> Vec<usize> {
        let (new, was) = (&self.plan.nodes[n], &old.plan.nodes[m]);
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

    /// The nodes whose value, over the edge a node reads it by (late ones too), node `n` is
    /// made of: none of those only asking it for something ([`crate::asking`]), or only its wishes
    /// go by.
    fn sources_of(&self, n: usize) -> impl Iterator<Item = usize> + '_ {
        let node = &self.plan.nodes[n];
        let asks = |port: &Port| crate::asking::hears(&End { node: node.id.clone(), port: port.name.into() }, &node.decl);
        let bound = node.decl.inputs.iter().zip(&node.bound).enumerate();
        let bound = bound.filter(move |(k, (port, _))| !asks(port) && !node.decl.only_wishes_by(*k));
        bound.filter_map(|(_, (_, s))| Some(self.plan.writer.get(&self.plan.late_source((*s)?))?.0))
    }

    /// The nodes made of one of `seeds`, directly or through others, over late edges too, past
    /// gates and through other sections, and in the state a node is made again with; a seed only
    /// where it is itself so.
    pub(super) fn made_of(&self, seeds: &[usize]) -> HashSet<usize> {
        let mut readers: HashMap<usize, Vec<usize>> = HashMap::new();
        for n in 0..self.plan.nodes.len() {
            self.sources_of(n).for_each(|w| readers.entry(w).or_default().push(n));
        }
        // What a shadow is of, itself made of what its original is.
        let shadows = self.plan.shadow.iter().map(|(&shadow, &of)| (shadow, of));
        let past = self.over_gates.iter().flat_map(|c| c.shadows.iter().copied().zip(c.closure.iter().copied()));
        // What this section gives comes back through others at an arriving node.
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

    /// Whether node `n` holds a state the runs do not keep up: a function writing it is left out
    /// of them, as nothing reads what is made of it ([`super::fuse::fused_schedule`]).
    pub(super) fn idle(&self, n: usize) -> bool {
        let functions = self.plan.nodes[n].decl.functions.iter().enumerate();
        functions.filter(|(_, f)| f.writes_state()).any(|(f, _)| !self.schedule.contains(&(n, f)))
    }

    /// Node `n` as a far machine's run, where it is one.
    pub(super) fn far_run(&self, n: usize) -> Option<&crate::far::Running> {
        self.dynamic[n].as_any().downcast_ref()
    }

    /// Of `nodes`, this program's nodes' ones in `old`: the nodes of another component now or
    /// reading something else, and with them those without other features. A far machine's run is
    /// one made otherwise where a node there is. An arriving node never is: what it stands for is
    /// made in another section, and its values say themselves what they are ([`super::since`]).
    pub(super) fn changed(&self, old: &Program, nodes: &[Option<usize>]) -> [Vec<(usize, usize)>; 2] {
        let both = || nodes.iter().enumerate().filter_map(|(n, m)| Some((n, (*m)?))).filter(|&(n, _)| !self.known.arrives(n));
        let (new, was) = (&self.plan.nodes, &old.plan.nodes);
        let other = |n: usize, m: usize| !self.same_component(n, old, m) || !self.rewired(n, old, m).is_empty();
        let there = |n: usize, m: usize| self.far_run(n).zip(old.far_run(m)).is_some_and(|(a, b)| a.made_otherwise(b));
        let others: Vec<(usize, usize)> = both().filter(|&(n, m)| other(n, m)).collect();
        let without = |n: usize, m: usize| new[n].knobs.without != was[m].knobs.without || there(n, m);
        let changed = both().filter(|&(n, m)| without(n, m) || others.contains(&(n, m))).collect();
        [others, changed]
    }

    /// The far machines' runs among its nodes.
    pub(super) fn far_runs(&self) -> impl Iterator<Item = &crate::far::Running> {
        (0..self.plan.nodes.len()).filter_map(|n| self.far_run(n))
    }

    /// Of this program taking over from `old`, `nodes` its nodes' ones there: the nodes made
    /// otherwise themselves (of another component, without other features, of those they declare, or
    /// reading something else), and those starting over with them: made of one of those, in either
    /// program, or made otherwise in more than their features, or holding a state `old` did not
    /// keep up and this does ([`Program::idle`]). A node only one of the two has is no
    /// such: observing an edge may bring input nodes, and a node reading what a feature brings
    /// declares it. Then every node of either kind, gates too.
    /// `beside`: nodes made otherwise than in other sections they come from.
    fn otherwise(&self, old: &Program, nodes: &[Option<usize>], beside: &[usize]) -> (Vec<usize>, Vec<usize>, HashSet<usize>) {
        let both = || nodes.iter().enumerate().filter_map(|(n, m)| Some((n, (*m)?)));
        let (new, was) = (&self.plan.nodes, &old.plan.nodes);
        let [others, changed] = self.changed(old, nodes);
        let bound = |node: &PlanNode| -> Vec<bool> { (0..node.bound.len()).filter(|&k| !node.decl.only_wishes_by(k)).map(|k| node.bound[k].is_some()).collect() };
        let rebound = |n: usize, m: usize| changed.contains(&(n, m)) && bound(&new[n]) != bound(&was[m]);
        // With the input nodes a caller on another machine says are.
        let given = |nodes: &[PlanNode]| -> Vec<usize> {
            (0..nodes.len()).filter(|&n| old.caller.otherwise.contains(&nodes[n].id)).collect()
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

    /// Whether it runs on `engines`, and any more after them: compiled beside a program on those, it
    /// may have opened more.
    pub(super) fn on_engines(&self, engines: &[Engine]) -> bool {
        let same = |(a, b): (&Engine, &Engine)| (a.api, a.device) == (b.api, b.device);
        engines.len() <= self.engines.len() && engines.iter().zip(&self.engines).all(same)
    }

    /// Whether node `m` of `old` only stood there for node `n`, which is of this section now: what
    /// ran is another section's.
    fn arrived_there(&self, n: usize, old: &Program, m: usize) -> bool {
        old.known.arrives(m) && !self.known.arrives(n)
    }

    /// Whether node `n` goes on from node `m` of `old`, the one of its id in a section it is no
    /// more of: as an input node of both, or holding the same functions of its component, its
    /// state's among them if it has one. What the system makes anew each run (an arriving node, one
    /// made again) or holds between two calls of one run (a gate) has nothing to go on with.
    fn comes_from(&self, n: usize, old: &Program, m: usize) -> bool {
        let (new, was) = (&self.plan.nodes[n], &old.plan.nodes[m]);
        let gives = |p: &Program, n: usize| p.dynamic[n].as_any().is::<crate::input::Giver>();
        let own = |p: &Program, n: usize| !p.plan.shadow.contains_key(&n) && (!p.plan.nodes[n].component.is_empty() || p.far_run(n).is_some());
        let far = self.far_run(n).is_some() && old.far_run(m).is_some();
        let shared = || new.decl.functions.iter().any(|f| was.decl.functions.iter().any(|g| g.name == f.name));
        gives(self, n) && gives(old, m)
            || own(self, n) && own(old, m) && (far || !self.same_component(n, old, m) || shared() && stateful(&new.decl) == stateful(&was.decl))
    }

    /// Of the nodes this program has of `old`, a program it brings nodes from where `apart`
    /// ([`Program::mapping`]), those made otherwise.
    pub(crate) fn changed_since(&self, old: &Program, apart: bool) -> Vec<usize> {
        let mut by_id: HashMap<&str, usize> = HashMap::new();
        old.plan.nodes.iter().enumerate().for_each(|(m, node)| _ = by_id.entry(&node.id).or_insert(m));
        let mut seen = HashSet::new();
        let first = self.plan.nodes.iter().enumerate().map(|(n, node)| {
            let m = by_id.get(&*node.id).copied().filter(|_| seen.insert(&node.id));
            m.filter(|&m| if apart { self.comes_from(n, old, m) } else { !self.arrived_there(n, old, m) })
        });
        let [_, changed] = self.changed(old, &first.collect::<Vec<_>>());
        changed.into_iter().map(|c| c.0).collect()
    }

    /// Per node and per slot of this program, the same one of `old` (a program compiled beside it,
    /// on its engines and any more), where it has one: nodes by id
    /// (the k-th of an id the k-th), an output's slot by its node and port, a late slot or a
    /// copy by the slot it carries: the one the same input read, else, for a reader `old` had
    /// not, the first carrying it (so several may have the same one). A slot whose value holds
    /// other parts than before has none; nor has one of a node made otherwise; those
    /// of a node starting over ([`Program::otherwise`]) are emptied as it takes over. A node
    /// starting over whose state is declared has no node, nor has one of another component now, nor
    /// one the structure gives other knobs (as one whose knob is set: its state alone starts over).
    /// Refused where engines are missing, a node of both with a state has other outputs, or one to
    /// be made anew ([`Mapping`]) keeps its state where it cannot be copied from. `apart`: `old`
    /// runs another section than the one this goes on from, some of whose nodes come here
    /// ([`Program::comes_from`]), on engines of its own. `beside`: the nodes made otherwise than in
    /// the other sections this program's come from.
    pub(super) fn mapping(&self, old: &Program, apart: bool, beside: &[usize]) -> Result<Mapping, String> {
        if !apart && !self.on_engines(&old.engines) {
            return Err("compiled anew, it has other engines than before".into());
        }
        let mut seen: HashMap<&str, usize> = HashMap::new();
        let mut by_id: HashMap<(&str, usize), usize> = HashMap::new();
        for (m, node) in old.plan.nodes.iter().enumerate() {
            let k = seen.entry(&node.id).or_default();
            by_id.insert((&node.id, *k), m);
            *k += 1;
        }
        seen.clear();
        let mut nodes = vec![None; self.plan.nodes.len()];
        let mut slots = vec![None; self.slots.len()];
        let mut had = HashSet::new();
        // Per slot an input reads, the one the same input of the running program reads.
        let mut read_as: HashMap<usize, usize> = HashMap::new();
        for (n, node) in self.plan.nodes.iter().enumerate() {
            let k = seen.entry(&node.id).or_default();
            let m = by_id.get(&(node.id.as_str(), *k)).copied();
            *k += 1;
            let Some(m) = m.filter(|&m| !apart || self.comes_from(n, old, m)) else { continue };
            had.insert(n);
            if self.arrived_there(n, old, m) {
                continue;
            }
            // Its ports by their names: one made otherwise may have others, as a far machine's run
            // whose values are no longer the same; one with a state has nothing to go on with.
            let was = &old.plan.nodes[m];
            let same = |a: &[Port], b: &[Port]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.name == b.name);
            if self.same_component(n, old, m) && !same(&was.decl.outputs, &node.decl.outputs) && stateful(&node.decl) {
                return Err(format!("compiled anew, node `{}` has other outputs than before", node.id));
            }
            nodes[n] = Some(m);
            let named = |ports: &[Port], name: &str| ports.iter().position(|p| p.name == name);
            for (port, &s) in node.decl.outputs.iter().zip(&node.slots) {
                slots[s] = named(&was.decl.outputs, port.name).map(|p| was.slots[p]);
            }
            for (port, &s) in node.decl.inputs.iter().zip(&node.bound) {
                let read = named(&was.decl.inputs, port.name).and_then(|p| was.bound[p]);
                read_as.extend(s.zip(read));
            }
        }
        let (changed, fresh, all) = self.otherwise(old, &nodes, beside);
        let runs = (0..nodes.len()).filter(|&n| nodes[n].is_some() && self.far_run(n).is_some());
        let made_otherwise = |s: usize| self.plan.writer.get(&self.plan.late_source(s)).is_some_and(|w| all.contains(&w.0));
        let crossing = runs.map(|n| {
            let rewired = nodes[n].map_or(vec![], |m| self.rewired(n, old, m));
            let bound = self.plan.nodes[n].bound.iter().enumerate();
            (n, bound.filter(|(k, s)| s.is_some_and(made_otherwise) || rewired.contains(k)).map(|(k, _)| k).collect())
        });
        let crossing = crossing.collect();
        for &n in changed.iter().filter(|n| !fresh.contains(n)) {
            // Open functions of a node keeping its state go on over it.
            let of = self.plan.nodes[n].slots.iter();
            of.filter(|&&s| self.plan.ports[s].stored.is_some()).for_each(|&s| slots[s] = None);
        }
        for n in 0..nodes.len() {
            let Some(m) = nodes[n] else { continue };
            let (node, was) = (&self.plan.nodes[n], &old.plan.nodes[m]);
            let over = fresh.contains(&n) && stateful(&node.decl);
            // A node made again takes its knobs with its original's state.
            let given_others = || node.knobs.values != was.knobs.values && self.made_again_for(n).is_none();
            if over || !self.same_component(n, old, m) || given_others() {
                nodes[n] = None;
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
        for (n, m) in nodes.iter().enumerate() {
            let Some(m) = *m else { continue };
            let node = &self.plan.nodes[n];
            // Its state on another engine than before crosses as words too; a far machine's run
            // holds what it asks of it now.
            let (own, was) = (self.states[n].owner, old.states[m].owner);
            let alike = made_alike(node, &old.plan.nodes[m]) && if apart { own.or(was).is_none() } else { own == was };
            if alike && self.far_run(n).is_none() {
                continue;
            }
            anew.push(n);
            // A node made again is given its words as they cross.
            if stateful(&node.decl) && !self.plan.shadow.contains_key(&n) && !old.dynamic[m].takes_words() {
                return Err(format!(
                    "`{}` would be made anew, its values holding other parts, its code another or run elsewhere, but it has a state and its node object takes no words",
                    node.id
                ));
            }
        }
        Ok(Mapping { nodes, slots, anew, fresh, otherwise: all.into_iter().collect(), had, apart, crossing })
    }

    /// Makes ready to take over what runs in `old` by `map` ([`Program::mapping`]), which goes on
    /// unchanged: everything of it that can fail. A node of [`Mapping::anew`] is made anew and
    /// given its state; code is built with the knobs its state was made with; last, a far
    /// machine is told what is asked of it now. Refused where that fails, a crash in it too (a
    /// far machine told already is told by the next run of `old` what that asks).
    pub(super) fn make_ready(&mut self, old: &mut Program, map: &Mapping) -> Result<(), String> {
        let made = catch_unwind(AssertUnwindSafe(|| self.make_anew_with_state(old, map)));
        made.unwrap_or_else(|panic| {
            let node = old.inside.take().map(|m| &old.plan.nodes[m].id).or_else(|| Some(&self.plan.nodes[self.inside?].id));
            let what = node.map_or("taking over what runs".into(), |id| format!("making `{id}` anew with its state"));
            Err(format!("{what} panicked: {}", panic_text(&*panic)))
        })
    }

    /// [`Program::make_ready`], a crash not contained.
    fn make_anew_with_state(&mut self, old: &mut Program, map: &Mapping) -> Result<(), String> {
        let mut words: Vec<(usize, Vec<Vec<u32>>)> = vec![];
        for &n in map.anew.iter().filter(|&&n| stateful(&self.plan.nodes[n].decl)) {
            let m = map.nodes[n].expect("a node of both");
            if old.dynamic[m].takes_words() {
                words.push((n, old.state_words(m)?));
            }
        }
        // Nodes made again whose state was made with other knobs than now set keep them, as
        // their objects do, until given state made with these.
        let of = |p: &Plan, n: usize| -> Vec<f64> { p.nodes[n].knobs.values.iter().map(|(_, v)| *v).collect() };
        let shadows = map.nodes.iter().enumerate().filter(|(n, _)| self.plan.shadow.contains_key(n));
        let had: Vec<(usize, Vec<f64>)> = shadows
            .filter_map(|(n, m)| Some((n, of(&old.plan, (*m)?))))
            .filter(|(n, knobs)| *knobs != of(&self.plan, *n))
            .collect();
        if !had.is_empty() {
            self.rebuild(&had).map_err(|e| format!("with the knobs it ran with: {e}"))?;
        }
        for (n, _) in had.iter().filter(|(n, _)| map.anew.contains(n)) {
            let node = &self.plan.nodes[*n];
            self.dynamic[*n] = (node.decl.new)(&node.knobs);
        }
        for (n, w) in words {
            self.with_node(n, |d| d.take_words(w));
        }
        let runs = || map.crossing.iter().filter_map(|(n, otherwise)| Some((*n, self.far_run(*n)?, otherwise)));
        for (n, run, _) in runs() {
            map.nodes[n].and_then(|m| old.far_run(m)).map_or(Ok(()), |was| run.goes_on_from(was))?;
        }
        runs().try_for_each(|(_, run, otherwise)| run.tell(otherwise))
    }

    /// Takes over the nodes `map` says this program has of `old`, by the one rule for every section
    /// (state goes with its node, but for what is made of what is made otherwise): node objects,
    /// state copies, slots (late values among them), and which changes are none for them. What is
    /// made otherwise is made since `switch` ([`super::since`]). Of nodes of another section
    /// ([`Mapping::apart`]) what an engine holds crosses as words, a slot's where a late edge is
    /// still to read it; that section keeps what others here have too, an input node's value.
    fn takes(&mut self, old: &mut Program, map: &Mapping, switch: u64) {
        self.knows_as(old, map, switch);
        let here: HashSet<String> = map.had.iter().map(|&n| self.plan.nodes[n].id.clone()).collect();
        self.labels.go_on(&mut old.labels, |id| !map.apart || here.contains(id));
        let back: HashMap<usize, usize> = map.nodes.iter().enumerate().filter_map(|(n, m)| Some(((*m)?, n))).collect();
        for (n, m) in map.nodes.iter().enumerate() {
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
                std::mem::swap(&mut self.dynamic[n], &mut old.dynamic[m]);
                if let Some(mut own) = old.beside.remove(&m) {
                    // Its section ran nothing, nobody reading its node, and does again.
                    if old.schedule.is_empty() && !self.schedule.is_empty() {
                        own.goes_on_untold();
                    }
                    self.beside.insert(n, own);
                }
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
        self.stands_as(old, map);
        // Of nodes' outputs alone, each taken over by one slot.
        let slot = |o: &usize| slot_back.get(o).copied();
        self.emit_room.extend(old.emit_room.iter().filter(|_| !map.apart).filter_map(|((o, k), &r)| Some(((slot(o)?, *k), r))));
        self.empty_now.extend(old.empty_now.iter().filter_map(slot));
        for (id, none) in &old.left_out {
            self.left_out.entry(id.clone()).or_default().extend(none.iter().filter_map(slot));
        }
        self.arrived_but.extend(old.arrived_but.iter().filter_map(|(m, but)| Some((*back.get(m)?, but.clone()))));
        // What a node is still to take of an input is so of that input here, whatever slot it reads.
        let input = |id: &str, o: &usize| {
            let mut both = map.nodes.iter().enumerate().filter_map(|(n, m)| Some((n, (*m)?)));
            let (n, m) = both.find(|&(n, _)| self.plan.nodes[n].id == id)?;
            let (new, was) = (&self.plan.nodes[n], &old.plan.nodes[m]);
            let name = was.decl.inputs[was.bound.iter().position(|b| *b == Some(*o))?].name;
            new.bound[new.decl.inputs.iter().position(|p| p.name == name)?]
        };
        let turns = std::mem::take(&mut self.turns);
        let has = |id: &str| if map.apart { here.contains(id) } else { self.plan.nodes.iter().any(|n| n.id == id) };
        self.turns = turns.go_on(&mut old.turns, has, |id, o| input(id, o).or_else(|| slot(o)));
        // Open functions `old` had not, or holding other parts than before: called late, the empty
        // value.
        let outputs = map.had.iter().flat_map(|&n| &self.plan.nodes[n].slots);
        self.empty_now.extend(outputs.filter(|&&s| self.plan.ports[s].stored.is_none() && map.slots[s].is_none()));
        if map.apart {
            self.counted.runs_begun = self.counted.runs_begun.max(old.counted.runs_begun);
            return;
        }
        self.given = std::mem::take(&mut old.given).into_iter().filter_map(|(m, w)| Some((*back.get(&m)?, w))).collect();
        self.given_knobs = std::mem::take(&mut old.given_knobs).into_iter().filter_map(|(m, k)| Some((*back.get(&m)?, k))).collect();
        self.kept_nodes = old.kept_nodes.iter().filter_map(|m| back.get(m).copied()).collect();
    }

    /// Takes over the nodes that come here from `old`, another section than the one this program
    /// goes on from, by `map`, made ready ([`Program::ready`], `apart`), which then goes on without
    /// them: before this takes over what else runs, or, where it goes on from none, begins
    /// ([`Program::begins`]).
    pub(crate) fn brings(&mut self, old: &mut Program, mut map: Mapping, brought: &mut Brought, switch: u64) {
        // An input node of several is the first's.
        let first = |n: &usize| !brought.had.contains(n);
        map.had.retain(first);
        map.nodes.iter_mut().enumerate().filter(|(n, _)| brought.had.contains(n)).for_each(|(_, m)| *m = None);
        self.takes(old, &map, switch);
        brought.nodes.extend((0..map.nodes.len()).filter(|&n| map.nodes[n].is_some()));
        brought.had.extend(&map.had);
        brought.fresh.extend(&map.fresh);
    }

    /// Begins what this program has of no other: the nodes neither `had` by the program it takes
    /// over from nor brought. The state starting over, `fresh`, and that of the nodes `new` holds
    /// nothing yet: what fills it is given again.
    fn begins_with(&mut self, had: &HashSet<usize>, (fresh, new): (&[usize], &[usize]), switch: u64) {
        let never: Vec<usize> = (0..self.plan.nodes.len()).filter(|n| !had.contains(n)).collect();
        self.knows_new(&never, switch);
        let outputs: Vec<usize> = never.iter().flat_map(|&n| self.plan.nodes[n].slots.clone()).collect();
        self.empty_now.extend(outputs.into_iter().filter(|&s| self.plan.ports[s].stored.is_none()));
        self.empty_values(fresh);
        self.caller.switched |= !fresh.is_empty();
        let begins = new.iter().filter(|&&n| self.made_again_for(n).is_none()).chain(fresh).copied().collect::<Vec<_>>();
        self.filled_again(&begins);
        // So is what fills the state of a far machine's run begun there with it.
        self.filling_there(new.iter().copied()).into_iter().for_each(|i| self.restart(i));
    }

    /// Begins, going on from no section, with what it `brought` of others.
    pub(crate) fn begins(&mut self, brought: &Brought, switch: u64) {
        let new: Vec<usize> = (0..self.plan.nodes.len()).filter(|n| !brought.nodes.contains(n)).collect();
        self.begins_with(&brought.had, (&brought.fresh, &new), switch);
    }

    /// Takes over what runs in `old` by `map`, made ready ([`Program::make_ready`]): its nodes
    /// ([`Program::takes`]), beside those `brought` from other sections, the words nodes made again
    /// were given, producers, what the caller set and asked for, what was counted, failure. A node
    /// or slot `old` has not starts as compiled; so does a slot whose value holds other parts than
    /// before, and an input node whose value was set whole of fewer parts than it now holds: no
    /// value of those parts is there; one set of all of them, or of more, stays set. A value set at
    /// an input node this has not is kept for a program that has it, and set at one `old` had not.
    /// What is made otherwise is made since `switch` ([`super::since`]). `held`: what each input
    /// node of `old` held, in any section.
    pub(super) fn take_over(&mut self, old: &mut Program, map: &Mapping, brought: &Brought, held: &[(String, InputElement)], switch: u64) {
        self.takes(old, map, switch);
        self.producers = std::mem::take(&mut old.producers);
        self.failed = old.failed.take();
        let own = std::mem::replace(&mut self.counted, std::mem::take(&mut old.counted));
        self.counted.build_costs.extend(own.build_costs);
        self.counted.runs_begun = self.counted.runs_begun.max(own.runs_begun);
        self.caller = std::mem::take(&mut old.caller);
        // A node of it that hears what is asked of it may be another: it hears what stands.
        self.hear_again(false);
        let had: HashSet<usize> = map.had.union(&brought.had).copied().collect();
        let fresh: Vec<usize> = map.fresh.iter().chain(&brought.fresh).copied().collect();
        let new: Vec<usize> = (0..map.nodes.len()).filter(|n| map.nodes[*n].is_none() && !brought.nodes.contains(n)).collect();
        self.begins_with(&had, (&fresh, &new), switch);
        let known = |n: &String| self.outputs.iter().any(|o| o.0 == *n);
        self.caller.wanted.iter_mut().for_each(|w| w.retain(known));
        self.caller.formats.retain(|n, _| known(n));
        for set in std::mem::take(&mut self.caller.inputs) {
            let was = held.iter().find(|(n, _)| *n == set.name).map(|(_, e)| e);
            let now = self.input_element(&set.name).ok();
            if now.is_none() || now == was {
                // Held as it was; or for a program that has the input node again.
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
    fn takes_changes(&self, element: &InputElement) -> bool {
        crate::input::stored_type(&self.lib, &element.ty).is_ok_and(|p| p.changes.is_some())
    }

    /// Whether node `n` is an input node making of its values something else, by its knobs, than
    /// `was`, the object of the same one.
    fn given_other_knobs(&self, n: usize, was: &dyn DynNode) -> bool {
        let knobs = |d: &dyn DynNode| {
            let giver = d.as_any().downcast_ref::<crate::input::Giver>()?;
            Some(giver.knobs.iter().map(|k| k.1).collect::<Vec<_>>())
        };
        knobs(was) != knobs(&*self.dynamic[n])
    }

    /// Made ready to take over what runs in `old`, which goes on unchanged, or, `apart`, those of
    /// its nodes that come here ([`Program::mapping`]); `at` says which program is refused where it
    /// cannot.
    pub(crate) fn ready(&mut self, old: &mut Program, apart: bool, beside: &[usize], at: &str) -> Result<Mapping, Vec<Invalid>> {
        let refused = |e| vec![Invalid::new(Why::Failed, at, e)];
        let map = self.mapping(old, apart, beside).map_err(refused)?;
        self.make_ready(old, &map).map_err(refused)?;
        Ok(map)
    }

    /// Becomes `program`, made ready by `map` ([`Program::ready`]), which takes over what runs,
    /// `brought` besides.
    pub(crate) fn become_anew(&mut self, mut program: Program, map: &Mapping, brought: &Brought, switch: u64) {
        let held = self.input_elements();
        program.take_over(self, map, brought, &held, switch);
        *self = program;
    }

    /// As a far machine's program ([`crate::far`]): compiled anew from `structure`, the same nodes
    /// told other things of the values crossing, taking over what runs as
    /// [`Program::observe`] does; what is made of the input nodes `otherwise`, whose values are
    /// made otherwise from now on, starts over. Refused, nothing changed, where it cannot.
    pub(crate) fn told_anew(&mut self, structure: &BuiltStructure, otherwise: Vec<String>) -> Result<(), String> {
        self.caller.otherwise = otherwise;
        let made = self.take_now(structure);
        self.caller.otherwise.clear();
        made
    }

    /// Observes edge `edge` of the structure (its index) under `name`, or, given
    /// `None`, observes it no longer: its structure so changed is taken over as one handed is
    /// ([`super::handed`]), at once. The program is compiled anew where that changes what it
    /// stores (a fused value is then also written for the observer), on the same engines, and
    /// takes over what runs (node objects and their state, slots, late values, producers,
    /// knobs set, input values; a producer reading the edge compiled anew between two of its runs and
    /// taking over its own), so runs go on as before. Where it changes the parts an edge's
    /// value holds ([`crate::parts`]: an observed edge holds all its type states), the nodes
    /// at it are made anew with their state, and a value held there with the parts before is
    /// none any more: a late edge's is made empty for a run, those waiting on an asynchronous
    /// edge are dropped, and an input node whose value was set whole has the one the structure's
    /// text gives until it is set again ([`Program::input_element`] tells what it now holds).
    /// The outputs asked for stay so ([`Program::want_outputs`], [`Program::give_as`]):
    /// where some are named, what is observed is given once `name` is among them. The features
    /// switched stay so, a switch waiting for its combination made with it.
    /// Refused, nothing changed, where the structure has no such edge, the observation cannot be
    /// (as in the structure's text), a node to be made anew takes its state from no words, or
    /// making it anew fails (in the caller's part or in any producer). A far machine naming a fallback
    /// found lost by it is run without ([`super::diverted`]), and the edge observed.
    pub fn observe(&mut self, edge: usize, name: Option<&str>) -> Result<(), String> {
        let Source::BuiltStructure(structure) = &self.source else {
            return Err("a producer's program is observed through the program holding the run".into());
        };
        let mut structure = structure.clone();
        let e = structure.edges.get_mut(edge).ok_or_else(|| format!("no edge {edge}"))?;
        e.observe = name.map(str::to_string);
        self.with_none_lost(|p| p.take_now(&structure))
    }
}
