//! A node instance reading changes that are none for some state begun again beside changes that are
//! what they were for it ([`CompiledPipeline::filled_again`]) takes them in runs of its own.
//!
//! What such a node instance, holding no state, makes of both in one run would be none for that
//! state in part, which nothing it is given to could tell. So it takes in one run what is none for
//! the same node instances, the oldest first, and what else it was to read in the runs after, each
//! input's joined as those waiting on an edge are ([`crate::Port::changes`]). What it makes is then
//! none for a node instance whole, or not at all, and is said to be so on as any other: to what
//! reads it here, over a late edge and to another part. Whatever else reads those inputs takes them
//! as they come.
use std::{
    collections::{BTreeSet, HashMap, VecDeque},
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    sync::Arc,
};

use crate::model::{Domain, Read};
use super::{CompiledPipeline, Slot, told::TOLD};

/// A slot of changes and the words a node instance takes of it.
pub(super) type Taken = (usize, Arc<[u32]>);

/// Per node instance, by id, what it is still to take, the next run's first.
pub(super) type Waits = HashMap<String, VecDeque<Turn>>;

/// What a node instance takes of the changes it reads in one run to come.
#[derive(Clone, Default)]
pub(super) struct Turn {
    /// The node instances whose state began again that it is none for, by id.
    but: BTreeSet<String>,
    /// Per slot of changes read, in their stored form, oldest first.
    words: HashMap<usize, Vec<Arc<[u32]>>>,
}

/// Of the node instances that take changes in runs of their own.
#[derive(Default)]
pub(super) struct Turns {
    waiting: Waits,
    /// Per such node instance of the run under way, the slots it was to read, each with its turn
    /// among those waiting.
    entering: HashMap<usize, Vec<(usize, usize)>>,
    /// Per such node instance of the run under way that was called, what it takes of each slot.
    taking: HashMap<usize, Vec<Taken>>,
}

impl Turns {
    /// Whether no node instance takes any.
    pub(super) fn none(&self) -> bool {
        self.waiting.is_empty()
    }

    /// With those of a pipeline whose node instances are taken over, of the node instances `here`,
    /// `slot` saying which slot here one such a node instance read there is.
    pub(super) fn go_on(mut self, old: &mut Turns, here: impl Fn(&str) -> bool, slot: impl Fn(&str, &usize) -> Option<usize>) -> Turns {
        for (id, mut turns) in old.waiting.extract_if(|id, _| here(id)) {
            for t in &mut turns {
                t.words = std::mem::take(&mut t.words).into_iter().filter_map(|(s, w)| Some((slot(&id, &s)?, w))).collect();
            }
            self.waiting.insert(id, turns);
        }
        self
    }

    /// Whether node instance `id` is still to take any.
    pub(super) fn waits(&self, id: &str) -> bool {
        self.waiting.contains_key(id)
    }

    /// Node instance `id` takes `words` of `slot`, none for the node instances `but`, after what it
    /// is to take already and before what comes.
    pub(super) fn waits_too(&mut self, id: &str, slot: usize, words: Arc<[u32]>, but: BTreeSet<String>) {
        let turns = self.waiting.entry(id.into()).or_default();
        if turns.back().is_none_or(|t| t.but != but) {
            turns.push_back(Turn { but, ..Turn::default() });
        }
        turns.back_mut().expect("one at least").words.entry(slot).or_default().push(words);
    }

    /// Node instance `id` takes nothing in the run beginning, what it is to take in those after.
    pub(super) fn waits_for_next(&mut self, id: &str) {
        let none = Turn { but: BTreeSet::from([TOLD.to_string()]), ..Turn::default() };
        self.waiting.entry(id.into()).or_default().push_front(none);
    }

    /// What node instance `id` is still to take of slots that `filled` says are given again whole
    /// is none for
    /// `instances`, whose state began again.
    pub(super) fn leave_out(&mut self, id: &str, instances: &BTreeSet<String>, filled: impl Fn(usize) -> bool) {
        for t in self.waiting.get_mut(id).into_iter().flatten().filter(|t| t.words.keys().all(|&s| filled(s))) {
            t.but.extend(instances.iter().cloned());
        }
    }

    /// A run begins: no node instance was called in it yet, but those `taking` what they took in
    /// the run left that it goes on with.
    pub(super) fn begin(&mut self, taking: &HashMap<usize, Vec<Taken>>) {
        self.entering = taking.keys().map(|&n| (n, vec![])).collect();
        self.taking = taking.clone();
    }

    /// What node instances are still to take, as a run begins.
    pub(super) fn waits_now(&self) -> Waits {
        self.waiting.clone()
    }

    /// The run under way is left, which began with `waits`: who was not called in it is still to take
    /// what it was. What each node instance called takes in it, `id` giving a node instance's name.
    pub(super) fn left<'a>(&mut self, mut waits: Waits, id: impl Fn(usize) -> &'a String) -> HashMap<usize, Vec<Taken>> {
        self.entering.clear();
        let taking = std::mem::take(&mut self.taking);
        for id in taking.keys().map(|&n| id(n)) {
            waits.remove(id);
            waits.extend(self.waiting.remove_entry(id));
        }
        self.waiting = waits;
        taking
    }

    /// Node instance `n`, by name `id`, is to read `slots`, each none for the node instances beside
    /// it: whom what it makes of them in this run is none for.
    pub(super) fn reads(&mut self, (n, id): (usize, &str), mut slots: Vec<(usize, BTreeSet<String>)>) -> BTreeSet<String> {
        let one = slots.windows(2).all(|w| w[0].1 == w[1].1);
        if one && !self.waiting.contains_key(id) {
            return slots.pop().map(|s| s.1).unwrap_or_default();
        }
        // State begins again after a change was made: what is none for more is older.
        slots.sort_by_key(|s| std::cmp::Reverse(s.1.len()));
        let turns = self.waiting.entry(id.into()).or_default();
        let mut entering = vec![];
        for (slot, but) in slots {
            if turns.back().is_none_or(|t| t.but != but) {
                turns.push_back(Turn { but, ..Turn::default() });
            }
            entering.push((slot, turns.len() - 1));
        }
        self.entering.insert(n, entering);
        turns[0].but.clone()
    }
}

impl CompiledPipeline {
    /// Whether node instance `n` takes the changes it reads by turns in this run.
    pub(super) fn takes_turns(&self, n: usize) -> bool {
        self.turns.entering.contains_key(&n)
    }

    /// Whether node instance `n` can: no function of it reading changes is called by its readers'
    /// code.
    pub(super) fn may_take_turns(&self, n: usize) -> bool {
        let instance = &self.plan.instances[n];
        let of_changes = |r: &Read| match r {
            Read::Input { input, .. } => instance.bound.get(*input).copied().flatten().is_some_and(|s| self.plan.ports[s].changes.is_some()),
            Read::State => false,
        };
        !instance.decl.functions.iter().any(|f| f.domain == Domain::Open && f.reads.iter().any(of_changes))
    }

    /// `run`, calls of node instance `n` alone, the slots of changes it reads holding what it takes
    /// in this run meanwhile.
    pub(super) fn in_turn(&mut self, n: usize, run: impl FnOnce(&mut CompiledPipeline)) {
        if !self.turns.taking.contains_key(&n) {
            let taking = self.takes_now(n);
            self.turns.taking.insert(n, taking);
        }
        let held = self.turns.taking[&n].iter().map(|(s, words)| (*s, self.slot_of(*s, words))).collect();
        // What it took last says nothing of whether it is to run, nor does this of the next.
        let all = std::mem::replace(&mut self.unchanged.all, true);
        self.with_slots(held, run);
        self.unchanged.all = all;
        self.unchanged.run_anew();
    }

    /// What arrived at the slots of node instance `n` joins what it is to take; the next of that,
    /// per slot.
    fn takes_now(&mut self, n: usize) -> Vec<Taken> {
        let entering = self.turns.entering[&n].clone();
        let id = self.plan.instances[n].id.clone();
        for &(slot, turn) in &entering {
            // Changes that are none for the node instance itself it takes in no run.
            if self.turns.waiting[&id][turn].but.contains(&id) {
                continue;
            }
            let mut words = vec![];
            self.read_words(slot, &mut words);
            if !words.is_empty() {
                self.turns.waiting.get_mut(&id).expect("it takes turns")[turn].words.entry(slot).or_default().push(words.into());
            }
        }
        let turns = self.turns.waiting.get_mut(&id).expect("it takes turns");
        let Turn { but, words: mut now } = turns.pop_front().expect("one at least");
        // Nothing came meanwhile: it is not called for that.
        if but.contains(TOLD) && turns.iter().all(|t| t.words.is_empty()) {
            turns.clear();
        }
        if turns.is_empty() {
            self.turns.waiting.remove(&id);
        }
        let asked = if but.contains(TOLD) { self.asked_by_lacking(n) } else { vec![] };
        let of_changes = entering.iter().filter(|(slot, _)| asked.iter().all(|a| a.0 != *slot));
        let taken: Vec<Taken> = of_changes.map(|&(slot, _)| {
            let values = now.remove(&slot).unwrap_or_default();
            let join = self.plan.ports[slot].changes.expect("a slot of changes");
            let words = match &values[..] {
                [one] => one.clone(),
                all => crate::model::joined(join, &all.iter().map(|w| &w[..]).collect::<Vec<_>>()),
            };
            (slot, words)
        }).collect();
        taken.into_iter().chain(asked).collect()
    }

    /// The slots by which node instance `n` holds what is asked of it while that stands
    /// ([`crate::Port::standing_asked`]), each with what makes of it what one lacking all would ask. A
    /// far machine's run has none: its pipeline there does so.
    fn holding_asked(&self, n: usize) -> Vec<(usize, Option<crate::AskedLacking>)> {
        if self.far_run(n).is_some() {
            return vec![];
        }
        let instance = &self.plan.instances[n];
        let holding = instance.decl.inputs.iter().zip(&instance.bound).filter(|(p, _)| p.holds_asked);
        holding.filter_map(|(p, slot)| Some(((*slot)?, p.asked_lacking))).collect()
    }

    /// Whether node instance `n`, told that readers begin over, is called for them alone, in a turn of
    /// its own.
    pub(super) fn told_apart(&self, n: usize) -> bool {
        self.reads_changes(n) || !self.holding_asked(n).is_empty()
    }

    /// What stands asked of node instance `n`, per slot, as who holds nothing would ask it: a run for
    /// readers that begin over gives them what they held.
    fn asked_by_lacking(&mut self, n: usize) -> Vec<Taken> {
        self.holding_asked(n).into_iter().map(|(slot, lacking)| {
            let mut words = vec![];
            self.read_words(slot, &mut words);
            (slot, lacking.map_or_else(|| words.clone(), |lacking| lacking(&words)).into())
        }).collect()
    }

    /// Slot `s` holding `words`, in its type's stored form.
    pub(super) fn slot_of(&self, s: usize, words: &[u32]) -> Slot {
        let stored = self.plan.ports[s].stored.expect("changes have a stored form");
        Slot { native: Some((stored.download)(words, None, stored.held)), ..Slot::default() }
    }

    /// `run`, the slots of `held` holding what stands beside each meanwhile, also where it crashes: a
    /// run left goes on with what they hold.
    pub(super) fn with_slots(&mut self, held: Vec<(usize, Slot)>, run: impl FnOnce(&mut CompiledPipeline)) {
        let kept: Vec<(usize, Slot)> = held.into_iter().map(|(s, slot)| (s, std::mem::replace(&mut self.slots[s], slot))).collect();
        let ran = catch_unwind(AssertUnwindSafe(|| run(self)));
        kept.into_iter().for_each(|(s, slot)| self.slots[s] = slot);
        ran.unwrap_or_else(|crash| resume_unwind(crash));
    }
}
