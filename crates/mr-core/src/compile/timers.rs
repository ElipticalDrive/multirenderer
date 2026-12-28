//! When a section's node instances asked to be called ([`crate::Timer`]). The scheduler calls a
//! producer's section then ([`crate::scheduler`]); the caller's section is the caller's to run, who
//! is told when ([`CompiledPipeline::next_due`]). A run is the call of all that is due as it begins;
//! made for another reason, it calls a node instance that waits for something new it reads alone
//! ([`CompiledPipeline::waits_now`]).
//! What a node instance asked for stays with its state: it goes on where that does, into a
//! pipeline compiled anew too, and is gone where the state begins again.
//!
//! Of node instances on a far machine, whose section's run here is their run there, each shot tells
//! what they ask for, and whether all of them wait for that.
//!
//! Deterministic, no time is measured: what was asked for is due in the next run there may be, one
//! each time the caller asks.
use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};

use crate::{DynInstance, Timer, backend::Plan, far::Running};
use super::CompiledPipeline;

/// The timers of a section's node instances: of those a function of which takes one, by index.
pub(super) struct Timers {
    own: HashMap<usize, Timer>,
    /// Those whose call was due as a run began that has not come to its end yet: one left is gone on
    /// with, and makes it then.
    due: HashSet<usize>,
    /// Those that wait for a call not due in the run under way.
    waiting: HashSet<usize>,
    /// The far machines' runs with such node instances.
    far: Vec<usize>,
}

impl Timers {
    /// Of the node instances of `plan`, `dynamic` their objects: nothing asked for yet.
    pub(super) fn new(plan: &Plan, dynamic: &[Box<dyn DynInstance>]) -> Timers {
        let own = (0..plan.instances.len()).filter(|&n| plan.instances[n].decl.takes_timer() && !plan.shadow.contains_key(&n));
        let far = |n: &usize| dynamic[*n].as_any().downcast_ref::<Running>().is_some_and(Running::takes_timer);
        Timers { own: own.map(|n| (n, Timer::default())).collect(), due: HashSet::new(), waiting: HashSet::new(), far: (0..dynamic.len()).filter(far).collect() }
    }

    /// Whether no node instance ever asks.
    fn is_empty(&self) -> bool {
        self.own.is_empty() && self.far.is_empty()
    }

    /// That of node instance `n`.
    pub(super) fn of(&self, n: usize) -> Option<&Timer> {
        self.own.get(&n)
    }

    /// Whether node instance `n` may ask, or one there where it is a far machine's run.
    pub(super) fn may_ask(&self, n: usize) -> bool {
        self.own.contains_key(&n) || self.far.contains(&n)
    }

    /// A run begins, the call of all that is due: `deterministic`, of all asked for; made on what is
    /// held (`holds`), of none; nor of one `told` something in it ([`super::told`]). `far`: the far
    /// machines' runs all of which waits, and until when (none: for ever).
    pub(super) fn called(&mut self, deterministic: bool, holds: bool, far: Vec<(usize, Option<Instant>)>, told: &super::told::Told) {
        self.waiting.clear();
        if self.is_empty() {
            return;
        }
        let now = (!deterministic).then(Instant::now);
        self.waiting.extend(far.into_iter().filter(|(_, due)| holds || due.is_none_or(|due| now.is_some_and(|now| now < due))).map(|f| f.0));
        for (&n, timer) in &self.own {
            if !holds && !told.tells(n) && timer.called(now) {
                self.due.insert(n);
            }
            let comes = self.due.contains(&n);
            timer.comes(comes);
            if timer.waits() && !comes {
                self.waiting.insert(n);
            }
        }
    }

    /// The run came to its end: its calls are made.
    pub(super) fn made(&mut self) {
        self.due.clear();
    }

    /// Whether node instance `n` waits for a call not due in the run under way.
    pub(super) fn waits(&self, n: usize) -> bool {
        self.waiting.contains(&n)
    }

    /// Node instance `n` goes on with the state of node instance `m`, whose timer is of `old`.
    pub(super) fn goes_on(&mut self, n: usize, old: &Timers, m: usize) {
        if let (Some(own), Some(was)) = (self.own.get(&n), old.of(m)) {
            own.goes_on(was);
            if old.due.contains(&m) {
                self.due.insert(n);
            }
        }
    }

    /// The state of node instance `n` begins again.
    pub(super) fn begins(&self, n: usize) {
        self.of(n).into_iter().for_each(Timer::begin_anew);
    }

    /// Every node instance's does.
    pub(super) fn begin_anew(&self) {
        self.own.values().for_each(Timer::begin_anew);
    }
}

impl CompiledPipeline {
    /// Whether a node instance of this section may ask for calls.
    pub(crate) fn takes_timer(&self) -> bool {
        !self.timers.is_empty()
    }

    /// Whether each of its node instances that may ask for calls waits for one, those of far
    /// machines' runs too, and none is to be told anything ([`super::told`]).
    pub(crate) fn awaits_calls(&self) -> bool {
        let far = || self.timers.far.iter().all(|&n| self.far_run(n).is_some_and(Running::awaits_calls));
        !self.timers.is_empty() && self.timers.own.values().all(Timer::waits) && far() && !self.is_to_tell()
    }

    /// The far machines' runs all of which waits for calls, and when the first is due (none: never).
    pub(super) fn far_waiting(&self) -> Vec<(usize, Option<Instant>)> {
        self.timers.far.iter().filter_map(|&n| Some((n, self.far_run(n).filter(|r| r.awaits_calls())?.due()))).collect()
    }

    /// When a node instance of the caller's section asked to be called next ([`crate::Timer`]):
    /// asking for values from then on makes that call. None: none asked, or it failed.
    pub fn next_due(&self) -> Option<Instant> {
        if self.timers.is_empty() || self.failed.is_some() {
            return None;
        }
        let far = self.timers.far.iter().filter_map(|&n| self.far_run(n)?.due());
        self.timers.own.values().filter_map(Timer::due).chain(far).min()
    }

    /// Whether that is now.
    pub(crate) fn is_due(&self) -> bool {
        self.next_due().is_some_and(|at| self.options.deterministic || at <= Instant::now())
    }
}
