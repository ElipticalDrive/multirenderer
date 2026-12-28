//! Knobs and inputs set on a running program.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use crate::{asynchronous::{Begun, Feed, Crossing, Mark, Nodes, Words}, input::{GivenWhole, InputElement, InputSet}, label::Labelled, renderer::Knob};
use super::{
    Program, Slot, Source, each_once,
    builds::{BuildWhen, Made},
    engines::Engine,
    failure::{Failure, Invalid, panic_text},
    gone_on::Began,
    swap_checks::Checking,
};

/// Nodes and the values of their knobs.
pub(super) type KnobsOf = Vec<(usize, Vec<f64>)>;

/// A value set at an input node, as it is given and kept ([`Program::set_input`]).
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

/// Among the nodes changes are none for, before the id of a state: every state of a section not
/// holding that one. So are changes a constant gives again, for state of one section that began again:
/// all others that take them, however many sections on through nodes holding no state, took them.
const WITHIN: &str = "all but the section of ";

impl Program {
    /// The value `word` gives knob `knob` of node `node`: a number, or the name of one of the
    /// modes the knob declares.
    pub fn knob_value(&self, node: &str, knob: &str, word: &str) -> Result<f64, String> {
        self.settable(node)?;
        // One on a far machine is of a component the library here has too.
        if let Source::BuiltStructure(s) = &self.source
            && crate::far::run_with(s, node).is_some()
            && let Some(c) = s.nodes.iter().find(|n| n.id == node).and_then(|n| self.lib.component(&n.component))
        {
            return crate::model::knob_value(&c.knobs, knob, word);
        }
        if let Some(c) = self.left_out_node(node) {
            return crate::model::knob_value(&c.knobs, knob, word);
        }
        let n = self.plan.nodes.iter().find(|p| p.id == node).ok_or(format!("no node `{node}`"))?;
        crate::model::knob_value(&n.decl.knobs, knob, word)
    }

    /// Sets knob `knob` of node `node` to `value`, live: the node is made anew from its knobs
    /// (its state starts over, as at the first run), its words are uploaded again where
    /// used, and code holding knob values (by `Backend::bakes_knobs`) is rebuilt on its
    /// engine. The nodes made again for its open functions (late, past a gate, arrived in
    /// another program) take the value with the first state made with it, and have no knobs of
    /// their own to set: refused, naming the node they are made again for. If that code does
    /// not build with the new value, the change is refused and the program runs on as before. Such code is
    /// built beside the runs, which go on with the value before until it is: the change is made then,
    /// or refused ([`super::ahead`], [`Program::knobs_waiting`], [`Program::unbuilt`]). A crash while changing it fails the program
    /// ([`Program::failure`]), as a crash in a run does; a failed program refuses changes. The
    /// value is taken to the knob's steps first, as when compiled ([`crate::model::as_read`]).
    ///
    /// A knob of a view input switching a feature of the switchable set ([`super::switch`])
    /// remakes nothing: the program compiled for the combination it leads to takes over, at once
    /// where it is ready, else from the first run after it is ([`Program::switching`]). Any
    /// other knob of an input node is one of its fields, set as [`Program::set_input_field`]
    /// sets it; a part it requests, or a knob it takes, is refused as a knob of no node is.
    ///
    /// A view's knob of the system ([`crate::of_system`]) remakes and
    /// compiles nothing either: every part does as asked from its next run on. So does one the
    /// system gives a node ([`crate::model::NODE_KNOBS`]): its state goes on.
    ///
    /// One of a node on a far machine is set there, by the same rules ([`crate::far`]). One of a node
    /// a feature turned off leaves out ([`crate::features`]) is kept, for a program that has it.
    ///
    /// A node's strategy picked, or a parameter of one set ([`crate::strategy`]), starts nothing over:
    /// what the node wants from now on is said, the node going on as it is.
    pub fn set_knob(&mut self, node: &str, knob: &str, value: f64) -> Result<(), String> {
        self.with_none_lost(|p| p.set_knob_at(node, knob, value, true))
    }

    /// [`Program::set_knob`], the far machines known to be lost run without; `waits`: where code is
    /// to be built for it first, it waits for that ([`super::ahead`]).
    pub(super) fn set_knob_at(&mut self, node: &str, knob: &str, value: f64, waits: bool) -> Result<(), String> {
        if let Some(asked) = self.requests.set(node, knob, value) {
            asked?;
            self.keep_knob(node, knob, value);
            return Ok(());
        }
        if let Source::BuiltStructure(s) = &self.source
            && knob == crate::strategy::STRATEGY
            && let Some(c) = crate::split::component_of(s, &self.lib, node).filter(|c| crate::strategy::is_of(c, knob))
        {
            let structure = s.clone();
            return self.pick_strategy(&structure, &c, node, value);
        }
        let switched = match self.switch_knob(node, knob, value) {
            Some(switched) => switched.map(|()| true)?,
            None if self.giver(node).is_ok_and(|g| !crate::input::passed_over(&g.port, knob)) => {
                self.keep_input_field(node, knob, value).map(|()| true)?
            }
            None => match self.unswitched(node, knob) {
                Some(why) => return Err(why),
                None if waits && self.waits_for_code(node, knob, value) => return Ok(()),
                None => self.change_knob(node, knob, value).map(|()| false)?,
            },
        };
        self.unchanged.run_anew();
        self.news.given = true;
        self.keep_knob(node, knob, value);
        if !switched {
            self.knobs_changed();
        }
        Ok(())
    }

    /// Node `node` of `structure`, this program's, of `c`, goes on with the strategy `value` picks
    /// ([`crate::strategy`]), wherever it runs. Where that says or reads other edges than the one
    /// before (one that asks, in the place of an idle one), the structure wired so takes over
    /// ([`Program::take_structure`]), the node in it the same.
    fn pick_strategy(&mut self, structure: &crate::BuiltStructure, c: &crate::Component, node: &str, value: f64) -> Result<(), String> {
        let knob = crate::strategy::STRATEGY;
        let modes = c.knobs.iter().find(|k| k.name == knob).map_or(&[][..], |k| k.modes);
        if !modes.iter().any(|m| m.value == value) {
            return Err(format!("knob `{knob}` of `{node}` refused: none of its {} strategies is numbered {value}", modes.len()));
        }
        let of = |all: &[(String, f64)]| all.iter().rev().find(|k| k.0 == knob).map(|k| k.1);
        let set = self.caller.knobs.iter().find(|(n, k, _)| n == node && k == knob).map(|k| k.2);
        let was = set.or_else(|| of(&structure.nodes.iter().find(|n| n.id == node)?.knobs)).unwrap_or(0.0);
        self.change_knob(node, knob, value)?;
        let before = self.caller.knobs.clone();
        self.keep_knob(node, knob, value);
        // A far machine's part of a program is wired by both ends, whichever is picked.
        if structure.given.is_some() || crate::strategy::wired_alike(c, was, value) {
            return Ok(());
        }
        self.take_structure(structure);
        // Where the program is deterministic it took over, or did not.
        let took = self.caller.took.take().unwrap_or(Ok(()));
        if took.is_err() {
            self.caller.knobs = before;
            self.change_knob(node, knob, was)?;
        }
        took
    }

    /// The declaration of node `node` of the structure where a feature turned off leaves it out of
    /// this program ([`crate::features`]).
    fn left_out_node(&self, node: &str) -> Option<crate::Component> {
        let Source::BuiltStructure(s) = &self.source else { return None };
        let there = self.plan.nodes.iter().any(|n| n.id == node) || self.producers.iter().any(|p| p.has(node));
        let spec = s.nodes.iter().find(|n| n.id == node).filter(|_| !there && !self.runs_far(node))?;
        self.lib.component(&spec.component)
    }

    /// Whether node `node` runs on a far machine for this program or one of its producers.
    pub(super) fn runs_far(&self, node: &str) -> bool {
        self.far_runs().any(|r| r.has(node)) || self.producers.iter().flat_map(|p| p.far_runs()).any(|r| r.has(node))
    }

    /// Knob `knob` of `node` joins those set ([`Program::knobs_set`]) at `value`.
    fn keep_knob(&mut self, node: &str, knob: &str, value: f64) {
        self.caller.knobs.retain(|(n, k, _)| (n.as_str(), k.as_str()) != (node, knob));
        self.caller.knobs.push((node.into(), knob.into(), value));
    }

    /// Names the outputs the runs from now on give and read back ([`Program::next_values`]): `None`
    /// all, as a program starts. An output not named is not read back to the host, and once
    /// asked for fewer long enough, not computed ([`Program::asking`]); named again later, a run
    /// gives its value once a program computing it runs (the next, of a deterministic program).
    /// A name of no output is refused, the outputs given as before.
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

    /// Whether `name` names one of its outputs, or of the structure to take over from it
    /// ([`Program::take_structure`]).
    pub(crate) fn names_output(&self, name: &str) -> bool {
        self.outputs.iter().any(|o| o.0 == name) || self.awaits_output(name)
    }

    /// Sets the slots a batch writing one does not read back at its end: those of outputs not
    /// given as words, and of what other sections read where it lives ([`Program::hands_there`]), unless
    /// an output given as words has the same slot.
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

    /// Whether the runs give output `name` ([`Program::want_outputs`]).
    pub(super) fn wants(&self, name: &str) -> bool {
        self.caller.wanted.as_ref().is_none_or(|w| w.contains(name))
    }

    /// What input node `name` holds: its type and the parts of it its readers read. A value
    /// set at it is of exactly that.
    pub fn input_element(&self, name: &str) -> Result<&InputElement, String> {
        let of_producer = || self.producers.iter().flat_map(|p| &p.inputs).find(|(n, _)| n == name).map(|(_, e)| e);
        self.own_input(name).or_else(of_producer).ok_or(format!("no input node `{name}`"))
    }

    /// What input node `name` holds in this program's own part, if it is there.
    pub(super) fn own_input(&self, name: &str) -> Option<&InputElement> {
        let n = self.plan.nodes.iter().position(|p| p.id == name)?;
        self.dynamic[n].as_any().downcast_ref::<crate::input::Giver>().map(|g| &g.element)
    }

    /// Sets input node `name`'s value (in its type's stored form), made of `element`, from the
    /// next run on, until set again; one of a type of changes for the next run alone, which
    /// receives it ([`Program::changes_received`]), joined with those set before it since the
    /// last run, oldest first ([`crate::Port::changes`]), but the first after the input was
    /// named as one to give whole ([`Program::restarted`]), which replaces them. A value the input
    /// holds already, or changes holding none, is nothing new to who reads it, over whatever edge,
    /// but to a reader owed it. Unlike a knob it remakes no node and builds nothing. A value holding parts besides those its readers read is taken without them
    /// ([`crate::input::narrowed`]). Refused, with nothing changed, when there is no such input
    /// (one nothing reads is dropped), when it holds another element than `element` (but for
    /// such parts besides, [`Program::input_element`]),
    /// when the words are not whole elements, or when the program has failed. An input node
    /// only another combination of the switchable set has keeps the value for when a switch
    /// brings it ([`super::switch`]).
    ///
    /// What is said of a value of an input node by whatever gives it ([`crate::asking::told`]) is set
    /// before that value, and given with it: every part reading both takes them in one run.
    ///
    /// What is wrong in it, by its type's checks, is said for each of its readers as it is set
    /// ([`Program::warned`]): where one cannot go on, the program has failed.
    ///
    /// The first value set for a run is set at the program that is to run it: one waiting to take
    /// over does so before, or after that run ([`Program::restarted`]).
    ///
    /// Values enter in the order they are given in, whoever gives them: what the input node's source
    /// ([`Program::source`]) gave before is set before this one.
    pub fn set_input(&mut self, name: &str, element: &InputElement, words: Vec<u32>) -> Result<(), String> {
        self.before_fed();
        self.take_answered(name);
        self.keep_input(name, element, words)
    }

    /// [`Program::set_input`] at this program, whatever waits.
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

    /// [`Program::set_input`], without keeping what was set; `label`: that of what entered so far.
    pub(crate) fn give_input(&mut self, name: &str, element: &InputElement, words: Arc<[u32]>, label: Labelled) -> Result<(), String> {
        self.give_inputs(vec![(name, element, words, label)])
    }

    /// [`Program::give_input`] of several, taken together by whatever part holds more of them than
    /// one; where one is refused, none is given.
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
                sets.push(crate::asynchronous::Sets { node: name.to_string(), words: p.takes(name, element, words)?, whole, label: label.clone() });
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
                let nodes = &self.plan.nodes;
                self.arrived_but.retain(|(n, _)| nodes[*n].id != *name);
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
    /// is given what is held then by the program around ([`Program::restarted`]). A far machine's
    /// program keeps them until its next, as this one may be left yet ([`Program::leave_given`]).
    pub(super) fn changes_received(&mut self) {
        let (compared, left) = (self.unchanged.counts(), self.runs_for_a_caller());
        for n in 0..self.plan.nodes.len() {
            let Some(giver) = self.dynamic[n].as_any_mut().downcast_mut::<crate::input::Giver>() else { continue };
            if giver.port.changes.is_none() || giver.value.as_ref().is_none_or(crate::input::SetWords::is_empty) {
                continue;
            }
            let took = giver.value.as_ref().filter(|_| left).map(crate::input::SetWords::one);
            let changed = giver.set(Arc::from([]), compared, true).expect("no words are whole elements");
            let name = self.plan.nodes[n].id.clone();
            if let (Some(began), Some(words)) = (&mut self.began, took) {
                began.entered.push((name.clone(), words));
            }
            self.input_changed(&name, changed);
        }
    }

    /// Sets field `field` of input node `name`'s value (in its first element) to `value`, the
    /// rest as it was ([`crate::Field`]); refused as [`Program::set_input`] is, or when the
    /// type has no such field. What is a knob of the input node and no field of its value (a feature
    /// it requests, a view's knob of the system) is set as one, or refused as one
    /// ([`Program::set_knob`]).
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

    /// Why knob `knob` of input node `input` is not set while the program runs, where it requests a
    /// feature outside the switchable set.
    fn unswitched(&self, input: &str, knob: &str) -> Option<String> {
        let ty = &self.input_element(input).ok()?.ty;
        crate::features::stated_by(&self.lib, ty).contains(&knob).then(|| {
            let set = super::SWITCHABLE;
            format!("`{knob}` of `{input}` requests a feature the program is compiled for: only one stated switchable (`{set}{knob}=1`) is switched while it runs")
        })
    }

    /// [`Program::set_input_field`] at this program, whatever waits.
    fn keep_input_field(&mut self, name: &str, field: &str, value: f64) -> Result<(), String> {
        let (entered, label) = self.entering_field(name, field, value);
        if !self.switched_away(name) {
            self.give_input_field(name, field, value, label)?;
        }
        self.entered(name, entered);
        crate::input::set_field(&mut self.caller.inputs, name, field, value);
        self.due(name, super::entered::Due::All);
        Ok(())
    }

    /// Sets an input node as `set` says: its whole value, then its fields, as given before.
    pub(crate) fn set_input_again(&mut self, set: &InputSet) -> Result<(), String> {
        if let Some((element, words)) = &set.words {
            self.keep_input(&set.name, element, words.one().to_vec())?;
        }
        set.fields.iter().try_for_each(|(f, v)| self.keep_input_field(&set.name, f, *v))
    }

    /// What the caller set at its input nodes since compilation, each once, in the order of
    /// their latest change: what a program compiled anew needs to be given as this one is.
    pub(crate) fn inputs_set(&self) -> &[InputSet] {
        &self.caller.inputs
    }

    /// [`Program::set_input_field`], without keeping what was set; `label`: that of what entered
    /// so far.
    pub(crate) fn give_input_field(&mut self, name: &str, field: &str, value: f64, label: Labelled) -> Result<(), String> {
        if let Some(f) = &self.failed {
            return Err(f.to_string());
        }
        // In every part holding it ([`Program::give_input`]).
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

    /// The node object of input node `name`.
    pub(super) fn giver(&mut self, name: &str) -> Result<&mut crate::input::Giver, String> {
        let n = self.plan.nodes.iter().position(|p| p.id == name);
        n.and_then(|n| self.dynamic[n].as_any_mut().downcast_mut::<crate::input::Giver>())
            .ok_or(format!("no input node `{name}`"))
    }

    /// The input nodes read (at any depth) by a node [`Program::set_knob`] remade, or whose state
    /// started over (a switch, a structure taken over, [`Program::start_over`]), since this was last asked, each once: their readers' state started
    /// over, as at the first run, so the program around gives each what is held now: of a world's
    /// changes, the whole world with every change since joined into it, which replaces what waits
    /// there; what waited on the edges from there to that state alone is dropped. Asking takes them.
    ///
    /// They are what the next run is to be given anew: a program ready to take over from this one (a
    /// switch waited for it, a structure handed, other outputs asked for) does so as this is asked,
    /// or the first value set, and none does from there to that run. So what is made for the
    /// program as it is then ([`Program::inputs`]) is run by it, wherever it is made and however
    /// late it comes ([`crate::renderer::Shot::restarted`]).
    ///
    /// None is named that has a source ([`Program::source`]): the source is told, and gives what
    /// holds now, taken after what waits there.
    pub fn restarted(&mut self) -> Vec<String> {
        self.gather_restarted();
        self.sources_anew();
        let named = std::mem::take(&mut self.caller.restarted);
        self.caller.whole.extend(named.iter().map(|i| (i.clone(), GivenWhole::Replaces)));
        named
    }

    /// Names every input node whose readers' state started over since [`Program::restarted`] was
    /// last asked, wherever that was.
    pub(super) fn gather_restarted(&mut self) {
        self.before_fed();
        // Those filling state a far machine started over, by the values entering it.
        for n in 0..self.plan.nodes.len() {
            let Some(run) = self.far_run(n) else { continue };
            let slots = run.restarted().into_iter().filter_map(|k| self.plan.nodes[n].bound[k]).collect();
            self.inputs_behind(slots).into_iter().for_each(|i| self.restart(i));
        }
        // Those filling state a producer started over as a value arrived there.
        for i in self.producers.iter().flat_map(|p| p.take_restarted()).collect::<Vec<_>>() {
            self.restart(i);
        }
    }

    /// Input node `input` is one of [`Program::restarted`], named once.
    pub(super) fn restart(&mut self, input: String) {
        self.labels.lacks(&input);
        if !self.caller.restarted.contains(&input) {
            self.caller.restarted.push(input);
        }
    }

    /// The knobs [`Program::set_knob`] set since compilation, each once with its latest value,
    /// in the order of their latest change: what a program compiled anew needs to be set as
    /// this one is.
    pub fn knobs_set(&self) -> &[Knob] {
        &self.caller.knobs
    }

    /// [`Program::set_knob`], without keeping what was set.
    fn change_knob(&mut self, node: &str, knob: &str, value: f64) -> Result<(), String> {
        if let Some(f) = &self.failed {
            return Err(f.to_string());
        }
        self.settable(node)?;
        if let Some(c) = self.left_out_node(node) {
            // The system's own of one on a far machine: held where the node runs.
            let systems = |name: &str| crate::model::NODE_KNOBS.iter().any(|k| k.name == name);
            if systems(knob) && self.lib.node_knobs(&c).iter().any(|k| k.name == knob) {
                return crate::of_system::time_limit(node, value).map(|_| ());
            }
            let has = c.knobs.iter().any(|k| k.name == knob);
            return if has { Ok(()) } else { Err(format!("`{node}` has no knob `{knob}`")) };
        }
        // The programs calling open functions over the node as they arrive are told first
        // whether their code builds with the value: they take it with the state made with it.
        for p in self.producers.iter().filter(|p| !p.has(node) || p.far_runs().any(|r| r.has(node))) {
            p.try_knob(node, knob, value)?;
        }
        // The part running a far machine's node is the one its run is of.
        let run = match &self.source {
            Source::BuiltStructure(s) => crate::far::run_with(s, node),
            Source::Part => None,
        };
        // A node is one, with one set of knobs, in every part holding functions of it: the
        // part it is of first, then each holding functions that run apart from its others.
        let apart: Vec<usize> = (0..self.producers.len()).filter(|&p| self.producers[p].holds_functions(node)).collect();
        if let Some(p) = self.producers.iter().position(|p| p.has(run.as_deref().unwrap_or(node))) {
            self.try_knob(node, knob, value)?;
            for p in std::iter::once(p).chain(apart) {
                let restarted = self.producers[p].set_knob(node, knob, value)?;
                restarted.into_iter().for_each(|i| self.restart(i));
            }
            if self.holds_functions(node) {
                self.knob_contained(node, knob, |p| p.set_knob_unguarded(node, knob, value))?;
            }
            return Ok(());
        }
        if let Some(run) = (0..self.plan.nodes.len()).filter_map(|n| self.far_run(n)).find(|r| r.has(node)) {
            return run.set_knob(node, knob, value);
        }
        self.knob_contained(node, knob, |p| p.set_knob_unguarded(node, knob, value))?;
        for p in apart {
            let restarted = self.producers[p].set_knob(node, knob, value)?;
            restarted.into_iter().for_each(|i| self.restart(i));
        }
        Ok(())
    }

    /// Whether this program holds functions of node `node` itself: it is a node of its own here,
    /// not what arrives of another part's.
    fn holds_functions(&self, node: &str) -> bool {
        let n = self.plan.nodes.iter().position(|p| p.id == node);
        n.is_some_and(|n| !self.plan.nodes[n].component.is_empty() && !self.known().arrives(n))
    }

    /// Refuses knob `knob` of node `node` of another program at `value` where code of this one
    /// calling open functions over it as they arrived would not build with it; changes nothing.
    pub(crate) fn try_knob(&mut self, node: &str, knob: &str, value: f64) -> Result<(), String> {
        if let Some(f) = &self.failed {
            return Err(f.to_string());
        }
        let arrived: Vec<usize> = self.arrived_of(node);
        self.knob_contained(node, knob, |p| {
            let at = p.followers(&arrived).into_iter().chain(arrived).collect();
            p.try_builds(p.with_knob(at, knob, value)).map_err(|e| format!("knob `{knob}` of `{node}` refused: {e}"))
        })
    }

    /// Refuses a node made again, naming the node it is made again for.
    pub(super) fn settable(&self, node: &str) -> Result<(), String> {
        let n = self.plan.nodes.iter().position(|p| p.id == node);
        match n.and_then(|n| self.made_again_for(n)) {
            Some(of) => Err(format!("`{node}` is made again over the state of `{of}`, and takes the knobs of `{of}`: set them there")),
            None => Ok(()),
        }
    }

    /// The node as made of the structure that node `n` is made again for, at any depth, if it is.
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
        arrived.map(String::as_str).or_else(|| (at != n).then(|| self.plan.nodes[at].id.as_str()))
    }

    /// The nodes made again for node `node` of another program as it arrived.
    fn arrived_of(&self, node: &str) -> Vec<usize> {
        let all = self.arriving.iter().flat_map(|a| a.shadows.iter().zip(&a.origins));
        all.filter(|(_, o)| *o == node).map(|(&s, _)| s).collect()
    }

    /// `change` of knob `knob` of node `node`, a crash in it failing the program.
    fn knob_contained(&mut self, node: &str, knob: &str, change: impl FnOnce(&mut Program) -> Result<(), String>) -> Result<(), String> {
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| change(self)));
        out.unwrap_or_else(|panic| {
            let failure = Failure::new(node, format!("panicked while knob `{knob}` changed: {}", panic_text(&*panic)));
            let text = failure.to_string();
            self.failed = Some(failure);
            Err(text)
        })
    }

    /// [`Program::set_knob`] on a node this program runs, a crash not contained.
    fn set_knob_unguarded(&mut self, node: &str, knob: &str, value: f64) -> Result<(), String> {
        let n = self
            .plan
            .nodes
            .iter()
            .position(|p| p.id == node)
            .ok_or(format!("no node `{node}`"))?;
        let k = self.plan.nodes[n]
            .knobs
            .values
            .iter()
            .position(|(name, _)| *name == knob)
            .ok_or(format!("`{node}` has no knob `{knob}`"))?;
        let value = crate::model::as_read(&self.plan.nodes[n].decl.knobs, knob, value);
        if self.plan.nodes[n].knobs.values[k].1 == value {
            return Ok(());
        }
        if crate::strategy::is_of(&self.plan.nodes[n].decl, knob) {
            self.plan.nodes[n].knobs.values[k].1 = value;
            self.tell_strategy(n);
            return Ok(());
        }
        let refused = |e| format!("knob `{knob}` of `{node}` refused: {e}");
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

    /// The nodes taking a knob of node `n`: those made again for it given its state, made with the
    /// value, before anything calls them, and it, now; the others, once they are given state made
    /// with it.
    fn taking(&self, n: usize) -> (Vec<usize>, Vec<usize>) {
        let now = self.given_next(n);
        let arrived = self.arrived_of(&self.plan.nodes[n].id);
        let mut later = self.followers(&[n]);
        later.extend(self.followers(&arrived).into_iter().chain(arrived));
        later.retain(|m| !now.contains(m));
        (now, later)
    }

    /// The nodes whose knobs are set as one where knob `knob` of node `node` is set to `value`
    /// ([`Program::set_knob_unguarded`], [`Program::try_knob`]), and those they have then.
    pub(super) fn set_together(&self, node: &str, knob: &str, value: f64) -> Vec<KnobsOf> {
        let sets = match self.plan.nodes.iter().position(|p| p.id == node && p.knobs.values.iter().any(|k| k.0 == knob)) {
            Some(n) if crate::strategy::is_of(&self.plan.nodes[n].decl, knob) => return vec![],
            Some(n) => {
                let (now, later) = self.taking(n);
                let all = (!later.is_empty()).then(|| now.iter().copied().chain(later).collect());
                all.into_iter().chain([now]).collect()
            }
            None => {
                let arrived = self.arrived_of(node);
                vec![self.followers(&arrived).into_iter().chain(arrived).collect()]
            }
        };
        sets.into_iter().filter(|s: &Vec<usize>| !s.is_empty()).map(|s| self.with_knob(s, knob, value)).collect()
    }

    /// Starts node `node` over, live: its state as at the first run (the input nodes filling it
    /// named by [`Program::restarted`]) and what late edges carry of its outputs empty, each a
    /// grid's of the size it has where it is read, as a switch starts over what it makes otherwise
    /// ([`super::switch`]); nothing is compiled. A history the node reads of its own output starts
    /// again, and no other does: what other nodes made of it before stays. A node on a far
    /// machine starts over there ([`crate::far`]); one a feature turned off leaves out has no state,
    /// and starts so when it is there again. Refused where there is
    /// no such node, where it is the system's own (an input node, a gate) or made again for
    /// another, and by a failed program.
    pub fn start_over(&mut self, node: &str) -> Result<(), String> {
        self.with_none_lost(|p| p.start_over_once(node))
    }

    /// [`Program::start_over`], the far machines known to be lost run without.
    fn start_over_once(&mut self, node: &str) -> Result<(), String> {
        if let Some(f) = &self.failed {
            return Err(f.to_string());
        }
        self.settable(node)?;
        if self.left_out_node(node).is_some() {
            return Ok(());
        }
        self.news.given = true;
        // The part running a far machine's node is the one its run is of.
        let run = match &self.source {
            Source::BuiltStructure(s) => crate::far::run_with(s, node),
            Source::Part => None,
        };
        let held = |p: &crate::asynchronous::Producer| p.has(run.as_deref().unwrap_or(node));
        // What it gives another part arrives there at a node of its name.
        let here = self.plan.nodes.iter().position(|p| p.id == node);
        // Every part holding functions of it starts over what it holds: the part the node is
        // of, and each holding functions that run apart from its others.
        let apart: Vec<usize> = (0..self.producers.len()).filter(|&p| self.producers[p].holds_functions(node)).collect();
        let begin = |p: &mut Program, n: usize| {
            p.contained(|p| {
                let all = p.given_next(n);
                all.iter().for_each(|&m| p.object_anew(m));
                p.begin_again(&all);
                p.hear_again(false);
            })
            .map_err(|f| f.to_string())
        };
        if let Some(p) = self.producers.iter().position(held).filter(|_| here.is_none_or(|n| self.known().arrives(n) || self.holds_functions(node))) {
            for p in std::iter::once(p).chain(apart) {
                let restarted = self.producers[p].start_over(node)?;
                restarted.into_iter().for_each(|i| self.restart(i));
            }
            return match here.filter(|_| self.holds_functions(node)) {
                Some(n) => begin(self, n),
                None => Ok(()),
            };
        }
        // One on a far machine starts over there.
        if let Some(run) = (0..self.plan.nodes.len()).filter_map(|n| self.far_run(n)).find(|r| r.has(node)) {
            self.hear_again(false);
            return run.start_over(node);
        }
        let n = here.ok_or(format!("no node `{node}`"))?;
        if self.plan.nodes[n].component.is_empty() {
            return Err(format!("`{node}` is the system's own: it holds no state to start over"));
        }
        begin(self, n)?;
        for p in apart {
            let restarted = self.producers[p].start_over(node)?;
            restarted.into_iter().for_each(|i| self.restart(i));
        }
        Ok(())
    }

    /// The state of `nodes` is what their objects, just made, hold, the input nodes filling it
    /// named, and what late edges carry of their outputs empty.
    pub(super) fn begin_again(&mut self, nodes: &[usize]) {
        nodes.iter().for_each(|&m| self.state_from_object(m));
        self.stand_no_more(nodes);
        self.empty_values(nodes);
        self.filled_again(nodes);
        self.unchanged.run_anew();
    }

    /// The state of `nodes` started over: the input nodes filling it are named, to be given whole
    /// ([`Program::restarted`]), and the changes of theirs that still wait for it, on late and
    /// asynchronous edges however many edges back or at the input nodes themselves, are none for it,
    /// being among what is given; so is a value just arrived, for state that starts over by it.
    /// Another state, an output or another part takes them all the same; those made of more than
    /// those inputs, which nothing gives again, it takes too.
    pub(super) fn filled_again(&mut self, nodes: &[usize]) {
        self.inputs_read(nodes).into_iter().for_each(|i| self.restart(i));
        nodes.iter().for_each(|&n| self.labels.begins(&self.plan.nodes[n].id));
        let filled: Vec<usize> = nodes.iter().copied().filter(|&n| self.holds_state(n)).collect();
        let slots = filled.iter().flat_map(|&n| self.slots_read(n)).collect();
        let ids = filled.iter().map(|&n| self.plan.nodes[n].id.clone()).collect::<BTreeSet<_>>();
        self.leave_out(slots, &ids.into(), None);
    }

    /// The input nodes `names` are given their next values whole, each as it says.
    pub(crate) fn given_whole_next(&mut self, names: BTreeMap<String, GivenWhole>) {
        self.caller.whole.extend(names);
    }

    /// What the late edges on the way to node `began.node` hold, and the input nodes there not
    /// given whole since, is none for the nodes whose state, in another part reading it, began again.
    pub(crate) fn leave_out_before(&mut self, began: &Begun) {
        let node = self.plan.nodes.iter().find(|n| n.id == began.node);
        self.leave_out(node.map_or(vec![], |n| n.slots.clone()), &began.nodes, Some(&began.given));
    }

    /// The changes that wait, on edges `slots` are made of through nodes holding no state, are none
    /// for `nodes`: those late edges and input nodes hold, those nodes on the way are still to take,
    /// and those of the producers read. `before`: said of a part before the one those nodes are in,
    /// which told the producers, the input nodes there given whole since.
    fn leave_out(&mut self, mut slots: Vec<usize>, nodes: &Nodes, before: Option<&BTreeSet<String>>) {
        if nodes.is_empty() {
            return;
        }
        // The places those of the producers read wait at, and the first of what no input node makes.
        let (mut way, mut constants): (Vec<Feed>, Vec<Feed>) = (vec![], vec![]);
        let mut i = 0;
        while i < slots.len() {
            let slot = slots[i];
            i += 1;
            let Some(&(w, _)) = self.plan.writer.get(&slot) else { continue };
            let none = self.plan.ports[slot].changes.is_some() && self.given_again(slot);
            if let Some(&source) = self.plan.late.get(&slot).filter(|_| none) {
                nodes.iter().for_each(|n| _ = self.left_out.entry(n.clone()).or_default().insert(source));
            }
            if self.known.arrives(w) {
                let more = |all: &mut Vec<Feed>, of: &[Feed]| of.iter().for_each(|f| if !all.contains(f) { all.push(f.clone()) });
                if none && before.is_none() {
                    more(&mut way, self.known.way(w));
                    // Taken for the run beginning, it waits there no more.
                    self.arrived_but.push((w, nodes.clone()));
                }
                if self.plan.ports[slot].changes.is_some() && before.is_none() {
                    more(&mut constants, self.known.constants(w));
                }
            } else if self.own_input(&self.plan.nodes[w].id).is_some() {
                if none && before.is_none_or(|given| !given.contains(&self.plan.nodes[w].id)) {
                    self.arrived_but.push((w, nodes.clone()));
                }
            } else if !self.holds_state(w) {
                if !self.turns.none() {
                    let mut turns = std::mem::take(&mut self.turns);
                    turns.leave_out(&self.plan.nodes[w].id, nodes, |s| self.given_again(s));
                    self.turns = turns;
                }
                slots.extend(self.slots_read(w).into_iter().filter(|s| !slots.contains(s)).collect::<Vec<_>>());
            }
        }
        if way.is_empty() && constants.is_empty() {
            return;
        }
        // Whoever makes changes of nothing new gives them again, however many sections back. The other
        // states here hold what they took, and those of every other section.
        let states = self.states();
        let within = states.first().map(|first| format!("{WITHIN}{first}"));
        let others = states.difference(nodes).cloned().chain(within).collect::<BTreeSet<_>>().into();
        Feed::begin_again_along(&way, &constants, nodes, &others);
    }

    /// The nodes holding state, by id.
    fn states(&self) -> BTreeSet<String> {
        (0..self.plan.nodes.len()).filter(|&n| self.holds_state(n)).map(|n| self.plan.nodes[n].id.clone()).collect()
    }

    /// `but`, which changes arriving are none for, with every state here where they are given again
    /// for another section's alone ([`WITHIN`]).
    pub(super) fn none_here(&self, but: &Nodes) -> Nodes {
        let here = |id: &str| self.plan.nodes.iter().any(|n| n.id == id);
        match but.iter().filter_map(|b| b.strip_prefix(WITHIN)).all(here) {
            true => but.clone(),
            false => but.union(&self.states()).cloned().collect::<BTreeSet<_>>().into(),
        }
    }

    /// The nodes the changes node `of` gave in the last run are none for ([`Program::left_out`]).
    pub(crate) fn none_for(&self, of: &str) -> Nodes {
        let all = self.left_out.iter().filter(|(_, s)| !s.is_empty());
        let slots = || self.plan.nodes.iter().filter(|n| n.id == of).flat_map(|n| &n.slots);
        all.filter(|(_, s)| slots().any(|o| s.contains(o))).map(|(id, _)| id.clone()).collect::<BTreeSet<_>>().into()
    }

    /// As a run begins, its late slots given their values: which slots' changes are none for which
    /// nodes ([`Program::filled_again`]) follows from those of the run before and from what arrived,
    /// through late edges and nodes holding no state. A slot nothing else reads holds none at all.
    pub(super) fn follow_left_out(&mut self) {
        if self.may_be_left() {
            let (left_out, arrived_but) = (self.left_out.clone(), self.arrived_but.clone());
            self.began = Some(Began { left_out, arrived_but, empty: self.empty_now.clone(), waits: self.turns.waits_now(), stood: Default::default(), entered: vec![] });
        }
        self.turns.begin(self.stands.taking());
        let (was, arrived) = (std::mem::take(&mut self.left_out), std::mem::take(&mut self.arrived_but));
        if was.is_empty() && arrived.is_empty() && self.turns.none() && !self.stands.leaves_out() {
            return;
        }
        let at = |p: &Program, ids: &[&String]| -> Vec<usize> { (0..p.plan.nodes.len()).filter(|&n| ids.contains(&&p.plan.nodes[n].id)).collect() };
        let changes = |p: &Program, s: usize| p.plan.ports[s].changes.is_some();
        let mut now: HashMap<String, HashSet<usize>> = HashMap::new();
        for (l, source) in self.plan.late.clone() {
            let ids: Vec<&String> = was.iter().filter(|(_, s)| s.contains(&source)).map(|(id, _)| id).collect();
            if ids.is_empty() || !changes(self, l) {
                continue;
            }
            let nodes = at(self, &ids);
            let readers = (0..self.plan.nodes.len()).filter(|&r| self.plan.nodes[r].bound.contains(&Some(l)));
            if readers.collect::<Vec<_>>().into_iter().all(|r| self.fills_alone(r, &nodes)) {
                self.slots[l] = self.slot_of(l, &[]);
                self.starting.insert(l);
                continue;
            }
            ids.into_iter().for_each(|id| _ = now.entry(id.clone()).or_default().insert(l));
        }
        for (w, but) in arrived {
            let nodes = at(self, &but.iter().collect::<Vec<_>>());
            if self.known.arrives(w) && self.fills_alone(w, &nodes) {
                self.feeds.iter().for_each(|f| f.takes_no_change(&self.plan.nodes[w].id));
                continue;
            }
            let slots = self.plan.nodes[w].slots.iter().copied().filter(|&s| changes(self, s)).collect::<Vec<_>>();
            but.iter().for_each(|id| now.entry(id.clone()).or_default().extend(slots.iter().copied()));
        }
        // On through the nodes that hold no state, each after those it reads: what such a node reads
        // that is none for others beside it, it takes by turns.
        let mut todo: Vec<usize> = (0..self.plan.nodes.len()).filter(|&m| !self.holds_state(m) && !self.known.arrives(m) && self.far_run(m).is_none()).collect();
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
                    true => self.turns.reads((m, &self.plan.nodes[m].id), reads),
                    false => reads.iter().skip(1).fold(reads[0].1.clone(), |all, r| &all & &r.1),
                };
                let slots: Vec<usize> = self.plan.nodes[m].slots.iter().copied().filter(|&s| changes(self, s)).collect();
                none.extend(self.stands.none_for(&slots).cloned());
                none.into_iter().for_each(|id| now.entry(id).or_default().extend(slots.iter().copied()));
            }
            todo = later;
        }
        // A node holding state takes by turns only what waited for it in another section.
        for m in (0..self.plan.nodes.len()).filter(|&m| self.holds_state(m) && !self.stands.has(m)).collect::<Vec<_>>() {
            let id = &self.plan.nodes[m].id;
            if self.turns.waits(id) && !self.plan.shadow.contains_key(&m) {
                let read: BTreeSet<usize> = self.slots_read(m).into_iter().filter(|&s| changes(self, s)).collect();
                let but = |s: usize| now.iter().filter(|(_, none)| none.contains(&s)).map(|(id, _)| id.clone()).collect();
                self.turns.reads((m, id), read.into_iter().map(|s| (s, but(s))).collect());
            }
        }
        self.left_out = now;
    }

    /// What waited over an asynchronous edge from `node` to the nodes `readers` of another section,
    /// now of this one with it, `places` the values waiting, oldest first, each of the outputs
    /// `ports`: the edge gives here what the last run made, so of changes those readers take what
    /// waited in its place. Of a whole state the last is the newest that waited.
    pub(crate) fn takes_what_waited(&mut self, node: &str, ports: &[&str], readers: &BTreeSet<String>, places: &[(Vec<Words>, Mark)]) {
        for r in 0..self.plan.nodes.len() {
            if !readers.contains(&self.plan.nodes[r].id) || self.plan.shadow.contains_key(&r) {
                continue;
            }
            for slot in self.plan.nodes[r].bound.iter().flatten().copied().collect::<BTreeSet<_>>() {
                let source = self.plan.late_source(slot);
                let Some(&(w, _)) = self.plan.writer.get(&source).filter(|w| self.plan.nodes[w.0].id == node) else { continue };
                let Some(port) = self.plan.nodes[w].slots.iter().position(|&s| s == source) else { continue };
                let name = self.plan.nodes[w].decl.outputs[port].name;
                let Some(at) = ports.iter().position(|p| *p == name).filter(|_| self.plan.ports[slot].changes.is_some()) else { continue };
                let id = self.plan.nodes[r].id.clone();
                if self.plan.late.contains_key(&slot) {
                    self.left_out.entry(id.clone()).or_default().insert(source);
                }
                for (words, mark) in places.iter().filter(|(_, mark)| !mark.but.contains(&id)) {
                    self.turns.waits_too(&id, slot, words[at].0.words().clone(), (*mark.but).clone());
                }
            }
        }
    }

    /// What its last run made of the outputs `ports` of node `node`, which nodes of `readers` were
    /// to take in the next over an asynchronous edge, these now of another section than it; none
    /// where no such edge was, or it made none.
    pub(crate) fn not_taken(&mut self, node: &str, ports: &[&str], readers: &BTreeSet<String>) -> Option<(Vec<Words>, Mark)> {
        let w = self.plan.nodes.iter().position(|n| n.id == node && !n.component.is_empty())?;
        let of = &self.plan.nodes[w];
        let named = |p: &&str| of.decl.outputs.iter().position(|o| o.name == *p).map(|k| of.slots[k]);
        let slots = ports.iter().map(named).collect::<Option<Vec<usize>>>()?;
        let read = |&(r, k): &(usize, usize)| {
            let reader = &self.plan.nodes[r];
            readers.contains(&reader.id) && reader.bound[k].is_some_and(|s| slots.contains(&self.plan.late_source(s)))
        };
        let made = |&s: &usize| self.plan.ports[s].stored.is_some() && (self.slots[s].native.is_some() || !self.slots[s].held.is_empty());
        if !self.across.iter().any(read) || !slots.iter().all(made) {
            return None;
        }
        let mark = Mark { since: self.known.since(node), but: self.none_for(node), ..Mark::default() };
        Some((slots.into_iter().map(|s| (Crossing::Words(self.output_words(s)), self.slots[s].extent)).collect(), mark))
    }

    /// Per input node of changes, what no run took of it yet.
    pub(crate) fn not_run(&self) -> Vec<(String, Arc<[u32]>)> {
        let givers = self.plan.nodes.iter().zip(&self.dynamic).filter_map(|(n, d)| Some((&n.id, d.as_any().downcast_ref::<crate::input::Giver>()?)));
        let of_changes = givers.filter(|(_, g)| g.port.changes.is_some());
        of_changes.map(|(id, g)| (id.clone(), g.value.as_ref().filter(|v| !v.is_empty()).map_or_else(|| Arc::from([]), |v| v.one()))).collect()
    }

    /// The state input nodes `inputs` fill in the nodes `nodes` starts over, to be given whole: of
    /// those inputs, nodes of several sections before had taken in different changes, and here one
    /// value is for all.
    pub(crate) fn fill_again(&mut self, nodes: &BTreeSet<String>, inputs: &[String]) {
        let fills = |&n: &usize| self.holds_state(n) && nodes.contains(&self.plan.nodes[n].id) && self.inputs_read(&[n]).iter().any(|i| inputs.contains(i));
        let over: Vec<usize> = (0..self.plan.nodes.len()).filter(fills).collect();
        if !over.is_empty() {
            over.iter().for_each(|&n| self.object_anew(n));
            self.begin_again(&over);
        }
    }

    /// `run`, the calls of node `n` alone, the slots whose changes are none for it
    /// ([`Program::left_out`]) holding none meanwhile.
    pub(super) fn leaving_out(&mut self, n: usize, run: impl FnOnce(&mut Program)) {
        let slots: Vec<usize> = self.left_out.get(&self.plan.nodes[n].id).into_iter().flatten().copied().collect();
        let none = slots.into_iter().map(|s| (s, self.slot_of(s, &[]))).collect();
        self.with_slots(none, run);
    }

    /// Whether some slot holds changes that are none for node `n`: its state began again, or it
    /// took them already in a section it came from.
    pub(super) fn leaves_out(&self, n: usize) -> bool {
        !self.left_out.is_empty() && self.left_out.contains_key(&self.plan.nodes[n].id)
    }

    /// Whether the value of `slot` is made of input nodes alone, through nodes holding no state,
    /// and of what is always the same ([`crate::Component::always_the_same`]): given again, they
    /// make all of it again.
    pub(super) fn given_again(&self, slot: usize) -> bool {
        let (mut slots, mut i) = (vec![slot], 0);
        while i < slots.len() {
            let Some(&(w, _)) = self.plan.writer.get(&slots[i]) else { return false };
            i += 1;
            if self.caller.once.contains(&self.plan.nodes[w].id) {
                return false;
            }
            if self.own_input(&self.plan.nodes[w].id).is_some() || self.known.given_again(w) || self.plan.nodes[w].decl.always_the_same() {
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

    /// Whether what node `n` reads goes into the state of `nodes` and nowhere else: into no other
    /// state, no output and no other part.
    fn fills_alone(&self, n: usize, nodes: &[usize]) -> bool {
        let given = self.gives.iter().flat_map(|g| &g.1);
        let shown: HashSet<usize> = self.outputs.iter().chain(given).map(|o| o.1).collect();
        let (mut made, mut i) = (vec![n], 0);
        while i < made.len() {
            let m = made[i];
            i += 1;
            if self.holds_state(m) && nodes.contains(&m) {
                continue;
            }
            let slots = &self.plan.nodes[m].slots;
            if self.holds_state(m) || self.far_run(m).is_some() || slots.iter().any(|s| shown.contains(s)) {
                return false;
            }
            let reads = |r: &usize| self.plan.nodes[*r].bound.iter().flatten().any(|&s| slots.contains(&self.plan.late_source(s)));
            made.extend((0..self.plan.nodes.len()).filter(|r| reads(r) && !made.contains(r)).collect::<Vec<_>>());
        }
        true
    }

    /// Empties what late edges carry of the outputs of `nodes`, which start over: what the next
    /// run reads of them is what the first would ([`Program::carry_late`], [`Program::carry_open`]).
    pub(super) fn empty_values(&mut self, nodes: &[usize]) {
        let outputs: HashSet<usize> = nodes.iter().flat_map(|&n| self.plan.nodes[n].slots.iter().copied()).collect();
        for s in (0..self.slots.len()).filter(|&s| outputs.contains(&self.plan.late_source(s))) {
            self.slots[s] = Slot::default();
        }
        self.empty_now.extend(outputs.into_iter().filter(|&s| self.plan.ports[s].stored.is_none()));
    }

    /// Tells what runs the strategies of node `n`, if it was called yet, the node's knobs as they
    /// are.
    pub(super) fn tell_strategy(&mut self, n: usize) {
        if let Some(beside) = self.beside.get_mut(&n) {
            beside.set_knobs(&self.plan.nodes[n].knobs);
        }
    }

    /// Makes the object of node `m` anew from its knobs, its state as at the first run.
    pub(super) fn object_anew(&mut self, m: usize) {
        let p = &self.plan.nodes[m];
        self.dynamic[m] = (p.decl.new)(&p.knobs);
        self.mates.remove(&m);
        self.beside.remove(&m);
    }

    /// Those of [`Program::state_inputs`], each to be given whole next, as those
    /// [`Program::restarted`] names: of a program made anew, what was set before set again.
    pub(crate) fn begun(&mut self) -> Vec<String> {
        let named = self.state_inputs();
        self.caller.whole.extend(named.iter().map(|i| (i.clone(), GivenWhole::Replaces)));
        named
    }

    /// The state of node `n` is what its object, just made, holds: every copy is made of it again.
    fn state_from_object(&mut self, n: usize) {
        self.states[n].copies.clear();
        self.states[n].stale = false;
    }

    /// The input nodes filling the state of every node holding state: those a program made anew
    /// is given what is held now of (of a world's changes: the whole world with every change
    /// since joined into it), as at the first run their first value; what
    /// [`Program::restarted`] names when every node is remade.
    pub(crate) fn state_inputs(&self) -> Vec<String> {
        let mut all = self.inputs_read(&(0..self.plan.nodes.len()).collect::<Vec<_>>());
        let far = self.filling_there(0..self.plan.nodes.len());
        for i in far.iter().chain(self.producers.iter().flat_map(|p| &p.state_inputs)) {
            if !all.contains(i) {
                all.push(i.clone());
            }
        }
        all
    }

    /// The input nodes that may fill state of the far machines' runs among `nodes`: those of
    /// whatever enters them.
    pub(super) fn filling_there(&self, nodes: impl Iterator<Item = usize>) -> Vec<String> {
        let far = nodes.filter(|&n| self.far_run(n).is_some());
        self.inputs_behind(far.flat_map(|n| self.plan.nodes[n].bound.iter().copied().flatten()).collect())
    }

    /// The input nodes filling the state of those of `nodes` that hold state, as at the first
    /// run: those the functions writing the state read, directly or through nodes holding no
    /// state (whose outputs are made anew from their inputs each run). A node holding state
    /// on the way keeps its outputs: nothing behind it is given again.
    pub(super) fn inputs_read(&self, nodes: &[usize]) -> Vec<String> {
        self.inputs_behind(nodes.iter().filter(|&&m| self.holds_state(m)).flat_map(|&m| self.slots_read(m)).collect())
    }

    /// Whether node `m` holds state.
    fn holds_state(&self, m: usize) -> bool {
        use crate::model::{Read, Write};
        self.plan.nodes[m].decl.functions.iter().any(|f| f.writes.contains(&Write::State) || f.reads.contains(&Read::State))
    }

    /// The slots node `m` reads: of a node holding state, those its state's writers read.
    fn slots_read(&self, m: usize) -> Vec<usize> {
        use crate::model::{Read, Write};
        let node = &self.plan.nodes[m];
        let fns = node.decl.functions.iter().filter(|f| !self.holds_state(m) || f.writes.contains(&Write::State));
        let read = fns.flat_map(|f| f.reads.iter().filter_map(|r| match r {
            Read::Input { input, .. } => Some(*input),
            Read::State => None,
        }));
        read.filter_map(|k| node.bound.get(k).copied().flatten()).collect()
    }

    /// The input nodes the values of `slots` are made of, directly or through nodes holding no
    /// state, those of other sections too ([`Program::inputs_read`]).
    fn inputs_behind(&self, mut slots: Vec<usize>) -> Vec<String> {
        let inputs: Vec<String> = self.inputs().into_iter().map(|i| i.0).collect();
        let (mut seen, mut found, mut i): (_, Vec<String>, _) = (vec![], vec![], 0);
        while i < slots.len() {
            let writer = self.plan.writer.get(&slots[i]).map(|w| w.0);
            i += 1;
            let Some(w) = writer else { continue };
            let id = &self.plan.nodes[w].id;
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

    /// The knobs of each of `nodes`, `knob` at `value`.
    fn with_knob(&self, nodes: Vec<usize>, knob: &str, value: f64) -> KnobsOf {
        let read = |m: usize| crate::model::as_read(&self.plan.nodes[m].decl.knobs, knob, value);
        let of = |m: usize| self.plan.nodes[m].knobs.values.iter().map(|(name, v)| if *name == knob { read(m) } else { *v }).collect();
        nodes.into_iter().map(|m| (m, of(m))).collect()
    }

    /// The nodes made again given the state of one of `nodes`, at any depth: as it ended the
    /// run before, past a gate.
    fn followers(&self, nodes: &[usize]) -> Vec<usize> {
        let mut all: Vec<usize> = nodes.to_vec();
        let mut i = 0;
        while i < all.len() {
            let more: Vec<usize> = self.late_of(all[i]).chain(self.past_gates(all[i])).collect();
            all.extend(more.into_iter().filter(|m| !nodes.contains(m)));
            i += 1;
        }
        all.split_off(nodes.len())
    }

    /// Node `n`, and the nodes made again given its state as it stands now before anything
    /// calls them: as the run before ended, and past gates.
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

    /// The node made again as node `n` ended the run before, if one is.
    fn late_of(&self, n: usize) -> impl Iterator<Item = usize> {
        self.plan.shadow.iter().filter(move |&(&s, &o)| o == n && s != n).map(|(&s, _)| s)
    }

    /// The nodes made again for node `n` past the gates its state crosses.
    fn past_gates(&self, n: usize) -> impl Iterator<Item = usize> {
        self.over_gates.iter().flat_map(move |c| c.closure.iter().zip(&c.shadows).filter(move |(x, _)| **x == n).map(|(_, &s)| s))
    }

    /// The knobs the state node `m` holds was made with: its own, or, of a node made again,
    /// those its state was given with.
    pub(super) fn words_knobs(&self, m: usize) -> Vec<f64> {
        let own = || self.plan.nodes[m].knobs.values.iter().map(|(_, v)| *v).collect();
        self.given_knobs.get(&m).cloned().unwrap_or_else(own)
    }

    /// Node `m`, made again, is given state made with `knobs`: remade with them if it was made
    /// with others, its code rebuilt.
    pub(super) fn give_knobs(&mut self, m: usize, knobs: Vec<f64>) {
        if knobs.is_empty() {
            return;
        }
        if self.plan.nodes[m].knobs.values.iter().zip(&knobs).any(|((_, a), b)| a != b)
            && let Err(e) = self.make_anew(vec![(m, knobs.clone())])
        {
            panic!("with the knobs its state was made with: {e}");
        }
        self.given_knobs.insert(m, knobs);
    }

    /// Sets the knobs of each of `nodes`; returns those it had.
    pub(super) fn put_knobs(&mut self, nodes: KnobsOf) -> KnobsOf {
        let mut had = vec![];
        for (m, values) in nodes {
            let knobs = self.plan.nodes[m].knobs.values.iter_mut();
            had.push((m, knobs.zip(values).map(|((_, old), v)| std::mem::replace(old, v)).collect()));
        }
        had
    }

    /// The nodes whose code function `f` of node `n` is compiled from: its own, that of the
    /// writers its reads fuse, and that of the open functions any of them calls, the empty value's
    /// a slot may hold instead among them.
    pub(super) fn compiled_from(&self, n: usize, f: usize) -> Vec<usize> {
        let mut nodes: Vec<usize> = self.compiled_together(n, f).into_iter().map(|(m, _)| m).collect();
        let mut k = 0;
        while let Some(&m) = nodes.get(k) {
            let open = self.plan.nodes[m].bound.iter().flatten().filter(|&&s| self.plan.ports[s].stored.is_none());
            for s in open {
                let given = self.plan.writer.get(s).map(|w| w.0).into_iter().chain(self.plan.empty.get(s).copied());
                nodes.extend(given.filter(|m| !nodes.contains(m)).collect::<Vec<_>>());
            }
            k += 1;
        }
        nodes
    }

    /// Those of `keys` (node, function, engine) whose code holds knob values of any of `nodes`.
    pub(super) fn holding(&self, keys: impl Iterator<Item = (usize, usize, usize)>, nodes: &[usize]) -> Vec<(usize, usize, usize)> {
        // Per engine, those of `nodes` whose values its code holds.
        let bakes = |e: &Engine, m: usize| e.opened().is_some_and(|b| b.bakes_knobs(&self.plan, m));
        let baked = |e: &Engine| nodes.iter().copied().filter(|&m| bakes(e, m)).collect();
        let baked: Vec<Vec<usize>> = self.engines.iter().map(baked).collect();
        let holds = |&(m, f, e): &(usize, usize, usize)| {
            !baked[e].is_empty() && self.compiled_from(m, f).iter().any(|n| baked[e].contains(n))
        };
        keys.filter(holds).collect()
    }

    /// The code holding knob values of `nodes` (node, its knobs) built with them, where the
    /// rest is as it stands; refused, nothing changed, if any does not build. `run`: it is to run,
    /// else none is given.
    fn builds_with(&mut self, nodes: &[(usize, Vec<f64>)], run: bool) -> Result<(Made, KnobsOf), Invalid> {
        let had = self.put_knobs(nodes.to_vec());
        let of: Vec<usize> = nodes.iter().map(|n| n.0).collect();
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

    /// Whether the code holding knob values of `nodes` builds with them; changes nothing.
    fn try_builds(&mut self, nodes: KnobsOf) -> Result<(), Invalid> {
        let (_, had) = self.builds_with(&nodes, false)?;
        self.put_knobs(had);
        Ok(())
    }

    /// Makes `nodes` anew from the knobs given with each; code holding knob values is built
    /// with them first: if any fails, nothing is changed.
    fn make_anew(&mut self, nodes: KnobsOf) -> Result<(), Invalid> {
        self.rebuild(&nodes)?;
        nodes.into_iter().for_each(|(m, _)| self.object_anew(m));
        Ok(())
    }

    /// The code holding knob values of `nodes` built with those given and run from now on.
    pub(super) fn rebuild(&mut self, nodes: &[(usize, Vec<f64>)]) -> Result<(), Invalid> {
        let (remade, _) = self.builds_with(nodes, true)?;
        // Built code rebuilt (a function with fused reads) is compared with the dynamic form of
        // the remade node.
        let mut functions: Vec<(usize, usize)> = remade
            .iter()
            .map(|&((m, f, _), _)| (m, f))
            .filter(|&(m, f)| self.plan.inline.iter().any(|&(a, b, _)| (a, b) == (m, f)))
            .collect();
        self.built.extend(remade);
        if let Some(Checking { functions: before, .. }) = self.checking.take() {
            functions.extend(before);
        }
        let functions = each_once(functions);
        if self.swap_checks > 0 && !functions.is_empty() {
            self.check_beside(functions, BuildWhen::Knob);
        }
        Ok(())
    }
}
