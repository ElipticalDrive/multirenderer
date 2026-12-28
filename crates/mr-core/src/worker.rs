//! A renderer isolated by a process: its pipeline made and run in a worker process of its own,
//! asked over a local connection, so any crash there (an abort, a segfault, a lost device
//! ending the process, the process killed) is shown as the renderer's failure while the caller
//! lives on. The cost: the world is made again in the worker and every value crosses the
//! connection as bytes.
//!
//! The caller starts the worker with a command of its choosing ([`Worker::start`]); the
//! worker, told where to connect by the environment ([`ADDRESS`]), connects and serves
//! ([`serve`]), running its pipeline in a [`RendererThread`] so that a crash it can contain is
//! contained as in any renderer. The connection is a real local one (TCP on the loopback),
//! carrying [`wire`](crate::wire) messages.
//!
//! A restart ([`Isolated::restart`]) is asked of the process where that answered all it was asked:
//! its renderer starts over there. Any other may never answer: it is ended at once, whatever its
//! state (work it has not answered fails), the command started anew and the knobs set since the
//! start set again: the caller's side keeps them, as each answer tells them before any run is made,
//! so a process dying in a run takes none with it. What the pipeline is compiled from is the
//! caller's too ([`Worker::start`]'s `source`), handed to each process started, so a restart
//! compiles from the same.
//!
//! A worker whose compiled pipeline is a pipeline built by Rust ([`serve_built`]) reports that
//! pipeline, with the places of its calls ([`Worker::pipeline`]).
//!
//! A worker may be handed a pipeline to compile in place of what its source names
//! ([`Worker::start_built`]), with the library its process holds: the pipeline as its
//! caller changed it, run where its nodes are ([`serve_given`]). The pipeline crosses in the
//! form a pipeline is reported in; so does one handed to a running worker
//! ([`Isolated::take_pipeline`]).
mod report;

pub use report::{Declared, DeclaredChoice, DeclaredPort};

use std::{
    any::Any,
    collections::HashMap,
    io,
    net::{Ipv4Addr, TcpListener, TcpStream},
    process::{Child, Command, ExitStatus},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Sender, channel},
    },
    thread::JoinHandle,
    time::Duration,
};

use crate::{
    Library,
    asking::{Answer, Request},
    compile::{BuildWhen, EdgeHow, Failure, Format, Given, Output, CompiledPipeline, Shared},
    input::{InputElement, InputSet, SetWords},
    pipeline::{Assembled, Builder, BuiltPipeline, Settings},
    renderer::{self, Asked, InputValue, Isolated, Knob, RendererThread, Reply, Restarted, Shot, Status, Unmade, keep, keep_inputs, lock},
    wire::{In, Out, Wire},
};

/// The kinds of request, the first field of each: a shot, the status, what is asked of the
/// outputs, the pipeline built, a pipeline to take over, node instances to start over.
const SHOT: u32 = 0;
const STATUS: u32 = 1;
const WANT: u32 = 2;
const PIPELINE: u32 = 3;
const TAKE: u32 = 4;
const START_OVER: u32 = 5;
/// What a far machine alone is asked besides ([`crate::far`]): to run as told anew, to set a knob,
/// to start one node instance over, and to go on with the run it gave last, which its caller left.
pub(crate) const TOLD: u32 = 6;
pub(crate) const KNOB: u32 = 7;
pub(crate) const OVER: u32 = 9;
pub(crate) const LEFT: u32 = 12;
/// Of a far machine's pipeline: it starts over, given nothing yet
/// ([`CompiledPipeline::restart_unfed`]).
pub(crate) const AFRESH: u32 = 13;
/// A restart of the process's renderer ([`Isolated::restart`]).
const RESTART: u32 = 14;

/// Its pipeline run again, given other settings.
const BUILD: u32 = 10;
/// Its pipeline made anew was set as the one before: the inputs filling its state are given
/// whole next ([`crate::CompiledPipeline::begun`]).
const BEGUN: u32 = 8;
/// What crosses between the pipeline and the sources its caller holds ([`Isolated::carry`]): the
/// answers given; answered with the requests the caller has not heard.
const CARRY: u32 = 11;

/// The environment variable telling a worker process where to connect.
pub(crate) const ADDRESS: &str = "MR_WORKER";

/// Where a failure of the worker process itself is said to be.
const PROCESS: &str = "the worker process";

/// A pipeline in a worker process.
pub struct Worker {
    name: String,
    process: Arc<Mutex<Process>>,
    from: Arc<Mutex<Origin>>,
    /// How many pieces of work handed to its thread are not answered yet.
    unanswered: Arc<AtomicUsize>,
    jobs: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
}

/// What a worker is started from, at first and at every restart.
struct Origin {
    command: Command,
    source: String,
    /// The pipeline it compiles in place of what `source` names, if one is handed.
    pipeline: Option<BuiltPipeline>,
    /// The pipeline handed since and not taken over yet, as its shots tell.
    handed: Option<BuiltPipeline>,
    /// The knobs its pipeline has set, as it last told.
    knobs: Vec<Knob>,
    /// The inputs its pipeline took, as last set.
    inputs: Vec<InputSet>,
    /// What is asked of its outputs ([`Isolated::want_outputs`], [`Isolated::give_as`]).
    wanted: Asked,
    /// The shared memory its process gave ([`Shared::id`]), with what tells whether anything here
    /// still holds it: each shot asked says which, and the process writes into no other of them.
    given: Vec<(u64, Weak<dyn Any + Send + Sync>)>,
}

/// The worker process, kept where a restart and a drop end it while the thread speaking to it
/// waits for an answer that may never come.
#[derive(Default)]
struct Process {
    /// The process, until that thread takes it to see how it ended.
    child: Option<Child>,
    /// How many times it was called off ([`Worker::call_off`]): one is started only for the count
    /// it was asked for at.
    called_off: u64,
    /// The process answered something: its pipeline was made, or why not is known.
    answered: bool,
    /// It lacks knobs or inputs set before it was started, which were not all set again.
    lacks: bool,
}

/// The connection to the worker process, or why there is none.
type Link = Result<TcpStream, Failure>;

/// Work for the thread speaking to the worker.
type Job = Box<dyn FnOnce(&mut Link, &mut Origin, &Mutex<Process>) + Send>;

fn failure(reason: String) -> Failure {
    Failure::new(PROCESS, reason)
}

/// Starts the command of `from` with [`ADDRESS`] set as `process`, unless called off since
/// `count`, waits for it to connect and hands it the source and the pipeline to compile, if
/// one; how it ended if it ends first.
fn connect(from: &mut Origin, process: &Mutex<Process>, count: u64) -> Link {
    let refused = |e: io::Error| failure(format!("cannot be started: {e}"));
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(refused)?;
    listener.set_nonblocking(true).map_err(refused)?;
    let address = listener.local_addr().map_err(refused)?;
    {
        // Under the lock, so that what calls it off finds it, or it is not started.
        let mut p = lock(process);
        if p.called_off != count {
            return Err(failure("called off before it was started".into()));
        }
        p.answered = false;
        p.child = Some(from.command.env(ADDRESS, address.to_string()).spawn().map_err(refused)?);
    }
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let ready = stream
                    .set_nonblocking(false)
                    .and_then(|_| stream.set_nodelay(true))
                    .and_then(|_| handed(&from.source, &from.pipeline).send(&mut stream));
                return match ready {
                    Ok(()) => Ok(stream),
                    Err(e) => Err(ended(process, format!("{e}"))),
                };
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                let status = lock(process).child.as_mut().map(Child::try_wait);
                match status {
                    Some(Ok(Some(status))) => {
                        lock(process).child = None;
                        return Err(failure(format!("ended before connecting ({status})")));
                    }
                    Some(Ok(None)) => std::thread::sleep(Duration::from_millis(1)),
                    Some(Err(e)) => return Err(ended(process, format!("{e}"))),
                    None => unreachable!("only this thread takes it"),
                }
            }
            Err(e) => return Err(ended(process, format!("{e}"))),
        }
    }
}

/// What a worker is handed when it connects: `source`, and the `pipeline` if one
/// (checked to be reported when the worker was started, [`Worker::start_built`]).
fn handed(source: &str, pipeline: &Option<BuiltPipeline>) -> Out {
    let m = Out::new().str(source);
    match pipeline {
        Some(g) => report::built_out(m.u32(1), g).expect("checked when started"),
        None => m.u32(0),
    }
}

/// The failure of a worker whose connection broke (`why`): it is ended, and how it ended said.
fn ended(process: &Mutex<Process>, why: String) -> Failure {
    match kill(process) {
        Some(Ok(status)) => failure(format!("ended ({status})")),
        Some(Err(e)) => failure(format!("lost ({why}; {e})")),
        None => failure(format!("lost ({why})")),
    }
}

/// Does `talk` on the connection; a broken connection ends the worker and fails the link.
fn exchange<T>(
    link: &mut Link,
    process: &Mutex<Process>,
    talk: impl FnOnce(&mut TcpStream) -> io::Result<T>,
) -> Result<T, Failure> {
    let stream = link.as_mut().map_err(|f| f.clone())?;
    talk(stream).inspect(|_| lock(process).answered = true).map_err(|e| {
        let f = ended(process, format!("{e}"));
        *link = Err(f.clone());
        f
    })
}

/// One shot asked of the worker ([`asking`]). It answers twice: first the knobs its pipeline has
/// set, once it set those asked (kept in `from`; nothing from a renderer that failed), and which of
/// `inputs` (those asked) it took (likewise), then the shot.
fn ask(
    link: &mut Link,
    process: &Mutex<Process>,
    from: &mut Origin,
    knobs: &[Knob],
    inputs: Vec<InputValue>,
    values: bool,
) -> Result<Shot, Failure> {
    // Said now, after the shot before was answered: what that one gave is among it.
    from.given.retain(|(_, holders)| holders.strong_count() > 0);
    let held: Vec<u64> = from.given.iter().map(|g| g.0).collect();
    let asked = asking(knobs, &inputs, values, &held);
    let set = exchange(link, process, |stream| {
        asked.send(stream)?;
        let mut m = In::receive(stream)?;
        match m.u32()? {
            0 => Ok(None),
            _ => Ok(Some((knobs_in(&mut m)?, list(&mut m, In::u32)?))),
        }
    })?;
    if let Some((knobs, taken)) = set {
        keep(&mut from.knobs, &knobs);
        let taken = inputs.into_iter().zip(taken).filter(|(_, t)| *t != 0);
        let set = |(name, element, words): InputValue| {
            let words = Some((element, SetWords::of(words.into())));
            InputSet { name, words, fields: vec![], sourced: false }
        };
        let set: Vec<InputSet> = taken.map(|(value, _)| set(value)).collect();
        keep_inputs(&mut from.inputs, &set);
    }
    let mut m = exchange(link, process, In::receive)?;
    let shot = answered(&mut m, None).map_err(|e| failure(format!("answered wrongly: {e}")))??;
    if let Some(took) = &shot.took {
        let handed = from.handed.take();
        if took.is_ok() {
            from.pipeline = handed.or(from.pipeline.take());
            if let Some(pipeline) = &from.pipeline {
                from.knobs.retain(|k| crate::compile::handed_has(pipeline, &k.0));
            }
        }
    }
    let shared = shot.outputs.iter().flatten().filter_map(|o| o.shared.as_ref());
    from.given.extend(shared.map(|s| (s.id, s.holders())));
    Ok(shot)
}

/// Ends the worker process, if there is one, whatever it is doing; how it ended.
fn kill(process: &Mutex<Process>) -> Option<io::Result<ExitStatus>> {
    // Waited for with the lock let go: nothing else waits for its end.
    let mut child = lock(process).child.take()?;
    let _ = child.kill();
    Some(child.wait())
}

impl Worker {
    /// Starts `command` as the worker named `name`; the command must run [`serve`], whose
    /// `make` is handed `source` (what to compile the pipeline from: a renderer's name, say). If
    /// it cannot be started, or ends, every answer is that as the renderer's failure, until a
    /// restart starts the command again.
    pub fn start(name: &str, command: Command, source: &str) -> Worker {
        Worker::started(name, command, source, None)
    }

    /// Starts `command` as the worker named `name`, compiling `pipeline` in place of what
    /// `source` names, with the library the pipeline of `source` holds ([`serve_given`],
    /// [`serve_built`]); why not, when the pipeline holds what only the system sets.
    pub fn start_built(name: &str, command: Command, source: &str, pipeline: &BuiltPipeline) -> Result<Worker, String> {
        report::built_out(Out::new(), pipeline)?;
        Ok(Worker::started(name, command, source, Some(pipeline.clone())))
    }

    fn started(name: &str, command: Command, source: &str, pipeline: Option<BuiltPipeline>) -> Worker {
        let mut worker = Worker {
            name: name.to_string(),
            process: Arc::default(),
            from: Arc::new(Mutex::new(Origin {
                command,
                source: source.to_string(),
                pipeline,
                handed: None,
                knobs: vec![],
                wanted: Asked::default(),
                given: vec![],
                inputs: vec![],
            })),
            unanswered: Arc::default(),
            jobs: None,
            thread: None,
        };
        worker.spawn();
        drop(worker.hand(|link, from, process| {
            *link = connect(from, process, 0);
            Ok(())
        }));
        worker
    }

    /// Hands `work` to the thread speaking to the worker, its reply what that gives; with no such
    /// thread, the reply says so.
    fn hand<T: Send + 'static>(&self, work: impl FnOnce(&mut Link, &mut Origin, &Mutex<Process>) -> Result<T, Failure> + Send + 'static) -> Reply<T> {
        let (tell, answer) = channel();
        let unanswered = self.unanswered.clone();
        unanswered.fetch_add(1, Ordering::SeqCst);
        let job: Job = Box::new(move |link, from, process| {
            let out = work(link, from, process);
            // Before the reply: whoever has it finds the worker free.
            unanswered.fetch_sub(1, Ordering::SeqCst);
            let _ = tell.send(out);
        });
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(job);
        }
        Reply { answer }
    }

    /// A new thread to speak to a worker process, none started yet.
    fn spawn(&mut self) {
        let (jobs, inbox) = channel::<Job>();
        let (from, process) = (self.from.clone(), self.process.clone());
        self.thread = std::thread::Builder::new()
            .name(format!("{} (worker)", self.name))
            .spawn(move || {
                let mut link = Err(failure("not started".into()));
                for job in inbox {
                    job(&mut link, &mut lock(&from), &process);
                }
            })
            .ok();
        self.jobs = self.thread.is_some().then_some(jobs);
        self.unanswered = Arc::default();
    }

    /// Ends the process, whatever it is doing, from outside the thread speaking to it, which may
    /// be waiting for its answer: that and all work handed before fail with its end. The count
    /// a process started from now on is asked for at.
    fn call_off(&self) -> u64 {
        let mut p = lock(&self.process);
        p.called_off += 1;
        if let Some(child) = &mut p.child {
            let _ = child.kill();
        }
        p.called_off
    }

    /// Lets the thread answer the work handed to it, waits for it and ends the process.
    fn end(&mut self) {
        self.jobs = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        kill(&self.process);
    }
}

impl Isolated for Worker {
    fn name(&self) -> &str {
        &self.name
    }

    fn shoot_with(&self, knobs: Vec<Knob>, inputs: Vec<InputValue>, values: bool) -> Reply<Shot> {
        self.hand(move |link, from, process| ask(link, process, from, &knobs, inputs, values))
    }

    fn status(&self) -> Reply<Status> {
        self.hand(move |link, _, process| Worker::status_of(link, process))
    }

    fn want_outputs(&self, names: Option<Vec<String>>) -> Reply<()> {
        self.asked(|a| a.names = names)
    }

    fn give_as(&self, formats: Vec<(String, Format)>) -> Reply<()> {
        self.asked(|a| a.formats = formats)
    }

    fn take_pipeline(&self, pipeline: &BuiltPipeline) -> Reply<Result<(), String>> {
        let (asked, pipeline) = (report::built_out(Out::new().u32(TAKE), pipeline), pipeline.clone());
        self.hand(move |link, from, process| {
            match asked {
                Ok(asked) => told(link, process, asked).inspect(|_| from.handed = Some(pipeline)),
                Err(e) => Ok(Err(e)),
            }
        })
    }

    fn build(&self, settings: &Settings) -> Reply<Result<Reported, String>> {
        let words = settings.words();
        self.hand(move |link, _, process| reported(link, process, strings_out(Out::new().u32(BUILD), &words)))
    }

    fn start_over(&self, instances: Vec<String>) -> Reply<Result<(), String>> {
        self.hand(move |link, _, process| told(link, process, strings_out(Out::new().u32(START_OVER), &instances)))
    }

    fn carry(&self, answers: Vec<(String, Answer)>) -> Reply<Vec<(String, Request)>> {
        self.hand(move |link, _, process| {
            let asked = count(Out::new().u32(CARRY), &answers, |m, (input, answer)| answer.put(m.str(input)));
            let carried = exchange(link, process, |stream| {
                asked.send(stream)?;
                In::receive(stream)
            });
            let requests = |m: &mut In| list(m, |m| Ok((m.str()?, Request::take(m)?)));
            carried.and_then(|mut m| results(&mut m, requests, Failure::take).map_err(|e| failure(format!("answered wrongly: {e}")))?)
        })
    }

    /// In its process, where that answered all it was asked; else in a new one, and on a new thread
    /// if the one speaking to it died, the process running ended at once: it may never answer.
    fn restart(&mut self) -> Reply<Restarted> {
        let lives = self.thread.as_ref().is_some_and(|t| !t.is_finished());
        let free = lives && self.unanswered.load(Ordering::SeqCst) == 0;
        let as_it_stands = {
            let p = lock(&self.process);
            (free && p.answered && !p.lacks).then_some(p.called_off)
        };
        let (free, count) = (as_it_stands.is_some(), as_it_stands.unwrap_or_else(|| self.call_off()));
        if !lives {
            self.end();
            self.spawn();
        }
        self.hand(move |link, from, process| {
            let why = match free {
                true => match exchange(link, process, |stream| {
                    Out::new().u32(RESTART).send(stream)?;
                    In::receive(stream)
                }) {
                    Ok(mut m) => return restarted_in(&mut m).map_err(|e| failure(format!("answered wrongly: {e}")))?,
                    Err(lost) => lost.to_string(),
                },
                false => link.as_ref().err().map_or_else(|| format!("{PROCESS} had not answered all it was asked"), Failure::to_string),
            };
            kill(process);
            lock(process).lacks = true;
            // The memory it gave is its own: the process started now numbers its anew.
            from.given.clear();
            *link = connect(from, process, count);
            if let Some(pipeline) = &from.handed {
                // A connection lost here is what the next answer says.
                let asked = report::built_out(Out::new().u32(TAKE), pipeline).expect("handed before");
                let _ = told(link, process, asked);
            }
            let inputs = from.inputs.iter().filter_map(|i| {
                let (element, words) = i.words.as_ref()?;
                Some((i.name.clone(), element.clone(), words.one().to_vec()))
            });
            let inputs = inputs.collect::<Vec<_>>();
            let knobs = from.knobs.clone();
            // The outputs of a shot asking for no values say whether the knobs failed the pipeline.
            let restarted = ask(link, process, from, &knobs, inputs, false).and_then(|shot| shot.outputs.map(|_| shot.refused));
            let wanted = from.wanted.clone();
            let restarted = restarted.and_then(|r| wanting(link, process, &wanted).map(|()| r));
            // Its pipeline is made anew: the inputs filling its state are named by its status.
            restarted.and_then(|refused| {
                let restarted = Self::status_of(link, process)?.state_inputs;
                let _ = told(link, process, Out::new().u32(BEGUN))?;
                lock(process).lacks = false;
                Ok(Restarted { refused, restarted, compiled: Some(why) })
            })
        })
    }
}

/// The pipeline a worker's compiled pipeline built, as the worker reports it
/// ([`Worker::pipeline`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Reported {
    /// The pipeline built, with the places of its calls.
    pub pipeline: BuiltPipeline,
    /// The nodes its pipeline defines ([`crate::Pipeline::own_instance`]), added to the
    /// library it was compiled with, as their declarations ([`Declared::added`] adds them to
    /// another library).
    pub own: Vec<Declared>,
    /// The choices it gives node instances ([`crate::pipeline::NodeInstance::choice`]), as their
    /// declarations.
    pub choices: Vec<DeclaredChoice>,
}

impl Reported {
    /// What was built, `a`, to be reported.
    pub fn of(a: &Assembled) -> Reported {
        let own = a.own.iter().filter_map(|n| Some(Declared::of(n, &a.library.node(n)?, &a.library))).collect();
        let choices = a.library.choices().iter().map(|(n, c)| DeclaredChoice::of(n, c)).collect();
        Reported { pipeline: a.pipeline.clone(), own, choices }
    }

    /// `lib` with what the pipeline defines added, as declared: by it the pipeline is shown and fed
    /// in another process.
    pub fn added(&self, lib: Library) -> Library {
        let mut lib = Declared::added(lib, &self.own);
        if !self.choices.is_empty() {
            let held: Vec<_> = self.choices.iter().map(|c| (c.name, c.choice(&lib))).collect();
            lib.choices_mut().extend(held);
        }
        lib
    }
}

/// What the worker process answers `asked`: a pipeline it built, or why there is none.
fn reported(link: &mut Link, process: &Mutex<Process>, asked: Out) -> Result<Result<Reported, String>, Failure> {
    let mut m = exchange(link, process, |stream| {
        asked.send(stream)?;
        In::receive(stream)
    })?;
    let reported = |m: &mut In| Ok(Reported { pipeline: report::built_in(m)?, own: list(m, report::declared_in)?, choices: list(m, report::choice_in)? });
    results(&mut m, reported, |m| m.str()).map_err(|e| failure(format!("answered wrongly: {e}")))
}

/// The answer [`reported`] reads.
fn reporting(built: &Result<Reported, String>) -> Out {
    let answer = built.as_ref().map_err(Clone::clone).and_then(|r| {
        report::built_out(Out::new().u32(1), &r.pipeline).map(|m| count(count(m, &r.own, report::declared_out), &r.choices, report::choice_out))
    });
    answer.unwrap_or_else(|e| Out::new().u32(0).str(&e))
}

impl Worker {
    /// The pipeline its compiled pipeline built, with the places of its calls and the nodes it
    /// defines, as the worker process reports it once its compiled pipeline is made (or failed);
    /// why there is none: it was built by no pipeline ([`serve`]), the building failed, or the
    /// process did.
    pub fn pipeline(&self) -> Reply<Result<Reported, String>> {
        self.hand(move |link, _, process| reported(link, process, Out::new().u32(PIPELINE)))
    }

    /// Changes what is asked of its pipeline's outputs, and asks it of the process.
    fn asked(&self, change: impl FnOnce(&mut Asked) + Send + 'static) -> Reply<()> {
        self.hand(move |link, from, process| {
            change(&mut from.wanted);
            wanting(link, process, &from.wanted)
        })
    }

    /// The status asked of the worker process, which answers with its pipeline's (or, with none,
    /// why: see [`Isolated::status`]).
    fn status_of(link: &mut Link, process: &Mutex<Process>) -> Result<Status, Failure> {
        let mut m = exchange(link, process, |stream| {
            Out::new().u32(STATUS).send(stream)?;
            In::receive(stream)
        })?;
        Status::take(&mut m).map_err(|e| failure(format!("answered wrongly: {e}")))
    }
}

/// What the worker process answers `asked`, done or why it was refused.
fn told(link: &mut Link, process: &Mutex<Process>, asked: Out) -> Result<Result<(), String>, Failure> {
    let mut m = exchange(link, process, |stream| {
        asked.send(stream)?;
        In::receive(stream)
    })?;
    done(&mut m).map_err(|e| failure(format!("answered wrongly: {e}")))?
}

/// The answer to a change asked of a served pipeline: done, why it is refused, or its failure.
fn done(m: &mut In) -> io::Result<Result<Result<(), String>, Failure>> {
    results(m, |m| results(m, |_| Ok(()), |m| m.str()), Failure::take)
}

/// The answer [`told`] reads.
fn telling(done: &Result<Result<(), String>, Failure>) -> Out {
    match done {
        Ok(Ok(())) => Out::new().u32(1).u32(1),
        Ok(Err(e)) => Out::new().u32(1).u32(0).str(e),
        Err(f) => f.put(Out::new().u32(0)),
    }
}

/// Asks `wanted` of the outputs of the worker process's pipeline.
fn wanting(link: &mut Link, process: &Mutex<Process>, wanted: &Asked) -> Result<(), Failure> {
    let mut m = exchange(link, process, |stream| {
        wanted.put(Out::new().u32(WANT)).send(stream)?;
        In::receive(stream)
    })?;
    Wire::take(&mut m).map_err(|e| failure(format!("answered wrongly: {e}")))?
}

impl Drop for Worker {
    /// Ends the worker process at once, whatever it is doing: work not answered yet fails.
    fn drop(&mut self) {
        self.call_off();
        self.end();
    }
}

fn knobs_out(mut m: Out, knobs: &[Knob]) -> Out {
    m = m.u64(knobs.len() as u64);
    for (instance, knob, v) in knobs {
        m = m.str(instance).str(knob).f64(*v);
    }
    m
}

pub(crate) fn knobs_in(m: &mut In) -> io::Result<Vec<Knob>> {
    (0..m.u64()?)
        .map(|_| Ok((m.str()?, m.str()?, m.f64()?)))
        .collect()
}

/// A shot asked: the knobs and inputs to set, whether for values, and the shared memory given
/// before that the asker still holds, by number ([`Shared::id`]).
pub(crate) fn asking(knobs: &[Knob], inputs: &[InputValue], values: bool, held: &[u64]) -> Out {
    let mut m = knobs_out(Out::new().u32(SHOT), knobs).u64(inputs.len() as u64);
    for (name, element, words) in inputs {
        m = strings_out(m.str(name).str(&element.ty), &element.parts).words(words);
    }
    count(m.u32(values as u32), held, |m, id| m.u64(*id))
}

/// What [`asking`] puts, in its order.
type ShotAsked = (Vec<Knob>, Vec<InputValue>, bool, Vec<u64>);

fn asked(m: &mut In) -> io::Result<ShotAsked> {
    let knobs = knobs_in(m)?;
    let inputs = (0..m.u64()?).map(|_| Ok((m.str()?, InputElement { ty: m.str()?, parts: strings_in(m)? }, m.words()?))).collect::<io::Result<_>>()?;
    Ok((knobs, inputs, m.u32()? != 0, list(m, In::u64)?))
}

/// The outputs a shot gave last, by name, as each end of a connection keeps them: one given again
/// as it was is said to be so, and does not cross again. Where neither keeps them
/// ([`Asker::keeps`]), everything crosses.
pub(crate) type Crossed = HashMap<String, Output>;

/// `outputs`, as [`Crossed`] keeps them.
fn by_name(outputs: &[Output]) -> Crossed {
    outputs.iter().map(|o| (o.name.clone(), o.clone())).collect()
}

/// Whether `a` holds what `b` does.
fn same(a: &Output, b: &Output) -> bool {
    let beside = |o: &Output| (o.ty.clone(), o.parts.clone(), o.extent, o.instead.clone());
    beside(a) == beside(b) && (Arc::ptr_eq(&a.words, &b.words) || a.words == b.words)
}

/// `crossed`: those that crossed last, from now on these, where they are kept.
fn answering(shot: &Result<Shot, Failure>, crossed: Option<&mut Crossed>) -> Out {
    let shot = match shot {
        Err(f) => return f.put(Out::new().u32(0)),
        Ok(shot) => shot,
    };
    let mut m = Out::new().u32(1).u64(shot.refused.len() as u64);
    for r in &shot.refused {
        m = m.str(r);
    }
    m = count(m, &shot.unbuilt, |m, u| m.str(&u.0).str(&u.1));
    m = shot.warned.put(m);
    m = count(m.u64(shot.waits as u64), &shot.restarted, |m, r| m.str(r)).u32(u32::from(shot.switched));
    m = option(m, &shot.took, |m, took| match took {
        Ok(()) => m.u32(1),
        Err(e) => m.u32(0).str(e),
    });
    // A time too far off for the clock is none.
    m = option(m, &shot.due, |m, due| m.u64(due.as_nanos().try_into().unwrap_or(u64::MAX)));
    match &shot.outputs {
        Err(f) => f.put(m.u32(0)),
        Ok(outputs) => {
            m = m.u32(1).u64(outputs.len() as u64);
            for o in outputs {
                let as_it_was = crossed.as_ref().is_some_and(|c| c.get(&o.name).is_some_and(|last| same(last, o)));
                m = m.str(&o.name).u32(u32::from(as_it_was));
                if as_it_was {
                    continue;
                }
                m = strings_out(m.str(&o.ty), &o.parts).words(&o.words);
                m = match o.extent {
                    Some([w, h]) => m.u32(1).u32(w).u32(h),
                    None => m.u32(0),
                };
                m = o.instead.put(o.shared.put(m));
            }
            if let Some(crossed) = crossed {
                *crossed = by_name(outputs);
            }
            m
        }
    }
}

/// The shot [`answering`] puts; `crossed` as there.
pub(crate) fn answered(m: &mut In, crossed: Option<&mut Crossed>) -> io::Result<Result<Shot, Failure>> {
    if m.u32()? == 0 {
        return Ok(Err(Failure::take(m)?));
    }
    let refused = (0..m.u64()?).map(|_| m.str()).collect::<io::Result<_>>()?;
    let unbuilt = list(m, |m| Ok((m.str()?, m.str()?)))?;
    let warned = Wire::take(m)?;
    let waits = m.u64()? as usize;
    let restarted = list(m, In::str)?;
    let switched = m.u32()? != 0;
    let took = optional(m, |m| results(m, |_| Ok(()), |m| m.str()))?;
    let due = optional(m, |m| Ok(std::time::Duration::from_nanos(m.u64()?)))?;
    let outputs = match m.u32()? {
        0 => Err(Failure::take(m)?),
        _ => Ok((0..m.u64()?)
            .map(|_| {
                let name = m.str()?;
                if m.u32()? != 0 {
                    let last = crossed.as_ref().and_then(|c| c.get(&name));
                    return last.cloned().ok_or_else(|| io::Error::other(format!("`{name}` said to be as before, and none was")));
                }
                let (ty, parts, words) = (m.str()?, list(m, In::str)?, m.words()?);
                let extent = match m.u32()? {
                    0 => None,
                    _ => Some([m.u32()?, m.u32()?]),
                };
                Ok(Output { name, ty, parts, words: words.into(), extent, lives: None, shared: Wire::take(m)?, instead: Wire::take(m)? })
            })
            .collect::<io::Result<Vec<Output>>>()?),
    };
    if let (Some(crossed), Ok(outputs)) = (crossed, &outputs) {
        *crossed = by_name(outputs);
    }
    Ok(Ok(Shot {
        outputs,
        refused,
        unbuilt,
        waits,
        restarted,
        switched,
        took,
        warned,
        due,
    }))
}

fn count<T>(m: Out, items: &[T], put: impl FnMut(Out, &T) -> Out) -> Out {
    items.iter().fold(m.u64(items.len() as u64), put)
}

pub(crate) fn list<T>(m: &mut In, mut take: impl FnMut(&mut In) -> io::Result<T>) -> io::Result<Vec<T>> {
    (0..m.u64()?).map(|_| take(m)).collect()
}

fn option<T>(m: Out, v: &Option<T>, put: impl FnOnce(Out, &T) -> Out) -> Out {
    match v {
        None => m.u32(0),
        Some(v) => put(m.u32(1), v),
    }
}

fn optional<T>(m: &mut In, take: impl FnOnce(&mut In) -> io::Result<T>) -> io::Result<Option<T>> {
    match m.u32()? {
        0 => Ok(None),
        _ => take(m).map(Some),
    }
}

fn results<T, E>(
    m: &mut In,
    ok: impl FnOnce(&mut In) -> io::Result<T>,
    err: impl FnOnce(&mut In) -> io::Result<E>,
) -> io::Result<Result<T, E>> {
    match m.u32()? {
        0 => err(m).map(Err),
        _ => ok(m).map(Ok),
    }
}

fn strings_out(m: Out, v: &[String]) -> Out {
    count(m, v, |m, s| m.str(s))
}

fn strings_in(m: &mut In) -> io::Result<Vec<String>> {
    list(m, |m| m.str())
}

impl Wire for EdgeHow {
    fn put(&self, m: Out) -> Out {
        match self {
            EdgeHow::Fused => m.u32(0),
            EdgeHow::Stored(why) => why.put(m.u32(1)),
            EdgeHow::CompiledIn => m.u32(2),
            EdgeHow::Called(why) => why.put(m.u32(3)),
            EdgeHow::Iterated => m.u32(4),
            EdgeHow::Late => m.u32(5),
            EdgeHow::Asynchronous { waiting } => waiting.put(m.u32(6)),
        }
    }

    fn take(m: &mut In) -> io::Result<EdgeHow> {
        Ok(match m.u32()? {
            0 => EdgeHow::Fused,
            1 => EdgeHow::Stored(String::take(m)?),
            2 => EdgeHow::CompiledIn,
            3 => EdgeHow::Called(Wire::take(m)?),
            4 => EdgeHow::Iterated,
            5 => EdgeHow::Late,
            6 => EdgeHow::Asynchronous { waiting: Wire::take(m)? },
            _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "an edge's way")),
        })
    }
}

impl Wire for Given {
    fn put(&self, m: Out) -> Out {
        m.u32(*self as u32)
    }

    fn take(m: &mut In) -> io::Result<Given> {
        Ok(match m.u32()? {
            0 => Given::Own,
            1 => Given::Without,
            2 => Given::Default,
            _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "how a function is given")),
        })
    }
}

impl Wire for BuildWhen {
    fn put(&self, m: Out) -> Out {
        m.u32(*self as u32)
    }

    fn take(m: &mut In) -> io::Result<BuildWhen> {
        Ok(match m.u32()? {
            0 => BuildWhen::Compile,
            1 => BuildWhen::Knob,
            _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "when a build was made")),
        })
    }
}

/// Whether this process was started as a worker ([`ADDRESS`] is set).
pub fn asked_to_serve() -> bool {
    std::env::var_os(ADDRESS).is_some()
}

/// Serves as a worker: connects to [`ADDRESS`], makes the pipeline with `make` from the source
/// it is handed (in a [`RendererThread`], so a crash there is the renderer's failure, answered) and
/// answers what is asked until the connection closes. An error only if it cannot connect. A
/// pipeline handed ([`Worker::start_built`], a restart after another took over:
/// [`Isolated::take_pipeline`]) is refused: it compiles by its source only.
pub fn serve<E: Into<Unmade>>(
    make: impl FnMut(&str) -> Result<CompiledPipeline, E> + Send + 'static,
) -> Result<(), String> {
    let mut make = make;
    let make = move |source: &str, pipeline: Option<&BuiltPipeline>, _: &Builder| match pipeline {
        Some(_) => Err(Unmade::new("this worker compiles by its source only", vec![])),
        None => make(source).map_err(Into::into),
    };
    serving(Arc::default(), |_, _| Err("this worker compiles by its source only".into()), make)
}

/// [`serve`], a pipeline handed ([`Worker::start_built`], [`Isolated::take_pipeline`]) compiled by
/// `compile` with the library of the compiled pipeline `build` runs, given the source handed at its
/// start and settings ([`Builder`]).
pub fn serve_given<E: Into<Unmade>, F: Into<Unmade>>(
    mut make: impl FnMut(&str) -> Result<CompiledPipeline, E> + Send + 'static,
    build: impl FnMut(&str, &Settings) -> Result<Assembled, String> + Send + 'static,
    mut compile: impl FnMut(&Assembled) -> Result<CompiledPipeline, F> + Send + 'static,
) -> Result<(), String> {
    serving(Arc::default(), build, move |source, pipeline, builder| match pipeline {
        Some(g) => compile(&Assembled::of(g.clone(), builder.library(g)?)).map_err(Into::into),
        None => make(source).map_err(Into::into),
    })
}

/// [`serve`], the compiled pipeline a pipeline `build` builds given `settings` (a pipeline made
/// ready to compile, [`crate::Pipeline::assembled`]), compiled by `compile`; it is run again
/// where others are given ([`Isolated::build`]); asked, it reports
/// that pipeline with its places and the nodes it defines ([`Worker::pipeline`]), or why
/// it was not built. A pipeline handed ([`Worker::start_built`]) is compiled by `compile` in
/// place of the pipeline's, with the library the building assembled (the nodes the
/// compiled pipeline defines among them); the pipeline reported is the one built.
pub fn serve_built<E: Into<Unmade>>(
    settings: Settings,
    mut build: impl FnMut(&Settings) -> Result<Assembled, String> + Send + 'static,
    mut compile: impl FnMut(&Assembled) -> Result<CompiledPipeline, E> + Send + 'static,
) -> Result<(), String> {
    let built: Built = Arc::default();
    let kept = built.clone();
    let build = move |_: &str, settings: &Settings| {
        // Said where the building ends the pipeline's making, a panic say.
        *lock(&kept) = Some(Err("its building did not end: see the pipeline's failure".into()));
        let assembled = build(settings);
        *lock(&kept) = Some(assembled.as_ref().map(Reported::of).map_err(Clone::clone));
        assembled
    };
    serving(built, build, move |_, pipeline, builder| {
        let assembled = builder.build(&settings, None)?;
        match pipeline {
            Some(g) => compile(&Assembled { own: assembled.own, ..Assembled::of(g.clone(), builder.library(g)?) }).map_err(Into::into),
            None => compile(&assembled).map_err(Into::into),
        }
    })
}

/// What a restart in the process gave, as [`answer`] puts it.
fn restarted_in(m: &mut In) -> io::Result<Result<Restarted, Failure>> {
    results(m, |m| Ok(Restarted { refused: strings_in(m)?, restarted: strings_in(m)?, compiled: Wire::take(m)? }), Failure::take)
}

/// The pipeline a worker's compiled pipeline was last built by; `None`: by none.
pub(crate) type Built = Arc<Mutex<Option<Result<Reported, String>>>>;

fn serving(
    built: Built,
    mut build: impl FnMut(&str, &Settings) -> Result<Assembled, String> + Send + 'static,
    mut make: impl FnMut(&str, Option<&BuiltPipeline>, &Builder) -> Result<CompiledPipeline, Unmade> + Send + 'static,
) -> Result<(), String> {
    let address = std::env::var(ADDRESS).map_err(|_| format!("{ADDRESS} is not set"))?;
    let cannot = |e: io::Error| format!("cannot connect to {address}: {e}");
    let mut stream = TcpStream::connect(&address).map_err(cannot)?;
    let _ = stream.set_nodelay(true);
    let mut m = In::receive(&mut stream).map_err(cannot)?;
    let source = m.str().map_err(cannot)?;
    let pipeline = optional(&mut m, report::built_in).map_err(cannot)?;
    let of = source.clone();
    let builder = Builder::new(move |settings| build(&of, settings));
    let again = builder.clone();
    let make = move |source: &str| make(source, pipeline.as_ref(), &again);
    answer(stream, Asker::OtherProcess, (&built, Some(builder)), source, make, |_, _, _| None);
    crate::on_disk::written();
    Ok(())
}

/// Where whoever asks over a connection is: what reaches it of an output.
#[derive(Clone, Copy)]
pub(crate) enum Asker {
    /// In another process of this machine.
    OtherProcess,
    /// On another machine.
    OtherMachine,
}

impl Asker {
    /// Whether what crossed to it last is kept, so that it crosses once: the way to another process
    /// of this machine is short, and its outputs may be in memory both share.
    fn keeps(self) -> bool {
        matches!(self, Asker::OtherMachine)
    }

    /// Why no output reaches it as `format`, where none does.
    fn refused(self, format: Format) -> Option<&'static str> {
        match (self, format) {
            (_, Format::Words) | (Asker::OtherProcess, Format::Shared) => None,
            (Asker::OtherProcess, Format::Here) => Some("it lives in another process, whose buffers are not reached from here: memory shared between them is"),
            (Asker::OtherMachine, _) => Some("it is on another machine, whose memory is not reached from here"),
        }
    }
}

/// Answers what is asked over `stream`, the pipeline made with `make` from `source`, until the
/// connection closes or a message is not understood: a worker's whole service, whoever opened
/// the connection (the parent, or a caller from another machine, [`crate::far`]), who is `asker`; a
/// request of another kind is answered by `more`, none where it is not understood.
pub(crate) fn answer(
    mut stream: TcpStream,
    asker: Asker,
    (built, builder): (&Built, Option<Builder>),
    source: String,
    mut make: impl FnMut(&str) -> Result<CompiledPipeline, Unmade> + Send + 'static,
    mut more: impl FnMut(u32, &mut In, &RendererThread) -> Option<Out>,
) {
    let renderer = RendererThread::start("worker", move || make(&source));
    let mut renderer = match builder {
        Some(b) => renderer.built_by(b),
        None => renderer,
    };
    // The formats asked for that do not reach the asker, by output, and why; and the shared
    // memory given, held until the asker says it holds it no more.
    let mut refused: Vec<(String, &str)> = vec![];
    let mut shared: Vec<Shared> = vec![];
    let mut crossed = asker.keeps().then(Crossed::default);
    // A message that is not understood ends it: the caller is not what it expects.
    while let Ok(mut m) = In::receive(&mut stream) {
        match m.u32() {
            Ok(STATUS) => match renderer.status().wait() {
                Ok(status) => {
                    if status.put(Out::new()).send(&mut stream).is_err() {
                        break;
                    }
                    continue;
                }
                Err(_) => break,
            },
            Ok(WANT) => {
                let Ok(mut wanted) = Asked::take(&mut m) else {
                    break;
                };
                refused = wanted.formats.iter().filter_map(|(n, f)| Some((n.clone(), asker.refused(*f)?))).collect();
                wanted.formats.retain(|(_, f)| asker.refused(*f).is_none());
                let wanted = renderer.asked(|a| *a = wanted).wait();
                if wanted.put(Out::new()).send(&mut stream).is_err() {
                    break;
                }
                continue;
            }
            Ok(kind @ (TAKE | START_OVER)) => {
                let done = if kind == TAKE {
                    let Ok(pipeline) = report::built_in(&mut m) else { break };
                    renderer.take_pipeline(&pipeline).wait()
                } else {
                    let Ok(instances) = strings_in(&mut m) else { break };
                    renderer.start_over(instances).wait()
                };
                if telling(&done).send(&mut stream).is_err() {
                    break;
                }
                continue;
            }
            Ok(CARRY) => {
                let Ok(answers) = list(&mut m, |m| Ok((m.str()?, Answer::take(m)?))) else { break };
                let answer = match renderer.carry(answers).wait() {
                    Ok(requests) => count(Out::new().u32(1), &requests, |m, (input, request)| request.put(m.str(input))),
                    Err(f) => f.put(Out::new().u32(0)),
                };
                if answer.send(&mut stream).is_err() {
                    break;
                }
                continue;
            }
            Ok(RESTART) => {
                let answer = match renderer.restart().wait() {
                    Ok(Restarted { refused, restarted, compiled }) => compiled.put(strings_out(strings_out(Out::new().u32(1), &refused), &restarted)),
                    Err(f) => f.put(Out::new().u32(0)),
                };
                if answer.send(&mut stream).is_err() {
                    break;
                }
                continue;
            }
            Ok(BEGUN) => {
                let done = renderer.ask(|p| Ok(_ = p.begun())).wait();
                if telling(&done).send(&mut stream).is_err() {
                    break;
                }
                continue;
            }
            Ok(PIPELINE) => {
                // Built when its pipeline is made, which every answer waits for.
                if renderer.status().wait().is_err() {
                    break;
                }
                let answer = lock(built).as_ref().map_or_else(|| reporting(&Err("its pipeline was built by no pipeline".into())), reporting);
                if answer.send(&mut stream).is_err() {
                    break;
                }
                continue;
            }
            Ok(BUILD) => {
                let Ok(words) = strings_in(&mut m) else { break };
                let built = match Settings::parse(words.iter().map(String::as_str)) {
                    Ok(settings) => renderer.build(&settings).wait().unwrap_or_else(|f| Err(f.to_string())),
                    Err(e) => Err(e),
                };
                if reporting(&built).send(&mut stream).is_err() {
                    break;
                }
                continue;
            }
            Ok(SHOT) => {}
            Ok(kind) => match more(kind, &mut m, &renderer) {
                Some(answer) if answer.send(&mut stream).is_ok() => continue,
                _ => break,
            },
            Err(_) => break,
        }
        let Ok((knobs, inputs, values, held)) = asked(&mut m) else {
            break;
        };
        shared.retain(|s| held.contains(&s.id));
        // The knobs and inputs first, and told before the run: the process may die in it.
        let knobbed = renderer.ask(move |p| renderer::set(p, &knobs, inputs)).wait();
        let set = match &knobbed {
            Ok((_, taken)) => count(knobs_out(Out::new().u32(1), &renderer.knobs_set()), taken, |m, t| m.u32(*t as u32)),
            Err(_) => Out::new().u32(0),
        };
        if set.send(&mut stream).is_err() {
            break;
        }
        let shot = knobbed.and_then(|knobbed| {
            let mut shot = renderer.shoot(vec![], values).wait()?;
            shot.refused = knobbed.0;
            for o in shot.outputs.iter_mut().flatten() {
                if let Some((_, why)) = refused.iter().find(|r| r.0 == o.name) {
                    o.instead = Some(why.to_string());
                }
                shared.extend(o.shared.clone().filter(|s| shared.iter().all(|h| h.id != s.id)));
            }
            Ok(shot)
        });
        if answering(&shot, crossed.as_mut()).send(&mut stream).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Another process is given words and memory shared with it, another machine words alone; each
    /// other format is refused, saying why.
    #[test]
    fn what_reaches_who_asks_is_given_and_the_rest_refused() {
        let reaches = |a: Asker| [Format::Words, Format::Here, Format::Shared].map(|f| a.refused(f).is_none());
        assert_eq!(reaches(Asker::OtherProcess), [true, false, true]);
        assert_eq!(reaches(Asker::OtherMachine), [true, false, false]);
        assert!(Asker::OtherMachine.refused(Format::Shared).unwrap().contains("another machine"));
    }
}
