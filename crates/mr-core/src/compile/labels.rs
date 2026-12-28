//! The labels of what a section's pipeline makes ([`crate::label`]): worked out from its plan after
//! a run, for the node instances asked for alone, over the labels that entered and those that
//! arrived beside the values.
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use crate::{
    Node, Domain, FnDecl, GridSize, Read, Write,
    asynchronous::{Gift, OfPorts},
    input::{Giver, InputElement},
    label::{Asking, Digest, Entered, Label, Labelled, Made, code},
};
use super::{CompiledPipeline, another};

/// The label of an output stating it is labelled, by its node instance and name, or why it has none
/// ([`CompiledPipeline::labels`]).
pub type OutputLabel = (String, String, Result<Label, String>);

/// What a section's pipeline knows of labels.
#[derive(Default)]
pub(crate) struct Labels {
    pub(crate) asking: Arc<Asking>,
    /// Per input node here, the label of what its next run takes.
    entered: HashMap<String, Labelled>,
    /// Per arriving node instance, those of the last value it took, per output.
    took: HashMap<String, Arc<[Labelled]>>,
    /// The arriving node instances that took a value this run.
    fresh: HashSet<String>,
    /// Per input node of changes filling state here that started over, the number then: a value is
    /// labelled again once made of what was given whole since.
    lacks: HashMap<String, u64>,
    /// Per node instance here folding changes into its state, by id, what makes each input it
    /// folded since that began, by index.
    began: HashMap<String, HashMap<usize, Label>>,
    /// Per node, the digest of its code.
    codes: HashMap<String, Result<Label, Arc<str>>>,
    /// The labels of this run's values, by node instance and output, as they are asked.
    made: HashMap<(usize, usize), Labelled>,
    /// Those of the outputs stating they are labelled, as of the last run.
    last: Vec<OutputLabel>,
    /// Per node instance here keeping what it makes on disk, by id, how that stands
    /// ([`super::kept_data`]).
    pub(super) kept: HashMap<String, Kept>,
    /// By what the values its node instances keep are told from another pipeline's as they wait to
    /// be written.
    pub(super) writer: Option<u64>,
}

/// What a node instance keeps of what it makes on disk stands so.
#[derive(Default)]
pub(super) struct Kept {
    /// The label of what it made in the last run that made anything.
    pub(super) looked: Option<Label>,
    /// The label of what was read or given to be written last.
    pub(super) at: Option<Label>,
    /// What it began from, where another node made that: by its file's name.
    pub(super) from: Option<Label>,
    /// The file it was given to be written to last, but for the one of the data it began with.
    pub(super) later: Option<String>,
}

/// What an output is made by and of ([`CompiledPipeline::making`]).
pub(super) struct MadeOf {
    /// The digest of its maker and what that is made with, and of its maker's code alone.
    by: Label,
    pub(super) code: Label,
    /// It is made of state folded from changes.
    pub(super) folds: bool,
    /// Per input read, its name and label.
    pub(super) reads: Vec<(&'static str, Labelled)>,
}

impl Labels {
    /// Of a pipeline just made, `asking` what is labelled.
    pub(crate) fn begin(&mut self, asking: &Arc<Asking>) {
        self.asking = asking.clone();
        self.entered = asking.inputs().map(|i| (i.clone(), asking.start(i))).collect();
    }

    /// Of a pipeline begun anew, the same labelled.
    pub(super) fn begin_anew(&mut self) {
        let Labels { asking, codes, .. } = std::mem::take(self);
        self.codes = codes;
        self.begin(&asking);
    }

    /// Goes on knowing what `old`, whose pipeline's node instances its own takes over, did of those
    /// `here`.
    pub(super) fn go_on(&mut self, old: &mut Labels, here: impl Fn(&str) -> bool) {
        fn of<V: Clone>(all: &HashMap<String, V>, here: impl Fn(&str) -> bool) -> impl Iterator<Item = (String, V)> {
            all.iter().filter(move |(id, _)| here(id)).map(|(id, v)| (id.clone(), v.clone()))
        }
        self.entered.extend(of(&old.entered, &here));
        self.took.extend(of(&old.took, &here));
        self.lacks.extend(of(&old.lacks, &here));
        self.fresh.extend(old.fresh.iter().filter(|id| here(id)).cloned());
        self.last.extend(old.last.iter().filter(|l| here(&l.0)).cloned());
        self.began.extend(old.began.extract_if(|id, _| here(id)));
        self.kept.extend(old.kept.extract_if(|id, _| here(id)));
        self.writer = old.writer.or(self.writer);
    }

    /// Told anew what is labelled, what entered so far, and the inputs its state is still to be
    /// given whole of.
    pub(crate) fn told(&mut self, asking: &Arc<Asking>, entered: &HashMap<String, Labelled>, lacking: &[String]) {
        self.asking = asking.clone();
        self.entered.clone_from(entered);
        lacking.iter().for_each(|i| self.lacks(i));
    }

    /// The labels `entered` beside values its next run takes.
    pub(crate) fn enter(&mut self, entered: impl IntoIterator<Item = (String, Labelled)>) {
        self.entered.extend(entered.into_iter().filter(|(_, l)| l.is_asked()));
    }

    /// State filled by input node `input` started over.
    pub(super) fn lacks(&mut self, input: &str) {
        if self.asking.of_changes(input) {
            self.lacks.insert(input.into(), another());
        }
    }

    /// The state of node instance `id` started over.
    pub(super) fn begins(&mut self, id: &str) {
        self.began.remove(id);
        self.kept.remove(id);
    }

    /// Node instance `id` begins this run from what another node kept, the file named `from`; none:
    /// from none.
    pub(super) fn begins_from(&mut self, id: &str, from: Option<Label>) {
        self.kept.entry(id.into()).or_default().from = from;
        self.made.clear();
    }

    /// This run's values are others than the last's; `took` arrived for it.
    pub(super) fn next(&mut self, took: Vec<(String, OfPorts)>) {
        self.made.clear();
        self.fresh.clear();
        for (id, labels) in took {
            match labels {
                Some(labels) => _ = self.took.insert(id.clone(), labels),
                None => _ = self.took.remove(&id),
            }
            self.fresh.insert(id);
        }
    }
}

impl CompiledPipeline {
    /// Per output of its node instances stating so
    /// ([`crate::Port::labelled`](fn@crate::Port::labelled)), in any part of the pipeline, the
    /// label of its value as of its part's last run, or why it has none ([`crate::label`]); an
    /// output of a part that has not run yet is not there.
    pub fn labels(&self) -> Vec<OutputLabel> {
        let theirs = self.producers.iter().flat_map(|p| p.labels());
        self.labels.last.iter().cloned().chain(theirs).collect()
    }

    /// After a run: the labels of its outputs stating they are labelled.
    pub(super) fn label_outputs(&mut self) {
        if self.labels.asking.none() {
            return;
        }
        let mut last = vec![];
        for n in 0..self.plan.instances.len() {
            let instance = &self.plan.instances[n];
            if instance.node.is_empty() || self.made_again_for(n).is_some() || !self.labels.asking.has(&instance.id) {
                continue;
            }
            let outputs: Vec<(usize, String)> =
                instance.decl.outputs.iter().enumerate().filter(|(_, o)| o.labelled).map(|(p, o)| (p, o.name.into())).collect();
            let id = instance.id.clone();
            last.extend(outputs.into_iter().map(|(p, name)| (id.clone(), name, self.label_at(n, p).said())));
        }
        self.labels.last = last;
    }

    /// The label beside each of `gifts`, what node instance `of` gives other parts, `slots` their
    /// slots by name; none where they are not labelled.
    pub(crate) fn gift_labels(&mut self, of: &str, gifts: &[Gift], slots: &[(String, usize)]) -> OfPorts {
        if !self.labels.asking.has(of) {
            return None;
        }
        let label = |gift: &Gift| match gift {
            Gift::Stored(name) => {
                let slot = slots.iter().chain(&self.outputs).find(|o| o.0 == *name).map(|o| o.1);
                slot.map_or_else(Labelled::default, |s| self.label_of(s))
            }
            // The source first, then every node instance its functions call, which it reads.
            Gift::Open(instances, ..) => {
                let n = self.plan.instances.iter().position(|n| Some(&n.id) == instances.first());
                n.map_or_else(Labelled::default, |n| self.label_open(n))
            }
        };
        Some(gifts.iter().map(label).collect::<Vec<_>>().into())
    }

    /// The label of the open functions node instance `n` gives.
    fn label_open(&mut self, n: usize) -> Labelled {
        let decl = &self.plan.instances[n].decl;
        let open = |p: &usize| decl.functions.iter().any(|f| f.domain == Domain::Open && f.writes_output(*p));
        let open: Vec<usize> = (0..decl.outputs.len()).filter(open).collect();
        if open.is_empty() {
            return Labelled::not(format!("`{}` gives no open functions", self.plan.instances[n].id));
        }
        let all: Vec<Labelled> = open.into_iter().map(|p| self.label_at(n, p)).collect();
        joined(Digest::of("open functions"), Digest::of("open functions"), &all)
    }

    /// The label of slot `slot`'s value of this run.
    fn label_of(&mut self, slot: usize) -> Labelled {
        if self.plan.late.contains_key(&slot) {
            let of = self.plan.writer.get(&slot).map_or("", |w| &self.plan.instances[w.0].id);
            return Labelled::not(format!("it is made of what `{of}` made a run before, over a late edge"));
        }
        let slot = self.plan.copies.get(&slot).copied().unwrap_or(slot);
        let Some(&(w, _)) = self.plan.writer.get(&slot) else { return Labelled::not("nothing writes it") };
        match self.plan.instances[w].slots.iter().position(|&s| s == slot) {
            Some(p) => self.label_at(w, p),
            None => Labelled::not("nothing writes it"),
        }
    }

    /// The label of output `p` of node instance `n` of this run, worked out once a run.
    pub(super) fn label_at(&mut self, n: usize, p: usize) -> Labelled {
        if let Some(l) = self.labels.made.get(&(n, p)) {
            return l.clone();
        }
        // Asked for again before it is known, it is made of itself.
        self.labels.made.insert((n, p), Labelled::not(format!("`{}` is made of itself, on a cycle", self.plan.instances[n].id)));
        let label = self.label_made(n, p);
        self.labels.made.insert((n, p), label.clone());
        label
    }

    /// [`CompiledPipeline::label_at`], worked out.
    fn label_made(&mut self, n: usize, p: usize) -> Labelled {
        let instance = &self.plan.instances[n];
        if let Some(&root) = self.arrived_root.get(&n) {
            return self.label_of(root);
        }
        if self.made_again_for(n).is_some() {
            return Labelled::not(format!("`{}` is made again across a gate or a late edge", instance.id));
        }
        if self.dynamic[n].as_any().is::<Giver>() {
            let label = self.labels.entered.get(&instance.id).cloned().unwrap_or_default();
            return self.label_whole(label);
        }
        if self.known.arrives(n) {
            return self.label_arrived(n, p);
        }
        if instance.node.is_empty() {
            return match instance.bound.first() {
                Some(&Some(slot)) if self.hands_on.contains(&n) => self.label_of(slot),
                _ => Labelled::not(format!("`{}` is made on another machine", instance.id)),
            };
        }
        if self.rounds.iter().any(|r| r.body.iter().any(|c| c.0 == n)) {
            return Labelled::not(format!("`{}` is made in rounds, on a cycle", instance.id));
        }
        match self.making(n, p) {
            Ok(MadeOf { by, reads, .. }) => {
                let of: Vec<Labelled> = reads.into_iter().map(|(_, l)| l).collect();
                joined(Digest::of("output").label(by), Digest::of("output").label(by), &of)
            }
            Err(why) => Labelled::Not(why),
        }
    }

    /// What output `p` of node instance `n`, a node's, is made by and of in this run, or why that
    /// is not known.
    pub(super) fn making(&mut self, n: usize, p: usize) -> Result<MadeOf, Arc<str>> {
        let instance = &self.plan.instances[n];
        let made = Making::of(&instance.decl, p).map_err(|why| format!("`{}` {why}", instance.id))?;
        let (node, id) = (instance.node.clone(), instance.id.clone());
        let mut by = Digest::of("instance").text(&node).text(instance.decl.outputs[p].name);
        let knobs = &instance.knobs;
        by = knobs.values.iter().chain(&knobs.recompiling).fold(by, |d, (name, v)| d.text(name).bits(*v));
        let (parts_in, parts_out) = (&knobs.held_in, &knobs.held_out);
        by = by.text(&format!("{:?} {:?} {parts_in:?} {parts_out:?}", knobs.offered, knobs.without));
        for port in instance.decl.inputs.iter().chain(&instance.decl.outputs) {
            by = by.text(port.name).text(&port.category_name()).held(port.held);
        }
        let bound: Vec<(usize, &str, Option<usize>)> = made.reads.iter().map(|&i| (i, instance.decl.inputs[i].name, instance.bound[i])).collect();
        by = bound.iter().fold(by, |d, (_, name, slot)| d.text(name).words(&[slot.is_some().into()]));
        let code = self.labels.codes.entry(node).or_insert_with_key(|c| code(&self.lib, c)).clone();
        // Every input's, whatever the first says: each state on the way is looked at in each run.
        let bound: Vec<(usize, usize)> = bound.iter().filter_map(|&(i, _, slot)| Some((i, slot?))).collect();
        let of: Vec<(usize, Labelled)> = bound.into_iter().map(|(i, slot)| (i, self.label_of(slot))).collect();
        let code = code?;
        if made.folds {
            let began = self.labels.began.entry(id.clone()).or_default();
            for (i, l) in &of {
                let Labelled::As(Made { by: Some(by), .. }) = l else { continue };
                if began.entry(*i).or_insert(*by) != by {
                    return Err(format!("the state of `{id}` began before what it is made of was made otherwise").into());
                }
            }
        }
        if let Some(from) = self.labels.kept.get(&id).and_then(|k| k.from) {
            by = by.text("begun from").label(from);
        }
        let decl = &self.plan.instances[n].decl;
        let reads = of.into_iter().map(|(i, l)| (decl.inputs[i].name, l)).collect();
        Ok(MadeOf { by: by.label(code).end(), code, folds: made.folds, reads })
    }

    /// The digest of the code of node `name`, worked out once.
    pub(super) fn code_of(&mut self, name: &str) -> Result<Label, Arc<str>> {
        self.labels.codes.entry(name.into()).or_insert_with_key(|c| code(&self.lib, c)).clone()
    }

    /// The label of output `p` of arriving node instance `n`: of changes, and where it holds the
    /// last value that arrived, that value's; else the empty value's in a run nothing arrived in.
    fn label_arrived(&self, n: usize, p: usize) -> Labelled {
        let instance = &self.plan.instances[n];
        if self.known.back().any(|(_, at)| at == n) {
            return Labelled::not(format!("what arrives of `{}` is made of what is given it, on a cycle", instance.id));
        }
        let port = &instance.decl.outputs[p];
        let held = port.changes.is_some() || self.known.holds(n) || self.labels.fresh.contains(&instance.id);
        match self.labels.took.get(&instance.id).filter(|_| held) {
            Some(all) => self.label_whole(all.get(p).cloned().unwrap_or_default()),
            None if held && self.known.took(&instance.id) => Labelled::Unasked,
            None => {
                let label = Digest::of("nothing arrived").text(&port.category_name()).end();
                Labelled::As(Made { label, by: None, whole: Arc::default(), any: false })
            }
        }
    }

    /// `label`, but where state here started over and an input filling it was not given whole
    /// since.
    fn label_whole(&self, label: Labelled) -> Labelled {
        let Labelled::As(made) = &label else { return label };
        let lacking = made.whole.iter().find(|(i, given)| self.labels.lacks.get(*i).is_some_and(|l| l >= given));
        match lacking {
            Some((i, _)) => Labelled::not(format!("state started over, and `{i}` is still to be given whole")),
            None => label,
        }
    }

    /// What enters at input node `name` with `words`, a value of `element`, and the label it has
    /// from then on: to be kept once it is taken ([`CompiledPipeline::entered`]).
    pub(super) fn entering(&self, name: &str, element: &InputElement, words: &[u32]) -> (Option<Entered>, Labelled) {
        let whole = self.caller.whole.contains_key(name).then(another);
        let asking = &self.labels.asking;
        let entered = asking.entering(name, self.caller.entered.get(name).copied(), element, words, whole);
        (entered, entered.map_or_else(Labelled::default, |e| asking.entry(name, Some(e), &[])))
    }

    /// [`CompiledPipeline::entering`] of field `field` set to `value`.
    pub(super) fn entering_field(&self, name: &str, field: &str, value: f64) -> (Option<Entered>, Labelled) {
        let asking = &self.labels.asking;
        let entered = asking.one_set(name, self.caller.entered.get(name).copied(), field, value);
        let mut fields = self.caller.inputs.iter().find(|i| i.name == name).map_or(vec![], |i| i.fields.clone());
        fields.retain(|(f, _)| f != field);
        fields.push((field.into(), value));
        (entered, entered.map_or_else(Labelled::default, |e| asking.entry(name, Some(e), &fields)))
    }

    /// `entered` is what entered at input node `name` so far; none: something no node instance asks
    /// the label of.
    pub(super) fn entered(&mut self, name: &str, entered: Option<Entered>) {
        match self.caller.entered.get_mut(name) {
            Some(e) => *e = entered.unwrap_or(Entered::UNSEEN),
            None => _ = self.caller.entered.insert(name.into(), entered.unwrap_or(Entered::UNSEEN)),
        }
    }

    /// [`Labels::begin`], of a producer's pipeline.
    pub(crate) fn begin_labels(&mut self, asking: &Arc<Asking>) {
        self.labels.begin(asking);
    }

    /// [`Labels::told`], of a producer's pipeline.
    pub(crate) fn told_labels(&mut self, asking: &Arc<Asking>, entered: &HashMap<String, Labelled>, lacking: &[String]) {
        self.labels.told(asking, entered, lacking);
    }

    /// The labels `entered` go beside what was just given its input nodes.
    pub(crate) fn enter_labels(&mut self, entered: HashMap<String, Labelled>) {
        self.labels.enter(entered);
    }

    /// The label of input node `name` by what the caller set there.
    pub(super) fn entry(&self, name: &str) -> Labelled {
        let asking = &self.labels.asking;
        let set = self.caller.inputs.iter().find(|i| i.name == name);
        let mut entered = self.caller.entered.get(name).copied();
        // One given whole while no node instance asked is held still.
        if !asking.of_changes(name) && let Some(set) = set {
            entered = match &set.words {
                Some((element, words)) => asking.entering(name, None, element, &words.one(), None),
                None => None,
            };
        }
        asking.entry(name, entered, set.map_or(&[], |s| &s.fields))
    }

    /// Every part is told what is labelled and what entered so far, once this pipeline took over
    /// from another.
    pub(super) fn tell_labels(&mut self, asked: bool) {
        if !asked && self.labels.asking.none() {
            return;
        }
        let asking = self.labels.asking.clone();
        let entered: HashMap<String, Labelled> = asking.inputs().map(|i| (i.clone(), self.entry(i))).collect();
        let lacking: Vec<String> = self.caller.whole.keys().chain(&self.caller.restarted).cloned().collect();
        self.producers.iter().for_each(|p| p.tell_labels(&asking, &entered, &lacking));
        self.labels.told(&asking, &entered, &lacking);
    }
}

/// The label of `label` and that of each of `of` in turn, made by `by` of what makes each; or the
/// first there is none of, and why.
fn joined(mut label: Digest, mut by: Digest, of: &[Labelled]) -> Labelled {
    let (mut whole, mut came, mut any) = (std::collections::BTreeMap::new(), true, of.is_empty());
    for l in of {
        let Labelled::As(made) = l else {
            return Labelled::not(l.said().err().unwrap_or_default());
        };
        label = label.label(made.label);
        by = match made.by {
            Some(b) => by.label(b),
            None => by.text("nothing"),
        };
        came &= made.by.is_some();
        any |= made.any;
        // The one given whole longest ago, where it comes by several ways.
        for (i, &given) in &*made.whole {
            whole.entry(i.clone()).and_modify(|w: &mut u64| *w = given.min(*w)).or_insert(given);
        }
    }
    Labelled::As(Made { label: label.end(), by: came.then(|| by.end()), whole: Arc::new(whole), any })
}

/// What makes an output, by what its node declares.
struct Making {
    /// The inputs read, by index, in order.
    reads: Vec<usize>,
    /// It is made of state folded from changes.
    folds: bool,
}

impl Making {
    /// Of output `p` of `decl`, or why it depends on more than what its functions are given.
    fn of(decl: &Node, p: usize) -> Result<Making, String> {
        let writes = |f: &&FnDecl| f.writes.iter().any(|w| w.output().is_some_and(|o| o.0 == p));
        let mut makes: Vec<&FnDecl> = decl.functions.iter().filter(writes).collect();
        if makes.iter().any(|f| f.reads_state() || f.writes_state()) {
            makes = decl.functions.iter().filter(|f| writes(f) || f.writes_state()).collect();
        }
        if let Some(f) = makes.iter().find(|f| !f.pure) {
            return Err(format!("is made by `{}`, stated not pure", f.name));
        }
        let own = |f: &FnDecl| {
            let read = f.reads.iter().filter_map(|r| match r {
                Read::Input { input, .. } => Some(*input),
                Read::State => None,
            });
            let over = match f.domain {
                Domain::Items { input } => Some(input),
                Domain::Once | Domain::Grid(_) | Domain::Open => None,
            };
            read.chain(over).chain(f.extents(&decl.outputs).filter_map(GridSize::input)).collect::<Vec<_>>()
        };
        let mut reads: Vec<usize> = makes.iter().flat_map(|f| own(f)).collect();
        reads.sort_unstable();
        reads.dedup();
        // What is given back of the value itself is that value, not what it is made of.
        reads.retain(|&i| decl.inputs[i].kept_as.is_none());
        let goes_on = makes.iter().any(|f| f.reads.contains(&Read::State) && f.writes.contains(&Write::State));
        let changes = |i: &usize| decl.inputs[*i].changes.is_some();
        let (some, all) = (reads.iter().any(changes), reads.iter().all(changes));
        if goes_on && !(some && all) {
            return Err("goes on from its own state by more than the changes it reads".into());
        }
        if decl.outputs[p].changes.is_some() && !(some && all) {
            return Err(format!("gives changes on `{}` made of more than the changes it reads", decl.outputs[p].name));
        }
        if some && !goes_on && decl.outputs[p].changes.is_none() {
            return Err("holds what a run received of changes, and nothing of those before".into());
        }
        Ok(Making { reads, folds: goes_on })
    }
}
