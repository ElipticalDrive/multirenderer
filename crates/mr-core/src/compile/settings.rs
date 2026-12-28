//! Knobs and inputs set on a running pipeline.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use crate::{asynchronous::{Begun, Feed, Crossing, Mark, NodeInstances, Words}, input::{GivenWhole, InputElement, InputSet}, label::Labelled, renderer::Knob};
use super::{
    CompiledPipeline, Slot, Source,
    builds::Made,
    engines::Engine,
    failure::{Failure, Invalid, panic_text},
    gone_on::Began,
};

/// Node instances and the values of their knobs.
pub(super) type KnobsOf = Vec<(usize, Vec<f64>)>;

/// A value set at an input node, as it is given and kept ([`CompiledPipeline::set_input`]).
struct Setting {
    name: String,
    element: InputElement,
    words: Arc<[u32]>,
    /// Its port, where changes set there before wait for a run to take them.
    waits: Option<crate::Port>,
    /// Only another combination of the switchable set has the input node.
    away: bool,
    entered: Option<crate::label::Entered>,
    label: Labelled,
}

/// Among the node instances changes are none for, before the id of a state: every state of a
/// section not holding that one. So are changes a constant gives again, for state of one section
/// that began again: all others that take them, however many sections on through node instances
/// holding no state, took them.
pub(super) const WITHIN: &str = "all but the section of ";

/// Why node instance `instance`, an input node or a gate, is not started over.
pub(crate) fn holds_no_state(instance: &str) -> String {
    format!("`{instance}` is the system's own: it holds no state to start over")
}

impl CompiledPipeline {
    /// The value `word` gives knob `knob` of node instance `instance`: a number, or the name of one
    /// of the modes the knob declares.
    pub fn knob_value(&self, instance: &str, knob: &str, word: &str) -> Result<f64, String> {
        self.settable(instance)?;
        // One on a far machine is of a node the library here has too.
        if let Source::BuiltPipeline(s) = &self.source
            && crate::far::run_with(s, instance).is_some()
            && let Some(c) = s.instances.iter().find(|n| n.id == instance).and_then(|n| self.lib.node(&n.node))
        {
            return crate::model::knob_value(&c.knobs, knob, word);
        }
        if let Some(c) = self.left_out_instance(instance) {
            return crate::model::knob_value(&c.knobs, knob, word);
        }
        let n = self.plan.instances.iter().find(|p| p.id == instance).ok_or(format!("no node instance `{instance}`"))?;
        crate::model::knob_value(&n.decl.knobs, knob, word)
    }

    /// Sets knob `knob` of node instance `instance` to `value`, live: the node instance is made
    /// anew from its knobs (its state starts over, as at the first run), its words are uploaded
    /// again where used, and code holding knob values (by `Backend::bakes_knobs`) is rebuilt on its
    /// engine. The node instances made again for its open functions (late, past a gate, arrived in
    /// another pipeline) take the value with the first state made with it, and have no knobs of
    /// their own to set: refused, naming the node instance they are made again for. If that code
    /// does not build with the new value, the change is refused and the pipeline runs on as before.
    /// Such code is built beside the runs, which go on with the value before until it is: the
    /// change is made then, or refused ([`super::ahead`], [`CompiledPipeline::knobs_waiting`],
    /// [`CompiledPipeline::unbuilt`]). A crash while changing it fails the pipeline
    /// ([`CompiledPipeline::failure`]), as a crash in a run does; a failed pipeline refuses
    /// changes. The value is taken to the knob's steps first, as when compiled
    /// ([`crate::model::as_read`]).
    ///
    /// A knob of a view input switching a feature of the switchable set ([`super::switch`])
    /// remakes nothing: the pipeline compiled for the combination it leads to takes over, at once
    /// where it is ready, else from the first run after it is ([`CompiledPipeline::switching`]).
    /// Any other knob of an input node is one of its fields, set as
    /// [`CompiledPipeline::set_input_field`] sets it; a part it requests, or a knob it takes, is
    /// refused as a knob of no node instance is.
    ///
    /// A view's knob of the system ([`crate::of_system`]) remakes and
    /// compiles nothing either: every part does as asked from its next run on. So does one the
    /// system gives a node instance ([`crate::model::NODE_KNOBS`]): its state goes on.
    ///
    /// One of a node instance on a far machine is set there, by the same rules ([`crate::far`]).
    /// One of a node instance a feature turned off leaves out ([`crate::features`]) is kept, for a
    /// pipeline that has it.
    ///
    /// A node instance's strategy picked, or a parameter of one set ([`crate::strategy`]), starts
    /// nothing over: what the node instance wants from now on is said, the node instance going on
    /// as it is.
    pub fn set_knob(&mut self, instance: &str, knob: &str, value: f64) -> Result<(), String> {
        self.with_none_lost(|p| p.set_knob_at(instance, knob, value, true))
    }

    /// [`CompiledPipeline::set_knob`], the far machines known to be lost run without; `waits`:
    /// where code is to be built for it first, it waits for that ([`super::ahead`]).
    pub(super) fn set_knob_at(&mut self, instance: &str, knob: &str, value: f64, waits: bool) -> Result<(), String> {
        if let Some(asked) = self.requests.set(instance, knob, value) {
            asked?;
            self.keep_knob(instance, knob, value);
            return Ok(());
        }
        if let Source::BuiltPipeline(s) = &self.source
            && knob == crate::strategy::STRATEGY
            && let Some(c) = crate::split::node_of(s, &self.lib, instance).filter(|c| crate::strategy::is_of(c, knob))
        {
            let pipeline = s.clone();
            return self.pick_strategy(&pipeline, &c, instance, value);
        }
        let switched = match self.switch_knob(instance, knob, value) {
            Some(switched) => switched.map(|()| true)?,
            None if self.has_field(instance, knob) => {
                self.keep_input_field(instance, knob, value).map(|()| true)?
            }
            None => match self.unswitched(instance, knob) {
                Some(why) => return Err(why),
                None if waits && self.waits_for_code(instance, knob, value) => return Ok(()),
                None => {
                    self.change_knob(instance, knob, value)?;
                    for reader in self.filled_by(instance) {
                        self.start_over_once(&reader)?;
                    }
                    false
                }
            },
        };
        self.unchanged.run_anew();
        self.news.given = true;
        self.keep_knob(instance, knob, value);
        if !switched {
            self.knobs_changed();
        }
        Ok(())
    }

    /// Whether `instance` is an input node, in whichever section, to whose value alone `knob` is
    /// said, as a field of it.
    fn has_field(&mut self, instance: &str, knob: &str) -> bool {
        let own = self.giver(instance).ok().map(|g| g.port.clone());
        let port = own.or_else(|| self.producers.iter().find_map(|p| p.port_of_input(instance).cloned()));
        port.is_some_and(|p| !crate::input::passed_over(&p, knob))
    }

    /// The node instances holding state made of the changes node instance `instance` gives, directly
    /// or through node instances holding none, where it makes them of nothing: made otherwise from
    /// now on they are all there is again, so that state begins over with them. Those made of what
    /// it reads go on from what was given, the state holding what was made before too.
    fn filled_by(&self, instance: &str) -> Vec<String> {
        let Source::BuiltPipeline(s) = &self.source else { return vec![] };
        // Asked cheaply first: hardly any gives changes.
        let gives = |c: &crate::Node| c.outputs.iter().any(|p| p.changes.is_some() || p.has_members());
        let Some(c) = crate::split::node_of(s, &self.lib, instance).filter(gives) else { return vec![] };
        if s.edges.iter().any(|e| e.to.instance == instance && !crate::asking::hears(&e.to, &c)) {
            return vec![];
        }
        let Ok(whole) = crate::members::through(s, &self.lib, crate::members::Through::Members) else { return vec![] };
        let node = |id: &str| whole.library.node(&whole.pipeline.instances.iter().find(|n| n.id == id)?.node);
        // Whether the member `path` of what `p` carries, or all of it where that is empty, is changes.
        fn changes(p: &crate::Port, path: &str) -> bool {
            let mut steps = path.split('.').filter(|s| !s.is_empty()).map(|s| p.parts.as_ref()?.parts.iter().position(|t| t.name == s));
            match steps.next() {
                None => p.changes.is_some(),
                Some(None) => false,
                Some(Some(k)) => changes(&p.member(k), path.trim_start_matches('.').split_once('.').map_or("", |s| s.1)),
            }
        }
        let (mut from, mut found, mut i) = (vec![instance.to_string()], vec![], 0);
        while i < from.len() {
            let at = from[i].clone();
            let giver = node(&at);
            for e in whole.pipeline.edges.iter().filter(|e| e.from.instance == at) {
                let of = |p: &crate::Port| e.from.port.strip_prefix(p.name).filter(|r| r.is_empty() || r.starts_with('.')).is_some_and(|r| changes(p, r));
                let changes = giver.as_ref().is_some_and(|c| c.outputs.iter().any(of));
                let to = &e.to.instance;
                let Some(reader) = node(to).filter(|_| changes && to != instance && !found.contains(to)) else { continue };
                let holds = reader.functions.iter().any(|f| f.writes.contains(&crate::Write::State));
                if holds {
                    found.push(to.clone());
                } else if !from.contains(to) {
                    from.push(to.clone());
                }
            }
            i += 1;
        }
        found
    }

    /// Node instance `instance` of `pipeline`, this pipeline's, of `c`, goes on with the strategy
    /// `value` picks ([`crate::strategy`]), wherever it runs. Where that says or reads other edges
    /// than the one before (one that asks, in the place of an idle one), the pipeline wired so
    /// takes over ([`CompiledPipeline::take_pipeline`]), the node instance in it the same.
    fn pick_strategy(&mut self, pipeline: &crate::BuiltPipeline, c: &crate::Node, instance: &str, value: f64) -> Result<(), String> {
        let knob = crate::strategy::STRATEGY;
        let modes = c.knobs.iter().find(|k| k.name == knob).map_or(&[][..], |k| k.modes);
        if !modes.iter().any(|m| m.value == value) {
            return Err(format!("knob `{knob}` of `{instance}` refused: none of its {} strategies is numbered {value}", modes.len()));
        }
        let of = |all: &[(String, f64)]| all.iter().rev().find(|k| k.0 == knob).map(|k| k.1);
        let set = self.caller.knobs.iter().find(|(n, k, _)| n == instance && k == knob).map(|k| k.2);
        let was = set.or_else(|| of(&pipeline.instances.iter().find(|n| n.id == instance)?.knobs)).unwrap_or(0.0);
        self.change_knob(instance, knob, value)?;
        let before = self.caller.knobs.clone();
        self.keep_knob(instance, knob, value);
        // A far machine's part of a pipeline is wired by both ends, whichever is picked.
        if pipeline.given.is_some() || crate::strategy::wired_alike(c, was, value) {
            return Ok(());
        }
        self.take_pipeline(pipeline);
        // Where the pipeline is deterministic it took over, or did not.
        let took = self.caller.took.take().unwrap_or(Ok(()));
        if took.is_err() {
            self.caller.knobs = before;
            self.change_knob(instance, knob, was)?;
        }
        took
    }

    /// The declaration of node instance `instance` of the pipeline where a feature turned off
    /// leaves it out of this compiled pipeline ([`crate::features`]).
    fn left_out_instance(&self, instance: &str) -> Option<crate::Node> {
        let Source::BuiltPipeline(s) = &self.source else { return None };
        let there = self.plan.instances.iter().any(|n| n.id == instance) || self.producers.iter().any(|p| p.has(instance));
        let spec = s.instances.iter().find(|n| n.id == instance).filter(|_| !there && !self.runs_far(instance))?;
        self.lib.node(&spec.node)
    }

    /// Whether node instance `instance` of the pipeline, wherever it runs, keeps a state, its own or
    /// its strategies'; so one of a node not listed as it stands.
    fn keeps_state(&self, instance: &str) -> bool {
        let Source::BuiltPipeline(s) = &self.source else { return false };
        let node = s.instances.iter().find(|n| n.id == instance).and_then(|n| self.lib.node(&n.node));
        node.is_none_or(|c| c.asks.is_some() || super::take_over::stateful(&c))
    }

    /// Whether node instance `instance` runs on a far machine for this pipeline or one of its
    /// producers.
    pub(super) fn runs_far(&self, instance: &str) -> bool {
        self.far_runs().any(|r| r.has(instance)) || self.producers.iter().flat_map(|p| p.far_runs()).any(|r| r.has(instance))
    }

    /// Knob `knob` of `instance` joins those set ([`CompiledPipeline::knobs_set`]) at `value`.
    fn keep_knob(&mut self, instance: &str, knob: &str, value: f64) {
        self.caller.knobs.retain(|(n, k, _)| (n.as_str(), k.as_str()) != (instance, knob));
        self.caller.knobs.push((instance.into(), knob.into(), value));
    }

    /// Names the outputs the runs from now on give and read back
    /// ([`CompiledPipeline::next_values`]): `None` all, as a pipeline starts. An output not named
    /// is not read back to the host, and once asked for fewer long enough, not computed
    /// ([`CompiledPipeline::asking`]); named again later, a run gives its value once a pipeline
    /// computing it runs (the next, of a deterministic pipeline). A name of no output is refused,
    /// the outputs given as before.
    pub fn want_outputs(&mut self, names: Option<&[&str]>) -> Result<(), String> {
        if let Some(names) = names {
            self.known_outputs(names)?;
        }
        let wanted = names.map(|n| n.iter().map(|n| n.to_string()).collect());
        let changed = wanted != self.caller.wanted;
        self.caller.wanted = wanted;
        self.not_read();
        self.follow_asked(changed);
        Ok(())
    }

    /// Refuses the first of `names` naming no output.
    pub(super) fn known_outputs(&self, names: &[&str]) -> Result<(), String> {
        match names.iter().find(|n| !self.names_output(n)) {
            Some(n) => Err(format!("no output `{n}`")),
            None => Ok(()),
        }
    }

    /// Whether `name` names one of its outputs, or of the pipeline to take over from it
    /// ([`CompiledPipeline::take_pipeline`]).
    pub(crate) fn names_output(&self, name: &str) -> bool {
        self.outputs.iter().any(|o| o.0 == name) || self.awaits_output(name)
    }

    /// Sets the slots a run of calls writing one does not read back at its end: those of outputs
    /// not given as words, and of what other sections read where it lives
    /// ([`CompiledPipeline::hands_there`]), unless an output given as words has the same slot.
    pub(super) fn not_read(&mut self) {
        let there = |name: &str| self.there.contains_key(name);
        let caller = self.gives.is_some();
        let words = |name: &str| self.wants(name) && self.computes(name) && self.format(name) == super::Format::Words && (caller || !there(name));
        let given = || self.gives.iter().flat_map(|g| &g.1);
        let kept = self.outputs.iter().filter(|o| words(&o.0)).chain(given().filter(|g| !there(&g.0)));
        let kept: HashSet<usize> = kept.map(|o| o.1).collect();
        self.unwanted = self.outputs.iter().chain(given()).map(|o| o.1).filter(|s| !kept.contains(s)).collect();
    }

    /// What it gives other sections by the names in `there` they all read on that back end alone: made on
    /// it, it is handed on where it lives, read back by nobody.
    pub(crate) fn hands_there(&mut self, there: HashMap<String, Arc<dyn crate::Backend>>) {
        let same = there.len() == self.there.len() && there.iter().all(|(n, b)| self.there.get(n).is_some_and(|a| Arc::ptr_eq(a, b)));
        if !same {
            self.there = there;
            self.not_read();
        }
    }

    /// Whether the runs give output `name` ([`CompiledPipeline::want_outputs`]).
    pub(super) fn wants(&self, name: &str) -> bool {
        self.caller.wanted.as_ref().is_none_or(|w| w.contains(name))
    }

    /// What input node `name` holds: its type and the parts of it its readers read. A value
    /// set at it is of exactly that.
    pub fn input_element(&self, name: &str) -> Result<&InputElement, String> {
        let of_producer = || self.producers.iter().flat_map(|p| &p.inputs).find(|(n, _)| n == name).map(|(_, e)| e);
        self.own_input(name).or_else(of_producer).ok_or(format!("no input node `{name}`"))
    }

    /// What input node `name` holds in this pipeline's own part, if it is there.
    pub(super) fn own_input(&self, name: &str) -> Option<&InputElement> {
        let n = self.plan.instances.iter().position(|p| p.id == name)?;
        self.dynamic[n].as_any().downcast_ref::<crate::input::Giver>().map(|g| &g.element)
    }

    /// Sets input node `name`'s value (in its type's stored form), made of `element`, from the
    /// next run on, until set again; one of a type of changes for the next run alone, which
    /// receives it ([`CompiledPipeline::changes_received`]), joined with those set before it since
    /// the last run, oldest first ([`crate::Port::changes`]), but the first after the input was
    /// named as one to give whole ([`CompiledPipeline::restarted`]), which replaces them. A value
    /// the input holds already, or changes holding none, is nothing new to who reads it, over
    /// whatever edge, but to a reader owed it. Unlike a knob it remakes no node instance and builds
    /// nothing. A value holding parts besides those its readers read is taken without them, and one
    /// lacking a part its type lets it lack as having none of it ([`crate::input::narrowed`]).
    /// Refused, with nothing changed, when there is no such input
    /// (one nothing reads is dropped), when it holds another element than `element` (but for
    /// such parts, [`CompiledPipeline::input_element`]),
    /// when the words are not whole elements, or when the pipeline has failed. An input node
    /// only another combination of the switchable set has keeps the value for when a switch
    /// brings it ([`super::switch`]).
    ///
    /// What is said of a value of an input node by whatever gives it ([`crate::asking::told`]) is set
    /// before that value, and given with it: every part reading both takes them in one run.
    ///
    /// What is wrong in it, by its type's checks, is said for each of its readers as it is set
    /// ([`CompiledPipeline::warned`]): where one cannot go on, the pipeline has failed.
    ///
    /// The first value set for a run is set at the pipeline that is to run it: one waiting to take
    /// over does so before, or after that run ([`CompiledPipeline::restarted`]).
    ///
    /// Values enter in the order they are given in, whoever gives them: what the input node's source
    /// ([`CompiledPipeline::source`]) gave before is set before this one.
    pub fn set_input(&mut self, name: &str, element: &InputElement, words: Vec<u32>) -> Result<(), String> {
        self.before_fed();
        self.take_answered(name);
        self.keep_input(name, element, words)
    }

    /// [`CompiledPipeline::set_input`] at this pipeline, whatever waits.
    pub(super) fn keep_input(&mut self, name: &str, element: &InputElement, words: Vec<u32>) -> Result<(), String> {
        if let Some(of) = crate::asking::told_of(name) {
            self.caller.telling.insert(of.into(), (element.clone(), words));
            return Ok(());
        }
        // Said of this value alone, it is held by the parts that hear it, and by nobody else.
        let told = crate::asking::told(name);
        let said = self.caller.telling.remove(name);
        let heard = self.input_element(&told).cloned();
        let hears = heard.is_ok() || self.switched_away(&told);
        let said = said.or_else(|| Some((heard.ok()?, vec![]))).filter(|_| hears);
        let mut sets: Vec<Setting> = said.into_iter().map(|(element, words)| self.setting(&told, element, words)).collect();
        sets.push(self.setting(name, element.clone(), words));
        self.look_at(name, element, &sets.last().expect("the value itself").words)?;
        self.give_inputs(sets.iter().filter(|s| !s.away).map(|s| (&*s.name, &s.element, s.words.clone(), s.label.clone())).collect())?;
        for Setting { name, element, words, waits, away, entered, .. } in sets {
            if away {
                self.caller.whole.remove(&name);
            }
            if entered.is_some() || !words.is_empty() {
                self.entered(&name, entered);
            }
            crate::input::set_whole(&mut self.caller.inputs, &name, &element, words, waits.as_ref());
        }
        Ok(())
    }

    /// What setting input node `name` to `words`, of `element`, comes to, nothing set yet.
    fn setting(&mut self, name: &str, element: InputElement, words: Vec<u32>) -> Setting {
        let words: Arc<[u32]> = words.into();
        let whole = self.caller.whole.get(name).copied();
        let away = self.switched_away(name);
        let waits = match away {
            _ if whole == Some(GivenWhole::Replaces) => None,
            true => self.switch.as_ref().and_then(|s| s.port_of(&element.ty)),
            false => self.waiting(name),
        };
        // The one place values enter, before any joins another.
        let (entered, label) = self.entering(name, &element, &words);
        Setting { name: name.into(), element, words, waits, away, entered, label }
    }

    /// The port of input node `name`, of a type of changes, where changes set at it wait for a
    /// run to take them.
    fn waiting(&mut self, name: &str) -> Option<crate::Port> {
        let own = self.giver(name).ok().filter(|g| g.value.as_ref().is_some_and(|v| !v.is_empty())).map(|g| &g.port);
        let own = own.filter(|p| p.changes.is_some()).cloned();
        own.or_else(|| self.producers.iter().find_map(|p| p.waiting(name)))
    }

    /// [`CompiledPipeline::set_input`], without keeping what was set; `label`: that of what entered
    /// so far.
    pub(crate) fn give_input(&mut self, name: &str, element: &InputElement, words: Arc<[u32]>, label: Labelled) -> Result<(), String> {
        self.give_inputs(vec![(name, element, words, label)])
    }

    /// [`CompiledPipeline::give_input`] of several, taken together by whatever part holds more of
    /// them than one; where one is refused, none is given.
    fn give_inputs(&mut self, sets: Vec<(&str, &InputElement, Arc<[u32]>, Labelled)>) -> Result<(), String> {
        if let Some(f) = &self.failed {
            return Err(f.to_string());
        }
        // An input node read by several parts is in each: every one is given the value; one it
        // is no value for, none is.
        let mut theirs: Vec<Vec<crate::asynchronous::Sets>> = self.producers.iter().map(|_| vec![]).collect();
        let mut mine = vec![];
        for (name, element, words, label) in &sets {
            let mut held = false;
            let whole = self.caller.whole.get(*name).copied();
            for (p, sets) in self.producers.iter().zip(&mut theirs).filter(|(p, _)| p.has(name)) {
                held = true;
                sets.push(crate::asynchronous::Sets { instance: name.to_string(), words: p.takes(name, element, words)?, whole, label: label.clone() });
            }
            match self.giver(name) {
                Ok(g) => mine.push((*name, crate::input::taken(&g.port, &g.element, name, element, words)?, whole, label.clone())),
                Err(none) if !held => return Err(none),
                Err(_) => {}
            }
        }
        for (name, ..) in &sets {
            if self.caller.whole.remove(*name).is_some() {
                // It takes the place of what the input still held, or comes after it, and is a
                // change for whatever began before.
                let instances = &self.plan.instances;
                self.arrived_but.retain(|(n, _)| instances[*n].id != *name);
                self.gives.iter().for_each(|g| g.0.given_whole(name));
            }
        }
        for (p, sets) in self.producers.iter_mut().zip(theirs).filter(|(_, sets)| !sets.is_empty()) {
            p.set_inputs(sets)?;
        }
        for (name, words, whole, label) in mine {
            if whole.is_none() {
                self.set_after_what_stands(name, &words);
            }
            let compared = self.unchanged.counts();
            let changed = self.giver(name)?.set(words, compared, whole == Some(GivenWhole::Replaces))?;
            self.news.given |= changed || !compared;
            self.input_changed(name, changed);
            self.labels.enter([(name.to_string(), label)]);
        }
        Ok(())
    }

    /// The run just made received the changes set at its input nodes: each of a type of changes
    /// ([`crate::Port::changes`]) holds the empty change from now on, until set again, so that
    /// one left standing is taken in by no second run. A state it filled that starts over later
    /// is given what is held then by the pipeline around ([`CompiledPipeline::restarted`]). A far
    /// machine's pipeline keeps them until its next, as this one may be left yet
    /// ([`CompiledPipeline::leave_given`]).
    pub(super) fn changes_received(&mut self) {
        let (compared, left) = (self.unchanged.counts(), self.runs_for_a_caller());
        for n in 0..self.plan.instances.len() {
            let Some(giver) = self.dynamic[n].as_any_mut().downcast_mut::<crate::input::Giver>() else { continue };
            if giver.port.changes.is_none() || giver.value.as_ref().is_none_or(crate::input::SetWords::is_empty) {
                continue;
            }
            let took = giver.value.as_ref().filter(|_| left).map(crate::input::SetWords::one);
            let changed = giver.set(Arc::from([]), compared, true).expect("no words are whole elements");
            let name = self.plan.instances[n].id.clone();
            if let (Some(began), Some(words)) = (&mut self.began, took) {
                began.entered.push((name.clone(), words));
            }
            self.input_changed(&name, changed);
        }
    }

    /// Sets field `field` of input node `name`'s value (in its first element) to `value`, the
    /// rest as it was ([`crate::Field`]); refused as [`CompiledPipeline::set_input`] is, or when
    /// the type has no such field. What is a knob of the input node and no field of its value (a
    /// feature it requests, a view's knob of the system) is set as one, or refused as one
    /// ([`CompiledPipeline::set_knob`]).
    pub fn set_input_field(&mut self, name: &str, field: &str, value: f64) -> Result<(), String> {
        if self.knob_of_input(name, field) {
            return self.set_knob(name, field, value);
        }
        self.before_fed();
        self.take_answered(name);
        self.keep_input_field(name, field, value)
    }

    /// Whether `name` is a knob of input node `input`, no field of its value
    /// ([`crate::input::passed_over`]), whichever part reads it.
    fn knob_of_input(&mut self, input: &str, name: &str) -> bool {
        let member = self.switch.as_ref().is_some_and(|s| s.member(input, name).is_some());
        let over = |p: &crate::Port| crate::input::passed_over(p, name);
        member || self.giver(input).is_ok_and(|g| over(&g.port)) || self.producers.iter().any(|p| p.port_of_input(input).is_some_and(over))
    }

    /// Why knob `knob` of input node `input` is not set while the pipeline runs, where it requests
    /// a feature outside the switchable set.
    fn unswitched(&self, input: &str, knob: &str) -> Option<String> {
        let ty = &self.input_element(input).ok()?.ty;
        crate::features::stated_by(&self.lib, ty).contains(&knob).then(|| {
            let set = super::SWITCHABLE;
            format!("`{knob}` of `{input}` requests a feature the pipeline is compiled for: only one stated switchable (`{set}{knob}=1`) is switched while it runs")
        })
    }

    /// [`CompiledPipeline::set_input_field`] at this pipeline, whatever waits.
    fn keep_input_field(&mut self, name: &str, field: &str, value: f64) -> Result<(), String> {
        let (entered, label) = self.entering_field(name, field, value);
        if !self.switched_away(name) {
            self.give_input_field(name, field, value, label)?;
        }
        self.entered(name, entered);
        crate::input::set_field(&mut self.caller.inputs, name, field, value);
        self.due(name);
        Ok(())
    }

    /// Sets an input node as `set` says: its whole value, then its fields, as given before.
    pub(crate) fn set_input_again(&mut self, set: &InputSet) -> Result<(), String> {
        if let Some((element, words)) = &set.words {
            self.keep_input(&set.name, element, words.one().to_vec())?;
            if set.sourced {
                self.is_sourced(&set.name);
            }
        }
        set.fields.iter().try_for_each(|(f, v)| self.keep_input_field(&set.name, f, *v))
    }

    /// The value now kept of input node `name` was given by its source.
    pub(super) fn is_sourced(&mut self, name: &str) {
        self.caller.inputs.iter_mut().filter(|i| i.name == name).for_each(|i| i.sourced = true);
    }

    /// What the caller set at its input nodes since compilation, each once, in the order of
    /// their latest change: what a pipeline compiled anew needs to be given as this one is.
    pub(crate) fn inputs_set(&self) -> &[InputSet] {
        &self.caller.inputs
    }

    /// [`CompiledPipeline::set_input_field`], without keeping what was set; `label`: that of what
    /// entered so far.
    pub(crate) fn give_input_field(&mut self, name: &str, field: &str, value: f64, label: Labelled) -> Result<(), String> {
        if let Some(f) = &self.failed {
            return Err(f.to_string());
        }
        // In every part holding it ([`CompiledPipeline::give_input`]).
        let mut held = false;
        for p in self.producers.iter_mut().filter(|p| p.has(name)) {
            p.set_input_field(name, field, value, label.clone())?;
            held = true;
        }
        if held && self.own_input(name).is_none() {
            return Ok(());
        }
        let compared = self.unchanged.counts();
        let giver = self.giver(name)?;
        let words = crate::input::with_fields(&giver.port, giver.value.as_ref().map(|v| v.one().to_vec()), &[(field.to_string(), value)])?;
        let changed = giver.set(words.expect("fields given").into(), compared, true)?;
        self.news.given |= changed || !compared;
        self.input_changed(name, changed);
        self.labels.enter([(name.to_string(), label)]);
        Ok(())
    }

    /// The node instance object of input node `name`.
    pub(super) fn giver(&mut self, name: &str) -> Result<&mut crate::input::Giver, String> {
        let n = self.plan.instances.iter().position(|p| p.id == name);
        n.and_then(|n| self.dynamic[n].as_any_mut().downcast_mut::<crate::input::Giver>())
            .ok_or(format!("no input node `{name}`"))
    }

    /// The input nodes read (at any depth) by a node instance [`CompiledPipeline::set_knob`]
    /// remade, or whose state started over (a switch, a pipeline taken over,
    /// [`CompiledPipeline::start_over`]), since this was last asked, each once: their readers'
    /// state started over, as at the first run, so the pipeline around gives each what is held now:
    /// of a world's changes, the whole world with every change since joined into it, which replaces
    /// what waits there; what waited on the edges from there to that state alone is dropped. Asking
    /// takes them.
    ///
    /// They are what the next run is to be given anew: a compiled pipeline ready to take over from
    /// this one (a switch waited for it, a pipeline handed, other outputs asked for) does so as
    /// this is asked, or the first value set, and none does from there to that run. So what is made
    /// for the pipeline as it is then ([`CompiledPipeline::inputs`]) is run by it, wherever it is
    /// made and however late it comes ([`crate::renderer::Shot::restarted`]).
    ///
    /// None is named that has a source ([`CompiledPipeline::source`]): the source is told, and
    /// gives what holds now, taken after what waits there.
    pub fn restarted(&mut self) -> Vec<String> {
        self.gather_restarted();
        self.sources_anew();
        let named = std::mem::take(&mut self.caller.restarted);
        self.caller.whole.extend(named.iter().map(|i| (i.clone(), GivenWhole::Replaces)));
        named
    }

    /// Names every input node whose readers' state started over since
    /// [`CompiledPipeline::restarted`] was last asked, wherever that was.
    pub(super) fn gather_restarted(&mut self) {
        self.before_fed();
        // Those filling state a far machine started over, by the values entering it.
        for n in 0..self.plan.instances.len() {
            let Some(run) = self.far_run(n) else { continue };
            let slots: Vec<usize> = run.restarted().into_iter().filter_map(|k| self.plan.instances[n].bound[k]).collect();
            if slots.is_empty() {
                continue;
            }
            self.inputs_behind(slots.clone()).into_iter().for_each(|i| self.names_restarted(i));
            self.leave_out(slots, &BTreeSet::from([self.plan.instances[n].id.clone()]).into(), None);
        }
        // Those filling state a producer started over as a value arrived there.
        for i in self.producers.iter().flat_map(|p| p.take_restarted()).collect::<Vec<_>>() {
            self.names_restarted(i);
        }
    }

    /// Input node `input` is one of [`CompiledPipeline::restarted`], named once.
    pub(super) fn names_restarted(&mut self, input: String) {
        self.labels.lacks(&input);
        if !self.caller.restarted.contains(&input) {
            self.caller.restarted.push(input);
        }
    }

    /// The knobs [`CompiledPipeline::set_knob`] set since compilation, each once with its latest
    /// value, in the order of their latest change: what a pipeline compiled anew needs to be set as
    /// this one is.
    pub fn knobs_set(&self) -> &[Knob] {
        &self.caller.knobs
    }

    /// [`CompiledPipeline::set_knob`], without keeping what was set.
    fn change_knob(&mut self, instance: &str, knob: &str, value: f64) -> Result<(), String> {
        if let Some(f) = &self.failed {
            return Err(f.to_string());
        }
        self.settable(instance)?;
        if let Some(c) = self.left_out_instance(instance) {
            // The system's own of one on a far machine: held where the node instance runs.
            let systems = |name: &str| crate::model::NODE_KNOBS.iter().any(|k| k.name == name);
            if systems(knob) && self.lib.node_knobs(&c).iter().any(|k| k.name == knob) {
                return crate::of_system::time_limit(instance, value).map(|_| ());
            }
            let has = c.knobs.iter().any(|k| k.name == knob);
            return if has { Ok(()) } else { Err(format!("`{instance}` has no knob `{knob}`")) };
        }
        // The pipelines calling open functions over the node instance as they arrive are told first
        // whether their code builds with the value: they take it with the state made with it.
        for p in self.producers.iter().filter(|p| !p.has(instance) || p.far_runs().any(|r| r.has(instance))) {
            p.try_knob(instance, knob, value)?;
        }
        // The part running a far machine's node instance is the one its run is of.
        let run = match &self.source {
            Source::BuiltPipeline(s) => crate::far::run_with(s, instance),
            Source::Part => None,
        };
        // A node instance is one, with one set of knobs, in every part holding functions of it: the
        // part it is of first, then each holding functions that run apart from its others.
        let apart: Vec<usize> = (0..self.producers.len()).filter(|&p| self.producers[p].holds_functions(instance)).collect();
        if let Some(p) = self.producers.iter().position(|p| p.has(run.as_deref().unwrap_or(instance))) {
            self.try_knob(instance, knob, value)?;
            for p in std::iter::once(p).chain(apart) {
                let restarted = self.producers[p].set_knob(instance, knob, value)?;
                restarted.into_iter().for_each(|i| self.names_restarted(i));
            }
            if self.holds_functions(instance) {
                self.knob_contained(instance, knob, |p| p.set_knob_unguarded(instance, knob, value))?;
            }
            return Ok(());
        }
        if let Some(run) = (0..self.plan.instances.len()).filter_map(|n| self.far_run(n)).find(|r| r.has(instance)) {
            return run.set_knob(instance, knob, value);
        }
        self.knob_contained(instance, knob, |p| p.set_knob_unguarded(instance, knob, value))?;
        for p in apart {
            let restarted = self.producers[p].set_knob(instance, knob, value)?;
            restarted.into_iter().for_each(|i| self.names_restarted(i));
        }
        Ok(())
    }

    /// Whether this pipeline holds functions of node instance `instance` itself: it is a node
    /// instance of its own here, not what arrives of another part's.
    fn holds_functions(&self, instance: &str) -> bool {
        let n = self.plan.instances.iter().position(|p| p.id == instance);
        n.is_some_and(|n| !self.plan.instances[n].node.is_empty() && !self.known().arrives(n))
    }

    /// Refuses knob `knob` of node instance `instance` of another pipeline at `value` where code of
    /// this one calling open functions over it as they arrived would not build with it; changes
    /// nothing.
    pub(crate) fn try_knob(&mut self, instance: &str, knob: &str, value: f64) -> Result<(), String> {
        if let Some(f) = &self.failed {
            return Err(f.to_string());
        }
        let arrived: Vec<usize> = self.arrived_of(instance);
        self.knob_contained(instance, knob, |p| {
            let at = p.followers(&arrived).into_iter().chain(arrived).collect();
            p.try_builds(p.with_knob(at, knob, value)).map_err(|e| format!("knob `{knob}` of `{instance}` refused: {e}"))
        })
    }

    /// Refuses a node instance made again, naming the node instance it is made again for.
    pub(super) fn settable(&self, instance: &str) -> Result<(), String> {
        let n = self.plan.instances.iter().position(|p| p.id == instance);
        match n.and_then(|n| self.made_again_for(n)) {
            Some(of) => Err(format!("`{instance}` is made again over the state of `{of}`, and takes the knobs of `{of}`: set them there")),
            None => Ok(()),
        }
    }

    /// The node instance as made of the pipeline that node instance `n` is made again for, at any
    /// depth, if it is.
    pub(super) fn made_again_for(&self, n: usize) -> Option<&str> {
        let again = |m: usize| {
            let late = self.plan.shadow.get(&m).copied().filter(|&o| o != m);
            let crossed = || self.over_gates.iter().find_map(|c| Some(c.closure[c.shadows.iter().position(|&s| s == m)?]));
            late.or_else(crossed)
        };
        let mut at = n;
        while let Some(o) = again(at) {
            at = o;
        }
        let arrived = self.arriving.iter().find_map(|a| Some(&a.origins[a.shadows.iter().position(|&s| s == at)?]));
        arrived.map(String::as_str).or_else(|| (at != n).then(|| self.plan.instances[at].id.as_str()))
    }

    /// The node instances made again for node instance `instance` of another pipeline as it
    /// arrived.
    fn arrived_of(&self, instance: &str) -> Vec<usize> {
        let all = self.arriving.iter().flat_map(|a| a.shadows.iter().zip(&a.origins));
        all.filter(|(_, o)| *o == instance).map(|(&s, _)| s).collect()
    }

    /// `change` of knob `knob` of node instance `instance`, a crash in it failing the pipeline.
    fn knob_contained(&mut self, instance: &str, knob: &str, change: impl FnOnce(&mut CompiledPipeline) -> Result<(), String>) -> Result<(), String> {
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| change(self)));
        out.unwrap_or_else(|panic| {
            let failure = Failure::new(instance, format!("panicked while knob `{knob}` changed: {}", panic_text(&*panic)));
            let text = failure.to_string();
            (self.failed, self.half_changed) = (Some(failure), true);
            Err(text)
        })
    }

    /// [`CompiledPipeline::set_knob`] on a node instance this pipeline runs, a crash not contained.
    fn set_knob_unguarded(&mut self, instance: &str, knob: &str, value: f64) -> Result<(), String> {
        let n = self
            .plan
            .instances
            .iter()
            .position(|p| p.id == instance)
            .ok_or(format!("no node instance `{instance}`"))?;
        let k = self.plan.instances[n]
            .knobs
            .values
            .iter()
            .position(|(name, _)| *name == knob)
            .ok_or(format!("`{instance}` has no knob `{knob}`"))?;
        let value = crate::model::as_read(&self.plan.instances[n].decl.knobs, knob, value);
        if self.plan.instances[n].knobs.values[k].1 == value {
            return Ok(());
        }
        if crate::strategy::is_of(&self.plan.instances[n].decl, knob) {
            self.plan.instances[n].knobs.values[k].1 = value;
            self.tell_strategy(n);
            return Ok(());
        }
        let refused = |e| format!("knob `{knob}` of `{instance}` refused: {e}");
        let (now, later) = self.taking(n);
        if !later.is_empty() {
            self.try_builds(self.with_knob(now.iter().copied().chain(later).collect(), knob, value)).map_err(refused)?;
        }
        for &m in now.iter().filter(|&&m| m != n) {
            let old = self.words_knobs(m);
            self.given_knobs.insert(m, old);
        }
        self.make_anew(self.with_knob(now.clone(), knob, value)).map_err(refused)?;
        self.filled_again(&now);
        self.state_from_object(n);
        Ok(())
    }

    /// The node instances taking a knob of node instance `n`: those made again for it given its
    /// state, made with the value, before anything calls them, and it, now; the others, once they
    /// are given state made with it.
    fn taking(&self, n: usize) -> (Vec<usize>, Vec<usize>) {
        let now = self.given_next(n);
        let arrived = self.arrived_of(&self.plan.instances[n].id);
        let mut later = self.followers(&[n]);
        later.extend(self.followers(&arrived).into_iter().chain(arrived));
        later.retain(|m| !now.contains(m));
        (now, later)
    }

    /// The node instances whose knobs are set as one where knob `knob` of node instance `instance`
    /// is set to `value` ([`CompiledPipeline::set_knob_unguarded`],
    /// [`CompiledPipeline::try_knob`]), and those they have then.
    pub(super) fn set_together(&self, instance: &str, knob: &str, value: f64) -> Vec<KnobsOf> {
        let sets = match self.plan.instances.iter().position(|p| p.id == instance && p.knobs.values.iter().any(|k| k.0 == knob)) {
            Some(n) if crate::strategy::is_of(&self.plan.instances[n].decl, knob) => return vec![],
            Some(n) => {
                let (now, later) = self.taking(n);
                let all = (!later.is_empty()).then(|| now.iter().copied().chain(later).collect());
                all.into_iter().chain([now]).collect()
            }
            None => {
                let arrived = self.arrived_of(instance);
                vec![self.followers(&arrived).into_iter().chain(arrived).collect()]
            }
        };
        sets.into_iter().filter(|s: &Vec<usize>| !s.is_empty()).map(|s| self.with_knob(s, knob, value)).collect()
    }

    /// Starts node instance `instance` over, live: its state as at the first run (the input nodes
    /// filling it named by [`CompiledPipeline::restarted`]) and what late edges carry of its
    /// outputs empty, each a grid's of the size it has where it is read, as a switch starts over
    /// what it makes otherwise ([`super::switch`]); nothing is compiled. A history the node
    /// instance reads of its own output starts again, and no other does: what other node instances
    /// made of it before stays. A node instance on a far machine starts over there
    /// ([`crate::far`]); one a feature turned off leaves out has no state, and starts so when it is
    /// there again. Refused where there is no such node instance, where it is the system's own (an
    /// input node, a gate) or made again for another, and by a failed pipeline.
    pub fn start_over(&mut self, instance: &str) -> Result<(), String> {
        self.with_none_lost(|p| p.start_over_once(instance))
    }

    /// [`CompiledPipeline::start_over`], the far machines known to be lost run without.
    fn start_over_once(&mut self, instance: &str) -> Result<(), String> {
        if let Some(f) = &self.failed {
            return Err(f.to_string());
        }
        self.settable(instance)?;
        if self.left_out_instance(instance).is_some() {
            return Ok(());
        }
        self.news.given = true;
        // Of one on a far machine too, whose requests stand here.
        if self.keeps_state(instance) {
            self.void_said(&HashSet::from([instance.to_string()]));
        }
        // The part running a far machine's node instance is the one its run is of.
        let run = match &self.source {
            Source::BuiltPipeline(s) => crate::far::run_with(s, instance),
            Source::Part => None,
        };
        let held = |p: &crate::asynchronous::Producer| p.has(run.as_deref().unwrap_or(instance));
        // What it gives another part arrives there at a node instance of its name.
        let here = self.plan.instances.iter().position(|p| p.id == instance);
        // Every part holding functions of it starts over what it holds: the part the node instance
        // is of, and each holding functions that run apart from its others.
        let apart: Vec<usize> = (0..self.producers.len()).filter(|&p| self.producers[p].holds_functions(instance)).collect();
        let begin = |p: &mut CompiledPipeline, n: usize| {
            p.contained(|p| {
                let all = p.given_next(n);
                all.iter().for_each(|&m| p.object_anew(m));
                p.begin_again(&all);
                p.hear_again(false);
            })
            .map_err(|f| f.to_string())
        };
        if let Some(p) = self.producers.iter().position(held).filter(|_| here.is_none_or(|n| self.known().arrives(n) || self.holds_functions(instance))) {
            for p in std::iter::once(p).chain(apart) {
                let restarted = self.producers[p].start_over(instance)?;
                restarted.into_iter().for_each(|i| self.names_restarted(i));
            }
            return match here.filter(|_| self.holds_functions(instance)) {
                Some(n) => begin(self, n),
                None => Ok(()),
            };
        }
        // One on a far machine starts over there.
        if let Some(run) = (0..self.plan.instances.len()).filter_map(|n| self.far_run(n)).find(|r| r.has(instance)) {
            self.hear_again(false);
            return run.start_over(instance);
        }
        let n = here.ok_or(format!("no node instance `{instance}`"))?;
        if self.plan.instances[n].node.is_empty() {
            return Err(holds_no_state(instance));
        }
        begin(self, n)?;
        for p in apart {
            let restarted = self.producers[p].start_over(instance)?;
            restarted.into_iter().for_each(|i| self.names_restarted(i));
        }
        Ok(())
    }

    /// The state of `instances` is what their objects, just made, hold, the input nodes filling it
    /// named, and what late edges carry of their outputs empty.
    pub(super) fn begin_again(&mut self, instances: &[usize]) {
        instances.iter().for_each(|&m| self.state_from_object(m));
        self.stand_no_more(instances);
        self.empty_values(instances);
        self.filled_again(instances);
        self.unchanged.run_anew();
    }

    /// The state of `instances` started over: the input nodes filling it are named, to be given
    /// whole ([`CompiledPipeline::restarted`]), and the changes of theirs that still wait for it,
    /// on late and asynchronous edges however many edges back or at the input nodes themselves, are
    /// none for it, being among what is given; so is a value just arrived, for state that starts
    /// over by it. Another state, an output or another part takes them all the same; those made of
    /// more than those inputs, which nothing gives again, it takes too.
    pub(super) fn filled_again(&mut self, instances: &[usize]) {
        self.inputs_read(instances).into_iter().for_each(|i| self.names_restarted(i));
        self.lacks_there(instances);
        instances.iter().for_each(|&n| self.labels.begins(&self.plan.instances[n].id));
        let filled: Vec<usize> = instances.iter().copied().filter(|&n| self.holds_state(n)).collect();
        // Before whoever is to fill them is told, which goes by what is asked. One holding no state
        // lacks nothing it said it holds.
        self.void_said(&filled.iter().map(|&n| self.plan.instances[n].id.clone()).collect());
        let slots = filled.iter().flat_map(|&n| self.slots_read(n)).collect();
        let ids = filled.iter().map(|&n| self.plan.instances[n].id.clone()).collect::<BTreeSet<_>>();
        self.leave_out(slots, &ids.into(), None);
    }

    /// The input nodes `names` are given their next values whole, each as it says.
    pub(crate) fn given_whole_next(&mut self, names: BTreeMap<String, GivenWhole>) {
        self.caller.whole.extend(names);
    }

    /// What the late edges on the way to node instance `began.instance` hold, and the input nodes
    /// there not given whole since, is none for the node instances whose state, in another part
    /// reading it, began again.
    pub(crate) fn leave_out_before(&mut self, began: &Begun) {
        let instance = self.plan.instances.iter().find(|n| n.id == began.instance);
        self.leave_out(instance.map_or(vec![], |n| n.slots.clone()), &began.instances, Some(&began.given));
    }

    /// The changes that wait, on edges `slots` are made of through node instances holding no state,
    /// are none for `instances`: those late edges and input nodes hold, those node instances on the
    /// way are still to take, and those of the producers read. `before`: said of a part before the
    /// one those node instances are in, which told the producers, the input nodes there given whole
    /// since.
    fn leave_out(&mut self, mut slots: Vec<usize>, instances: &NodeInstances, before: Option<&BTreeSet<String>>) {
        if instances.is_empty() {
            return;
        }
        // The places those of the producers read wait at, and the first of what no input node makes.
        let (mut way, mut constants): (Vec<Feed>, Vec<Feed>) = (vec![], vec![]);
        // Those here that are told of it ([`super::told`]).
        let mut told = BTreeSet::new();
        let mut i = 0;
        while i < slots.len() {
            let slot = slots[i];
            i += 1;
            let Some(&(w, _)) = self.plan.writer.get(&slot) else { continue };
            let none = self.plan.ports[slot].changes.is_some() && self.given_again(slot);
            if let Some(&source) = self.plan.late.get(&slot).filter(|_| none) {
                instances.iter().for_each(|n| _ = self.left_out.entry(n.clone()).or_default().insert(source));
            }
            if self.told.can(w) {
                told.extend((before.is_none() && self.plan.ports[slot].changes.is_some()).then_some(w));
            } else if self.known.arrives(w) {
                let more = |all: &mut Vec<Feed>, of: &[Feed]| of.iter().for_each(|f| if !all.contains(f) { all.push(f.clone()) });
                if none && before.is_none() {
                    more(&mut way, self.known.way(w));
                    // Taken for the run beginning, it waits there no more.
                    self.arrived_but.push((w, instances.clone()));
                }
                if self.plan.ports[slot].changes.is_some() && before.is_none() {
                    more(&mut constants, self.known.constants(w));
                }
            } else if self.own_input(&self.plan.instances[w].id).is_some() {
                if none && before.is_none_or(|given| !given.contains(&self.plan.instances[w].id)) {
                    self.arrived_but.push((w, instances.clone()));
                }
            } else if !self.holds_state(w) {
                if !self.turns.none() {
                    let mut turns = std::mem::take(&mut self.turns);
                    turns.leave_out(&self.plan.instances[w].id, instances, |s| self.given_again(s));
                    self.turns = turns;
                }
                slots.extend(self.slots_read(w).into_iter().filter(|s| !slots.contains(s)).collect::<Vec<_>>());
            }
        }
        if !told.is_empty() {
            self.told.owe(told, instances);
        }
        if way.is_empty() && constants.is_empty() {
            return;
        }
        // Whoever makes changes of nothing new gives them again, however many sections back. The other
        // states here hold what they took, and those of every other section.
        let states = self.states();
        let within = states.first().or(instances.first()).map(|first| format!("{WITHIN}{first}"));
        let others = states.difference(instances).cloned().chain(within).collect::<BTreeSet<_>>().into();
        Feed::begin_again_along(&way, &constants, instances, &others);
    }

    /// The node instances holding state, by id.
    pub(super) fn states(&self) -> BTreeSet<String> {
        (0..self.plan.instances.len()).filter(|&n| self.holds_state(n)).map(|n| self.plan.instances[n].id.clone()).collect()
    }

    /// `but`, which changes arriving are none for, with every state here where they are given again
    /// for another section's alone ([`WITHIN`]).
    pub(super) fn none_here(&self, but: &NodeInstances) -> NodeInstances {
        let here = |id: &str| self.plan.instances.iter().any(|n| n.id == id);
        match but.iter().filter_map(|b| b.strip_prefix(WITHIN)).all(here) {
            true => but.clone(),
            false => but.union(&self.states()).cloned().collect::<BTreeSet<_>>().into(),
        }
    }

    /// The node instances the changes node instance `of` gave in the last run are none for
    /// ([`CompiledPipeline::left_out`]).
    pub(crate) fn none_for(&self, of: &str) -> NodeInstances {
        let all = self.left_out.iter().filter(|(_, s)| !s.is_empty());
        let slots = || self.plan.instances.iter().filter(|n| n.id == of).flat_map(|n| &n.slots);
        all.filter(|(_, s)| slots().any(|o| s.contains(o))).map(|(id, _)| id.clone()).collect::<BTreeSet<_>>().into()
    }

    /// As a run begins, its late slots given their values: which slots' changes are none for which
    /// node instances ([`CompiledPipeline::filled_again`]) follows from those of the run before and
    /// from what arrived, through late edges and node instances holding no state. A slot nothing
    /// else reads holds none at all.
    pub(super) fn follow_left_out(&mut self) {
        if self.may_be_left() {
            let (left_out, arrived_but) = (self.left_out.clone(), self.arrived_but.clone());
            self.began = Some(Began { left_out, arrived_but, empty: self.empty_now.clone(), waits: self.turns.waits_now(), stood: Default::default(), entered: vec![] });
        }
        self.arrived_but.extend(self.told_but());
        self.turns.begin(self.stands.taking());
        let (was, arrived) = (std::mem::take(&mut self.left_out), std::mem::take(&mut self.arrived_but));
        if was.is_empty() && arrived.is_empty() && self.turns.none() && !self.stands.leaves_out() {
            return;
        }
        let at = |p: &CompiledPipeline, ids: &[&String]| -> Vec<usize> { (0..p.plan.instances.len()).filter(|&n| ids.contains(&&p.plan.instances[n].id)).collect() };
        let changes = |p: &CompiledPipeline, s: usize| p.plan.ports[s].changes.is_some();
        let mut now: HashMap<String, HashSet<usize>> = HashMap::new();
        for (l, source) in self.plan.late.clone() {
            let ids: Vec<&String> = was.iter().filter(|(_, s)| s.contains(&source)).map(|(id, _)| id).collect();
            if ids.is_empty() || !changes(self, l) {
                continue;
            }
            let instances = at(self, &ids);
            let readers = (0..self.plan.instances.len()).filter(|&r| self.plan.instances[r].bound.contains(&Some(l)));
            if readers.collect::<Vec<_>>().into_iter().all(|r| self.fills_alone(r, &instances)) {
                self.slots[l] = self.slot_of(l, &[]);
                self.starting.insert(l);
                continue;
            }
            ids.into_iter().for_each(|id| _ = now.entry(id.clone()).or_default().insert(l));
        }
        for (w, but) in arrived {
            let instances = at(self, &but.iter().collect::<Vec<_>>());
            if self.known.arrives(w) && self.fills_alone(w, &instances) {
                self.feeds.iter().for_each(|f| f.takes_no_change(&self.plan.instances[w].id));
                continue;
            }
            let slots = self.plan.instances[w].slots.iter().copied().filter(|&s| changes(self, s)).collect::<Vec<_>>();
            but.iter().for_each(|id| now.entry(id.clone()).or_default().extend(slots.iter().copied()));
        }
        // On through the node instances that hold no state, each after those it reads: what such a
        // node instance reads that is none for others beside it, it takes by turns.
        let mut todo: Vec<usize> = (0..self.plan.instances.len()).filter(|&m| !self.holds_state(m) && !self.known.arrives(m) && self.far_run(m).is_none()).collect();
        while !todo.is_empty() {
            let waits = |m: &usize| self.slots_read(*m).iter().any(|s| self.plan.writer.get(s).is_some_and(|w| w.0 != *m && todo.contains(&w.0)));
            let (mut later, mut next): (Vec<usize>, Vec<usize>) = todo.iter().partition(|m| waits(m));
            if next.is_empty() {
                next = std::mem::take(&mut later);
            }
            for m in next {
                let mut read: Vec<usize> = self.slots_read(m).into_iter().filter(|&s| changes(self, s)).collect();
                read.sort_unstable();
                read.dedup();
                if read.is_empty() {
                    continue;
                }
                let but = |s: usize| now.iter().filter(|(_, none)| none.contains(&s)).map(|(id, _)| id.clone()).collect::<BTreeSet<_>>();
                let reads: Vec<(usize, BTreeSet<String>)> = read.into_iter().map(|s| (s, but(s))).collect();
                // What stands took what it did: what it gave is none for whom it was then too.
                let stands = self.stands.has(m);
                let mut none = match self.may_take_turns(m) && !stands {
                    true => self.turns.reads((m, &self.plan.instances[m].id), reads),
                    false => reads.iter().skip(1).fold(reads[0].1.clone(), |all, r| &all & &r.1),
                };
                let slots: Vec<usize> = self.plan.instances[m].slots.iter().copied().filter(|&s| changes(self, s)).collect();
                none.extend(self.stands.none_for(&slots).cloned());
                none.into_iter().for_each(|id| now.entry(id).or_default().extend(slots.iter().copied()));
            }
            todo = later;
        }
        // A node instance holding state takes by turns only what waited for it in another section.
        for m in (0..self.plan.instances.len()).filter(|&m| self.holds_state(m) && !self.stands.has(m)).collect::<Vec<_>>() {
            let id = &self.plan.instances[m].id;
            if self.turns.waits(id) && !self.plan.shadow.contains_key(&m) {
                let read: BTreeSet<usize> = self.slots_read(m).into_iter().filter(|&s| changes(self, s)).collect();
                let but = |s: usize| now.iter().filter(|(_, none)| none.contains(&s)).map(|(id, _)| id.clone()).collect();
                self.turns.reads((m, id), read.into_iter().map(|s| (s, but(s))).collect());
            }
        }
        self.left_out = now;
    }

    /// What waited over an asynchronous edge from `instance` to the node instances `readers` of
    /// another section, now of this one with it, `places` the values waiting, oldest first, each of
    /// the outputs
    /// `ports`: the edge gives here what the last run made, so of changes those readers take what
    /// waited in its place. Of a whole state the last is the newest that waited.
    pub(crate) fn takes_what_waited(&mut self, instance: &str, ports: &[&str], readers: &BTreeSet<String>, places: &[(Vec<Words>, Mark)]) {
        for r in 0..self.plan.instances.len() {
            if !readers.contains(&self.plan.instances[r].id) || self.plan.shadow.contains_key(&r) {
                continue;
            }
            for slot in self.plan.instances[r].bound.iter().flatten().copied().collect::<BTreeSet<_>>() {
                let source = self.plan.late_source(slot);
                let Some(&(w, _)) = self.plan.writer.get(&source).filter(|w| self.plan.instances[w.0].id == instance) else { continue };
                let Some(port) = self.plan.instances[w].slots.iter().position(|&s| s == source) else { continue };
                let name = self.plan.instances[w].decl.outputs[port].name;
                let Some(at) = ports.iter().position(|p| *p == name).filter(|_| self.plan.ports[slot].changes.is_some()) else { continue };
                let id = self.plan.instances[r].id.clone();
                if self.plan.late.contains_key(&slot) {
                    self.left_out.entry(id.clone()).or_default().insert(source);
                }
                for (words, mark) in places.iter().filter(|(_, mark)| !mark.but.contains(&id)) {
                    self.turns.waits_too(&id, slot, words[at].0.words().clone(), (*mark.but).clone());
                }
            }
        }
    }

    /// What its last run made of the outputs `ports` of node instance `instance`, which node
    /// instances of `readers` were to take in the next over an asynchronous edge, these now of
    /// another section than it; none where no such edge was, or it made none.
    pub(crate) fn not_taken(&mut self, instance: &str, ports: &[&str], readers: &BTreeSet<String>) -> Option<(Vec<Words>, Mark)> {
        let w = self.plan.instances.iter().position(|n| n.id == instance && !n.node.is_empty())?;
        let of = &self.plan.instances[w];
        let named = |p: &&str| of.decl.outputs.iter().position(|o| o.name == *p).map(|k| of.slots[k]);
        let slots = ports.iter().map(named).collect::<Option<Vec<usize>>>()?;
        let read = |&(r, k): &(usize, usize)| {
            let reader = &self.plan.instances[r];
            readers.contains(&reader.id) && reader.bound[k].is_some_and(|s| slots.contains(&self.plan.late_source(s)))
        };
        let made = |&s: &usize| self.plan.ports[s].stored.is_some() && (self.slots[s].native.is_some() || !self.slots[s].held.is_empty());
        if !self.across.iter().any(read) || !slots.iter().all(made) {
            return None;
        }
        let mark = self.mark_of(instance, &[]);
        Some((slots.into_iter().map(|s| (Crossing::Words(self.output_words(s)), self.slots[s].extent)).collect(), mark))
    }

    /// Per input node of changes, what no run took of it yet.
    pub(crate) fn not_run(&self) -> Vec<(String, Arc<[u32]>)> {
        let givers = self.plan.instances.iter().zip(&self.dynamic).filter_map(|(n, d)| Some((&n.id, d.as_any().downcast_ref::<crate::input::Giver>()?)));
        let of_changes = givers.filter(|(_, g)| g.port.changes.is_some());
        of_changes.map(|(id, g)| (id.clone(), g.value.as_ref().filter(|v| !v.is_empty()).map_or_else(|| Arc::from([]), |v| v.one()))).collect()
    }

    /// The state input nodes `inputs` fill in the node instances `instances` starts over, to be
    /// given whole: of those inputs, node instances of several sections before had taken in
    /// different changes, and here one value is for all.
    pub(crate) fn fill_again(&mut self, instances: &BTreeSet<String>, inputs: &[String]) {
        let fills = |&n: &usize| self.holds_state(n) && instances.contains(&self.plan.instances[n].id) && self.inputs_read(&[n]).iter().any(|i| inputs.contains(i));
        let over: Vec<usize> = (0..self.plan.instances.len()).filter(fills).collect();
        if !over.is_empty() {
            over.iter().for_each(|&n| self.object_anew(n));
            self.begin_again(&over);
        }
    }

    /// `run`, the calls of node instance `n` alone, the slots whose changes are none for it
    /// ([`CompiledPipeline::left_out`]) holding none meanwhile.
    pub(super) fn leaving_out(&mut self, n: usize, run: impl FnOnce(&mut CompiledPipeline)) {
        // But what it gives itself, told that others begin over.
        let slots = self.left_out.get(&self.plan.instances[n].id).into_iter().flatten().copied();
        let slots: Vec<usize> = slots.filter(|s| !self.plan.instances[n].slots.contains(s)).collect();
        let none = slots.into_iter().map(|s| (s, self.slot_of(s, &[]))).collect();
        self.with_slots(none, run);
    }

    /// Whether some slot holds changes that are none for node instance `n`: its state began again,
    /// or it took them already in a section it came from.
    pub(super) fn leaves_out(&self, n: usize) -> bool {
        !self.left_out.is_empty() && self.left_out.contains_key(&self.plan.instances[n].id)
    }

    /// Whether the value of `slot` is made of input nodes alone, through node instances holding no
    /// state, of what is always the same ([`crate::Node::always_the_same`]) and of what is told to
    /// give it again ([`super::told`]): given again, they make all of it again.
    pub(super) fn given_again(&self, slot: usize) -> bool {
        let (mut slots, mut i) = (vec![slot], 0);
        while i < slots.len() {
            let Some(&(w, _)) = self.plan.writer.get(&slots[i]) else { return false };
            i += 1;
            if self.caller.once.contains(&self.plan.instances[w].id) {
                return false;
            }
            if self.told.can(w) {
                continue;
            }
            if self.own_input(&self.plan.instances[w].id).is_some() || self.known.given_again(w) || self.plan.instances[w].decl.always_the_same() {
                continue;
            }
            let read = self.slots_read(w);
            if read.is_empty() || self.known.arrives(w) || self.holds_state(w) || self.far_run(w).is_some() {
                return false;
            }
            slots.extend(read.into_iter().filter(|s| !slots.contains(s)).collect::<Vec<_>>());
        }
        true
    }

    /// Whether what node instance `n` reads goes into the state of `instances` and nowhere else:
    /// into no other state, no output and no other part.
    fn fills_alone(&self, n: usize, instances: &[usize]) -> bool {
        let given = self.gives.iter().flat_map(|g| &g.1);
        let shown: HashSet<usize> = self.outputs.iter().chain(given).map(|o| o.1).collect();
        let (mut made, mut i) = (vec![n], 0);
        while i < made.len() {
            let m = made[i];
            i += 1;
            if self.holds_state(m) && instances.contains(&m) {
                continue;
            }
            let slots = &self.plan.instances[m].slots;
            if self.holds_state(m) || self.far_run(m).is_some() || slots.iter().any(|s| shown.contains(s)) {
                return false;
            }
            let reads = |r: &usize| self.plan.instances[*r].bound.iter().flatten().any(|&s| slots.contains(&self.plan.late_source(s)));
            made.extend((0..self.plan.instances.len()).filter(|r| reads(r) && !made.contains(r)).collect::<Vec<_>>());
        }
        true
    }

    /// Empties what late edges carry of the outputs of `instances`, which start over: what the next
    /// run reads of them is what the first would ([`CompiledPipeline::carry_late`],
    /// [`CompiledPipeline::carry_open`]).
    pub(super) fn empty_values(&mut self, instances: &[usize]) {
        let outputs: HashSet<usize> = instances.iter().flat_map(|&n| self.plan.instances[n].slots.iter().copied()).collect();
        for s in (0..self.slots.len()).filter(|&s| outputs.contains(&self.plan.late_source(s))) {
            self.slots[s] = Slot::default();
        }
        self.empty_now.extend(outputs.into_iter().filter(|&s| self.plan.ports[s].stored.is_none()));
    }

    /// Tells what runs the strategies of node instance `n`, if it was called yet, the node
    /// instance's knobs as they are.
    pub(super) fn tell_strategy(&mut self, n: usize) {
        if let Some(beside) = self.beside.get_mut(&n) {
            beside.set_knobs(&self.plan.instances[n].knobs);
        }
    }

    /// Makes the object of node instance `m` anew from its knobs, its state as at the first run.
    pub(super) fn object_anew(&mut self, m: usize) {
        let p = &self.plan.instances[m];
        self.dynamic[m] = (p.decl.new)(&p.knobs);
        self.mates.remove(&m);
        self.beside.remove(&m);
        self.timers.begins(m);
        self.told.begins(m);
    }

    /// Those of [`CompiledPipeline::state_inputs`], each to be given whole next, as those
    /// [`CompiledPipeline::restarted`] names: of a pipeline made anew, what was set before set
    /// again.
    pub(crate) fn begun(&mut self) -> Vec<String> {
        let named = self.state_inputs();
        self.caller.whole.extend(named.iter().map(|i| (i.clone(), GivenWhole::Replaces)));
        named
    }

    /// The state of node instance `n` is what its object, just made, holds: every copy is made of
    /// it again.
    fn state_from_object(&mut self, n: usize) {
        self.states[n].copies.clear();
        self.states[n].stale = false;
    }

    /// The input nodes filling the state of every node instance holding state: those a pipeline
    /// made anew is given what is held now of (of a world's changes: the whole world with every
    /// change since joined into it), as at the first run their first value; what
    /// [`CompiledPipeline::restarted`] names when every node instance is remade.
    pub(crate) fn state_inputs(&self) -> Vec<String> {
        let mut all = self.inputs_read(&(0..self.plan.instances.len()).collect::<Vec<_>>());
        let far = self.filling_there(0..self.plan.instances.len());
        for i in far.iter().chain(self.producers.iter().flat_map(|p| &p.state_inputs)) {
            if !all.contains(i) {
                all.push(i.clone());
            }
        }
        all
    }

    /// The input nodes that may fill state of the far machines' runs among `instances`: those of
    /// whatever enters them.
    pub(super) fn filling_there(&self, instances: impl Iterator<Item = usize>) -> Vec<String> {
        let far = instances.filter(|&n| self.far_run(n).is_some());
        self.inputs_behind(far.flat_map(|n| self.plan.instances[n].bound.iter().copied().flatten()).collect())
    }

    /// The input nodes filling the state of those of `instances` that hold state, as at the first
    /// run: those the functions writing the state read, directly or through node instances holding
    /// no state (whose outputs are made anew from their inputs each run). A node instance holding
    /// state on the way keeps its outputs: nothing behind it is given again.
    pub(super) fn inputs_read(&self, instances: &[usize]) -> Vec<String> {
        self.inputs_behind(instances.iter().filter(|&&m| self.holds_state(m)).flat_map(|&m| self.slots_read(m)).collect())
    }

    /// Whether node instance `m` holds state.
    fn holds_state(&self, m: usize) -> bool {
        use crate::model::{Read, Write};
        self.plan.instances[m].decl.functions.iter().any(|f| f.writes.contains(&Write::State) || f.reads.contains(&Read::State))
    }

    /// The slots node instance `m` reads: of a node instance holding state, those its state's
    /// writers read.
    fn slots_read(&self, m: usize) -> Vec<usize> {
        use crate::model::{Read, Write};
        let instance = &self.plan.instances[m];
        let fns = instance.decl.functions.iter().filter(|f| !self.holds_state(m) || f.writes.contains(&Write::State));
        let read = fns.flat_map(|f| f.reads.iter().filter_map(|r| match r {
            Read::Input { input, .. } => Some(*input),
            Read::State => None,
        }));
        read.filter_map(|k| instance.bound.get(k).copied().flatten()).collect()
    }

    /// The input nodes the values of `slots` are made of, directly or through node instances
    /// holding no state, those of other sections too ([`CompiledPipeline::inputs_read`]).
    pub(super) fn inputs_behind(&self, mut slots: Vec<usize>) -> Vec<String> {
        let inputs: Vec<String> = self.inputs().into_iter().map(|i| i.0).collect();
        let (mut seen, mut found, mut i): (_, Vec<String>, _) = (vec![], vec![], 0);
        while i < slots.len() {
            let writer = self.plan.writer.get(&slots[i]).map(|w| w.0);
            i += 1;
            let Some(w) = writer else { continue };
            let id = &self.plan.instances[w].id;
            if let Some(fills) = self.known.fills(w) {
                let more: Vec<String> = fills.iter().filter(|i| !found.contains(i)).cloned().collect();
                found.extend(more);
            } else if inputs.contains(id) {
                if !found.contains(id) {
                    found.push(id.clone());
                }
            } else if !self.holds_state(w) && !seen.contains(&w) {
                seen.push(w);
                slots.extend(self.slots_read(w));
            }
        }
        found
    }

    /// The knobs of each of `instances`, `knob` at `value`.
    fn with_knob(&self, instances: Vec<usize>, knob: &str, value: f64) -> KnobsOf {
        let read = |m: usize| crate::model::as_read(&self.plan.instances[m].decl.knobs, knob, value);
        let of = |m: usize| self.plan.instances[m].knobs.values.iter().map(|(name, v)| if *name == knob { read(m) } else { *v }).collect();
        instances.into_iter().map(|m| (m, of(m))).collect()
    }

    /// The node instances made again given the state of one of `instances`, at any depth: as it
    /// ended the run before, past a gate.
    fn followers(&self, instances: &[usize]) -> Vec<usize> {
        let mut all: Vec<usize> = instances.to_vec();
        let mut i = 0;
        while i < all.len() {
            let more: Vec<usize> = self.late_of(all[i]).chain(self.past_gates(all[i])).collect();
            all.extend(more.into_iter().filter(|m| !instances.contains(m)));
            i += 1;
        }
        all.split_off(instances.len())
    }

    /// Node instance `n`, and the node instances made again given its state as it stands now before
    /// anything calls them: as the run before ended, and past gates.
    fn given_next(&self, n: usize) -> Vec<usize> {
        let mut all: Vec<usize> = std::iter::once(n).chain(self.late_of(n)).collect();
        let mut i = 0;
        while i < all.len() {
            let more: Vec<usize> = self.past_gates(all[i]).collect();
            all.extend(more);
            i += 1;
        }
        all
    }

    /// The node instance made again as node instance `n` ended the run before, if one is.
    fn late_of(&self, n: usize) -> impl Iterator<Item = usize> {
        self.plan.shadow.iter().filter(move |&(&s, &o)| o == n && s != n).map(|(&s, _)| s)
    }

    /// The node instances made again for node instance `n` past the gates its state crosses.
    fn past_gates(&self, n: usize) -> impl Iterator<Item = usize> {
        self.over_gates.iter().flat_map(move |c| c.closure.iter().zip(&c.shadows).filter(move |(x, _)| **x == n).map(|(_, &s)| s))
    }

    /// The knobs the state node instance `m` holds was made with: its own, or, of a node instance
    /// made again, those its state was given with.
    pub(super) fn words_knobs(&self, m: usize) -> Vec<f64> {
        let own = || self.plan.instances[m].knobs.values.iter().map(|(_, v)| *v).collect();
        self.given_knobs.get(&m).cloned().unwrap_or_else(own)
    }

    /// Node instance `m`, made again, is given state made with `knobs`: remade with them if it was
    /// made with others, its code rebuilt.
    pub(super) fn give_knobs(&mut self, m: usize, knobs: Vec<f64>) {
        if knobs.is_empty() {
            return;
        }
        if self.plan.instances[m].knobs.values.iter().zip(&knobs).any(|((_, a), b)| a != b)
            && let Err(e) = self.make_anew(vec![(m, knobs.clone())])
        {
            panic!("with the knobs its state was made with: {e}");
        }
        self.given_knobs.insert(m, knobs);
    }

    /// Sets the knobs of each of `instances`; returns those it had.
    pub(super) fn put_knobs(&mut self, instances: KnobsOf) -> KnobsOf {
        let mut had = vec![];
        for (m, values) in instances {
            let knobs = self.plan.instances[m].knobs.values.iter_mut();
            had.push((m, knobs.zip(values).map(|((_, old), v)| std::mem::replace(old, v)).collect()));
        }
        had
    }

    /// The node instances whose code function `f` of node instance `n` is compiled from: its own,
    /// that of the writers its reads fuse, and that of the open functions any of them calls, the
    /// empty value's a slot may hold instead among them.
    pub(super) fn compiled_from(&self, n: usize, f: usize) -> Vec<usize> {
        let mut instances: Vec<usize> = self.compiled_together(n, f).into_iter().map(|(m, _)| m).collect();
        let mut k = 0;
        while let Some(&m) = instances.get(k) {
            let open = self.plan.instances[m].bound.iter().flatten().filter(|&&s| self.plan.ports[s].stored.is_none());
            for s in open {
                let given = self.plan.writer.get(s).map(|w| w.0).into_iter().chain(self.plan.empty.get(s).copied());
                instances.extend(given.filter(|m| !instances.contains(m)).collect::<Vec<_>>());
            }
            k += 1;
        }
        instances
    }

    /// Those of `keys` (node instance, function, engine) whose code holds knob values of any of
    /// `instances`.
    pub(super) fn holding(&self, keys: impl Iterator<Item = (usize, usize, usize)>, instances: &[usize]) -> Vec<(usize, usize, usize)> {
        // Per engine, those of `instances` whose values its code holds.
        let bakes = |e: &Engine, m: usize| e.opened().is_some_and(|b| b.bakes_knobs(&self.plan, m));
        let baked = |e: &Engine| instances.iter().copied().filter(|&m| bakes(e, m)).collect();
        let baked: Vec<Vec<usize>> = self.engines.iter().map(baked).collect();
        let holds = |&(m, f, e): &(usize, usize, usize)| {
            !baked[e].is_empty() && self.compiled_from(m, f).iter().any(|n| baked[e].contains(n))
        };
        keys.filter(holds).collect()
    }

    /// The code holding knob values of `instances` (node instance, its knobs) built with them,
    /// where the rest is as it stands; refused, nothing changed, if any does not build. `run`: it
    /// is to run, else none is given.
    fn builds_with(&mut self, instances: &[(usize, Vec<f64>)], run: bool) -> Result<(Made, KnobsOf), Invalid> {
        let had = self.put_knobs(instances.to_vec());
        let of: Vec<usize> = instances.iter().map(|n| n.0).collect();
        let mut rebuild = self.holding(self.built.keys().copied(), &of);
        rebuild.sort();
        let mut made = vec![];
        for key in rebuild {
            match self.build_or_take(key, run) {
                Ok(b) => made.extend(b.map(|b| (key, b))),
                Err(err) => {
                    self.put_knobs(had);
                    return Err(err);
                }
            }
        }
        Ok((made, had))
    }

    /// Whether the code holding knob values of `instances` builds with them; changes nothing.
    fn try_builds(&mut self, instances: KnobsOf) -> Result<(), Invalid> {
        let (_, had) = self.builds_with(&instances, false)?;
        self.put_knobs(had);
        Ok(())
    }

    /// Makes `instances` anew from the knobs given with each; code holding knob values is built
    /// with them first: if any fails, nothing is changed.
    fn make_anew(&mut self, instances: KnobsOf) -> Result<(), Invalid> {
        self.rebuild(&instances)?;
        instances.into_iter().for_each(|(m, _)| self.object_anew(m));
        Ok(())
    }

    /// The code holding knob values of `instances` built with those given and run from now on.
    pub(super) fn rebuild(&mut self, instances: &[(usize, Vec<f64>)]) -> Result<(), Invalid> {
        let (remade, _) = self.builds_with(instances, true)?;
        self.built.extend(remade);
        Ok(())
    }
}
