//! The node instances told that readers of theirs begin over ([`crate::Anew`]).
//!
//! State made of changes that begins again is owed all of them again. What an input node gave is
//! given by whoever stands outside ([`CompiledPipeline::restarted`]), what a node instance keeping
//! nothing makes of nothing is made again; one that keeps something is told, where a function of
//! its takes that, and gives it: it is called so in the next run of its section, once, and whatever
//! else it was to do waits for the run after. What it gives then is none for any state but the one
//! that began again ([`CompiledPipeline::left_out`]) and, handed to another section, given those
//! owed it alone ([`crate::asynchronous`]). What it gives before it is told is among that, so none
//! for the state owed it.
//!
//! What it is asked for while that stands ([`crate::Port::standing_asked`]) it reads in that call as
//! one holding nothing would ask it ([`crate::Port::asked_lacking`](fn@crate::Port::asked_lacking)):
//! what others that read it said they hold is what the state that began again held too. What that
//! state itself had asked is void by then ([`crate::asking::Standing::void`]).
//!
//! Where nothing was given yet, nobody is told: the first call gives all there is.
//!
//! A far machine's run is told as one where all it gives is made so ([`crate::far`]), and tells
//! the node instances there.
use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::{DynInstance, FnDecl, Invalid, Library, Node, Read, Why, asynchronous::Mark, backend::Plan, far::Running, pipeline::{BuiltPipeline, End}};
use super::{Call, CompiledPipeline, settings::WITHIN};

/// Among the node instances changes are none for: whatever took them as they were given first,
/// wherever it is.
pub(super) const TOLD: &str = "all that took it before";

/// What some state that began again is owed.
#[derive(Default)]
struct Owes {
    /// The node instances to be told.
    who: BTreeSet<usize>,
    /// The node instances whose state it is, by id.
    lacking: BTreeSet<String>,
}

/// Who is told in a section, and what for.
#[derive(Default)]
pub(super) struct Told {
    /// The node instances that can be.
    own: HashSet<usize>,
    /// Those of them called since their state began, and those called first in the run under way or
    /// else the last.
    called: HashSet<usize>,
    first: HashSet<usize>,
    /// What state of this section is owed.
    owed: Vec<Owes>,
    /// Those another section is owed something of, as the run begins ([`CompiledPipeline::owes_told`]).
    others: Vec<String>,
    /// The caller asks for all again, this being a far machine's pipeline; and whether the run under
    /// way gives it that.
    asked: bool,
    outward: bool,
    /// The run under way, or else the last, was made for other sections: the next is not, so that
    /// what is told on its way is there before it is told again.
    for_others: bool,
    /// Who is told in the run under way or else the last, and whose state it is for.
    now: Owes,
    /// State owed something in a pipeline this one takes over from, by id.
    before: BTreeSet<String>,
    /// Of a far machine's pipeline: per input node, the node instances whose state it fills that
    /// began again since its caller gave that ([`CompiledPipeline::takes_told`]).
    filled: BTreeMap<String, BTreeSet<String>>,
}

impl Told {
    /// Of the node instances of `plan`, `dynamic` their objects.
    pub(super) fn new(plan: &Plan, dynamic: &[Box<dyn DynInstance>]) -> Told {
        let far = |n: usize| dynamic[n].as_any().downcast_ref::<Running>().is_some_and(Running::takes_anew);
        let can = |&n: &usize| (plan.instances[n].decl.takes_anew() || far(n)) && !plan.shadow.contains_key(&n);
        Told { own: (0..plan.instances.len()).filter(can).collect(), ..Told::default() }
    }

    /// Whether node instance `n` can be told that readers begin over.
    pub(super) fn can(&self, n: usize) -> bool {
        self.own.contains(&n)
    }

    /// Whether node instance `n` is told in the run under way.
    pub(super) fn tells(&self, n: usize) -> bool {
        self.now.who.contains(&n)
    }

    /// Node instance `n` was called.
    pub(super) fn was_called(&mut self, n: usize) {
        if self.can(n) && self.called.insert(n) {
            self.first.insert(n);
        }
    }

    /// The state of node instance `n` begins again: it gave nothing.
    pub(super) fn begins(&mut self, n: usize) {
        self.called.remove(&n);
    }

    /// The state of `lacking` is owed what the node instances `who` gave.
    pub(super) fn owe(&mut self, who: BTreeSet<usize>, lacking: &BTreeSet<String>) {
        match self.owed.iter_mut().find(|o| o.who == who) {
            Some(o) => o.lacking.extend(lacking.iter().cloned()),
            None => self.owed.push(Owes { who, lacking: lacking.clone() }),
        }
    }

    /// Whether state here is owed something a node instance gave.
    fn is_owed(&self) -> bool {
        self.owed.iter().any(|o| !o.who.is_disjoint(&self.called.iter().copied().collect()))
    }

    /// Node instance `n` goes on with the state of node instance `m`, of `old`.
    pub(super) fn goes_on(&mut self, n: usize, old: &Told, m: usize) {
        if self.can(n) && old.called.contains(&m) {
            self.called.insert(n);
        }
    }

    /// The state among `here`, by id, owed something still in `old`, whose node instances for which
    /// `stands` have done what the run left was to do, is to be found owed it here
    /// ([`Told::still`]).
    pub(super) fn owed_before(&mut self, old: &mut Told, here: impl Fn(&str) -> bool, stands: impl Fn(usize) -> bool) {
        let left = std::mem::take(&mut old.now.lacking);
        if !old.now.who.iter().all(|&n| stands(n)) {
            self.before.extend(left.into_iter().filter(|id| here(id)));
        }
        for o in &mut old.owed {
            self.before.extend(o.lacking.extract_if(.., |id| here(id)));
        }
        old.owed.retain(|o| !o.lacking.is_empty());
    }

    /// That state, taken.
    pub(super) fn still(&mut self) -> BTreeSet<String> {
        std::mem::take(&mut self.before)
    }

    /// Nothing ran, nor is anything owed.
    pub(super) fn begin_anew(&mut self) {
        *self = Told { own: std::mem::take(&mut self.own), ..Told::default() };
    }
}

impl CompiledPipeline {
    /// The caller of this far machine's pipeline is owed all its node instances gave: the next run
    /// gives it.
    pub(crate) fn tell_next(&mut self) {
        self.told.asked = true;
    }

    /// Other sections are owed what the node instances `who`, by id, gave: they are told in the run
    /// beginning, `now` whatever the last one did.
    pub(crate) fn owes_told(&mut self, who: Vec<String>, now: bool) {
        self.told.others = who;
        self.told.for_others &= !now;
    }

    /// Whether a run is to be made for what a node instance here is to be told, or was to take in
    /// the run it was told in.
    pub(crate) fn is_to_tell(&self) -> bool {
        !self.told.own.is_empty() && (self.told.is_owed() || !self.turns.none())
    }

    /// Whether what state here is made of may be given again from inside the pipeline, by who is
    /// told or makes it of nothing.
    pub(super) fn may_tell(&self) -> bool {
        !self.told.own.is_empty() || self.known.has_constants()
    }

    /// Whether the run under way, or else the last, told some node instance.
    pub(crate) fn told_any(&self) -> bool {
        !self.told.now.who.is_empty()
    }

    /// Whether what it gave last, and what it owes, leaves nothing to tell.
    pub(super) fn told_all(&self) -> bool {
        let others = || self.gives.as_ref().is_some_and(|(g, _)| g.owed_of().iter().any(|id| self.told_of(id).is_some_and(|n| self.told.called.contains(&n))));
        self.told.own.is_empty() || !self.told_any() && !self.is_to_tell() && !others()
    }

    /// The node instance of id `id`, where it can be told.
    fn told_of(&self, id: &str) -> Option<usize> {
        self.told.own.iter().copied().find(|&n| self.plan.instances[n].id == id)
    }

    /// Whether function `f` of node instance `n` is called now to be told.
    pub(super) fn tells_now(&self, (n, f): Call) -> bool {
        self.told.tells(n) && (self.plan.instances[n].decl.functions[f].takes_anew() || self.far_run(n).is_some())
    }

    /// A run begins: who is told in it. One that goes on with a run left tells whom that did.
    pub(super) fn begin_told(&mut self) {
        if self.told.own.is_empty() || self.goes_on_with_a_run() && self.told_any() {
            return;
        }
        let mut others = std::mem::take(&mut self.told.others);
        others.extend(self.gives.iter().flat_map(|(g, _)| g.owed_of()));
        let others: BTreeSet<usize> = others.iter().filter_map(|id| self.told_of(id)).collect();
        let told = &mut self.told;
        told.first.clear();
        // What gave nothing yet gives all there is as it is called.
        told.owed.iter_mut().for_each(|o| o.who.retain(|n| told.called.contains(n)));
        told.owed.retain(|o| !o.who.is_empty());
        let given = |who: BTreeSet<usize>| Owes { who: &who & &told.called.iter().copied().collect(), lacking: BTreeSet::new() };
        let before = std::mem::take(&mut told.for_others);
        told.outward = std::mem::take(&mut told.asked);
        told.now = if told.outward {
            given(told.own.iter().copied().collect())
        } else if !told.owed.is_empty() {
            told.owed.remove(0)
        } else if !before {
            told.for_others = true;
            given(others)
        } else {
            Owes::default()
        };
        told.for_others &= !told.now.who.is_empty();
        for n in self.told.now.who.clone() {
            if self.told_apart(n) {
                self.turns.waits_for_next(&self.plan.instances[n].id);
            }
        }
    }

    /// As a far machine's pipeline: the state of `instances` began again, and its caller is to give
    /// what fills it; and with it what else a function of theirs reads, as what keeps something
    /// beside that state ([`crate::Node::beside`]) began again too: of what is told with a value it
    /// lacks what the state does.
    pub(super) fn lacks_there(&mut self, instances: &[usize]) {
        if !self.runs_for_a_caller() {
            return;
        }
        for &n in instances {
            for input in self.inputs_behind(self.plan.instances[n].bound.iter().copied().flatten().collect()) {
                self.told.filled.entry(input).or_default().insert(self.plan.instances[n].id.clone());
            }
        }
    }

    /// As a far machine's pipeline: what is given next at its input nodes `names` was given before,
    /// and is none for the state that did not begin again since.
    pub(crate) fn takes_told(&mut self, names: &[String]) {
        for name in names {
            let lacking = self.told.filled.remove(name).unwrap_or_default();
            if let Some(n) = self.plan.instances.iter().position(|i| i.id == *name) {
                let but: BTreeSet<String> = self.states().difference(&lacking).cloned().collect();
                self.arrived_but.push((n, but.into()));
            }
        }
    }

    /// Before node instance `n` is called: where it is a far machine's run, that is told which
    /// changes it reads were given before.
    pub(super) fn enters_again(&self, n: usize) {
        if self.left_out.is_empty() {
            return;
        }
        let Some(run) = self.far_run(n) else { return };
        let again = |s: &usize| self.left_out.iter().any(|(id, slots)| (id == TOLD || id.starts_with(WITHIN)) && slots.contains(s));
        let bound = self.plan.instances[n].bound.iter().enumerate();
        let inputs: Vec<usize> = bound.filter(|(_, s)| s.is_some_and(|s| again(&s))).map(|(k, _)| k).collect();
        if !inputs.is_empty() && !self.leaves_out(n) {
            run.given_again(&inputs);
        }
    }

    /// Whom what the node instances that can be told give in the run beginning is none for.
    pub(super) fn told_but(&self) -> Vec<(usize, crate::asynchronous::NodeInstances)> {
        let far = || (0..self.plan.instances.len()).filter(|&m| self.far_run(m).is_some()).map(|m| self.plan.instances[m].id.clone());
        let but = |&n: &usize| {
            let but: BTreeSet<String> = match self.told.tells(n) {
                true => self.states().into_iter().chain(far()).filter(|id| !self.told.now.lacking.contains(id)).chain([TOLD.to_string()]).collect(),
                false => self.told.owed.iter().filter(|o| o.who.contains(&n)).flat_map(|o| o.lacking.iter().cloned()).collect(),
            };
            (!but.is_empty()).then(|| (n, but.into()))
        };
        self.told.own.iter().filter_map(but).collect()
    }

    /// What goes beside what node instance `of` gave in the last run, made of what the node instances
    /// `told` give, those of it that can be told.
    pub(crate) fn mark_of(&self, of: &str, told: &[String]) -> Mark {
        let mut but = self.none_for(of);
        let again = but.contains(TOLD);
        if again {
            but = but.iter().filter(|id| *id != TOLD).cloned().collect::<BTreeSet<_>>().into();
        }
        let first = || told.iter().all(|id| self.told_of(id).is_some_and(|n| self.told.first.contains(&n)));
        Mark { since: self.known.since(of), but, told: again, whole: again || first(), ..Mark::default() }
    }

    /// Whether `slot`, given whoever asks this pipeline, holds what that was given before; what a
    /// producer gives, each of its queues judges ([`Mark::told`]).
    pub(super) fn given_before(&self, slot: usize) -> bool {
        !matches!(self.source, super::Source::Part) && !self.told.outward && self.left_out.get(TOLD).is_some_and(|s| s.contains(&slot))
    }
}

/// The edges of `pipeline`, of `lib`, by which a node instance keeping something gives changes, not
/// told that who reads them begins over, to one that keeps what it was given, directly or through
/// others keeping nothing: begun over, that one would lack what was given before, unsaid. Each
/// refused by the edge. A node that states no more than that a function of its is not pure does not
/// say that it keeps something, and is none.
pub(super) fn untold(pipeline: &BuiltPipeline, lib: &Library) -> Vec<Invalid> {
    let nodes: Vec<Option<Node>> = pipeline.instances.iter().map(|n| pipeline.declared(lib, n)).collect();
    let at = |end: &End| pipeline.instances.iter().position(|n| n.id == end.instance);
    let mut refused = vec![];
    for (n, c) in nodes.iter().enumerate() {
        let Some(c) = c.as_ref().filter(|c| !c.takes_anew() && c.functions.iter().any(FnDecl::writes_state)) else { continue };
        let changes = |c: &Node, port: &str| c.outputs.iter().any(|p| p.name == port && p.changes.is_some());
        let of = |n: usize, c: &Node| pipeline.edges.iter().filter(|e| at(&e.from) == Some(n) && changes(c, &e.from.port)).collect::<Vec<_>>();
        let (mut edges, mut i) = (of(n, c), 0);
        while let Some(&e) = edges.get(i) {
            i += 1;
            let Some((m, reader)) = at(&e.to).and_then(|m| Some((m, nodes[m].as_ref()?))) else { continue };
            let takes = |f: &&FnDecl| f.reads.iter().any(|r| matches!(r, Read::Input { input, .. } if reader.inputs[*input].name == e.to.port));
            if reader.functions.iter().filter(takes).any(FnDecl::writes_state) {
                let (gives, keeps) = (&pipeline.instances[n].id, &e.to.instance);
                let why = format!("`{gives}` gives changes and keeps something from call to call, and no `anew: &Anew` tells its function that a reader begins over: `{keeps}`, which keeps what it is given, could not be given again what holds");
                refused.push(Invalid::new(Why::Conflict, pipeline.edge_said(e), why));
            } else if reader.keeps_nothing() {
                let on: Vec<_> = of(m, reader).into_iter().filter(|e| !edges.iter().any(|x| std::ptr::eq(*x, *e))).collect();
                edges.extend(on);
            }
        }
    }
    refused
}
