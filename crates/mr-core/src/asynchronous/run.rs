//! Running a section: its pipeline stepped by the scheduler, what its runs give the sections
//! reading it, and how that arrives in a reader's pipeline.
use std::{
    collections::{HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, MutexGuard, TryLockError, Weak},
};

use crate::{
    Backend, Node, Domain, DynInstance, FnDecl, Io, Library, Port, Stored,
    compile::{Failure, Known, CompiledPipeline, Since, panic_text},
    label::Labelled,
    model::{Out, Write},
    scheduler::{Scheduler, Step, Task, Work, waiting as waiting_for},
};
use crate::pipeline::closure::{Gift, HandedClosure};
use super::{queue::{Begun, Line, Mark, News, NodeInstances, brings, Crossing, Owed, Queue, ReadBy, Reader, Reads, Set, There, Words, changes}};

/// A section as the scheduler and the sections reading it see it: its line and what runs it.
pub(super) struct Shared {
    pub(super) line: Mutex<Line>,
    /// Its pipeline and what goes with it, held for the length of a step or of a change; none
    /// where it runs nothing (made only of input nodes, or the caller's), after a crash past
    /// what its pipeline contains, and once its producer is dropped. Locked before `line`.
    pub(super) compiled: Mutex<Option<SectionPipeline>>,
    pub(super) task: Task,
    pub(super) scheduler: Arc<Scheduler>,
    /// The lines of the producers reading it that wait for something new: woken when a
    /// value joins its queues.
    pub(super) readers: Mutex<Vec<Weak<Shared>>>,
}

/// Why no change is made to a producer's pipeline.
pub(super) enum Stopped {
    /// It had failed.
    Failed(Failure),
    /// It crashed past what its pipeline contains, as the change waited or in it.
    Ended,
}

impl Stopped {
    /// Said of a change at `instance`.
    pub(super) fn said(self, instance: &str) -> String {
        match self {
            Stopped::Failed(f) => f.to_string(),
            Stopped::Ended => format!("{instance}: its producer's thread ended"),
        }
    }
}

impl Shared {
    /// A section's, run on the group of cores `home` of `scheduler`.
    pub(super) fn new(scheduler: &Arc<Scheduler>, home: usize) -> Arc<Shared> {
        Arc::new(Shared {
            line: Mutex::default(),
            compiled: Mutex::default(),
            task: Task::on(home),
            scheduler: scheduler.clone(),
            readers: Mutex::default(),
        })
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, Line> {
        self.line.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What runs it, once no other holds it: its holder may need a core to go on, so waiting
    /// for it holds none.
    pub(super) fn compiled(&self) -> MutexGuard<'_, Option<SectionPipeline>> {
        let locked = || self.compiled.lock().unwrap_or_else(|e| e.into_inner());
        match self.compiled.try_lock() {
            Ok(compiled) => compiled,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => waiting_for(locked),
        }
    }

    /// Something changed for the producer, `line` its line locked: the scheduler steps it.
    pub(super) fn rouse(self: &Arc<Self>, line: &Line) {
        if line.has_pipeline {
            self.scheduler.rouse(self.clone());
        }
    }

    /// Makes `change` to its pipeline between two of its runs, on the thread asking: a run under
    /// way ends first, and none starts meanwhile.
    pub(super) fn change<T>(self: &Arc<Self>, change: impl FnOnce(&mut SectionPipeline) -> T) -> Result<T, Stopped> {
        {
            let mut line = self.lock();
            if let Some(f) = &line.failed {
                return Err(Stopped::Failed(f.clone()));
            }
            line.asked += 1;
            line.asked_in_runs += u64::from(line.in_run);
        }
        let out = self.contained(&mut self.compiled(), |r| {
            // What was set before it, first.
            let set = self.lock().taken();
            r.take(set);
            let out = change(r);
            // It began anew, or may have: what is asked of it is heard again. Of functions all pure
            // it holds what follows from that already.
            r.compiled.hear_again(matches!(r.runs, Runs::Always | Runs::Timed));
            out
        });
        let mut line = self.lock();
        line.asked -= 1;
        self.rouse(&line);
        out.ok_or(Stopped::Ended)
    }

    /// `ask` of its pipeline between two of its runs, nothing of it changed; none where a run is
    /// under way and `waits` does not wait for its end.
    pub(super) fn asked_of<T>(self: &Arc<Self>, waits: bool, ask: impl FnOnce(&mut SectionPipeline) -> T) -> Result<Option<T>, Stopped> {
        if !waits {
            return match self.compiled.try_lock() {
                Ok(mut compiled) => self.contained(&mut compiled, ask).map(Some).ok_or(Stopped::Ended),
                Err(TryLockError::Poisoned(e)) => self.contained(&mut e.into_inner(), ask).map(Some).ok_or(Stopped::Ended),
                Err(TryLockError::WouldBlock) => Ok(None),
            };
        }
        self.lock().asked += 1;
        let out = self.contained(&mut self.compiled(), ask);
        let mut line = self.lock();
        line.asked -= 1;
        self.rouse(&line);
        out.map(Some).ok_or(Stopped::Ended)
    }

    /// `work` on what runs the section, if anything does; a crash in it (past what its pipeline
    /// contains) fails the section, its pipeline dropped.
    fn contained<T>(&self, compiled: &mut Option<SectionPipeline>, work: impl FnOnce(&mut SectionPipeline) -> T) -> Option<T> {
        let on = compiled.as_mut()?;
        let links = on.links.clone();
        let out = catch_unwind(AssertUnwindSafe(|| crate::gate::opening_into(&links, || work(on))));
        out.map_err(|panic| {
            let mut line = self.lock();
            line.in_run = false;
            line.has_pipeline = false;
            line.failed = Some(Failure::new("the producer's thread", format!("panicked: {}", panic_text(&*panic))));
            drop(line);
            drop_contained(compiled.take());
            self.joined();
        })
        .ok()
    }

    /// What a run of the section finished, `finished`, joins what waits for each section reading
    /// its
    /// `sources`, `line` its own: of the caller's section and of a producer alike. Of the source
    /// node instances
    /// `kept` it is what they gave before ([`Gives::give`]); of those `new` it is the first made of
    /// news ([`Given::renewed`]).
    fn give(&self, mut line: MutexGuard<Line>, sources: &[Given], finished: &[Finished], (kept, new): (&[String], &[(String, u32)])) {
        // The run that finished them: none begins before they are given.
        let run = line.begun;
        for s in sources {
            let value = finished.iter().find(|(n, ..)| *n == s.instance).map(|(_, words, mark)| (words, mark));
            let again = line.again || kept.contains(&s.instance);
            let new = new.iter().find(|n| n.0 == s.instance).map(|n| n.1);
            s.join(&mut line, value, run, (again, new));
        }
        drop(line);
        self.joined();
    }

    /// `reader` is woken when a value joins this line's queues.
    pub(super) fn read_by(&self, reader: &Arc<Shared>) {
        let mut readers = self.readers.lock().unwrap_or_else(|e| e.into_inner());
        readers.retain(|r| r.strong_count() > 0);
        if !readers.iter().any(|r| std::ptr::eq(r.as_ptr(), Arc::as_ptr(reader))) {
            readers.push(Arc::downgrade(reader));
        }
    }

    /// A value joined its queues: wakes the producers reading it that wait for one. Called
    /// with its own line unlocked (a reader's step locks its line, then this one).
    pub(super) fn joined(&self) {
        let readers: Vec<Arc<Shared>> = self.readers.lock().unwrap_or_else(|e| e.into_inner()).iter().filter_map(Weak::upgrade).collect();
        for r in readers {
            r.rouse(&r.lock());
        }
    }

    /// Per source node instance as drawn, the values every section reading it took so far (a
    /// section made only of gates is not the edge's reader: its gates hand the values on; an
    /// observation is an output of the caller's section, no edge's queue): of the sections
    /// something reads, before the count whether there is none, then of those nobody does.
    pub(super) fn arrived(&self) -> Vec<(String, Taken)> {
        self.per_instance(|q| matches!(q.by, ReadBy::Edge { to_gates: false }).then_some((q.unread, q.taken)), Taken::min)
    }

    /// Per source node instance as drawn ([`Queue::shown`]) with any queue `of` counts, `of`
    /// each such queue joined over the sections reading it by `join` (node instances at zero too:
    /// the pipeline joins them over its producers, [`CompiledPipeline::arrived`]). The queue of an
    /// observation is left out: nothing of the pipeline reads it.
    pub(super) fn per_instance<T: Copy>(&self, of: impl Fn(&Queue) -> Option<T>, join: impl Fn(T, T) -> T) -> Vec<(String, T)> {
        let line = self.lock();
        let mut per: HashMap<&str, T> = HashMap::new();
        for queue in line.queues.values().filter(|q| !matches!(q.by, ReadBy::Observation)) {
            let Some(n) = of(queue) else { continue };
            let k = per.entry(&queue.shown).or_insert(n);
            *k = join(*k, n);
        }
        per.into_iter().map(|(n, k)| (n.to_string(), k)).collect()
    }
}

impl Work for Shared {
    fn task(&self) -> &Task {
        &self.task
    }

    fn step(&self) -> Step {
        let step = |r: &mut SectionPipeline| {
            let step = r.step(self);
            self.task.call_at(r.compiled.next_due());
            step
        };
        self.contained(&mut self.compiled(), step).unwrap_or(Step::Waits)
    }
}

/// Drops `what`, a crash in that changing nothing.
pub(super) fn drop_contained<T>(what: T) {
    let _ = catch_unwind(AssertUnwindSafe(move || drop(what)));
}

/// How many values the sections reading a source took, and before it whether nothing reads any of
/// those sections: the least is that of the sections something reads, where one is.
pub(crate) type Taken = (bool, u64);

/// What a run finished of a source node instance: the words it hands on, and what goes beside them.
pub(super) type Finished = (String, Vec<Words>, Mark);

/// When a section has a next value: what makes it run once a section reading it wants one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Runs {
    /// Always: a function of it keeps something from run to run, or states no purity.
    Always,
    /// As [`Runs::OnNews`] while every node instance of it that keeps something waits for a call it
    /// asked for ([`crate::Timer`]), else always.
    Timed,
    /// Once something it reads is new, all it reads being so before its first run: what it gives
    /// follows from what it reads.
    OnNews,
    /// Once a value arrives: it is made only of gates, an edge's own, which hold nothing to give
    /// between two values.
    OnArrival,
}

/// What runs a producer's section: its pipeline and what its runs give.
pub(super) struct SectionPipeline {
    pub(super) compiled: CompiledPipeline,
    /// Its source node instances read by other sections.
    pub(super) sources: Vec<Given>,
    pub(super) runs: Runs,
    /// Something its node instances read is new since its last run began, beside what arrives and
    /// what was set at its input nodes or asked of it: a knob, what a switch made otherwise, all
    /// before the first.
    pub(super) anew: bool,
    /// What a run finished, per source node instance, not given yet: pipelines are being compiled
    /// anew ([`Line::paused`]).
    pub(super) finished: Option<Vec<Finished>>,
    /// Of what it finishes next, the first made of news ([`Given::renewed`]).
    pub(super) new: Vec<(String, u32)>,
    /// The links its gates opened.
    pub(super) links: Arc<crate::gate::Links>,
}

impl SectionPipeline {
    /// It has run nothing ([`CompiledPipeline::begin_anew`]).
    pub(super) fn begin_anew(&mut self) -> Result<(), String> {
        let SectionPipeline { compiled, sources: _, runs: _, anew, finished, new, links } = self;
        (*anew, *finished, *new) = (true, None, vec![]);
        crate::gate::opening_into(links, || compiled.begin_anew())
    }

    /// One step of the section `shared`: a run, where it has a next value ([`Runs`]) and a section
    /// reading it wants that ([`Line::is_wanted`]) or another section asks it for something it has
    /// not heard yet ([`crate::asking`]), or it only says what a node instance wants
    /// ([`Line::says`]) and something it says that by is new, or it goes on with a run left, wanted
    /// as that was, or a node instance asked to be called by now ([`crate::Timer`]), whoever has room
    /// (while all that keep something wait for such a call, room alone makes it run for none:
    /// [`Runs::Timed`]);
    /// what it finished given at once. Its pipeline reads the producers it takes
    /// values from as the caller's does.
    ///
    /// With no next value to make, or none wanted, it runs for a section it owes one
    /// ([`Line::owes`]), on what it holds and taking nothing: that section alone is given what it
    /// gave last, under the number that had. Gates, which hold none, are owed it themselves.
    fn step(&mut self, shared: &Shared) -> Step {
        let runs = match self.runs {
            Runs::Timed if self.compiled.awaits_calls() => Runs::OnNews,
            Runs::Timed => Runs::Always,
            runs => runs,
        };
        // Seen with its own line free. What is asked after this wakes it again.
        let asked = self.compiled.is_asked() || self.compiled.feeds().iter().any(|f| f.any(Queue::own_waits));
        let asked_anew = self.compiled.is_asked_anew();
        // The producers it reads start once it is started, no value of theirs waited for by a run.
        let start = {
            let line = shared.lock();
            line.started && (runs != Runs::Always || line.waits_first)
        };
        if start {
            self.compiled.start_producers();
        }
        let heard = self.compiled.has_news();
        let news = runs == Runs::Always || heard;
        let line = shared.lock();
        if line.held() {
            return Step::Waits;
        }
        if self.finished.is_some() {
            drop(line);
            self.give_finished(shared);
            return Step::Gave;
        }
        if line.queues.values().all(|q| q.unread) && !line.says {
            return Step::Waits;
        }
        let mut line = line;
        let otherwise = runs == Runs::OnNews && (self.anew || asked_anew || !line.set.is_empty());
        // What a node instance wants goes by all the section reads, whichever pace that comes at.
        let asked = asked || line.says && (heard || self.anew);
        let next = self.compiled.goes_on_with_a_run() || asked || self.compiled.is_due() || (news || otherwise) && line.is_wanted();
        let again = !next && !otherwise && runs != Runs::Always && line.owes();
        if line.failed.is_some() || !(next || again) {
            return Step::Waits;
        }
        if again && runs == Runs::OnArrival {
            let owed = line.owed();
            drop(line);
            self.compiled.feeds().iter().for_each(|f| f.owe(&owed));
            return Step::Waits;
        }
        let told = owed_of(&self.sources, &line);
        line.again = again;
        line.in_run = true;
        line.begun += 1;
        let set = line.taken();
        self.compiled.hands_there(taken_there(&self.sources, &line));
        let begun_again = std::mem::take(&mut line.begun_again);
        drop(line);
        self.take(set);
        let given = std::mem::take(&mut self.anew) || asked_anew;
        if again {
            self.compiled.takes_nothing_next();
        }
        self.compiled.owes_told(told, again);
        // After what was set: given whole since, it is for what began.
        for b in begun_again {
            if let Some(s) = self.sources.iter().find(|s| s.instance == b.instance) {
                self.compiled.leave_out_before(&Begun { instance: s.of.clone(), ..b });
            }
        }
        let out = self.run();
        let restarted = self.compiled.restarted();
        let mut news = self.compiled.take_news();
        news.given |= given;
        // Who was told in it takes what was new after.
        self.anew |= !again && (given || heard) && self.compiled.told_any();
        self.new = renewed(&self.sources, &news);
        let mut line = shared.lock();
        line.in_run = false;
        line.restarted.extend(restarted);
        if out.is_ok() {
            line.labels = self.compiled.labels();
        }
        match out {
            Ok(finished) if line.paused || !line.has_pipeline => self.finished = Some(finished),
            Ok(finished) => shared.give(line, &self.sources, &finished, (&[], &std::mem::take(&mut self.new))),
            Err(f) => {
                line.failed = Some(f);
                drop(line);
                // Readers waiting for something new take the failure.
                shared.joined();
            }
        }
        Step::Ran
    }

    /// What it finished and has not given yet joins what waits on `shared`, its line.
    pub(super) fn give_finished(&mut self, shared: &Shared) {
        if let Some(finished) = self.finished.take() {
            shared.give(shared.lock(), &self.sources, &finished, (&[], &std::mem::take(&mut self.new)));
        }
    }

    /// Its input nodes take what the caller set at them ([`Line::set`]), each found a value of
    /// its node instance as it was set (of changes, all set since, joined; one of changes set
    /// nothing holds the empty value, as its pipeline left it after its last run:
    /// [`crate::CompiledPipeline::next_values`]); those of a failed pipeline nothing. With the
    /// labels they have with it.
    fn take(&mut self, (set, entered, whole): Set) {
        if self.compiled.failure().is_some() {
            return;
        }
        self.anew |= !set.is_empty();
        self.compiled.given_whole_next(whole);
        for i in &set {
            if let Some((element, words)) = &i.words {
                self.compiled.give_input(&i.name, element, words.one(), Labelled::Unasked).expect("checked where it was set");
            }
            for (field, v) in &i.fields {
                self.compiled.give_input_field(&i.name, field, *v, Labelled::Unasked).expect("checked where it was set");
            }
        }
        self.compiled.enter_labels(entered);
    }

    /// One run of its pipeline: per source node instance, what it hands on.
    fn run(&mut self) -> Result<Vec<Finished>, Failure> {
        let values = self.compiled.next_values()?;
        let compiled = &mut self.compiled;
        let mut words = |gift: &Gift| match gift {
            Gift::Stored(name) => {
                let of = values.iter().find(|o| o.name == *name).expect("every asynchronous output is stored");
                let handed = of.lives.as_ref().map_or_else(|| Crossing::Words(of.words.clone()), |l| compiled.there(l));
                Ok((handed, of.extent))
            }
            Gift::Open(ids, values, empties) => compiled.closure_words(ids, values, empties).map(|w| (Crossing::Words(w.into()), None)),
        };
        let mut all = vec![];
        for s in self.sources.iter().filter(|s| s.is_made()) {
            all.push((s.instance.clone(), s.each_made().map(|g| g.map_or_else(|| Ok(unmade()), &mut words)).collect::<Result<_, _>>()?));
        }
        let beside = |s: &Given| {
            let labels = self.compiled.gift_labels(&s.of, &s.gifts, &[]);
            let kept = self.compiled.keeps_gifts(&s.instance, &s.of, &s.gifts, &labels);
            Mark { labels, kept, ..self.compiled.mark_of(&s.of, &s.told) }
        };
        let marks: Vec<Mark> = self.sources.iter().filter(|s| s.is_made()).map(beside).collect();
        Ok(all.into_iter().zip(marks).map(|((instance, words), mark)| (instance, words, mark)).collect())
    }
}

/// The caller's section as the producer of the producers reading it: what its runs give them.
pub(crate) struct Gives {
    pub(super) shared: Arc<Shared>,
    /// Its source node instances read by producers.
    pub(super) sources: Vec<Given>,
}

impl Gives {
    /// Whether `instance` is one of its sources.
    pub(crate) fn gives(&self, instance: &str) -> bool {
        self.sources.iter().any(|s| s.instance == instance)
    }

    /// The names of the caller's outputs it gives.
    pub(crate) fn names(&self) -> impl Iterator<Item = &String> {
        self.gifts().filter_map(Gift::stored)
    }

    /// A run of the caller's section begins: per source something made of began again since the run
    /// before ([`Line::begun_again`]), of the node instance making it.
    pub(crate) fn begins(&self) -> Vec<Begun> {
        let mut line = self.shared.lock();
        line.begun += 1;
        let of = |instance: &String| self.sources.iter().find(|s| s.instance == *instance).map(|s| s.of.clone());
        std::mem::take(&mut line.begun_again).into_iter().filter_map(|b| Some(Begun { instance: of(&b.instance)?, ..b })).collect()
    }

    /// What its readers take where it lives ([`taken_there`]).
    pub(crate) fn taken_there(&self) -> HashMap<String, Arc<dyn Backend>> {
        taken_there(&self.sources, &self.shared.lock())
    }

    /// Input node `input` of the caller's section is given whole.
    pub(crate) fn given_whole(&self, input: &str) {
        self.shared.lock().given_whole(input);
    }

    /// Its sources its pipeline makes.
    fn made(&self) -> impl Iterator<Item = &Given> {
        self.sources.iter().filter(|s| s.is_made())
    }

    /// What it gives.
    pub(crate) fn gifts(&self) -> impl Iterator<Item = &Gift> {
        self.sources.iter().flat_map(|s| &s.gifts)
    }

    /// Per source made, the node instance making it, what it gives of it, and those that can be told
    /// it is made of ([`Given::told`]).
    pub(crate) fn sources(&self) -> impl Iterator<Item = (&String, &[Gift], &[String])> {
        self.made().map(|s| (&s.of, &s.gifts[..], &s.told[..]))
    }

    /// The node instances to be told that a producer reading what they give begins over
    /// ([`owed_of`]).
    pub(crate) fn owed_of(&self) -> Vec<String> {
        owed_of(&self.sources, &self.shared.lock())
    }

    /// After a run: per source made, the words of each output it gives ([`Gift`]) join the values
    /// waiting for each producer reading it, as those a producer finished do. `beside`: per source,
    /// what goes beside its value, and whether it is what the run before gave, kept: that is new to
    /// nobody, so a producer owed it is given it, it alone ([`Queue::owe`]), and where none is, its words are
    /// not made. `news`: what was new in the run; a value kept is made of none.
    pub(crate) fn give(&self, news: &News, beside: Vec<(Mark, bool)>, mut words: impl FnMut(&Gift) -> Words) {
        let mut kept = vec![];
        let finished: Vec<Finished> = self.made().zip(beside).filter_map(|(s, (mark, again))| {
            if again {
                kept.push(s.instance.clone());
                if !s.is_owed(&self.shared.lock()) {
                    return None;
                }
            }
            let value = s.each_made().map(|g| g.map_or_else(unmade, &mut words)).collect();
            Some((s.instance.clone(), value, mark))
        }).collect();
        self.shared.give(self.shared.lock(), &self.sources, &finished, (&kept, &renewed(&self.sources, news)));
    }

    /// Per source node instance, the values every producer reading it took so far ([`Taken`]).
    pub(crate) fn arrived(&self) -> Vec<(String, Taken)> {
        self.shared.arrived()
    }

    /// Per source node instance, the most values any producer reading it lost, replaced untaken.
    pub(crate) fn replaced(&self) -> Vec<(String, u64)> {
        self.shared.per_instance(|q| Some(q.replaced), u64::max)
    }
}

/// The line of a producer some pipeline reads, as that pipeline sees it: the line and the
/// queues on it this pipeline takes from.
#[derive(Clone)]
pub(crate) struct Feed(pub(super) Arc<Shared>, pub(super) Vec<(String, Reader)>);

/// The same queues of the same line.
impl PartialEq for Feed {
    fn eq(&self, other: &Feed) -> bool {
        Arc::ptr_eq(&self.0, &other.0) && self.1 == other.1
    }
}


impl Feed {
    /// At the start of a run of its reader: tells the producer its reader runs and takes the
    /// oldest value waiting in each of the reader's queues (of changes, every one:
    /// [`Queue::take`]), of those made since what the reader awaits (`known`); per arriving node
    /// instance a value was taken for, what goes beside it, in `taken`; the producer's failure, if
    /// it failed. `kept`: the run may be left, what it took to be taken again ([`Feed::left`]).
    /// `anew`: the arriving node instances that hand on another value than in the run before, one
    /// that arrived or none where what they held is held no more; `news`: those of them made of
    /// news.
    pub(crate) fn next(&self, known: &Known, taken: &mut Vec<(String, Mark)>, (anew, news): (&mut Vec<String>, &mut News), kept: bool) -> Option<Failure> {
        let mut locked = self.0.lock();
        let line = &mut *locked;
        line.started = true;
        for key in &self.1 {
            let queue = line.queues.get_mut(key).expect("made with the arriving node instance");
            let takes = |since: &Since| known.takes(&key.0, since);
            // What it holds, were it waiting now, would not be taken: it is held no more.
            if queue.took.take_if(|since| !takes(since)).is_some() {
                queue.lost = true;
                anew.push(key.0.clone());
            }
            // Going on with a run left, it takes what that took, and nothing where that took none.
            let took = match std::mem::take(&mut queue.left) {
                true => queue.again.take().filter(|(_, mark)| takes(&mark.since)),
                false => queue.take(takes),
            };
            queue.kept = took.clone().filter(|_| kept);
            queue.held = took.map(|(words, mark)| {
                let first = line.first.get(&key.0);
                // Given again, or made for who was told, it is none of the source's news, but what
                // state that lacked it is made of now is.
                let again = !mark.kept && (mark.told || mark.number.1 <= queue.number.1);
                let goes_on = || first.and_then(|f| f.last()).map_or(0, |f| f.1);
                let brought = brings(first, queue.number.1, mark.number.1).or_else(|| again.then(goes_on));
                news.arrived.extend(brought.map(|on| (key.0.clone(), on)));
                queue.number = mark.number;
                queue.took = Some(mark.since.clone());
                if !mark.kept {
                    anew.push(key.0.clone());
                }
                taken.push((key.0.clone(), mark));
                words
            });
        }
        self.0.rouse(&locked);
        locked.fails().cloned()
    }

    /// Whether its reader reads what its own node instance made, took or is told here
    /// ([`super::queue::Reads::Own`]).
    pub(super) fn is_own(&self) -> bool {
        self.any(|q| q.reads() == Reads::Own)
    }

    /// Whether nothing its reader takes of it makes it run ([`Queue::runs_nobody`]).
    pub(super) fn runs_nobody(&self) -> bool {
        !self.any(|q| !q.runs_nobody())
    }

    /// Whether `is` holds of any of its reader's queues. A section begun in a switch has none yet,
    /// and is asked for nothing until they are made ([`super::sectioned::Split::remake`]).
    pub(super) fn any(&self, is: impl Fn(&Queue) -> bool) -> bool {
        let line = self.0.lock();
        self.1.iter().any(|key| line.queues.get(key).is_some_and(&is))
    }

    /// Whether what its reader took last is of the newest its producer made ([`Line::newest`]), and
    /// where it is, whether the producer gave all of it at all. What nothing reads, and what makes
    /// nobody run, is not asked.
    pub(super) fn holds_newest(&self) -> Option<bool> {
        let line = self.0.lock();
        let read = self.1.iter().filter_map(|key| Some((&key.0, line.queues.get(key).filter(|q| !q.unread && !q.runs_nobody())?)));
        read.map(|(instance, q)| match line.newest(instance) {
            // Of a source that never gave a value nothing is lacking.
            _ if q.lacks() && line.gave(instance) => None,
            Some(first) => (q.number.1 >= first).then_some(true),
            None => Some(false),
        }).try_fold(true, |all, one| Some(all && one?))
    }

    /// `owed` is owed its reader ([`Queue::owe`]), the producer woken where it has it to give.
    fn owe(&self, owed: &Owed) {
        let mut line = self.0.lock();
        for key in &self.1 {
            line.queues.get_mut(key).into_iter().for_each(|q| q.owe(owed));
        }
        if line.owes() {
            self.0.rouse(&line);
        }
    }

    /// The state of node instances `lacking` began again, made of changes that wait at the places
    /// `way`, of the first on it `constants`, whose producers make them of nothing that is given
    /// again. What waits on the way, or is being made for it, is none for them, and those producers
    /// owe it once more, none for `others`, who took it. No run of theirs begins meanwhile, so
    /// nothing they give is passed over on the way nor given twice.
    pub(crate) fn begin_again_along(way: &[Feed], constants: &[Feed], lacking: &NodeInstances, others: &NodeInstances) {
        let owed = Owed { but: others.clone(), lacking: lacking.clone(), since: None };
        for f in constants {
            f.0.lock().asked += 1;
            f.begin_again(lacking);
            f.owe(&owed);
        }
        way.iter().filter(|f| !constants.contains(f)).for_each(|f| f.begin_again(lacking));
        for f in constants {
            let mut line = f.0.lock();
            line.asked -= 1;
            f.0.rouse(&line);
        }
    }

    /// The run of its reader is left: the next takes what it took, and nothing that came since.
    pub(crate) fn left(&self) {
        let mut line = self.0.lock();
        for key in &self.1 {
            let queue = line.queues.get_mut(key).expect("made with the arriving node instance");
            (queue.again, queue.left) = (queue.kept.take(), true);
        }
    }

    /// What its reader took of it, now or before, is held no more where what the reader awaits since
    /// (`known`) says that were it waiting it would not be taken: its arriving node instances, in
    /// `anew`.
    pub(crate) fn drop_stale(&self, known: &Known, anew: &mut Vec<String>) {
        let mut line = self.0.lock();
        for key in &self.1 {
            let queue = line.queues.get_mut(key).expect("made with the arriving node instance");
            if queue.took.take_if(|since| !known.takes(&key.0, since)).is_some() {
                (queue.held, queue.lost) = (None, true);
                anew.push(key.0.clone());
            }
        }
    }

    /// The changes waiting in its queues, or being made for them, are none for `instances`, whose
    /// state began again ([`Queue::begin_again`]); nor are those the producer's late edges and
    /// input nodes hold.
    pub(crate) fn begin_again(&self, instances: &NodeInstances) {
        let mut line = self.0.lock();
        let begun = line.begun;
        for key in &self.1 {
            if let Some(queue) = line.queues.get_mut(key) {
                queue.begin_again(instances, begun);
            }
            line.begins_again(&key.0, instances);
        }
    }

    /// What was taken for arriving node instance `instance` changes nothing.
    pub(crate) fn takes_no_change(&self, instance: &str) {
        let mut line = self.0.lock();
        for key in self.1.iter().filter(|k| k.0 == instance) {
            line.queues.get_mut(key).expect("made with the arriving node instance").takes_no_change();
        }
    }

    /// Before a run of a reader that waits for something new: tells the producer its reader
    /// runs, taking nothing; the producer's failure, if it failed.
    pub(crate) fn start(&self) -> Option<Failure> {
        let mut line = self.0.lock();
        if !line.started {
            line.started = true;
            self.0.rouse(&line);
        }
        line.fails().cloned()
    }

    /// Whether something new waits in any of its reader's queues ([`Queue::has_news`]), or the
    /// producer failed (its reader runs to take the failure).
    pub(crate) fn has_news(&self) -> bool {
        self.any(Queue::has_news) || self.0.lock().fails().is_some()
    }
}

impl crate::model::Newer for Feed {
    fn waits(&self) -> bool {
        self.has_news()
    }
}

/// The producers a pipeline holding these arriving node instances reads, each once: of those
/// arriving node instances something in it reads an output of (`read`).
pub(crate) fn feeds(arrivals: &[Arrival], read: &HashSet<(String, usize)>) -> Vec<Feed> {
    let mut feeds: Vec<Feed> = vec![];
    for a in arrivals.iter().filter(|a| read.iter().any(|(instance, _)| *instance == a.instance)) {
        let key = (a.instance.clone(), a.reader.clone());
        match feeds.iter_mut().find(|f| Arc::ptr_eq(&f.0, &a.shared)) {
            Some(f) => f.1.push(key),
            None => feeds.push(Feed(a.shared.clone(), vec![key])),
        }
    }
    feeds
}

/// A producer's node instance as a section reading it sees it: the system's node instance handing
/// on what arrived.
pub(crate) struct Arrival {
    pub(crate) instance: String,
    pub(super) ports: Vec<Port>,
    pub(super) outs: Vec<Out>,
    /// Per output, for open functions, what they are made over: the reading pipeline
    /// makes them again ([`Arrival::opened`]); the arriving node instance writes no such output.
    pub(super) opened: Vec<Option<HandedClosure>>,
    pub(super) shared: Arc<Shared>,
    pub(super) reader: Reader,
    /// For an observed edge a producer reads: the observation's name.
    pub(crate) observed: Option<String>,
    /// Read as a value, an output another section makes, or an edge observed there: in a run in
    /// which nothing arrived it holds the last value that did (the empty value before the first),
    /// under the number that one had; of a type whose values are changes, the empty value (no
    /// change twice).
    pub(crate) holds: bool,
    /// How the section reads it.
    pub(crate) reads: Reads,
    /// What its values are made of through the whole pipeline.
    pub(crate) of: ComesFrom,
}

/// What the values of an arriving node instance are made of, through the whole pipeline.
#[derive(Clone, Default)]
pub(crate) struct ComesFrom {
    /// The node instances of the reading section whose values, given to other sections, its values
    /// are made of: it is what comes back of them.
    pub(crate) back: Vec<String>,
    /// Every node instance its values are made of, of whatever sections.
    pub(crate) behind: Vec<String>,
    /// The input nodes its values are made of through node instances holding no state, of whatever
    /// sections: given again, they fill again the state made of it.
    pub(crate) fills: Vec<String>,
    /// Its values are made of those input nodes alone, and of what is always the same
    /// ([`Node::always_the_same`]), or given again by who makes it (`constants`): given again,
    /// they make again all of them.
    pub(crate) again: bool,
    /// Where so, every place on the way from those input nodes where its values wait, itself
    /// among them, what comes before another before it: their lines and queues.
    pub(crate) way: Vec<Feed>,
    /// The first places on the way of changes made of nothing given again, by a section that
    /// stands: it gives them again to a section owed them ([`Line::owes`]).
    pub(crate) constants: Vec<Feed>,
}

/// Made only by the system, from an [`Arrival`].
fn made_by_the_system(_: &crate::Knobs) -> Box<dyn DynInstance> {
    unreachable!("an arriving node instance is made by the system")
}

impl Arrival {
    /// Its declaration: one function, once a run, writing every output, with no code of
    /// its own, so run by any native API.
    pub(crate) fn node(&self, lib: &Library) -> Node {
        let apis: Vec<&'static str> = lib.native_apis();
        let writes = |open: bool| -> Vec<Write> {
            self.outs
                .iter()
                .enumerate()
                .filter(|&(_, &how)| (how == Out::Callable) == open)
                .map(|(port, &how)| Write::Output { port, how })
                .collect()
        };
        // Holding whole states alone, it gives in a run nothing arrived in what it gave before: it
        // is not run, and its slots keep what they hold, so a state held costs no copy a run. A
        // value arriving, or one held no more, has it run ([`Feed::next`]).
        let states = self.holds && !self.outs.contains(&Out::Callable) && changes(&self.ports, &self.opened).iter().all(Option::is_none);
        let mut functions = vec![FnDecl {
            writes: writes(false),
            apis: apis.clone(),
            pure: states,
            ..FnDecl::new("arrive", Domain::Once)
        }];
        // Open functions arriving are those of the node instances the reading pipeline makes again
        // ([`Arrival::opened`]); the arriving node instance's own stands for them and is never
        // called.
        if self.outs.contains(&Out::Callable) {
            functions.push(FnDecl { writes: writes(true), apis, ..FnDecl::new("arrived", Domain::Open) });
        }
        Node {
            outputs: self.ports.iter().cloned().map(Port::handed_on).collect(),
            functions,
            doc: "Hands on what an asynchronous producer finished.",
            ..Node::new(crate::instance_maker(made_by_the_system))
        }
    }

    /// Per output carrying open functions: its index, what they are made over, and where their
    /// state words arrive.
    pub(crate) fn opened(&self) -> Vec<(usize, HandedClosure, Tap)> {
        self.opened
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let tap = Tap::Queue(Waiting { shared: self.shared.clone(), key: (self.instance.clone(), self.reader.clone()), at: i });
                Some((i, c.clone()?, tap))
            })
            .collect()
    }

    pub(crate) fn receiver(&self) -> Box<dyn DynInstance> {
        Box::new(Receiver {
            instance: self.instance.clone(),
            reader: self.reader.clone(),
            stored: self
                .ports
                .iter()
                .zip(&self.outs)
                .map(|(p, &how)| (how != Out::Callable).then(|| p.stored.expect("checked: stored")))
                .collect(),
            shared: self.shared.clone(),
            extents: vec![],
            last: self.holds.then_some(None),
            number: (0, 0),
            there: vec![],
            changes: changes(&self.ports, &self.opened).iter().map(Option::is_some).collect(),
        })
    }
}

struct Receiver {
    instance: String,
    reader: Reader,
    /// Per output, its stored form (none: open functions, handed on to the node instances made
    /// again).
    stored: Vec<Option<Stored>>,
    shared: Arc<Shared>,
    /// The grids the values it handed on last were written over, where they were.
    extents: Vec<Option<[u32; 2]>>,
    /// Where it holds the last value that arrived ([`Arrival::holds`]): that value, if one did.
    last: Option<Option<Vec<Words>>>,
    /// Per output, whether its type's values are changes: one held is not handed on again.
    changes: Vec<bool>,
    /// The number of the value that arrived last: a value held keeps it.
    number: (u64, u64),
    /// Per output its last call was given where it lives, that ([`arrived_there`]).
    there: Vec<(usize, There)>,
}

/// What the last call of `instance`, where it hands on what arrives, was given where it lives, by
/// output: its pipeline holds it there. None: it is no such node instance.
pub(crate) fn arrived_there(instance: &mut dyn DynInstance) -> Option<Vec<(usize, There)>> {
    Some(std::mem::take(&mut instance.as_any_mut().downcast_mut::<Receiver>()?.there))
}

/// Per output of `instance`, which hands on what arrives, the back end that alone reads it here,
/// `reads`: whoever gives it goes by that from its next run on ([`taken_there`]).
pub(crate) fn takes_there(instance: &dyn DynInstance, reads: Vec<Option<Arc<dyn Backend>>>) {
    let Some(r) = instance.as_any().downcast_ref::<Receiver>() else { return };
    if let Some(queue) = r.shared.lock().queues.get_mut(&(r.instance.clone(), r.reader.clone())) {
        queue.there = reads.iter().map(|b| b.as_ref().map(Arc::downgrade)).collect();
    }
}

/// The outputs, by name, that `sources` give over `line` to sections all reading them on one back
/// end alone, with that: made on it too, they are handed on where they live.
fn taken_there(sources: &[Given], line: &Line) -> HashMap<String, Arc<dyn Backend>> {
    let mut all: HashMap<String, Option<Arc<dyn Backend>>> = HashMap::new();
    for s in sources {
        let queues = || s.readers.iter().filter_map(|r| line.queues.get(&(s.instance.clone(), r.clone()))).filter(|q| !q.unread);
        for (i, gift) in s.gifts.iter().enumerate() {
            let Some(name) = gift.stored() else { continue };
            for q in queues() {
                // While a switch gives the node instance more outputs, a reader's list may be of those
                // before: of one it does not have it is not known where it is read.
                let here = q.there.get(i).and_then(Option::as_ref).and_then(Weak::upgrade);
                let on = all.entry(name.clone()).or_insert_with(|| here.clone());
                if !on.as_ref().zip(here.as_ref()).is_some_and(|(a, b)| Arc::ptr_eq(a, b)) {
                    *on = None;
                }
            }
        }
    }
    all.into_iter().filter_map(|(name, on)| Some((name, on?))).collect()
}

/// `old`, a node instance object a pipeline takes over, hands on what arrives where `new`, the one
/// made for that pipeline, does, if it hands on such: its producer may be another one, started
/// since.
pub(crate) fn arrive_as(old: &mut dyn DynInstance, new: &dyn DynInstance) {
    if let (Some(old), Some(new)) = (old.as_any_mut().downcast_mut::<Receiver>(), new.as_any().downcast_ref::<Receiver>()) {
        (old.shared, old.reader) = (new.shared.clone(), new.reader.clone());
    }
}

impl DynInstance for Receiver {
    fn call(&mut self, _: usize, io: &mut Io) {
        let arrived = {
            let mut line = self.shared.lock();
            let queue = line
                .queues
                .get_mut(&(self.instance.clone(), self.reader.clone()))
                .expect("made with the arriving node instance");
            self.number = queue.number;
            if std::mem::take(&mut queue.lost) && let Some(last) = &mut self.last {
                *last = None;
            }
            queue.held.take()
        };
        let fresh = arrived.is_some();
        let arrived = match &mut self.last {
            Some(last) if arrived.is_none() => last.clone(),
            Some(last) => {
                last.clone_from(&arrived);
                arrived
            }
            None => arrived,
        };
        self.extents.clear();
        self.there.clear();
        for (i, stored) in self.stored.iter().enumerate() {
            let (words, extent) = match &arrived {
                Some(a) if fresh || !self.changes[i] => (Some(&a[i].0), a[i].1),
                _ => (None, None),
            };
            let Some(stored) = stored else {
                self.extents.push(None);
                continue;
            };
            if !io.wants(i) {
                self.extents.push(None);
                continue;
            }
            match words {
                Some(Crossing::There(there)) => self.there.push((i, there.clone())),
                Some(Crossing::Words(words)) => io.outputs[i] = Some((stored.download)(words, None, stored.held)),
                None => io.outputs[i] = Some((stored.download)(&[], None, stored.held)),
            }
            self.extents.push(extent);
        }
    }

    fn extents(&self) -> Vec<Option<[u32; 2]>> {
        self.extents.clone()
    }

    fn number(&self) -> Option<(u64, u64)> {
        (self.number.1 != 0).then_some(self.number)
    }

    fn begin_anew(&mut self) -> Result<(), String> {
        (self.extents, self.there, self.number) = (vec![], vec![], (0, 0));
        self.last.iter_mut().for_each(|last| *last = None);
        Ok(())
    }
}

/// A source node instance read asynchronously as its producer gives it.
#[derive(Clone)]
pub(super) struct Given {
    pub(super) instance: String,
    /// The node instance making it: itself, but where `instance` stands for an output or an
    /// observation.
    pub(super) of: String,
    /// What it hands on per output read so.
    pub(super) gifts: Vec<Gift>,
    /// The sections reading it.
    pub(super) readers: Vec<Reader>,
    /// Per one of them, whether its pipeline makes it ([`super::demand`]).
    pub(super) made: Vec<bool>,
    /// The arriving node instances of its part its values are made of, each with whether what
    /// arrives there is made of its values too ([`super::sectioned::Split`] says them).
    pub(super) made_of: Vec<(String, bool)>,
    /// How many other node instances give sections values made of its own that its own are made of.
    pub(super) round: u32,
    /// The node instances of its section its values are made of, through others holding no state, that
    /// can be told that readers begin over ([`crate::Anew`]), by id.
    pub(super) told: Vec<String>,
}

/// Of `sources`, given over `line`, the node instances to be told that a section reading them begins
/// over: those that can be, of what one is owed.
fn owed_of(sources: &[Given], line: &Line) -> Vec<String> {
    sources.iter().filter(|s| !s.told.is_empty() && s.is_owed(line)).flat_map(|s| s.told.iter().cloned()).collect()
}

/// Of `sources`, those whose values are made of what is new in a run, `news` ([`Given::renewed`]).
fn renewed(sources: &[Given], news: &News) -> Vec<(String, u32)> {
    match news.given || !news.arrived.is_empty() {
        true => sources.iter().filter_map(|s| Some((s.instance.clone(), s.renewed(news)?))).collect(),
        false => vec![],
    }
}

impl Given {
    /// Where its values are made of what is new in a run, `news`, through how many sections more
    /// that goes on of those its values come back to. A value made of the ones before it is never
    /// the last: news goes once through every section on such a ring, and no further.
    fn renewed(&self, news: &News) -> Option<u32> {
        let through = |(instance, on): &(String, u32)| match self.made_of.iter().find(|m| m.0 == *instance)?.1 {
            true => on.checked_sub(1),
            false => Some(self.round),
        };
        news.given.then_some(self.round).max(news.arrived.iter().filter_map(through).max())
    }

    /// Whether its pipeline makes any of it.
    pub(super) fn is_made(&self) -> bool {
        self.made.contains(&true)
    }

    /// Whether a section reading it that is read is owed what it gave.
    fn is_owed(&self, line: &Line) -> bool {
        let owed = |r: &Reader| line.queues.get(&(self.instance.clone(), r.clone())).is_some_and(|q| !q.unread && q.is_owed());
        self.readers.iter().any(owed)
    }

    /// Each thing it hands on, where it is made.
    fn each_made(&self) -> impl Iterator<Item = Option<&Gift>> {
        self.gifts.iter().zip(&self.made).map(|(g, &made)| made.then_some(g))
    }

    /// What run number `run` finished of it, `value` (none: it makes none of it), joins what waits
    /// on `line` for each section reading it. For a
    /// section nobody reads, one not made whole is none, and what waits is none any more: read
    /// again, that section starts with a value made from then on, what it makes of them starting
    /// over ([`super::demand`]). Given `again`, it joins what waits for those owed it; else, where
    /// `new`, it is the first made of news ([`Line::begins`]), but where it is one kept
    /// ([`Mark::kept`]), made of none.
    fn join(&self, line: &mut Line, value: Option<(&Vec<Words>, &Mark)>, run: u64, (again, new): (bool, Option<u32>)) {
        let whole = !self.made.contains(&false);
        let kept = again || value.is_some_and(|(_, mark)| mark.kept);
        let number = value.map(|_| line.number(&self.instance, kept));
        if let (Some(number), Some(on), false) = (number, new, kept) {
            line.begins(&self.instance, number, on);
        }
        for r in &self.readers {
            let queue = line.queues.get_mut(&(self.instance.clone(), r.clone())).expect("made with what gives it");
            if again && !queue.is_owed() {
                if queue.unread && !whole {
                    queue.clear();
                }
                continue;
            }
            match value.filter(|_| whole || !queue.unread) {
                Some((words, mark)) => {
                    let (mut words, mut mark) = (words.clone(), queue.finished(mark.clone(), run));
                    if again {
                        mark = queue.owed(mark);
                    }
                    mark = queue.as_owed(&mut words, mark);
                    mark.number = number.map_or((0, 0), |n| (n, n));
                    queue.put(words, mark);
                }
                None => queue.clear(),
            }
        }
    }
}

/// The words of what is not made, of a value something of which is: none, as where nothing arrived.
fn unmade() -> Words {
    Words::default()
}

/// Where a reading pipeline takes the state words of open functions that arrived.
pub(crate) enum Tap {
    /// The value its section took this run of a producer's line, at one output.
    Queue(Waiting),
    /// What its input node of this name was given last: they are made over node instances of
    /// another machine's section of the pipeline, their words given as any value entering
    /// ([`crate::far`]).
    Input(String),
    /// What the run of a far machine, the node instance of this id, gave as it ended, within the
    /// run: the open function of this number among those it gives.
    Run(String, usize),
}

/// Where a value waits on a producer's line: the queue of one reader, and the output.
pub(crate) struct Waiting {
    shared: Arc<Shared>,
    key: (String, Reader),
    at: usize,
}

impl Tap {
    /// The arriving node instance whose queue it takes from, if it does, and which of its outputs.
    pub(crate) fn arriving(&self) -> Option<(&str, usize)> {
        match self {
            Tap::Queue(w) => Some((&w.key.0, w.at)),
            Tap::Input(_) | Tap::Run(..) => None,
        }
    }

    /// Of a producer's line: the words that arrived this run, if any did (taken: once a run); none
    /// of open functions the producer did not make ([`unmade`]). Read as a value, they are a whole
    /// state, held between arrivals as any ([`Arrival::holds`]) in `last`: in a run in which none
    /// arrived, those that did last, unless made before a switch the section now awaits.
    pub(crate) fn take(&self, last: &mut Option<Arc<[u32]>>) -> Option<Arc<[u32]>> {
        let Tap::Queue(Waiting { shared, key, at }) = self else { return None };
        let mut line = shared.lock();
        let queue = line.queues.get_mut(key).expect("made with the arriving node instance");
        let fresh = queue.held.as_mut().map(|held| std::mem::take(&mut held[*at].0).words().clone()).filter(|words| !words.is_empty());
        if !matches!(queue.by, ReadBy::Edge { to_gates: false }) || queue.reads() != Reads::Values {
            return fresh;
        }
        if fresh.is_some() {
            last.clone_from(&fresh);
        } else if queue.lost {
            *last = None;
        }
        last.clone()
    }
}
