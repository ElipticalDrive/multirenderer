//! What a pipeline builds ([`crate::pipeline`]), as data: node instances (instances of nodes, with
//! knob values) and edges binding an output to an input, plus the outputs of the whole system. It
//! is a result, no way of describing a pipeline: a pipeline describes one. Its fields are public
//! for what reads it or changes a copy of it (the editor, the checks, the tests). Said to a reader
//! (`Display`) it is the pipeline building it.
//!
//! An input node ([`InputSpec`]) is the caller's way of talking to the renderer: a value of a
//! stored type, named by its category ([`crate::Port::category_name`], one or more words), set by
//! whoever runs the pipeline ([`crate::CompiledPipeline::set_input`]) and holding from the next run
//! until set again. Its output [`INPUT_PORT`] is bound by ordinary edges, and so is [`TOLD_PORT`],
//! what whoever sets it tells of its values, where its type is answered back ([`crate::asking`]).
//! Before it is set its value is what the pipeline gives: the type's empty value (its stored form
//! read from no words), each field given set in its first
//! element ([`crate::Field`]). An input node nothing reads is dropped. An output node
//! ([`BuiltPipeline::outputs`]) hands any stored value to the caller. Outputs made by parts joined
//! by no ordinary edge arrive each at its own pace ([`crate::asynchronous`]); those that must
//! arrive together are put in one group.
//!
//! A group ([`GroupSpec`]) marks values as arriving together: a value of
//! a type of members ([`crate::Parts::members`]), each member the output it names (of a node
//! instance, an input node or another group). It is read as an output is: its port [`INPUT_PORT`]
//! is the whole, one named as a member that member alone, the output it was given; when it is read
//! is its reader's edge's to say, so it has no mark itself (see [`crate::groups`]).
//!
//! A unit is a domain of control living on one or more devices, named by the slots of the run's
//! device configuration ([`crate::topology`]). A node instance naming none
//! is on the default unit. On its unit a node instance may state its API and, when the
//! unit has several devices, the device it runs on; each defaults only where there
//! is one choice. A node instance given several devices is split across them, each
//! running a share of its calls.
//!
//! Fusion is an input to the compiler, given on the pipeline: an edge marked `fuse` must be fused
//! (the pipeline is refused, with the reason, where the general rules do not allow it), one
//! marked `apart` never is, and an unmarked edge is fused where the rules allow. The compiled
//! pipeline shows how every edge came out and why ([`crate::CompiledPipeline::edges`]).
//!
//! An input takes one edge. Every edge carries its value within the run. An edge marked `iterated`
//! closes a cycle within the run: the input it binds takes the value of the input it states it
//! starts as in the first round ([`crate::Port::starts_as`](fn@crate::Port::starts_as)) and this
//! edge's value, written in the round before, in each round after; the system repeats the functions
//! of the cycle until the edge carries nothing (see [`crate::CompiledPipeline`]). An edge marked
//! `late` carries the value its output had at the end of the previous run, so a cycle it closes
//! runs once per run; in the first run the input takes the empty value of its
//! type (a grid: also when its grid changes size). An edge marked `async` is asynchronous: its producer (the
//! node instances joined to its source by other edges) is run by the scheduler, at its own pace,
//! and the input, which must declare it takes such an edge, holds each value the producer finished
//! in one run, the reader never waiting for it (see [`crate::CompiledPipeline`]).
//!
//! Besides its mark an edge takes knobs, as a node instance does; which it has is its timing's to
//! declare ([`Timing::declared_knobs`]). An `async` edge has `waiting`: how many finished
//! values may wait on it (a whole number from 1, the default, or `inf`: any number).
//!
//! An edge may carry gates, each with its own knobs
//! ([`crate::gate::KNOBS`]): what crosses passes through each in turn, over real connections
//! (see [`crate::gate`]). A gate keeps its edge's timing.
//!
//! An edge given a name to be observed by ([`EdgeSpec::observe`]) is observed: its value
//! each run, as its input takes it (after its gates; with its timing: the last run's, the one
//! arrived, the value joined after the rounds of an iterated edge), is handed to the caller
//! under that name as an output node's is. An observed edge exists in the compiled pipeline even
//! where fusion would erase it (see [`crate::CompiledPipeline::observe`]). An edge left out by a
//! feature its view does not request is not made, so not observed ([`crate::features`]).

use crate::{KnobDecl, Library, Node, Topology, model::held::{Held, declared}, source::Places};
use super::{closure::HandedClosure, gate, waiting};

#[derive(Clone, Debug, PartialEq)]
/// A node instance as a pipeline states it.
pub struct InstanceSpec {
    /// The node instance's name in the pipeline.
    pub id: String,
    /// The node it is an instance of, by name.
    pub node: String,
    /// The knob values set, by name; the others stay at their defaults.
    pub knobs: Vec<(String, f64)>,
    /// The unit it runs on (`None`: the default one).
    pub unit: Option<String>,
    /// The API it runs in (`None`: the only one that fits).
    pub api: Option<String>,
    /// Its devices, among its unit's (empty: the unit's only one); several split it.
    pub on: Vec<String>,
    /// Of a `split`: the name of the way its type divides by, among those the type states
    /// ([`crate::Port::splittings`]; `None`: the first).
    pub by: Option<String>,
    /// Of a `read`: the type of the value it reads back, by the name an input node's is given by
    /// ([`crate::stream`]).
    pub of: Option<String>,
    /// The choices its pipeline gives it beside those stated for its knobs, each by its name in the
    /// library it is compiled with ([`crate::choice`]).
    pub choices: Vec<String>,
    /// Where the pipeline said it.
    pub places: Places,
}

impl InstanceSpec {
    /// A node instance of the system's own, standing for something of the pipeline in a compiled
    /// pipeline (a gate, or a value arriving): it names no node, as what it stands for declares it.
    pub(crate) fn system(id: String, places: Places) -> InstanceSpec {
        InstanceSpec { id, node: String::new(), knobs: vec![], unit: None, api: None, on: vec![], by: None, of: None, choices: vec![], places }
    }
}

/// One end of an edge: a node instance's port by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End {
    /// The node instance's name.
    pub instance: String,
    /// The port's name on it.
    pub port: String,
}

impl std::fmt::Display for End {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}.{}", self.instance, self.port)
    }
}

#[derive(Clone, Debug, PartialEq)]
/// An edge as a pipeline states it.
pub struct EdgeSpec {
    /// The output end.
    pub from: End,
    /// The input end.
    pub to: End,
    /// When its value reaches the input.
    pub timing: Timing,
    /// The gates on it, in the order what crosses passes them.
    pub gates: Vec<GateSpec>,
    /// Its value is handed to the caller under this name.
    pub observe: Option<String>,
    /// Where the pipeline said it.
    pub places: Places,
}

/// When an edge's value reaches its input: one of four, each with what is said of an edge of it alone.
#[derive(Clone, Debug, PartialEq)]
pub enum Timing {
    /// No timing marked: in the run it is made in.
    InRun {
        /// `Some(true)`: marked `fuse`; `Some(false)`: marked `apart`; `None`: the rules decide.
        fuse: Option<bool>,
        /// Marked `synchronous`: so said where its type's default is the other mode
        /// ([`crate::asking`]).
        said: bool,
    },
    /// Marked `iterated`: in the next round of the run.
    Iterated,
    /// Marked `late`: in the next run.
    Late,
    /// Marked `async`: whenever its producer finishes one.
    Asynchronous {
        /// Its knobs as set, by name; what it does not set has its declared default.
        knobs: Vec<(String, f64)>,
    },
}

impl Default for Timing {
    fn default() -> Timing {
        Timing::InRun { fuse: None, said: false }
    }
}

/// A gate on an edge: its knobs as set, by name ([`crate::gate::KNOBS`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GateSpec {
    /// The knobs set on the edge, by name.
    pub knobs: Vec<(String, f64)>,
    /// No gap, over no connection, but what it holds ([`Kept`]); set by the checks alone.
    pub holds: Option<Kept>,
    /// Where the pipeline said it.
    pub places: Places,
}

/// What a gate of a check's pipeline gives instead of what reaches it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    /// Each run what reached it the run before, in the first run what reaches it then: on the edge
    /// into an input that is another's value of before ([`crate::NodeType::before`]).
    Behind,
    /// The first run what reaches it, each later one what reached it in the second: another value
    /// first, then one standing still, of a type whose values are changes
    /// ([`crate::Port::changes`](fn@crate::Port::changes)) none after the second. The number
    /// of its run, where it holds one ([`crate::Port::numbered`](fn@crate::Port::numbered)), goes
    /// on by one a run.
    Still,
}

impl std::fmt::Display for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Kept::Behind => "a run behind",
            Kept::Still => "standing still",
        })
    }
}

impl GateSpec {
    /// A gate holding what `holds` says.
    pub(crate) fn holding(holds: Kept) -> GateSpec {
        GateSpec { holds: Some(holds), ..GateSpec::default() }
    }

    /// The value of its knob `name`: as set (the last time) and on
    /// its steps, else the declared default;
    /// `None` where a gate has no such knob.
    pub fn knob(&self, name: &str) -> Option<f64> {
        let declared = gate::KNOBS.iter().find(|k| k.name == name)?;
        let set = self.knobs.iter().rev().find(|(n, _)| n == name);
        Some(set.map_or(declared.default_value(), |(_, v)| declared.rounded(*v)))
    }
}

impl Timing {
    /// The asynchronous one, no knob set.
    pub fn asynchronous() -> Timing {
        Timing::Asynchronous { knobs: vec![] }
    }

    /// Whether the value arrives in the run it is made in.
    pub fn in_run(&self) -> bool {
        matches!(self, Timing::InRun { .. })
    }

    /// Whether the value arrives whenever its producer finishes one.
    pub fn is_asynchronous(&self) -> bool {
        matches!(self, Timing::Asynchronous { .. })
    }

    /// Whether its edge is marked `fuse` (`Some(true)`) or `apart`; `None`: neither.
    pub fn fuse(&self) -> Option<bool> {
        match self {
            Timing::InRun { fuse, .. } => *fuse,
            _ => None,
        }
    }

    /// It, as said of an edge.
    pub fn word(&self) -> &'static str {
        match self {
            Timing::InRun { .. } => "in this run",
            Timing::Iterated => "iterated",
            Timing::Late => "late",
            Timing::Asynchronous { .. } => "async",
        }
    }

    /// The method marking an edge so ([`crate::pipeline::Edge`]); `None`: an edge with no mark.
    pub(crate) fn mark(&self) -> Option<&'static str> {
        match self {
            Timing::InRun { fuse: None, said: true } => Some("synchronous"),
            Timing::InRun { fuse, .. } => fuse.map(|f| if f { "fuse" } else { "apart" }),
            Timing::Iterated => Some("iterated"),
            Timing::Late => Some("late"),
            Timing::Asynchronous { .. } => Some("asynchronous"),
        }
    }

    /// The knobs it declares.
    pub fn declared_knobs(&self) -> &'static [KnobDecl] {
        if self.is_asynchronous() { waiting::KNOBS } else { &[] }
    }

    /// Its knobs as set, by name.
    pub fn knobs(&self) -> &[(String, f64)] {
        match self {
            Timing::Asynchronous { knobs } => knobs,
            _ => &[],
        }
    }

    /// The value of its knob `name`: as set (the last time) and on
    /// its steps, else the declared default;
    /// `None` where it declares no such knob.
    pub fn knob(&self, name: &str) -> Option<f64> {
        let declared = self.declared_knobs().iter().find(|k| k.name == name)?;
        let set = self.knobs().iter().rev().find(|(n, _)| n == name);
        Some(set.map_or(declared.default_value(), |(_, v)| declared.rounded(*v)))
    }

    /// Why an edge of it has no knob `name`, which it does not declare.
    pub fn no_knob(&self, name: &str) -> String {
        let has: Vec<_> = self.declared_knobs().iter().map(|k| k.name).collect();
        let has = if has.is_empty() { "none".to_string() } else { has.join(", ") };
        format!("the edge has no knob `{name}` (its timing, {}, declares {has})", self.word())
    }
}

/// An input node: its name, the name of its type and the fields its value is given with.
#[derive(Clone, Debug, PartialEq)]
pub struct InputSpec {
    /// The input node's name.
    pub name: String,
    /// The name of its type.
    pub ty: String,
    /// The fields the value is given with, by name.
    pub fields: Vec<(String, f64)>,
    /// The knobs, with their values, handed to it as a member of an input node of a type of
    /// members stating them ([`crate::Parts::input_knobs`]), their paths taken from where it is
    /// ([`crate::InputKnob::member`]); set by the system.
    pub knobs: Vec<(crate::InputKnob, f64)>,
    /// Where the pipeline said it.
    pub places: Places,
}

/// A group: values of a type of members arriving together ([`crate::groups`]).
#[derive(Clone, Debug, PartialEq)]
pub struct GroupSpec {
    /// The group's name.
    pub name: String,
    /// The name of its type.
    pub ty: String,
    /// Its members, by name, each with the output that is it.
    pub members: Vec<(String, End)>,
    /// Where the pipeline said it.
    pub places: Places,
}

/// The name of an input node's output giving its value, and of a whole group.
pub const INPUT_PORT: &str = "value";

/// The name of the output of an input node giving what its source tells of its values, where the
/// input's type is answered back ([`crate::Port::back`]); of a member of the value, `told.MEMBER`
/// ([`crate::members::name`]).
pub const TOLD_PORT: &str = "told";

/// A knob the pipeline's code states of its own ([`crate::Pipeline::knob`]) and the value the
/// pipeline was built with.
#[derive(Clone, Debug)]
pub struct PipelineKnob {
    /// Its declaration.
    pub decl: KnobDecl,
    /// The value the pipeline was given for it.
    pub value: f64,
    /// Of one that counts ([`crate::Pipeline::times`]): the input nodes and node instances made in
    /// its rounds, by name.
    pub makes: Vec<String>,
    /// Where the pipeline stated it.
    pub places: Places,
}

/// The knobs a pipeline states of its own, in the order stated. They say how the pipeline came to
/// be, and are no part of what it is: any two are equal, as [`Places`] are.
#[derive(Clone, Debug, Default)]
pub struct PipelineKnobs(pub Vec<PipelineKnob>);

impl PartialEq for PipelineKnobs {
    fn eq(&self, _: &PipelineKnobs) -> bool {
        true
    }
}

impl PipelineKnobs {
    /// The one named `name`.
    pub fn named(&self, name: &str) -> Option<&PipelineKnob> {
        self.0.iter().find(|k| k.decl.name == name)
    }

    /// Their names and values: what the pipeline's code builds this pipeline by.
    pub fn values(&self) -> Vec<(&'static str, f64)> {
        self.0.iter().map(|k| (k.decl.name, k.value)).collect()
    }

    /// Their names for a message.
    pub fn listed(&self) -> String {
        super::settings::listed(self.0.iter().map(|k| k.decl.name))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
/// The whole pipeline a pipeline's code built: units, input nodes, node instances, groups, edges
/// and outputs, by names.
pub struct BuiltPipeline {
    /// The units it runs on.
    pub topology: Topology,
    /// Input nodes, set by the pipeline's caller.
    pub inputs: Vec<InputSpec>,
    /// The node instances, in the order they were created.
    pub instances: Vec<InstanceSpec>,
    /// The groups, in the order they were created.
    pub groups: Vec<GroupSpec>,
    /// The edges, in the order they were created.
    pub edges: Vec<EdgeSpec>,
    /// Named outputs of the system and the output ports they show.
    pub outputs: Vec<(String, End)>,
    /// Per node instance, the features (by name) it is made without, as [`crate::features::apply`]
    /// traced them from the view; set by the compiler.
    pub without: Vec<(String, Vec<&'static str>)>,
    /// Per node instance this pipeline holds only some functions of ([`Half`]), which; set by the
    /// compiler, where it divides a pipeline into the parts that run apart
    /// ([`crate::asynchronous`]).
    pub halves: Vec<(String, Half)>,
    /// Per node instance, the parts of their types its ports hold, as [`crate::parts::apply`]
    /// traced them from the readers; set by the compiler.
    pub held: Vec<(String, Held)>,
    /// Per output, the parts of its type it asks, where not every one ([`crate::parts`]); set by
    /// the system.
    pub asked: Vec<(String, Vec<String>)>,
    /// Of a far machine's part of a pipeline ([`crate::far`]): per input node the rest of the
    /// pipeline gives a value, the parts of its type that value holds; set by the system. Its
    /// outputs are all of one run, as the rest asks for them, and what a view requests of them was
    /// judged with their readers there ([`crate::features`]).
    pub given: Option<Vec<(String, Vec<String>)>>,
    /// Of a far machine's part of a pipeline: the open functions entering and leaving it
    /// ([`Opened`]); set by the system.
    pub opened: Vec<Opened>,
    /// Per node instance's output giving what an input node would, the fields such an input node
    /// is given (the parts of its type it states held); set by the checks for the values made for
    /// them.
    pub stated: Vec<(End, Vec<(String, f64)>)>,
    /// What receivers say back to an input node ([`crate::asking`]): the input node, and the output
    /// each says it by, no output of the pipeline's; set by the compiler.
    pub back: Vec<(String, String)>,
    /// Per gate's node instance, the gate it stands for; set by the compiler.
    pub gated: Vec<(String, Through)>,
    /// The inputs an edge into which is refused already, or comes from what is: the edge stays, and
    /// no check after says anything of it or of its input left unbound; set by the compiler.
    pub refused: Vec<End>,
    /// A check's pipeline: a value made inside it says each knob needing recompilation of its type
    /// at [`crate::InputKnob::checked`], not at its default, and its outputs are of one run, also
    /// where nothing joins what makes them; set by the checks.
    pub checked: bool,
    /// The inputs given none of their providers' optional functions, as if their providers
    /// offered none: a check's run of the same value with them hidden; set by the checks.
    pub unoffered: Vec<End>,
    /// The knobs the pipeline states of its own, with the values it was built by.
    pub knobs: PipelineKnobs,
    /// Where the pipeline said what is the whole's own: each output by its name
    /// ([`Call::Output`](crate::source::Call), and `Named` where it was given one), and which
    /// unit is the default one (`DefaultUnit`).
    pub places: Places,
}

/// The functions of a node instance that one part of a pipeline holds, where another part holds the
/// node instance's others: a function that reads its own node instance's output asynchronously and
/// touches no state runs apart from the rest
/// ([`crate::Port::reads_own`](fn@crate::Port::reads_own)). The node instance is one, of one id,
/// declaration and knobs, in every part holding functions of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Half {
    /// The node instance, by its id.
    pub of: String,
    /// The functions held, by name.
    pub functions: Vec<&'static str>,
}

/// Open functions entering or leaving a far machine's part of a pipeline ([`crate::far`]): what
/// crosses is the state of the node instances they are made over, which their callers' side makes
/// again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opened {
    /// The input node they arrive at, or the output they leave by.
    pub name: String,
    /// Of those entering: the nodes of the node instances they are made over, made again in this
    /// part, each once, sorted.
    pub nodes: Vec<String>,
    /// What they are made over, as the rest of the pipeline has it compiled; none until it tells.
    pub(crate) over: Option<HandedClosure>,
}

/// A gate of an edge, as the node instance standing for it on the edge is said in messages.
#[derive(Clone, Debug, PartialEq)]
pub struct Through {
    /// The edge as written.
    pub edge: String,
    /// The edge's source.
    pub source: End,
    /// Which of the edge's gates it is, counted from 1 in the order what crosses passes them; 0:
    /// none, but what a far machine runs ([`crate::far`]), each of its ports named by the end it
    /// stands for.
    pub gate: usize,
}

impl BuiltPipeline {
    /// The gate node instance `instance` stands for, if it is one ([`BuiltPipeline::gated`]).
    fn through(&self, instance: &str) -> Option<&Through> {
        self.gated.iter().find(|(n, _)| n == instance).map(|(_, t)| t)
    }

    /// `end` as messages say it: a gate's as its edge's source through that gate.
    pub(crate) fn end_said(&self, end: &End) -> String {
        match self.through(&end.instance) {
            Some(Through { gate: 0, .. }) => end.port.clone(),
            Some(t) => format!("{} (through gate {})", t.source, t.gate),
            None => end.to_string(),
        }
    }

    /// `edge` as messages say it: one a gated edge became as that edge.
    pub(crate) fn edge_said(&self, edge: &EdgeSpec) -> String {
        match [&edge.from.instance, &edge.to.instance].into_iter().filter_map(|n| self.through(n)).find(|t| t.gate > 0) {
            Some(t) => t.edge.clone(),
            None => format!("{} -> {}", self.end_said(&edge.from), self.end_said(&edge.to)),
        }
    }

    /// The features node instance `instance` is made without
    /// ([`BuiltPipeline::without`](field@BuiltPipeline::without)).
    pub fn without(&self, instance: &str) -> Vec<&'static str> {
        self.without.iter().find(|(n, _)| n == instance).map_or(vec![], |(_, w)| w.clone())
    }
    /// What its node instance `instance` declares in `lib`, with the functions alone that it holds
    /// of it ([`BuiltPipeline::half`]); none of an unknown node.
    pub(crate) fn declared(&self, lib: &crate::Library, instance: &InstanceSpec) -> Option<crate::Node> {
        let Some(half) = self.half(&instance.id) else { return node(lib, self, instance) };
        let whole = InstanceSpec { id: half.of.clone(), ..instance.clone() };
        node(lib, self, &whole).map(|c| c.holding(&half.functions).0)
    }
    /// The functions it holds of node instance `instance`, where not all
    /// ([`BuiltPipeline::halves`](field@BuiltPipeline::halves)).
    pub fn half(&self, instance: &str) -> Option<&Half> {
        self.halves.iter().find(|(n, _)| n == instance).map(|(_, h)| h)
    }
    /// What node instance `instance`'s ports hold
    /// ([`BuiltPipeline::held`](field@BuiltPipeline::held)).
    pub fn held(&self, instance: &str) -> Held {
        self.held.iter().find(|(n, _)| n == instance).map_or_else(Default::default, |(_, h)| h.clone())
    }
}

/// Its statements, each node by name ([`crate::pipeline::by_name`]); where no pipeline builds
/// it, why, and its data.
impl std::fmt::Display for BuiltPipeline {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match crate::pipeline::by_name(self) {
            Ok(compiled) => f.write_str(&compiled),
            Err(why) => writeln!(f, "// No pipeline builds it: {why}\n{self:?}"),
        }
    }
}

/// The node of node instance `spec` of `pipeline`, its ports holding the parts traced for it.
pub fn node(lib: &Library, pipeline: &BuiltPipeline, spec: &InstanceSpec) -> Option<Node> {
    lib.node(&spec.node).map(|c| declared(lib.beside_siblings(c), &pipeline.held(&spec.id)))
}
