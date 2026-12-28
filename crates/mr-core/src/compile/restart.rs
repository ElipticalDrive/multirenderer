//! A pipeline started over in place ([`CompiledPipeline::restart`]): its state as at the first run,
//! nothing compiled or built again.
//!
//! Every section is taken apart field by field into what it was compiled to, which stays with the
//! knobs it has, and what its runs left, which is as the compiler makes it: a field added is
//! refused by the Rust compiler until it is said which it is. The node instances' objects are made
//! anew; those of the system's own say how they begin anew ([`crate::DynInstance::begin_anew`]).
//!
//! What stood on something lost has nothing to go on with: a device gone, a machine's connection
//! ended, a section's thread ended. Nor is a pipeline whose code was half changed known to be what
//! was compiled. Each is refused with the reason, and is compiled anew by whoever holds what made
//! it ([`crate::Isolated::restart`]).
use std::{
    collections::{HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind},
};

use crate::{asynchronous, input::InputSet};
use super::{CallerSet, Counted, Failure, InstanceState, CompiledPipeline, Slot, panic_text};

impl CompiledPipeline {
    /// Starts it over: its state is as at the first run, nothing of the runs before left in it, and
    /// nothing is compiled or built. The knobs, the values given at its input nodes and what is
    /// asked of its outputs stay; the input nodes filling state are named by
    /// [`CompiledPipeline::restarted`], and a source ([`CompiledPipeline::source`]) is asked anew.
    /// One stopped by an error runs again; a value given it that stops it does so again
    /// ([`CompiledPipeline::failure`]).
    ///
    /// Refused with the reason where what it stood on is gone (a device, a far machine, the thread
    /// of a section), where it runs without a machine lost, or where a crash left its code half
    /// changed: it is then to be compiled anew, and is stopped where it began to start over.
    pub fn restart(&mut self) -> Result<(), String> {
        self.restart_with(true)
    }

    /// [`CompiledPipeline::restart`] of a far machine's section: what enters it is given again by
    /// the pipeline it runs for.
    pub(crate) fn restart_unfed(&mut self) -> Result<(), String> {
        self.restart_with(false)
    }

    fn restart_with(&mut self, fed: bool) -> Result<(), String> {
        self.stands_whole()?;
        // No section runs until all began anew and what is given them is there.
        let paused = asynchronous::Paused::new(&self.producers);
        let mut begun = false;
        let anew = catch_unwind(AssertUnwindSafe(|| {
            let gives = self.gives.as_ref().map(|g| &g.0);
            asynchronous::restart(&mut self.producers, gives, &self.labels.asking, &mut begun)?;
            begun = true;
            self.begin_anew()
        }));
        let anew = anew.unwrap_or_else(|panic| Err(format!("panicked: {}", panic_text(&*panic))));
        if let Err(why) = anew {
            if begun {
                self.failed.get_or_insert_with(|| Failure::new("the restart", &*why));
            }
            return Err(why);
        }
        self.scheduler.asked.begin_anew();
        self.entering_anew(&[], &[]);
        let set = std::mem::take(&mut self.caller.inputs);
        if fed {
            self.caller.sources.iter().for_each(|s| s.0.begin_anew(self.less.iter().any(|b| b == s.0.input())));
            set.iter().for_each(|set| self.given_before_restart(set));
            self.caller.restarted = self.state_inputs();
        }
        drop(paused);
        Ok(())
    }

    /// Given what was set at an input node before it began anew. What its source gave is not, nor
    /// any changes where it has one: that answers the runs before, and it gives all that holds now.
    fn given_before_restart(&mut self, set: &InputSet) {
        let input = crate::asking::told_of(&set.name).unwrap_or(&set.name);
        let has_source = self.caller.sources.iter().any(|s| s.0.input() == input);
        let changes = set.words.as_ref().is_some_and(|(element, _)| self.takes_changes(element));
        let asked_again = has_source && (set.sourced || changes);
        let set = &InputSet { words: set.words.clone().filter(|_| !asked_again), ..set.clone() };
        // Refused, it is kept for a pipeline that has the input node, or stops this one.
        if self.set_input_again(set).is_err() && !self.caller.inputs.iter().any(|i| i.name == set.name) {
            self.caller.inputs.push(set.clone());
        }
    }

    /// Whether all it stands on is there, its code as compiled; why not.
    pub(crate) fn stands_whole(&self) -> Result<(), String> {
        if let Some(lost) = self.diverted.first() {
            return Err(format!("it runs without machine `{}`, which is asked for again", lost.machine));
        }
        if let Some(lost) = self.failed.as_ref().and_then(|f| f.lost.as_ref()) {
            return Err(lost.to_string());
        }
        if self.half_changed {
            return Err("a crash left its code half changed".into());
        }
        let gone = |e: &super::Engine| e.opened().and_then(|b| b.gone()).map(|why| format!("{} is gone: {why}", e.device));
        if let Some(gone) = self.engines.iter().find_map(gone) {
            return Err(gone);
        }
        (0..self.plan.instances.len()).filter_map(|n| self.far_run(n)).try_for_each(|run| run.stands())
    }

    /// What its runs left is as the compiler made it; what was set at its input nodes is still to
    /// be given again.
    pub(crate) fn begin_anew(&mut self) -> Result<(), String> {
        for n in 0..self.plan.instances.len() {
            let instance = &self.plan.instances[n];
            if instance.node.is_empty() {
                self.dynamic[n].begin_anew().map_err(|why| format!("{}: {why}", instance.id))?;
            } else {
                self.object_anew(n);
            }
        }
        let slot_count = self.slots.len();
        let CompiledPipeline {
            // Compiled, or made for what runs whatever its state.
            plan: _, dynamic: _, exec: _, places: _, members: _, scheduler: _, engines: _, schedule: _, rounds: _,
            native_open: _, shadow_engines: _, shadow_copy: _, arrived_root: _, own_fn: _, features: _, apart: _,
            unread: _, entering: _, meetings: _, over_gates: _, far_open: _, hands: _, unwanted: _, host_reads: _, outputs: _,
            across: _, hands_on: _, crossed_once: _, holding: _, handles: _, source: _, built: _, number: _, ahead: _, building: _,
            edges: _, edge_of: _, joins: _, options: _, producers: _, feeds: _, gives: _, back: _, hears: _, less: _,
            keeping: _, lib: _, requests: _, switch: _, computes: _, asking: _, diverted: _, diverting: _,
            half_changed: _, _alive: _,
            // Of both.
            arriving, states, known, labels, caller, counted, timers, told,
            // Left by its runs.
            mates, beside, pieces, keys, empty_now, left_out, arrived_but, news, takes_nothing, held_only, own_waits, turns,
            began, stands, given, given_knobs, kept_instances, slots, numbers, starting, last, scratch, read,
            outputs_read, words_copied, shares, emit_room, there, lent, round, waits, uploaded, downloaded,
            rounds_run, runs_of_calls, times, parts, shot, host_words, running, submitted, inside, failed, gave,
            unchanged,
        } = self;
        arriving.iter_mut().for_each(|a| a.held = None);
        states.iter_mut().for_each(|s| *s = InstanceState { owner: s.owner, ..InstanceState::default() });
        timers.begin_anew();
        told.begin_anew();
        known.begin_anew();
        labels.begin_anew();
        *caller = std::mem::take(caller).begun_anew();
        let Counted { traffic: _, open_calls: _, build_costs: _, runs_begun } = counted;
        *runs_begun = 0;
        (*mates, *beside, *pieces, *keys) = (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
        (*empty_now, *left_out, *arrived_but) = (HashSet::new(), HashMap::new(), vec![]);
        *news = asynchronous::News { given: true, arrived: vec![] };
        (*takes_nothing, *held_only, *own_waits) = (false, false, false);
        (*turns, *began, *stands) = (Default::default(), None, Default::default());
        (*given, *given_knobs, *kept_instances) = (HashMap::new(), HashMap::new(), HashSet::new());
        *slots = (0..slot_count).map(|_| Slot::default()).collect();
        *last = (0..slot_count).map(|_| Slot::default()).collect();
        (*numbers, *starting, *scratch) = (vec![None; slot_count], HashSet::new(), vec![vec![]; slot_count]);
        (*read, *outputs_read, *words_copied, *shares) = (HashMap::new(), 0, 0, HashMap::new());
        (*emit_room, *there, *lent, *host_words) = (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
        (*round, *waits, *uploaded, *downloaded, *rounds_run, *runs_of_calls) = (0, 0, 0, 0, 0, 0);
        (*times, *parts, *shot) = (vec![], vec![], None);
        (*running, *submitted, *inside, *failed) = (vec![], vec![], None, None);
        (*gave, *unchanged) = (HashMap::new(), Default::default());
        Ok(())
    }
}

impl CallerSet {
    /// What the caller set and asked for, without what the runs made of it.
    fn begun_anew(self) -> CallerSet {
        let CallerSet {
            knobs, waiting, inputs, otherwise, sources, telling, warned, switched, wanted, formats, handed, took,
            taken, ..
        } = self;
        CallerSet {
            knobs, waiting, inputs, otherwise, sources, telling, warned, switched, wanted, formats, handed, took,
            taken, ..CallerSet::default()
        }
    }
}
