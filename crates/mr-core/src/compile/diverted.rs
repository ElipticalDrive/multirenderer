//! Running on without a far machine that is lost.
//!
//! A machine may name a fallback, a unit of this machine ([`crate::Fallback`]). Where it does not
//! answer as the pipeline is compiled, what stood on it is compiled for that unit instead
//! ([`crate::far::diverted`]), with a warning ([`CompiledPipeline::diverted`]). That it can run
//! there was judged before, as at every compile, the machine answering or not.
//!
//! A compiled pipeline runs without the machine from then on, and so does every one compiled anew
//! from it (a switch, a pipeline handed, an observation): it never goes back by itself, as the
//! machine's state is gone, and going back would start its node instances over once more, unasked.
//! Compiled again from the pipeline as given (a restart), the machine is tried first.
//!
//! Lost while the compiled pipeline runs (found by the run asking it, by a producer's, or before a
//! run by looking), what runs without it is compiled beside the compiled pipeline and takes over
//! between two runs, before the next is fed, as a pipeline handed does ([`super::handed`]): waited
//! for where this part itself runs node instances of the machine, or the pipeline is deterministic
//! ([`Options`](super::Options)), else in the background, the runs going on meanwhile with nothing
//! arriving from what is lost. What it was asked for is given by a run made after that: the caller
//! sees no failure. All of the machine's node instances go together.
//!
//! What the machine held is gone. Its node instances start as compiled, what is made of them starts
//! over (as of any node instance read in place of another), the input nodes filling such state are
//! named ([`CompiledPipeline::restarted`]), and what was on its way over an asynchronous edge from
//! it is dropped. Every other node instance keeps its object, its state and its values, those in a
//! part with it too: that part goes on with the node instances standing in
//! ([`crate::asynchronous`]'s `stand_in`).
//!
//! A run asking the machine itself cannot wait for the next to be fed: the loss found once the run
//! was fed, or in it, what runs without the machine takes over there. That run gives its values, made
//! of all it was fed, none of it lost; of what was given in runs before it, what begins again in it
//! holds nothing yet. The input nodes are named after it, and with what is held given to the next
//! run, that is whole again. A machine only a part read at its own pace asks is run without from the
//! next run fed on.
//!
//! A run the loss is found in is left ([`CompiledPipeline::leave_lost`]) and gone on with: what
//! arrived for it is taken again, and what ran in it already stands and is not run again
//! ([`super::gone_on`]). So every node instance here goes through it as through any run, and
//! whether a loss is found before a run or in one makes no difference to what they give.
//!
//! A change made between two runs that asks the machine (a knob of a node instance there, starting
//! one over, an edge observed, a pipeline handed) may find the loss too: what runs without the
//! machine takes over at once, and the change is made to that.
//!
//! Where what is to run without it is refused, the pipeline fails with the loss, as where the
//! machine names no fallback, and the refusal is said with it.
use std::{collections::HashSet, sync::mpsc::TryRecvError};

use crate::{asynchronous::{Instead, stand_in, standing}, far::Lost};
use super::{gone_on::holds, Failure, CompiledPipeline, Source, handed::Compiling, compiled::Running};

/// What is compiled to run without far machines lost.
pub(super) struct Diverting {
    lost: Vec<Lost>,
    compiling: Compiling,
}

/// Adds `found` to `lost`, each machine once.
fn join(lost: &mut Vec<Lost>, found: impl IntoIterator<Item = Lost>) {
    for l in found {
        if !lost.iter().any(|m| m.machine == l.machine) {
            lost.push(l);
        }
    }
}

impl CompiledPipeline {
    /// Per far machine that is lost and that it runs without, a warning naming it, why, the unit
    /// its node instances run on instead, and what brings it back (module doc).
    pub fn diverted(&self) -> Vec<String> {
        self.diverted.iter().map(Lost::warning).collect()
    }

    /// Follows the far machines lost (module doc), `found` one of them: run without from now on
    /// where that is compiled, `now`: waited for in any case.
    pub(super) fn follow_lost(&mut self, found: Option<Lost>, now: bool) {
        let Source::BuiltPipeline(source) = &self.source else { return };
        if source.topology.fallbacks.is_empty() {
            return;
        }
        let mut lost: Vec<Lost> = found.into_iter().collect();
        while self.failed.is_none() {
            self.join_lost(&mut lost);
            if lost.is_empty() {
                self.diverting = None;
                return;
            }
            let with = self.compiled_with();
            let going = self.diverting.take().filter(|d| d.lost == lost && d.compiling.with == with);
            let compiling = match going.map_or_else(|| self.compile_without(&lost), |d| Ok(d.compiling)) {
                Ok(compiling) => compiling,
                Err(why) => return self.not_diverted(&lost, &why),
            };
            let own = self.far_runs().any(|r| lost.iter().any(|l| l.machine == r.machine()));
            let arrived = match now || own || self.options.deterministic {
                true => compiling.arrive.recv().map_err(|_| TryRecvError::Disconnected),
                false => compiling.arrive.try_recv(),
            };
            let took = match arrived {
                Err(TryRecvError::Empty) => return self.diverting = Some(Diverting { lost, compiling }),
                Err(TryRecvError::Disconnected) => Err("the thread compiling it ended".into()),
                // A producer came or went meanwhile: compiled again beside those there now.
                Ok(Ok((made, _))) if !made.goes_on(&self.running()) => continue,
                Ok(Ok((made, set))) => {
                    let instead = self.instead_of(&lost);
                    let stood_in = stand_in(&mut self.producers, self.gives.as_mut().map(|g| &mut g.0), &instead);
                    let took = self.become_handed(made, set, &compiling.pipeline);
                    match took {
                        Ok(()) => drop(stood_in),
                        Err(_) => stood_in.refused(),
                    }
                    took
                }
                Ok(Err(e)) => Err(super::said(&e)),
            };
            match took {
                Ok(()) => lost.drain(..).for_each(|l| eprintln!("{}", l.warning())),
                Err(why) => {
                    // Another machine lost meanwhile may be why: without both, it may run.
                    let before = lost.len();
                    self.join_lost(&mut lost);
                    if lost.len() == before {
                        self.not_diverted(&lost, &why);
                    }
                }
            }
        }
    }

    /// `change` made between two runs, the far machines lost run without first; and made again where
    /// it was refused and a machine naming a fallback was found lost meanwhile, by `change` asking it
    /// (module doc). A change refused has changed nothing it does not change alike again.
    pub(super) fn with_none_lost(&mut self, change: impl Fn(&mut CompiledPipeline) -> Result<(), String>) -> Result<(), String> {
        loop {
            self.follow_lost(None, true);
            let changed = change(self);
            // A part's is seen to by the pipeline holding it, and a failed one stays so.
            let follows = matches!(self.source, Source::BuiltPipeline(_)) && self.failed.is_none();
            if changed.is_ok() || !follows || !self.finds_lost() {
                return changed;
            }
        }
    }

    /// Leaves the run that failed by a far machine lost that names a fallback, where one did: the
    /// pipeline has not failed, and holds what it held before it (module doc).
    pub(crate) fn leave_lost(&mut self) -> Option<Lost> {
        let lost = self.failed.as_ref()?.lost.as_deref().filter(|l| l.fallback.is_some())?.clone();
        // A producer's is the one's to see to that holds the run.
        self.failed = None;
        self.leave_run();
        Some(lost)
    }

    /// Whether a machine naming a fallback is found lost that it does not run without yet.
    pub(super) fn finds_lost(&self) -> bool {
        let mut lost = vec![];
        self.join_lost(&mut lost);
        !lost.is_empty()
    }

    /// Joins to `lost` the machines naming a fallback found lost by a run of a producer, or by
    /// looking, that it does not run without yet.
    fn join_lost(&self, lost: &mut Vec<Lost>) {
        join(lost, self.diverting.iter().flat_map(|d| d.lost.clone()));
        join(lost, self.far_runs().filter_map(crate::far::Running::lost));
        join(lost, self.producers.iter().filter_map(crate::asynchronous::Producer::lost));
        lost.retain(|l| !self.diverted.iter().any(|d| d.machine == l.machine));
    }

    /// Per run of the machines `lost` among its node instances or a producer's, the node instances
    /// standing in for it.
    fn instead_of(&self, lost: &[Lost]) -> Instead {
        let Source::BuiltPipeline(source) = &self.source else { return Instead::new() };
        let there = crate::far::there(source, &self.lib, &[]).into_iter();
        let there = there.filter(|t| lost.iter().any(|l| l.machine == t.machine()));
        // Those a feature turned off leaves out stand nowhere.
        let instances = |t: &crate::far::There| t.instances().iter().filter(|n| self.runs_far(n)).cloned().collect();
        there.map(|t| (t.label().to_string(), instances(&t))).collect()
    }

    /// Compiles what runs without the machines `lost` in the background, beside this pipeline.
    fn compile_without(&self, lost: &[Lost]) -> Result<Compiling, String> {
        let Source::BuiltPipeline(source) = &self.source else { return Err("a producer's pipeline".into()) };
        let instead = self.instead_of(lost);
        let Running { mut producers, lines, mut asks, .. } = self.running();
        let asking = asks.iter_mut().flatten().filter_map(|a| a.0.as_mut());
        producers.iter_mut().map(|p| &mut p.instances).chain(asking).for_each(|instances| *instances = standing(instances, &instead));
        let diverted = self.diverted.iter().chain(lost).cloned().collect();
        let running = Running { producers, lines: lines.standing(&instead), computes: self.asked(), diverted, asks, ..self.running() };
        self.compile_aside(self.as_switched(source), &self.lib, self.compiled_with(), running)
    }

    /// The pipeline fails by the loss of `lost`: what runs without them is refused for `why`.
    fn not_diverted(&mut self, lost: &[Lost], why: &str) {
        let l = &lost[0];
        let unit = l.fallback.as_deref().unwrap_or("none");
        let reason = format!("lost: {l}; what stood on it cannot run on its fallback, unit `{unit}`: {why}");
        self.diverting = None;
        self.failed = Some(Failure { lost: Some(Box::new(Lost { fallback: None, ..l.clone() })), ..Failure::new("the pipeline", reason) });
    }

    /// The run under way is left where it is: what arrived for it is taken again by the next, what ran
    /// in it stands there ([`super::gone_on`]), any other value is the one before, a late one carried
    /// back to what it is of.
    pub(super) fn leave_run(&mut self) {
        if !self.held_only {
            self.feeds.iter().for_each(|f| f.left());
        }
        for f in self.rounds.iter().flat_map(|r| &r.fed) {
            self.plan.instances[f.input.0].bound[f.input.1] = Some(f.first);
        }
        self.round = 0;
        self.unchanged.all = false;
        // Left before it ran anything, it holds what the run before gave.
        let Some(began) = self.began.take() else { return };
        let empty = std::mem::take(&mut self.empty_now);
        self.stand(began);
        // From what is no late value on, so that each takes the value carried from it.
        let mut late: Vec<(usize, usize, usize)> = self.plan.late.iter().map(|(&l, &of)| {
            (std::iter::successors(Some(of), |s| self.plan.late.get(s).copied()).count(), l, of)
        }).collect();
        late.sort_unstable();
        // Also where this run gave another since, which it gives again: what stands is put aside.
        let mut back = HashSet::new();
        for (_, l, of) in late {
            let before = std::mem::take(&mut self.slots[l]);
            if back.insert(of) {
                self.slots[of] = if self.starting.contains(&l) { super::Slot::default() } else { before };
            }
        }
        // Late open functions: the slot standing for them, of a node instance made again. One made
        // again for one made again comes after that.
        let mut open: Vec<(usize, usize)> = self.plan.empty.keys().map(|&slot| (self.plan.writer[&slot].0, slot)).collect();
        open.sort_unstable();
        for (s, slot) in open {
            let of = self.plan.shadow[&s];
            let Some(port) = self.plan.instances[s].slots.iter().position(|&x| x == slot).filter(|_| of != s) else { continue };
            let source = self.plan.instances[of].slots[port];
            self.slots[source] = std::mem::take(&mut self.slots[slot]);
            // Empty as the run began, or as what it was then is nowhere: so it is to the next.
            if empty.contains(&slot) {
                self.empty_now.insert(source);
            }
        }
        // Open functions are made anew each run and never stand: what this run made of them goes.
        for ((s, last), port) in self.slots.iter_mut().zip(&mut self.last).zip(&self.plan.ports) {
            if !holds(s) || port.stored.is_none() && holds(last) {
                *s = std::mem::take(last);
            }
        }
    }
}
