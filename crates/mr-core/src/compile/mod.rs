//! The compiler: checks a pipeline against what its parts declare, orders every node instance's
//! functions from the facts they state, places them on back ends (an API on one of its unit's
//! devices), fuses what the general rules allow, and runs the rest with every output stored.
//!
//! The order is the general rule: a function runs after the writers of what it reads (the
//! producers of its inputs; within a node instance, the functions writing the state it reads). A
//! cycle of such dependencies that no iterated edge breaks makes the pipeline invalid.
//!
//! Placement: a node instance's functions run on its back end, its device opened once it is known
//! that something reads what runs there (`Demand`). An open function runs where its caller
//! does, compiled into it, so its provider needs code for the caller's API; its state reaches
//! the caller through the node instance's own words ([`crate::DynInstance::words`]) when the
//! caller's API holds words. A stored value read by another back end than wrote it crosses through
//! its type's stored form; Rust values need no crossing between native APIs.
//!
//! Control on the device: consecutive calls on one back end holding words go as one run of calls,
//! driven from its device. A count the device wrote (items emitted) is read there by the next
//! call, with no wait for the host; the checks (did an emission outgrow its room, does a state
//! need to grow) are made once at the run of calls' end, in one wait, and the run of calls is made
//! again from the state it started with when one fails. The host waits only at a run of calls' end
//! and where a value crosses to it.
//!
//! What nothing reads is left out: a pure function writing only values (no state, no open
//! function) of which no function that runs reads one, and none is an output, observed or fed
//! back by rounds, is neither built nor run, in every code and on every back end. Of a function
//! that runs, an output nothing reads is written nowhere ([`Write::Unread`]): built code binds,
//! gathers and joins nothing for it, and a node instance's own code is told
//! ([`crate::Io::wanted`]).
//!
//! Fusion (on unless [`Options::fuse`] is off; every valid pipeline runs either way): a function
//! over a grid reading an input at its own index computes it in place, calling the writer
//! compiled in, when the writer is a pure function over the same grid (its extent stated by the
//! same shape from the same value, or from the knobs of the one node instance both are of) writing
//! that one value and reading nothing but at its own index or by calling, both run on the same one
//! back end and the same unit's cores, and its API states it can (`ApiFacts::fuses`). A fused value
//! is still stored for every other reader and output; a writer whose every read is fused is not
//! run. The pipeline decides per edge (`fuse`, `apart`, or the rule's choice), and
//! [`CompiledPipeline::edges`] shows the outcome.
//!
//! Rounds: an edge marked `iterated` (carrying a set of emitted items) closes a cycle in the
//! run. Its body (the functions on a path from a reader of the input it binds to the writer
//! of its value) runs as one block, repeated: the input takes first the value of the input it
//! starts as ([`crate::Port::starts_as`](fn@crate::Port::starts_as)), then the value the round
//! before wrote, until a round writes no items. Bodies sharing
//! a function are one block, repeated until none of its iterated edges carries items, each fed
//! input taking its own edge's value. An output of the block read after it holds every
//! round's value joined (emitted items one after the other, a unique scatter each index from
//! the round that wrote it, a nearest-wins scatter the nearest over all rounds, by the keys
//! its writer hands when asked, [`Bind::Keys`]); one value at its own index and state are the
//! last round's.
//!
//! Late edges: an edge marked `late` binds its input to a slot of its own, given at the start
//! of each run the value its output (its source) held at the end of the run before; the
//! input's readers do not wait for the source's writer, so a cycle it closes is valid and runs
//! once per run. In the first run the slot holds the empty value of its type (no items), and
//! a grid whose grid changed size since (its writer's extent now) holds a grid of empty
//! elements of the new size where it is read; both made through its stored form. A late edge
//! carrying open functions binds its input to a shadow of its source ([`Plan::shadow`]): the
//! same functions over the source's state as it stood at the end of the run before (and so
//! for every node instance they call), the state given at each run's start, copied only where it is
//! written in place before a caller runs; natively the source's own value of the run before,
//! which holds the state it was made over. In the first run it is the empty value its type
//! states ([`crate::Empty`]). A type with neither an empty value nor a stored form, or open
//! functions whose type states none, is a type mismatch on a late edge.
//!
//! Asynchronous edges: an edge marked `async` hands its input each value its producer (the
//! part of the pipeline joined to its source by other edges, run as a compiled pipeline of its own
//! by the scheduler) finished, in one run each, oldest first, and the empty value of its
//! type in a run in which none arrived; the reader never waits for it. A producer takes
//! asynchronous edges as the caller's section does, one value a run of its pipeline. The input must
//! declare it takes one. Open functions arrive as the state words of the node instances they are
//! made over, which the reading pipeline makes again (`arrived_shadows`). See the `asynchronous`
//! module. Two producers provably in lockstep are one part, the edges between them ordinary ones
//! inside it, which the rules above then fuse or store; [`EdgeShown::lockstep`] shows the outcome,
//! or why the two stay apart (the `lockstep` module).
//!
//! Observed edges (`observe NAME` in the pipeline, or [`CompiledPipeline::observe`] on a running
//! compiled pipeline): the slot an observed edge's input reads (a late edge's own slot, an arriving
//! value, the last gate's; an iterated edge's source, joined after the rounds) is an output of
//! the pipeline like an output node's, so it is stored even where its reader fuses it. An
//! observed open function is called each run on a native engine its node instance runs on and its
//! callable value handed out ([`CompiledPipeline::handle`]); where its node instance runs only in
//! an API holding words, why not is said. An observed value knows the grid its writer wrote it
//! over, past gates, arrivals and late edges too. An edge a producer reads is observed by the
//! producer's pipeline, each value it finished reaching the caller as an asynchronous edge's does
//! (the value arrived this run, else the empty value), never holding the producer.
//!
//! Every rule is stated over the facts of an API (`ApiFacts`); no device kind or API is named
//! here.

mod ahead;
mod arrived;
mod aside;
mod asked;
mod bind;
mod builds;
mod carry;
mod diverted;
mod edges;
mod engines;
mod extents;
mod failure;
mod fuse;
mod gone_on;
mod handed;
mod keep;
mod kept_data;
mod labels;
mod late;
mod native;
mod node_instances;
mod options;
mod order;
mod over_gates;
mod place;
mod compiled;
mod rounds;
mod restart;
mod run;
mod settings;
mod share;
mod shown;
mod siblings;
mod entered;
mod sizeless;
mod switch;
mod system;
mod since;
mod sourced;
mod take_over;
mod timers;
mod told;
mod turns;
mod unchanged;
mod run_of_calls;
mod values;
#[cfg(test)]
mod back_tests;
#[cfg(test)]
mod given_whole_tests;
#[cfg(test)]
mod kept_data_tests;
#[cfg(test)]
mod labels_tests;
#[cfg(test)]
mod news_tests;
#[cfg(test)]
mod pace_tests;
#[cfg(test)]
mod modes_tests;
#[cfg(test)]
mod siblings_tests;
#[cfg(test)]
mod tests;

use std::{collections::{BTreeMap, HashMap, HashSet}, sync::Arc};

use crate::{
    DynInstance, Library, Value,
    asynchronous::{self, Feed, Producer},
    backend::{Bind, Buf, Built, Plan, PlanInstance},
    pipeline::BuiltPipeline,
    input::InputSet,
    renderer::Knob,
    scheduler::{Placed, Scheduler},
};
use self::{
    arrived::Arriving,
    over_gates::OverGate,
    rounds::{Keys, Rounds},
};

pub use asked::Asking;
pub use builds::{BuildCost, BuildWhen};
pub use edges::{EdgeHow, EdgeShown, FnGiven, Given, REPLACES};
pub use failure::{Failure, Invalid, REQUIRE_GPU, Why, not_opened, refuse, said, unfinished, unreachable};
pub use keep::Keep;
pub(crate) use keep::Keeps;
pub use options::{Merge, OptionDecl, Options};
pub use run::{Lives, Output, StoredOutput};
pub use share::{Format, Shared};
pub use switch::{Combination, Member, SWITCHABLE, Switching};
pub use unchanged::SKIP_UNCHANGED;
pub(crate) use ahead::{Ahead, Wanted};
pub(crate) use arrived::arrived_id;
pub(crate) use aside::goes_on;
pub(crate) use entered::Arrivals;
pub(crate) use compiled::{featured, stages};
pub(crate) use engines::Engine;
pub(crate) use node_instances::{check_declaration, held_runs_on, plan_instances};
pub(crate) use settings::holds_no_state;
pub(crate) use compiled::{Checked, Demand, Laid, Needs};
pub(crate) use failure::{panic_text, unrefused};
pub(crate) use late::{carried_late, late_id};
pub(crate) use handed::has as handed_has;
pub use labels::OutputLabel;
pub(crate) use labels::Labels;
pub(crate) use since::{Known, Since, another};
pub(crate) use take_over::{Brought, Mapping};

/// A node instance as the compiler places it.
type NodeInstance = PlanInstance;

/// A function of a node instance: (node instance, function).
type Call = (usize, usize);

/// A slot's stored form on an engine: (engine, buffer, number of elements).
type Held = (usize, Buf, usize);

/// Words the host puts on a device for a slot: its value's stored form, its number of elements,
/// or whether it holds the empty value.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum HostWords {
    Value(usize),
    Length(usize),
    Empty(usize),
}

/// What a slot holds this run: the Rust value, its stored form on back ends holding words
/// (with its number of elements), or both.
#[derive(Default)]
struct Slot {
    native: Option<Value>,
    held: Vec<Held>,
    /// The width and height of the grid its writer wrote it over, if it did.
    extent: Option<[u32; 2]>,
}

/// A node instance's state as words on one back end, and the version of its words they hold.
#[derive(Default)]
struct StateCopy {
    version: Option<u64>,
    /// Each binding's buffer and length in words.
    buffers: Vec<(Buf, usize)>,
    /// Buffers kept for a run of calls' next start copies (see [`CompiledPipeline::run_of_calls`]),
    /// with their length.
    spare: Vec<(Buf, usize)>,
    /// Per binding, the words last sent from the host into its buffer, where they still are
    /// what it holds (a copy following its node instance's words or another back end's copy): only
    /// those differing from them are written when the state changes.
    sent: Vec<Vec<u32>>,
}

/// Where a node instance's state lives. With an owner (a back end holding words where its
/// state-writing functions run), the owner's copy is the state: uploaded once, then replaced
/// only when it grows; a copy on another back end holding words follows it through the host.
/// Without, the node instance itself holds it and copies follow its words.
#[derive(Default)]
struct InstanceState {
    owner: Option<usize>,
    copies: HashMap<usize, StateCopy>,
    /// With an owner: the owner's copy changed since the node instance last took its words back.
    stale: bool,
    /// With an owner: how many times its state-writing functions ran there (the version the
    /// copies on other back ends follow).
    changes: u64,
}

/// What a pipeline's caller set and asked for since compilation: a pipeline taking over from it
/// takes it whole ([`CompiledPipeline::take_over`]).
#[derive(Default)]
struct CallerSet {
    /// The knobs set ([`CompiledPipeline::knobs_set`]).
    knobs: Vec<Knob>,
    /// Those that wait for the code holding their values ([`ahead`]).
    waiting: ahead::Waiting,
    /// The inputs set ([`CompiledPipeline::inputs_set`]).
    inputs: Vec<InputSet>,
    /// What entered at each input node, as labels are made of it ([`crate::label`]).
    entered: HashMap<String, crate::label::Entered>,
    /// The input nodes read by a node instance a knob remade or a switch started over, not yet
    /// asked ([`CompiledPipeline::restarted`]).
    restarted: Vec<String>,
    /// Those named so, not given since: what is set there next is all their readers hold, and what
    /// it is to what waits there.
    whole: BTreeMap<String, crate::input::GivenWhole>,
    /// The next run is being fed: nothing takes over before it ([`CompiledPipeline::before_fed`]).
    fed: bool,
    /// While it is compiled anew as a far machine: the input nodes given values made otherwise
    /// from then on ([`CompiledPipeline::told_anew`]).
    otherwise: Vec<String>,
    /// As a far machine, while its next run goes on with one left: the input nodes whose changes
    /// nothing gives again ([`CompiledPipeline::leave_given`]).
    once: Vec<String>,
    /// The sources giving input nodes their values ([`CompiledPipeline::source`]), each with
    /// whether its input node was held when a run last began.
    sources: Vec<(Arc<crate::asking::Sourced>, bool)>,
    /// What a source gave was set at its input node, and no run took it yet.
    answered: bool,
    /// What is said with the next value of an input node, by that node instance: given with it
    /// ([`CompiledPipeline::set_input`]).
    telling: HashMap<String, (crate::InputElement, Vec<u32>)>,
    /// The input nodes said to have been given no size, each with what was said
    /// ([`CompiledPipeline::sizeless`]).
    sizeless: Vec<(String, String)>,
    /// What is wrong in the values given and their readers go on without
    /// ([`CompiledPipeline::warned`]).
    warned: Vec<entered::Standing>,
    /// The input nodes given a value the next run is to look at ([`entered`]).
    due: BTreeMap<String, entered::Due>,
    /// A feature was switched, not yet asked ([`CompiledPipeline::switched`]).
    switched: bool,
    /// The outputs a run gives, by name: all when none are named
    /// ([`CompiledPipeline::want_outputs`]).
    wanted: Option<HashSet<String>>,
    /// The format each output is given in, by name: any not here as its words
    /// ([`CompiledPipeline::give_as`]).
    formats: HashMap<String, Format>,
    /// The pipeline to take over ([`CompiledPipeline::take_pipeline`]), while it is compiled.
    handed: Option<handed::Handed>,
    /// Whether one took over, or why not, not yet asked ([`CompiledPipeline::took_pipeline`]).
    took: Option<Result<(), String>>,
    /// One that took over, not yet kept by the renderer making it again at a restart
    /// ([`CompiledPipeline::makes_again`]).
    taken: Option<Box<BuiltPipeline>>,
}

/// What a pipeline counted: a pipeline taking over from it goes on counting there
/// ([`CompiledPipeline::take_over`]).
#[derive(Default)]
struct Counted {
    /// What its gates' relays did ([`CompiledPipeline::traffic`]).
    traffic: Arc<crate::gate::Traffic>,
    /// Calls through open values' dynamic code its node instances' values make
    /// ([`CompiledPipeline::open_calls`]).
    open_calls: Arc<crate::OpenCalls>,
    /// Every build made for the pipeline, in order, and what it cost.
    build_costs: Vec<BuildCost>,
    /// How many runs began.
    runs_begun: u64,
}

/// What a pipeline was compiled from.
enum Source {
    /// The pipeline as given: the pipeline holding the run, compiled anew from it
    /// ([`CompiledPipeline::observe`]).
    BuiltPipeline(Box<BuiltPipeline>),
    /// A part of one: a producer's pipeline, compiled anew by the pipeline holding the run.
    Part,
}

impl CompiledPipeline {
    /// The plan its code is built from: its node instances (the checked node instance of a check's
    /// pipeline is
    /// `c`), their functions and the slots between them.
    pub fn plan(&self) -> &Plan {
        &self.plan
    }
}

/// A pipeline ready to run: node instances made, functions ordered and placed, a slot for every
/// output.
pub struct CompiledPipeline {
    plan: Plan,
    dynamic: Vec<Box<dyn DynInstance>>,
    /// Per node instance, the engines its functions run on: one, or several sharing its calls
    /// (split).
    exec: Vec<Vec<usize>>,
    /// Per node instance, where its calls run (none: a node instance of the system's own, where the
    /// part runs).
    places: Vec<Option<Placed>>,
    /// Per node instance on a work group, where each member runs its share, in the order of its
    /// engines; empty for any other.
    members: Vec<Vec<Placed>>,
    /// Per node instance on a work group, an object of it for each member, made when first run: it
    /// holds no state, so its knobs are all they are.
    mates: HashMap<usize, Vec<Box<dyn DynInstance>>>,
    /// Per node instance some functions of which are called on an object of their own
    /// ([`Node::beside`](field@crate::Node::beside)), that object, made when first run.
    beside: HashMap<usize, Box<dyn DynInstance>>,
    /// Per slot written in pieces and read by a joining section alone, the pieces, each with the
    /// cells it holds, until it joins them.
    pieces: HashMap<usize, Vec<(crate::Cells, Value)>>,
    /// By which its node instances ask to be called ([`timers`]).
    timers: timers::Timers,
    /// Those of them told that readers begin over ([`told`]).
    told: told::Told,
    /// What runs its producers, and its node instances' calls on their units' cores.
    scheduler: std::sync::Arc<Scheduler>,
    engines: Vec<Engine>,
    /// (node instance, function) in the order a run calls them.
    schedule: Vec<(usize, usize)>,
    /// The cycles run in rounds; their bodies are blocks of the schedule.
    rounds: Vec<Rounds>,
    /// The keys of the nearest-wins scatters whose grids are joined, by slot, as the last run of
    /// its writer handed them.
    keys: HashMap<usize, Keys>,
    /// Open functions whose callable value a native caller reads, with the caller's engine;
    /// the others are only compiled into callers.
    native_open: HashMap<(usize, usize), usize>,
    /// Per shadow ([`Plan::shadow`]), the engines holding words its open functions are
    /// compiled into callers on: its state is given there at each run's start.
    shadow_engines: HashMap<usize, HashSet<usize>>,
    /// The (shadow, engine) whose state is given as a copy: its original's state lives there
    /// and is written before a caller runs. Elsewhere the original's words of the run's
    /// start are the shadow's.
    shadow_copy: HashSet<(usize, usize)>,
    /// The slots of [`Plan::empty`] holding their type's empty value this run; between two, the open
    /// functions that held it as the last ended.
    empty_now: HashSet<usize>,
    /// Per node instance whose state began again, by id and in whatever part, the slots whose
    /// changes, of the run under way or else the last, are none for it: it is given them again
    /// whole ([`CompiledPipeline::filled_again`], [`CompiledPipeline::leave_out`]).
    left_out: HashMap<String, HashSet<usize>>,
    /// Per node instance whose values enter the part in the run beginning, or else the next, those
    /// whose state began again since they were made: an arriving node instance, or an input node
    /// holding changes set before.
    arrived_but: Vec<(usize, crate::asynchronous::NodeInstances)>,
    /// What is new since its last run began, or in the one under way: what it was given, and what
    /// arrived.
    news: asynchronous::News,
    /// The next run takes nothing that arrived ([`CompiledPipeline::takes_nothing_next`]).
    takes_nothing: bool,
    /// The run under way, or else the last, takes nothing that arrived.
    held_only: bool,
    /// Something its last run made, took or was told waits for a function of the same node instance
    /// ([`CompiledPipeline::own_waits`]).
    own_waits: bool,
    /// What node instances reading changes that are none for some of those beside others are still
    /// to take.
    turns: turns::Turns,
    /// What the run under way began with, where it may be left ([`gone_on`]).
    began: Option<gone_on::Began>,
    /// What stands of a run left.
    stands: gone_on::Stands,
    /// Open functions arriving from another pipeline: where their words arrive, the slot they
    /// are read from and the node instances made again for them (`arrived_shadows`).
    arriving: Vec<Arriving>,
    /// Per node instance made again for arriving open functions, the slot of those functions.
    arrived_root: HashMap<usize, usize>,
    /// Functions of node instances made again with only some of their node's functions, or made
    /// without a feature, each with its index among the node's own (by which the node instance
    /// object is called).
    own_fn: HashMap<Call, usize>,
    /// What each output node supports and leaves out ([`crate::features`]).
    features: Vec<crate::features::Supported>,
    /// The inputs expected to be of the same data that nothing guarantees to be
    /// ([`crate::identity`]).
    apart: Vec<crate::identity::Apart>,
    /// The edges of its pipeline standing unread, as [`CompiledPipeline::unread`] gives them.
    unread: Vec<String>,
    /// The input nodes of its pipeline with who reads them ([`entered`]).
    entering: Vec<entered::Entering>,
    /// Those of them whose values are held against each other.
    meetings: Vec<entered::Meeting>,
    /// Open functions carried across gates (`crossed_shadows`).
    over_gates: Vec<OverGate>,
    /// Open functions entering and leaving the far runs among its node instances ([`crate::far`]).
    far_open: Vec<arrived::FarOpen>,
    /// Of a far machine's part of a pipeline: per output by which open functions leave it, what
    /// is handed on for them, given with the outputs' values ([`CompiledPipeline::next_values`]).
    hands: Vec<(String, asynchronous::Gift)>,
    /// Per node instance made again for open functions that crossed (a gate, or from another
    /// pipeline), the state words it was last given.
    given: HashMap<usize, Vec<Vec<u32>>>,
    /// Per node instance made again for open functions, the knobs the state it holds was made with,
    /// where it was given any.
    given_knobs: HashMap<usize, Vec<f64>>,
    /// Node instances made as their original ended the run before whose words cross (a gate's, or
    /// handed to another pipeline), and those whose words of the run before these are: given
    /// their original's words at each run's start.
    kept_instances: HashSet<usize>,
    slots: Vec<Slot>,
    /// Per slot holding what arrived over an asynchronous edge, which of its source's values that
    /// is ([`crate::DynInstance::number`]).
    numbers: Vec<Option<(u64, u64)>>,
    /// The late slots no value came for before this run, until given what they start as
    /// ([`CompiledPipeline::fit_late`]).
    starting: HashSet<usize>,
    /// The last run's slots: memory a value of the same size may take again this run when
    /// nothing else holds it (buffers, Rust values).
    last: Vec<Slot>,
    /// Per slot, the words it was last read back into on the host (memory kept).
    scratch: Vec<Vec<u32>>,
    /// Per slot read back for an output or a producer, its writer's runs when it was read and
    /// the run it was read in ([`CompiledPipeline::runs_begun`]) and the words read: given again in
    /// that run and while no run wrote it ([`CompiledPipeline::output_words`]).
    read: HashMap<usize, (u64, u64, std::sync::Arc<[u32]>)>,
    /// How many values this run read back for its outputs and producers.
    outputs_read: usize,
    /// How many words this run copied into the values it read back for its outputs and
    /// producers.
    words_copied: usize,
    /// Per output given in memory other processes open, by name, what was made for it, the last
    /// given last ([`CompiledPipeline::share`]).
    shares: HashMap<String, Vec<share::Kept>>,
    /// The slots of outputs not given that no given output reads: a run of calls writing one does
    /// not read it back at its end; asked for later, it is read then.
    unwanted: HashSet<usize>,
    /// Slots whose value the host reads (outputs, inputs of native calls): a run of calls writing
    /// one reads it back in the wait that checks the run of calls' end.
    host_reads: HashSet<usize>,
    /// The system's outputs: name and slot.
    outputs: Vec<(String, usize)>,
    /// The inputs (node instance, input) read over an asynchronous edge from this part itself.
    across: HashSet<(usize, usize)>,
    /// The system's node instances handing their one input on as their one output (gates).
    hands_on: HashSet<usize>,
    /// The gates of an asynchronous edge, which stand in a section of gates alone, that a value
    /// crosses once: one kept does not cross again ([`unchanged`]).
    crossed_once: HashSet<usize>,
    /// The arriving node instances that hold what arrived last, stored alone: in a run nothing
    /// arrived in they give it again, and of changes none ([`unchanged`]).
    holding: HashSet<usize>,
    /// Observed edges carrying open functions: name, and the slot whose callable value is
    /// handed out, or why none can be.
    handles: Vec<(String, Result<usize, String>)>,
    /// What it was compiled from.
    source: Source,
    built: HashMap<(usize, usize, usize), (Built, Vec<Bind>)>,
    /// A number no other compiled pipeline has: what is built ahead for it is told by it
    /// ([`ahead`]).
    number: u64,
    /// The code built for knob values it does not run with yet.
    ahead: Vec<Ahead>,
    /// The builds under way for the first knob waiting.
    building: Option<ahead::Building>,
    states: Vec<InstanceState>,
    /// Per slot written by emission in an API that cannot allocate while it runs, and round of
    /// its block (0 outside rounds), the room its buffer is given (in items): what the last
    /// call in that round emitted, grown by readback when a call emits more.
    emit_room: HashMap<(usize, usize), usize>,
    /// By name, what other sections all read on that back end alone
    /// ([`CompiledPipeline::hands_there`]).
    there: HashMap<String, Arc<dyn crate::Backend>>,
    /// Per slot handed other sections where it lives, the buffers of runs before they may still read
    /// ([`CompiledPipeline::spare`]).
    lent: HashMap<usize, Vec<Held>>,
    /// The round of the block running in rounds now (from 0; 0 outside rounds).
    round: usize,
    /// How many times this run waited for a device.
    waits: usize,
    /// How many bytes this run wrote from the host to devices.
    uploaded: usize,
    /// How many bytes this run read back from devices to the host.
    downloaded: usize,
    /// How many rounds this run made, over every block run in rounds.
    rounds_run: usize,
    /// How many runs of calls this run made (one made again counted again).
    runs_of_calls: usize,
    /// Per function called this run, in the order first called, its wall time summed over its runs
    /// (none: not measured); kept only with `Options::time_functions`.
    times: Vec<((usize, usize), Option<std::time::Duration>)>,
    /// Per part of the last shot outside the functions, by name in the order first run, its
    /// wall time; kept only with `Options::time_functions`.
    parts: Vec<(&'static str, std::time::Duration)>,
    /// The wall time of the last shot asking for values; kept only with `Options::time_functions`.
    shot: Option<std::time::Duration>,
    /// Per words the host puts on a device and engine, the buffer last written and the words sent
    /// into it, kept across runs: the next write sends only the words differing from them.
    host_words: HashMap<(HostWords, usize), (Buf, Vec<u32>)>,
    /// Every edge of the pipeline, in its order, and how it came out.
    edges: Vec<EdgeShown>,
    /// Per shown edge, the index of the edge of the pipeline given it comes from (each edge of the
    /// pipeline is shown at most once: none where a feature its view does not request left it
    /// out).
    edge_of: Vec<usize>,
    /// Its joining sections ([`crate::groups`]).
    joins: Vec<crate::groups::Join>,
    /// The options compiled with (those read while running: joining, writing).
    options: Options,
    /// The calls running now (node instance, function), so a crash names them.
    running: Vec<(usize, usize)>,
    /// Per engine holding words, the calls submitted to its device since the last read of it,
    /// each once: what a device that does not finish is said not to have finished.
    submitted: Vec<(usize, Call)>,
    /// The node instance the system is calling into now outside its functions (its words, growth),
    /// so a crash there names it.
    inside: Option<usize>,
    /// Why a run failed; every later run gives it again.
    failed: Option<Failure>,
    /// A crash ended a change of its code before it was whole ([`restart`]).
    half_changed: bool,
    /// The parts of the pipeline producing values for asynchronous edges, each a
    /// task of the scheduler, at any depth: owned by the caller's pipeline.
    producers: Vec<Producer>,
    /// The producers whose values this pipeline's arriving node instances hand on.
    feeds: Vec<Feed>,
    /// What the caller's section gives the producers reading it, and the slots of the outputs it
    /// gives.
    gives: Option<(asynchronous::Gives, Vec<(String, usize)>)>,
    /// Per node instance of it giving others something, or per source of a producer's section, what
    /// the value given last was made by
    /// ([`CompiledPipeline::made_by_counts`]), the switches it was made since and its labels.
    gave: HashMap<String, (Vec<u64>, Since, asynchronous::OfPorts)>,
    /// What its node instances say back over their edges ([`crate::asking`]): per end hearing it,
    /// the output each says it by and its slot.
    back: Vec<(String, Vec<(String, usize)>)>,
    /// Its input nodes by which a node instance of it hears what is asked of it
    /// ([`crate::asking::asked_of`]).
    hears: Vec<String>,
    /// The input nodes of its pipeline of which less than all is wanted: something is said back
    /// to them.
    less: Vec<String>,
    /// The switches its values, and those it reads, were made since ([`since`]).
    known: Known,
    /// The labels of its values, where any are asked for ([`labels`]).
    labels: Labels,
    /// What its node instances keep on disk and are given back ([`kept_data`]).
    keeping: Vec<kept_data::Keeping>,
    /// What the caller set and asked for.
    caller: CallerSet,
    /// What is counted across the pipelines compiled from it.
    counted: Counted,
    /// The library it was compiled with, for naming types.
    lib: Library,
    /// What need not run again ([`unchanged`]).
    unchanged: unchanged::Unchanged,
    /// What its views and node instances ask of the system ([`crate::of_system`]), shared by its
    /// parts.
    requests: Arc<crate::of_system::Requests>,
    /// The switchable set its pipeline states, and what is compiled for it ([`switch`]); none
    /// where it states none.
    switch: Option<Box<switch::Switches>>,
    /// The outputs it computes, by name: all where none are named ([`asked`]).
    computes: asked::Asked,
    /// The pipelines compiled for other outputs asked for ([`asked`]).
    asking: asked::Asks,
    /// The far machines lost that it runs without ([`diverted`]).
    diverted: Vec<crate::far::Lost>,
    /// What is compiled to run without those lost since.
    diverting: Option<diverted::Diverting>,
    /// The last of its fields, as they are dropped in their order: after what is made for it
    /// beside what runs, and after all that holds a device.
    _alive: aside::Alive,
}

/// `calls` in order, each once.
fn each_once(calls: impl IntoIterator<Item = Call>) -> Vec<Call> {
    let mut all: Vec<Call> = calls.into_iter().collect();
    all.sort();
    all.dedup();
    all
}
