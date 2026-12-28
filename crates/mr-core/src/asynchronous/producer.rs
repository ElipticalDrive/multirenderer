//! A producer: its part's program made, changed, compiled anew and stopped.
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use crate::{
    Library, Port,
    compile::{Brought, Checked, EdgeShown, Engine, Failure, Invalid, Mapping, OutputLabel, Program, Why, panic_text},
    gate::Gate,
    structure::{EdgeSpec, End, BuiltStructure, NodeSpec},
    far::Lost,
    input::{GivenWhole, InputElement, InputSet},
    label::{Asking, Labelled},
    scheduler::{Scheduler, Work},
};
use super::{open::Gift, parts::Part, queue::{Crossing, Line, Mark, Queue, Reader}, run::{Arrival, ComesFrom, Feed, Given, Gives, PartProgram, Runs, Shared, Stopped, Taken, drop_contained}};

/// The producers of a program ([`Program::asked_in_runs`]).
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

/// Sections of a running program made to wait, starting no run, until dropped
/// ([`Program::pause`]).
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

/// Per far machine's run a program is to do without, by its node, the nodes there: they stand in
/// its place in the program compiled anew.
pub(crate) type Instead = HashMap<String, Vec<String>>;

/// A part's `nodes` with those standing in for its far runs.
pub(crate) fn standing(nodes: &Arc<BTreeSet<String>>, instead: &Instead) -> Arc<BTreeSet<String>> {
    if !nodes.iter().any(|n| instead.contains_key(n)) {
        return nodes.clone();
    }
    Arc::new(nodes.iter().flat_map(|n| instead.get(n).cloned().unwrap_or_else(|| vec![n.clone()])).collect())
}

/// Producers whose parts have other nodes in place of far runs from now on ([`stand_in`]): all of
/// the program wait until it is dropped.
pub(crate) struct StoodIn {
    _paused: Paused,
    /// The lines that had failed by a machine lost, and that failure.
    failed: Vec<(Arc<Shared>, Failure)>,
}

impl StoodIn {
    /// No program with those nodes took over: what had failed has.
    pub(crate) fn refused(self) {
        self.failed.into_iter().for_each(|(line, f)| line.lock().failed = Some(f));
    }
}

/// Each of `producers` holding a far run of `instead` is the producer of the nodes standing in for
/// it, the queues it reads and gives (the caller's part's too, `gives`) its still; one that failed
/// by the machine lost has not, its run left ([`Program::leave_lost`]): a program compiled anew
/// with those nodes takes over what else runs there.
pub(crate) fn stand_in(producers: &mut [Producer], mut gives: Option<&mut Gives>, instead: &Instead) -> StoodIn {
    let mut out = StoodIn { _paused: Paused::new(producers), failed: vec![] };
    for p in producers.iter_mut().filter(|p| p.nodes.iter().any(|n| instead.contains_key(n))) {
        if let Some(r) = p.shared.program().as_mut() {
            r.program.leave_lost();
        }
        let mut line = p.shared.lock();
        if line.lost().is_some() {
            out.failed.extend(line.failed.take().map(|f| (p.shared.clone(), f)));
        }
        p.nodes = standing(&p.nodes, instead);
    }
    let named = |r: &Reader| r.as_ref().map(|nodes| standing(nodes, instead));
    let read = |sources: &mut [Given]| sources.iter_mut().flat_map(|s| &mut s.readers).for_each(|r| *r = named(r));
    for p in producers.iter_mut() {
        read(&mut p.sources);
        if let Some(r) = p.shared.program().as_mut() {
            read(&mut r.sources);
        }
    }
    gives.iter_mut().for_each(|g| read(&mut g.sources));
    for shared in producers.iter().map(|p| &p.shared).chain(gives.iter().map(|g| &g.shared)) {
        let mut line = shared.lock();
        line.queues = std::mem::take(&mut line.queues).into_iter().map(|((node, r), q)| ((node, named(&r)), q)).collect();
    }
    out
}

/// A part of the structure run by the scheduler, producing values for asynchronous edges.
pub(crate) struct Producer {
    /// The nodes of its part ([`Part::nodes`]).
    pub(super) nodes: Arc<BTreeSet<String>>,
    /// The nodes of other programs its open functions arriving are made over.
    pub(super) called: HashSet<String>,
    pub(super) shared: Arc<Shared>,
    /// The gates' links its program opened: closed when it is dropped, so a value
    /// crossing holds no drop.
    pub(super) links: Arc<crate::gate::Links>,
    /// Its edges, as its program compiled them, each with its index in the structure split.
    pub(crate) edges: Vec<(usize, EdgeShown)>,
    /// Its input nodes: name and what each holds.
    pub(crate) inputs: Vec<(String, InputElement)>,
    /// Their ports, by name.
    pub(super) ports: HashMap<String, Port>,
    /// Its input nodes filling its nodes' state ([`Program::state_inputs`]).
    pub(crate) state_inputs: Vec<String>,
    /// A part made only of input nodes runs nothing: the caller's values are its values. Per
    /// such input node, its type's port and its value now.
    pub(super) fed: HashMap<String, (Port, Vec<u32>)>,
    /// Per input node, the value the caller gave it last and its label: the same again is nothing
    /// new ([`Producer::news`]). None: not known, whatever is given is new.
    last: HashMap<String, (Arc<[u32]>, Labelled)>,
    pub(super) sources: Vec<Given>,
    /// What its program takes from other parts ([`Program::feeds`]).
    feeds: Vec<Feed>,
    /// A node of it hears what is asked of it ([`crate::asking`]).
    hears: bool,
    /// Its nodes read asynchronously within it, in lockstep.
    pub(super) inside: Vec<String>,
    /// What its program was compiled for.
    compiled: Compiled,
    /// What arrives there is made of, by arriving node, as its program knows it.
    made_of: Vec<(String, ComesFrom)>,
    /// The engines its program runs on (opened where its part was checked).
    pub(super) engines: Vec<Engine>,
}

/// What open functions handed on are made over: nodes by id, and the stored values they read (node,
/// input).
type MadeOver = (Vec<String>, Vec<(String, usize)>);

/// What the program of a part of given nodes is compiled for, compiled anew where any of it
/// differs: its structure's edges and what they observe, its outputs, what ports hold
/// ([`crate::parts`]), per arriving node the line it takes from (another where the producer
/// there is another), its nodes as stated (their knobs as set), per input node the values of
/// its knobs, what its far runs ask of their machines, and what the open functions it hands on are
/// made over (nodes, and the values they read), whose state it keeps up, and what it gives that it
/// does not make ([`super::demand`]), by its source and which of what that hands on, and whether it
/// runs nothing: read again, what it kept starts over.
struct Compiled {
    edges: Vec<EdgeSpec>,
    outputs: Vec<(String, End)>,
    held: Vec<(String, crate::parts::Held)>,
    arriving: Vec<(String, Arc<Shared>)>,
    nodes: Vec<NodeSpec>,
    halves: Vec<(String, crate::structure::Half)>,
    knobs: Vec<Vec<f64>>,
    far: Vec<crate::far::Run>,
    handed: BTreeSet<MadeOver>,
    unmade: BTreeSet<(String, usize)>,
    idle: bool,
}

impl Compiled {
    /// Whether it holds function `function` of node `node`, one of its own.
    fn runs(&self, node: &str, function: &str) -> bool {
        self.halves.iter().find(|h| h.0 == node).is_none_or(|h| h.1.functions.contains(&function))
    }

    fn of(structure: &BuiltStructure, arrivals: &[Arrival], gates: &[Gate], inputs: &[crate::input::Input], (sources, idle): (&[Given], bool)) -> Compiled {
        let has = |node: &str| structure.nodes.iter().any(|n| n.id == node);
        Compiled {
            edges: structure.edges.clone(),
            outputs: structure.outputs.clone(),
            held: structure.held.clone(),
            arriving: arrivals.iter().map(|a| (a.node.clone(), a.shared.clone())).collect(),
            nodes: structure.nodes.clone(),
            halves: structure.halves.clone(),
            knobs: inputs.iter().filter(|i| has(&i.node)).map(|i| i.knob_values()).collect(),
            far: gates.iter().filter(|g| has(&g.node)).filter_map(Gate::far).cloned().collect(),
            handed: sources.iter().flat_map(|s| &s.gifts).filter_map(|g| match g {
                Gift::Open(nodes, values, _) => Some((nodes.clone(), values.clone())),
                Gift::Stored(_) => None,
            }).collect(),
            unmade: sources.iter().flat_map(|s| {
                let unmade = s.made.iter().enumerate().filter(|(_, made)| !**made);
                unmade.map(|(k, _)| (s.node.clone(), k))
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
            && self.nodes == other.nodes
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

/// A producer's part in a program compiled anew ([`Producer::remake`]), ready to take over from
/// what runs.
pub(super) struct Remade {
    /// Its edges, each with its index in the structure split, and its sources, read by the parts
    /// that read them now.
    edges: Vec<(usize, EdgeShown)>,
    sources: Vec<Given>,
    /// What arrives there is made of now, by arriving node.
    made_of: Vec<(String, ComesFrom)>,
    /// Its nodes now, and what follows from them ([`Producer`], [`PartProgram`]).
    pub(super) nodes: Arc<BTreeSet<String>>,
    called: HashSet<String>,
    inside: Vec<String>,
    runs: Runs,
    /// Its program, where the one that runs is not what the part makes.
    pub(super) anew: Option<Anew>,
}

/// A producer's program compiled anew.
pub(super) struct Anew {
    pub(super) program: Program,
    /// How it takes over what the producer runs, once made ready ([`Program::ready`]).
    pub(super) map: Option<Mapping>,
    /// What it takes over of others.
    pub(super) brought: Brought,
    /// What it was compiled for.
    seen: Compiled,
    /// The sources whose values hold other parts than before.
    changed: HashSet<String>,
}

/// The lines a program's parts run on: those of a running program's producers and of the
/// caller's part as their producer, for a program compiled anew from the same structure (other
/// observations) to go on with them, and the scheduler of them all.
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
        let parts = producers.iter().map(|p| (p.nodes.clone(), p.shared.clone())).collect();
        Lines { parts, callers: gives.map(|g| g.shared.clone()), scheduler }
    }

    pub(crate) fn scheduler(&self) -> &Arc<Scheduler> {
        &self.scheduler
    }

    /// Per part of a structure compiled to go on with them, `held` its nodes, the one whose line it
    /// goes on with: that of the same nodes, else, of those no other part goes on with, the one
    /// with the most of its own (`own`: not the input nodes, which several may hold). Every node
    /// goes on from the section it was of all the same, whichever part that is ([`Split::remake`]).
    ///
    /// [`Split::remake`]: super::Split::remake
    pub(super) fn goes_on(&self, held: &[Arc<BTreeSet<String>>], own: impl Fn(&str) -> bool) -> Vec<Option<usize>> {
        let mut of: Vec<Option<usize>> = held.iter().map(|nodes| self.parts.iter().position(|p| p.0 == *nodes)).collect();
        for k in 0..held.len() {
            if of[k].is_none() {
                let shared = |i: usize| held[k].iter().filter(|n| own(n) && self.parts[i].0.contains(*n)).count();
                let free = (0..self.parts.len()).filter(|i| !of.contains(&Some(*i))).map(|i| (shared(i), std::cmp::Reverse(i)));
                of[k] = free.filter(|s| s.0 > 0).max().map(|s| s.1.0);
            }
        }
        of
    }

    /// The lines with, in place of far runs, the nodes standing in for them.
    pub(crate) fn standing(mut self, instead: &Instead) -> Lines {
        self.parts.iter_mut().for_each(|(nodes, _)| *nodes = standing(nodes, instead));
        self
    }
}

/// Whether every one of `producers` runs nothing until something changes for it: each waits
/// (for room, a value, a reader's run, a failure taken), seen at one moment.
pub(crate) fn settled(producers: &[Producer]) -> bool {
    producers.first().is_none_or(|p| p.shared.scheduler.settled(producers.iter().map(|p| &p.shared.task)))
}

/// Whether what a program took last of `feeds`, some of `producers` making it, is made of everything
/// given them so far, none of them running: each value it holds is no older than the first its
/// maker made of the news it took last ([`Line::newest`]), that maker has taken all it was given,
/// and so of whatever the maker holds. So too of what is said back for a node: who says it holds
/// what it is said by.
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

/// A program about to settle: each of `producers` that never ran and reads another that never did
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

/// Marks every queue of the lines of `producers` and of the caller's part (`gives`) read or not
/// ([`Queue::unread`](super::queue::Queue::unread)): read is what the caller's program takes
/// (`callers`) and what a producer takes, one of whose own queues is read. What only parts nobody
/// reads take, a ring of them too, is unread, and those parts run nothing. Changes given meanwhile
/// join what waits, none lost to a part read again; of any other type the newest waits. Of a value
/// not made whole meanwhile none waits, and the part starts over ([`super::demand`]).
///
/// Every queue is made by now: each producer is woken from now on by what is asked of it.
pub(crate) fn mark_read(callers: &[Feed], producers: &[Producer], gives: Option<&Gives>) {
    // One saying what a node wants is woken by all it reads.
    for p in producers.iter().filter(|p| p.feeds.iter().any(Feed::is_own)) {
        p.feeds.iter().for_each(|f| f.0.read_by(&p.shared));
    }
    let mut read: Vec<&Feed> = vec![];
    // A part saying what a node of another part wants runs for that one's runs: read where it is.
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

/// A value set at an input node of a producer's part: `words` as it takes them
/// ([`Producer::takes`]). Changes join those set since its last run began, as its run takes them,
/// but where they are given whole in place of those.
pub(crate) struct Sets {
    pub(crate) node: String,
    pub(crate) words: Arc<[u32]>,
    pub(crate) whole: Option<GivenWhole>,
    /// That of what entered so far.
    pub(crate) label: Labelled,
}

/// What a value given an input node is to the part holding it ([`Producer::news`]).
#[derive(Clone, Copy, PartialEq)]
enum News {
    Value,
    /// The value it was given last, labelled otherwise.
    Label,
    Nothing,
}

/// Why the next run of the part of `line` takes nothing set at its input node `node`, if so.
fn settable(line: &Line, node: &str) -> Result<(), String> {
    match &line.failed {
        Some(f) => Err(f.to_string()),
        None if !line.has_program => Err(Stopped::Ended.said(node)),
        None => Ok(()),
    }
}

impl Producer {
    /// Whether `node` is one of its nodes or input nodes.
    pub(crate) fn has(&self, node: &str) -> bool {
        self.nodes.contains(node) || self.inputs.iter().any(|(n, _)| n == node)
    }

    /// Whether it runs function `function` of node `node`.
    pub(crate) fn runs(&self, node: &str, function: &str) -> bool {
        self.compiled.nodes.iter().any(|n| n.id == node && !n.component.is_empty()) && self.compiled.runs(node, function)
    }

    /// Whether it holds functions of node `node` and is not the part the node is of
    /// ([`Producer::has`]): the node's others run apart from them, in that part
    /// ([`crate::structure::Half`]).
    pub(crate) fn holds_functions(&self, node: &str) -> bool {
        !self.has(node) && self.compiled.nodes.iter().any(|n| n.id == node && !n.component.is_empty())
    }

    /// Per source node, the values every part reading it took so far; of one read in lockstep
    /// within it, one a run ([`Taken`]).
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
    /// its fields. Changes are not: what they changed is given whole ([`Program::restarted`]).
    /// `label`: that of all of it.
    pub(crate) fn given_before(&mut self, set: &InputSet, label: &Labelled) {
        if self.ports.get(&set.name).is_none_or(|p| p.changes.is_some()) {
            return;
        }
        if let Some((element, words)) = &set.words
            && let Ok(words) = self.takes(&set.name, element, &words.one())
        {
            let _ = self.set_inputs(vec![Sets { node: set.name.clone(), words, whole: Some(GivenWhole::Replaces), label: label.clone() }]);
        }
        for (field, value) in &set.fields {
            let _ = self.set_input_field(&set.name, field, *value, label.clone());
        }
    }

    /// Whether `node` is one of its sources other parts read.
    pub(crate) fn gives(&self, node: &str) -> bool {
        self.sources.iter().any(|s| s.node == node)
    }

    /// Whether it may run for another than one of the parts reading it: several do, a node of it
    /// hears what is asked of it ([`crate::asking`]), it says what a node of another wants
    /// ([`super::queue::Queue::own_waits`]), or the caller sets its values.
    pub(crate) fn outruns_a_reader(&self) -> bool {
        !self.is_task() || self.hears || self.shared.lock().readers() > 1 || self.feeds.iter().any(|f| f.is_own())
    }

    /// Whether the scheduler runs it: not a part made only of input nodes.
    pub(crate) fn is_task(&self) -> bool {
        self.fed.is_empty()
    }

    /// Changes a knob of one of its nodes, between two of its runs; the input nodes whose
    /// readers' state started over ([`Program::restarted`]).
    pub(crate) fn set_knob(&mut self, node: &str, knob: &str, value: f64) -> Result<Vec<String>, String> {
        let restarted = self.change(node, |p| p.set_knob(node, knob, value).map(|()| p.restarted()))?;
        // As the structure states it with the knobs set ([`crate::compile`]'s stages).
        if let Some(n) = self.compiled.nodes.iter_mut().find(|n| n.id == node) {
            n.knobs.retain(|(k, _)| k != knob);
            n.knobs.push((knob.into(), value));
        }
        Ok(restarted)
    }

    /// Starts one of its nodes over ([`Program::start_over`]), between two of its runs; the input
    /// nodes whose readers' state did.
    pub(crate) fn start_over(&self, node: &str) -> Result<Vec<String>, String> {
        self.change(node, |p| p.start_over(node).map(|()| p.restarted()))
    }

    /// The input nodes filling state it started over as a value arrived, since last asked.
    pub(crate) fn take_restarted(&self) -> Vec<String> {
        std::mem::take(&mut self.shared.lock().restarted)
    }

    /// Whether it names one that is any of `of` ([`Producer::take_restarted`]).
    pub(crate) fn has_restarted(&self, of: impl Fn(&str) -> bool) -> bool {
        self.shared.lock().restarted.iter().any(|input| of(input))
    }

    /// Refuses a knob of another program's node with a value its code calling open functions
    /// over that node as they arrived does not build with ([`Program::try_knob`]), between two
    /// of its runs.
    pub(crate) fn try_knob(&self, node: &str, knob: &str, value: f64) -> Result<(), String> {
        match self.called.contains(node) {
            true => self.shared.change(|r| r.program.try_knob(node, knob, value)).unwrap_or_else(|e| Err(e.said(node))),
            false => Ok(()),
        }
    }

    /// The code a knob of `node` has its program build ([`Program::code_needed`]), asked between two of
    /// its runs; none where it failed.
    pub(crate) fn code_needed(&self, node: &str, knob: &str, value: f64, anew: bool) -> Vec<crate::compile::Wanted> {
        if !self.called.contains(node) && !self.has(node) && !self.holds_functions(node) {
            return vec![];
        }
        self.shared.change(|r| r.program.code_needed(node, knob, value, anew)).unwrap_or_default()
    }

    /// What `said` gives of the knobs of its node `id` ([`Program::of_knobs`]), asked between two of
    /// its runs; none where it has no such node, or failed.
    pub(crate) fn of_knobs<T>(&self, id: &str, said: fn(&crate::Knobs) -> Vec<T>) -> Vec<T> {
        if !self.has(id) {
            return vec![];
        }
        self.shared.change(|r| r.program.of_knobs(id, said)).unwrap_or_default()
    }

    /// Of `made`, its program takes what was built ahead for it ([`Program::take_built`]).
    pub(crate) fn take_built(&self, made: &mut Vec<crate::compile::Ahead>) {
        if !made.is_empty() {
            // One that failed takes none, and says so where the knob is set.
            _ = self.shared.change(|r| r.program.take_built(made));
        }
    }

    /// `words`, a value of `element`, as its input node `node` takes it, or why it is none.
    pub(crate) fn takes(&self, node: &str, element: &InputElement, words: &Arc<[u32]>) -> Result<Arc<[u32]>, String> {
        let (port, held) = self.input(node)?;
        crate::input::taken(port, held, node, element, words)
    }

    /// The port of its input node `node`, if it has one.
    pub(crate) fn port_of_input(&self, node: &str) -> Option<&Port> {
        self.input(node).ok().map(|i| i.0)
    }

    /// The port of its input node `node` and what it holds.
    fn input(&self, node: &str) -> Result<(&Port, &InputElement), String> {
        let held = self.inputs.iter().find(|(n, _)| n == node).map(|(_, e)| e);
        self.ports.get(node).zip(held).ok_or(format!("no input node `{node}`"))
    }

    /// What `words` given its input node `node` are to it, `label` their label, from then on what
    /// it was given last: a value equal to that, or changes holding none, is nothing new, whoever
    /// gives it. `whole`: it is all its readers hold, so it is new whatever it is.
    fn news(&mut self, node: &str, words: &Arc<[u32]>, whole: bool, label: &Labelled) -> News {
        let changes = self.ports.get(node).is_some_and(|p| p.changes.is_some());
        let last = self.last.insert(node.into(), (words.clone(), label.clone()));
        let same = !whole && if changes { words.is_empty() } else { last.as_ref().is_some_and(|l| l.0 == *words) };
        match last {
            _ if !same => News::Value,
            Some((_, was)) if was == *label => News::Nothing,
            None if !label.is_asked() => News::Nothing,
            _ => News::Label,
        }
    }

    /// Sets input nodes of its as `sets` say from its next run on, never waiting for a run under
    /// way: one run takes them all, and so does a part reading them asynchronously. What is
    /// nothing new makes no run.
    pub(crate) fn set_inputs(&mut self, sets: Vec<Sets>) -> Result<(), String> {
        let Some(first) = sets.first() else { return Ok(()) };
        if !self.is_task() {
            return self.give(sets);
        }
        for s in &sets {
            self.input(&s.node)?;
        }
        settable(&self.shared.lock(), &first.node)?;
        let sets: Vec<Sets> = sets.into_iter().filter(|s| self.news(&s.node, &s.words, s.whole.is_some(), &s.label) != News::Nothing).collect();
        if sets.is_empty() {
            return Ok(());
        }
        let mut line = self.shared.lock();
        for Sets { node, words, whole, label } in sets {
            let (port, element) = self.input(&node).expect("looked up before");
            crate::input::set_whole(&mut line.set, &node, element, words, (whole != Some(GivenWhole::Replaces)).then_some(port));
            if let Some(whole) = whole {
                line.set_whole(&node, whole);
            }
            if label.is_asked() {
                line.entered.insert(node, label);
            }
        }
        self.shared.rouse(&line);
        Ok(())
    }

    /// The port of its input node `node`, of a type of changes, where changes set there wait for
    /// a run to take them.
    pub(crate) fn waiting(&self, node: &str) -> Option<Port> {
        let fed = self.fed.get(node).map(|f| &f.0);
        let port = fed.or_else(|| self.ports.get(node)).filter(|p| p.changes.is_some())?;
        let line = self.shared.lock();
        let waits = match fed {
            Some(_) => line.queues.iter().any(|((from, _), q)| from == node && !q.values.is_empty()),
            None => line.set.iter().any(|i| i.name == node),
        };
        waits.then(|| port.clone())
    }

    /// `set` joins what the caller set for its next run ([`Line::set`]), with the label its input
    /// node `node` has from then on.
    fn set(&self, node: &str, label: Labelled, set: impl FnOnce(&mut Line)) -> Result<(), String> {
        let mut line = self.shared.lock();
        settable(&line, node)?;
        set(&mut line);
        if label.is_asked() {
            line.entered.insert(node.into(), label);
        }
        self.shared.rouse(&line);
        Ok(())
    }

    /// Values the caller set at input nodes of a part made only of input nodes, each with the label
    /// of what entered so far: each that is new ([`Producer::news`]) joins the values waiting for each part reading it, the caller
    /// never waiting; where as many as may wait are waiting, it replaces the oldest, counted (as
    /// any part's are). A part reading several takes them together. One that is not joins those
    /// waiting for a part owed it alone ([`Queue::owe`]), under the number it had.
    pub(super) fn give(&mut self, sets: Vec<Sets>) -> Result<(), String> {
        for Sets { node, words, .. } in &sets {
            let stored = self.fed[node].0.stored.expect("an input's type is stored");
            if !words.len().is_multiple_of(stored.words) {
                return Err(format!("{} words are not whole elements of {} words", words.len(), stored.words));
            }
        }
        let mut given = vec![];
        for Sets { node, words, whole, label } in sets {
            self.fed.get_mut(&node).expect("an input fed by the caller").1 = words.to_vec();
            given.push((self.news(&node, &words, whole.is_some(), &label), node, words, label));
        }
        let mut line = self.shared.lock();
        if let Some(f) = &line.failed {
            return Err(f.to_string());
        }
        for (news, node, words, label) in given {
            let number = line.number(&node, news != News::Value);
            if news == News::Value {
                line.begins(&node, number, 0);
            }
            let mark = Mark { labels: label.is_asked().then(|| Arc::from([label])), number: (number, number), ..Mark::default() };
            for r in self.sources.iter().filter(|s| s.node == node).flat_map(|s| &s.readers) {
                let queue = line.queues.get_mut(&(node.clone(), r.clone())).expect("made with the producer");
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

    /// Per source node, the most values any part reading it lost, replaced untaken.
    pub(crate) fn replaced(&self) -> Vec<(String, u64)> {
        self.shared.per_node(|q| Some(q.replaced), u64::max)
    }

    /// Sets a field of one of its input nodes ([`Program::set_input_field`]) from its next
    /// run on. `label`: that of what entered so far.
    pub(crate) fn set_input_field(&mut self, node: &str, field: &str, value: f64, label: Labelled) -> Result<(), String> {
        if let Some((port, now)) = self.fed.get(node) {
            let words = crate::input::with_fields(port, Some(now.clone()), &[(field.to_string(), value)])?.expect("fields given");
            return self.give(vec![Sets { node: node.into(), words: words.into(), whole: None, label }]);
        }
        // Refused here, so that its run takes it.
        let port = self.input(node)?.0;
        let last = self.last.get(node).filter(|_| port.changes.is_none()).map(|l| l.0.to_vec());
        let known = last.is_some();
        let words = crate::input::with_fields(port, last, &[(field.to_string(), value)])?.expect("fields given");
        settable(&self.shared.lock(), node)?;
        if known && self.news(node, &words.into(), false, &label) == News::Nothing {
            return Ok(());
        }
        self.set(node, label, |line| crate::input::set_field(&mut line.set, node, field, value))
    }

    /// Makes `change` to what its program's nodes read, between two of its runs.
    fn change<T>(&self, node: &str, change: impl FnOnce(&mut Program) -> Result<T, String>) -> Result<T, String> {
        let change = |r: &mut PartProgram| {
            r.anew = true;
            change(&mut r.program)
        };
        self.shared.change(change).unwrap_or_else(|e| Err(e.said(node)))
    }

    /// The far machines' runs its program holds.
    pub(crate) fn far_runs(&self) -> impl Iterator<Item = &crate::far::Run> {
        self.compiled.far.iter()
    }

    /// Whether a run of it took all it was given: values set, knobs, what is asked of it.
    fn took_all(&self) -> bool {
        let took = self.shared.program().as_ref().is_none_or(|r| {
            r.finished.is_none() && !(r.anew && r.runs != Runs::OnArrival) && !r.program.is_asked_anew()
        });
        took && self.shared.lock().set.is_empty()
    }

    /// Whether it gives nothing until something arrives: having given nothing, it was given nothing.
    fn stands_on_arrival(&self) -> bool {
        self.shared.program().as_ref().is_none_or(|r| r.runs == Runs::OnArrival)
    }

    /// Its nodes and the engines its program runs on.
    pub(crate) fn runs_on(&self) -> (Arc<BTreeSet<String>>, Vec<Engine>) {
        (self.nodes.clone(), self.engines.clone())
    }

    /// `part`, which goes on from its own ([`Lines::goes_on`]), and its program compiled anew from
    /// it where the one that runs was compiled for something else ([`Compiled`]): to be made ready
    /// to take over what runs (its nodes' state, slots, what it finished), then told to
    /// ([`Producer::take_over`]). `changed`: the sources whose values hold other parts than before.
    pub(super) fn remake(&self, part: Part, lib: &Library, gates: &[Gate], inputs: &[crate::input::Input], changed: HashSet<String>) -> Result<Remade, Vec<Invalid>> {
        let runs = part.runs(lib, gates, inputs);
        let Part { structure, edges, arrivals, sources, checked, idle, asking, nodes, inside, .. } = part;
        let called = called(&arrivals);
        let seen = Compiled::of(&structure, &arrivals, gates, inputs, (&sources, idle));
        let made_of = made_of(&arrivals);
        // A part made only of input nodes runs nothing.
        if seen == self.compiled || !self.fed.is_empty() {
            let edges = edges.into_iter().zip(self.edges.iter().map(|(_, e)| e.clone())).collect();
            return Ok(Remade { edges, sources, made_of, nodes, called, inside, runs, anew: None });
        }
        let make = checked.expect("checked in the gathering").make;
        let made = self.shared.change(|_| contained_compiler(|| make(&structure, lib, (&arrivals, gates, inputs))));
        let mut program = made.unwrap_or_else(|e| Err(refused(e)))?;
        program.hold_said(&structure);
        program.begin_labels(&asking);
        let edges = edges.into_iter().zip(program.edges().to_vec()).collect();
        let anew = Anew { program, map: None, brought: Brought::default(), seen, changed };
        Ok(Remade { edges, sources, made_of, nodes, called, inside, runs, anew: Some(anew) })
    }

    /// From now on it gives what it finishes to the parts reading it in `remade`, its program
    /// compiled anew, if one was, taking over what runs; what it finished and has not given yet
    /// is given to the sources still there whose values are made of the same. A crash there
    /// (what it ran before dropped) is its failure, as one in a run. The input nodes whose
    /// readers' state started over ([`Program::restarted`]). What it makes otherwise is made since
    /// `switch`.
    pub(super) fn take_over(&mut self, remade: Remade, switch: u64) -> Vec<String> {
        let mut restarted = vec![];
        let Remade { edges, sources, made_of, nodes, called, inside, runs, anew } = remade;
        let read = |sources: &[Given]| sources.iter().map(|s| (s.node.clone(), s.readers.clone(), s.made_of.clone(), s.round)).collect::<Vec<_>>();
        if let Some(Anew { program, map, brought, seen, changed }) = anew {
            self.feeds = program.feeds().to_vec();
            self.hears = program.hears_any();
            self.last.clear();
            self.state_inputs = program.state_inputs();
            let map = map.expect("made ready");
            let other = seen.nodes != self.compiled.nodes || seen.knobs != self.compiled.knobs || self.compiled.idle && !seen.idle;
            let since = |r: &PartProgram| sources.iter().map(|s| r.program.known().since(&s.of)).collect::<Vec<_>>();
            let named = self.shared.change(|r| {
                let was = since(r);
                r.sources = sources.clone();
                r.finished.iter_mut().for_each(|f| f.retain(|(node, ..)| !changed.contains(node)));
                r.runs = runs;
                if runs != Runs::Always {
                    seen.arriving.iter().for_each(|(_, from)| from.read_by(&self.shared));
                }
                r.program.become_anew(program, &map, &brought, switch);
                // Compiled for something else alone (an edge observed), it makes what it made.
                r.anew |= other || since(r) != was;
                r.program.heard_by(crate::asking::Hearer::Section(Arc::downgrade(&self.shared) as _));
                r.program.restarted()
            });
            restarted = named.unwrap_or_default();
            self.compiled = seen;
        } else if self.fed.is_empty() && (read(&sources) != read(&self.sources) || !filled_alike(&made_of, &self.made_of)) {
            let _ = self.shared.change(|r| {
                r.sources = sources.clone();
                r.program.arrives_from(&made_of);
            });
        }
        (self.edges, self.sources, self.made_of) = (edges, sources, made_of);
        (self.nodes, self.called, self.inside) = (nodes, called, inside);
        restarted
    }

    /// Its input nodes as `inputs` now hold; one of them the caller is the producer of, whose
    /// value holds other parts than before, has the value the text gives, labelled as `asking`
    /// says.
    pub(super) fn hold(&mut self, inputs: &[crate::input::Input], asking: &Asking) {
        let own = || inputs.iter().filter(|i| self.nodes.contains(&i.node));
        self.inputs = own().map(|i| (i.node.clone(), i.element().clone())).collect();
        self.ports = own().map(|i| (i.node.clone(), i.port().clone())).collect();
        let mut given = vec![];
        for i in own() {
            if let Some((port, now)) = self.fed.get_mut(&i.node).filter(|f| f.0.ty != i.port().ty) {
                self.last.remove(&i.node);
                *port = i.port().clone();
                *now = i.given().cloned().unwrap_or_else(|| crate::input::empty(i.port()));
                given.extend(i.given().map(|w| (i.node.clone(), w.clone())));
            }
        }
        if !given.is_empty() {
            // One that failed says so to whoever reads it.
            let _ = self.give(given.into_iter().map(|(node, words)| Sets { label: asking.start(&node), node, words: words.into(), whole: None }).collect());
        }
    }

    /// The labels of its outputs stating they are labelled, as of its last run.
    pub(crate) fn labels(&self) -> Vec<OutputLabel> {
        self.shared.lock().labels.clone()
    }

    /// Its program is told what is labelled ([`crate::compile::Labels::told`]), between two runs.
    pub(crate) fn tell_labels(&self, asking: &Arc<Asking>, entered: &HashMap<String, Labelled>, lacking: &[String]) {
        if self.is_task() {
            let _ = self.shared.change(|r| {
                r.anew = true;
                r.program.told_labels(asking, entered, lacking);
            });
        }
    }
}

/// Why no change was made to a producer's program, as a refusal.
pub(super) fn refused(e: Stopped) -> Vec<Invalid> {
    vec![match e {
        Stopped::Failed(f) => Invalid::new(Why::Failed, &f.at, &f.reason),
        Stopped::Ended => Invalid::new(Why::Failed, "a producer", "its thread ended"),
    }]
}

/// The nodes of other programs the open functions of `arrivals` are made over.
fn called(arrivals: &[Arrival]) -> HashSet<String> {
    arrivals.iter().flat_map(|a| a.opened.iter().flatten().flat_map(|c| &c.nodes)).map(|c| c.origin.clone()).collect()
}

/// Whether the same input nodes fill what arrives in `a` and `b`, by the same way.
fn filled_alike(a: &[(String, ComesFrom)], b: &[(String, ComesFrom)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|((m, a), (n, b))| m == n && a.fills == b.fills && a.again == b.again && a.way == b.way && a.constants == b.constants)
}

/// What each of `arrivals` is made of, by its node.
fn made_of(arrivals: &[Arrival]) -> Vec<(String, ComesFrom)> {
    arrivals.iter().map(|a| (a.node.clone(), a.of.clone())).collect()
}

/// `make`, a crash in it a refusal of the compiler's.
fn contained_compiler<T>(make: impl FnOnce() -> Result<T, Vec<Invalid>>) -> Result<T, Vec<Invalid>> {
    let made = catch_unwind(AssertUnwindSafe(make));
    made.unwrap_or_else(|panic| Err(vec![Invalid::new(Why::Failed, "the compiler", format!("panicked: {}", panic_text(&*panic)))]))
}

impl Drop for Producer {
    /// Its part stops: a run under way ends (at once where it waits at a gate), none follows.
    fn drop(&mut self) {
        self.shared.lock().has_program = false;
        self.links.close();
        let program = self.shared.program().take();
        drop_contained(program);
        // With what waits, which may hold a device: a thread that has just run the part may let go of
        // the line last, and none of its is to close a device after the program is gone.
        let gone: Vec<_> = self.shared.lock().queues.values_mut().map(super::queue::Queue::lets_go).collect();
        drop(gone);
    }
}

#[cfg(test)]
impl Producer {
    /// `there` waits for every part reading it; its line, as a thread that has just run it holds it.
    pub(crate) fn held_by_a_thread(&self, there: &super::There) -> Box<dyn std::any::Any> {
        for q in self.shared.lock().queues.values_mut() {
            q.held = Some(vec![(Crossing::There(there.clone()), None)]);
            q.kept = Some((vec![(Crossing::There(there.clone()), None)], Mark::default()));
            q.put(vec![(Crossing::There(there.clone()), None)], Mark::default());
        }
        Box::new(self.shared.clone())
    }
}

/// Whether a part's `structure` is made only of `inputs`: the caller's values are its values.
pub(super) fn only_inputs(structure: &BuiltStructure, inputs: &[crate::input::Input]) -> bool {
    structure.nodes.iter().all(|n| inputs.iter().any(|i| i.node == n.id))
}

/// Starts one producer: its program compiled and handed to the scheduler, which runs it once a
/// part reading it runs.
pub(super) fn start(part: Part, lib: &Library, gates: &[Gate], inputs: &[crate::input::Input]) -> Result<Producer, Vec<Invalid>> {
    let runs = part.runs(lib, gates, inputs);
    let Part { structure, edges, arrivals, sources, inside, shared, nodes, checked, idle, asking, .. } = part;
    let Checked { engines, make } = checked.expect("checked in the gathering");
    let called = called(&arrivals);
    let arriving: HashSet<String> = arrivals.iter().map(|a| a.node.clone()).collect();
    // Made only of input nodes: nothing to run, the caller's values are its values.
    let fed: HashMap<String, (Port, Vec<u32>)> = match only_inputs(&structure, inputs) {
        true => inputs
            .iter()
            .filter(|i| nodes.contains(&i.node))
            .map(|i| (i.node.clone(), (i.port().clone(), i.given().cloned().unwrap_or_else(|| crate::input::empty(i.port())))))
            .collect(),
        false => HashMap::new(),
    };
    let links = Arc::new(crate::gate::Links::default());
    let mut program = contained_compiler(|| {
        crate::gate::opening_into(&links, || make(&structure, lib, (&arrivals, gates, inputs)))
    })?;
    program.hold_said(&structure);
    program.begin_labels(&asking);
    let mut producer = Producer {
        hears: program.hears_any(),
        inputs: program.input_elements().into_iter().filter(|(n, _)| !arriving.contains(n)).collect(),
        ports: inputs.iter().filter(|i| nodes.contains(&i.node)).map(|i| (i.node.clone(), i.port().clone())).collect(),
        state_inputs: program.state_inputs(),
        nodes: nodes.clone(),
        called,
        links: links.clone(),
        edges: edges.into_iter().zip(program.edges().to_vec()).collect(),
        fed,
        last: inputs
            .iter()
            .filter(|i| nodes.contains(&i.node))
            .map(|i| (i.node.clone(), (i.given().cloned().unwrap_or_else(|| crate::input::empty(i.port())).into(), asking.start(&i.node))))
            .collect(),
        sources: sources.clone(),
        feeds: program.feeds().to_vec(),
        inside,
        compiled: Compiled::of(&structure, &arrivals, gates, inputs, (&sources, idle)),
        made_of: made_of(&arrivals),
        engines,
        shared,
    };
    if producer.fed.is_empty() {
        let shared = &producer.shared;
        // The machine giving no thread: a failure of the start, no fault of the structure.
        shared.scheduler.staffed(&shared.task).map_err(|e| vec![Invalid::new(Why::Failed, "a producer", e)])?;
        if runs != Runs::Always {
            arrivals.iter().for_each(|a| a.shared.read_by(shared));
        }
        program.heard_by(crate::asking::Hearer::Section(Arc::downgrade(shared) as _));
        *shared.program() = Some(PartProgram { program, sources, runs, anew: true, finished: None, new: vec![], links });
        let mut line = shared.lock();
        line.has_program = true;
        shared.rouse(&line);
    }
    // A value the text gives is the first: whole elements, as made of its fields; refused only
    // where the producer failed already, at run time.
    let own = inputs.iter().filter(|i| producer.fed.contains_key(&i.node));
    let given: Vec<_> = own.filter_map(|i| Some(Sets { node: i.node.clone(), words: i.given()?.clone().into(), whole: None, label: asking.start(&i.node) })).collect();
    if let Some(node) = given.first().map(|g| g.node.clone()) {
        producer.give(given).map_err(|e| vec![Invalid::new(Why::Failed, node, e)])?;
    }
    Ok(producer)
}
