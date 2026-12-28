//! A run left as a far machine was lost in it ([`super::diverted`]), gone on with.
//!
//! What ran to its end in the run left has done what it does: a state counts it, a change is taken,
//! and neither can be taken back. So none of it is done again. What it gave is kept beside the
//! pipeline ([`Stands`]) and stands in the run that goes on, which runs the rest: what the loss
//! kept from running, what starts over with it, and what stands in for the machine's node
//! instances. That run is made of what the one left was made of: what had arrived for it and
//! nothing since ([`crate::asynchronous::Feed`]), the late values and the open functions' states of
//! the run before, the same changes none for the same node instances. So all of it together is one
//! run, in which every node instance here ran once.
//!
//! So does every node instance on a far machine that is not lost. Asked in the run left, it made a
//! run of its own to the end; it is told that this one is left too ([`crate::far`]) and asked
//! again, and goes on with it there by the same rule: what is made of the machine lost starts over
//! and runs, the rest stands ([`CompiledPipeline::leave_given`]).
//!
//! By function: of a node instance some of whose functions ran, the others are what is left to run.
//! A node instance starting over keeps nothing of the run left either
//! ([`CompiledPipeline::takes`]). What was set at an input node meanwhile is for the run after, to
//! whatever took of it in the run left.
//!
//! One thing of the run before is nowhere: a state written in place, once its node instance ran in
//! the run left. A late edge of open functions made over it that was there then holds it as it was
//! ([`Stands::holds_before`]); one that comes in with the run going on, by a switch or a pipeline
//! taking over in between, holds nothing yet, wherever its callers run
//! ([`CompiledPipeline::begins_late`]). So does one that comes in with the very first run going on,
//! whatever it is made of: no run before it gave anything ([`Began::empty`]).
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use crate::{asynchronous::{Gift, NodeInstances}, model::{Access, Domain, Read}};
use super::{Call, CompiledPipeline, Slot, Source, bind::written, take_over::Mapping, turns::{Taken, Waits}};

/// What ran to its end in a run left, standing in the one that goes on.
#[derive(Default)]
pub(super) struct Stands {
    calls: HashSet<Call>,
    /// What they gave, by slot, until the run that goes on holds it.
    slots: HashMap<usize, Slot>,
    /// The node instances made again, given their words in the run left: one made as its original
    /// ended the run before holds that already.
    before: HashSet<usize>,
    /// Per node instance whose state began again, by id, the slots they gave whose changes are none
    /// for it.
    none: HashMap<String, HashSet<usize>>,
    /// Per node instance taking changes by turns, what it takes of each slot in this run.
    taking: HashMap<usize, Vec<Taken>>,
    /// The run left had been made to its end: the sections reading it were given what they gave.
    given: bool,
}

impl Stands {
    /// Whether a function of node instance `n` is among them.
    pub(super) fn has(&self, n: usize) -> bool {
        self.calls.iter().any(|c| c.0 == n)
    }

    /// Whether node instance `n`, made as its original ended the run before, holds that already.
    pub(super) fn holds_before(&self, n: usize) -> bool {
        self.before.contains(&n)
    }

    /// Whether node instance `o`, of pipeline `p`, no longer holds what it held as the run before
    /// ended: a function of it standing wrote its state, or, made again itself, it was given other
    /// words.
    fn went_on(&self, p: &CompiledPipeline, o: usize) -> bool {
        match p.plan.shadow.get(&o) {
            None => self.calls.iter().any(|&(n, f)| n == o && p.plan.instances[n].decl.functions[f].writes_state()),
            Some(_) => match p.over_gates.iter().find(|c| c.shadows.contains(&o)) {
                Some(c) => self.has(c.gate),
                None => self.before.contains(&o),
            },
        }
    }

    /// Whether some of what they gave is none for some node instance.
    pub(super) fn leaves_out(&self) -> bool {
        !self.none.is_empty()
    }

    /// The node instances what was given in one of `slots` is none for, by id.
    pub(super) fn none_for<'a>(&'a self, slots: &'a [usize]) -> impl Iterator<Item = &'a String> {
        self.none.iter().filter(move |(_, none)| slots.iter().any(|s| none.contains(s))).map(|(id, _)| id)
    }

    /// What node instances take by turns in this run.
    pub(super) fn taking(&self) -> &HashMap<usize, Vec<Taken>> {
        &self.taking
    }
}

/// What a run that may be left began with, where it changes as the run goes.
pub(super) struct Began {
    /// [`CompiledPipeline::left_out`].
    pub(super) left_out: HashMap<String, HashSet<usize>>,
    /// [`CompiledPipeline::arrived_but`].
    pub(super) arrived_but: Vec<(usize, NodeInstances)>,
    /// The open functions that were their type's empty value ([`CompiledPipeline::empty_now`]).
    pub(super) empty: HashSet<usize>,
    /// What node instances were still to take by turns.
    pub(super) waits: Waits,
    /// Once it was made to its end: what stood in it, and the changes its input nodes held.
    pub(super) stood: Stands,
    pub(super) entered: Vec<(String, Arc<[u32]>)>,
}

/// Whether `slot` holds a value.
pub(super) fn holds(slot: &Slot) -> bool {
    slot.native.is_some() || !slot.held.is_empty()
}

impl CompiledPipeline {
    /// Whether a run of it may be left: it asks a far machine that names a fallback, or runs on one
    /// for a caller that may leave its own.
    pub(super) fn may_be_left(&self) -> bool {
        self.runs_for_a_caller() || self.far_runs().any(crate::far::Running::falls_back)
    }

    /// Whether it is a far machine's pipeline ([`crate::far`]).
    pub(super) fn runs_for_a_caller(&self) -> bool {
        matches!(&self.source, Source::BuiltPipeline(s) if s.given.is_some())
    }

    /// As a far machine's pipeline: the caller's run that its last one was made for is left, and so
    /// is that one, though made to its end. The next goes on with it, given again only what is
    /// another than in it: the changes its input nodes took in it they hold again. `once`: the
    /// input nodes whose changes nothing gives again.
    pub(crate) fn leave_given(&mut self, once: Vec<String>) {
        let entered = self.began.as_mut().map_or(vec![], |b| std::mem::take(&mut b.entered));
        self.leave_run();
        self.stands.given = true;
        self.caller.once = once;
        for (name, words) in entered {
            if let Ok(giver) = self.giver(&name) {
                giver.set(words, true, true).expect("it held them");
            }
        }
    }

    /// Whether the run under way goes on with one that gave the other sections `gifts`, given of
    /// one node instance (`given`: the slots of those stored), what made them standing.
    pub(super) fn gave_already(&self, gifts: &[Gift], given: &[(String, usize)]) -> bool {
        self.stands.given && gifts.iter().all(|gift| match gift {
            Gift::Stored(name) => {
                let writer = given.iter().find(|g| g.0 == *name).and_then(|g| self.plan.writer.get(&g.1));
                writer.is_some_and(|c| self.stands.calls.contains(c))
            }
            Gift::Open(ids, ..) => ids.iter().all(|id| {
                self.plan.instances.iter().position(|n| n.id == *id).is_some_and(|n| self.stands.has(n))
            }),
        })
    }

    /// The run under way was made to its end: nothing stands from here on, but where that run may
    /// be left yet ([`CompiledPipeline::leave_given`]).
    pub(super) fn made_to_its_end(&mut self) {
        let stood = std::mem::take(&mut self.stands);
        self.timers.made();
        self.caller.once.clear();
        if self.runs_for_a_caller() && let Some(began) = &mut self.began {
            began.stood = stood;
        }
    }

    /// Whether its next run goes on with one left, some of which stands.
    pub(crate) fn goes_on_with_a_run(&self) -> bool {
        !self.stands.calls.is_empty()
    }

    /// The run under way, which `began` so, is left: what ran to its end in it stands from now on,
    /// beside what stood in it already, and what it began with is as it was. A far machine's run
    /// that gave its values in it is asked again, and goes on there with the one it made.
    pub(super) fn stand(&mut self, began: Began) {
        for (n, _) in self.unchanged.ran.iter().filter(|c| !self.running.contains(c)) {
            let Some(run) = self.far_run(*n) else { continue };
            let changes = |k: usize| self.plan.instances[*n].bound[k].filter(|&s| self.plan.ports[s].changes.is_some());
            run.leave(|k| changes(k).is_some_and(|s| !self.given_again(s)));
        }
        if !self.goes_on_with_a_run() {
            self.stands = began.stood;
        }
        let ended = self.ended();
        self.stands.calls.extend(ended);
        let gave: Vec<usize> = self.stands.calls.iter().flat_map(|&(n, f)| written(&self.plan.instances[n], f)).collect();
        for &s in &gave {
            if !self.stands.slots.contains_key(&s) && holds(&self.slots[s]) {
                self.stands.slots.insert(s, std::mem::take(&mut self.slots[s]));
            }
        }
        for (id, none) in &self.left_out {
            let of: Vec<usize> = gave.iter().copied().filter(|s| none.contains(s)).collect();
            if !of.is_empty() {
                self.stands.none.entry(id.clone()).or_default().extend(of);
            }
        }
        self.stands.before.extend(self.plan.shadow.keys());
        let taking = self.turns.left(began.waits, |n| &self.plan.instances[n].id);
        self.stands.taking.extend(taking);
        (self.left_out, self.arrived_but, self.empty_now) = (began.left_out, began.arrived_but, began.empty);
    }

    /// The functions that ran to their end in the run under way, or needed not to. None where it ran
    /// on what it held: all of those are pure, and the next run may be made of something new. Not
    /// what the system makes anew each run (what arrives, an input node's value, a node instance
    /// made again for another's state), nor a far machine's run, whose node instances stand there,
    /// nor pieces no part has joined, whose node instances hold no state.
    fn ended(&self) -> Vec<Call> {
        if self.held_only {
            return vec![];
        }
        let unfinished = |c: &Call| self.running.contains(c) || self.rounds.iter().any(|r| r.body.contains(c) && self.running.iter().any(|x| r.body.contains(x)));
        let system = |n: usize| self.known.arrives(n) || self.plan.shadow.contains_key(&n) || self.far_run(n).is_some() || self.own_input(&self.plan.instances[n].id).is_some();
        let ran = self.unchanged.ran.iter().chain(&self.unchanged.kept_runs).copied();
        ran.filter(|c| !unfinished(c) && !system(c.0)).filter(|&(n, f)| {
            let instance = &self.plan.instances[n];
            instance.decl.functions[f].domain != Domain::Open && !written(instance, f).iter().any(|s| self.pieces.contains_key(s))
        }).collect()
    }

    /// The run that goes on with one left has begun: what stands is given. Of a cycle run in rounds
    /// all stands or nothing.
    pub(super) fn give_what_stands(&mut self) {
        for (s, slot) in std::mem::take(&mut self.stands.slots) {
            self.slots[s] = slot;
        }
        let CompiledPipeline { rounds, stands, plan, .. } = self;
        let runs = |c: &Call| plan.instances[c.0].decl.functions[c.1].domain != Domain::Open;
        for r in rounds.iter() {
            if r.body.iter().any(|c| runs(c) && !stands.calls.contains(c)) {
                stands.calls.retain(|c| !r.body.contains(c));
            }
        }
    }

    /// Whether function `f` of node instance `n` stands, and is not to run; what open functions
    /// cross with it is then given as it gave it.
    pub(super) fn stands_now(&mut self, (n, f): Call) -> bool {
        if !self.stands.calls.contains(&(n, f)) {
            return false;
        }
        if let Some(k) = self.over_gates.iter().position(|c| c.gate == n) {
            self.crossed(k);
        }
        true
    }

    /// Whether the open functions of node instance `s`, made again as its original ended the run
    /// before, are of a late edge that comes in with the run going on, and of a state that went on
    /// in the one left: what it was as the run before ended is nowhere, and the edge holds nothing
    /// yet.
    pub(super) fn begins_late(&self, s: usize) -> bool {
        let (mut instances, mut i) = (vec![s], 0);
        while let Some(&n) = instances.get(i) {
            i += 1;
            let of = self.plan.shadow.get(&n).filter(|&&o| o != n && !self.stands.before.contains(&n));
            if of.is_some_and(|&o| self.stands.went_on(self, o)) {
                return true;
            }
            let instance = &self.plan.instances[n];
            let called = instance.decl.functions.iter().flat_map(|f| &f.reads).filter_map(|r| match *r {
                Read::Input { input, how: Access::Calls } => instance.bound[input],
                _ => None,
            });
            let called = called.filter_map(|s| Some(self.plan.writer.get(&s)?.0)).collect::<Vec<_>>();
            for m in called {
                if !instances.contains(&m) {
                    instances.push(m);
                }
            }
        }
        false
    }

    /// Whether something that stands read input node `name`: it is given nothing else to hear before
    /// the run after.
    pub(super) fn stands_on(&self, name: &str) -> bool {
        self.goes_on_with_a_run() && !self.standing_on(name).is_empty()
    }

    /// The node instances some of which stands that read input node `name`, each with the slots it
    /// reads of it.
    fn standing_on(&self, name: &str) -> Vec<(usize, usize)> {
        let Some(input) = self.plan.instances.iter().find(|n| n.id == name) else { return vec![] };
        let instances = self.plan.instances.iter().enumerate().filter(|(n, _)| self.stands.has(*n));
        instances.flat_map(|(n, instance)| input.slots.iter().filter(|s| instance.bound.contains(&Some(**s))).map(move |&s| (n, s))).collect()
    }

    /// Changes `words` are set at input node `name`: what stands on it took those of its own run, and
    /// takes these in the run after.
    pub(super) fn set_after_what_stands(&mut self, name: &str, words: &Arc<[u32]>) {
        if !self.goes_on_with_a_run() || words.is_empty() {
            return;
        }
        for (n, slot) in self.standing_on(name) {
            if self.plan.ports[slot].changes.is_some() {
                self.turns.waits_too(&self.plan.instances[n].id, slot, words.clone(), Default::default());
            }
        }
    }

    /// Nothing `instances` gave stands: their state began again.
    pub(super) fn stand_no_more(&mut self, instances: &[usize]) {
        for &n in instances {
            self.stands.calls.retain(|c| c.0 != n);
            self.stands.taking.remove(&n);
            self.plan.instances[n].slots.iter().for_each(|s| _ = self.stands.slots.remove(s));
        }
    }

    /// What stands of `old`, whose node instances it takes over by `map`, stands here, but of a
    /// node instance starting over and of one it has not. What stands there of others stays there:
    /// sections parted each take their own.
    pub(super) fn stands_as(&mut self, old: &mut CompiledPipeline, map: &Mapping) {
        self.stands.given |= old.stands.given;
        if !old.goes_on_with_a_run() {
            return;
        }
        let instances = map.instances.iter().enumerate().filter(|(n, _)| !map.fresh.contains(n));
        let instances: HashMap<usize, usize> = instances.filter_map(|(n, m)| Some(((*m)?, n))).collect();
        let mut to: HashMap<usize, usize> = HashMap::new();
        map.slots.iter().enumerate().for_each(|(s, o)| _ = o.map(|o| *to.entry(o).or_insert(s)));
        for (m, f) in old.stands.calls.clone() {
            let was = &old.plan.instances[m];
            let Some(&n) = instances.get(&m) else { continue };
            let Some(g) = self.plan.instances[n].decl.functions.iter().position(|g| g.name == was.decl.functions[f].name) else { continue };
            let gave: Vec<usize> = written(was, f).into_iter().filter(|o| old.stands.slots.contains_key(o)).collect();
            if !gave.iter().all(|o| to.contains_key(o)) {
                continue;
            }
            old.stands.calls.remove(&(m, f));
            self.stands.calls.insert((n, g));
            for o in gave {
                let (s, slot) = (to[&o], old.stands.slots.remove(&o).expect("it gave it"));
                // Another section's engines are its own: what they hold crosses as words.
                let slot = match (map.apart, slot.native.is_some()) {
                    (false, _) => slot,
                    (true, true) => Slot { held: vec![], ..slot },
                    (true, false) => {
                        let extent = slot.extent;
                        let kept = std::mem::replace(&mut old.slots[o], slot);
                        let words = old.words_of(o);
                        old.slots[o] = kept;
                        Slot { extent, ..self.slot_of(s, &words) }
                    }
                };
                self.stands.slots.insert(s, slot);
            }
        }
        self.stands.before.extend(old.stands.before.iter().filter_map(|m| instances.get(m)));
        for (id, none) in &old.stands.none {
            self.stands.none.entry(id.clone()).or_default().extend(none.iter().filter_map(|o| to.get(o)));
        }
        for (m, taken) in old.stands.taking.extract_if(|m, _| instances.contains_key(m)) {
            let n = instances[&m];
            self.stands.taking.insert(n, taken.into_iter().filter_map(|(o, words)| Some((*to.get(&o)?, words))).collect());
        }
    }
}
