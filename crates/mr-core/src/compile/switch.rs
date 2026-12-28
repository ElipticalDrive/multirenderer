//! Features switched while a pipeline runs, without waiting for it to be compiled again.
//!
//! A view input states the set of its features that may be switched at run time by its knobs
//! `switchable.FEATURE` (1: in the set; 0, or not given: not), one per feature its type states
//! ([`crate::Parts::stated`]). The set empty, nothing here is made and nothing is paid for. A
//! member the pipeline cannot be switched to (requested, or no longer requested, where its compiled
//! pipeline would be refused) is refused with its name and the reasons the request gives.
//!
//! A switch is the feature's own knob of the view (`lighting`, set as any knob is:
//! [`CompiledPipeline::set_knob`] on the input node), needing no recompilation: it chooses between
//! pipelines compiled for the combinations of the set, each folded for its own combination, so no
//! path carries a flag for it. Work is linear in the set: beside the present combination, the
//! ones a single switch away are compiled in the background (k for k features, never 2^k), on
//! the present pipeline's engines, their code found in the back ends' caches where unchanged;
//! after a switch, the new neighbours. A combination left is kept, up to the cap of
//! [`Options::kept_paths`] besides the neighbours, the least recently used dropped, and
//! while no producer came or went since it was compiled. A switch to one compiled is made at
//! once, between two runs; to one not compiled yet (several switches at once) the present pipeline
//! runs on until it is, and [`CompiledPipeline::switching`] says it waits; it is then made as the
//! next run is fed, or begins where nobody feeds it, never between
//! ([`CompiledPipeline::before_fed`]).
//!
//! Ready is one that can take over from what runs: that is asked once it is compiled, its
//! producers' sections with it, and again of those kept as another combination runs, by the
//! function the switch itself asks ([`CompiledPipeline::maps`]). One that cannot (a node instance
//! would be made anew whose state its object cannot be given) is refused then, with the reason, and
//! switched to by nobody while what runs stays the same.
//!
//! The pipeline switched to takes over what runs by the rule a pipeline compiled anew has
//! ([`CompiledPipeline::observe`]): every node instance both hold keeps its object and its state; a
//! node instance only the new one has starts as compiled; one only the old one has is dropped with
//! it. What is made, however far back and over late edges too, of something now made otherwise
//! starts over, state and late values, and the input nodes filling such state are named
//! ([`CompiledPipeline::restarted`]); in another section, as the first value made otherwise arrives
//! there ([`super::since`]); what keeps histories of the outputs outside is told too
//! ([`CompiledPipeline::switched`]). Input values set are kept, also for input nodes the new one
//! lacks, and given again where a later switch brings them back; so are the knobs set on node
//! instances the new one lacks, which it is compiled with.
//!
//! What the set's pipelines take and give is stated once, over all its combinations: the input
//! nodes any of them has, which one requesting every member does (a feature brings ports, and
//! takes none away), and the outputs each computes, those the running compiled pipeline does. Every
//! pipeline is compiled for them, and compiled again as the outputs asked for change
//! ([`super::asked`]), so a switch finds none made for others. A node instance only a feature leads
//! to is not there without it, and may be what brings a device: each is compiled on the engines of
//! the pipeline running, which are never fewer after a switch, and compiled again where one it
//! lacks came since.
//!
//! A producer of asynchronous edges is taken over with its state as a pipeline
//! compiled anew takes it over, by the same function ([`Beside::takes_over`]): compiled beside the
//! running one, on its producers' lines, a combination starts no producer of its own; switched
//! to, each running producer is compiled anew from its part there where that differs.
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::{Library, pipeline::BuiltPipeline};
use super::{Invalid, Options, CompiledPipeline, aside::Aside, asked::Asked, failure::Why, compiled::{Beside, Running}};

/// The prefix of a view's knobs stating the switchable set: `switchable.FEATURE`.
pub const SWITCHABLE: &str = "switchable.";

crate::wire::wired! {
    /// One feature of the set: the input node stating it and the feature.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Member {
        /// The view input node.
        pub input: String,
        /// The feature, as its type states it.
        pub feature: String,
    }
}

/// A combination of the set: per member, in the set's order, whether it is on.
pub type Combination = Vec<bool>;

crate::wire::wired! {
    /// What [`CompiledPipeline::switching`] says of the switchable set.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Switching {
        /// The set, in the order the combinations list it.
        pub set: Vec<Member>,
        /// The combination running.
        pub present: Combination,
        /// The combinations compiled and ready, the least recently used first.
        pub prepared: Vec<Combination>,
        /// The combinations being compiled, or not yet asked whether they can take over.
        pub preparing: Vec<Combination>,
        /// A combination switched to that is not ready yet: the present one runs until it is.
        pub waiting: Option<Combination>,
        /// The pipelines compiled for the set since the first, which is among them.
        pub compiled: usize,
        /// Combinations whose pipeline could not be made, or could not take over from the present
        /// one, and why: not switched to from there.
        pub refused: Vec<(Combination, String)>,
    }
}

/// A pipeline compiled for a combination.
struct Prepared {
    of: Combination,
    beside: Beside,
    /// Whether it is known to take over from what runs ([`Beside::can_take_over`]).
    asked: bool,
}

/// What comes back from the background: the combination, the generation it was asked in, the
/// pipeline or why there is none.
type Arrived = (Combination, u64, Result<Beside, Vec<Invalid>>);

/// The switchable set of a running pipeline and the pipelines compiled for it.
pub(crate) struct Switches {
    set: Vec<Member>,
    present: Combination,
    /// The pipeline as given, for the present combination.
    pipeline: BuiltPipeline,
    options: Options,
    lib: Library,
    /// The input nodes of all its combinations, and what each holds with every member on.
    inputs: Vec<(String, crate::input::InputElement)>,
    /// The outputs every pipeline of the set computes: those the running one does.
    outputs: Asked,
    prepared: Vec<Prepared>,
    preparing: Vec<(Combination, u64, Aside)>,
    waiting: Option<Combination>,
    compiled: usize,
    refused: Vec<(Combination, String)>,
    /// Counts changes of what its pipelines are compiled with (knobs outside the set, the outputs
    /// computed): a pipeline compiled before one is not used.
    generation: u64,
    send: Sender<Arrived>,
    arrive: Receiver<Arrived>,
}

/// Whether input node `input` of `pipeline` requests `feature` (its knob of that name is 1).
fn requests(pipeline: &BuiltPipeline, input: &str, feature: &str) -> bool {
    let spec = pipeline.inputs.iter().find(|i| i.name == input);
    spec.and_then(|i| i.fields.iter().rev().find(|f| f.0 == feature)).is_some_and(|f| f.1 == 1.0)
}

/// `pipeline` requesting the features of `set` as `c` says.
fn with(pipeline: &BuiltPipeline, set: &[Member], c: &[bool]) -> BuiltPipeline {
    let mut g = pipeline.clone();
    for (m, &on) in set.iter().zip(c) {
        // Another pipeline handed may have no such input node.
        let Some(spec) = g.inputs.iter_mut().find(|i| i.name == m.input) else { continue };
        spec.fields.retain(|f| f.0 != m.feature);
        spec.fields.push((m.feature.clone(), f64::from(u8::from(on))));
    }
    g
}

/// The combinations one switch away from `c`.
fn neighbours(c: &[bool]) -> impl Iterator<Item = Combination> + '_ {
    (0..c.len()).map(move |k| {
        let mut n = c.to_vec();
        n[k] = !n[k];
        n
    })
}

/// The input nodes `pipeline` has as compiled: those of its members among them, those nothing
/// reads or a feature off leaves out not; with each what it holds; no code made.
fn input_instances(pipeline: &BuiltPipeline, lib: &Library) -> Vec<(String, crate::input::InputElement)> {
    let made = super::stages(pipeline, lib, &[]);
    let ((_, inputs), _) = crate::input::expand(&made.traced, &made.lib);
    inputs.into_iter().map(|i| (i.instance.clone(), i.element().clone())).collect()
}

/// The set `pipeline` states (module doc), in the order of its input nodes and their knobs; with
/// the refusals of what it states: a knob of a feature the input's type does not state, a value
/// other than 0 or 1.
pub(crate) fn stated(pipeline: &BuiltPipeline, lib: &Library) -> (Vec<Member>, Vec<Invalid>) {
    let (mut set, mut refused) = (vec![], vec![]);
    for i in &pipeline.inputs {
        let named = i.fields.iter().filter_map(|(f, v)| Some((f.strip_prefix(SWITCHABLE)?, *v)));
        for (name, v) in named {
            let stated = crate::features::stated_by(lib, &i.ty);
            let Some(feature) = stated.iter().find(|s| **s == name).map(|f| f.to_string()) else {
                let why = format!("knob `{SWITCHABLE}{name}`: its type `{}` states no feature `{name}`", i.ty);
                refused.push(Invalid::new(Why::Unknown, &i.name, why));
                continue;
            };
            let member = Member { input: i.name.clone(), feature };
            match v {
                0.0 => set.retain(|m| *m != member),
                1.0 if !set.contains(&member) => set.push(member),
                1.0 => {}
                v => refused.push(Invalid::new(Why::Value, &i.name, format!("knob `{SWITCHABLE}{name}` is 1 (switchable) or 0, not {v}"))),
            }
        }
    }
    (set, refused)
}

/// The refusals of the members of `set` for `pipeline` (itself not refused): each combination one
/// switch away checked as compiling it would, no code made, its refusals named by the member.
pub(crate) fn unswitchable(pipeline: &BuiltPipeline, lib: &Library, options: Options, set: &[Member]) -> Vec<Invalid> {
    let present: Combination = set.iter().map(|m| requests(pipeline, &m.input, &m.feature)).collect();
    let mut refused = vec![];
    for (k, (m, c)) in set.iter().zip(neighbours(&present)).enumerate() {
        let on = c[k];
        for e in CompiledPipeline::refused(&with(pipeline, set, &c), lib, options) {
            let reason = format!(
                "`{}` of the switchable set cannot be switched {}: {}: {}",
                m.feature,
                if on { "on" } else { "off" },
                e.at,
                e.reason
            );
            refused.push(Invalid::new(e.why, &m.input, reason));
        }
    }
    refused
}

impl Switches {
    /// The set `set` of `compiled` (compiled from `pipeline` with `options`), its neighbours being
    /// compiled.
    pub(crate) fn start(compiled: &CompiledPipeline, set: Vec<Member>, pipeline: &BuiltPipeline, options: Options, lib: &Library) -> Switches {
        let present: Combination = set.iter().map(|m| requests(pipeline, &m.input, &m.feature)).collect();
        let inputs = input_instances(&with(pipeline, &set, &vec![true; set.len()]), lib);
        let (send, arrive) = channel();
        let mut s = Switches {
            set,
            present,
            pipeline: pipeline.clone(),
            options,
            lib: lib.clone(),
            inputs,
            outputs: compiled.computes.clone(),
            prepared: vec![],
            preparing: vec![],
            waiting: None,
            compiled: 1,
            refused: vec![],
            generation: 0,
            send,
            arrive,
        };
        s.prepare_around(compiled);
        s
    }

    /// The port of an input node of the type named `ty`, where its values are changes.
    pub(crate) fn port_of(&self, ty: &str) -> Option<crate::Port> {
        crate::input::stored_type(&self.lib, ty).ok().filter(|p| p.changes.is_some())
    }

    /// The member `(input, knob)` is, if any.
    pub(crate) fn member(&self, input: &str, knob: &str) -> Option<usize> {
        self.set.iter().position(|m| m.input == input && m.feature == knob)
    }

    /// The combination switches lead to: the one waited for, else the present one.
    pub(crate) fn heading(&self) -> Combination {
        self.waiting.clone().unwrap_or_else(|| self.present.clone())
    }

    /// Compiles `c` in the background, beside `compiled`, unless it is ready or being compiled.
    fn prepare(&mut self, c: Combination, compiled: &CompiledPipeline) {
        let known = |p: &Combination| *p == c;
        let generation = self.generation;
        if self.prepared.iter().any(|p| known(&p.of)) || self.refused.iter().any(|r| known(&r.0)) || self.preparing.iter().any(|p| known(&p.0) && p.1 == generation) {
            return;
        }
        let pipeline = with(&self.pipeline, &self.set, &c);
        let (lib, options) = (self.lib.clone(), self.options);
        let running = Running { computes: self.outputs.clone(), ..compiled.running() };
        let (send, of) = (self.send.clone(), c.clone());
        let begun = Aside::begin("a switch prepared", move || {
            let made = CompiledPipeline::compiled_beside(&pipeline, &lib, options, running);
            let _ = send.send((of, generation, made));
        });
        match begun {
            Ok(aside) => self.preparing.push((c, generation, aside)),
            Err(e) => self.refused.push((c, format!("no thread to compile it on: {e}"))),
        }
    }

    /// Drops what cannot take over from `compiled`: compiled before a producer, or what the
    /// caller's section gives them, came or went, or before an engine came.
    fn drop_stale(&mut self, compiled: &CompiledPipeline) {
        let now = compiled.running();
        let had = self.prepared.len();
        self.prepared.retain(|p| p.beside.goes_on(&now));
        if self.prepared.len() < had {
            self.refused.clear();
        }
    }

    /// Asks each pipeline compiled and not asked yet whether it can take over from `compiled`: one
    /// that cannot is refused. `waits`: for a run of a producer under way too; else those it keeps
    /// from being asked are asked later.
    fn ask(&mut self, compiled: &mut CompiledPipeline, waits: bool) {
        if self.prepared.iter().all(|p| p.asked) {
            return;
        }
        self.drop_stale(compiled);
        for mut p in std::mem::take(&mut self.prepared) {
            match if p.asked { Ok(true) } else { p.beside.can_take_over(compiled, waits) } {
                Ok(asked) => self.prepared.push(Prepared { asked, ..p }),
                Err(e) => self.refuse(p.of, super::said(&e)),
            }
        }
    }

    /// Combination `c` is not to be switched to, for `why`.
    fn refuse(&mut self, c: Combination, why: String) {
        if self.waiting.as_ref() == Some(&c) {
            self.waiting = None;
        }
        self.refused.push((c, why));
    }

    /// Why combination `c` is refused, if it is.
    fn why_refused(&self, c: &Combination) -> Option<String> {
        let why = self.refused.iter().find(|r| r.0 == *c)?;
        Some(format!("switching to {}: {}", said(&self.set, c), why.1))
    }

    /// Compiles the neighbours of the present combination and the one waited for.
    fn prepare_around(&mut self, compiled: &CompiledPipeline) {
        self.drop_stale(compiled);
        let around: Vec<Combination> = neighbours(&self.present).chain(self.waiting.clone()).collect();
        around.into_iter().for_each(|c| self.prepare(c, compiled));
    }

    /// What its pipelines are compiled with changed: all but `compiled`, which runs, compiled
    /// again.
    fn prepare_anew(&mut self, compiled: &CompiledPipeline) {
        self.generation += 1;
        self.prepared.clear();
        self.refused.clear();
        self.prepare_around(compiled);
    }

    /// `compiled`, computing other outputs, runs from now on: so does every pipeline of the set.
    pub(super) fn computing_as(&mut self, compiled: &CompiledPipeline) {
        self.outputs = compiled.computes.clone();
        self.prepare_anew(compiled);
    }

    /// Takes what arrived from the background; `wait`: until nothing is being compiled.
    fn arrived(&mut self, wait: bool) {
        loop {
            let next = match wait && !self.preparing.is_empty() {
                true => self.arrive.recv().ok(),
                false => self.arrive.try_recv().ok(),
            };
            let Some((c, generation, made)) = next else { break };
            self.preparing.retain(|p| (&p.0, p.1) != (&c, generation));
            if generation != self.generation {
                continue;
            }
            match made {
                Ok(p) => {
                    self.compiled += 1;
                    self.prepared.push(Prepared { of: c, beside: p, asked: false });
                }
                Err(e) => self.refuse(c, super::said(&e)),
            }
        }
        self.trim();
    }

    /// Drops the least recently used beyond the neighbours and the cap.
    fn trim(&mut self) {
        let near: Vec<Combination> = neighbours(&self.present).chain(self.waiting.clone()).collect();
        let mut others = self.prepared.iter().filter(|p| !near.contains(&p.of)).count();
        let cap = self.options.kept_paths as usize;
        let mut k = 0;
        while others > cap && k < self.prepared.len() {
            if near.contains(&self.prepared[k].of) {
                k += 1;
                continue;
            }
            self.prepared.remove(k);
            others -= 1;
        }
    }

    /// Heads for `c`: its pipeline if ready (taken out, `c` the present one from now), else none,
    /// `c` waited for and being compiled. Refused where `c` is.
    fn take(&mut self, c: Combination, compiled: &mut CompiledPipeline) -> Result<Option<Beside>, String> {
        self.arrived(false);
        self.drop_stale(compiled);
        if c == self.present {
            self.waiting = None;
            return Ok(None);
        }
        if self.prepared.iter().any(|p| p.of == c) {
            self.ask(compiled, true);
        }
        if let Some(why) = self.why_refused(&c) {
            return Err(why);
        }
        match self.prepared.iter().position(|p| p.of == c) {
            Some(k) => Ok(Some(self.prepared.remove(k).beside)),
            None => {
                self.waiting = Some(c.clone());
                self.prepare(c, compiled);
                Ok(None)
            }
        }
    }
}

impl CompiledPipeline {
    /// The switchable set (module doc): what runs, what is ready and what is being compiled, as
    /// of the last switch, run or [`CompiledPipeline::finish_preparing`]; none where the pipeline
    /// states none.
    pub fn switching(&self) -> Option<Switching> {
        let s = self.switch.as_ref()?;
        Some(Switching {
            set: s.set.clone(),
            present: s.present.clone(),
            prepared: s.prepared.iter().filter(|p| p.asked).map(|p| p.of.clone()).collect(),
            preparing: s.preparing.iter().map(|p| &p.0).chain(s.prepared.iter().filter(|p| !p.asked).map(|p| &p.of)).cloned().collect(),
            waiting: s.waiting.clone(),
            compiled: s.compiled,
            refused: s.refused.clone(),
        })
    }

    /// `pipeline`, handed to take over, requesting the members of the set as last switched.
    pub(super) fn as_switched(&self, pipeline: &BuiltPipeline) -> BuiltPipeline {
        self.switch.as_ref().map_or_else(|| pipeline.clone(), |s| with(pipeline, &s.set, &s.heading()))
    }

    /// Whether a feature was switched, or a pipeline taken over made something otherwise, since
    /// this was last asked: what runs on its outputs, a pipeline of its own, starts its histories
    /// over with it, as this one did its own. Asking takes it.
    pub fn switched(&mut self) -> bool {
        std::mem::take(&mut self.caller.switched)
    }

    /// Whether input node `name` is one only other combinations of the switchable set have.
    pub(super) fn switched_away(&self, name: &str) -> bool {
        self.input_element(name).is_err() && self.any_element(name).is_some()
    }

    /// What input node `name` holds, of whichever combination of the switchable set: where only
    /// others have it, what it holds with every member on.
    pub(super) fn any_element(&self, name: &str) -> Option<&crate::input::InputElement> {
        let others = || self.switch.as_ref()?.inputs.iter().find(|i| i.0 == name).map(|i| &i.1);
        self.input_element(name).ok().or_else(others)
    }

    /// Waits until every combination being compiled for the switchable set is ready (or
    /// refused), and makes a switch waiting for one; nothing where there is no set. An error says
    /// each refused and why; the others are ready.
    pub fn finish_preparing(&mut self) -> Result<(), String> {
        let Some(mut s) = self.switch.take() else { return Ok(()) };
        s.arrived(true);
        s.ask(self, true);
        let refused: Vec<String> = s.refused.iter().filter_map(|r| s.why_refused(&r.0)).collect();
        self.switch = Some(s);
        self.switch_waiting()?;
        if refused.is_empty() { Ok(()) } else { Err(refused.join("; ")) }
    }

    /// Sets knob `knob` of input node `input` to `value` where it switches a member of the set:
    /// none where it is no member.
    pub(super) fn switch_knob(&mut self, input: &str, knob: &str, value: f64) -> Option<Result<(), String>> {
        let s = self.switch.as_mut()?;
        let m = s.member(input, knob)?;
        if value != 0.0 && value != 1.0 {
            return Some(Err(format!("knob `{knob}` of `{input}` switches a feature: 1 (on) or 0, not {value}")));
        }
        let mut c = s.heading();
        c[m] = value == 1.0;
        Some(self.switch_to(c))
    }

    /// Switches to `c` if it is ready (module doc), else waits for it.
    fn switch_to(&mut self, c: Combination) -> Result<(), String> {
        let mut s = self.switch.take().expect("a set");
        let made = s.take(c.clone(), self);
        self.switch = Some(s);
        match made? {
            Some(p) => self.become_switched(p, c),
            None => Ok(()),
        }
    }

    /// Makes a switch waiting for a combination now ready; called between two runs.
    pub(super) fn switch_waiting(&mut self) -> Result<(), String> {
        let Some(mut s) = self.switch.take() else { return Ok(()) };
        s.arrived(false);
        s.ask(self, false);
        let waiting = s.waiting.clone();
        self.switch = Some(s);
        waiting.map_or(Ok(()), |c| self.switch_to(c))
    }

    /// Knobs outside the set changed: what was compiled before is compiled again; for the
    /// outputs asked for, when they are asked for.
    pub(super) fn knobs_changed(&mut self) {
        self.asking.forget();
        let Some(mut s) = self.switch.take() else { return };
        s.prepare_anew(self);
        self.switch = Some(s);
    }

    /// Becomes `new`, compiled for `c`, which takes over what runs (module doc).
    fn become_switched(&mut self, new: Beside, c: Combination) -> Result<(), String> {
        let to = said(&self.switch.as_ref().expect("a set").set, &c);
        let mut new = new.takes_over(self).map_err(|e| format!("switching to {to}: {}", super::said(&e)))?;
        // What was compiled for other outputs asked for is of the combination left.
        std::mem::swap(&mut new.asking, &mut self.asking);
        new.asking.forget();
        let mut s = self.switch.take().expect("a set");
        s.present = c;
        if s.waiting.as_ref() == Some(&s.present) {
            s.waiting = None;
        }
        // Asked, and refused, for what ran before.
        s.prepared.iter_mut().for_each(|p| p.asked = false);
        s.refused.clear();
        s.prepare_around(&new);
        s.trim();
        new.switch = Some(s);
        new.caller.switched = true;
        *self = new;
        Ok(())
    }
}

/// Combination `c` of `set`, said: each member on or off.
fn said(set: &[Member], c: &[bool]) -> String {
    let each: Vec<String> = set.iter().zip(c).map(|(m, on)| format!("`{}` {}", m.feature, if *on { "on" } else { "off" })).collect();
    each.join(", ")
}
