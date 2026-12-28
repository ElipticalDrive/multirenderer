//! A source outside the pipeline: whatever gives an input node its values and hears what the
//! input's readers want ([`Source`]). It is a task of the pipeline's scheduler ([`Sourced`]), run
//! while its request is not answered: when what is wanted becomes another, when its readers begin
//! over, and when whoever made it says that something changed for it ([`Sourced::rouse`]). So it
//! answers between two runs of the pipeline and while none is asked for. What it gives waits for
//! the pipeline's next run, which sets it at the input node, what the source says of it beside it.
//!
//! Deterministic, it runs as every task does: once at most where a run of the pipeline begins,
//! before the run, so what it gives for a request is in the run after the one that made the request.
//!
//! A source in another process stands at the far end of the same line ([`Sourced::far`]): the
//! request standing crosses to it where it has not heard it ([`Sourced::crosses`]), and what it
//! gives arrives ([`Sourced::arrive`]), both whenever whoever holds the connection carries them
//! ([`crate::CompiledPipeline::carry`]), a run asked for or not; nothing runs here for it.
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use crate::scheduler::{Scheduler, Step, Task, Work};
use crate::wire::{In, Out, Wire};

/// What stands for a source to answer: the one request of its readers together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    /// Rises by one whenever the request becomes another; an answer says which it was given for.
    pub number: u32,
    /// What the readers want, made one, in the stored form of what the input's type says back;
    /// none where they want everything. Empty: less than everything, and what is not said yet.
    pub wants: Option<Arc<[u32]>>,
    /// The readers hold nothing any more (their state started over): the next answer is what
    /// holds now, whole; of changes, what one took away standing in it as taken away, since readers
    /// that did not start over take it too. Said once.
    pub anew: bool,
}

/// What a source gives: a value of its input node, in the stored form of its type.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    /// The number of the request the source had heard when it gave this.
    pub of: u32,
    /// The value.
    pub value: Vec<u32>,
    /// What the source says of the value, in the stored form of what the type says back; empty
    /// where it says nothing.
    pub says: Vec<u32>,
}

impl Wire for Request {
    fn put(&self, m: Out) -> Out {
        let m = m.u32(self.number).u32(u32::from(self.anew));
        match &self.wants {
            None => m.u32(0),
            Some(wants) => m.u32(1).words(wants),
        }
    }

    fn take(m: &mut In) -> std::io::Result<Request> {
        let (number, anew) = (m.u32()?, m.u32()? != 0);
        let wants = if m.u32()? == 0 { None } else { Some(m.words()?.into()) };
        Ok(Request { number, wants, anew })
    }
}

impl Wire for Answer {
    fn put(&self, m: Out) -> Out {
        m.u32(self.of).words(&self.value).words(&self.says)
    }

    fn take(m: &mut In) -> std::io::Result<Answer> {
        Ok(Answer { of: m.u32()?, value: m.words()?, says: m.words()? })
    }
}

/// Where a source puts its answers while it is asked.
pub struct Answers {
    of: u32,
    given: Vec<Answer>,
}

impl Answers {
    /// Gives `value`, saying `says` of it.
    pub fn give(&mut self, value: Vec<u32>, says: Vec<u32>) {
        self.given.push(Answer { of: self.of, value, says });
    }
}

/// What gives an input node its values, outside the pipeline.
pub trait Source: Send {
    /// Asked as `wanted` stands now: gives what it has for it, none or several values, and comes
    /// back at once. What takes long it does elsewhere, and is not settled meanwhile.
    fn asked(&mut self, wanted: &Request, to: &mut Answers);
    /// Whether all that is wanted of it was given or cannot ever be. One that is not is asked
    /// again when the pipeline's next run begins, and by whoever waits for the pipeline to settle.
    fn settled(&self) -> bool {
        true
    }
}

/// The source of a line whose far end is in another process: asked nothing here.
struct Far;

impl Source for Far {
    fn asked(&mut self, _: &Request, _: &mut Answers) {}
}

/// A source at its input node, as the scheduler runs it and its maker rouses it.
pub struct Sourced {
    input: String,
    /// What its values are made of, where its maker said so; else what its input node holds.
    element: Option<crate::InputElement>,
    /// Its source is at the far end: no step of it here asks anything.
    far: bool,
    task: Task,
    /// Its pipeline's, gone with it: whoever still holds this rouses nothing, and no thread stays.
    scheduler: Weak<Scheduler>,
    source: Mutex<Box<dyn Source>>,
    line: Mutex<Line>,
}

/// What stands between a source and its pipeline.
#[derive(Default)]
struct Line {
    wanted: Request,
    /// The number of the request the source was last asked with; none: never asked.
    heard: Option<u32>,
    /// Something changed for the source since it was last asked.
    roused: bool,
    /// The source said it was not settled when last asked.
    unsettled: bool,
    /// What it gave and the pipeline has not taken.
    given: Vec<Answer>,
    /// The first request the pipeline made since it began anew: an answer of one before is none.
    since: u32,
    /// Why it crashed, not yet taken.
    failed: Option<String>,
}

impl Line {
    /// `answers` wait for the pipeline, but those of what was asked before it began anew.
    fn takes(&mut self, answers: impl IntoIterator<Item = Answer>) {
        let since = self.since;
        self.given.extend(answers.into_iter().filter(|a| a.of >= since));
    }
}

fn lock<T: ?Sized>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

impl Sourced {
    /// `source` at input node `input`, on `scheduler`; `less`: its readers want less than
    /// everything, and nothing is said yet.
    pub(crate) fn new(input: &str, source: Box<dyn Source>, less: bool, scheduler: &Arc<Scheduler>) -> Arc<Sourced> {
        Sourced::of(input, None, source, less, scheduler)
    }

    /// [`Sourced::new`], its values made of `element`.
    pub(crate) fn of(input: &str, element: Option<crate::InputElement>, source: Box<dyn Source>, less: bool, scheduler: &Arc<Scheduler>) -> Arc<Sourced> {
        let wanted = Request { wants: less.then(|| Arc::from([])), ..Request::default() };
        let line = Mutex::new(Line { wanted, ..Line::default() });
        let task = Task::on(scheduler.group(None));
        Arc::new(Sourced { input: input.into(), element, far: false, task, scheduler: Arc::downgrade(scheduler), source: Mutex::new(source), line })
    }

    /// The near end of the line of input node `input` whose source is in another process, on
    /// `scheduler`; `less` as of [`Sourced::new`].
    pub(crate) fn far(input: &str, less: bool, scheduler: &Arc<Scheduler>) -> Arc<Sourced> {
        let near = Sourced::new(input, Box::new(Far), less, scheduler);
        Arc::new(Sourced { far: true, ..Arc::into_inner(near).expect("just made") })
    }

    /// Whether its source is at the far end of its line.
    pub(crate) fn is_far(&self) -> bool {
        self.far
    }

    /// The request standing crosses to the far end, where that has not heard it yet: as a source
    /// here is asked, readers that began over said once.
    pub(crate) fn crosses(&self) -> Option<Request> {
        let mut line = lock(&self.line);
        if line.heard == Some(line.wanted.number) && !line.roused {
            return None;
        }
        (line.roused, line.heard) = (false, Some(line.wanted.number));
        let wanted = line.wanted.clone();
        line.wanted.anew = false;
        Some(wanted)
    }

    /// What the far end gave arrives: it waits for the pipeline's next run.
    pub(crate) fn arrive(&self, answer: Answer) {
        lock(&self.line).takes([answer]);
    }

    /// Its pipeline began anew: it is asked for all that holds now, less where its readers want
    /// `less`, and what it gave before is none.
    pub(crate) fn begin_anew(self: &Arc<Self>, less: bool) {
        let mut line = lock(&self.line);
        let since = line.wanted.number + 1;
        let wanted = Request { number: since, wants: less.then(|| Arc::from([])), anew: true };
        *line = Line { wanted, since, heard: line.heard, roused: true, ..Line::default() };
        drop(line);
        self.ready();
    }

    /// What its values are made of, where its maker said so.
    pub(crate) fn element(&self) -> Option<&crate::InputElement> {
        self.element.as_ref()
    }

    /// The input node it gives the values of.
    pub fn input(&self) -> &str {
        &self.input
    }

    /// It is ready to be asked; with its pipeline gone, nobody asks.
    fn ready(self: &Arc<Self>) {
        if let Some(scheduler) = self.scheduler.upgrade() {
            scheduler.rouse(self.clone());
        }
    }

    /// Something changed for the source (what it gives the values of went on): it is asked again.
    pub fn rouse(self: &Arc<Self>) {
        lock(&self.line).roused = true;
        self.ready();
    }

    /// The request becomes another by `change`, which says whether it did: the source is asked.
    fn request(self: &Arc<Self>, change: impl FnOnce(&mut Request) -> bool) {
        let mut line = lock(&self.line);
        if change(&mut line.wanted) {
            line.wanted.number = line.wanted.number.wrapping_add(1);
            drop(line);
            self.ready();
        }
    }

    /// The request standing is `request`, as it crossed from the pipeline's end, its number with
    /// it: the source is asked.
    fn hears(self: &Arc<Self>, request: Request) {
        let mut line = lock(&self.line);
        let anew = line.wanted.anew || request.anew;
        (line.wanted, line.roused) = (Request { anew, ..request }, true);
        drop(line);
        self.ready();
    }

    /// Waits until it was asked since it was last roused and since its request became another, no
    /// step of it under way: what it gave for them is there for the pipeline's next run.
    /// Deterministic, nothing: it is asked as that run begins.
    pub fn wait(self: &Arc<Self>) {
        let Some(scheduler) = self.scheduler.upgrade().filter(|s| !self.far && !s.deterministic()) else { return };
        let asked = || {
            let idle = scheduler.settled(std::iter::once(&self.task));
            let line = lock(&self.line);
            idle && !line.roused && line.heard == Some(line.wanted.number)
        };
        loop {
            let seen = scheduler.idled();
            if asked() {
                return;
            }
            // Its step may need the very core this thread holds: given up meanwhile.
            scheduler.until_idle(std::iter::once(&self.task), seen);
            std::thread::yield_now();
        }
    }

    /// Its task, where that is one of `scheduler`.
    pub(crate) fn task_of(&self, scheduler: &Arc<Scheduler>) -> Option<&Task> {
        std::ptr::eq(self.scheduler.as_ptr(), Arc::as_ptr(scheduler)).then_some(&self.task)
    }

    /// Whether it was asked as its request stands, since it was last roused, and said it was
    /// settled.
    fn answered(&self) -> bool {
        let line = lock(&self.line);
        !line.roused && !line.unsettled && line.heard == Some(line.wanted.number)
    }

    /// Its readers want `wants`, made one: a request for it stands in place of the one before.
    /// One equal to what stands changes nothing.
    pub(crate) fn wants(self: &Arc<Self>, wants: Arc<[u32]>) {
        self.request(|r| {
            let other = r.wants.as_ref() != Some(&wants);
            if other {
                r.wants = Some(wants);
            }
            other
        });
    }

    /// Whether its readers want less than everything (`less`), as the pipeline holds them now.
    pub(crate) fn wants_less(self: &Arc<Self>, less: bool) {
        self.request(|r| {
            let other = r.wants.is_some() != less;
            if other {
                r.wants = less.then(|| Arc::from([]));
            }
            other
        });
    }

    /// Its readers hold nothing any more.
    pub(crate) fn anew(self: &Arc<Self>) {
        self.request(|r| {
            r.anew = true;
            true
        });
    }

    /// A source that said it was not settled is asked again.
    pub(crate) fn poll(self: &Arc<Self>) {
        if lock(&self.line).unsettled {
            self.rouse();
        }
    }

    /// What it gave since this was last asked, oldest first, and why it crashed if it did.
    pub(crate) fn take(&self) -> (Vec<Answer>, Option<String>) {
        let mut line = lock(&self.line);
        (std::mem::take(&mut line.given), line.failed.take())
    }

    /// Whether something it gave waits to be taken.
    #[cfg(test)]
    pub(crate) fn untaken(&self) -> bool {
        !lock(&self.line).given.is_empty()
    }

    /// Whether all it has to give for what is wanted of it was given and taken, whether it is asked
    /// at its own pace or as a run begins.
    pub(crate) fn took_all(&self) -> bool {
        let line = lock(&self.line);
        line.given.is_empty() && !line.roused && !line.unsettled && line.heard == Some(line.wanted.number)
    }

    /// Whether it does nothing until something changes for it: its request is answered, it is
    /// settled and no step of it is under way; `taken`: and nothing it gave waits to be taken. A
    /// source not settled is asked again; one that heard nothing yet of what is wanted waits for
    /// that, which may come with the pipeline's next run alone (said on a far machine, say).
    /// Deterministic, it runs with that run only.
    pub(crate) fn settled(self: &Arc<Self>, taken: bool) -> bool {
        if self.far {
            let line = lock(&self.line);
            return line.heard == Some(line.wanted.number) && !(taken && !line.given.is_empty());
        }
        let Some(scheduler) = self.scheduler.upgrade().filter(|s| !s.deterministic()) else { return true };
        self.poll();
        let idle = scheduler.settled(std::iter::once(&self.task));
        let line = lock(&self.line);
        let said = line.wanted.wants.as_ref().is_none_or(|w| !w.is_empty());
        idle && !line.roused && !(line.unsettled && said) && line.heard == Some(line.wanted.number) && !(taken && !line.given.is_empty())
    }
}

impl Work for Sourced {
    fn task(&self) -> &Task {
        &self.task
    }

    fn step(&self) -> Step {
        if self.far {
            return Step::Waits;
        }
        let wanted = {
            let mut line = lock(&self.line);
            if line.heard == Some(line.wanted.number) && !line.roused {
                return Step::Waits;
            }
            (line.roused, line.heard) = (false, Some(line.wanted.number));
            let wanted = line.wanted.clone();
            line.wanted.anew = false;
            wanted
        };
        let mut to = Answers { of: wanted.number, given: vec![] };
        let mut source = lock(&self.source);
        let asked = catch_unwind(AssertUnwindSafe(|| {
            source.asked(&wanted, &mut to);
            !source.settled()
        }));
        drop(source);
        let mut line = lock(&self.line);
        if wanted.number < line.since {
            return Step::Ran;
        }
        line.takes(to.given);
        match asked {
            Ok(unsettled) => line.unsettled = unsettled,
            Err(crash) => (line.unsettled, line.failed) = (false, Some(crate::compile::panic_text(&*crash))),
        }
        Step::Ran
    }
}

/// The sources of the input nodes of a pipeline in another process, at their end of the
/// connection: whoever holds it hands them the requests that crossed
/// ([`crate::CompiledPipeline::carry`]) and what they give goes back the same way, a run asked for
/// or not. Each is asked here, on the thread calling, as a source of a pipeline is on a task.
pub struct Sources {
    scheduler: Arc<Scheduler>,
    sources: Vec<Arc<Sourced>>,
}

impl Default for Sources {
    fn default() -> Sources {
        let groups = vec![crate::topology::Cores { units: vec![], size: 1 }];
        let driven = crate::topology::Driven { groups, of: vec![], default: 0, refused: vec![] };
        Sources { scheduler: Arc::new(Scheduler::new(driven, std::iter::empty(), true)), sources: vec![] }
    }
}

impl Sources {
    /// `source` gives input node `input` its values from now on, in place of any it had here;
    /// until a request of it crosses, all is wanted.
    pub fn source(&mut self, input: &str, source: Box<dyn Source>) -> Arc<Sourced> {
        let sourced = Sourced::new(input, source, false, &self.scheduler);
        self.sources.retain(|s| s.input() != input);
        self.sources.push(sourced.clone());
        sourced.rouse();
        sourced
    }

    /// The `requests` that crossed are heard, each by the source of its input node, and every
    /// source whose request is not answered, that was roused or that said it was not settled is
    /// asked, once: what they gave, each by its input node, to cross. A source that crashed
    /// instead, and why.
    pub fn carry(&mut self, requests: Vec<(String, Request)>) -> Result<Vec<(String, Answer)>, String> {
        for (input, request) in requests {
            if let Some(source) = self.sources.iter().find(|s| s.input() == input) {
                source.hears(request);
            }
        }
        self.sources.iter().for_each(Sourced::poll);
        self.scheduler.round(self.sources.iter().map(|s| &**s as &dyn Work).collect());
        let mut all = vec![];
        for source in &self.sources {
            let (answers, crashed) = source.take();
            if let Some(reason) = crashed {
                return Err(format!("the source of input node `{}`: {reason}", source.input()));
            }
            all.extend(answers.into_iter().map(|a| (source.input().to_string(), a)));
        }
        Ok(all)
    }

    /// The readers of input node `input` hold nothing any more, as whoever holds the connection
    /// knows of a pipeline begun again or naming the input so
    /// ([`crate::CompiledPipeline::restarted`]): its source gives next what holds now.
    pub fn anew(&mut self, input: &str) {
        self.sources.iter().filter(|s| s.input() == input).for_each(Sourced::anew);
    }

    /// Whether every source was asked as its request stands and said it was settled.
    pub fn settled(&self) -> bool {
        self.sources.iter().all(|s| s.answered())
    }
}
