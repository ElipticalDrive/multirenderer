//! A renderer isolated by a thread: a pipeline made and run on a thread of its own, so several
//! run side by side and one failing leaves the others (and the caller) going on.
//!
//! The caller hands the renderer work as closures over its [`CompiledPipeline`]; each runs on the
//! renderer's thread in the order given, and its answer comes back as a [`Reply`] the caller
//! waits for or polls. A crash the pipeline contains (a run, a knob change, the compiler) is
//! the pipeline's own failure, as everywhere; a crash anywhere else on the thread (in the work
//! handed over, or while making the pipeline) fails the renderer: every later piece of work
//! gives that failure. A thread shares memory with the rest of the process, so a hard crash
//! (an abort) still takes everything; a [`Worker`](crate::Worker) survives that, at the cost of
//! a process. Both are [`Isolated`]: asked the same way.
//!
//! A failed renderer stays failed until it is restarted ([`Isolated::restart`], never by
//! itself): its pipeline's state starts over as at the first run, nothing compiled, the knobs and
//! inputs set staying ([`CompiledPipeline::restart`]). Where the pipeline is gone, or what it stood
//! on is, it is compiled anew by what first made it, and the knobs and inputs set since are set
//! again: the renderer keeps those apart from the pipeline, so they outlive it.
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, Sender, TryRecvError, channel},
    },
    thread::JoinHandle,
    time::Duration,
};

use crate::{
    asking::{Answer, Request},
    compile::{
        BuildCost, EdgeShown, Failure, Format, Invalid, Keeps, Output, CompiledPipeline, panic_text,
    },
    features::Supported,
    input::{InputElement, InputSet},
    pipeline::{BuiltPipeline, Builder, Settings},
    worker::Reported,
    wire::{In, Out, Wire},
};

/// A knob to set: node instance, knob, value.
pub type Knob = (String, String, f64);

/// An input node's value to set: its name, what the value is made of and the value in its
/// type's stored form.
pub type InputValue = (String, InputElement, Vec<u32>);

/// What one shot gives: its outputs' next values or why the run failed (none when none were
/// asked for), the knobs refused and why, the device waits the run took.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    /// The outputs' next values, or why the run failed; `Ok` with none when none were asked for.
    pub outputs: Result<Vec<Output>, Failure>,
    /// The knobs refused, each with the reason.
    pub refused: Vec<String>,
    /// Per knob set before that waited for its code and was refused since, its node instance and
    /// why ([`CompiledPipeline::unbuilt`]).
    pub unbuilt: Vec<(String, String)>,
    /// The times the run waited for a device.
    pub waits: usize,
    /// The input nodes the next shot gives what is held now of ([`CompiledPipeline::restarted`]):
    /// those whose readers a knob set here remade, or whose state started over in this shot or by a
    /// compiled pipeline taking over after it (a switch that waited, a pipeline handed). None takes
    /// over from here until the next run is made: values made knowing these are run by the pipeline
    /// they are made for.
    pub restarted: Vec<String>,
    /// A feature was switched, by a knob set here or since the run before
    /// ([`CompiledPipeline::switched`]): what keeps histories of the outputs starts them over with
    /// these.
    pub switched: bool,
    /// Whether the pipeline last handed ([`Isolated::take_pipeline`]) took over before this
    /// shot, or why it did not, told once; none while it is compiled, or none was handed.
    pub took: Option<Result<(), String>>,
    /// What stands wrong in the values given and their readers go on without
    /// ([`CompiledPipeline::warned`]).
    pub warned: Vec<(String, String)>,
    /// How long from now a node instance the caller runs asked to be called
    /// ([`CompiledPipeline::next_due`]).
    pub due: Option<std::time::Duration>,
}

/// What a restart gives ([`Isolated::restart`]): the knobs and inputs set again but refused,
/// the input nodes whose readers' state started over, as [`Shot::restarted`] names them, and
/// whether anything was compiled for it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Restarted {
    /// The knobs and inputs refused this time, each with the reason.
    pub refused: Vec<String>,
    /// The input nodes filling the state of the pipeline started over
    /// ([`CompiledPipeline::state_inputs`]): the caller gives each what is held now (of a world's
    /// changes: the whole world with every change since joined into it).
    pub restarted: Vec<String>,
    /// Why its pipeline was compiled anew, where it could not start over as it stood
    /// ([`CompiledPipeline::restart`]); none: nothing was compiled.
    pub compiled: Option<String>,
}

/// Why a renderer's pipeline was not made: the text its failure carries, and, where the
/// compiler gave them, the reasons with their places.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Unmade {
    /// The failure's text.
    pub text: String,
    /// The reasons with their places, where the compiler gave them; empty otherwise.
    pub invalid: Vec<Invalid>,
}

impl Unmade {
    /// A failure with text `text` and reasons `invalid`.
    pub fn new(text: impl ToString, invalid: Vec<Invalid>) -> Unmade {
        Unmade {
            text: text.to_string(),
            invalid,
        }
    }
}

impl From<String> for Unmade {
    fn from(text: String) -> Unmade {
        Unmade::new(text, vec![])
    }
}

impl From<&str> for Unmade {
    fn from(text: &str) -> Unmade {
        Unmade::new(text, vec![])
    }
}

/// The reasons of the compiler as one text (each as `place: reason`, joined by "; ") and as
/// themselves.
impl From<Vec<Invalid>> for Unmade {
    fn from(invalid: Vec<Invalid>) -> Unmade {
        Unmade { text: crate::compile::said(&invalid), invalid }
    }
}

/// What the last run cost of one node instance ([`Status::instance_times`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InstanceTime {
    /// The wall time of its functions that were measured.
    pub took: Duration,
    /// How many of its functions ran where their time is not measured (on a device).
    pub unmeasured: usize,
}

crate::wire::wired! {
    /// Everything a running renderer reports, as [`Isolated::status`] gives it: what the pipeline
    /// shows ([`CompiledPipeline`]'s accessors, by the same names), or, of a renderer with no
    /// pipeline, why there is none.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Status {
        /// Whether the renderer has a pipeline (it may have failed: see `failure`).
        pub made: bool,
        /// Why there is none, where the compiler gave its reasons, each with its place.
        pub invalid: Vec<Invalid>,
        /// The failure of the pipeline or, with none made, of the renderer.
        pub failure: Option<Failure>,
        /// Every edge of the pipeline and how it came out ([`CompiledPipeline::edges`]).
        pub edges: Vec<EdgeShown>,
        /// Per edge of `edges`, the edge of the pipeline it is made from
        /// ([`CompiledPipeline::made_from`]).
        pub made_from: Vec<String>,
        /// Every build made so far and what it cost ([`CompiledPipeline::builds`]).
        pub builds: Vec<BuildCost>,
        /// The functions being built for a knob that waits for them
        /// ([`CompiledPipeline::building`]).
        pub building: Vec<String>,
        /// Per output node, the features it supports.
        pub features: Vec<Supported>,
        /// Per node instance, where it runs (`API on DEVICE`, several when split).
        pub placement: Vec<(String, Vec<String>)>,
        /// The names of the devices the pipeline opened back ends on.
        pub device_names: Vec<String>,
        /// Per source node instance, the values a newer one replaced before a reader took them.
        pub replaced: Vec<(String, u64)>,
        /// Per source node instance of an asynchronous edge, how many values have arrived.
        pub arrived: Vec<(String, u64)>,
        /// Whether, its inputs left as they are, no section has anything to run and no source
        /// anything to answer ([`CompiledPipeline::settled`]).
        pub settled: bool,
        /// Whether its last run was made of everything given it so far
        /// ([`CompiledPipeline::holds_all`]).
        pub holds_all: bool,
        /// The input nodes filling its node instances' state ([`CompiledPipeline::state_inputs`]).
        pub state_inputs: Vec<String>,
        /// The switchable set and what is compiled for it ([`CompiledPipeline::switching`]).
        pub switching: Option<crate::compile::Switching>,
        /// The outputs computed and asked for, and what was compiled for them
        /// ([`CompiledPipeline::asking`]).
        pub asking: crate::compile::Asking,
        /// The times the last run waited for a device.
        pub waits: usize,
        /// The functions the last run called, in order, as `instance.function`, each as often as it
        /// ran ([`CompiledPipeline::ran`]).
        pub ran: Vec<String>,
        /// The runs of calls the last run made ([`CompiledPipeline::runs_of_calls`]).
        pub runs_of_calls: usize,
        /// With the option `time_functions`, the wall time of each function the last run called,
        /// as `instance.function`; none: run on a device, not measured
        /// ([`CompiledPipeline::times`]).
        pub times: Vec<(String, Option<Duration>)>,
        /// With the option `time_functions`, the parts of the last shot outside its functions and
        /// their wall times ([`CompiledPipeline::parts`]).
        pub parts: Vec<(String, Duration)>,
        /// With the option `time_functions`, the wall time of the last shot
        /// ([`CompiledPipeline::shot_time`]).
        pub shot: Option<Duration>,
        /// The knobs set since compilation, each once with its latest value.
        pub knobs_set: Vec<Knob>,
        /// The input nodes: name and type.
        pub inputs: Vec<(String, String)>,
        /// The output nodes: name and type.
        pub outputs: Vec<(String, String)>,
        /// The observed open functions: name, and whether a handle is handed out or why not.
        pub handles: Vec<(String, Result<(), String>)>,
        /// Its joining sections ([`CompiledPipeline::joins`]).
        pub joins: Vec<crate::groups::Join>,
        /// What is observed: the name, and the edge of the pipeline it is of
        /// ([`CompiledPipeline::observed`]).
        pub observed: Vec<(String, String)>,
        /// Bytes the relays of the pipeline's gates have passed on
        /// ([`crate::gate::Traffic::relayed`]).
        pub relayed: u64,
        /// Pieces they have dropped ([`crate::gate::Traffic::dropped`]).
        pub dropped: u64,
        /// Where its units together own more cores than the machine has: those they own, and
        /// those it has ([`CompiledPipeline::cores_over`]).
        pub cores_over: Option<(usize, usize)>,
        /// Per far machine lost that it runs without, the warning ([`CompiledPipeline::diverted`]).
        pub diverted: Vec<String>,
        /// The inputs expected to be of the same data that nothing guarantees to be
        /// ([`CompiledPipeline::apart`]).
        pub apart: Vec<crate::identity::Apart>,
        /// The edges standing unread ([`CompiledPipeline::unread`]).
        pub unread: Vec<String>,
        /// Per input node never given a size an output was empty for, its name and the warning
        /// ([`CompiledPipeline::sizeless`]).
        pub sizeless: Vec<(String, String)>,
        /// Per thing wrong in what an input node was given that a node instance reading it goes on
        /// without, that node instance and the warning ([`CompiledPipeline::warned`]).
        pub warned: Vec<(String, String)>,
    }
}

impl Status {
    /// What `compiled` shows.
    pub fn of(compiled: &CompiledPipeline) -> Status {
        Status {
            made: true,
            failure: compiled.failure().cloned(),
            edges: compiled.edges().to_vec(),
            made_from: compiled.made_from(),
            builds: compiled.builds().to_vec(),
            building: compiled.building(),
            features: compiled.features().to_vec(),
            placement: compiled.placement(),
            device_names: compiled.device_names(),
            replaced: compiled.replaced(),
            arrived: compiled.arrived(),
            settled: compiled.settled(),
            holds_all: compiled.holds_all(),
            state_inputs: compiled.state_inputs(),
            switching: compiled.switching(),
            asking: compiled.asking(),
            waits: compiled.waits(),
            ran: compiled.ran(),
            runs_of_calls: compiled.runs_of_calls(),
            times: compiled.times(),
            parts: compiled.parts(),
            shot: compiled.shot_time(),
            knobs_set: compiled.knobs_set().to_vec(),
            inputs: compiled.inputs(),
            outputs: compiled.outputs(),
            handles: compiled.handles(),
            joins: compiled.joins().to_vec(),
            observed: compiled.observed(),
            relayed: compiled.traffic().relayed(),
            dropped: compiled.traffic().dropped(),
            cores_over: compiled.cores_over(),
            diverted: compiled.diverted(),
            apart: compiled.apart().to_vec(),
            unread: compiled.unread().to_vec(),
            sizeless: compiled.sizeless().to_vec(),
            warned: compiled.warned(),
            ..Status::unmade(None, vec![])
        }
    }

    /// How the edge made from `edge` of the pipeline, `A.x -> B.y`, came out; none where a feature
    /// its view does not request left it out (an edge of the pipeline is made at most once).
    pub fn edge_shown(&self, edge: &str) -> Option<&EdgeShown> {
        self.edges.iter().zip(&self.made_from).find(|(_, of)| *of == edge).map(|(e, _)| e)
    }

    /// Per node instance with a function in `times`, in their order, its functions' measured time
    /// and how many of them were not measured: what the last run cost per node instance.
    pub fn instance_times(&self) -> Vec<(String, InstanceTime)> {
        let mut per: Vec<(String, InstanceTime)> = vec![];
        for (name, took) in &self.times {
            let instance = name.rsplit_once('.').map_or(name.as_str(), |(n, _)| n);
            let at = match per.iter().position(|(n, _)| n == instance) {
                Some(at) => at,
                None => {
                    per.push((instance.to_string(), InstanceTime::default()));
                    per.len() - 1
                }
            };
            match took {
                Some(t) => per[at].1.took += *t,
                None => per[at].1.unmeasured += 1,
            }
        }
        per
    }

    /// What a renderer with no pipeline shows: `failure`, and the reasons if the compiler gave
    /// them.
    pub fn unmade(failure: Option<Failure>, invalid: Vec<Invalid>) -> Status {
        Status {
            made: false,
            invalid,
            failure,
            edges: vec![],
            made_from: vec![],
            builds: vec![],
            building: vec![],
            features: vec![],
            placement: vec![],
            device_names: vec![],
            replaced: vec![],
            arrived: vec![],
            settled: true,
            holds_all: true,
            state_inputs: vec![],
            switching: None,
            asking: Default::default(),
            waits: 0,
            ran: vec![],
            runs_of_calls: 0,
            times: vec![],
            parts: vec![],
            shot: None,
            knobs_set: vec![],
            inputs: vec![],
            outputs: vec![],
            handles: vec![],
            joins: vec![],
            observed: vec![],
            relayed: 0,
            dropped: 0,
            cores_over: None,
            diverted: vec![],
            apart: vec![],
            unread: vec![],
            sizeless: vec![],
            warned: vec![],
        }
    }
}

/// A renderer isolated from its caller, by a thread ([`RendererThread`]) or by a process
/// ([`Worker`](crate::Worker)): what is asked of either, the same way.
pub trait Isolated {
    /// The name it was started with.
    fn name(&self) -> &str;

    /// Sets `knobs` in order, then asks for the outputs' next values if `ask`. The reply is the
    /// renderer's own failure if it has failed (or was never made), else the shot. Asking for
    /// no knobs and no values tells whether it was made and, in the shot's outputs, whether its
    /// pipeline has failed.
    fn shoot(&self, knobs: Vec<Knob>, ask: bool) -> Reply<Shot> {
        self.shoot_with(knobs, vec![], ask)
    }

    /// [`Isolated::shoot`], setting `inputs` after the knobs ([`CompiledPipeline::set_input`]); an
    /// input refused is among the shot's refused. To a worker process the values cross in their
    /// stored form.
    fn shoot_with(&self, knobs: Vec<Knob>, inputs: Vec<InputValue>, ask: bool) -> Reply<Shot>;

    /// Starts the renderer over, after the work handed to it before, whether it failed or not: its
    /// pipeline's state is as at the first run, nothing compiled ([`CompiledPipeline::restart`]).
    /// Where there is no pipeline to start over (its thread or process died, or a process has not
    /// answered all handed to it: it is ended at once, that work failing), or it cannot (what it
    /// stood on is gone), the pipeline is made again from the same as at the start, and the knobs
    /// and inputs set since then ([`CompiledPipeline::knobs_set`],
    /// [`CompiledPipeline::inputs_set`]) are set again; the reply says why
    /// ([`Restarted::compiled`]). The reply is also the knobs and inputs refused this time and why
    /// (the pipeline runs without them; they are kept for the next restart) with the input nodes
    /// whose readers' state started over, or why there is no running pipeline: the failure later
    /// answers give too, until a restart succeeds. A failed restart keeps them all, so it may be
    /// tried again. An input's last value is set again as it was: a world's last edits, not the
    /// world; the caller gives the inputs the reply names what is held now with the next run
    /// ([`CompiledPipeline::restarted`]).
    fn restart(&mut self) -> Reply<Restarted>;

    /// Everything the renderer reports ([`Status`]), in one call, as of the work handed to it
    /// before. Answered by a renderer whose pipeline failed (the status of that pipeline, with
    /// its failure) and by one whose pipeline was never made (the failure and the reasons
    /// the compiler gave); the reply is the renderer's own failure only when it cannot answer
    /// (its thread or process is gone).
    fn status(&self) -> Reply<Status>;

    /// Names the outputs it gives from now on ([`CompiledPipeline::want_outputs`]; `None`: all,
    /// as it starts); a name of no output of its pipeline is left out. Kept across a restart.
    fn want_outputs(&self, names: Option<Vec<String>>) -> Reply<()>;

    /// Names the format each output is given in from now on ([`CompiledPipeline::give_as`]; one not
    /// named as its words, as it starts); a name of no output of its pipeline is left out. Kept
    /// across a restart. An output that cannot be given so comes as its words with the reason
    /// ([`Output::instead`]); from a worker process none is given where it lives.
    fn give_as(&self, formats: Vec<(String, Format)>) -> Reply<()>;

    /// Hands it `pipeline`, to take over from the one it runs
    /// ([`CompiledPipeline::take_pipeline`]): a later shot says when it did, or why it did not
    /// ([`Shot::took`]). A restart makes it again of the last one that took over, and hands it the
    /// one still waited for again. The reply is why it cannot be handed at all, naming what of it
    /// would be lost.
    fn take_pipeline(&self, pipeline: &BuiltPipeline) -> Reply<Result<(), String>>;

    /// Runs its pipeline again, given `settings` in place of those it was given: what it builds,
    /// with the values of its own knobs it was built by, or why nothing
    /// ([`crate::pipeline::Builder`]). Nothing is compiled, and what runs goes on: the pipeline, or
    /// a copy the caller changed, is handed to it by [`Isolated::take_pipeline`], which knows the
    /// nodes that run defined.
    fn build(&self, settings: &Settings) -> Reply<Result<Reported, String>>;

    /// Starts each of `instances` over ([`CompiledPipeline::start_over`]), in order; the reply is
    /// why the first refused was, those before it started over. The next shot names the input nodes
    /// filling their state ([`Shot::restarted`]).
    fn start_over(&self, instances: Vec<String>) -> Reply<Result<(), String>>;

    /// What crosses between its pipeline and the sources of its input nodes held by its caller
    /// ([`CompiledPipeline::carry`]): the `answers` those gave arrive, and the reply is each
    /// request the caller's end has not heard yet. After the work handed before it, and asking for
    /// no run: a renderer shown no run is asked and answered all the same.
    fn carry(&self, answers: Vec<(String, Answer)>) -> Reply<Vec<(String, Request)>>;
}

/// What is asked of a renderer's outputs, kept apart from its pipeline.
#[derive(Clone, Default)]
pub(crate) struct Asked {
    /// Those given ([`Isolated::want_outputs`]).
    pub names: Option<Vec<String>>,
    /// The format each is given in ([`Isolated::give_as`]).
    pub formats: Vec<(String, Format)>,
}

impl Wire for Asked {
    fn put(&self, m: Out) -> Out {
        self.formats.put(self.names.put(m))
    }

    fn take(m: &mut In) -> std::io::Result<Asked> {
        Ok(Asked { names: Wire::take(m)?, formats: Wire::take(m)? })
    }
}

/// Asks `asked` of `compiled`'s outputs, what names none of them left out.
pub(crate) fn want(compiled: &mut CompiledPipeline, asked: &Asked) {
    let known = |n: &str| compiled.names_output(n);
    let names: Option<Vec<&str>> = asked.names.as_ref().map(|n| n.iter().map(String::as_str).filter(|n| known(n)).collect());
    let formats: Vec<(&str, Format)> = asked.formats.iter().map(|(n, f)| (n.as_str(), *f)).filter(|f| known(f.0)).collect();
    compiled.want_outputs(names.as_deref()).and_then(|()| compiled.give_as(&formats)).expect("only its outputs are named");
}

/// The shot `shoot` asks for, taken on `compiled` (by work handed to a renderer, as by
/// [`Isolated::shoot_with`]).
pub fn shoot(compiled: &mut CompiledPipeline, knobs: Vec<Knob>, inputs: Vec<InputValue>, ask: bool) -> Shot {
    let start = std::time::Instant::now();
    let (refused, _) = set(compiled, &knobs, inputs);
    let set_took = start.elapsed();
    let outputs = match ask {
        true => compiled.next_values(),
        false => compiled.failure().map_or(Ok(vec![]), |f| Err(f.clone())),
    };
    if ask && compiled.timing() {
        compiled.add_part("set knobs and inputs", set_took);
        compiled.shot_took(start.elapsed());
    }
    let waits = compiled.waits();
    // What takes over once a run was made is of the next, and told with it; of no run, of this.
    let asked = (!ask).then(|| compiled.restarted());
    let (switched, took) = (compiled.switched(), compiled.took_pipeline());
    let restarted = asked.unwrap_or_else(|| compiled.restarted());
    let due = compiled.next_due().map(|at| at.saturating_duration_since(std::time::Instant::now()));
    Shot { outputs, refused, unbuilt: compiled.unbuilt(), waits, restarted, switched, took, warned: compiled.warned(), due }
}

/// Sets `knobs`, then `inputs`: those refused and why, and per input whether it was taken.
pub(crate) fn set(compiled: &mut CompiledPipeline, knobs: &[Knob], inputs: Vec<InputValue>) -> (Vec<String>, Vec<bool>) {
    let mut refused: Vec<String> = knobs.iter().filter_map(|(instance, knob, v)| compiled.set_knob(instance, knob, *v).err()).collect();
    let given: Vec<Result<(), String>> = inputs.into_iter().map(|(name, element, words)| compiled.set_input(&name, &element, words)).collect();
    let taken = given.iter().map(Result::is_ok).collect();
    refused.extend(given.into_iter().filter_map(Result::err));
    (refused, taken)
}

/// Work for the renderer's thread: its pipeline, or why it has none.
type Job = Box<dyn FnOnce(&mut Result<CompiledPipeline, Failure>) + Send>;

/// What makes a renderer's pipeline, at its start and at every restart.
type Make = Box<dyn FnMut() -> Result<CompiledPipeline, Unmade> + Send>;

/// Where a failure of the renderer itself (not of its pipeline) is said to be.
const THREAD: &str = "the renderer's thread";

/// Adds the knobs `set` to those `record` keeps, each once with its latest value, in the order
/// of their latest change. None is forgotten: a pipeline that failed part way through a restart
/// loses nothing.
pub(crate) fn keep(record: &mut Vec<Knob>, set: &[Knob]) {
    for knob in set {
        record.retain(|k| (&k.0, &k.1) != (&knob.0, &knob.1));
        record.push(knob.clone());
    }
}

/// [`keep`], for inputs.
pub(crate) fn keep_inputs(record: &mut Vec<InputSet>, set: &[InputSet]) {
    for input in set {
        record.retain(|i| i.name != input.name);
        record.push(input.clone());
    }
}

/// A pipeline on a thread of its own.
pub struct RendererThread {
    name: String,
    make: Arc<Mutex<Make>>,
    /// The reasons the last making of the pipeline gave, where it was not made.
    reasons: Arc<Mutex<Vec<Invalid>>>,
    /// The knobs set on the pipeline, kept apart from it.
    knobs: Arc<Mutex<Vec<Knob>>>,
    /// The inputs set on the pipeline, kept apart from it.
    inputs: Arc<Mutex<Vec<InputSet>>>,
    /// What is asked of its outputs, kept apart from it.
    wanted: Arc<Mutex<Asked>>,
    /// The pipeline handed and not taken over yet, kept apart from it.
    handed: Arc<Mutex<Option<BuiltPipeline>>>,
    /// Runs its pipeline again; `None`: it was made of a pipeline alone.
    builder: Option<Builder>,
    jobs: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
}

/// A lock no crash poisons: what it holds is replaced whole.
pub(crate) fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The answer to one piece of work handed to a [`RendererThread`].
pub struct Reply<T> {
    pub(crate) answer: Receiver<Result<T, Failure>>,
}

impl<T> Reply<T> {
    /// Waits for the answer.
    pub fn wait(self) -> Result<T, Failure> {
        self.answer.recv().unwrap_or_else(|_| Err(ended()))
    }

    /// The answer if it has come, without waiting.
    pub fn ready(&self) -> Option<Result<T, Failure>> {
        match self.answer.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(ended())),
        }
    }
}

fn ended() -> Failure {
    Failure::new(THREAD, "ended before answering")
}

impl RendererThread {
    /// Starts a thread named `name` and makes its compiled pipeline there with `make` (compiling a
    /// pipeline, say). If `make` gives an error or crashes, every piece of work gives that as the
    /// renderer's failure, at "making the pipeline" (with the reasons as [`Status::invalid`]
    /// where `make`'s error gives them: see [`Unmade`]). `make` is kept: a restart calls it
    /// again.
    pub fn start<E: Into<Unmade>>(
        name: &str,
        mut make: impl FnMut() -> Result<CompiledPipeline, E> + Send + 'static,
    ) -> RendererThread {
        let mut renderer = RendererThread {
            name: name.to_string(),
            make: Arc::new(Mutex::new(Box::new(move || make().map_err(Into::into)))),
            reasons: Arc::default(),
            knobs: Arc::default(),
            inputs: Arc::default(),
            wanted: Arc::default(),
            handed: Arc::default(),
            builder: None,
            jobs: None,
            thread: None,
        };
        renderer.spawn(None);
        renderer
    }

    /// It, its pipeline built by `builder`: it runs the pipeline again ([`Isolated::build`]).
    pub fn built_by(mut self, builder: Builder) -> RendererThread {
        self.builder = Some(builder);
        self
    }

    /// A new thread doing the work handed to it, first making its pipeline, or, for a restart,
    /// doing `restart` (which makes it).
    fn spawn(&mut self, restart: Option<Job>) {
        let (jobs, inbox) = channel::<Job>();
        let (make, reasons) = (self.make.clone(), self.reasons.clone());
        self.thread = std::thread::Builder::new()
            .name(self.name.clone())
            .spawn(Keeps::following(move || {
                let mut compiled = match restart {
                    None => made(&make, &reasons),
                    Some(restart) => {
                        let mut compiled = Err(ended());
                        restart(&mut compiled);
                        compiled
                    }
                };
                for job in inbox {
                    job(&mut compiled);
                }
            }))
            .ok();
        self.jobs = self.thread.is_some().then_some(jobs);
    }

    /// Lets the thread finish the work handed to it, and waits for it.
    fn end(&mut self) {
        self.jobs = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }

    /// The name it was started with.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Changes what is asked of its outputs, and asks it.
    pub(crate) fn asked(&self, change: impl FnOnce(&mut Asked)) -> Reply<()> {
        let asked = {
            let mut wanted = lock(&self.wanted);
            change(&mut wanted);
            wanted.clone()
        };
        self.ask(move |p| want(p, &asked))
    }

    /// The knobs set on its pipeline, as of the last work done: what a restart sets again.
    pub(crate) fn knobs_set(&self) -> Vec<Knob> {
        lock(&self.knobs).clone()
    }

    /// Hands `work` to the renderer's thread, to run after the work handed before it. A crash
    /// in it fails the renderer (its pipeline is dropped): this and every later answer is that
    /// failure, until a restart.
    pub fn ask<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut CompiledPipeline) -> T + Send + 'static,
    ) -> Reply<T> {
        let (tell, answer) = channel();
        let (record, inputs) = (self.knobs.clone(), self.inputs.clone());
        let (make, handed) = (self.make.clone(), self.handed.clone());
        let job: Job = Box::new(move |compiled| {
            let out = match compiled {
                Err(f) => Err(f.clone()),
                Ok(p) => catch_unwind(AssertUnwindSafe(|| work(p)))
                    .map_err(|panic| Failure::new(THREAD, format!("panicked: {}", panic_text(&*panic)))),
            };
            if let Ok(p) = compiled {
                keep(&mut lock(&record), p.knobs_set());
                keep(&mut lock(&record), &p.knobs_waiting().cloned().collect::<Vec<_>>());
                keep_inputs(&mut lock(&inputs), p.inputs_set());
                if let Some((pipeline, lib, options)) = p.makes_again() {
                    lock(&record).retain(|k| crate::compile::handed_has(&pipeline, &k.0));
                    *lock(&make) = Box::new(move || CompiledPipeline::compile_with(&pipeline, &lib, options).map_err(Into::into));
                }
                if !p.awaits_pipeline() {
                    *lock(&handed) = None;
                }
            }
            if let Err(f) = &out
                && compiled.is_ok()
            {
                // Its state may be half-written.
                discard(compiled, f.clone());
            }
            let _ = tell.send(out);
        });
        if let Some(jobs) = &self.jobs {
            // A send fails only when the thread has gone; the reply then says so.
            let _ = jobs.send(job);
        }
        Reply { answer }
    }
}

/// The pipeline `make` gives, or why there is none.
fn made(make: &Mutex<Make>, reasons: &Mutex<Vec<Invalid>>) -> Result<CompiledPipeline, Failure> {
    let mut make = lock(make);
    let made = match catch_unwind(AssertUnwindSafe(&mut *make)) {
        Ok(made) => made,
        Err(panic) => Err(format!("panicked: {}", panic_text(&*panic)).into()),
    };
    *lock(reasons) = made.as_ref().err().map_or(vec![], |u| u.invalid.clone());
    made.map_err(|u| Failure::new("making the pipeline", u.text))
}

/// Drops the pipeline, leaving `why` there is none; a crash while dropping it changes nothing.
fn discard(compiled: &mut Result<CompiledPipeline, Failure>, why: Failure) {
    let dropped = std::mem::replace(compiled, Err(why));
    let _ = catch_unwind(AssertUnwindSafe(move || drop(dropped)));
}

/// What `run` gives, running a pipeline again: a crash in it is why it built nothing.
fn contained<T>(run: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|panic| Err(format!("its building panicked: {}", panic_text(&*panic))))
}

/// Hands `pipeline` to `p`, compiled with the library its pipeline assembles for it, where it is
/// one's.
fn take(p: &mut CompiledPipeline, pipeline: &BuiltPipeline, builder: Option<&Builder>) -> Result<(), String> {
    match builder {
        Some(b) => p.take_pipeline_in(pipeline, &contained(|| b.library(pipeline))?),
        None => p.take_pipeline(pipeline),
    }
    Ok(())
}

/// A restart's work on the renderer's thread: its pipeline started over where that can, else why
/// not.
fn started_over(compiled: &mut Result<CompiledPipeline, Failure>) -> Result<Result<Restarted, Failure>, String> {
    let p = compiled.as_mut().map_err(|f| f.to_string())?;
    let over = catch_unwind(AssertUnwindSafe(|| p.restart().map(|()| p.restarted())));
    let restarted = over.unwrap_or_else(|panic| Err(format!("panicked: {}", panic_text(&*panic))))?;
    Ok(p.failure().map_or(Ok(Restarted { restarted, ..Restarted::default() }), |f| Err(f.clone())))
}

/// A restart's work where its pipeline cannot start over: the old pipeline dropped, a new one made
/// and the recorded knobs, inputs and outputs asked for set on it.
fn remake(
    compiled: &mut Result<CompiledPipeline, Failure>,
    make: &Mutex<Make>,
    reasons: &Mutex<Vec<Invalid>>,
    record: &Mutex<Vec<Knob>>,
    inputs: &Mutex<Vec<InputSet>>,
    (wanted, handed): (&Mutex<Asked>, &Mutex<Option<BuiltPipeline>>),
    builder: Option<&Builder>,
) -> Result<Restarted, Failure> {
    discard(compiled, ended());
    *compiled = made(make, reasons);
    let p = compiled.as_mut().map_err(|f| f.clone())?;
    if let Some(pipeline) = &*lock(handed) {
        // Built before: a pipeline that no longer builds it runs on as made.
        let _ = take(p, pipeline, builder);
    }
    want(p, &lock(wanted));
    let knobs = lock(record).clone();
    let mut refused: Vec<String> = knobs
        .iter()
        .filter_map(|(instance, knob, v)| p.set_knob(instance, knob, *v).err())
        .collect();
    // Nothing ran before that could give the runs meanwhile.
    p.finish_builds();
    refused.extend(p.unbuilt().into_iter().map(|(instance, why)| format!("{instance}: {why}")));
    let inputs = lock(inputs).clone();
    refused.extend(inputs.iter().filter_map(|i| p.set_input_again(i).err()));
    // Those the knobs set again remade are among the pipeline's own.
    p.restarted();
    let restarted = p.begun();
    // A crash while setting them fails the new pipeline.
    p.failure().map_or(Ok(Restarted { refused, restarted, compiled: None }), |f| Err(f.clone()))
}

impl Isolated for RendererThread {
    fn name(&self) -> &str {
        &self.name
    }

    fn shoot_with(&self, knobs: Vec<Knob>, inputs: Vec<InputValue>, ask: bool) -> Reply<Shot> {
        self.ask(move |p| shoot(p, knobs, inputs, ask))
    }

    fn status(&self) -> Reply<Status> {
        let (tell, answer) = channel();
        let reasons = self.reasons.clone();
        let job: Job = Box::new(move |compiled| {
            let status = match compiled {
                Ok(p) => catch_unwind(AssertUnwindSafe(|| Status::of(p)))
                    .map_err(|panic| Failure::new(THREAD, format!("panicked: {}", panic_text(&*panic)))),
                Err(f) => Ok(Status::unmade(Some(f.clone()), lock(&reasons).clone())),
            };
            let _ = tell.send(status);
        });
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(job);
        }
        Reply { answer }
    }

    fn want_outputs(&self, names: Option<Vec<String>>) -> Reply<()> {
        self.asked(|a| a.names = names)
    }

    fn give_as(&self, formats: Vec<(String, Format)>) -> Reply<()> {
        self.asked(|a| a.formats = formats)
    }

    fn take_pipeline(&self, pipeline: &BuiltPipeline) -> Reply<Result<(), String>> {
        let (pipeline, handed, builder) = (pipeline.clone(), self.handed.clone(), self.builder.clone());
        self.ask(move |p| {
            take(p, &pipeline, builder.as_ref())?;
            *lock(&handed) = Some(pipeline);
            Ok(())
        })
    }

    fn build(&self, settings: &Settings) -> Reply<Result<Reported, String>> {
        let (settings, builder) = (settings.clone(), self.builder.clone());
        self.ask(move |_| {
            let b = builder.ok_or("it was built by no pipeline")?;
            contained(|| b.build(&settings, None).map(|a| Reported::of(&a)))
        })
    }

    fn start_over(&self, instances: Vec<String>) -> Reply<Result<(), String>> {
        self.ask(move |p| instances.iter().try_for_each(|n| p.start_over(n)))
    }

    fn carry(&self, answers: Vec<(String, Answer)>) -> Reply<Vec<(String, Request)>> {
        self.ask(move |p| p.carry(answers))
    }

    /// On the renderer's thread, or on a new one if that died.
    fn restart(&mut self) -> Reply<Restarted> {
        let (tell, answer) = channel();
        let (make, record, inputs) = (self.make.clone(), self.knobs.clone(), self.inputs.clone());
        let (reasons, wanted) = (self.reasons.clone(), (self.wanted.clone(), self.handed.clone()));
        let builder = self.builder.clone();
        let job: Job = Box::new(move |compiled| {
            let _ = tell.send(started_over(compiled).unwrap_or_else(|why| {
                let made = remake(compiled, &make, &reasons, &record, &inputs, (&wanted.0, &wanted.1), builder.as_ref());
                made.map(|over| Restarted { compiled: Some(why), ..over })
            }));
        });
        let alive = self.thread.as_ref().is_some_and(|t| !t.is_finished());
        let unsent = match &self.jobs {
            Some(jobs) if alive => jobs.send(job).err().map(|e| e.0),
            _ => Some(job),
        };
        if let Some(job) = unsent {
            self.end();
            self.spawn(Some(job));
        }
        Reply { answer }
    }
}

impl Drop for RendererThread {
    /// Lets the thread finish the work handed to it, and waits for it.
    fn drop(&mut self) {
        self.end();
    }
}
