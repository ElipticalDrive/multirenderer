//! What a pipeline says of itself: where its node instances run, its ports, calls, handles.

use std::collections::HashSet;

use crate::Value;
use super::CompiledPipeline;

impl CompiledPipeline {
    /// The callable value of the open function observed as `name` in the last run (the
    /// edge type's Rust value, as its native readers get it), or why there is none: no such
    /// observation, no run yet, or the facts of where the function runs.
    pub fn handle(&self, name: &str) -> Result<&Value, String> {
        let (_, slot) = self
            .handles
            .iter()
            .find(|(n, _)| n == name)
            .ok_or(format!("no observed open function `{name}`"))?;
        let slot = *slot.as_ref().map_err(Clone::clone)?;
        match &self.slots[slot].native {
            Some(v) => Ok(v),
            None if self.empty_now.contains(&slot) => {
                Err(format!("`{name}`: nothing arrived from its producer this run, and its type states no empty value"))
            }
            None => Err(format!("`{name}` has no value before a run")),
        }
    }

    /// The observed open functions: name, and whether a handle is handed out or why not.
    pub fn handles(&self) -> Vec<(String, Result<(), String>)> {
        self.handles.iter().map(|(n, h)| (n.clone(), h.as_ref().map(|_| ()).map_err(Clone::clone))).collect()
    }

    /// The choices the code of node instance `id` tested and how they are answered: the variant of
    /// its code it was made in ([`crate::Knobs::choices`]; of every node instance compiled from it,
    /// each once).
    pub(crate) fn choices_of(&self, id: &str) -> Vec<(crate::Test, bool)> {
        let mut all: Vec<(crate::Test, bool)> = self.of_knobs(id, crate::Knobs::choices);
        all.sort();
        all.dedup();
        all
    }

    /// The knobs of node instance `id` whose values its code read so far ([`crate::Knobs::read`];
    /// of every node instance compiled from it).
    pub(crate) fn knobs_read_by(&self, id: &str) -> Vec<&'static str> {
        self.of_knobs(id, crate::Knobs::were_read)
    }

    /// What `said` gives of the knobs of every node instance compiled from node instance `id`,
    /// whichever part runs it: the caller's or, its values read asynchronously, a producer's.
    pub(crate) fn of_knobs<T>(&self, id: &str, said: fn(&crate::Knobs) -> Vec<T>) -> Vec<T> {
        let own = self.plan.instances.iter().filter(|n| n.id == id).flat_map(|n| said(&n.knobs));
        own.chain(self.producers.iter().flat_map(|p| p.of_knobs(id, said))).collect()
    }

    /// The node instances a change of the knob needing recompilation `knob` ([`crate::InputKnob`])
    /// to
    /// `value` (on its steps) leaves stale: those whose code asked it ([`crate::Knobs::recompiled`]) and was
    /// made at another value, and those holding a value whose parts it changes
    /// ([`crate::Port::reads_while`](fn@crate::Port::reads_while)). The change is complete only once
    /// each is compiled again; none: it is complete.
    pub fn incomplete(&self, knob: &str, value: f64) -> Vec<String> {
        let declared = self.plan.instances.iter().flat_map(|n| &n.decl.inputs).flat_map(crate::input::declared);
        let value = declared.map(|k| k.knob).find(|k| k.name == knob).map_or(value, |k| k.rounded(value));
        let stale = |k: &crate::Knobs| k.asked_recompiling().iter().any(|&(n, v)| n == knob && v != value);
        let other = self.held_otherwise(knob, value);
        let holds = |n: &crate::backend::PlanInstance| n.bound.iter().flatten().chain(&n.slots).any(|s| other.contains(s));
        let mut ids: Vec<String> = self.plan.instances.iter().filter(|n| stale(&n.knobs) || holds(n)).map(|n| n.id.clone()).collect();
        ids.sort();
        ids.dedup();
        ids
    }

    /// The slots whose values hold other parts with `knob` at `value`: of each input reading a part
    /// more or less then, what is bound to it and what that carries.
    fn held_otherwise(&self, knob: &str, value: f64) -> HashSet<usize> {
        let mut todo: Vec<(usize, &str)> = vec![];
        for n in &self.plan.instances {
            let stated = |i: usize, part: &str| n.decl.inputs[i].parts.as_ref().is_some_and(|p| p.stated.contains(&part));
            let requested = |part: &str| n.knobs.held_in.iter().any(|&(i, p)| p == part && stated(i, p));
            let now = |k: &str| n.knobs.recompiling.iter().find(|(m, _)| *m == k).map(|(_, v)| *v);
            let then = |k: &str| now(k).map(|v| if k == knob { value } else { v });
            for (i, port) in n.decl.inputs.iter().enumerate() {
                let turned = port.only_while.iter().filter(|(_, said)| said.iter().all(|s| s.holds(requested, now)) != said.iter().all(|s| s.holds(requested, then)));
                todo.extend(turned.filter_map(|&(part, _)| Some((n.bound[i]?, part))));
            }
        }
        let mut seen = HashSet::new();
        while let Some((slot, part)) = todo.pop() {
            if !seen.insert((slot, part)) {
                continue;
            }
            let Some(&(n, _)) = self.plan.writer.get(&slot) else { continue };
            let writer = &self.plan.instances[n];
            for out in writer.decl.outputs.iter().zip(&writer.slots).filter(|&(o, &s)| s == slot && !o.gives.contains(&part)).map(|(o, _)| o) {
                let carried = writer.decl.inputs.iter().zip(&writer.bound).filter(|(i, _)| out.carries.contains(&i.name));
                todo.extend(carried.filter_map(|(_, b)| Some(((*b)?, part))));
            }
        }
        seen.into_iter().map(|(slot, _)| slot).collect()
    }

    /// The names of the devices the pipeline opened back ends on, where a device has a name of
    /// its own (`Backend::device_name`), each once, in the order opened.
    pub fn device_names(&self) -> Vec<String> {
        let mut names: Vec<String> = vec![];
        for backend in self.engines.iter().filter_map(super::engines::Engine::opened) {
            let name = backend.device_name();
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// Where each node instance runs: its id and its engines (`API on DEVICE`, several when split).
    pub fn placement(&self) -> Vec<(String, Vec<String>)> {
        self.plan
            .instances
            .iter()
            .zip(&self.exec)
            .map(|(n, e)| (n.id.clone(), e.iter().map(|&e| format!("{} on {}", self.engines[e].api, self.engines[e].device)).collect()))
            .collect()
    }

    /// Its joining sections: one for each group whose members read together are made by several
    /// node instances, in the order the pipeline states the groups ([`crate::groups`]). Within a
    /// run one has nothing to wait for, so no function among [`CompiledPipeline::calls`].
    pub fn joins(&self) -> &[crate::groups::Join] {
        &self.joins
    }

    /// Per output node, the features it supports, those left out and those of the library
    /// nothing on its path gives ([`crate::features`]).
    pub fn features(&self) -> &[crate::features::Supported] {
        &self.features
    }

    /// The inputs expected to be of the same data that nothing guarantees to be, in the order of
    /// their node instances ([`crate::identity`]): information, nothing refused or done otherwise
    /// for it.
    pub fn apart(&self) -> &[crate::identity::Apart] {
        &self.apart
    }

    /// The edges of its pipeline standing unread, each `A.x -> B.y`: the node there has no input
    /// of that role, or reads another edge of it ([`crate::meta::taken`]). Information, no fault: a
    /// node having the input reads it again.
    pub fn unread(&self) -> &[String] {
        &self.unread
    }

    /// The output nodes: name and type ([`crate::Port::category_name`]).
    pub fn outputs(&self) -> Vec<(String, String)> {
        self.outputs.iter().map(|(name, slot)| (name.clone(), self.plan.ports[*slot].category_name())).collect()
    }

    /// The input nodes it reads: name and type ([`crate::Port::category_name`]).
    pub fn inputs(&self) -> Vec<(String, String)> {
        self.input_elements().into_iter().map(|(name, e)| (name, e.ty)).collect()
    }

    /// The input nodes it reads: name and what each holds.
    pub(crate) fn input_elements(&self) -> Vec<(String, crate::input::InputElement)> {
        let mut all = vec![];
        for (n, d) in self.dynamic.iter().enumerate() {
            let id = &self.plan.instances[n].id;
            if let Some(g) = d.as_any().downcast_ref::<crate::input::Giver>() {
                all.push((id.clone(), g.element.clone()));
            }
        }
        // An input node read by several parts is in each: named once, as the first holds it.
        all.extend(self.producers.iter().flat_map(|p| p.inputs.iter().cloned()));
        let mut seen = std::collections::HashSet::new();
        all.retain(|(n, _)| seen.insert(n.clone()));
        all
    }

    /// The functions of a run, in order, as `instance.function` (fused writers are not
    /// among them unless something reads their output stored).
    pub fn calls(&self) -> Vec<String> {
        self.schedule
            .iter()
            .map(|&(n, f)| self.plan.name(n, f))
            .collect()
    }

    /// How many times the last run waited for a device (to read a value back, or to check a
    /// run of calls' end).
    pub fn waits(&self) -> usize {
        self.waits
    }

    /// How many bytes the last run wrote from the host to devices (values and states put
    /// there): only the words differing from those last sent into a buffer kept across runs,
    /// so a run in which no value changed writes none.
    pub fn uploaded(&self) -> usize {
        self.uploaded
    }

    /// How many bytes the last run read back from devices to the host (values, counts,
    /// checks and states).
    pub fn downloaded(&self) -> usize {
        self.downloaded
    }

    /// How many values the last run read back to the host for its outputs and the producers
    /// reading it: an output given the last run's value again, its writer not run since it was
    /// read, is handed its words as read then, not read again.
    pub fn outputs_read(&self) -> usize {
        self.outputs_read
    }

    /// How many words the last run copied into the values it handed its outputs and the
    /// producers reading it: each word of a value read once, from the slot's Rust value or
    /// from what the device gave back; none for a value handed out again as read before.
    pub fn words_copied(&self) -> usize {
        self.words_copied
    }

    /// The functions the last run called, in order, as `instance.function`, each as often as it ran
    /// (in rounds, once a round): while [`super::SKIP_UNCHANGED`] is on, a pure function
    /// reading the same values and state as when it last ran is not run again, its outputs
    /// keeping their values.
    pub fn ran(&self) -> Vec<String> {
        self.unchanged.ran.iter().map(|&(n, f)| self.plan.name(n, f)).collect()
    }

    /// With `Options::time_functions` on, each function the last run called, as `instance.function`
    /// in the order first run, and its wall time: summed over its runs (rounds, a split's shares
    /// with their join), measured on the thread making the run (a function's own threads are
    /// inside its time, not summed); none where it ran on a device, whose time is not measured
    /// (the host's wait is not the function's). Off, empty.
    pub fn times(&self) -> Vec<(String, Option<std::time::Duration>)> {
        self.times.iter().map(|&((n, f), t)| (self.plan.name(n, f), t)).collect()
    }

    /// How many rounds the last run made, over every block of iterated edges.
    pub fn rounds(&self) -> usize {
        self.rounds_run
    }

    /// How many runs of calls the last run made (consecutive calls on one engine holding words,
    /// driven from its device): a run of calls made again, its emission having outgrown its room or
    /// a state having grown, counted again.
    pub fn runs_of_calls(&self) -> usize {
        self.runs_of_calls
    }
}
