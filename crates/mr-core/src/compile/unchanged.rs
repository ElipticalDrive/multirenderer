//! What need not run again: a pure function reading the same values and state as when it last
//! ran gives what it gave then, so it is not run and its outputs keep the last run's values.
//!
//! The system keeps a count per slot (its writer's runs) and per node instance (the runs of its
//! functions writing its state; an input node's value set to other words than it held). A
//! function's mark is what it reads: per input, one stating its grid's extent or a scatter's
//! among them, the count of the slot read (of a slot whose
//! writer runs only inside its callers, fused or open, that writer's own mark), and its node
//! instance's state count when it reads its state (a function states what it reads, its state
//! included: one that writes its state without reading it sets it from its other reads alone, and
//! the checker shows one that does not). A function is not run when it is pure, its mark equals the
//! one it had when it last ran, every output it writes holds the last run's value still and the
//! state it writes, if it does, is as it left it (no other function of the node instance wrote it
//! since); nor when it runs once per item of an input holding none and writes nothing but its
//! state. So a function reading its state, and what reads that, runs in every run it changes.
//!
//! An empty change changes nothing: a pure function folding changes into its state (it reads an
//! input of a type of changes, [`crate::Port::changes`], and the state it writes) is not run
//! either where every change it reads is empty and what else it reads is as its last run left
//! it, that run's own write of the state included. A change is known to be empty by its value,
//! whatever its writer ran. One written on a device in the run of calls the function would join is
//! not known yet, so the function runs: nothing is read back or waited for to know it. Left out is
//! a function an output of which is itself of changes: what that holds where it is not run is
//! stated nowhere, and the last run's would be a change given twice.
//! The system's node instance handing on what an asynchronous producer made is such a function where
//! it holds what arrived last: in a run nothing arrived in, its states stand and its changes are
//! none, so what reads its states alone does not run for the changes given beside them.
//! One that has to run regardless (it counts its runs, or reads its own last output over a late
//! edge that may stand still) states itself not pure.
//!
//! A value crosses the gates of an asynchronous edge once: one kept ([`crate::asynchronous`]) stands
//! past them as it arrived there, in either setting of the knob, so all is counted there too.
//!
//! Everything runs where these counts do not reach: in rounds and what writes a value read in
//! them, while built code is compared with what it replaces, split across engines, through
//! the gates of other edges, at late or copied slots, in node instances made again for others'
//! state. Built code swapped in and knobs set run everything once again.
//!
//! A node instance waiting for a call it asked for ([`crate::Timer`]) is held by the same counts: a
//! function of it that is called one at a time does not run before that is due, but where a count of
//! an input it reads is another than as it last ran ([`CompiledPipeline::waits_now`]). What it gave
//! stands; of changes it gives none. An input the counts do not reach is new in every run. So with a
//! far machine's run all of which waits: it is not asked.
//!
//! All of it is one knob of the system at a view ([`SKIP_UNCHANGED`], [`crate::of_system`]), on or
//! off as a run begins. Off, every function runs in every run, and nothing is counted, marked,
//! compared or kept for it, but where a node instance may ask for calls: when that is called is no
//! matter of a knob, so there all is counted, and what needed not to run runs uncounted. Set on while running, the counts begin with that
//! run, which finds no mark and so runs everything there is to run (a function run once per item
//! of nothing has none). No value rests on it: what must not happen twice (a change that arrived
//! handed on, [`crate::asynchronous`]) is its giver's to see to, in either setting.

use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
};

use crate::{asynchronous::Gift, model::{Domain, Read, Write}};
use super::CompiledPipeline;
use crate::of_system::SystemKnob;

/// The knob: work on what did not change is not done again.
pub const SKIP_UNCHANGED: SystemKnob = SystemKnob {
    name: "skip_unchanged",
    doc: "work on what did not change since the last run is not done again, its results kept; without it: every function runs in every run, and nothing is kept or compared for it",
    default: true,
};

/// What a run did of what it could leave, and what says so.
#[derive(Default)]
pub(super) struct Unchanged {
    /// The counts and marks, while the knob is on ([`SKIP_UNCHANGED`]) or a node instance may ask
    /// for calls, or a value crosses gates once.
    kept: Option<Counts>,
    /// Whether the knob is on.
    skips: bool,
    /// Whether every function runs now, whatever its mark (in rounds).
    pub(super) all: bool,
    /// The functions this run called, in order.
    pub(super) ran: Vec<(usize, usize)>,
    /// Those it needed not to, which gave what they had given.
    pub(super) kept_runs: Vec<(usize, usize)>,
}

/// The counts and marks of [`CompiledPipeline`]'s functions, kept across runs.
#[derive(Default)]
struct Counts {
    /// Per slot, its writer's runs.
    slot: HashMap<usize, u64>,
    /// Per node instance, the runs that changed its state.
    state: HashMap<usize, u64>,
    /// Counts the knobs set and builds swapped in: every mark changes with it.
    epoch: u64,
    /// Per function, its mark when it last ran.
    marks: HashMap<(usize, usize), Vec<u64>>,
    /// Per function folding changes, its mark without them as its last run left it.
    others: HashMap<(usize, usize), Vec<u64>>,
    /// Per function writing its node instance's state, that state's count as it left it.
    left: HashMap<(usize, usize), u64>,
    /// Per function of a node instance that may ask for calls, the counts of its inputs when it last
    /// ran, and those without its inputs of changes.
    read: HashMap<(usize, usize), [Vec<u64>; 2]>,
    /// The slots given the last run's values again this run, their writer not run.
    kept_slots: Vec<usize>,
}

impl Counts {
    /// The runs of slot `s`'s writer.
    fn of(&self, s: usize) -> u64 {
        self.slot.get(&s).copied().unwrap_or(0)
    }
}

impl Unchanged {
    /// Whether runs are counted: whether a value set anew differs matters only then.
    pub(super) fn counts(&self) -> bool {
        self.kept.is_some()
    }

    /// Every function runs in the next run, whatever its mark.
    pub(super) fn run_anew(&mut self) {
        self.kept.iter_mut().for_each(|c| c.epoch += 1);
    }
}

/// How deep marks follow writers compiled into their callers before taking a slot as changed.
const DEPTH: usize = 64;

impl CompiledPipeline {
    /// Does, from the run beginning now on, as the views request of the system.
    pub(super) fn follow_requests(&mut self) {
        self.unchanged.ran.clear();
        self.unchanged.kept_runs.clear();
        self.unchanged.skips = self.requests.ask(&SKIP_UNCHANGED);
        match (self.unchanged.skips || self.takes_timer() || !self.crossed_once.is_empty(), &mut self.unchanged.kept) {
            (true, Some(counts)) => counts.kept_slots.clear(),
            (true, none) => {
                *none = Some(Counts::default());
                // Read by counts begun before these.
                self.read.clear();
            }
            (false, kept) => *kept = None,
        }
    }

    /// The counts, where they are kept.
    fn counts(&mut self) -> &mut Counts {
        self.unchanged.kept.as_mut().expect("counted")
    }

    /// Whether function `f` of node instance `n` does not run now, as its node instance waits for a
    /// call and nothing it reads is new: its outputs are then the last run's, those of changes empty.
    pub(super) fn waits_now(&mut self, (n, f): (usize, usize)) -> bool {
        if self.unchanged.all || !self.timers.waits(n) || self.tells_now((n, f)) {
            return false;
        }
        let instance = &self.plan.instances[n];
        let decl = &instance.decl.functions[f];
        if decl.domain == Domain::Open || decl.pure && !decl.writes_state() {
            return false;
        }
        let same = match self.unchanged.kept.as_ref().expect("counted").read.get(&(n, f)) {
            Some([all, others]) => *all == self.inputs_mark(n, f, 0, true) || *others == self.inputs_mark(n, f, 0, false) && self.no_changes(n, f),
            // Not run in this compiled pipeline yet: all it reads is new.
            None => !instance.bound.iter().enumerate().any(|(input, slot)| slot.is_some() && decl.reads_input(&instance.decl.outputs, input)),
        };
        let written = super::bind::written(instance, f);
        if !same || !written.iter().all(|&s| self.of_changes(s) || self.last[s].native.is_some() || !self.last[s].held.is_empty()) {
            return false;
        }
        self.gives_again(written);
        self.unchanged.kept_runs.push((n, f));
        true
    }

    /// The slots `written` hold what the last run left there; those of changes, none.
    fn gives_again(&mut self, written: Vec<usize>) {
        for s in written {
            self.slots[s] = std::mem::take(&mut self.last[s]);
            if self.of_changes(s) && !self.holds_none(s) {
                self.slots[s] = self.slot_of(s, &[]);
                *self.counts().slot.entry(s).or_default() += 1;
            } else {
                self.counts().kept_slots.push(s);
            }
        }
    }

    /// Whether function `f` of node instance `n` runs now. If not, its outputs take the last run's
    /// values again; if so, its run is counted (before it, so a later function reading what it
    /// writes sees it changed).
    pub(super) fn runs_now(&mut self, n: usize, f: usize) -> bool {
        if !self.unchanged.counts() {
            self.unchanged.ran.push((n, f));
            return true;
        }
        // Told that readers begin over, it takes nothing: what it reads is as new to it after.
        if self.tells_now((n, f)) {
            for s in super::bind::written(&self.plan.instances[n], f) {
                *self.counts().slot.entry(s).or_default() += 1;
            }
            *self.counts().state.entry(n).or_default() += 1;
            self.unchanged.ran.push((n, f));
            return true;
        }
        let decl = &self.plan.instances[n].decl.functions[f];
        let once = self.crossed_once.contains(&n) && self.changes_read(n, f).next().is_none();
        // Holding what arrived, and given nothing new (its mark stands): the same again.
        let holds = self.unchanged.skips && self.holding.contains(&n);
        let free = (decl.pure || once || holds)
            && !self.unchanged.all
            && self.exec[n].len() == 1
            && !self.over_gates.iter().any(|c| c.gate == n)
            && self.made_by_its_own_runs(n)
            && !self.read_in_rounds(n, f);
        if free && let Domain::Items { input } = decl.domain
            && decl.writes == [Write::State]
            && self.plan.instances[n].bound[input].is_some_and(|s| self.holds_none(s))
        {
            return self.runs_uncounted(n, f);
        }
        let mark = self.mark(n, f, 0, true);
        let written = super::bind::written(&self.plan.instances[n], f);
        let kept = written
            .iter()
            .all(|&s| self.last[s].native.is_some() || !self.last[s].held.is_empty());
        let folds = self.folds_changes(n, f);
        let writes_state = self.plan.instances[n].decl.functions[f].writes_state();
        // The changes last: whether a value is empty may cost making its stored form.
        let counts = self.unchanged.kept.as_ref().expect("counted");
        let same = counts.marks.get(&(n, f)) == Some(&mark)
            || folds && counts.others.get(&(n, f)) == Some(&self.mark(n, f, 0, false)) && self.no_changes(n, f);
        let as_left = !writes_state || counts.left.get(&(n, f)) == Some(&self.state_count(n));
        if free && kept && same && as_left {
            if !self.unchanged.skips && !once {
                return self.runs_uncounted(n, f);
            }
            if holds {
                self.gives_again(written);
            } else {
                for s in written {
                    self.slots[s] = std::mem::take(&mut self.last[s]);
                    self.counts().kept_slots.push(s);
                }
            }
            self.unchanged.kept_runs.push((n, f));
            return false;
        }
        self.counts().marks.insert((n, f), mark);
        for s in written {
            *self.counts().slot.entry(s).or_default() += 1;
        }
        if writes_state {
            *self.counts().state.entry(n).or_default() += 1;
            let left = self.state_count(n);
            self.counts().left.insert((n, f), left);
        }
        if folds {
            // After its own write is counted: only another's differs from it.
            let others = self.mark(n, f, 0, false);
            self.counts().others.insert((n, f), others);
        }
        if self.timers.may_ask(n) {
            let read = [true, false].map(|changes| self.inputs_mark(n, f, 0, changes));
            self.counts().read.insert((n, f), read);
        }
        self.unchanged.ran.push((n, f));
        true
    }

    /// Whether function `f` of node instance `n`, which needs not to run, does: the knob is off.
    fn runs_uncounted(&mut self, n: usize, f: usize) -> bool {
        let Unchanged { ran, kept_runs, skips, .. } = &mut self.unchanged;
        if *skips { kept_runs } else { ran }.push((n, f));
        !*skips
    }

    /// Slot `s`'s writer's runs, if this run gave it the last run's value again (its writer
    /// not run): equal counts at two runs say no run wrote it between them.
    pub(super) fn unwritten(&self, s: usize) -> Option<u64> {
        self.unchanged.kept.as_ref().filter(|c| c.kept_slots.contains(&s)).map(|c| c.of(s))
    }

    /// Slot `s`'s writer's runs so far; 0 where they are not counted.
    pub(super) fn writes(&self, s: usize) -> u64 {
        self.unchanged.kept.as_ref().map_or(0, |c| c.of(s))
    }

    /// What `gifts`, given of one node instance (`given`: the slots of those stored), are made by,
    /// as counts: the same at two runs, they are the same value. None where that is not counted,
    /// and of changes, which are none twice.
    pub(super) fn made_by_counts(&self, gifts: &[Gift], given: &[(String, usize)]) -> Option<Vec<u64>> {
        let mut all = vec![self.unchanged.kept.as_ref()?.epoch];
        let at = |id: &str| self.plan.instances.iter().position(|n| n.id == id);
        for gift in gifts {
            match gift {
                Gift::Stored(name) => {
                    let slot = given.iter().find(|g| g.0 == *name)?.1;
                    if self.of_changes(slot) {
                        return None;
                    }
                    all.push(self.slot_count(slot, 0));
                }
                Gift::Open(ids, values, empties) => {
                    for id in ids {
                        all.push(self.state_count(at(id)?));
                    }
                    for (id, input) in values {
                        all.push(self.slot_count(self.plan.instances[at(id)?].bound[*input]?, 0));
                    }
                    for (id, output) in empties {
                        all.push(self.empty_now.contains(&self.plan.instances[at(id)?].slots[*output]).into());
                    }
                }
            }
        }
        Some(all)
    }

    /// Whether the values of `slot` are changes.
    fn of_changes(&self, slot: usize) -> bool {
        self.plan.ports[slot].changes.is_some()
    }

    /// Whether a function of node instance `n` reads changes.
    pub(super) fn reads_changes(&self, n: usize) -> bool {
        (0..self.plan.instances[n].decl.functions.len()).any(|f| self.changes_read(n, f).next().is_some())
    }

    /// The slots of changes function `f` of node instance `n` reads.
    fn changes_read(&self, n: usize, f: usize) -> impl Iterator<Item = usize> + '_ {
        let instance = &self.plan.instances[n];
        let read = instance.bound.iter().enumerate().filter(move |(input, _)| instance.decl.functions[f].reads_input(&instance.decl.outputs, *input));
        read.filter_map(|(_, slot)| *slot).filter(move |&s| self.of_changes(s))
    }

    /// Whether function `f` of node instance `n` folds changes into its state and gives none.
    fn folds_changes(&self, n: usize, f: usize) -> bool {
        let decl = &self.plan.instances[n].decl.functions[f];
        decl.writes_state()
            && decl.reads.contains(&Read::State)
            && self.changes_read(n, f).next().is_some()
            && !super::bind::written(&self.plan.instances[n], f).into_iter().any(|s| self.of_changes(s))
    }

    /// Whether every change function `f` of node instance `n` reads is empty now (unknown: no).
    fn no_changes(&self, n: usize, f: usize) -> bool {
        self.changes_read(n, f).all(|s| self.holds_none(s))
    }

    /// What function `f` of node instance `n` reads, as counts (see the module's documentation);
    /// its inputs of changes too, or not (`changes`).
    fn mark(&self, n: usize, f: usize, depth: usize, changes: bool) -> Vec<u64> {
        let mut mark = self.inputs_mark(n, f, depth, changes);
        mark.push(self.unchanged.kept.as_ref().map_or(0, |c| c.epoch));
        if self.plan.instances[n].decl.functions[f].reads.contains(&Read::State) {
            mark.push(self.state_count(n));
        }
        mark
    }

    /// [`CompiledPipeline::mark`] of its inputs alone.
    fn inputs_mark(&self, n: usize, f: usize, depth: usize, changes: bool) -> Vec<u64> {
        let instance = &self.plan.instances[n];
        let decl = &instance.decl.functions[f];
        let mut mark = vec![];
        for (input, slot) in instance.bound.iter().enumerate() {
            if decl.reads_input(&instance.decl.outputs, input) && (changes || !slot.is_some_and(|s| self.of_changes(s))) {
                mark.push(slot.map_or(0, |s| self.slot_count(s, depth)));
            }
        }
        mark
    }

    /// The count of `slot` (see the module's documentation); one changing every run where
    /// counts do not reach.
    fn slot_count(&self, slot: usize, depth: usize) -> u64 {
        let always = u64::MAX - self.counted.runs_begun;
        let plan = &self.plan;
        if depth > DEPTH
            || plan.late.contains_key(&slot)
            || plan.copies.contains_key(&slot)
            || plan.empty.contains_key(&slot)
        {
            return always;
        }
        let Some(&(p, g)) = plan.writer.get(&slot) else { return always };
        let scheduled = plan.instances[p].decl.functions[g].domain != Domain::Open
            && self.schedule.contains(&(p, g));
        if scheduled {
            return self.writes(slot);
        }
        if !self.made_by_its_own_runs(p) {
            return always;
        }
        let mut h = DefaultHasher::new();
        self.mark(p, g, depth + 1, true).hash(&mut h);
        h.finish()
    }

    /// The count of node instance `n`'s state: the runs that changed it.
    fn state_count(&self, n: usize) -> u64 {
        if !self.made_by_its_own_runs(n) {
            return u64::MAX - self.counted.runs_begun;
        }
        self.unchanged.kept.as_ref().and_then(|c| c.state.get(&n)).copied().unwrap_or(0)
    }

    /// After input node `name`'s value was set: if `changed`, its state counts once more.
    pub(super) fn input_changed(&mut self, name: &str, changed: bool) {
        if changed && self.unchanged.counts() && let Some(n) = self.plan.instances.iter().position(|p| p.id == name) {
            *self.counts().state.entry(n).or_default() += 1;
        }
    }

    /// The arriving node instances `ids` hand on another value than in the run before: they run,
    /// whatever they are marked with.
    pub(super) fn arrived_anew(&mut self, ids: &[String]) {
        if !self.unchanged.counts() {
            return;
        }
        let instances: Vec<usize> =
            ids.iter().filter_map(|id| self.plan.instances.iter().position(|p| p.id == *id)).collect();
        self.counts().marks.retain(|(n, _), _| !instances.contains(n));
    }

    /// Whether node instance `n`'s state changes only by its own functions' runs (not a node
    /// instance made again with another's state).
    fn made_by_its_own_runs(&self, n: usize) -> bool {
        !self.plan.shadow.contains_key(&n)
            && !self.kept_instances.contains(&n)
            && !self.given.contains_key(&n)
            && !self.arrived_root.contains_key(&n)
    }

    /// Whether function `f` of node instance `n` writes a value a function run in rounds reads (the
    /// rounds may write over it).
    fn read_in_rounds(&self, n: usize, f: usize) -> bool {
        let written = super::bind::written(&self.plan.instances[n], f);
        self.rounds
            .iter()
            .flat_map(|r| &r.body)
            .any(|&(m, _)| self.plan.instances[m].bound.iter().flatten().any(|s| written.contains(s)))
    }

    /// Whether `slot` holds no items now (unknown: no).
    fn holds_none(&self, slot: usize) -> bool {
        let s = &self.slots[slot];
        (s.native.is_some() || !s.held.is_empty()) && self.is_empty(slot)
    }
}
