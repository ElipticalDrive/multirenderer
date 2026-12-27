//! A node reading changes that are none for some state begun again beside changes that are what
//! they were for it ([`Program::filled_again`]) takes them in runs of its own.
//!
//! What such a node, holding no state, makes of both in one run would be none for that state in
//! part, which nothing it is given to could tell. So it takes in one run what is none for the same
//! nodes, the oldest first, and what else it was to read in the runs after, each input's joined as
//! those waiting on an edge are ([`crate::Port::changes`]). What it makes is then none for a node
//! whole, or not at all, and is said to be so on as any other: to what reads it here, over a late
//! edge and to another part. Whatever else reads those inputs takes them as they come.
use std::{
    collections::{BTreeSet, HashMap, VecDeque},
    sync::Arc,
};

use crate::model::{Domain, Read};
use super::{Program, Slot};

/// A slot of changes and the words a node takes of it.
type Taken = (usize, Arc<[u32]>);

/// What a node takes of the changes it reads in one run to come.
#[derive(Clone, Default)]
pub(super) struct Turn {
    /// The nodes whose state began again that it is none for, by id.
    but: BTreeSet<String>,
    /// Per slot of changes read, in their stored form, oldest first.
    words: HashMap<usize, Vec<Arc<[u32]>>>,
}

/// Of the nodes that take changes in runs of their own.
#[derive(Default)]
pub(super) struct Turns {
    /// Per such node, by id, what it is still to take, the next run's first.
    waiting: HashMap<String, VecDeque<Turn>>,
    /// Per such node of the run under way, the slots it was to read, each with its turn among those
    /// waiting.
    entering: HashMap<usize, Vec<(usize, usize)>>,
    /// Per such node of the run under way that was called, what it takes of each slot.
    taking: HashMap<usize, Vec<Taken>>,
}

impl Turns {
    /// Whether no node takes any.
    pub(super) fn none(&self) -> bool {
        self.waiting.is_empty()
    }

    /// With those of a program whose nodes are taken over, of the nodes `here`, `slot` saying which
    /// slot here one such a node read there is.
    pub(super) fn go_on(mut self, old: &mut Turns, here: impl Fn(&str) -> bool, slot: impl Fn(&str, &usize) -> Option<usize>) -> Turns {
        for (id, mut turns) in old.waiting.extract_if(|id, _| here(id)) {
            for t in &mut turns {
                t.words = std::mem::take(&mut t.words).into_iter().filter_map(|(s, w)| Some((slot(&id, &s)?, w))).collect();
            }
            self.waiting.insert(id, turns);
        }
        self
    }

    /// Whether node `id` is still to take any.
    pub(super) fn waits(&self, id: &str) -> bool {
        self.waiting.contains_key(id)
    }

    /// Node `id` takes `words` of `slot`, none for the nodes `but`, after what it is to take
    /// already and before what comes.
    pub(super) fn waits_too(&mut self, id: &str, slot: usize, words: Arc<[u32]>, but: BTreeSet<String>) {
        let turns = self.waiting.entry(id.into()).or_default();
        if turns.back().is_none_or(|t| t.but != but) {
            turns.push_back(Turn { but, ..Turn::default() });
        }
        turns.back_mut().expect("one at least").words.entry(slot).or_default().push(words);
    }

    /// What node `id` is still to take of slots that `filled` says are given again whole is none for
    /// `nodes`, whose state began again.
    pub(super) fn leave_out(&mut self, id: &str, nodes: &BTreeSet<String>, filled: impl Fn(usize) -> bool) {
        for t in self.waiting.get_mut(id).into_iter().flatten().filter(|t| t.words.keys().all(|&s| filled(s))) {
            t.but.extend(nodes.iter().cloned());
        }
    }

    /// A run begins: no node was called in it yet.
    pub(super) fn begin(&mut self) {
        self.entering.clear();
        self.taking.clear();
    }

    /// Node `n`, by name `id`, is to read `slots`, each none for the nodes beside it: whom what it
    /// makes of them in this run is none for.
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

impl Program {
    /// Whether node `n` takes the changes it reads by turns in this run.
    pub(super) fn takes_turns(&self, n: usize) -> bool {
        self.turns.entering.contains_key(&n)
    }

    /// Whether node `n` can: no function of it reading changes is called by its readers' code.
    pub(super) fn may_take_turns(&self, n: usize) -> bool {
        let node = &self.plan.nodes[n];
        let of_changes = |r: &Read| match r {
            Read::Input { input, .. } => node.bound.get(*input).copied().flatten().is_some_and(|s| self.plan.ports[s].changes.is_some()),
            Read::State => false,
        };
        !node.decl.functions.iter().any(|f| f.domain == Domain::Open && f.reads.iter().any(of_changes))
    }

    /// `run`, calls of node `n` alone, the slots of changes it reads holding what it takes in this
    /// run meanwhile.
    pub(super) fn in_turn(&mut self, n: usize, run: impl FnOnce(&mut Program)) {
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

    /// What arrived at the slots of node `n` joins what it is to take; the next of that, per slot.
    fn takes_now(&mut self, n: usize) -> Vec<Taken> {
        let entering = self.turns.entering[&n].clone();
        let id = self.plan.nodes[n].id.clone();
        for &(slot, turn) in &entering {
            // Changes that are none for the node itself it takes in no run.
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
        let mut now = turns.pop_front().expect("one at least").words;
        if turns.is_empty() {
            self.turns.waiting.remove(&id);
        }
        entering.iter().map(|&(slot, _)| {
            let values = now.remove(&slot).unwrap_or_default();
            let join = self.plan.ports[slot].changes.expect("a slot of changes");
            let words = match &values[..] {
                [one] => one.clone(),
                all => crate::model::joined(join, &all.iter().map(|w| &w[..]).collect::<Vec<_>>()),
            };
            (slot, words)
        }).collect()
    }

    /// Slot `s` holding `words`, in its type's stored form.
    pub(super) fn slot_of(&self, s: usize, words: &[u32]) -> Slot {
        let stored = self.plan.ports[s].stored.expect("changes have a stored form");
        Slot { native: Some((stored.download)(words, None, stored.held)), ..Slot::default() }
    }

    /// `run`, the slots of `held` holding what stands beside each meanwhile.
    pub(super) fn with_slots(&mut self, held: Vec<(usize, Slot)>, run: impl FnOnce(&mut Program)) {
        let kept: Vec<(usize, Slot)> = held.into_iter().map(|(s, slot)| (s, std::mem::replace(&mut self.slots[s], slot))).collect();
        run(self);
        kept.into_iter().for_each(|(s, slot)| self.slots[s] = slot);
    }
}
