//! A producer: its section's pipeline made, changed, compiled anew and stopped.
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use crate::{
    Library, Port,
    compile::{Brought, Checked, EdgeShown, Engine, Failure, Invalid, Mapping, OutputLabel, CompiledPipeline, Why, panic_text},
    gate::Gate,
    pipeline::{EdgeSpec, End, BuiltPipeline, InstanceSpec},
    far::Lost,
    input::{GivenWhole, InputElement, InputSet},
    label::{Asking, Labelled},
    scheduler::{Scheduler, Task, Work},
};
use crate::pipeline::closure::Gift;
use super::{sectioned::Section, queue::{Crossing, Line, Mark, Queue, Reader}, run::{Arrival, ComesFrom, Feed, Given, Gives, SectionPipeline, Runs, Shared, Stopped, Taken, drop_contained}};

/// The producers of a pipeline ([`CompiledPipeline::asked_in_runs`]).
pub struct AskedInRuns(Vec<Arc<Shared>>);

impl AskedInRuns {
    /// How many changes (a knob, a compiling anew) were asked of them so far while a
    /// run of theirs was under way: each counted once it waits for that run to end.
    pub fn count(&self) -> u64 {
        self.0.iter().map(|s| s.lock().asked_in_runs).sum()
    }
}

/// [`AskedInRuns`] of `producers`.
pub(crate) fn asked_in_runs(producers: &[Producer]) -> AskedInRuns {
    AskedInRuns(producers.iter().map(|p| p.shared.clone()).collect())
}

/// Sections of a running pipeline made to wait, starting no run, until dropped
/// ([`CompiledPipeline::pause`]).
pub struct Paused(Vec<Arc<Shared>>);

impl Paused {
    pub(crate) fn new(producers: &[Producer]) -> Paused {
        let lines: Vec<Arc<Shared>> = producers.iter().map(|p| p.shared.clone()).collect();
        lines.iter().for_each(|s| s.lock().paused = true);
        Paused(lines)
    }
}

impl Drop for Paused {
    fn drop(&mut self) {
        for s in &self.0 {
            let mut line = s.lock();
            line.paused = false;
            s.rouse(&line);
        }
    }
}

/// Every one of `producers`, and what the caller's section `gives`, has run nothing, labelled as
/// `asking` says ([`CompiledPipeline::restart`]): each is waited for between two of its runs, and
/// none runs meanwhile. Refused, nothing changed, where one stands on something gone; `begun` once
/// any did begin.
pub(crate) fn restart(producers: &mut [Producer], gives: Option<&Gives>, asking: &Asking, begun: &mut bool) -> Result<(), String> {
    {
        let shared: Vec<Arc<Shared>> = producers.iter().filter(|p| p.is_task()).map(|p| p.shared.clone()).collect();
        let mut held: Vec<_> = shared.iter().map(|s| s.compiled()).collect();
        let mut sections = vec![];
        for section in &mut held {
            sections.push(section.as_mut().ok_or("the thread of a section ended, its pipeline with it")?);
        }
        sections.iter().try_for_each(|s| s.compiled.stands_whole())?;
        *begun = true;
        sections.into_iter().try_for_each(SectionPipeline::begin_anew)?;
        let lines = producers.iter().map(|p| &p.shared).chain(gives.map(|g| &g.shared));
        lines.for_each(|s| s.lock().begin_anew());
    }
    producers.iter_mut().try_for_each(|p| p.begin_anew(asking))
}

/// Per far machine's run a pipeline is to do without, by its node instance, the node instances
/// there: they stand in its place in the pipeline compiled anew.
pub(crate) type Instead = HashMap<String, Vec<String>>;

/// A section's `instances` with those standing in for its far runs.
pub(crate) fn standing(instances: &Arc<BTreeSet<String>>, instead: &Instead) -> Arc<BTreeSet<String>> {
    if !instances.iter().any(|n| instead.contains_key(n)) {
        return instances.clone();
    }
    Arc::new(instances.iter().flat_map(|n| instead.get(n).cloned().unwrap_or_else(|| vec![n.clone()])).collect())
}

/// Producers whose sections have other node instances in place of far runs from now on
/// ([`stand_in`]): all of the pipeline wait until it is dropped.
pub(crate) struct StoodIn {
    _paused: Paused,
    /// The lines that had failed by a machine lost, and that failure.
    failed: Vec<(Arc<Shared>, Failure)>,
}

impl StoodIn {
    /// No pipeline with those node instances took over: what had failed has.
    pub(crate) fn refused(self) {
        self.failed.into_iter().for_each(|(line, f)| line.lock().failed = Some(f));
    }
}

/// Each of `producers` holding a far run of `instead` is the producer of the node instances
/// standing in for it, the queues it reads and gives (the caller's section's too, `gives`) its
/// still; one that failed by the machine lost has not, its run left
/// ([`CompiledPipeline::leave_lost`]): a pipeline compiled anew with those node instances takes
/// over what else runs there.
pub(crate) fn stand_in(producers: &mut [Producer], mut gives: Option<&mut Gives>, instead: &Instead) -> StoodIn {
    let mut out = StoodIn { _paused: Paused::new(producers), failed: vec![] };
    for p in producers.iter_mut().filter(|p| p.instances.iter().any(|n| instead.contains_key(n))) {
        if let Some(r) = p.shared.compiled().as_mut() {
            r.compiled.leave_lost();
        }
        let mut line = p.shared.lock();
        if line.lost().is_some() {
            out.failed.extend(line.failed.take().map(|f| (p.shared.clone(), f)));
        }
        p.instances = standing(&p.instances, instead);
    }
    let named = |r: &Reader| r.as_ref().map(|instances| standing(instances, instead));
    let read = |sources: &mut [Given]| sources.iter_mut().flat_map(|s| &mut s.readers).for_each(|r| *r = named(r));
    for p in producers.iter_mut() {
        read(&mut p.sources);
        if let Some(r) = p.shared.compiled().as_mut() {
            read(&mut r.sources);
        }
    }
    gives.iter_mut().for_each(|g| read(&mut g.sources));
    for shared in producers.iter().map(|p| &p.shared).chain(gives.iter().map(|g| &g.shared)) {
        let mut line = shared.lock();
        line.queues = std::mem::take(&mut line.queues).into_iter().map(|((instance, r), q)| ((instance, named(&r)), q)).collect();
    }
    out
}

/// A section of the pipeline run by the scheduler, producing values for asynchronous edges.
pub(crate) struct Producer {
    /// The node instances of its part ([`Section::instances`]).
    pub(super) instances: Arc<BTreeSet<String>>,
    /// The node instances of other compiled pipelines its open functions arriving are made over.
    pub(super) called: HashSet<String>,
    pub(super) shared: Arc<Shared>,
    /// The gates' links its pipeline opened: closed when it is dropped, so a value
    /// crossing holds no drop.
    pub(super) links: Arc<crate::gate::Links>,
    /// Its edges, as its compiled pipeline compiled them, each with its index in the pipeline
    /// split.
    pub(crate) edges: Vec<(usize, EdgeShown)>,
    /// Its input nodes: name and what each holds.
    pub(crate) inputs: Vec<(String, InputElement)>,
    /// Their ports, by name.
    pub(super) ports: HashMap<String, Port>,
    /// Its input nodes filling its node instances' state ([`CompiledPipeline::state_inputs`]).
    pub(crate) state_inputs: Vec<String>,
    /// A section made only of input nodes runs nothing: the caller's values are its values. Per
    /// such input node, what it holds.
    pub(super) fed: HashMap<String, FedInput>,
    /// Per input node, the value the caller gave it last and its label: the same again is nothing
    /// new ([`Producer::news`]). None: not known, whatever is given is new.
    last: HashMap<String, (Arc<[u32]>, Labelled)>,
    /// Per input node, the value the pipeline states, where it does.
    stated: HashMap<String, Arc<[u32]>>,
    pub(super) sources: Vec<Given>,
    /// What its pipeline takes from other sections ([`CompiledPipeline::feeds`]).
    feeds: Vec<Feed>,
    /// A node instance of it hears what is asked of it ([`crate::asking`]).
    hears: bool,
    /// A node instance of it may ask for calls ([`crate::Timer`]).
    takes_timer: bool,
    /// Its node instances read asynchronously within it, in lockstep.
    pub(super) inside: Vec<String>,
    /// What its pipeline was compiled for.
    compiled: Arc<Compiled>,
    /// What arrives there is made of, by arriving node instance, as its pipeline knows it.
    made_of: Vec<(String, ComesFrom)>,
    /// The engines its pipeline runs on (opened where its section was checked).
    pub(super) engines: Vec<Engine>,
}

/// What open functions handed on are made over: node instances by id, and the stored values they
/// read (node instance, input).
type MadeOver = (Vec<String>, Vec<(String, usize)>);

/// What the pipeline of a section of given node instances is compiled for, compiled anew where any
/// of it differs: its pipeline's edges and what they observe, its outputs, what ports hold
/// ([`crate::parts`]), per arriving node instance the line it takes from (another where the
/// producer there is another), its node instances as stated (their knobs as set), per input node
/// the values of its knobs, what its far runs ask of their machines, and what the open functions it
/// hands on are made over (node instances, and the values they read), whose state it keeps up, and
/// what it gives that it does not make ([`super::demand`]), by its source and which of what that
/// hands on, and whether it runs nothing: read again, what it kept starts over.
#[derive(Clone)]
pub(crate) struct Compiled {
    edges: Vec<EdgeSpec>,
    outputs: Vec<(String, End)>,
    held: Vec<(String, crate::parts::Held)>,
    arriving: Vec<(String, Arc<Shared>)>,
    instances: Vec<InstanceSpec>,
    halves: Vec<(String, crate::pipeline::Half)>,
    knobs: Vec<Vec<f64>>,
    far: Vec<crate::far::Run>,
    handed: BTreeSet<MadeOver>,
    unmade: BTreeSet<(String, usize)>,
    idle: bool,
}

impl Compiled {
    /// Whether it holds function `function` of node instance `instance`, one of its own.
    fn runs(&self, instance: &str, function: &str) -> bool {
        self.halves.iter().find(|h| h.0 == instance).is_none_or(|h| h.1.functions.contains(&function))
    }

    fn of(pipeline: &BuiltPipeline, arrivals: &[Arrival], gates: &[Gate], inputs: &[crate::input::Input], (sources, idle): (&[Given], bool)) -> Compiled {
        let has = |instance: &str| pipeline.instances.iter().any(|n| n.id == instance);
        Compiled {
            edges: pipeline.edges.clone(),
            outputs: pipeline.outputs.clone(),
            held: pipeline.held.clone(),
            arriving: arrivals.iter().map(|a| (a.instance.clone(), a.shared.clone())).collect(),
            instances: pipeline.instances.clone(),
            halves: pipeline.halves.clone(),
            knobs: inputs.iter().filter(|i| has(&i.instance)).map(|i| i.knob_values()).collect(),
            far: gates.iter().filter(|g| has(&g.instance)).filter_map(Gate::far).cloned().collect(),
            handed: sources.iter().flat_map(|s| &s.gifts).filter_map(|g| match g {
                Gift::Open(instances, values, _) => Some((instances.clone(), values.clone())),
                Gift::Stored(_) => None,
            }).collect(),
            unmade: sources.iter().flat_map(|s| {
                let unmade = s.made.iter().enumerate().filter(|(_, made)| !**made);
                unmade.map(|(k, _)| (s.instance.clone(), k))
            }).collect(),
            idle,
        }
    }
}

impl PartialEq for Compiled {
    fn eq(&self, other: &Compiled) -> bool {
        self.edges == other.edges
            && self.outputs == other.outputs
            && self.held == other.held
            && self.instances == other.instances
            && self.knobs == other.knobs
            && self.handed == other.handed
            && self.unmade == other.unmade
            && self.idle == other.idle
            && self.arriving.len() == other.arriving.len()
            && self.arriving.iter().zip(&other.arriving).all(|((a, s), (b, t))| a == b && Arc::ptr_eq(s, t))
            && self.far.len() == other.far.len()
            && self.far.iter().zip(&other.far).all(|(a, b)| a.asks_alike(b))
    }
}

/// A producer's section in a pipeline compiled anew ([`Producer::remake`]), ready to take over from
/// what runs.
pub(super) struct Remade {
    /// Its edges, each with its index in the pipeline split, and its sources, read by the sections
    /// that read them now.
    edges: Vec<(usize, EdgeShown)>,
    sources: Vec<Given>,
    /// What arrives there is made of now, by arriving node instance.
    made_of: Vec<(String, ComesFrom)>,
    /// Its node instances now, and what follows from them ([`Producer`], [`SectionPipeline`]).
    pub(super) instances: Arc<BTreeSet<String>>,
    called: HashSet<String>,
    inside: Vec<String>,
    runs: Runs,
    /// Its pipeline, where the one that runs is not what the section makes.
    pub(super) anew: Option<Anew>,
}

/// A producer's pipeline compiled anew.
pub(super) struct Anew {
    pub(super) compiled: CompiledPipeline,
    /// How it takes over what the producer runs, once made ready ([`CompiledPipeline::ready`]).
    pub(super) map: Option<Mapping>,
    /// What it takes over of others.
    pub(super) brought: Brought,
    /// What it was compiled for.
    seen: Arc<Compiled>,
    /// The sources whose values hold other sections than before.
    changed: HashSet<String>,
}

/// A running producer, as a pipeline compiled beside it goes on from it ([`Producer::runs_on`]).
pub(crate) struct RunsOn {
    /// Its node instances, and the engines its pipeline runs on.
    pub(crate) instances: Arc<BTreeSet<String>>,
    pub(crate) engines: Vec<Engine>,
    pub(super) links: Arc<crate::gate::Links>,
    /// What its pipeline was compiled for; none where it runs nothing.
    compiled: Option<Arc<Compiled>>,
}

impl RunsOn {
    /// [`Producer::goes_on_as_it_is`].
    pub(super) fn goes_on_as_it_is(&self, part: &Section, gates: &[Gate], inputs: &[crate::input::Input]) -> bool {
        self.compiled.as_ref().is_none_or(|c| part.made_for(gates, inputs) == **c)
    }
}

/// A section's pipeline made, none of it run.
pub(super) struct Made {
    engines: Vec<Engine>,
    pub(super) compiled: CompiledPipeline,
    links: Arc<crate::gate::Links>,
}

impl Section {
    /// What its pipeline is compiled for.
    fn made_for(&self, gates: &[Gate], inputs: &[crate::input::Input]) -> Compiled {
        Compiled::of(&self.pipeline, &self.arrivals, gates, inputs, (&self.sources, self.idle))
    }

    /// Makes its pipeline, once: its gates' links join `links`. A crash in it is a refusal.
    pub(super) fn make(&mut self, lib: &Library, gates: &[Gate], inputs: &[crate::input::Input], links: &Arc<crate::gate::Links>) -> Result<(), Vec<Invalid>> {
        if self.made.is_some() {
            return Ok(());
        }
        let Checked { engines, make } = self.checked.take().expect("checked in the gathering");
        let given = (&self.arrivals[..], gates, inputs);
        let mut compiled = contained_compiler(|| crate::gate::opening_into(links, || make(&self.pipeline, lib, given)))?;
        compiled.hold_said(&self.pipeline);
        compiled.begin_labels(&self.asking);
        self.made = Some(Made { engines, compiled, links: links.clone() });
        Ok(())
    }

    /// The engines its pipeline runs on.
    pub(super) fn engines(&self) -> Option<Vec<Engine>> {
        let made = self.made.as_ref().map(|m| &m.engines);
        made.or(self.checked.as_ref().map(|c| &c.engines)).cloned()
    }
}

/// The lines a pipeline's sections run on: those of a running pipeline's producers and of the
/// caller's section as their producer, for a compiled pipeline compiled anew from the same pipeline
/// (other observations) to go on with them, and the scheduler of them all.
pub(crate) struct Lines {
    pub(super) parts: Vec<(Arc<BTreeSet<String>>, Arc<Shared>)>,
    pub(super) callers: Option<Arc<Shared>>,
    pub(super) scheduler: Arc<Scheduler>,
}

impl Lines {
    /// Whether they are `now`'s: what was split on them can go on with what runs on those.
    pub(crate) fn are(&self, now: &Lines) -> bool {
        let same = |a: &Arc<Shared>, b: &Arc<Shared>| Arc::ptr_eq(a, b);
        let callers = match (&self.callers, &now.callers) {
            (Some(a), Some(b)) => same(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        let has = |(_, a): &(_, Arc<Shared>)| now.parts.iter().any(|(_, b)| same(a, b));
        callers && self.parts.len() == now.parts.len() && self.parts.iter().all(has)
    }

    /// Those `producers` and `gives` run on, and those to come, on `scheduler`.
    pub(crate) fn of(producers: &[Producer], gives: Option<&Gives>, scheduler: Arc<Scheduler>) -> Lines {
        let parts = producers.iter().map(|p| (p.instances.clone(), p.shared.clone())).collect();
        Lines { parts, callers: gives.map(|g| g.shared.clone()), scheduler }
    }

    pub(crate) fn scheduler(&self) -> &Arc<Scheduler> {
        &self.scheduler
    }

    /// Per section of a pipeline compiled to go on with them, `held` its node instances, the one
    /// whose line it goes on with: that of the same node instances, else, of those no other section
    /// goes on with, the one with the most of its own (`own`: not the input nodes, which several
    /// may hold). Every node instance goes on from the section it was of all the same, whichever
    /// section that is ([`Split::remake`]).
    ///
    /// [`Split::remake`]: super::Split::remake
    pub(super) fn goes_on(&self, held: &[Arc<BTreeSet<String>>], own: impl Fn(&str) -> bool) -> Vec<Option<usize>> {
        let mut of: Vec<Option<usize>> = held.iter().map(|instances| self.parts.iter().position(|p| p.0 == *instances)).collect();
        for k in 0..held.len() {
            if of[k].is_none() {
                let shared = |i: usize| held[k].iter().filter(|n| own(n) && self.parts[i].0.contains(*n)).count();
                let free = (0..self.parts.len()).filter(|i| !of.contains(&Some(*i))).map(|i| (shared(i), std::cmp::Reverse(i)));
                of[k] = free.filter(|s| s.0 > 0).max().map(|s| s.1.0);
            }
        }
        of
    }

    /// The lines with, in place of far runs, the node instances standing in for them.
    pub(crate) fn standing(mut self, instead: &Instead) -> Lines {
        self.parts.iter_mut().for_each(|(instances, _)| *instances = standing(instances, instead));
        self
    }
}

/// Whether every one of `producers` runs nothing until something changes for it: each waits
/// (for room, a value, a reader's run, a failure taken), seen at one moment.
pub(crate) fn settled(producers: &[Producer]) -> bool {
    producers.first().is_none_or(|p| p.shared.scheduler.settled(tasks(producers)))
}

/// The tasks of `producers`, all of one scheduler.
pub(crate) fn tasks(producers: &[Producer]) -> impl Iterator<Item = &Task> {
    producers.iter().map(|p| &p.shared.task)
}

/// Whether what a pipeline took last of `feeds`, some of `producers` making it, is made of
/// everything given them so far, none of them running: each value it holds is no older than the
/// first its maker made of the news it took last ([`Line::newest`]), that maker has taken all it
/// was given, and so of whatever the maker holds. So too of what is said back for a node instance:
/// who says it holds what it is said by.
pub(crate) fn hold_all(feeds: &[Feed], producers: &[Producer]) -> bool {
    let of = |f: &Feed| producers.iter().find(|p| Arc::ptr_eq(&p.shared, &f.0));
    let says = |p: &&Producer| p.shared.lock().says;
    if feeds.iter().chain(producers.iter().filter(says).flat_map(|p| &p.feeds)).any(|f| f.any(Queue::own_waits)) {
        return false;
    }
    let mut todo: Vec<&Feed> = feeds.iter().chain(producers.iter().filter(says).flat_map(|p| &p.feeds)).collect();
    let mut seen: Vec<&Arc<Shared>> = vec![];
    if producers.iter().filter(says).any(|p| !p.took_all()) {
        return false;
    }
    while let Some(f) = todo.pop() {
        let Some(gave) = f.holds_newest() else { return false };
        let Some(p) = of(f).filter(|p| p.is_task() && !seen.iter().any(|s| Arc::ptr_eq(s, &f.0))) else { continue };
        seen.push(&f.0);
        if !p.took_all() || !gave && !p.stands_on_arrival() {
            return false;
        }
        todo.extend(&p.feeds);
    }
    true
}

/// A pipeline about to settle: each of `producers` that never ran and reads another that never did
/// starts no run until that one gave ([`release_first`]). It would run on nothing at once, and with
/// what it made so waiting for its reader make no other: every value its reader takes would be of
/// the values before.
pub(crate) fn hold_first(producers: &[Producer]) {
    let new: Vec<&Producer> = producers.iter().filter(|p| p.is_task() && p.shared.lock().begun == 0).collect();
    for p in &new {
        let reads = |f: &&Feed| !f.runs_nobody() && !Arc::ptr_eq(&f.0, &p.shared) && new.iter().any(|q| Arc::ptr_eq(&q.shared, &f.0));
        if p.feeds.iter().any(|f| reads(&f)) {
            p.shared.lock().waits_first = true;
        }
    }
}

/// `producers` running nothing until something changes, those held ([`hold_first`]) go on that wait
/// for no other held, but on a ring for each other: what reads those waits still, for what they
/// give. Whether any was held.
pub(crate) fn release_first(producers: &[Producer]) -> bool {
    let held: Vec<&Producer> = producers.iter().filter(|p| p.shared.lock().waits_first).collect();
    let at = |f: &Feed| held.iter().position(|p| Arc::ptr_eq(&p.shared, &f.0));
    // Those held it waits for, at any depth.
    let awaited = |k: usize| {
        let (mut all, mut todo) = (BTreeSet::new(), vec![k]);
        while let Some(i) = todo.pop() {
            todo.extend(held[i].feeds.iter().filter(|f| !f.runs_nobody()).filter_map(at).filter(|&j| all.insert(j)));
        }
        all
    };
    let awaited: Vec<BTreeSet<usize>> = (0..held.len()).map(awaited).collect();
    for k in (0..held.len()).filter(|k| awaited[*k].iter().all(|j| awaited[*j].contains(k))) {
        let mut line = held[k].shared.lock();
        line.waits_first = false;
        held[k].shared.rouse(&line);
    }
    !held.is_empty()
}

/// Deterministic, runs each of `producers` once at most ([`Scheduler::round`]).
pub(crate) fn round(producers: &[Producer]) {
    if let Some(p) = producers.first() {
        p.shared.scheduler.round(producers.iter().map(|p| &*p.shared as &dyn Work).collect());
    }
}

/// Marks every queue of the lines of `producers` and of the caller's section (`gives`) read or not
/// ([`Queue::unread`](super::queue::Queue::unread)): read is what the caller's pipeline takes
/// (`callers`) and what a producer takes, one of whose own queues is read. What only sections
/// nobody reads take, a ring of them too, is unread, and those sections run nothing. Changes given
/// meanwhile join what waits, none lost to a section read again; of any other type the newest
/// waits. Of a value not made whole meanwhile none waits, and the section starts over
/// ([`super::demand`]).
///
/// Every queue is made by now: each producer is woken from now on by what is asked of it.
pub(crate) fn mark_read(callers: &[Feed], producers: &[Producer], gives: Option<&Gives>) {
    // One saying what a node instance wants is woken by all it reads.
    for p in producers.iter().filter(|p| p.feeds.iter().any(Feed::is_own)) {
        p.feeds.iter().for_each(|f| f.0.read_by(&p.shared));
    }
    let mut read: Vec<&Feed> = vec![];
    // A section saying what a node instance of another section wants runs for that one's runs: read
    // where it is.
    let (mut asking, mut todo): (Vec<&Feed>, Vec<&Feed>) = callers.iter().partition(|f| f.runs_nobody());
    asking.extend(producers.iter().flat_map(|p| &p.feeds).filter(|f| f.is_own()));
    loop {
        let Some(feed) = todo.pop() else {
            let is_read = |f: &Feed| read.iter().any(|r| Arc::ptr_eq(&r.0, &f.0)) || gives.is_some_and(|g| Arc::ptr_eq(&g.shared, &f.0));
            let of = |f: &Feed| producers.iter().filter(|p| Arc::ptr_eq(&p.shared, &f.0)).flat_map(|p| &p.feeds).any(|o| o.is_own() && is_read(o));
            (todo, asking) = std::mem::take(&mut asking).into_iter().partition(|f| is_read(f) || of(f));
            if todo.is_empty() {
                break;
            }
            continue;
        };
        if !read.iter().any(|r| Arc::ptr_eq(&r.0, &feed.0)) {
            let feeds = producers.iter().filter(|p| Arc::ptr_eq(&p.shared, &feed.0)).flat_map(|p| &p.feeds);
            let (asks, wants): (Vec<&Feed>, Vec<&Feed>) = feeds.partition(|f| f.runs_nobody());
            asking.extend(asks);
            todo.extend(wants);
        }
        read.push(feed);
    }
    let is_read = |f: &Feed| read.iter().any(|r| Arc::ptr_eq(&r.0, &f.0)) || gives.is_some_and(|g| Arc::ptr_eq(&g.shared, &f.0));
    for p in producers {
        let says = p.feeds.iter().any(|o| o.is_own() && is_read(o));
        let mut line = p.shared.lock();
        line.says = says;
        if says {
            p.shared.rouse(&line);
        }
    }
    for shared in producers.iter().map(|p| &p.shared).chain(gives.map(|g| &g.shared)) {
        for (key, queue) in &mut shared.lock().queues {
            queue.unread = !read.iter().any(|f| Arc::ptr_eq(&f.0, shared) && f.1.contains(key));
        }
    }
}

/// A value set at an input node of a producer's section: `words` as it takes them
/// ([`Producer::takes`]). Changes join those set since its last run began, as its run takes them,
/// but where they are given whole in place of those.
pub(crate) struct Sets {
    pub(crate) instance: String,
    pub(crate) words: Arc<[u32]>,
    pub(crate) whole: Option<GivenWhole>,
    /// That of what entered so far.
    pub(crate) label: Labelled,
}

/// Of an input node the caller is the producer of: its type's port, its value now and its knobs,
/// which make every value given there ([`crate::input::prepared`]).
pub(super) type FedInput = (Port, Vec<u32>, Vec<(crate::InputKnob, f64)>);

/// What a value given an input node is to the section holding it ([`Producer::news`]).
#[derive(Clone, Copy, PartialEq)]
enum News {
    Value,
    /// The value it was given last, labelled otherwise.
    Label,
    Nothing,
}

/// Why the next run of the section of `line` takes nothing set at its input node `instance`, if so.
fn settable(line: &Line, instance: &str) -> Result<(), String> {
    match &line.failed {
        Some(f) => Err(f.to_string()),
        None if !line.has_pipeline => Err(Stopped::Ended.said(instance)),
        None => Ok(()),
    }
}

impl Producer {
    /// Whether `instance` is one of its node instances or input nodes.
    pub(crate) fn has(&self, instance: &str) -> bool {
        self.instances.contains(instance) || self.inputs.iter().any(|(n, _)| n == instance)
    }

    /// Whether it runs function `function` of node instance `instance`.
    pub(crate) fn runs(&self, instance: &str, function: &str) -> bool {
        self.compiled.instances.iter().any(|n| n.id == instance && !n.node.is_empty()) && self.compiled.runs(instance, function)
    }

    /// Whether it holds functions of node instance `instance` and is not the section the node
    /// instance is of ([`Producer::has`]): the node instance's others run apart from them, in that
    /// section ([`crate::pipeline::Half`]).
    pub(crate) fn holds_functions(&self, instance: &str) -> bool {
        !self.has(instance) && self.compiled.instances.iter().any(|n| n.id == instance && !n.node.is_empty())
    }

    /// Per source node instance, the values every section reading it took so far; of one read in
    /// lockstep within it, one a run ([`Taken`]).
    pub(crate) fn arrived(&self) -> Vec<(String, Taken)> {
        let took = {
            let line = self.shared.lock();
            (line.queues.values().all(|q| q.unread), line.begun)
        };
        let inside = self.inside.iter().map(|n| (n.clone(), took));
        self.shared.arrived().into_iter().chain(inside).collect()
    }

    /// The far machine lost that it failed by, or that one of its far runs is known to have lost,
    /// where that names a fallback.
    pub(crate) fn lost(&self) -> Option<Lost> {
        let failed = self.shared.lock().lost().cloned();
        failed.or_else(|| self.far_runs().find_map(crate::far::Run::lost))
    }

    /// Given what the caller set at one of its input nodes, as a producer begun since: whole, then
    /// its fields. Changes are not: what they changed is given whole
    /// ([`CompiledPipeline::restarted`]).
    /// `label`: that of all of it.
    pub(crate) fn given_before(&mut self, set: &InputSet, label: &Labelled) {
        if self.ports.get(&set.name).is_none_or(|p| p.changes.is_some()) {
            return;
        }
        if let Some((element, words)) = &set.words
            && let Ok(words) = self.takes(&set.name, element, &words.one())
        {
            let _ = self.set_inputs(vec![Sets { instance: set.name.clone(), words, whole: Some(GivenWhole::Replaces), label: label.clone() }]);
        }
        for (field, value) in &set.fields {
            let _ = self.set_input_field(&set.name, field, *value, label.clone());
        }
    }

    /// Whether `instance` is one of its sources other sections read.
    pub(crate) fn gives(&self, instance: &str) -> bool {
        self.sources.iter().any(|s| s.instance == instance)
    }

    /// Whether it may run for another than one of the sections reading it: several do, a node
    /// instance of it hears what is asked of it ([`crate::asking`]), it says what a node instance
    /// of another wants ([`super::queue::Queue::own_waits`]), one asks for calls, or the caller sets
    /// its values.
    pub(crate) fn outruns_a_reader(&self) -> bool {
        !self.is_task() || self.hears || self.takes_timer || self.shared.lock().readers() > 1 || self.feeds.iter().any(|f| f.is_own())
    }

    /// Whether the scheduler runs it: not a section made only of input nodes.
    pub(crate) fn is_task(&self) -> bool {
        self.fed.is_empty()
    }

    /// Changes a knob of one of its node instances, between two of its runs; the input nodes whose
    /// readers' state started over ([`CompiledPipeline::restarted`]).
    pub(crate) fn set_knob(&mut self, instance: &str, knob: &str, value: f64) -> Result<Vec<String>, String> {
        // Made only of input nodes: the fields of their values are set as such, before this.
        if !self.is_task() {
            return Err(format!("`{instance}` has no knob `{knob}`"));
        }
        let restarted = self.change(instance, |p| p.set_knob(instance, knob, value).map(|()| p.restarted()))?;
        // As the pipeline states it with the knobs set ([`crate::compile`]'s stages).
        if let Some(n) = Arc::make_mut(&mut self.compiled).instances.iter_mut().find(|n| n.id == instance) {
            n.knobs.retain(|(k, _)| k != knob);
            n.knobs.push((knob.into(), value));
        }
        Ok(restarted)
    }

    /// Starts one of its node instances over ([`CompiledPipeline::start_over`]), between two of its
    /// runs; the input nodes whose readers' state did.
    pub(crate) fn start_over(&self, instance: &str) -> Result<Vec<String>, String> {
        if !self.is_task() {
            return Err(crate::compile::holds_no_state(instance));
        }
        self.change(instance, |p| p.start_over(instance).map(|()| p.restarted()))
    }

    /// The input nodes filling state it started over as a value arrived, since last asked.
    pub(crate) fn take_restarted(&self) -> Vec<String> {
        std::mem::take(&mut self.shared.lock().restarted)
    }

    /// Whether it names one that is any of `of` ([`Producer::take_restarted`]).
    pub(crate) fn has_restarted(&self, of: impl Fn(&str) -> bool) -> bool {
        self.shared.lock().restarted.iter().any(|input| of(input))
    }

    /// Refuses a knob of another pipeline's node instance with a value its code calling open
    /// functions over that node instance as they arrived does not build with
    /// ([`CompiledPipeline::try_knob`]), between two of its runs.
    pub(crate) fn try_knob(&self, instance: &str, knob: &str, value: f64) -> Result<(), String> {
        match self.called.contains(instance) {
            true => self.shared.change(|r| r.compiled.try_knob(instance, knob, value)).unwrap_or_else(|e| Err(e.said(instance))),
            false => Ok(()),
        }
    }

    /// The code a knob of `instance` has its pipeline build ([`CompiledPipeline::code_needed`]),
    /// asked between two of its runs; none where it failed.
    pub(crate) fn code_needed(&self, instance: &str, knob: &str, value: f64, anew: bool) -> Vec<crate::compile::Wanted> {
        if !self.called.contains(instance) && !self.has(instance) && !self.holds_functions(instance) {
            return vec![];
        }
        self.shared.change(|r| r.compiled.code_needed(instance, knob, value, anew)).unwrap_or_default()
    }

    /// What `said` gives of the knobs of its node instance `id` ([`CompiledPipeline::of_knobs`]),
    /// asked between two of its runs; none where it has no such node instance, or failed.
    pub(crate) fn of_knobs<T>(&self, id: &str, said: fn(&crate::Knobs) -> Vec<T>) -> Vec<T> {
        if !self.has(id) {
            return vec![];
        }
        self.shared.change(|r| r.compiled.of_knobs(id, said)).unwrap_or_default()
    }

    /// Of `made`, its pipeline takes what was built ahead for it
    /// ([`CompiledPipeline::take_built`]).
    pub(crate) fn take_built(&self, made: &mut Vec<crate::compile::Ahead>) {
        if !made.is_empty() {
            // One that failed takes none, and says so where the knob is set.
            _ = self.shared.change(|r| r.compiled.take_built(made));
        }
    }

    /// `words`, a value of `element`, as its input node `instance` takes it, or why it is none.
    pub(crate) fn takes(&self, instance: &str, element: &InputElement, words: &Arc<[u32]>) -> Result<Arc<[u32]>, String> {
        let (port, held) = self.input(instance)?;
        crate::input::taken(port, held, instance, element, words)
    }

    /// The port of its input node `instance`, if it has one.
    pub(crate) fn port_of_input(&self, instance: &str) -> Option<&Port> {
        self.input(instance).ok().map(|i| i.0)
    }

    /// The port of its input node `instance` and what it holds.
    fn input(&self, instance: &str) -> Result<(&Port, &InputElement), String> {
        let held = self.inputs.iter().find(|(n, _)| n == instance).map(|(_, e)| e);
        self.ports.get(instance).zip(held).ok_or(format!("no input node `{instance}`"))
    }

    /// What `words` given its input node `instance` are to it, `label` their label, from then on
    /// what it was given last: a value equal to that, or changes holding none, is nothing new,
    /// whoever gives it. `whole`: it is all its readers hold, so it is new whatever it is.
    fn news(&mut self, instance: &str, words: &Arc<[u32]>, whole: bool, label: &Labelled) -> News {
        let changes = self.ports.get(instance).is_some_and(|p| p.changes.is_some());
        let last = self.last.insert(instance.into(), (words.clone(), label.clone()));
        let same = !whole && if changes { words.is_empty() } else { last.as_ref().is_some_and(|l| l.0 == *words) };
        match last {
            _ if !same => News::Value,
            Some((_, was)) if was == *label => News::Nothing,
            None if !label.is_asked() => News::Nothing,
            _ => News::Label,
        }
    }

    /// Sets input nodes of its as `sets` say from its next run on, never waiting for a run under
    /// way: one run takes them all, and so does a section reading them asynchronously. What is
    /// nothing new makes no run.
    pub(crate) fn set_inputs(&mut self, sets: Vec<Sets>) -> Result<(), String> {
        let Some(first) = sets.first() else { return Ok(()) };
        if !self.is_task() {
            return self.give(sets);
        }
        for s in &sets {
            self.input(&s.instance)?;
        }
        settable(&self.shared.lock(), &first.instance)?;
        let sets: Vec<Sets> = sets.into_iter().filter(|s| self.news(&s.instance, &s.words, s.whole.is_some(), &s.label) != News::Nothing).collect();
        if sets.is_empty() {
            return Ok(());
        }
        let mut line = self.shared.lock();
        for Sets { instance, words, whole, label } in sets {
            let (port, element) = self.input(&instance).expect("looked up before");
            crate::input::set_whole(&mut line.set, &instance, element, words, (whole != Some(GivenWhole::Replaces)).then_some(port));
            if let Some(whole) = whole {
                line.set_whole(&instance, whole);
            }
            if label.is_asked() {
                line.entered.insert(instance, label);
            }
        }
        self.shared.rouse(&line);
        Ok(())
    }

    /// The port of its input node `instance`, of a type of changes, where changes set there wait
    /// for a run to take them.
    pub(crate) fn waiting(&self, instance: &str) -> Option<Port> {
        let fed = self.fed.get(instance).map(|f| &f.0);
        let port = fed.or_else(|| self.ports.get(instance)).filter(|p| p.changes.is_some())?;
        let line = self.shared.lock();
        let waits = match fed {
            Some(_) => line.queues.iter().any(|((from, _), q)| from == instance && !q.values.is_empty()),
            None => line.set.iter().any(|i| i.name == instance),
        };
        waits.then(|| port.clone())
    }

    /// `set` joins what the caller set for its next run ([`Line::set`]), with the label its input
    /// node `instance` has from then on.
    fn set(&self, instance: &str, label: Labelled, set: impl FnOnce(&mut Line)) -> Result<(), String> {
        let mut line = self.shared.lock();
        settable(&line, instance)?;
        set(&mut line);
        if label.is_asked() {
            line.entered.insert(instance.into(), label);
        }
        self.shared.rouse(&line);
        Ok(())
    }

    /// Values the caller set at input nodes of a section made only of input nodes, each with the
    /// label of what entered so far: each that is new ([`Producer::news`]) joins the values waiting
    /// for each section reading it, the caller never waiting; where as many as may wait are
    /// waiting, it replaces the oldest, counted (as any section's are). A section reading several
    /// takes them together. One that is not joins those waiting for a section owed it alone
    /// ([`Queue::owe`]), under the number it had.
    pub(super) fn give(&mut self, sets: Vec<Sets>) -> Result<(), String> {
        for Sets { instance, words, .. } in &sets {
            let stored = self.fed[instance].0.stored.expect("an input's type is stored");
            if !words.len().is_multiple_of(stored.words) {
                return Err(format!("{} words are not whole elements of {} words", words.len(), stored.words));
            }
        }
        let mut given = vec![];
        for Sets { instance, words, whole, label } in sets {
            let (port, now, knobs) = self.fed.get_mut(&instance).expect("an input fed by the caller");
            *now = crate::input::prepared(port, knobs, words.to_vec());
            let words: Arc<[u32]> = now.clone().into();
            given.push((self.news(&instance, &words, whole.is_some(), &label), instance, words, label));
        }
        let mut line = self.shared.lock();
        if let Some(f) = &line.failed {
            return Err(f.to_string());
        }
        for (news, instance, words, label) in given {
            let number = line.number(&instance, news != News::Value);
            if news == News::Value {
                line.begins(&instance, number, 0);
            }
            let mark = Mark { labels: label.is_asked().then(|| Arc::from([label])), number: (number, number), ..Mark::default() };
            for r in self.sources.iter().filter(|s| s.instance == instance).flat_map(|s| &s.readers) {
                let queue = line.queues.get_mut(&(instance.clone(), r.clone())).expect("made with the producer");
                if news == News::Nothing && !queue.is_owed() {
                    continue;
                }
                queue.put(vec![(Crossing::Words(words.clone()), None)], mark.clone());
            }
        }
        self.shared.rouse(&line);
        drop(line);
        self.shared.joined();
        Ok(())
    }

    /// Per source node instance, the most values any section reading it lost, replaced untaken.
    pub(crate) fn replaced(&self) -> Vec<(String, u64)> {
        self.shared.per_instance(|q| Some(q.replaced), u64::max)
    }

    /// Sets a field of one of its input nodes ([`CompiledPipeline::set_input_field`]) from its next
    /// run on. `label`: that of what entered so far.
    pub(crate) fn set_input_field(&mut self, instance: &str, field: &str, value: f64, label: Labelled) -> Result<(), String> {
        if let Some((port, now, _)) = self.fed.get(instance) {
            let words = crate::input::with_fields(port, Some(now.clone()), &[(field.to_string(), value)])?.expect("fields given");
            return self.give(vec![Sets { instance: instance.into(), words: words.into(), whole: None, label }]);
        }
        // Refused here, so that its run takes it.
        let port = self.input(instance)?.0;
        let last = self.last.get(instance).filter(|_| port.changes.is_none()).map(|l| l.0.to_vec());
        let known = last.is_some();
        let words = crate::input::with_fields(port, last, &[(field.to_string(), value)])?.expect("fields given");
        settable(&self.shared.lock(), instance)?;
        if known && self.news(instance, &words.into(), false, &label) == News::Nothing {
            return Ok(());
        }
        self.set(instance, label, |line| crate::input::set_field(&mut line.set, instance, field, value))
    }

    /// Makes `change` to what its pipeline's node instances read, between two of its runs.
    fn change<T>(&self, instance: &str, change: impl FnOnce(&mut CompiledPipeline) -> Result<T, String>) -> Result<T, String> {
        let change = |r: &mut SectionPipeline| {
            r.anew = true;
            change(&mut r.compiled)
        };
        self.shared.change(change).unwrap_or_else(|e| Err(e.said(instance)))
    }

    /// The far machines' runs its pipeline holds.
    pub(crate) fn far_runs(&self) -> impl Iterator<Item = &crate::far::Run> {
        self.compiled.far.iter()
    }

    /// Whether a run of it took all it was given: values set, knobs, what is asked of it.
    fn took_all(&self) -> bool {
        let took = self.shared.compiled().as_ref().is_none_or(|r| {
            r.finished.is_none() && !(r.anew && r.runs != Runs::OnArrival) && !r.compiled.is_asked_anew() && !r.compiled.is_to_tell() && !r.compiled.own_waits()
        });
        took && self.shared.lock().set.is_empty()
    }

    /// Whether it gives nothing until something arrives: having given nothing, it was given nothing.
    fn stands_on_arrival(&self) -> bool {
        self.shared.compiled().as_ref().is_none_or(|r| r.runs == Runs::OnArrival)
    }

    /// What a pipeline compiled beside it takes of it as it is compiled.
    pub(crate) fn runs_on(&self) -> RunsOn {
        RunsOn {
            instances: self.instances.clone(),
            engines: self.engines.clone(),
            links: self.links.clone(),
            compiled: self.fed.is_empty().then(|| self.compiled.clone()),
        }
    }

    /// Whether what it runs is what `part`, which goes on from its own, makes: a section made only
    /// of input nodes runs nothing.
    pub(super) fn goes_on_as_it_is(&self, part: &Section, gates: &[Gate], inputs: &[crate::input::Input]) -> bool {
        self.runs_on().goes_on_as_it_is(part, gates, inputs)
    }

    /// `part`, which goes on from its own ([`Lines::goes_on`]), and its pipeline compiled anew from
    /// it where the one that runs was compiled for something else ([`Compiled`]): to be made ready
    /// to take over what runs (its node instances' state, slots, what it finished), then told to
    /// ([`Producer::take_over`]). `changed`: the sources whose values hold other sections than
    /// before.
    pub(super) fn remake(&self, mut part: Section, lib: &Library, gates: &[Gate], inputs: &[crate::input::Input], changed: HashSet<String>) -> Result<Remade, Vec<Invalid>> {
        let runs = part.runs(lib, gates, inputs);
        let anew = !self.goes_on_as_it_is(&part, gates, inputs);
        if anew {
            part.make(lib, gates, inputs, &self.links)?;
        }
        let seen = Arc::new(part.made_for(gates, inputs));
        let Section { edges, arrivals, sources, made, instances, inside, .. } = part;
        let called = called(&arrivals);
        let made_of = made_of(&arrivals);
        if !anew {
            let edges = edges.into_iter().zip(self.edges.iter().map(|(_, e)| e.clone())).collect();
            return Ok(Remade { edges, sources, made_of, instances, called, inside, runs, anew: None });
        }
        let compiled = made.expect("made").compiled;
        let edges = edges.into_iter().zip(compiled.edges().to_vec()).collect();
        let anew = Anew { compiled, map: None, brought: Brought::default(), seen, changed };
        Ok(Remade { edges, sources, made_of, instances, called, inside, runs, anew: Some(anew) })
    }

    /// From now on it gives what it finishes to the sections reading it in `remade`, its pipeline
    /// compiled anew, if one was, taking over what runs; what it finished and has not given yet
    /// is given to the sources still there whose values are made of the same. A crash there
    /// (what it ran before dropped) is its failure, as one in a run. The input nodes whose
    /// readers' state started over ([`CompiledPipeline::restarted`]). What it makes otherwise is
    /// made since
    /// `switch`.
    pub(super) fn take_over(&mut self, remade: Remade, switch: u64) -> Vec<String> {
        let mut restarted = vec![];
        let Remade { edges, sources, made_of, instances, called, inside, runs, anew } = remade;
        let read = |sources: &[Given]| sources.iter().map(|s| (s.instance.clone(), s.readers.clone(), s.made_of.clone(), s.round)).collect::<Vec<_>>();
        if let Some(Anew { compiled, map, brought, seen, changed }) = anew {
            self.feeds = compiled.feeds().to_vec();
            self.hears = compiled.hears_any();
            self.takes_timer = compiled.takes_timer();
            self.last.clear();
            self.state_inputs = compiled.state_inputs();
            let map = map.expect("made ready");
            let other = seen.instances != self.compiled.instances || seen.knobs != self.compiled.knobs || self.compiled.idle && !seen.idle;
            let since = |r: &SectionPipeline| sources.iter().map(|s| r.compiled.known().since(&s.of)).collect::<Vec<_>>();
            let named = self.shared.change(|r| {
                let was = since(r);
                r.sources = sources.clone();
                r.finished.iter_mut().for_each(|f| f.retain(|(instance, ..)| !changed.contains(instance)));
                r.runs = runs;
                if runs != Runs::Always {
                    seen.arriving.iter().for_each(|(_, from)| from.read_by(&self.shared));
                }
                r.compiled.become_anew(compiled, &map, &brought, switch);
                // Compiled for something else alone (an edge observed), it makes what it made.
                r.anew |= other || since(r) != was;
                r.compiled.heard_by(crate::asking::Hearer::Section(Arc::downgrade(&self.shared) as _));
                r.compiled.restarted()
            });
            restarted = named.unwrap_or_default();
            self.compiled = seen;
        } else if self.fed.is_empty() && (read(&sources) != read(&self.sources) || !filled_alike(&made_of, &self.made_of)) {
            let _ = self.shared.change(|r| {
                r.sources = sources.clone();
                r.compiled.arrives_from(&made_of);
            });
        }
        (self.edges, self.sources, self.made_of) = (edges, sources, made_of);
        (self.instances, self.called, self.inside) = (instances, called, inside);
        restarted
    }

    /// Its input nodes hold what the pipeline states, labelled as `asking` says; what is given
    /// again comes after.
    fn begin_anew(&mut self, asking: &Asking) -> Result<(), String> {
        for (input, port) in &self.ports {
            let value = self.stated.get(input).cloned().unwrap_or_else(|| crate::input::empty(port).into());
            if let Some(fed) = self.fed.get_mut(input) {
                fed.1 = value.to_vec();
            }
            self.last.insert(input.clone(), (value, asking.start(input)));
        }
        self.give_stated(asking)
    }

    /// Of a section made only of input nodes: the values the pipeline states are the first given.
    fn give_stated(&mut self, asking: &Asking) -> Result<(), String> {
        let own = self.stated.iter().filter(|(input, _)| self.fed.contains_key(*input));
        let given = own.map(|(input, words)| Sets { instance: input.clone(), words: words.clone(), whole: None, label: asking.start(input) });
        let given: Vec<_> = given.collect();
        if given.is_empty() { Ok(()) } else { self.give(given) }
    }

    /// Its input nodes as `inputs` now hold; one of them the caller is the producer of, whose
    /// value holds other sections than before, has the value the text gives, labelled as `asking`
    /// says.
    pub(super) fn hold(&mut self, inputs: &[crate::input::Input], asking: &Asking) {
        let own = || inputs.iter().filter(|i| self.instances.contains(&i.instance));
        self.inputs = own().map(|i| (i.instance.clone(), i.element().clone())).collect();
        self.ports = own().map(|i| (i.instance.clone(), i.port().clone())).collect();
        self.stated = stated(inputs, &self.instances);
        let mut given = vec![];
        for i in own() {
            self.fed.get_mut(&i.instance).into_iter().for_each(|f| f.2 = i.knobs().to_vec());
            if let Some((port, now, _)) = self.fed.get_mut(&i.instance).filter(|f| f.0.ty != i.port().ty) {
                self.last.remove(&i.instance);
                *port = i.port().clone();
                *now = i.given().cloned().unwrap_or_else(|| crate::input::empty(i.port()));
                given.extend(i.given().map(|w| (i.instance.clone(), w.clone())));
            }
        }
        if !given.is_empty() {
            // One that failed says so to whoever reads it.
            let _ = self.give(given.into_iter().map(|(instance, words)| Sets { label: asking.start(&instance), instance, words: words.into(), whole: None }).collect());
        }
        self.give_new_readers();
    }

    /// Of a section made only of input nodes, which goes on where one reading it comes (back): what
    /// each holds, once anything was given there, is that one's first value, under the number and
    /// label it had. Changes are not: what they changed is given whole
    /// ([`CompiledPipeline::restarted`]).
    fn give_new_readers(&self) {
        let mut line = self.shared.lock();
        for (instance, (port, now, _)) in &self.fed {
            if port.changes.is_some() || !line.gave(instance) {
                continue;
            }
            let number = line.number(instance, true);
            let label = self.last.get(instance).map(|l| l.1.clone()).filter(Labelled::is_asked);
            let mark = Mark { labels: label.map(|l| Arc::from([l])), number: (number, number), ..Mark::default() };
            let words: Arc<[u32]> = now.clone().into();
            for (_, queue) in line.queues.iter_mut().filter(|((from, _), q)| from == instance && q.is_new()) {
                queue.put(vec![(Crossing::Words(words.clone()), None)], mark.clone());
            }
        }
        self.shared.rouse(&line);
        drop(line);
        self.shared.joined();
    }

    /// The labels of its outputs stating they are labelled, as of its last run.
    pub(crate) fn labels(&self) -> Vec<OutputLabel> {
        self.shared.lock().labels.clone()
    }

    /// Its pipeline is told what is labelled ([`crate::compile::Labels::told`]), between two runs.
    pub(crate) fn tell_labels(&self, asking: &Arc<Asking>, entered: &HashMap<String, Labelled>, lacking: &[String]) {
        if self.is_task() {
            let _ = self.shared.change(|r| {
                r.anew = true;
                r.compiled.told_labels(asking, entered, lacking);
            });
        }
    }
}

/// Why no change was made to a producer's pipeline, as a refusal.
pub(super) fn refused(e: Stopped) -> Vec<Invalid> {
    vec![match e {
        Stopped::Failed(f) => Invalid::new(Why::Failed, &f.at, &f.reason),
        Stopped::Ended => Invalid::new(Why::Failed, "a producer", "its thread ended"),
    }]
}

/// The node instances of other compiled pipelines the open functions of `arrivals` are made over.
fn called(arrivals: &[Arrival]) -> HashSet<String> {
    arrivals.iter().flat_map(|a| a.opened.iter().flatten().flat_map(|c| &c.instances)).map(|c| c.origin.clone()).collect()
}

/// The values the pipeline states at those of `inputs` among `instances`, by name.
fn stated(inputs: &[crate::input::Input], instances: &BTreeSet<String>) -> HashMap<String, Arc<[u32]>> {
    let own = inputs.iter().filter(|i| instances.contains(&i.instance));
    own.filter_map(|i| Some((i.instance.clone(), i.given()?.clone().into()))).collect()
}

/// Whether the same input nodes fill what arrives in `a` and `b`, by the same way.
fn filled_alike(a: &[(String, ComesFrom)], b: &[(String, ComesFrom)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|((m, a), (n, b))| m == n && a.fills == b.fills && a.again == b.again && a.way == b.way && a.constants == b.constants)
}

/// What each of `arrivals` is made of, by its node instance.
fn made_of(arrivals: &[Arrival]) -> Vec<(String, ComesFrom)> {
    arrivals.iter().map(|a| (a.instance.clone(), a.of.clone())).collect()
}

/// `make`, a crash in it a refusal of the compiler's.
fn contained_compiler<T>(make: impl FnOnce() -> Result<T, Vec<Invalid>>) -> Result<T, Vec<Invalid>> {
    let made = catch_unwind(AssertUnwindSafe(make));
    made.unwrap_or_else(|panic| Err(vec![Invalid::new(Why::Failed, "the compiler", format!("panicked: {}", panic_text(&*panic)))]))
}

impl Drop for Producer {
    /// Its section stops: a run under way ends (at once where it waits at a gate), none follows.
    fn drop(&mut self) {
        self.shared.lock().has_pipeline = false;
        self.links.close();
        let compiled = self.shared.compiled().take();
        self.shared.scheduler.forget_calls(&self.shared.task);
        drop_contained(compiled);
        // With what waits, which may hold a device: a thread that has just run the section may let
        // go of the line last, and none of its is to close a device after the pipeline is gone.
        let gone: Vec<_> = self.shared.lock().queues.values_mut().map(super::queue::Queue::lets_go).collect();
        drop(gone);
    }
}

#[cfg(test)]
impl Producer {
    /// `there` waits for every section reading it; its line, as a thread that has just run it holds
    /// it.
    pub(crate) fn held_by_a_thread(&self, there: &super::There) -> Box<dyn std::any::Any> {
        for q in self.shared.lock().queues.values_mut() {
            q.held = Some(vec![(Crossing::There(there.clone()), None)]);
            q.kept = Some((vec![(Crossing::There(there.clone()), None)], Mark::default()));
            q.put(vec![(Crossing::There(there.clone()), None)], Mark::default());
        }
        Box::new(self.shared.clone())
    }
}

/// Whether a section's `pipeline` is made only of `inputs`: the caller's values are its values.
pub(super) fn only_inputs(pipeline: &BuiltPipeline, inputs: &[crate::input::Input]) -> bool {
    pipeline.instances.iter().all(|n| inputs.iter().any(|i| i.instance == n.id))
}

/// Starts one producer: its pipeline compiled and handed to the scheduler, which runs it once a
/// section reading it runs.
pub(super) fn start(mut part: Section, lib: &Library, gates: &[Gate], inputs: &[crate::input::Input]) -> Result<Producer, Vec<Invalid>> {
    let runs = part.runs(lib, gates, inputs);
    part.make(lib, gates, inputs, &Arc::default())?;
    let made_for = Arc::new(part.made_for(gates, inputs));
    let Section { pipeline, edges, arrivals, sources, inside, shared, instances, made, asking, .. } = part;
    let Made { engines, compiled, links } = made.expect("made");
    let called = called(&arrivals);
    let arriving: HashSet<String> = arrivals.iter().map(|a| a.instance.clone()).collect();
    // Made only of input nodes: nothing to run, the caller's values are its values.
    let fed = match only_inputs(&pipeline, inputs) {
        true => inputs
            .iter()
            .filter(|i| instances.contains(&i.instance))
            .map(|i| (i.instance.clone(), (i.port().clone(), i.given().cloned().unwrap_or_else(|| crate::input::empty(i.port())), i.knobs().to_vec())))
            .collect(),
        false => HashMap::new(),
    };
    let mut producer = Producer {
        hears: compiled.hears_any(),
        takes_timer: compiled.takes_timer(),
        inputs: compiled.input_elements().into_iter().filter(|(n, _)| !arriving.contains(n)).collect(),
        ports: inputs.iter().filter(|i| instances.contains(&i.instance)).map(|i| (i.instance.clone(), i.port().clone())).collect(),
        state_inputs: compiled.state_inputs(),
        instances: instances.clone(),
        called,
        links: links.clone(),
        edges: edges.into_iter().zip(compiled.edges().to_vec()).collect(),
        fed,
        last: inputs
            .iter()
            .filter(|i| instances.contains(&i.instance))
            .map(|i| (i.instance.clone(), (i.given().cloned().unwrap_or_else(|| crate::input::empty(i.port())).into(), asking.start(&i.instance))))
            .collect(),
        stated: stated(inputs, &instances),
        sources: sources.clone(),
        feeds: compiled.feeds().to_vec(),
        inside,
        compiled: made_for,
        made_of: made_of(&arrivals),
        engines,
        shared,
    };
    if producer.fed.is_empty() {
        let shared = &producer.shared;
        // The machine giving no thread: a failure of the start, no fault of the pipeline.
        shared.scheduler.staffed(&shared.task).map_err(|e| vec![Invalid::new(Why::Failed, "a producer", e)])?;
        if runs != Runs::Always {
            arrivals.iter().for_each(|a| a.shared.read_by(shared));
        }
        compiled.heard_by(crate::asking::Hearer::Section(Arc::downgrade(shared) as _));
        *shared.compiled() = Some(SectionPipeline { compiled, sources, runs, anew: true, finished: None, new: vec![], links });
        let mut line = shared.lock();
        line.has_pipeline = true;
        shared.rouse(&line);
    }
    // A value the text gives is the first: whole elements, as made of its fields; refused only
    // where the producer failed already, at run time.
    producer.give_stated(&asking).map_err(|e| vec![Invalid::new(Why::Failed, "a producer", e)])?;
    Ok(producer)
}
