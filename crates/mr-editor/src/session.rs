//! One open pipeline running, in a renderer isolated by a worker process.
//!
//! The session follows its document ([`Session::follow`]). A change of node knobs alone goes to
//! the running pipeline, and so does one of an input node's fields (the editor's: it sets them
//! as knobs of the input node; a part it requests is refused so, and compiled anew). Observing
//! another edge compiles anew; so does any other change, starting a renderer of its own from
//! the edited pipeline, compiling on its thread (of a source: its worker compiles the pipeline
//! shown, [`Worker::start_built`], in place of its own); the pipeline running until
//! then goes on, and is shown, until the new one gave its first frame (it is then dropped) or
//! failed to compile (it then stays, and the reasons are kept). What is run is the pipeline
//! followed, its views asking for what its worlds use where they say nothing
//! ([`mr_parts::asked`]); a feature asked for or no longer is compiled anew at once, but for one
//! stated switchable. A knob the pipeline's code refuses
//! makes the pipeline compile anew, which tells the reasons where they belong. The pipeline
//! followed is the document's; what [`crate::switched`] says is laid over it. A pipeline's code
//! that failed is shown failed until [`Session::restart`] or an edit that compiles the pipeline
//! anew.
//!
//! A pipeline written as Rust source not built in runs in the worker of its host
//! ([`mr_parts::host`], [`Session::hosted`]); everything after the command that starts the
//! worker is shared. Its files are watched: a change builds the host again on a thread, starts
//! its worker, and that worker's pipeline's code replaces the one running as any new pipeline's
//! code does, its pipeline then being the document's ([`Session::rebuilt`]); the knobs set live are
//! set on it again where its nodes still take them, and said where they do not. A build that fails
//! keeps the pipeline running, cargo's diagnostics its reasons.
//!
//! A knob of the pipeline's own ([`mr_core::Pipeline::knob`]) changes what it builds: given others
//! ([`Session::give`]) the pipeline is run again in the process running it, no build, and what it
//! built is handed to that ([`Isolated::build`], [`Isolated::take_pipeline`]), what runs going on;
//! it is the document's as one built anew is.
//!
//! The chain of post effects ([`crate::chain`]) is a setting the builder of what runs is given
//! ([`mr_core::pipeline::Builder::build`]): its effects are nodes of the pipeline run, never of the
//! document's or the session's own. Another chain is
//! another pipeline the running pipeline's code takes over ([`Isolated::take_pipeline`]), what runs
//! going on; one it cannot take is compiled by a pipeline of its own. Its knobs are set as any
//! node's. A frame run otherwise than the last ([`Around`]) starts its nodes over; whether the view goes on
//! from the last they tell from the motion it is given with ([`mr_parts::motion`]); what a feature switched makes otherwise starts over in the pipeline by itself.
//!
//! What its pipeline is fed is [`Boundary`]'s; when it is asked for frames, [`Live`]'s, on a
//! thread of its own ([`drive`]): the window takes the newest frame whenever it draws.
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use mr_core::of_system::OF_SYSTEM;
use mr_core::{Failure, BuiltPipeline, Invalid, Isolated, Knob, Library, Options, CompiledPipeline, RendererThread, Shot, Status, Why, Worker, compile::{Format, Output, said}, features::Supported, requested::Judgement, worker::Reported, pipeline::{Assembled, Builder, EdgeSpec, End, InputSpec, InstanceSpec, Said as Setting, Settings, chain::Chain}};
use mr_parts::{
    flown::Pose,
    host::{self, Diagnostic, Host},
    paced::Live,
    sink::{self, Sink},
};

use crate::{
    cost::Heat,
    doc::EdgeId,
    boundary::{Around, Boundary, Values},
    describe,
    said::{Kind, Said},
    switched::{self, Laid},
    window::{self, Window},
};

/// A size is applied once it has rested this long.
const REST: Duration = Duration::from_millis(150);
/// The running pipeline's status is asked for this often.
const TOLD: Duration = Duration::from_millis(250);
/// A renderer that has not answered what it was asked for this long after a restart is asked for
/// may never do: another is started beside it.
const ANSWERS: Duration = Duration::from_secs(1);
/// The stretch frame rates are counted over.
const STRETCH: Duration = Duration::from_secs(1);
/// The stretch frame times are kept for.
pub(crate) const SEEN: Duration = Duration::from_secs(10);

/// How a session's renderer is started.
#[derive(Clone, Copy)]
pub enum Launch {
    /// In a worker process: the command that serves as one, compiling with the options given.
    Process(fn(&Options) -> Result<Command, String>),
    /// On a thread of this process: a test harness's, which has no worker program to start;
    /// never a user's choice (a hard crash there takes the editor down).
    TestThread,
}

impl Default for Launch {
    /// This program as its subcommand `worker`, naming no renderer: it is handed the name of
    /// the shipped pipeline's code it runs and the pipeline to compile.
    fn default() -> Launch {
        Launch::Process(|options| {
            let me = std::env::current_exe().map_err(|e| format!("cannot find this program: {e}"))?;
            let mut command = Command::new(me);
            command.arg("worker").stdout(std::process::Stdio::null());
            // Each option that is not at its default, as the worker's command line takes it.
            command.args(host::option_args(options));
            Ok(command)
        })
    }
}

/// `command`, which starts a worker, told the files `around` lends.
fn lending(mut command: Command, around: &Around) -> Command {
    command.args(host::file_args(&around.lends()));
    command
}

/// The command running the program of `host` as a worker, its pipeline given `settings`, compiled
/// and lent files as `around` says.
fn hosting(host: &Host, around: &Around, settings: &Settings) -> Command {
    let mut command = lending(host::command(host, &around.options), around);
    command.args(settings.words());
    command
}

/// How every session is driven this frame.
#[derive(Clone, Copy, Default)]
pub struct Drive<'a> {
    /// The pose flown.
    pub pose: Option<&'a Pose>,
    /// No frame is asked for (but the first of a new pipeline, and one after a knob or a jump).
    pub paused: bool,
    /// The frame cap and the rate wanted.
    pub cap: Option<f64>,
    pub want: Option<f64>,
    pub launch: Launch,
    /// The chain of post effects inserted in every pipeline.
    pub chain: &'a Chain,
}

/// The state of an open pipeline, always one of these.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Running as shown; what its outputs leave out.
    Runs { left_out: Vec<String> },
    /// Being compiled, its pipeline anew or for an output asked for that its pipeline's code does
    /// not compute; whether a pipeline runs meanwhile.
    Compiling { runs: bool },
    /// Running as before a knob set, whose code is being built.
    Building,
    /// Does not compile (so many reasons); the last pipeline that did runs.
    NotAsShown(usize),
    /// Does not compile (so many reasons); nothing runs.
    NothingRuns(usize),
    Failed(Failure),
}

impl std::fmt::Display for State {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let reasons = |n: &usize| if *n == 1 { "1 reason".to_string() } else { format!("{n} reasons") };
        match self {
            State::Runs { left_out } if left_out.is_empty() => write!(f, "runs"),
            State::Runs { left_out } => write!(f, "runs; left out: {}", left_out.join(", ")),
            State::Compiling { runs: false } => write!(f, "compiling…"),
            State::Compiling { runs: true } => write!(f, "compiling… (the old pipeline still runs)"),
            State::Building => write!(f, "building… (what ran before the change runs on)"),
            State::NotAsShown(n) => write!(f, "does not compile ({}); still running the last pipeline that did", reasons(n)),
            State::NothingRuns(n) => write!(f, "does not compile ({})", reasons(n)),
            State::Failed(why) => write!(f, "failed at {}: {}", why.at, why.reason),
        }
    }
}

/// What a renderer answers to one request for a frame.
struct Given {
    shot: Shot,
    /// The knobs refused, each with its node, apart from the inputs (which are `shot`'s).
    knobs_refused: Vec<(String, String)>,
    /// What the frame took.
    seconds: f64,
}

/// What one frame of a driver cost, measured where its pipeline measures its own (the option
/// `time_functions`): the whole of the driver's turn giving it, each part of it the driver ran
/// outside the renderer's shot by name, and the pipeline's status of that frame (its functions'
/// times, its shot's parts and its shot's own time).
#[derive(Clone, Debug)]
pub struct Cost {
    pub whole: Duration,
    pub parts: Vec<(&'static str, Duration)>,
    pub status: Arc<Status>,
}

/// What a pipeline's driver is told, and what it got since it was last looked at.
struct Shares {
    pose: Option<Pose>,
    paused: bool,
    size: Option<[u32; 2]>,
    around: Arc<Around>,
    /// The outputs shown or used, beside those written every frame (`None`: all).
    shown: Option<Vec<String>>,
    /// The outputs whose reader takes them in shared memory ([`Session::share`]).
    shared: Vec<String>,
    /// A frame is made though paused ([`Session::again`]).
    again: bool,
    /// The outputs the last frame was asked for ([`Shares::wanted`]; all before the first).
    asked: Option<Vec<String>>,
    /// Knobs to set before its next frame.
    knobs: Vec<Knob>,
    /// The pipeline to hand its pipeline's code before its next frame, its number among those
    /// handed, and the library it is fed by.
    take: Option<(u64, BuiltPipeline, Library)>,
    /// The settings its pipeline is run again with, before its next frame ([`Isolated::build`]).
    build: Option<Settings>,
    /// The number of the one handed, until its pipeline tells whether it took over.
    taking: Option<u64>,
    /// The nodes of the chain of post effects.
    chain: Vec<String>,
    /// The view of this frame was set where it is, not moved there: it is given with no motion.
    jumped: bool,
    /// This frame is run otherwise than the last ([`Around`]): the chain's nodes start over.
    otherwise: bool,
    restarts: Restarts,
    pace: Live,
    stop: bool,
    /// A frame is under way.
    asking: bool,
    got: Got,
}

/// What a driver got.
#[derive(Default)]
struct Got {
    /// Frames given.
    frames: u64,
    /// The newest one's.
    outputs: Option<Arc<Vec<Output>>>,
    /// Those shown no more: large, they are let go of by the driver.
    spent: Vec<Arc<Vec<Output>>>,
    /// What was written last, per output, or why not.
    written: Vec<(String, Result<String, String>)>,
    /// When each was given, and what it took.
    times: Vec<(Instant, f64)>,
    /// The knobs refused, each with its node; the inputs refused and what else there is to say.
    refused: Vec<(String, String)>,
    said: Vec<String>,
    /// The pipelines handed, by number, that took over, or why one did not.
    took: Vec<(u64, Result<(), String>)>,
    /// What its pipeline built, run again.
    built: Option<Result<Reported, String>>,
    failure: Option<Failure>,
    /// Its renderer restarted: why its pipeline was compiled anew for it, if it was.
    restarted: Option<Option<String>>,
    /// Knobs of the last run were refused, or it failed before all were set: the pipeline holds
    /// what its compiled pipeline does not.
    unset: bool,
    building: bool,
    status: Option<Arc<Status>>,
    cost: Option<Arc<Cost>>,
    /// The times of the last frames measured: each status told is fed to it here, as the window
    /// may look at the newest alone.
    heat: Heat,
    /// An output asked for is not computed yet, its pipeline being compiled; and the count of
    /// frames with the one that last ended such a wait.
    awaited: bool,
    answered: u64,
}

/// A pipeline's renderer is driven on a thread of its own: its next frame is asked for as soon
/// as the last was given (or the cap allows), whenever the window looks.
struct Shared {
    shares: Mutex<Shares>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Shares> {
        self.shares.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// How a restart asked of a driver stands.
#[derive(Clone, Copy, PartialEq)]
enum Restarts {
    No,
    Asked,
    UnderWay,
    /// Restarted after so many frames, the first since not taken yet.
    Begins { frames: u64 },
}

/// What a driver does next.
enum Next {
    Frame { pose: Option<Pose>, jumped: bool, size: Option<[u32; 2]>, paused: bool, around: Arc<Around>, wanted: Option<Vec<String>>, shared: Vec<String>, set: Box<Set> },
    /// Its renderer restarts.
    Restart,
    Status,
    Stop,
}

/// What is done to a pipeline before a frame, in this order.
struct Set {
    /// The settings its pipeline is run again with.
    build: Option<Settings>,
    /// The pipeline it is handed, and the library that is fed by.
    take: Option<(BuiltPipeline, Library)>,
    knobs: Vec<Knob>,
    /// The nodes started over (one it does not compute has nothing to start over).
    over: Vec<String>,
}

/// Waits for what there is to do; while a pipeline handed is waited for, frames are made though
/// paused (a pipeline's code takes one over between two runs); so they are, at the session's pace,
/// while the last was not made of all its pipeline's nodes give (`loading`), and until one is
/// (`whole`) the chain's nodes start over; `first`: a frame is made at
/// once, as the first is; `told`: when the status was last asked for.
fn next(shared: &Shared, first: bool, (loading, whole): (bool, bool), told: Option<Instant>) -> Next {
    let mut s = shared.lock();
    loop {
        if s.stop {
            return Next::Stop;
        }
        if s.restarts == Restarts::Asked {
            s.restarts = Restarts::UnderWay;
            return Next::Restart;
        }
        if s.got.failure.is_some() {
            s = shared.wake.wait(s).unwrap_or_else(PoisonError::into_inner);
            continue;
        }
        if first || s.take.is_some() || s.build.is_some() || !s.knobs.is_empty() || s.jumped || s.otherwise || s.again || (s.paused && loading || s.goes_on()) && s.pace.due() {
            s.asking = true;
            let knobs = std::mem::take(&mut s.knobs);
            let paused = s.paused;
            s.again = false;
            let (at, take) = s.take.take().map(|(at, pipeline, lib)| (at, (pipeline, lib))).unzip();
            let build = s.build.take();
            s.taking = at.or(s.taking);
            s.got.awaited |= s.asks_more();
            let (around, wanted, shared) = (s.around.clone(), s.wanted(), s.shares());
            s.asked.clone_from(&wanted);
            let over = if std::mem::take(&mut s.otherwise) || !whole { s.chain.clone() } else { vec![] };
            let jumped = std::mem::take(&mut s.jumped);
            return Next::Frame { pose: s.pose, jumped, size: s.size, paused, around, wanted, shared, set: Box::new(Set { build, take, knobs, over }) };
        }
        let stale = told.map_or(Duration::ZERO, |t| TOLD.saturating_sub(t.elapsed()));
        if stale.is_zero() {
            return Next::Status;
        }
        let due = s.pace.wait().filter(|_| loading || s.goes_on()).unwrap_or(stale);
        s = shared.wake.wait_timeout(s, due.min(stale)).unwrap_or_else(PoisonError::into_inner).0;
    }
}

/// What doing as a frame is told came to, before its values are made.
struct Done {
    knobs_refused: Vec<(String, String)>,
    /// Whether the pipeline handed last took over, or why not, where that was told.
    took: Option<Result<(), String>>,
    /// A feature was switched by a knob set ([`Shot::switched`]).
    switched: bool,
}

/// Does as `set` says, before the frame's values are made: they are made for what runs then.
/// `wants`: the outputs asked for from this frame on, where they changed, named once the knobs are
/// set: what is compiled for them is of the features switched.
/// `shares`: those of them asked for in shared memory, where these changed, the others as words.
/// `taking`: a pipeline handed before is awaited.
/// `restarted`: the inputs the frame before left to be given what is held now, joined by those whose
/// readers' state started over here.
fn ready(
    renderer: &dyn Isolated,
    set: Set,
    wants: Option<Option<Vec<String>>>,
    shares: Option<Vec<String>>,
    taking: bool,
    restarted: &mut Vec<String>,
) -> Result<Done, Failure> {
    let tells = taking || set.take.is_some() || !set.over.is_empty() || wants.is_some();
    let mut took = None;
    if let Some((pipeline, _)) = &set.take {
        took = renderer.take_pipeline(pipeline).wait()?.err().map(Err);
    }
    let (mut knobs_refused, mut switched) = (vec![], false);
    for knob in set.knobs {
        let instance = knob.0.clone();
        let shot = renderer.shoot(vec![knob], false).wait()?;
        knobs_refused.extend(shot.refused.into_iter().map(|why| (instance.clone(), why)));
        knobs_refused.extend(shot.unbuilt);
        restarted.extend(shot.restarted);
        switched |= shot.switched;
        took = took.or(shot.took);
    }
    for instance in set.over {
        // Refused only of a node not computed, or by a failed pipeline, as the frame says.
        let _ = renderer.start_over(vec![instance]).wait()?;
    }
    if let Some(names) = wants {
        // Answered before the frame, on the same thread; its failure is the frame's.
        let _ = renderer.want_outputs(names);
    }
    if let Some(names) = shares {
        let _ = renderer.give_as(names.into_iter().map(|n| (n, Format::Shared)).collect());
    }
    if tells {
        // What runs now, and what it is to be given, is the pipeline's to say.
        let shot = renderer.shoot(vec![], false).wait()?;
        restarted.extend(shot.restarted);
        knobs_refused.extend(shot.unbuilt);
        switched |= shot.switched;
        took = took.or(shot.took);
    }
    Ok(Done { knobs_refused, took, switched })
}

/// A frame of inputs `values`, `knobs_refused` before it; `restarted`: the inputs it leaves to the
/// next to be given what is held then (a switch that waited for its pipeline is made after it).
fn shot(renderer: &dyn Isolated, values: Values, mut knobs_refused: Vec<(String, String)>, restarted: &mut Vec<String>) -> Result<Given, Failure> {
    let t = Instant::now();
    let mut shot = renderer.shoot_with(vec![], values.driven, true).wait()?;
    *restarted = std::mem::take(&mut shot.restarted);
    knobs_refused.append(&mut shot.unbuilt);
    Ok(Given { shot, knobs_refused, seconds: t.elapsed().as_secs_f64() })
}

impl Shares {
    /// Whether a pipeline is to be handed, or handed and not told of yet.
    fn takes(&self) -> bool {
        self.take.is_some() || self.taking.is_some()
    }

    /// Whether frames are asked for at its pace.
    fn goes_on(&self) -> bool {
        !self.paused || self.takes()
    }

    /// The outputs a frame is to give: those shown (`None`: all) and those written every frame,
    /// each once, in order.
    fn wanted(&self) -> Option<Vec<String>> {
        let mut names = self.shown.clone()?;
        names.extend(self.around.write.iter().cloned());
        names.sort();
        names.dedup();
        Some(names)
    }

    /// The outputs a frame is to give in shared memory: those its reader takes so, but for any
    /// written every frame, which is written of its words.
    fn shares(&self) -> Vec<String> {
        self.shared.iter().filter(|n| !self.around.write.contains(n)).cloned().collect()
    }

    /// Whether the next frame is asked for an output the last was not.
    fn asks_more(&self) -> bool {
        let Some(asked) = &self.asked else { return false };
        self.wanted().is_none_or(|w| w.iter().any(|n| !asked.contains(n)))
    }
}

/// Drives `renderer`, running `graph`, until told to stop.
fn drive(shared: &Shared, renderer: &mut dyn Isolated, graph: &BuiltPipeline, lib: &Library, around: &Around) {
    let mut boundary = Boundary::of(graph, lib, around);
    // The input nodes fed, and of what was handed last, until it takes over.
    let mut fed_instances = graph.inputs.clone();
    let mut handed = None::<(BuiltPipeline, Library)>;
    let (mut first, mut told) = (true, None::<Instant>);
    // The outputs last asked of the renderer: all, as it starts.
    let mut asked_for = None::<Vec<String>>;
    // Those last asked for in shared memory: none, as it starts.
    let mut shared_so = vec![];
    // The inputs the frame before left to be given anew: the next is made at once.
    let mut restarted = vec![];
    // Paused, the last frame lacked what its pipeline's nodes were still making.
    let mut loading = false;
    // A frame since the start, or the last switch of a feature, was made of all they give: a world
    // made inside comes some runs later. The chain's nodes start over in each frame until then, as
    // for another world, so that no effect keeps a picture without it.
    let mut whole = false;
    loop {
        let mut given = None;
        let mut over = None;
        let mut frame = None;
        let (mut asks, mut withheld) = (false, false);
        // The driver's turn giving a frame, and each part of it the driver ran itself.
        let (mut turn, mut parts) = (None, vec![]);
        match next(shared, first || !restarted.is_empty(), (loading, first || whole), told) {
            Next::Stop => return,
            Next::Status => {}
            Next::Restart => {
                let mut how = renderer.restart().wait();
                if let Ok(how) = &mut how {
                    restarted = std::mem::take(&mut how.restarted);
                }
                // Its next run is its first; it is told of with its status, asked for below.
                (over, first, whole, told) = (Some(how), true, false, None);
            }
            Next::Frame { pose, jumped, size, paused, around, wanted, shared: shares, mut set } => {
                if let Some(settings) = set.build.take() {
                    let built = renderer.build(&settings).wait();
                    shared.lock().got.built = Some(built.unwrap_or_else(|f| Err(f.to_string())));
                }
                handed = set.take.clone().or(handed);
                let fed = Instant::now();
                turn = Some(fed);
                // Named again to a pipeline handed: it may give what the one before did not.
                let wants = (wanted != asked_for || set.take.is_some()).then(|| wanted.clone());
                asked_for = wanted;
                let shares = (shares != shared_so || set.take.is_some()).then(|| shares.clone());
                if let Some(names) = &shares {
                    shared_so.clone_from(names);
                }
                let mut s = shared.lock();
                // Whether an output waited for came is the pipeline's to say, of this frame.
                asks = first || !set.knobs.is_empty() || s.got.awaited;
                s.pace.asked();
                let taking = s.taking.is_some();
                drop(s);
                let knobs = set.knobs.clone();
                let mut done = ready(&*renderer, *set, wants, shares, taking, &mut restarted);
                parts.push(("set changed knobs", fed.elapsed()));
                let mut s = shared.lock();
                whole &= !matches!(&done, Ok(d) if d.switched);
                s.got.unset = done.as_ref().map_or(true, |d| !d.knobs_refused.is_empty());
                if let Ok(done) = &mut done
                    && let Some(how) = done.took.take()
                    && let Some(n) = s.taking.take()
                {
                    // Other input nodes are fed anew, whole; the same ones go on.
                    let same = |a: &[InputSpec], b: &[InputSpec]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (&a.name, &a.ty) == (&b.name, &b.ty));
                    if let Some((pipeline, lib)) = handed.take().filter(|h| how.is_ok() && !same(&h.0.inputs, &fed_instances)) {
                        boundary = Boundary::of(&pipeline, &lib, &s.around);
                        fed_instances = pipeline.inputs;
                    }
                    s.got.took.push((n, how));
                }
                // The first shown is of what it is handed.
                withheld = first && s.taking.is_some();
                drop(s);
                let made = Instant::now();
                let values = match &mut boundary {
                    Ok(b) => {
                        b.follow(&around);
                        b.set(&knobs);
                        b.values(pose.as_ref(), size, jumped)
                    }
                    // Its compilation says why, where it belongs.
                    Err(_) => Ok(Values::default()),
                };
                let values = values.unwrap_or_else(|e| {
                    shared.lock().got.said.push(e);
                    Values::default()
                });
                parts.push(("inputs: the driven values", made.elapsed()));
                given = Some(done.and_then(|done| shot(&*renderer, values, done.knobs_refused, &mut restarted)));
                whole &= !matches!(&given, Some(Ok(g)) if g.shot.switched);
                loading = (paused || !whole) && renderer.status().wait().is_ok_and(|s| !s.holds_all);
                whole |= !loading;
                shared.lock().pace.given();
                frame = Some((around, size));
            }
        }
        let mut written = vec![];
        let wrote = Instant::now();
        if let (Some((around, size)), Some(Ok(Given { shot: Shot { outputs: Ok(outputs), .. }, .. }))) = (&frame, &given) {
            for output in outputs.iter().filter(|o| !withheld && around.write.contains(&o.name)) {
                let to = around.files(&output.name);
                if !to.is_empty() {
                    written.push((output.name.clone(), write(output, &to, *size)));
                }
            }
        }
        parts.push(("write outputs to files", wrote.elapsed()));
        let failed = given.as_ref().is_some_and(|g| g.as_ref().map_or(true, |g| g.shot.outputs.is_err()));
        let mut status = None;
        let measured = frame.as_ref().is_some_and(|f| f.0.options.time_functions);
        if failed || asks || told.is_none_or(|t| t.elapsed() >= TOLD) {
            let asked = Instant::now();
            status = Some(renderer.status().wait());
            parts.push(("ask the renderer's status", asked.elapsed()));
            told = Some(Instant::now());
        }
        let seconds = given.as_ref().and_then(|g| g.as_ref().ok()).map(|g| g.seconds);
        let mut spent = std::mem::take(&mut shared.lock().got.spent);
        let mut s = shared.lock();
        s.asking &= given.is_none();
        first &= given.is_none() || withheld;
        if let Some(over) = over {
            s.restarts = if over.is_ok() { Restarts::Begins { frames: s.got.frames } } else { Restarts::No };
            // The time it stood failed is no run missed.
            s.pace.restart();
            (s.got.failure, s.got.unset) = (over.as_ref().err().cloned(), false);
            if let Ok(over) = over {
                s.got.said.extend(over.refused);
                s.got.restarted = Some(over.compiled);
            }
        }
        let got = &mut s.got;
        match given {
            Some(Ok(given)) => {
                got.said.extend(given.shot.refused);
                got.refused.extend(given.knobs_refused);
                got.written.retain(|w| !written.iter().any(|n| n.0 == w.0));
                got.written.append(&mut written);
                match given.shot.outputs {
                    Ok(_) if withheld => {}
                    Ok(outputs) => {
                        got.frames += 1;
                        spent.extend(got.outputs.replace(Arc::new(outputs)));
                        got.times.push((Instant::now(), given.seconds));
                    }
                    Err(f) => got.failure = Some(f),
                }
            }
            Some(Err(f)) => got.failure = Some(f),
            None => {}
        }
        let status = status.map(|s| s.map(Arc::new));
        // A pipeline compiled before the measuring was asked for measures nothing.
        let shot = status.as_ref().and_then(|s| s.as_ref().ok()).and_then(|s| s.shot);
        if let (true, Some(turn), Some(seconds), Some(shot), Some(Ok(status))) = (measured, turn, seconds, shot, &status) {
            // The renderer's shot is measured inside the frame asked of it: the rest of that is
            // the hand-over between the threads (or processes).
            parts.push(("hand the frame to the renderer and back", Duration::from_secs_f64(seconds).saturating_sub(shot)));
            got.cost = Some(Arc::new(Cost { whole: turn.elapsed(), parts, status: status.clone() }));
        }
        match status {
            Some(Ok(status)) => {
                got.building = !status.building.is_empty();
                if std::mem::replace(&mut got.awaited, status.asking.awaited()) && !got.awaited {
                    got.answered = got.frames;
                }
                got.failure = got.failure.take().or(status.failure.clone());
                got.heat.feed(&status);
                got.status = Some(status);
            }
            Some(Err(f)) => got.failure = got.failure.take().or(Some(f)),
            None => {}
        }
    }
}

/// Writes `output` to every file of `to`; what is said of it, or, once all were tried, why one
/// or more were not written.
fn write(output: &Output, to: &[Sink], size: Option<[u32; 2]>) -> Result<String, String> {
    let (mut wrote, mut failed) = (vec![], vec![]);
    for to in to {
        match sink::deliver(output, to, size).and_then(|path| path.ok_or("it goes to no file".into())) {
            Ok(path) => wrote.push(format!("wrote {}", path.display())),
            Err(why) => failed.push(why),
        }
    }
    if failed.is_empty() { Ok(wrote.join("; ")) } else { Err(failed.into_iter().chain(wrote).collect::<Vec<_>>().join("; ")) }
}

/// An output of the last frame, to be written once to every file it goes to.
pub(crate) struct WriteOne {
    given: Arc<Vec<Output>>,
    at: usize,
    pub to: Vec<Sink>,
    size: Option<[u32; 2]>,
    /// What reads its words back where it came in shared memory.
    window: Option<Arc<Window>>,
}

impl WriteOne {
    /// Writes it (any thread): where, in words, or why not.
    pub fn write(&self) -> Result<String, String> {
        let output = &self.given[self.at];
        let written = window::worded(output, self.window.as_deref()).and_then(|o| write(&o, &self.to, self.size));
        written.map_err(|e| format!("output `{}`: {e}", output.name))
    }
}

/// The outputs of frame `new` with the last value of each of `old` it does not give (one not
/// asked for now), and what is left of `old` (moved out of it where nothing else holds it).
fn kept(new: Arc<Vec<Output>>, old: Arc<Vec<Output>>) -> (Arc<Vec<Output>>, Arc<Vec<Output>>) {
    let missing = |o: &Output| !new.iter().any(|n| n.name == o.name);
    if !old.iter().any(missing) {
        return (new, old);
    }
    let (left, spent): (Vec<Output>, _) = match Arc::try_unwrap(old) {
        Ok(old) => {
            let (left, spent): (Vec<Output>, Vec<Output>) = old.into_iter().partition(missing);
            (left, Arc::new(spent))
        }
        Err(old) => (old.iter().filter(|o| missing(o)).cloned().collect(), old),
    };
    let mut all = Arc::unwrap_or_clone(new);
    all.extend(left);
    (Arc::new(all), spent)
}

/// A pipeline in its renderer, its driver, and what was last taken from it.
struct Run {
    /// The pipeline it runs, the knobs set since among it, without the chain's nodes.
    of: BuiltPipeline,
    /// What its pipeline's code runs now, the chain's nodes among it, and, each by its number, the
    /// pipelines handed since that it has not told of.
    runs: BuiltPipeline,
    handed: Vec<(u64, BuiltPipeline)>,
    /// How many pipelines it was handed.
    count: u64,
    /// Why its pipeline could not take over the one handed last.
    untaken: Option<String>,
    /// Whether that is one its pipeline built, run again; and what it is run again with, until it
    /// answers.
    restated: bool,
    given: Option<Settings>,
    /// Of a source built anew: what the session is once it is shown.
    rebuilt: Option<Box<Rebuilt>>,
    around: Arc<Around>,
    shared: Arc<Shared>,
    driver: Option<JoinHandle<()>>,
    /// Frames taken, and how often it was restarted.
    frames: u64,
    restarted: u64,
    outputs: Arc<Vec<Output>>,
    failure: Option<Failure>,
    building: bool,
    status: Option<Arc<Status>>,
    /// With times measured, what the last frame measured cost.
    cost: Option<Arc<Cost>>,
    /// What each node cost of the last frames measured.
    heat: Heat,
    /// When each of the last frames was given, and what it took.
    times: VecDeque<(Instant, f64)>,
    told: Told,
}

/// What a pipeline is started to run: the pipeline it was compiled of, and the same with the
/// chain's nodes, which are named; the pipeline is handed that where it was not compiled of it.
struct Begun {
    of: BuiltPipeline,
    chained: BuiltPipeline,
    instances: Vec<String>,
    with_chain: bool,
}

/// What the log was told of a pipeline: of its builds, and of its pipeline.
#[derive(Default)]
struct Told {
    builds: usize,
    features: Vec<String>,
    apart: Vec<mr_core::identity::Apart>,
    sizeless: Vec<String>,
    warned: Vec<(String, String)>,
}

impl Told {
    /// What was told holds of the pipeline taking its place too: what is said of the pipeline, not
    /// of its builds, which are that pipeline's own.
    fn passed_on(&self) -> Told {
        Told { features: self.features.clone(), apart: self.apart.clone(), sizeless: self.sizeless.clone(), warned: self.warned.clone(), ..Told::default() }
    }
}

impl Run {
    /// `begun` of `lib` running in `renderer`, which sets `knobs` first.
    fn start(begun: Begun, lib: &Library, (mut renderer, knobs): (Box<dyn Isolated + Send>, Vec<Knob>), around: Arc<Around>, (shown, shared): (&Option<Vec<String>>, &[String]), size: Option<[u32; 2]>, drive: &Drive) -> Run {
        let name = renderer.name().to_string();
        let Begun { of, chained, instances, with_chain } = begun;
        let handed = if with_chain || chained == of { vec![] } else { vec![(1, chained.clone())] };
        let take = handed.last().map(|(n, g)| (*n, g.clone(), lib.clone()));
        let runs = if with_chain { chained } else { of.clone() };
        let shares = Shares {
            take,
            build: None,
            taking: None,
            pose: drive.pose.copied(),
            paused: drive.paused,
            size,
            around: around.clone(),
            shown: shown.clone(),
            shared: shared.to_vec(),
            again: false,
            asked: None,
            knobs,
            jumped: false,
            otherwise: false,
            restarts: Restarts::No,
            chain: instances,
            pace: Live::new(&name, size, drive.cap, drive.want).expect("rates accepted before"),
            stop: false,
            asking: true,
            got: Got::default(),
        };
        let shared = Arc::new(Shared { shares: Mutex::new(shares), wake: Condvar::new() });
        let (own, made, fed, lib) = (shared.clone(), runs.clone(), around.clone(), lib.clone());
        let driver = std::thread::Builder::new().name(format!("{name} driven")).spawn(move || self::drive(&own, &mut *renderer, &made, &lib, &fed));
        let (driver, failure) = match driver {
            Ok(d) => (Some(d), None),
            Err(e) => (None, Some(Failure::new("the renderer's driver", e.to_string()))),
        };
        shared.lock().got.failure = failure;
        Run {
            count: handed.len() as u64,
            of,
            runs,
            handed,
            untaken: None,
            restated: false,
            given: None,
            rebuilt: None,
            around,
            shared,
            driver,
            frames: 0,
            restarted: 0,
            outputs: Arc::default(),
            failure: None,
            building: false,
            status: None,
            cost: None,
            heat: Heat::default(),
            times: VecDeque::new(),
            told: Told::default(),
        }
    }

    /// Changes what its driver is told.
    fn tell(&self, change: impl FnOnce(&mut Shares)) {
        change(&mut self.shared.lock());
        self.shared.wake.notify_all();
    }

    /// Runs `chained`, the pipeline `of` with the chain's `instances`, from now on: by the knobs
    /// that differ where nothing else does, else handed it.
    fn become_of(&mut self, of: BuiltPipeline, (chained, instances): (BuiltPipeline, Vec<String>), lib: &Library) {
        let knobs = knobs_of_both(&self.runs, &chained, lib).unwrap_or_default();
        let same = bare(&self.runs) == bare(&chained);
        let newest = self.handed.last().map(|h| &h.1);
        let hand = newest.map_or(!same, |n| *n != chained);
        for g in std::iter::once(&mut self.runs).chain(self.handed.iter_mut().map(|h| &mut h.1)) {
            set_as(g, &chained);
        }
        if hand {
            self.count += 1;
            self.handed.push((self.count, chained.clone()));
        }
        self.of = of;
        let take = hand.then_some((self.count, chained, lib.clone()));
        self.tell(|s| {
            set_later(&mut s.knobs, knobs);
            s.chain = instances;
            s.take = take.or(s.take.take());
        });
    }

    /// Takes over what `took` tells of the pipelines handed; an output only the one before gave is
    /// given no more.
    fn told_of(&mut self, took: Vec<(u64, Result<(), String>)>) {
        for (n, how) in took {
            let Some(at) = self.handed.iter().position(|h| h.0 == n) else { continue };
            let (_, runs) = self.handed.drain(..=at).next_back().expect("found");
            match how {
                Ok(()) => {
                    self.restated = false;
                    let before = std::mem::replace(&mut self.runs, runs);
                    let gone = |o: &Output| before.outputs.iter().any(|b| b.0 == o.name) && !self.runs.outputs.iter().any(|r| r.0 == o.name);
                    if self.outputs.iter().any(gone) {
                        let outputs = self.outputs.iter().filter(|o| !gone(o)).cloned().collect();
                        self.outputs = Arc::new(outputs);
                    }
                }
                // Another handed since may be taken.
                Err(why) if self.handed.is_empty() => self.untaken = Some(why),
                Err(_) => {}
            }
        }
    }

    /// Takes what its driver got (`written`: what was last written); the knobs refused, if a frame
    /// or a failure came.
    fn take(&mut self, written: &mut Vec<(String, String)>, say: &mut Vec<Said>) -> Option<Vec<(String, String)>> {
        let mut s = self.shared.lock();
        if matches!(s.restarts, Restarts::Begins { frames } if s.got.frames > frames || s.got.failure.is_some()) {
            s.restarts = Restarts::No;
        }
        let got = &mut s.got;
        say.extend(got.said.drain(..).map(|t| Said::new(Kind::Refused, "", t)));
        let came = got.frames != self.frames || got.failure.is_some() && self.failure.is_none();
        self.frames = got.frames;
        self.failure.clone_from(&got.failure);
        if let Some(compiled) = got.restarted.take() {
            self.restarted += 1;
            if compiled.is_some() {
                self.told.builds = 0;
            }
            let how = compiled.map_or_else(|| "restarted".into(), |why| format!("restarted, compiled anew: {why}"));
            say.push(Said::new(Kind::Restart, "", how));
        }
        self.building = got.building;
        if self.status.as_ref().map(Arc::as_ptr) != got.status.as_ref().map(Arc::as_ptr) {
            self.heat.clone_from(&got.heat);
        }
        self.status.clone_from(&got.status);
        if !self.around.options.time_functions {
            got.cost = None;
        }
        self.cost.clone_from(&got.cost);
        self.times.extend(got.times.drain(..));
        let now = Instant::now();
        while self.times.front().is_some_and(|(t, _)| now - *t > SEEN) {
            self.times.pop_front();
        }
        if let Some(outputs) = got.outputs.take() {
            let (outputs, old) = kept(outputs, std::mem::take(&mut self.outputs));
            self.outputs = outputs;
            got.spent.push(old);
        }
        for (output, wrote) in got.written.drain(..) {
            let text = match wrote {
                Ok(w) => w,
                Err(e) => format!("not written: {e}"),
            };
            let was = written.iter().find(|w| w.0 == output).map(|w| w.1.clone());
            if was.as_ref() != Some(&text) {
                say.push(Said::new(Kind::File, output.clone(), format!("output {output}: {text}")));
                written.retain(|w| w.0 != output);
                written.push((output, text));
            }
        }
        let (refused, took) = (came.then(|| std::mem::take(&mut got.refused)), std::mem::take(&mut got.took));
        drop(s);
        self.told_of(took);
        refused
    }

    /// Says what its status tells of builds for the first time, `laid` over its
    /// pipeline.
    fn news(&mut self, laid: &Laid, say: &mut Vec<Said>) {
        let (Some(s), told) = (&self.status, &mut self.told) else { return };
        for b in s.builds.iter().skip(told.builds) {
            say.push(Said::new(Kind::Build, b.function.clone(), format!("built {b}")));
        }
        told.builds = s.builds.len();
        // The value before the chain is the one its pipeline's output gives.
        let own = s.features.iter().filter(|f| self.runs.outputs.iter().all(|o| o.0 != f.output) || self.of.outputs.iter().any(|o| o.0 == f.output));
        let unrequested: Vec<String> = own.filter_map(|f| laid.notice(f)).collect();
        for n in unrequested.iter().filter(|n| !told.features.contains(n)) {
            say.push(Said::new(Kind::Other, "", n.clone()));
        }
        told.features = unrequested;
        for a in s.apart.iter().filter(|a| !told.apart.contains(a)) {
            say.push(Said::new(Kind::Other, a.instance.clone(), a.to_string()));
        }
        told.apart.clone_from(&s.apart);
        // Once an input, also where a pipeline made after it says it again.
        for (input, warning) in &s.sizeless {
            if !told.sizeless.contains(input) {
                say.push(Said::new(Kind::Other, input.clone(), format!("warning: {warning}")));
                told.sizeless.push(input.clone());
            }
        }
        for (instance, warning) in s.warned.iter().filter(|w| !told.warned.contains(w)) {
            say.push(Said::new(Kind::Other, instance.clone(), format!("warning: {warning}")));
        }
        told.warned.clone_from(&s.warned);
    }

    /// Whether its driver is asked to restart its renderer: not one that never made its pipeline,
    /// or is being restarted, or whose compiled pipeline lacks a knob of its pipeline, refused as
    /// it failed.
    fn restart(&mut self) -> bool {
        let mut s = self.shared.lock();
        if self.driver.is_none() || self.unmade() || matches!(s.restarts, Restarts::Asked | Restarts::UnderWay) || s.got.unset {
            return false;
        }
        (s.restarts, s.got.failure) = (Restarts::Asked, None);
        drop(s);
        self.failure = None;
        self.shared.wake.notify_all();
        true
    }

    /// Whether its driver has not come to the restart it was asked for: its renderer still answers
    /// what it was asked before.
    fn holds_up(&self) -> bool {
        self.shared.lock().restarts == Restarts::Asked
    }

    /// Whether its pipeline was never made.
    fn unmade(&self) -> bool {
        self.failure.is_some() && self.status.as_ref().is_none_or(|s| !s.made)
    }

    /// Whether an output asked for is still to come in a frame, its pipeline's code not computing
    /// it yet, a pipeline handed is not taken over yet, or the first run after a restart is not
    /// taken: what it came to is not known. No output while paused: no frame is asked for, so none
    /// brings it.
    fn awaits(&self) -> bool {
        let s = self.shared.lock();
        s.restarts != Restarts::No || s.got.failure.is_none() && (s.takes() || s.build.is_some() || self.given.is_some() || !s.got.took.is_empty() || !s.paused && (s.got.awaited || s.got.answered > self.frames || s.asks_more()))
    }

    /// Whether a frame is under way, was given and not taken, or is to come for a knob or with
    /// an output asked for.
    fn busy(&self) -> bool {
        if self.awaits() {
            return true;
        }
        let s = self.shared.lock();
        s.got.failure.is_none() && (s.asking || !s.knobs.is_empty() || s.got.frames != self.frames)
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.tell(|s| s.stop = true);
        if let Some(d) = self.driver.take() {
            let _ = d.join();
        }
    }
}

/// Threads dropping renderers (a renderer waits for its thread, which may be compiling).
#[derive(Clone, Default)]
pub struct Leaving(Arc<Mutex<Vec<JoinHandle<()>>>>);

impl Leaving {
    /// Drops `what` on a thread of its own.
    pub fn leave<T: Send + 'static>(&self, what: T) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|t| !t.is_finished());
        all.push(std::thread::spawn(move || drop(what)));
    }

    /// Does `work` on a thread of its own.
    pub(crate) fn spawn(&self, work: impl FnOnce() + Send + 'static) {
        self.leave(Work(Some(work)));
    }

    /// Waits for every one.
    pub fn wait(&self) {
        let all: Vec<_> = self.0.lock().unwrap_or_else(PoisonError::into_inner).drain(..).collect();
        for t in all {
            let _ = t.join();
        }
    }
}

/// Work done when dropped.
struct Work<F: FnOnce()>(Option<F>);

impl<F: FnOnce()> Drop for Work<F> {
    fn drop(&mut self) {
        if let Some(work) = self.0.take() {
            work();
        }
    }
}

fn failed(f: &Failure) -> Said {
    Said::new(Kind::Failure, f.at.clone(), format!("failed at {}: {}", f.at, f.reason))
}

/// The frames given over a stretch: how many, how many a second, and their times in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speed {
    pub frames: usize,
    pub fps: f64,
    pub mean: f64,
    /// The 99th percentile of the times, and the longest.
    pub p99: f64,
    pub worst: f64,
}

/// What the builder of `graph` of `lib` builds with `chain` in it: the pipeline is the document's as
/// edited, so nothing else is set.
fn with_chain(graph: &BuiltPipeline, lib: &Library, chain: &Chain) -> Assembled {
    let built = Builder::of(graph.clone(), lib.clone()).build(&Settings::default(), Some(chain));
    built.expect("no setting to refuse")
}

/// Why the chain of a source whose worker cannot be handed a pipeline is not shown.
const UNHANDED: &str = "the pipeline running is its source's own, which cannot be handed another pipeline";

/// An open pipeline running.
pub struct Session {
    name: String,
    lib: Library,
    /// The pipeline followed, as its pipeline's code and the user say it.
    graph: BuiltPipeline,
    /// The pipeline the newest pipeline's code is made of ([`Session::run_as`]), the knobs set
    /// since among it.
    runs: BuiltPipeline,
    /// What is laid over the pipeline in what runs.
    laid: Laid,
    /// The pipeline shown.
    current: Option<Run>,
    /// The pipeline replacing it once it gave its first frame.
    next: Option<Run>,
    /// Why `graph` does not compile.
    reasons: Vec<Invalid>,
    /// The frame's size applied, and one asked for since when.
    size: Option<[u32; 2]>,
    resting: Option<([u32; 2], Instant)>,
    /// A restart is asked for ([`Session::restart`]), made at the next look.
    to_restart: bool,
    /// When a restart was asked of the driver of the one running, until that comes to it.
    restarting: Option<Instant>,
    /// Pipelines started, those restarted in their place, frames given, all told.
    started: u64,
    restarted: u64,
    frames: u64,
    rates: (Option<f64>, Option<f64>),
    around: Arc<Around>,
    /// The outputs shown or used ([`Session::show`]).
    shown: Option<Vec<String>>,
    /// Those taken in shared memory ([`Session::share`]).
    shared: Vec<String>,
    /// The chain of post effects inserted in its pipelines, and why it is not shown.
    chain: Chain,
    unchained: Option<String>,
    /// The pipelines last looked at with the chain's nodes, or with its closing step alone, each
    /// without the knobs of its nodes, the options, and why it is refused.
    looked: Vec<(BuiltPipeline, Options, Option<String>)>,
    /// What there is to say at the next look.
    unsaid: Vec<Said>,
    /// What was written last, per output.
    written: Vec<(String, String)>,
    leaving: Leaving,
    /// Of a pipeline built from its source by a host: the host, and the watch on its files.
    hosted: Option<Hosted>,
    /// Of a source, whether the pipeline's code compiled last was not handed the pipeline shown (it
    /// could not be: [`Worker::start_built`]), its knobs set on its own pipeline.
    unhanded: bool,
    /// The settings its pipeline's code is to be given, and those the pipeline followed was built
    /// by.
    settings: Settings,
    built: Settings,
    /// Why its pipeline built nothing given those.
    unbuilt: Option<Invalid>,
    /// Of a shipped pipeline: its name, handed a worker process started by [`Launch`] with the
    /// pipeline shown.
    shipped: Option<String>,
    /// The pipeline a source built anew gave, once its pipeline's code is shown
    /// ([`Session::rebuilt`]).
    rebuilt: Option<Rebuilt>,
}

/// A pipeline built from its Rust source by its host ([`mr_parts::host`]): the source's file,
/// the host, the pipeline its worker reported, and that worker, started with the default
/// options and the settings it was opened with (each worker started for it later is given them
/// too); the source's text it was built from. A source that did not build has no host, the
/// pipeline it reported is empty and nothing runs: its reasons are why.
pub struct Source {
    pub file: PathBuf,
    pub host: Option<Host>,
    pub reported: Reported,
    pub started: Option<Worker>,
    pub settings: Settings,
    pub text: String,
    pub reasons: Vec<Invalid>,
}

/// What a source built anew is once its pipeline is shown.
#[derive(Clone)]
pub struct Rebuilt {
    /// Its pipeline, the knobs set live set on it again.
    pub graph: BuiltPipeline,
    /// The pipeline as its worker reported it, the nodes it defines among it.
    pub reported: Reported,
    /// The library it is shown and fed by ([`host::library`]).
    pub lib: Library,
    /// Of a source, its host.
    host: Option<Host>,
    /// The source's text it was built from; none of a shipped pipeline's.
    pub text: Option<String>,
    /// The pipeline its pipeline's code is made of.
    runs: BuiltPipeline,
}

/// How often a source's files are looked at.
const WATCHED: Duration = Duration::from_millis(200);

/// The host of a session's source, and its files watched.
struct Hosted {
    /// The source's file, and its host as built last; `None`: it never built, nothing runs.
    file: PathBuf,
    host: Option<Host>,
    /// The settings it was opened with, given every worker started for it.
    settings: Settings,
    /// The pipeline as its worker last reported it (the knobs set since: [`Session::graph`]'s).
    base: BuiltPipeline,
    watch: Watch,
    /// The worker of a host built anew, until it reports its pipeline, the source's text it was
    /// built from and the settings it was given.
    pending: Option<(Pending, String, Settings)>,
    /// The source's text the pipeline shown was built from; `None`: none runs.
    runs: Option<String>,
    /// The text its pipeline was built from last, where that was refused: what runs is of an older
    /// build, and the next one compiled is of this.
    refused: Option<String>,
}

/// A host built anew, its worker, and the pipeline that worker is to report.
type Pending = (Host, Worker, mr_core::Reply<Result<Reported, String>>);

/// A thread building a host anew whenever one of the files it was built from changes.
struct Watch {
    stop: Arc<AtomicBool>,
    /// Building now.
    building: Arc<AtomicBool>,
    /// Each build, with the source's text it read.
    built: Receiver<(Result<Host, Vec<Diagnostic>>, String)>,
    thread: Option<JoinHandle<()>>,
}

impl Watch {
    /// Of the source `source`, its host built from the files `files` (none where it never
    /// built) and its text `text`: the files' times are taken here, so a change from now on is
    /// seen however late the thread starts; the source no longer `text` already is built at
    /// the first look.
    fn of(source: &Path, files: &[PathBuf], text: &str) -> Watch {
        let (stop, building) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (tell, built) = channel();
        let (source, mut files) = (source.to_path_buf(), files.to_vec());
        if !files.contains(&source) {
            files.push(source.clone());
        }
        let (stopped, busy) = (stop.clone(), building.clone());
        let stamps = |files: &[PathBuf]| files.iter().map(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok()).collect::<Vec<_>>();
        let mut seen = stamps(&files);
        if std::fs::read_to_string(&source).is_ok_and(|t| t != text) {
            let at = files.iter().position(|f| *f == source).expect("pushed");
            seen[at] = None;
        }
        let thread = std::thread::Builder::new().name(format!("{} watched", source.display())).spawn(move || {
            while !stopped.load(Ordering::Relaxed) {
                std::thread::sleep(WATCHED);
                if stamps(&files) == seen {
                    continue;
                }
                // A file being written is read once it rested; one written while it is built is
                // seen at the next look (the times are taken before the build).
                std::thread::sleep(WATCHED);
                busy.store(true, Ordering::Relaxed);
                seen = stamps(&files);
                let text = std::fs::read_to_string(&source).unwrap_or_default();
                let built = host::build(&source);
                if let Ok(h) = &built {
                    let mut now = h.sources.clone();
                    if !now.contains(&source) {
                        now.push(source.clone());
                    }
                    // A file watched before keeps the time it had before the build.
                    let had = |f: &PathBuf| files.iter().position(|g| g == f).map(|i| seen[i]);
                    seen = now.iter().map(|f| had(f).unwrap_or_else(|| stamps(std::slice::from_ref(f))[0])).collect();
                    files = now;
                }
                let gone = tell.send((built, text)).is_err();
                busy.store(false, Ordering::Relaxed);
                if gone {
                    return;
                }
            }
        });
        Watch { stop, building, built, thread: thread.ok() }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Each diagnostic of a build as a reason, at its place.
pub(crate) fn diagnosed(all: &[Diagnostic]) -> Vec<Invalid> {
    let at = |d: &Diagnostic| d.file.as_ref().map_or("cargo".into(), |f| format!("{}:{}:{}", f.display(), d.line, d.column));
    all.iter().filter(|d| d.error).map(|d| Invalid::new(Why::Build, at(d), &d.message)).collect()
}

/// `g` without what is set as it runs: the knobs of its nodes, its input nodes' fields, and which
/// edges are observed.
fn bare(g: &BuiltPipeline) -> BuiltPipeline {
    let mut g = g.clone();
    g.instances.iter_mut().for_each(|n| n.knobs.clear());
    g.inputs.iter_mut().for_each(|i| i.fields.clear());
    g.edges.iter_mut().for_each(|e| e.observe = None);
    g
}

/// Which edges of `g` are observed, each with its name.
fn observed(g: &BuiltPipeline) -> Vec<(EdgeId, Option<String>)> {
    g.edges.iter().map(|e| (EdgeId::of(e), e.observe.clone())).collect()
}

/// The knobs to set to go from `a` to `b` (of nodes, and of input nodes: their fields), when
/// nothing else differs but which edges are observed.
fn knobs_between(a: &BuiltPipeline, b: &BuiltPipeline, lib: &Library) -> Option<Vec<Knob>> {
    if bare(a) == bare(b) { knobs_of_both(a, b, lib) } else { None }
}

/// The input nodes `a` and `b` both have, each of both.
fn both_inputs<'a>(a: &'a BuiltPipeline, b: &'a BuiltPipeline) -> impl Iterator<Item = (&'a InputSpec, &'a InputSpec)> {
    b.inputs.iter().filter_map(|j| Some((a.inputs.iter().find(|i| i.name == j.name && i.ty == j.ty)?, j)))
}

/// The node instances `a` and `b` both have, of one node, each of both.
fn both_instances<'a>(a: &'a BuiltPipeline, b: &'a BuiltPipeline) -> impl Iterator<Item = (&'a InstanceSpec, &'a InstanceSpec)> {
    b.instances.iter().filter_map(|n| Some((a.instances.iter().find(|m| m.id == n.id && m.node == n.node)?, n)))
}

/// The knobs to set for the nodes and input nodes `a` and `b` both have to be as in `b`; none where
/// a knob set in `a` alone has no default known.
fn knobs_of_both(a: &BuiltPipeline, b: &BuiltPipeline, lib: &Library) -> Option<Vec<Knob>> {
    let mut out = vec![];
    for (i, j) in both_inputs(a, b) {
        for (field, v) in j.fields.iter().filter(|f| !i.fields.contains(f)) {
            out.push((j.name.clone(), field.clone(), *v));
        }
        // A knob of the system said no longer is as where unsaid.
        for f in OF_SYSTEM {
            let said = |i: &InputSpec| i.fields.iter().any(|(n, _)| n == f.name);
            if said(i) && !said(j) {
                out.push((j.name.clone(), f.name.into(), f64::from(u8::from(f.default))));
            }
        }
        // So is a field of its value, and a knob of the input node.
        for (field, _) in i.fields.iter().filter(|(f, _)| !j.fields.iter().any(|(g, _)| g == f)) {
            out.extend(describe::field_default(lib, &j.ty, field).map(|v| (j.name.clone(), field.clone(), v)));
        }
    }
    for (m, n) in both_instances(a, b) {
        for (knob, v) in n.knobs.iter().filter(|k| !m.knobs.contains(k)) {
            out.push((n.id.clone(), knob.clone(), *v));
        }
        for (knob, _) in m.knobs.iter().filter(|(k, _)| !n.knobs.iter().any(|(l, _)| l == k)) {
            out.push((n.id.clone(), knob.clone(), describe::knob_default(lib, b, &n.id, knob)?));
        }
    }
    Some(out)
}

/// What the views of `g`, of `lib`, say of features: input node, feature, value.
fn features_of(g: &BuiltPipeline, lib: &Library) -> Vec<(String, &'static str, f64)> {
    let of = |i: &mr_core::pipeline::InputSpec| {
        let parts = mr_core::input::stored_type(lib, &i.ty).ok().and_then(|p| p.parts);
        let said = |f: &str| i.fields.iter().rev().find(|g| g.0 == f).map_or(0.0, |g| g.1);
        parts.map_or(&[][..], |p| p.stated).iter().map(|f| (i.name.clone(), *f, said(f))).collect::<Vec<_>>()
    };
    g.inputs.iter().flat_map(of).collect()
}

/// `more` to be set after `waiting`, before the next frame: a knob set again takes the place of its
/// value not set yet, which no frame would show. Kept, those of a knob changed faster than they are
/// set would be ever more, and the next frame never come.
fn set_later(waiting: &mut Vec<Knob>, more: Vec<Knob>) {
    for knob in more {
        waiting.retain(|w| (&w.0, &w.1) != (&knob.0, &knob.1));
        waiting.push(knob);
    }
}

/// The nodes and input nodes `g` and `as_in` both have are set in `g` as in `as_in`.
fn set_as(g: &mut BuiltPipeline, as_in: &BuiltPipeline) {
    let fields: Vec<_> = both_inputs(g, as_in).map(|(_, j)| (j.name.clone(), j.fields.clone())).collect();
    let knobs: Vec<_> = both_instances(g, as_in).map(|(_, n)| (n.id.clone(), n.knobs.clone())).collect();
    for (name, fields) in fields {
        g.inputs.iter_mut().filter(|i| i.name == name).for_each(|i| i.fields.clone_from(&fields));
    }
    for (id, knobs) in knobs {
        g.instances.iter_mut().filter(|n| n.id == id).for_each(|n| n.knobs.clone_from(&knobs));
    }
}

/// `built`, a pipeline of `lib` a pipeline's code built, with the knobs `live`, set live on what it
/// built before, set on it again where its nodes take them, and said where they do not; the same
/// with the fields of its input nodes among them, which are the editor's: shown over the pipeline;
/// and those that are set.
fn set_again(built: &BuiltPipeline, lib: &Library, live: Vec<Knob>, say: &mut Vec<Said>) -> (BuiltPipeline, BuiltPipeline, Vec<Knob>) {
    let (mut graph, mut set, mut knobs) = (built.clone(), built.clone(), vec![]);
    for (instance, knob, value) in live {
        if let Some(i) = set.inputs.iter_mut().find(|i| i.name == instance) {
            i.fields.retain(|f| f.0 != knob);
            i.fields.push((knob.clone(), value));
            knobs.push((instance, knob, value));
            continue;
        }
        let takes = describe::knob_default(lib, &graph, &instance, &knob).is_some();
        let took = graph.instances.iter_mut().find(|n| n.id == instance).filter(|_| takes);
        match took {
            Some(n) => {
                n.knobs.retain(|k| k.0 != knob);
                n.knobs.push((knob.clone(), value));
                knobs.push((instance, knob, value));
            }
            None => say.push(Said::new(Kind::Refused, instance.clone(), format!("knob {knob} of node instance {instance}, set live, not set again: the source builds no node instance {instance} taking it"))),
        }
    }
    set.instances.clone_from(&graph.instances);
    (graph, set, knobs)
}

impl Session {
    /// Starts `graph` running.
    pub fn start(name: &str, graph: &BuiltPipeline, around: &Around, drive: &Drive, leaving: Leaving) -> Session {
        Session::with_library(name, graph, mr_parts::library(), around, drive, leaving)
    }

    /// Starts `graph` of `lib` running (compiled with it where it runs on a thread).
    pub fn with_library(name: &str, graph: &BuiltPipeline, lib: Library, around: &Around, drive: &Drive, leaving: Leaving) -> Session {
        let mut s = Session::new(name, graph, lib, around, drive, leaving);
        s.compile(drive);
        s
    }

    /// Starts `graph` running, `laid` over it; the pipeline of the shipped pipeline's code
    /// `pipeline_code`, where it is one's, in a worker process ([`Launch::Process`]) handed its
    /// name and that pipeline.
    pub(crate) fn laid_over(name: &str, (pipeline_code, settings): (Option<&str>, &Settings), graph: &BuiltPipeline, laid: &Laid, around: &Around, drive: &Drive, leaving: Leaving) -> Session {
        let mut s = Session::new(name, graph, mr_parts::library(), around, drive, leaving);
        s.lay(laid);
        s.runs = s.run_as(graph);
        s.shipped = pipeline_code.map(str::to_string);
        (s.settings, s.built) = (settings.clone(), settings.clone());
        s.compile(drive);
        s
    }

    /// `graph` as it is run: its views asking for what its worlds use where they say nothing,
    /// what is laid over it over that.
    fn run_as(&self, graph: &BuiltPipeline) -> BuiltPipeline {
        self.laid.over(&mr_parts::asked::asked(graph, &self.lib).pipeline)
    }

    /// Starts the pipeline `source` builds, what `around` sets over it, running in its host's
    /// worker (the one it was opened with, where it compiles with the options `around` gives, its
    /// views ask for nothing more than the source says and no other edge is observed), its files
    /// watched. Of a source that did not build nothing runs, its reasons are the session's, as
    /// after a build that failed: its pipeline runs once its files changed and it built.
    pub fn hosted(name: &str, mut source: Source, around: &Around, drive: &Drive, leaving: Leaving) -> Session {
        let (base, lib) = (source.reported.pipeline.clone(), host::library(&source.reported));
        let mut graph = base.clone();
        around.over(&mut graph);
        let mut s = Session::new(name, &graph, lib, around, drive, leaving);
        let files = source.host.as_ref().map_or(vec![], |h| h.sources.clone());
        let watch = Watch::of(&source.file, &files, &source.text);
        let runs = source.host.is_some().then(|| source.text.clone());
        s.reasons = std::mem::take(&mut source.reasons);
        (s.settings, s.built) = (source.settings.clone(), source.settings.clone());
        s.hosted = Some(Hosted { file: source.file, host: source.host, settings: source.settings, base: base.clone(), watch, pending: None, runs, refused: None });
        let own = !around.anew(&Around::default()) && features_of(&s.runs, &s.lib) == features_of(&base, &s.lib) && observed(&s.runs) == observed(&base);
        // The fields set over it are set on what the worker compiled, but for its features: they are
        // the same, said or not.
        match source.started.take().filter(|_| own).zip(knobs_between(&base, &s.graph, &s.lib)) {
            Some((worker, mut knobs)) => {
                let features = features_of(&base, &s.lib);
                knobs.retain(|k| !features.iter().any(|f| (&f.0, f.1) == (&k.0, k.1.as_str())));
                let begun = s.begun(&s.runs.clone(), false);
                s.run(Box::new(worker), knobs, begun, drive);
            }
            None => s.compile(drive),
        }
        s
    }

    fn new(name: &str, graph: &BuiltPipeline, lib: Library, around: &Around, drive: &Drive, leaving: Leaving) -> Session {
        Session {
            name: name.into(),
            runs: mr_parts::asked::asked(graph, &lib).pipeline,
            lib,
            graph: graph.clone(),
            laid: Laid::default(),
            current: None,
            next: None,
            reasons: vec![],
            size: None,
            resting: None,
            to_restart: false,
            restarting: None,
            started: 0,
            restarted: 0,
            frames: 0,
            rates: (drive.cap, drive.want),
            around: Arc::new(around.clone()),
            shown: None,
            shared: vec![],
            chain: drive.chain.clone(),
            unchained: None,
            looked: vec![],
            unsaid: vec![],
            written: vec![],
            leaving,
            hosted: None,
            unhanded: false,
            settings: Settings::default(),
            built: Settings::default(),
            unbuilt: None,
            shipped: None,
            rebuilt: None,
        }
    }

    /// `graph` with the chain's nodes, as its builder inserts them
    /// ([`mr_core::pipeline::Builder::build`]), and those nodes; where the chain is refused, with
    /// the step closing it alone, the reason said once; `graph` where that is refused too. One whose
    /// pipeline would be refused is refused here, so a chain never keeps a pipeline from running.
    fn chained(&mut self, graph: &BuiltPipeline, lib: &Library) -> (BuiltPipeline, Vec<String>) {
        let alone = Chain { effects: vec![], ..self.chain.clone() };
        let mut why = None;
        for chain in [self.chain.clone(), alone] {
            let made = with_chain(graph, lib, &chain);
            let refused = self.chain_refused(graph, &made.pipeline, lib);
            why = why.or(made.unchained).or(refused.clone());
            if refused.is_none() {
                self.unshown(why);
                return (made.pipeline, made.chained);
            }
        }
        self.unshown(why);
        (graph.clone(), vec![])
    }

    /// Why `g`, which is `graph` with the chain's nodes, would be refused, if it would.
    fn chain_refused(&mut self, graph: &BuiltPipeline, g: &BuiltPipeline, lib: &Library) -> Option<String> {
        if g == graph {
            return None;
        }
        let options = self.around.options;
        let mut form = g.clone();
        form.instances.iter_mut().for_each(|n| n.knobs.clear());
        if !self.looked.iter().any(|l| (&l.0, l.1) == (&form, options)) {
            let mut refused = CompiledPipeline::refused(g, lib, options);
            // Not for the chain: what the pipeline alone is refused for (it is the
            // pipeline's to say), as a source's own nodes, which run in its worker.
            if !refused.is_empty() {
                let own = CompiledPipeline::refused(graph, lib, options);
                refused.retain(|r| !own.contains(r));
            }
            self.looked.truncate(1);
            self.looked.insert(0, (form.clone(), options, (!refused.is_empty()).then(|| said(&refused))));
        }
        self.looked.iter().find(|l| (&l.0, l.1) == (&form, options)).and_then(|l| l.2.clone())
    }

    /// Why a pipeline's code of `of` that can be handed no pipeline is not all the user asked for,
    /// if so: the chain holds effects, or its closing step is needed.
    fn unhanded_chain(&self, of: &BuiltPipeline, lib: &Library) -> Option<String> {
        let closed = || {
            let made = with_chain(of, lib, &self.chain);
            made.unchained.is_some() || !made.chained.is_empty()
        };
        (!self.chain.effects.is_empty() || closed()).then(|| UNHANDED.into())
    }

    /// Why the chain is not shown, said where it was not already.
    fn unshown(&mut self, why: Option<String>) {
        if self.unchained != why {
            self.unsaid.extend(why.iter().map(|w| Said::new(Kind::Refused, "", format!("the chain of post effects is not shown: {w}"))));
            self.unchained = why;
        }
    }

    /// What a pipeline compiled of `of` is started to run, or, where `with_chain`, of it with the
    /// chain's nodes.
    fn begun(&mut self, of: &BuiltPipeline, with_chain: bool) -> Begun {
        let (chained, instances) = self.chained(of, &self.lib.clone());
        Begun { of: of.clone(), chained, instances, with_chain }
    }

    /// Every pipeline runs the chain as it is now.
    fn rechain(&mut self) {
        if self.unhanded {
            let of = self.next.as_ref().or(self.current.as_ref()).map(|r| r.of.clone());
            let why = of.and_then(|of| self.unhanded_chain(&of, &self.lib));
            return self.unshown(why);
        }
        let (mut current, mut next) = (self.current.take(), self.next.take());
        for run in current.iter_mut().chain(&mut next) {
            let lib = run.rebuilt.as_ref().map_or(&self.lib, |r| &r.lib).clone();
            let of = run.of.clone();
            let chained = self.chained(&of, &lib);
            run.become_of(of, chained, &lib);
        }
        (self.current, self.next) = (current, next);
    }

    /// The outputs the chain gives beside its pipeline's: the bare value of the one it refines.
    pub fn beside(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for run in self.current.iter().chain(&self.next) {
            let given = &run.handed.last().map_or(&run.runs, |h| &h.1).outputs;
            let more = given.iter().filter(|o| run.of.outputs.iter().all(|p| p.0 != o.0)).map(|o| o.0.clone());
            for name in more {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    /// Makes a pipeline's code of the pipeline anew, beside the one running: in its host's worker,
    /// the knobs set live set first, or as `drive` launches one; of a source that never built,
    /// none.
    fn compile(&mut self, drive: &Drive) {
        if self.hosted.as_ref().is_some_and(|h| h.host.is_none()) {
            return;
        }
        let mut begun = self.begun(&self.runs.clone(), true);
        let graph = &begun.chained;
        let (name, options) = (&self.name, self.around.options);
        let (renderer, knobs): (Box<dyn Isolated + Send>, _) = match (&self.hosted, drive.launch) {
            (Some(Hosted { host: None, .. }), _) => return,
            (Some(Hosted { host: Some(host), base, settings, .. }), _) => {
                // Its pipeline with what the editor sets over it (the edges observed, the
                // fields of its inputs, the knobs set live) is handed to its worker, compiled in
                // place of the one built: no build. One it cannot be handed (what only the
                // system sets), its own, the knobs of its nodes set on it.
                let command = || {
                    hosting(host, &self.around, settings)
                };
                let handed = Worker::start_built(name, command(), "", graph);
                self.unhanded = handed.is_err();
                match handed {
                    Ok(worker) => (Box::new(worker), vec![]),
                    Err(_) => {
                        let mut knobs = knobs_between(base, &self.graph, &self.lib).unwrap_or_default();
                        knobs.retain(|k| !self.graph.inputs.iter().any(|i| i.name == k.0));
                        (Box::new(Worker::start(name, command(), "")), knobs)
                    }
                }
            }
            (None, Launch::TestThread) => {
                let (graph, mut lib) = (graph.clone(), self.lib.clone());
                let lent = mr_core::Host::of_paths(&self.around.lends()).map(|h| lib.lend(h));
                let lent = lent.map_err(|why| vec![Invalid::new(Why::MissingInput, "", why)]);
                let made = move || lent.clone().and_then(|()| CompiledPipeline::compile_with(&graph, &lib, options));
                (Box::new(RendererThread::start(name, made)), vec![])
            }
            (None, Launch::Process(command)) => match (command(&options).map(|c| lending(c, &self.around)), &self.shipped) {
                // The pipeline shown, as opened with its settings and set live since, compiled
                // with the library the pipeline's code of that name assembles. A shipped pipeline
                // holds nothing only the system sets.
                (Ok(command), Some(pipeline_code)) => match Worker::start_built(name, command, pipeline_code, graph) {
                    Ok(worker) => (Box::new(worker), vec![]),
                    Err(e) => (Box::new(RendererThread::start(name, move || Err(e.clone()))), vec![]),
                },
                // No worker started: the renderer's failure, said as any other is.
                (Err(e), _) => (Box::new(RendererThread::start(name, move || Err(e.clone()))), vec![]),
                (_, None) => {
                    let e = format!("{name}: neither a shipped pipeline nor a source built by its host, so no worker process runs it");
                    (Box::new(RendererThread::start(name, move || Err(e.clone()))), vec![])
                }
            },
        };
        if self.unhanded {
            (begun.chained, begun.instances) = (begun.of.clone(), vec![]);
            let why = self.unhanded_chain(&begun.of, &self.lib);
            self.unshown(why);
        }
        self.run(renderer, knobs, begun, drive);
    }

    /// Runs `begun` in `renderer` (setting `knobs` first) beside the one running.
    fn run(&mut self, renderer: Box<dyn Isolated + Send>, knobs: Vec<Knob>, begun: Begun, drive: &Drive) {
        self.started += 1;
        let run = Run::start(begun, &self.lib, (renderer, knobs), self.around.clone(), (&self.shown, &self.shared), self.size, drive);
        if let Some(old) = self.next.replace(run) {
            self.leaving.leave(old);
        }
    }

    /// Takes what the watch on its source's files built: a host built anew is started; its
    /// worker, once it reported its pipeline, runs that pipeline beside the pipeline's code running
    /// (one started for it, where its views ask for more than the source says), the knobs set live
    /// set on it again where its nodes take them, said where they do not. A
    /// build that fails is said, its diagnostics the reasons, the pipeline running kept.
    fn rebuild(&mut self, drive: &Drive, say: &mut Vec<Said>) {
        let Some(h) = &self.hosted else { return };
        match h.watch.built.try_recv() {
            Ok((Ok(host), text)) => self.start_host(host, text),
            Ok((Err(diagnostics), _)) => {
                self.reasons = diagnosed(&diagnostics);
                if self.reasons.is_empty() {
                    self.reasons = vec![Invalid::new(Why::Build, h.file.display().to_string(), "its build failed")];
                }
                say.extend(self.reasons.iter().map(|r| Said::new(Kind::Reason, r.at.clone(), format!("does not build: {r}"))));
            }
            Err(_) => {}
        }
        let Some(h) = &mut self.hosted else { return };
        let Some(answer) = h.pending.as_ref().and_then(|p| p.0.2.ready()) else { return };
        let ((host, worker, _), text, settings) = h.pending.take().expect("just looked at");
        self.built = settings;
        let reported = match answer {
            Ok(Ok(reported)) => reported,
            Ok(Err(why)) | Err(Failure { reason: why, .. }) => {
                self.reasons = vec![Invalid::new(Why::Build, host.source.display().to_string(), &why)];
                say.push(Said::new(Kind::Reason, "", format!("does not build: {}", self.reasons[0])));
                self.leaving.leave(worker);
                return;
            }
        };
        let lib = host::library(&reported);
        let live = knobs_between(&h.base, &self.graph, &self.lib).unwrap_or_default();
        let (graph, mut set, knobs) = set_again(&reported.pipeline, &lib, live, say);
        self.around.over(&mut set);
        // Its own pipeline is what its worker compiles: asked for other features, or to switch
        // others, or another edge observed, another is handed the whole.
        let asked = self.laid.over(&mr_parts::asked::asked(&set, &lib).pipeline);
        let own = &reported.pipeline;
        let other = features_of(&asked, &lib) != features_of(own, &lib) || switched::stated(&asked) != switched::stated(own) || observed(&asked) != observed(own);
        let handed = other.then(|| {
            Worker::start_built(&self.name, hosting(&host, &self.around, &h.settings), "", &asked)
        });
        let (worker, knobs) = match handed {
            Some(Ok(handed)) => {
                self.leaving.leave(worker);
                (handed, vec![])
            }
            _ => (worker, knobs),
        };
        let rebuilt = Rebuilt { graph, reported, lib: lib.clone(), host: Some(host), text: Some(text), runs: asked.clone() };
        let (old_runs, old_lib) = (std::mem::replace(&mut self.runs, asked), std::mem::replace(&mut self.lib, lib));
        let begun = self.begun(&self.runs.clone(), false);
        self.unhanded = false;
        self.run(Box::new(worker), knobs, begun, drive);
        (self.runs, self.lib) = (old_runs, old_lib);
        if let Some(run) = &mut self.next {
            run.rebuilt = Some(Box::new(rebuilt));
        }
    }

    /// The host `host` of its source, built from `text`, started; its worker is to report its
    /// pipeline.
    fn start_host(&mut self, host: Host, text: String) {
        let Some(h) = &mut self.hosted else { return };
        let worker = Worker::start(&host.renderer(), hosting(&host, &self.around, &h.settings), "");
        let reply = worker.pipeline();
        if let Some(((_, old, _), ..)) = h.pending.replace(((host, worker, reply), text, h.settings.clone())) {
            self.leaving.leave(old);
        }
    }

    /// Its pipeline is given `settings` from now on: where the knobs of its own say otherwise than
    /// before, it is run again and what it builds is followed ([`Session::restate`]).
    pub fn give(&mut self, settings: &Settings) {
        self.settings.clone_from(settings);
        if let Some(h) = &mut self.hosted {
            h.settings.clone_from(settings);
        }
    }

    /// Has its pipeline's code run again, given the settings it was last given ([`Session::give`]),
    /// where the pipeline followed was built by others: by the process running it, which then takes
    /// the pipeline over; where that failed or can be handed none, by another process of its host.
    fn restate(&mut self, drive: &Drive, say: &mut Vec<Said>) {
        let mut answer = None;
        if let Some(run) = self.next.as_mut().or(self.current.as_mut())
            && let Some(built) = run.shared.lock().got.built.take()
        {
            answer = run.given.take().filter(|s| *s == self.settings).map(|_| built);
        }
        if answer.is_none() {
            if self.settings == self.built {
                return;
            }
            let run = self.next.as_mut().or(self.current.as_mut());
            if let Some(h) = &self.hosted {
                if h.pending.is_some() {
                    return;
                }
                match (run, &h.host) {
                    (Some(run), _) if run.given.is_some() && run.failure.is_none() => {}
                    (Some(run), _) if run.failure.is_none() && !self.unhanded => {
                        run.given = Some(self.settings.clone());
                        run.tell(|s| s.build = Some(self.settings.clone()));
                    }
                    (_, Some(host)) => {
                        let (host, text) = (host.clone(), h.runs.clone().unwrap_or_default());
                        self.start_host(host, text);
                    }
                    // It builds once its source does.
                    (_, None) => {}
                }
                return;
            }
            let pipeline_code = self.shipped.as_deref().and_then(mr_parts::pipeline);
            answer = pipeline_code.map(|p| p.assembled_with(&self.settings).map(|a| Reported::of(&a)));
        }
        let before = std::mem::replace(&mut self.built, self.settings.clone());
        if let Some(why) = self.unbuilt.take() {
            self.reasons.retain(|r| *r != why);
        }
        match answer {
            Some(Ok(reported)) => self.restated(reported, drive, say),
            Some(Err(why)) => {
                let own = |s: &&Setting| s.key.is_none() && !before.0.contains(s);
                let at: Vec<&str> = self.built.0.iter().filter(|s| own(s)).map(|s| s.name.as_str()).collect();
                let why = Invalid::new(Why::Build, at.join(", "), why);
                say.push(Said::new(Kind::Reason, why.at.clone(), format!("does not build: {why}")));
                self.reasons.push(why.clone());
                self.unbuilt = Some(why);
            }
            None => {}
        }
    }

    /// Follows the pipeline `reported` that its pipeline's code built, run again: the newest
    /// pipeline takes it over, the knobs set live set on it again; it is the document's from now
    /// on, or once the source built anew that it is of is shown.
    fn restated(&mut self, reported: Reported, drive: &Drive, say: &mut Vec<Said>) {
        let run = self.next.as_ref().or(self.current.as_ref());
        let anew = run.and_then(|r| r.rebuilt.clone());
        let live = match (&anew, &self.hosted) {
            (Some(r), _) => knobs_between(&r.reported.pipeline, &r.graph, &r.lib),
            (None, Some(h)) => knobs_between(&h.base, &self.graph, &self.lib),
            (None, None) => None,
        };
        let lib = host::library(&reported);
        let (graph, mut set, _) = set_again(&reported.pipeline, &lib, live.unwrap_or_default(), say);
        self.around.over(&mut set);
        let runs = self.laid.over(&mr_parts::asked::asked(&set, &lib).pipeline);
        let chained = self.chained(&runs, &lib);
        let taken = match self.next.as_mut().or(self.current.as_mut()) {
            Some(run) if run.failure.is_none() => {
                run.restated = true;
                run.become_of(runs.clone(), chained, &lib);
                true
            }
            _ => false,
        };
        let (host, text) = match (&anew, &self.hosted) {
            (Some(r), _) => (r.host.clone(), r.text.clone()),
            (None, Some(h)) => (h.host.clone(), h.runs.clone()),
            (None, None) => (None, None),
        };
        let rebuilt = Rebuilt { graph, reported, lib, host, text, runs };
        match (anew, &mut self.next) {
            (Some(_), Some(next)) => next.rebuilt = Some(Box::new(rebuilt)),
            _ => self.become_rebuilt(rebuilt),
        }
        if !taken {
            self.compile(drive);
        }
    }

    /// Follows `r`, which its pipeline built: the document's from now on ([`Session::rebuilt`]).
    fn become_rebuilt(&mut self, r: Rebuilt) {
        if let Some(h) = &mut self.hosted {
            (h.host, h.base, h.runs, h.refused) = (r.host.clone(), r.reported.pipeline.clone(), r.text.clone(), None);
        }
        (self.graph, self.runs, self.lib) = (r.graph.clone(), r.runs.clone(), r.lib.clone());
        self.around.over(&mut self.graph);
        self.rebuilt = Some(r);
    }

    /// Whether `graph` is what it follows ([`Session::follow`]).
    pub(crate) fn follows(&self, graph: &BuiltPipeline) -> bool {
        self.graph == *graph
    }

    /// The pipeline of a source built anew whose pipeline's code is shown now, once: the document's
    /// from now on.
    pub fn rebuilt(&mut self) -> Option<Rebuilt> {
        self.rebuilt.take()
    }

    /// Of a pipeline built from its source, the source's text the pipeline shown was built from.
    pub fn runs(&self) -> Option<&str> {
        self.hosted.as_ref().and_then(|h| h.runs.as_deref())
    }

    /// The library its pipeline is shown and fed by.
    pub fn library(&self) -> &Library {
        &self.lib
    }

    /// Runs `graph` from now on: what changed goes to the running pipeline (node knobs) or is
    /// compiled. Of a source, its pipeline is what it builds: a pipeline shown that differs
    /// waits for the build of the text, the knobs of nodes that run set live.
    pub fn follow(&mut self, graph: &BuiltPipeline, drive: &Drive) {
        let runs = self.run_as(graph);
        self.graph = graph.clone();
        if runs == self.runs {
            return;
        }
        let mut knobs = knobs_between(&self.runs, &runs, &self.lib);
        // Observing another edge takes a pipeline's code compiled anew (by its worker, of its own
        // pipeline: no build), as another feature stated switchable does.
        let more = |now: &[(&str, &str)]| switched::stated(&runs).iter().any(|f| !now.contains(f));
        // So does a feature asked for, or no longer, that is not stated switchable: a pipeline may
        // be being refused for the one there is, and would never be told.
        let kept = |g: &BuiltPipeline| features_of(g, &self.lib).into_iter().filter(|(i, f, _)| !switched::states(&runs, i, f)).collect::<Vec<_>>();
        if observed(&self.runs) != observed(&runs) || more(&switched::stated(&self.runs)) || kept(&self.runs) != kept(&runs) {
            knobs = None;
        }
        self.runs = runs;
        if let Some(h) = &self.hosted {
            // Another pipeline than the one built waits for its build.
            if knobs_between(&h.base, graph, &self.lib).is_none() {
                return;
            }
            if let Some(knobs) = knobs.as_mut() {
                knobs.retain(|k| h.base.instances.iter().any(|n| n.id == k.0) || h.base.inputs.iter().any(|i| i.name == k.0));
            }
        }
        match (knobs, self.next.as_mut().or(self.current.as_mut())) {
            // Set on a failed pipeline, a knob would be refused: it is in the pipeline, for the
            // restart.
            // A source's reasons are its build's: its pipeline runs, but where that was refused.
            (Some(knobs), Some(run)) if self.reasons.is_empty() || self.hosted.as_ref().is_some_and(|h| h.refused.is_none()) => match self.unhanded {
                true => {
                    run.of = self.runs.clone();
                    run.tell(|s| set_later(&mut s.knobs, knobs));
                }
                false => {
                    let lib = run.rebuilt.as_ref().map_or(&self.lib, |r| &r.lib).clone();
                    let chained = self.chained(&self.runs.clone(), &lib);
                    let run = self.next.as_mut().or(self.current.as_mut()).expect("just looked at");
                    run.become_of(self.runs.clone(), chained, &lib);
                }
            },
            _ => self.compile(drive),
        }
    }

    /// Says what is laid over the document's pipeline in the one run ([`Session::follow`]).
    pub(crate) fn lay(&mut self, laid: &Laid) {
        self.laid.clone_from(laid);
    }

    /// What is laid over the document's pipeline in the one run.
    pub fn laid(&self) -> &Laid {
        &self.laid
    }

    /// Feeds and runs its pipeline as `around` says from now on: by the newest pipeline, or by one
    /// made anew where it takes one.
    pub(crate) fn surround(&mut self, around: &Around, drive: &Drive) {
        if *self.around == *around {
            return;
        }
        let anew = self.around.anew(around);
        self.around = Arc::new(around.clone());
        if anew {
            self.runs = self.run_as(&self.graph);
        }
        match self.next.as_mut().or(self.current.as_mut()) {
            Some(run) if !anew => run.tell(|s| {
                s.around = self.around.clone();
                s.otherwise = true;
            }),
            _ => self.compile(drive),
        }
    }

    /// Asks for a frame whose view is set, not moved there: at `to`, or where it is. It is given with
    /// no motion, so that where it is elsewhere every history made of the views before starts over.
    pub fn jump(&mut self, to: Option<&Pose>) {
        for run in self.current.iter_mut().chain(&mut self.next) {
            run.tell(|s| {
                s.pose = to.copied().or(s.pose);
                s.jumped = true;
            });
        }
    }

    /// Writes `output` of the frame shown to the files it goes to; what is said of it.
    pub(crate) fn write_one(&self, around: &Around, output: &str, window: Option<Arc<Window>>) -> Result<WriteOne, String> {
        let to = around.files(output);
        if to.is_empty() {
            return Err(format!("output `{output}` goes to no file"));
        }
        let given = self.given();
        let at = given.iter().position(|o| o.name == output).ok_or(format!("no frame gave output `{output}` yet"))?;
        Ok(WriteOne { given, at, to, size: self.size, window })
    }

    /// Says that `output` was written once ([`WriteOne::write`] said how).
    pub(crate) fn wrote_one(&mut self, output: &str, said: String) -> Said {
        self.written.retain(|w| w.0 != output);
        self.written.push((output.into(), said.clone()));
        Said::new(Kind::File, output, format!("output {output}: {said}"))
    }

    /// Has the renderer of the pipeline running restarted ([`Isolated::restart`]), which goes on in
    /// its place: its state starts over, nothing compiled where that can. The pipeline is compiled
    /// anew where what runs is not of it, was never made, is restarted already or does not answer.
    /// It is made at the next [`Session::tick`], once its driver is told all that is so then (the
    /// pose, the knobs): its first run is of that, not of what the last one failed by.
    pub fn restart(&mut self) {
        self.to_restart = true;
    }

    /// Makes the restart asked for.
    fn restart_now(&mut self, drive: &Drive) {
        let shown = self.next.is_none() && self.reasons.is_empty();
        match self.current.as_mut().is_some_and(|run| shown && run.restart()) {
            true => self.restarting = Some(Instant::now()),
            false => self.compile(drive),
        }
    }

    /// Names the outputs shown or used (`None`: all, as it starts): its frames give those and
    /// the ones written every frame; [`Session::outputs`] keeps the last value of the others.
    pub fn show(&mut self, outputs: Option<Vec<String>>) {
        if self.shown == outputs {
            return;
        }
        self.shown = outputs;
        for run in self.current.iter_mut().chain(&mut self.next) {
            run.tell(|s| s.shown.clone_from(&self.shown));
        }
    }

    /// Names the outputs whose reader takes them in shared memory, without words (none, as it
    /// starts): they come so from the next frame on, but for those written every frame, or as
    /// words with the reason ([`Output::instead`]).
    pub fn share(&mut self, outputs: Vec<String>) {
        if self.shared == outputs {
            return;
        }
        self.shared = outputs;
        for run in self.current.iter_mut().chain(&mut self.next) {
            run.tell(|s| s.shared.clone_from(&self.shared));
        }
    }

    /// Asks for a frame though paused: the last gave something its reader could
    /// not open.
    pub fn again(&mut self) {
        self.current.iter().for_each(|run| run.tell(|s| s.again = true));
    }

    /// The size of the tile its frames are shown in, in pixels.
    pub fn shown_at(&mut self, size: [u32; 2]) {
        if size.contains(&0) || self.size == Some(size) {
            self.resting = None;
        } else if self.size.is_none() {
            self.resize(size);
        } else if self.resting.is_none_or(|(s, _)| s != size) {
            self.resting = Some((size, Instant::now()));
        }
    }

    fn resize(&mut self, size: [u32; 2]) {
        self.size = Some(size);
        self.resting = None;
        for run in self.current.iter_mut().chain(&mut self.next) {
            run.tell(|s| {
                s.size = size.into();
                s.pace.resized(s.size);
            });
        }
    }

    /// Takes what its renderers gave and asks them for more; `say`: what happened.
    pub fn tick(&mut self, drive: &Drive, say: &mut Vec<Said>) {
        if let Some((size, since)) = self.resting
            && since.elapsed() >= REST
        {
            self.resize(size);
        }
        if self.chain != *drive.chain {
            self.chain = drive.chain.clone();
            self.rechain();
        }
        say.append(&mut self.unsaid);
        let rates = (self.rates != (drive.cap, drive.want)).then_some((drive.cap, drive.want));
        self.rates = (drive.cap, drive.want);
        for run in self.current.iter_mut().chain(&mut self.next) {
            run.tell(|s| {
                (s.pose, s.paused) = (drive.pose.copied(), drive.paused);
                if let Some((cap, want)) = rates {
                    s.pace.set(cap, want);
                }
            });
        }
        self.rebuild(drive, say);
        self.restate(drive, say);
        if std::mem::take(&mut self.to_restart) {
            self.restart_now(drive);
        }
        if let Some(since) = self.restarting {
            let held_up = self.current.as_ref().is_some_and(Run::holds_up);
            if !held_up || since.elapsed() >= ANSWERS {
                self.restarting = None;
                if held_up && self.next.is_none() {
                    self.compile(drive);
                }
            }
        }
        if let Some(refused) = self.next.as_mut().and_then(|next| next.take(&mut self.written, say)) {
            let mut run = self.next.take().expect("just taken from");
            match &run.failure {
                // Not compiled (or crashed while compiling): the old pipeline stays.
                Some(f) if run.unmade() => {
                    let invalid = run.status.as_ref().map_or(vec![], |s| s.invalid.clone());
                    self.reasons = if invalid.is_empty() { vec![Invalid::new(Why::Failed, &f.at, &f.reason)] } else { invalid };
                    say.extend(self.reasons.iter().map(|r| Said::new(Kind::Reason, r.at.clone(), format!("does not compile: {r}"))));
                    // It is what the source builds all the same: what is changed next (a feature
                    // it cannot give no longer asked for) is compiled of it.
                    if let Some(rebuilt) = run.rebuilt.take() {
                        let ran = self.hosted.as_mut().and_then(|h| h.runs.take());
                        self.become_rebuilt(*rebuilt);
                        if let Some(h) = &mut self.hosted {
                            h.refused = std::mem::replace(&mut h.runs, ran);
                        }
                    }
                    self.leaving.leave(run);
                    if let Some(run) = &self.current {
                        run.tell(|s| s.around = self.around.clone());
                    }
                }
                failure => {
                    self.reasons.clear();
                    if let Some(rebuilt) = run.rebuilt.clone() {
                        self.become_rebuilt(*rebuilt);
                        run.rebuilt = None;
                    }
                    if let Some(h) = &mut self.hosted
                        && let Some(text) = h.refused.take()
                    {
                        h.runs = Some(text);
                    }
                    match failure {
                        Some(f) => say.push(failed(f)),
                        None => say.push(Said::new(Kind::Compiled, "", "compiled")),
                    }
                    self.frames += run.frames;
                    if let Some(old) = &self.current {
                        run.told = old.told.passed_on();
                    }
                    if let Some(old) = self.current.replace(run) {
                        self.leaving.leave(old);
                    }
                    self.refused(refused, drive, say);
                }
            }
        }
        if let Some(run) = &mut self.current {
            let (frames, restarted) = (run.frames, run.restarted);
            let refused = run.take(&mut self.written, say);
            self.restarted += run.restarted - restarted;
            if let Some(refused) = refused {
                self.frames += run.frames - frames;
                if let Some(f) = &run.failure {
                    say.push(failed(f));
                }
                self.refused(refused, drive, say);
            }
            if let Some(run) = &mut self.current {
                run.news(&self.laid, say);
            }
            if let Some(why) = self.current.as_mut().and_then(|r| r.untaken.take())
                && self.next.is_none()
            {
                let restated = self.current.as_mut().is_some_and(|r| std::mem::take(&mut r.restated));
                let what = if restated { "what the pipeline's own knobs make of it" } else { "the chain of post effects" };
                say.push(Said::new(Kind::Other, "", format!("{what} is compiled into a new pipeline: {why}")));
                self.compile(drive);
            }
        }
    }

    /// Knobs the current pipeline refused: the pipeline is compiled anew with them, unless that is
    /// under way. Of a source whose worker could not be handed the pipeline shown, one compiled
    /// anew would be set them and refuse them again: they are the reasons the pipeline does not
    /// run as shown, on their nodes.
    fn refused(&mut self, refused: Vec<(String, String)>, drive: &Drive, say: &mut Vec<Said>) {
        let again = self.hosted.is_some() && self.unhanded;
        if !refused.is_empty() {
            if again {
                for (instance, why) in &refused {
                    self.reasons.retain(|r| (&r.at, &r.reason) != (instance, why));
                    self.reasons.push(Invalid::new(Why::Value, instance.clone(), why));
                }
            }
            say.extend(refused.into_iter().map(|(instance, why)| Said::new(Kind::Refused, instance, why)));
            if self.next.is_none() && !again {
                self.compile(drive);
            }
        }
    }

    /// The state of its pipeline now.
    pub fn state(&self) -> State {
        let runs = self.current.as_ref().is_some_and(|r| r.failure.is_none());
        match &self.current {
            _ if self.next.is_some() || self.hosted.as_ref().is_some_and(|h| h.pending.is_some() || h.watch.building.load(Ordering::Relaxed)) => State::Compiling { runs },
            _ if !self.reasons.is_empty() && runs => State::NotAsShown(self.reasons.len()),
            _ if !self.reasons.is_empty() => State::NothingRuns(self.reasons.len()),
            Some(Run { failure: Some(f), .. }) => State::Failed(f.clone()),
            Some(r) if r.awaits() => State::Compiling { runs },
            Some(r) if r.building => State::Building,
            Some(r) => {
                let own = |f: &&Supported| r.of.outputs.iter().any(|o| o.0 == f.output) || r.runs.outputs.iter().all(|o| o.0 != f.output);
                let features = r.status.iter().flat_map(|s| &s.features).filter(own);
                let left_out = features.flat_map(|f| self.laid.left_out(f).into_iter().map(|l| format!("{l} ({})", f.output)));
                State::Runs { left_out: left_out.collect() }
            }
            None => State::NothingRuns(0),
        }
    }

    /// Why the pipeline does not compile (empty when it does, or is being compiled for the first
    /// time).
    pub fn reasons(&self) -> &[Invalid] {
        &self.reasons
    }

    /// The last frame's outputs, and the last value of each not asked for since
    /// ([`Session::show`]).
    pub fn outputs(&self) -> &[Output] {
        self.current.as_ref().map_or(&[], |r| &r.outputs)
    }

    /// The same, to be kept.
    pub fn given(&self) -> Arc<Vec<Output>> {
        self.current.as_ref().map_or_else(Arc::default, |r| r.outputs.clone())
    }

    /// Frames per second and the mean frame time (seconds) over the last second.
    pub fn speed(&self) -> Option<(f64, f64)> {
        self.over(STRETCH).map(|s| (s.fps, s.mean))
    }

    /// The speed over the last `stretch` (at most [`SEEN`]); `None`: no frame is given.
    pub fn over(&self, stretch: Duration) -> Option<Speed> {
        let all = &self.current.as_ref()?.times;
        let now = Instant::now();
        let times: Vec<_> = all.iter().filter(|t| now - t.0 <= stretch).collect();
        let (first, last) = (times.first()?.0, times.last()?.0);
        // None given for a while: no rate.
        if times.len() < 2 || now - last > STRETCH {
            return None;
        }
        let n = times.len();
        let mut took: Vec<f64> = times.iter().map(|t| t.1).collect();
        took.sort_by(f64::total_cmp);
        let p99 = took[(0.99 * n as f64).ceil() as usize - 1];
        let fps = (n as f64 - 1.0) / (last - first).as_secs_f64();
        Some(Speed { frames: n, fps, mean: took.iter().sum::<f64>() / n as f64, p99, worst: took[n - 1] })
    }

    /// The last frames: how many seconds ago each was given, and the seconds it took.
    pub fn times(&self) -> Vec<(f64, f64)> {
        let now = Instant::now();
        let times = self.current.iter().flat_map(|r| &r.times);
        times.map(|(t, took)| ((now - *t).as_secs_f64(), *took)).collect()
    }

    /// The rate it is judged against, and the last judgement of each circumstance.
    pub fn judged(&self) -> (Option<f64>, Vec<Judgement>) {
        let judged = self.current.as_ref().map_or(vec![], |r| r.shared.lock().pace.judged().to_vec());
        (self.rates.1.or(self.rates.0), judged)
    }

    /// The cap and how the rate wanted is kept, when either is given.
    pub fn paced(&self) -> Option<String> {
        let said = self.current.as_ref()?.shared.lock().pace.said();
        (self.rates != (None, None)).then(|| said.trim_start_matches([' ', '|']).to_string())
    }

    /// Pipelines started and frames given, all told.
    pub fn counts(&self) -> (u64, u64) {
        (self.started, self.frames)
    }

    /// How often a pipeline began, all told: started, or restarted in its place.
    pub fn beginnings(&self) -> u64 {
        self.started + self.restarted
    }

    /// The frame's size applied (`None`: the pipeline's own).
    pub fn size(&self) -> Option<[u32; 2]> {
        self.size
    }

    /// Whether the tile's size is not applied yet: it is once the tile has rested at it.
    pub fn resizing(&self) -> bool {
        self.resting.is_some()
    }

    /// What the pipeline shown last told of itself.
    pub fn status(&self) -> Option<&Status> {
        self.current.as_ref()?.status.as_deref()
    }

    /// With the times of its frames measured (the option `time_functions`), what the last
    /// frame measured cost; none before one was measured, or off.
    pub fn cost(&self) -> Option<&Cost> {
        self.current.as_ref()?.cost.as_deref()
    }

    /// The times of the last frames its pipeline measured (none where it measures none).
    pub(crate) fn heat(&self) -> Option<&Heat> {
        self.current.as_ref().map(|r| &r.heat)
    }

    /// The port whose value the pipeline shown gives under `name`: an output's, or that of an edge
    /// observed.
    pub fn port(&self, name: &str) -> Option<&End> {
        let run = self.current.as_ref()?;
        let output = run.runs.outputs.iter().find(|o| o.0 == name).map(|o| &o.1);
        let edge = self.observed().iter().find(|o| o.0 == name).map(|o| o.1.as_str());
        let observed = |e: &&EdgeSpec| e.observe.as_deref() == Some(name) || edge.is_some_and(|id| EdgeId::of(e).to_string() == id);
        output.or_else(|| run.runs.edges.iter().find(observed).map(|e| &e.from))
    }

    /// What it says it observes: the name, and the edge of its pipeline ([`Status::observed`]).
    pub fn observed(&self) -> &[(String, String)] {
        self.status().map_or(&[], |s| &s.observed)
    }

    /// Its failure, if it failed.
    pub(crate) fn failure(&self) -> Option<&Failure> {
        self.current.as_ref()?.failure.as_ref()
    }

    /// What was written last, per output.
    pub fn written(&self) -> &[(String, String)] {
        &self.written
    }

    /// The functions being built for the pipeline shown.
    pub fn building(&self) -> &[String] {
        self.status().map_or(&[], |s| &s.building)
    }

    /// Whether something is being compiled or asked of its pipeline.
    pub fn busy(&self) -> bool {
        self.next.is_some() || self.resting.is_some() || self.current.as_ref().is_some_and(Run::busy)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        for run in self.current.take().into_iter().chain(self.next.take()) {
            self.leaving.leave(run);
        }
        if let Some(h) = self.hosted.take() {
            self.leaving.leave(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However often a knob is changed before a frame, the frame sets it once, to its last value;
    /// each other knob keeps its own.
    #[test]
    fn a_knob_changed_again_before_a_frame_is_set_once() {
        let knob = |instance: &str, name: &str, v: f64| (instance.to_string(), name.to_string(), v);
        let mut waiting = vec![knob("a", "size", 1.0), knob("b", "size", 2.0)];
        for k in 0..1000 {
            set_later(&mut waiting, vec![knob("a", "size", k.into()), knob("a", "reach", 3.0)]);
        }
        assert_eq!(waiting, [knob("b", "size", 2.0), knob("a", "size", 999.0), knob("a", "reach", 3.0)]);
    }
}
