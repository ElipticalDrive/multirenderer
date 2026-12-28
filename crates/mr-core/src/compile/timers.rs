//! When a section's node instances asked to be called ([`crate::Timer`]). The scheduler calls a
//! producer's section then ([`crate::scheduler`]); the caller's section is the caller's to run, who
//! is told when ([`CompiledPipeline::next_due`]). A run is the call of all that is due as it begins.
//! What a node instance asked for stays with its state: it goes on where that does, into a
//! pipeline compiled anew too, and is gone where the state begins again.
//!
//! Of node instances on a far machine, whose section's run here is their run there, each shot tells
//! what they ask for.
//!
//! Deterministic, no time is measured: what was asked for is due in the next run there may be, one
//! each time the caller asks.
use std::{collections::HashMap, time::Instant};

use crate::{DynInstance, Timer, backend::Plan, far::Running};
use super::CompiledPipeline;

/// The timers of a section's node instances: of those a function of which takes one, by index.
pub(super) struct Timers {
    own: HashMap<usize, Timer>,
    /// The far machines' runs with such node instances.
    far: Vec<usize>,
}

impl Timers {
    /// Of the node instances of `plan`, `dynamic` their objects: nothing asked for yet.
    pub(super) fn new(plan: &Plan, dynamic: &[Box<dyn DynInstance>]) -> Timers {
        let own = (0..plan.instances.len()).filter(|&n| plan.instances[n].decl.takes_timer());
        let far = |n: &usize| dynamic[*n].as_any().downcast_ref::<Running>().is_some_and(Running::takes_timer);
        Timers { own: own.map(|n| (n, Timer::default())).collect(), far: (0..dynamic.len()).filter(far).collect() }
    }

    /// Whether no node instance ever asks.
    fn is_empty(&self) -> bool {
        self.own.is_empty() && self.far.is_empty()
    }

    /// That of node instance `n`.
    pub(super) fn of(&self, n: usize) -> Option<&Timer> {
        self.own.get(&n)
    }

    /// A run begins, the call of all that is due: `deterministic`, of all asked for.
    pub(super) fn called(&self, deterministic: bool) {
        if !self.own.is_empty() {
            let now = (!deterministic).then(Instant::now);
            self.own.values().for_each(|t| t.called(now));
        }
    }

    /// Node instance `n` goes on with the state of node instance `m`, whose timer is of `old`.
    pub(super) fn goes_on(&self, n: usize, old: &Timers, m: usize) {
        if let (Some(own), Some(was)) = (self.of(n), old.of(m)) {
            own.goes_on(was);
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
