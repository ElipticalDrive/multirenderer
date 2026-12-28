//! Far machines: units on another machine, run by the same program's worker process there, and
//! the edges between machines.
//!
//! A pipeline names a far machine where it puts a unit on it
//! ([`crate::pipeline::Unit::on_machine`]); where that machine is, the run says ([`reach`]), as it
//! gives device slots their hardware: no node or pipeline holds an address. Compiled, the pipeline
//! runs the node instances of this machine's units; those on a far machine's units are run there,
//! and stand here as one node instance of the system's own, that machine's run: an input per value
//! entering them, an output per value leaving them, once a run of the pipeline one shot of the far
//! side, given what enters and giving what leaves. An edge from a node instance there is one from
//! that node instance and an edge to a node instance there one into it, of any timing, the gates it
//! states standing on it; between two far machines, one from the one's run to the other's, so
//! neither needs to know where the other is. An output of the pipeline may show a value made there.
//! What crosses does so in its type's stored form, in [`wire`](crate::wire) messages, as every
//! gate's and every worker's does; what enters, and what leaves, is sent only where it is another
//! than the one before. An edge whose type has no stored form is refused before anything runs,
//! naming the edge and both machines, by the rule of gates.
//!
//! The far side is the same program's worker process started there ([`serve`]), holding the same
//! library: it listens (on 127.0.0.1 unless the person starting it gives another address), and
//! takes only a caller showing the key it was started with ([`Key`]: from a file or the
//! environment, never an argument, never printed or logged); before that it reads a bounded
//! number of bytes and nothing else. The caller names the machine it is to be (a name of the
//! pipeline) and tells, per value entering and leaving it, the parts of its type the value holds
//! here ([`crate::parts`]: a value is held alike by all its readers, wherever they run), and,
//! per value entering, the features and knobs it states of the node instances it reaches (a
//! view's). Whether what gives a value supports what is requested of it is judged here, where all
//! its readers are known ([`crate::features`]). The far side runs the node instances of that
//! machine's units only, an input node for each value entering them and an output for each leaving
//! them, both named by the output they stand for ([`cut`]), and states
//! what it runs (its cut, a line per unit, node instance and edge, and the library as far as the
//! cut uses it, the code of its nodes too as the build derived it, and the features the library was
//! built with, [`identity`]): a caller whose pipeline puts other node instances there, whose nodes
//! there run other code, or whose library has other features, is refused before the first
//! value, naming the machine and what differs, both values (the unit, node instance or edge, the
//! node, the part of code it shares with others, or the features). A node whose code
//! the build did not derive (made in the process, neither shipped nor built from source through
//! the host) stands on no far machine: the caller's pipeline and the far side are refused naming
//! its node instance ([`underived`]). It answers one
//! shot per run of the caller's side as a worker answers its parent; each value crossing states
//! the parts it holds, and is refused here, by name, where it holds other parts than its edge.
//! Nothing it receives names a path or a command.
//!
//! The connection to a machine is kept while a pipeline holds it: a pipeline compiled anew (a live
//! edit, a switch of features) whose node instances there are the same goes on with it. Where the
//! values crossing hold or state other than before, the far side is told as that pipeline takes
//! over what runs (one compiled beside it tells nothing until then), compiles its own anew and
//! takes over what it runs, by the rule of a pipeline compiled anew here
//! ([`CompiledPipeline::observe`]): its node instances and their state are kept, but what is made
//! of something made otherwise starts over, across the machines too, and the input nodes filling
//! such state are named here ([`CompiledPipeline::restarted`]). Where it cannot, the taking over is
//! refused, in its words.
//!
//! What a feature turned off leaves unread is left out of the pipeline there as of the one here
//! ([`crate::features`]): the caller, tracing what is read once for the whole pipeline, names those
//! node instances, and nothing crosses for them. A switch that brings them back has them begin as
//! compiled, with the knobs set on them meanwhile. A section none of whose node instances stands is
//! no node instance here, asked nothing, and its connection is given up. A pipeline compiled anew
//! goes on with the connection of the running one only where the part of it that asks is the same:
//! the main one, or a producer of the same node instances, those on far machines among them. Any
//! other's far side begins afresh as it does, over a connection of its own.
//!
//! Open functions cross between machines, either way and from one far machine to another: they
//! run where their caller runs, so no call crosses. What crosses, once a run, is the state they
//! run over: the state words of their node instance and of every node instance they call, then the
//! stored words of each value they read (the sequence an asynchronous edge hands between pipelines,
//! [`CompiledPipeline::closure_words`]), given as any value entering or leaving; the caller's side
//! makes those node instances again, their open functions only, over the words that came. The nodes
//! made again on a far machine are code it runs: they stand in what it states it runs
//! ([`identity`]), with their code. The cost is the state's size, sent where it is another than
//! before.
//!
//! A knob of a node instance there is set as any other ([`CompiledPipeline::set_knob`]), at once:
//! the far side sets it on its pipeline, between two of its runs, or refuses it, in its words; it
//! keeps its value as the far side compiles anew. A node instance there starts over as any other
//! ([`CompiledPipeline::start_over`]), there. An edge between two node instances there is observed
//! as any other: its source's value leaves with the run's others, under the observation's name.
//!
//! A far machine's node instances that no edge but asynchronous ones joins run apart, each such
//! section one node instance here, a connection and a compiled pipeline of its own there ([`cut`]
//! gives a pipeline per section): what is read at its own pace here holds up no run of the rest
//! there either, and a value going from one section to another of the same machine passes here, as
//! one between two machines does. Where a machine is said to run as one node instance, it is a
//! section of it.
//!
//! The far side dying, or the connection dropping, is the failure of that machine's run,
//! named with the machine and its address, as a worker's death is ([`Lost`]); the caller waits for
//! nothing beyond the read that finds it. No time limit is built in: how long a machine that says
//! nothing is waited for, as it is connected to and at each answer, is a setting
//! ([`crate::Options::machine_wait`]). A connection lost is given to no
//! pipeline compiled from then on: that is said once, naming the machine, and the pipeline connects
//! anew, or is refused where nothing answers there. So is one whose pipeline over there failed, the
//! machine answering still: a pipeline compiled from then on has one begun afresh there. It takes
//! over from no pipeline whose node instances ran over such a one: their state is gone, which is
//! that pipeline's failure.
//!
//! A machine may name a fallback ([`crate::Fallback`]), a unit of this machine that every node
//! instance there has code for (judged at every compile, the machine answering or not). Lost, as
//! the pipeline is compiled or in the middle of a run, it is then no failure: what stood on it runs
//! on that unit instead, started fresh, all of its sections together, and the pipeline says so
//! ([`CompiledPipeline::diverted`]) until it is restarted, which tries the machine first. A far
//! side that answers and refuses (another key, other node instances, other code) is refused as
//! ever: it is not lost.
//!
//! The connection is not encrypted: what crosses can be read on the way, the key included.
//! Hiding it is a tunnel's work.
//!
//! A run here left as another machine is lost in it ([`CompiledPipeline::diverted`]) is gone on
//! with, and so is the shot a machine that goes on gave for it: told so, it runs again only what is
//! made of the one lost, and gives the rest as it did.
//!
//! A message cut short, or not of the form expected, ends the connection. One whose bits were changed
//! on the way, past what the network finds, is a value like any other: so each value is held to its
//! type's checks where it arrives, there and here, for those reading it on that side
//! ([`crate::DataCheck`]); what a reader there goes on without is a warning of this pipeline's too.
//! The state words of open functions are of no type's form, and are asked nothing.
//!
//! A pipeline naming no far machine pays nothing for this: no node instance is added, nothing is
//! connected, no code made differs.
//!
//! Not built, each refused by name before anything connects: a machine run twice in one run of
//! the pipeline (a value made there, read elsewhere, what is made of it read there again in the
//! same run: an edge on the way marked late or asynchronous makes it one); a group of values
//! made there and elsewhere read whole there; a late value entering whose reader starts it as
//! another input, where that one does not enter too, or read over a grid whose size is made
//! there, where its writer states no grid; a grid written there whose size is made there, read
//! late by what the same run there waits for; open functions between machines over an
//! edge that is late, asynchronous, iterated or gated, or calling through such an edge, or
//! calling those of a node instance of another machine than theirs; an edge between two node
//! instances there observed that is late or iterated, read member by member, or of no stored form.
//! Coarser than on one machine, a section's node instances being one node instance here: where a
//! switch makes a node instance there otherwise, everything made here of any value of its section
//! starts over, not of that node instance's alone; and an input entering a section is named to be
//! given again for all that is made of it.
mod run;

pub use crate::model::code::Code;

pub use run::cut;
pub(crate) use run::{Asked, Asker, Run, Running, StatedBy, There, Written, again, diverted, machine_of, made_over, run_with, there};

use run::Told;
use std::{
    collections::HashMap,
    time::Duration,
    io::{self, Read as _},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex, PoisonError, TryLockError, atomic::{AtomicU32, Ordering}},
};

use crate::{
    InputValue, Knob, Library, CompiledPipeline,
    pipeline::{Assembled, BuiltPipeline, EdgeSpec, Timing},
    compile::Failure,
    renderer::{RendererThread, Shot, Unmade},
    wire::{In, Out},
    worker,
};

/// The most bytes a serving process reads of a caller before it showed the key: the key's
/// message.
const KEY_MOST: u64 = 4096;

/// A key a far side is started with and a caller shows. Its bytes are never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(Vec<u8>);

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Key(not shown)")
    }
}

impl Key {
    /// The key held by the environment variable `var` (its bytes).
    pub fn from_env(var: &str) -> Result<Key, String> {
        let v = std::env::var_os(var).ok_or_else(|| format!("{var} is not set"))?;
        Key::of(v.into_encoded_bytes(), var)
    }

    /// The key held by the file at `path`, a line's end after it left out.
    pub fn from_file(path: &std::path::Path) -> Result<Key, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("the key file {}: {e}", path.display()))?;
        let mut bytes = bytes;
        while bytes.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
            bytes.pop();
        }
        Key::of(bytes, &format!("the key file {}", path.display()))
    }

    fn of(bytes: Vec<u8>, from: &str) -> Result<Key, String> {
        if bytes.is_empty() || bytes.len() as u64 > KEY_MOST - 8 {
            return Err(format!("{from}: a key is 1 to {} bytes", KEY_MOST - 8));
        }
        Ok(Key(bytes))
    }

    /// Whether `shown` is it, in a time that does not depend on where they differ.
    fn is(&self, shown: &[u8]) -> bool {
        let differ = self.0.iter().zip(shown).fold(0u8, |d, (a, b)| d | (a ^ b));
        differ == 0 && self.0.len() == shown.len()
    }
}

/// Where a far machine is, and the key it takes.
#[derive(Clone, Debug)]
pub struct Reach {
    /// Its serving process's address.
    pub address: SocketAddr,
    /// The key it was started with.
    pub key: Key,
}

/// The far machines of this run, by name.
static REACHED: Mutex<Vec<(String, Reach)>> = Mutex::new(vec![]);

/// The run's configuration: the far machine the pipeline names `machine` is at `address`,
/// taking `key`. Said again, it is where it was said last.
pub fn reach(machine: &str, address: SocketAddr, key: Key) {
    let mut reached = REACHED.lock().unwrap_or_else(PoisonError::into_inner);
    reached.retain(|(m, _)| m != machine);
    reached.push((machine.into(), Reach { address, key }));
}

/// Where the far machine `machine` is, as the run said.
fn reached(machine: &str) -> Option<Reach> {
    let reached = REACHED.lock().unwrap_or_else(PoisonError::into_inner);
    reached.iter().find(|(m, _)| m == machine).map(|(_, r)| r.clone())
}

/// A far machine lost: it does not answer, or the connection to it ended.
#[derive(Clone, Debug, PartialEq, Eq, mr_macros::Wire)]
pub struct Lost {
    /// The machine, as the pipeline names it.
    pub machine: String,
    /// Where it was.
    pub address: String,
    /// What was found of it.
    pub why: String,
    /// The fallback it names, by its unit's name ([`crate::Fallback`]).
    pub fallback: Option<String>,
}

impl std::fmt::Display for Lost {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "machine `{}` at {}: {}", self.machine, self.address, self.why)
    }
}

impl Lost {
    /// What is said where its fallback stands in for it.
    pub fn warning(&self) -> String {
        let Lost { machine, address, why, fallback } = self;
        let unit = fallback.as_deref().unwrap_or("none");
        format!(
            "machine `{machine}` at {address} does not answer ({why}): what stood on it runs on unit `{unit}` of this \
             machine, started fresh; a restart tries `{machine}` again"
        )
    }
}

/// Why a far machine gives nothing.
pub(crate) enum Fault {
    /// It is lost.
    Lost(Lost),
    /// It answers, and refuses: said in its words, or why what it runs is not taken.
    Refused(String),
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Fault::Lost(lost) => lost.fmt(f),
            Fault::Refused(why) => why.fmt(f),
        }
    }
}

impl From<Lost> for Fault {
    fn from(lost: Lost) -> Fault {
        Fault::Lost(lost)
    }
}

/// What a far machine runs, as both ends of a far edge compare it: `cut` (a pipeline's [`cut`]),
/// a line per unit, node instance, group, edge and output ([`cut_lines`]); per node it uses, by
/// name, the ports (name and type) and functions (name and APIs) the library declares of it,
/// and the parts of code it runs ([`Code`]); per choice a pipeline gives a node instance there
/// ([`crate::choice`]) its knobs and its code likewise; the features the library was built with; then the
/// digest of each of those parts. A line per item, so a difference is named by its line, both
/// values in it: a unit, a node instance's node or knob, an edge, a node, the features or a
/// part whose code differs; one the cut does not use is not in it.
pub fn identity(cut: &BuiltPipeline, lib: &Library) -> String {
    let mut text = cut_lines(cut).join("\n");
    for name in used_nodes(cut) {
        text.push_str(&format!("\nnode {name}:"));
        let Some(c) = lib.node(name) else {
            text.push_str(" none");
            continue;
        };
        for (side, ports) in [("in", &c.inputs), ("out", &c.outputs)] {
            ports.iter().for_each(|p| text.push_str(&format!(" {side} {}: {}", p.name, p.ty_name)));
        }
        c.functions.iter().for_each(|f| text.push_str(&format!(" fn {} on {}", f.name, f.apis.join(", "))));
    }
    for name in used_choices(cut) {
        text.push_str(&format!("\nchoice {name}:"));
        let knobs = lib.choices().iter().find(|c| c.0 == name).map(|c| c.1.knobs());
        knobs.map_or(&[][..], |k| k).iter().for_each(|k| text.push_str(&format!(" {k:?}")));
    }
    let features = &lib.code().features;
    let said = if features.is_empty() { "none".into() } else { features.join(" ") };
    text.push_str(&format!("\nthe library is built with the features {said}"));
    let mut parts: Vec<&str> = lib.code().always.iter().map(String::as_str).collect();
    let choices = used_choices(cut).into_iter().map(|c| ("choice", c));
    for (what, name) in used_nodes(cut).into_iter().map(|c| ("node", c)).chain(choices) {
        let runs = lib.code().runs(name);
        let said = runs.map_or("not derived by the build".into(), |r| r.join(" "));
        text.push_str(&format!("\n{what} {name} runs the code of {said}"));
        parts.extend(runs.unwrap_or_default().iter().map(String::as_str));
    }
    parts.sort_unstable();
    parts.dedup();
    for part in parts {
        text.push_str(&format!("\nthe code of {part} is {}", lib.code().digest(part).unwrap_or("not derived")));
    }
    text
}

/// `cut` as [`identity`] writes it: a line per unit, node instance, group, edge and output, each
/// with everything it states but where its pipeline said it (a source's path is where its checkout
/// lies), so the first line two cuts differ in names the part that differs. Every field is
/// named here, so one added to a pipeline is written or left out on purpose.
fn cut_lines(cut: &BuiltPipeline) -> Vec<String> {
    let BuiltPipeline {
        topology,
        inputs,
        instances,
        groups,
        edges,
        outputs,
        without,
        halves,
        held,
        asked,
        given,
        opened,
        stated,
        back,
        gated,
        refused,
        checked,
        unoffered,
        // How it came to be; what it is, the rest says.
        knobs: _,
        places: _,
    } = cut;
    let knobs = |k: &[(String, f64)]| k.iter().map(|(n, v)| format!(" {n} {v}")).collect::<String>();
    let mut lines = vec![];
    for crate::UnitSpec { name, machine, devices, cores, driver, members, places: _ } in &topology.units {
        let mut line = format!("unit {name} on {machine} with {}", devices.join(" "));
        cores.iter().for_each(|c| line.push_str(&format!(", {c} cores")));
        driver.iter().for_each(|d| line.push_str(&format!(", driven by {d}")));
        if !members.is_empty() {
            line.push_str(&format!(", of the members {}", members.join(" ")));
        }
        lines.push(line);
    }
    lines.extend(topology.default.iter().map(|d| format!("the default unit {d}")));
    lines.extend(back.iter().map(|(input, name)| format!("{name} is said back to {input}")));
    lines.extend(inputs.iter().map(|i| format!("input {} of {}, fields{}", i.name, i.ty, knobs(&i.fields))));
    for crate::pipeline::InstanceSpec { id, node, knobs: set, unit, api, on, by, of, choices, places: _ } in instances {
        let mut line = format!("node instance {id} runs {node}");
        unit.iter().for_each(|u| line.push_str(&format!(" on unit {u}")));
        api.iter().for_each(|a| line.push_str(&format!(" in {a}")));
        if !on.is_empty() {
            line.push_str(&format!(" on the devices {}", on.join(" ")));
        }
        by.iter().for_each(|b| line.push_str(&format!(" by {b}")));
        of.iter().for_each(|t| line.push_str(&format!(" of {t}")));
        choices.iter().for_each(|c| line.push_str(&format!(", given the {c}")));
        if !set.is_empty() {
            line.push_str(&format!(", knobs{}", knobs(set)));
        }
        lines.push(line);
    }
    for crate::pipeline::GroupSpec { name, ty, members, places: _ } in groups {
        let members: Vec<String> = members.iter().map(|(m, end)| format!("{m} {end}")).collect();
        lines.push(format!("group {name} of {ty}: {}", members.join(", ")));
    }
    for EdgeSpec { from, to, timing, gates, observe, places: _ } in edges {
        let mut line = format!("edge {from} -> {to}");
        line.push_str(match timing {
            Timing::InRun { fuse: None, .. } => "",
            Timing::InRun { fuse: Some(true), .. } => ", fused",
            Timing::InRun { fuse: Some(false), .. } => ", apart",
            Timing::Iterated => ", iterated",
            Timing::Late => ", late",
            Timing::Asynchronous { .. } => ", asynchronous",
        });
        if !timing.knobs().is_empty() {
            line.push_str(&format!(", knobs{}", knobs(timing.knobs())));
        }
        for crate::pipeline::GateSpec { knobs: k, holds, places: _ } in gates {
            line.push_str(&format!(", a gate{} of knobs{}", holds.map_or(String::new(), |h| format!(" {h}")), knobs(k)));
        }
        observe.iter().for_each(|o| line.push_str(&format!(", observed as {o}")));
        lines.push(line);
    }
    lines.extend(outputs.iter().map(|(name, end)| format!("output {name} shows {end}")));
    lines.extend(asked.iter().map(|(name, parts)| format!("output {name} asks the parts {}", parts.join(" "))));
    for crate::pipeline::Opened { name, nodes, over } in opened {
        // What they are made over is told by the caller, never in a cut as made.
        let told = if over.is_some() { ", as told" } else { "" };
        lines.push(format!("open functions at {name}, made again of the nodes {}{told}", nodes.join(" ")));
    }
    // Set by the compiler, the system or the checks, never in a cut as made: written all the same.
    let set = [
        (!without.is_empty()).then(|| format!("without {without:?}")),
        (!halves.is_empty()).then(|| format!("holding {halves:?}")),
        (!held.is_empty()).then(|| format!("held {held:?}")),
        given.as_ref().map(|given| format!("given {given:?}")),
        (!stated.is_empty()).then(|| format!("stated {stated:?}")),
        (!gated.is_empty()).then(|| format!("gated {gated:?}")),
        (!refused.is_empty()).then(|| format!("refused {refused:?}")),
        checked.then(|| "checked".to_string()),
        (!unoffered.is_empty()).then(|| format!("unoffered {unoffered:?}")),
    ];
    lines.extend(set.into_iter().flatten());
    lines
}

/// The node instances of the far machines of `pipeline` whose node the library has and the build
/// derived no code of (one made in the process, neither shipped nor built from source through
/// the host), and those given a choice of which that holds ([`crate::choice`]), each refused by name: what runs there could not be held to what runs here.
pub fn underived(pipeline: &BuiltPipeline, lib: &Library) -> Vec<crate::Invalid> {
    let mut refused = vec![];
    for machine in pipeline.topology.far_machines() {
        let Ok(cuts) = cut(pipeline, lib, machine) else { continue };
        let unknown = |c: &String| lib.node(c).is_some() && lib.code().runs(c).is_none();
        let opened = cuts.iter().flat_map(|cut| &cut.opened);
        for (o, c) in opened.flat_map(|o| o.nodes.iter().map(move |c| (o, c))).filter(|(_, c)| unknown(c)) {
            refused.push(crate::Invalid::new(
                crate::Why::Placement,
                &o.name,
                format!(
                    "its open functions are made again on machine `{machine}` of `{c}`, whose code the build did not \
                     derive (a node made in this process): a node runs on a far machine only where its \
                     code is known"
                ),
            ));
        }
        for n in cuts.iter().flat_map(|cut| &cut.instances).filter(|n| unknown(&n.node)) {
            refused.push(crate::Invalid::new(
                crate::Why::Placement,
                &n.id,
                format!(
                    "on machine `{machine}` it runs `{}`, whose code the build did not derive (a node made in \
                     this process): a node stands on a far machine only where its code is known, its pipeline \
                     built from source through the host, or the node shipped in the library",
                    n.node
                ),
            ));
        }
        let given = cuts.iter().flat_map(|cut| &cut.instances).flat_map(|n| n.choices.iter().map(move |c| (n, c)));
        for (n, name) in given.filter(|(_, c)| lib.code().runs(c).is_none()) {
            // One the library does not hold is refused as unknown.
            let Some((_, c)) = lib.choices().iter().find(|c| c.0 == name.as_str()) else { continue };
            refused.push(crate::Invalid::new(
                crate::Why::Placement,
                &n.id,
                format!(
                    "on machine `{machine}` it is given {c}, whose code the build did not derive (made in this \
                     process): a choice of a pipeline's own stands on a far machine only where its code is known, \
                     its pipeline built from source through the host"
                ),
            ));
        }
    }
    refused
}

/// The nodes the node instances of `cut` are of, and those of the node instances made again there
/// for open functions entering, by name, sorted.
fn used_nodes(cut: &BuiltPipeline) -> Vec<&str> {
    let again = cut.opened.iter().flat_map(|o| &o.nodes);
    let mut used: Vec<&str> = cut.instances.iter().map(|n| &n.node).chain(again).map(String::as_str).collect();
    used.sort_unstable();
    used.dedup();
    used
}

/// The choices the node instances of `cut` are given ([`crate::choice`]), by name, sorted.
fn used_choices(cut: &BuiltPipeline) -> Vec<&str> {
    let mut used: Vec<&str> = cut.instances.iter().flat_map(|n| &n.choices).map(String::as_str).collect();
    used.sort_unstable();
    used.dedup();
    used
}

/// Where what machine `machine` runs (`there`, its [`identity`]) and what this pipeline puts
/// there (`here`) differ: their first lines that differ.
fn differs(machine: &str, there: &str, here: &str) -> String {
    let (mut a, mut b) = (there.lines(), here.lines());
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x == y => continue,
            (x, y) => {
                let said = |l: Option<&str>| l.map_or("nothing".into(), |l| format!("`{}`", l.trim()));
                return format!(
                    "machine `{machine}` runs other than this pipeline puts there: it has {} where this pipeline has {}",
                    said(x),
                    said(y)
                );
            }
        }
    }
}

/// The caller's end of the connection to a far machine, shared by the far runs of it in every
/// pipeline holding it: one shot of the far side per run of the pipeline running.
pub(crate) struct Session {
    at: At,
    /// What the far side runs over it ([`identity`]).
    identity: String,
    /// Held by whoever only looks whether it goes on ([`Session::look`]), before `state`: one
    /// looking is no shot, and is waited for.
    looks: Mutex<()>,
    state: Mutex<State>,
}

/// A far machine and its address, as messages say them.
struct At {
    machine: String,
    address: SocketAddr,
    /// How many seconds each answer is waited for, as the pipeline connecting last says; 0: without
    /// limit ([`crate::Options::machine_wait`]).
    wait: AtomicU32,
}

impl std::fmt::Display for At {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "machine `{}` at {}", self.machine, self.address)
    }
}

impl At {
    /// It is lost, for `why`.
    fn lost(&self, why: String) -> Lost {
        Lost { machine: self.machine.clone(), address: self.address.to_string(), why, fallback: None }
    }

    /// It is lost by `e`: an answer waited for in vain, or as `said` says it.
    fn lost_by(&self, e: &io::Error, said: impl FnOnce(&io::Error) -> String) -> Lost {
        let timed_out = matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut);
        self.lost(match self.waits() {
            Some(wait) if timed_out => format!("did not answer within {} s", wait.as_secs()),
            _ => said(e),
        })
    }

    /// How long each answer is waited for, where there is a limit.
    fn waits(&self) -> Option<Duration> {
        Some(self.wait.load(Ordering::Relaxed)).filter(|w| *w > 0).map(|w| Duration::from_secs(w.into()))
    }
}

/// What is said of a connection that failed by `e`.
fn failed(e: &io::Error) -> String {
    format!("the connection failed ({e}): the far side ended or is cut off")
}

/// What a far side gives in a shot: its outputs, and what stands wrong in what its node instances
/// were given ([`CompiledPipeline::warned`]); how long from now one of them asked to be called,
/// whether all that may ask wait for that, and whether one is to hear something of its own yet
/// ([`CompiledPipeline::own_waits`]).
type Shown = (Vec<crate::compile::Output>, Vec<(String, String)>, (Option<Duration>, bool, bool));

/// How a value given a far side's input node is news to it.
#[derive(Clone, Copy)]
pub(crate) enum Given {
    /// It holds the last one: another than that.
    Whole,
    /// Changes, held for one run: any, as the same change given again is another; none is none.
    Changes,
    /// What is said of an edge's values ([`crate::asking`]), of a type of changes: another than the
    /// last said; nothing said leaves that as it is.
    News,
}

struct State {
    /// The connection; why there is none, once it failed.
    stream: Result<TcpStream, Lost>,
    /// Whether the pipeline there failed: it runs nothing any more.
    failed: bool,
    /// What it runs as.
    holds: Told,
    /// The input nodes there filling state that started over, not yet asked
    /// ([`Session::restarted`]).
    restarted: Vec<String>,
    /// The words last given to each input node there, and how a value given it is news.
    given: HashMap<String, (Vec<u32>, Given)>,
    /// The run it gave last is left: the next goes on with it ([`Session::left`]).
    left: bool,
    /// The outputs it gave last: one it gives again crosses no more.
    got: worker::Crossed,
    /// What it was told the views request of the system.
    told: Vec<Knob>,
}

/// The connections to far machines some pipeline holds: per machine and what it runs
/// ([`identity`]), the connection.
type Open = Vec<((String, String), std::sync::Weak<Session>)>;
static OPEN: Mutex<Open> = Mutex::new(vec![]);

impl Session {
    /// The connection to far machine `machine` running `identity` (that of section `section`
    /// of its [`cut`], of this pipeline): one a pipeline holds already where there is one that
    /// goes on ([`Session::lives`]), told nothing yet
    /// ([`Session::tell`]), else [`Session::open`], told `told`. From now on each answer is waited
    /// for `wait` seconds.
    fn of(machine: &str, section: usize, identity: &str, told: &Told, wait: u32) -> Result<Arc<Session>, Fault> {
        let shared = |s: Arc<Session>| {
            s.at.wait.store(wait, Ordering::Relaxed);
            s
        };
        let key = (machine.to_string(), identity.to_string());
        let open = || OPEN.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(s) = Session::held(&mut open(), &key) {
            return Ok(shared(s));
        }
        // Waited for with nothing locked: a machine that does not answer holds up only what
        // names it.
        let made = Arc::new(Session::open(machine, section, identity, told, wait)?);
        let mut open = open();
        // Another pipeline may have connected meanwhile: one connection is shared by all.
        if let Some(s) = Session::held(&mut open, &key) {
            return Ok(shared(s));
        }
        open.push((key, Arc::downgrade(&made)));
        Ok(made)
    }

    /// A pipeline runs over it from now on: it is the one [`Session::of`] finds.
    pub(crate) fn runs(self: &Arc<Session>) {
        let key = (self.at.machine.clone(), self.identity.clone());
        let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
        if !open.iter().any(|(_, s)| std::ptr::eq(s.as_ptr(), &**self)) {
            open.retain(|(k, _)| *k != key);
            open.push((key, Arc::downgrade(self)));
        }
    }

    /// The one of `key` in `open`, where a pipeline holds it and it goes on. Those that do not are
    /// taken out, each said with its machine.
    fn held(open: &mut Open, key: &(String, String)) -> Option<Arc<Session>> {
        open.retain(|(_, s)| s.upgrade().is_some_and(|s| {
            let ended = s.ended();
            if let Some(why) = ended {
                eprintln!("{}: {why}: what is compiled from now on connects anew", s.at);
            }
            ended.is_none()
        }));
        open.iter().find(|(k, _)| k == key).and_then(|(_, s)| s.upgrade())
    }

    /// `seen` of its state as it is now, without waiting for the far side: none in the middle of a
    /// shot. Another looking is waited for: a run that took it for a shot would go on not knowing
    /// that the connection ended.
    fn look<T>(&self, seen: impl FnOnce(&mut State) -> T) -> Option<T> {
        // Let go of after the state.
        let _alone = self.looks.lock().unwrap_or_else(PoisonError::into_inner);
        let mut state = match self.state.try_lock() {
            Ok(state) => state,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        Some(seen(&mut state))
    }

    /// Why no pipeline compiled from now on is given it, if so, as far as this side can tell
    /// without asking the far one or waiting: one in the middle of a shot is not known to have
    /// ended.
    fn ended(&self) -> Option<&'static str> {
        self.look(|state| match state.lives(&self.at) {
            false => Some("the connection is lost"),
            true => state.failed.then_some("the pipeline there failed"),
        })?
    }

    /// Why the connection is lost, where it is as far as [`Session::ended`] can tell.
    fn lost(&self) -> Option<Lost> {
        self.look(|state| {
            state.lives(&self.at);
            state.stream.as_ref().err().cloned()
        })?
    }

    /// Connects to far machine `machine`, as the run says where it is, shows it the key, names
    /// the section of its node instances it is to run, tells it `told`, and checks it runs what
    /// this pipeline puts there (`identity`).
    fn open(machine: &str, section: usize, identity: &str, told: &Told, wait: u32) -> Result<Session, Fault> {
        let Some(reach) = reached(machine) else {
            return Err(Fault::Refused(format!("the run says nowhere where machine `{machine}` is")));
        };
        let at = At { machine: machine.into(), address: reach.address, wait: AtomicU32::new(wait) };
        let lost = |e: io::Error| at.lost_by(&e, io::Error::to_string);
        let wrong = |e: io::Error| Fault::Refused(format!("{at}: {e}"));
        let connected = at.waits().map_or_else(|| TcpStream::connect(at.address), |w| TcpStream::connect_timeout(&at.address, w));
        let mut stream = connected.map_err(lost)?;
        stream.set_nodelay(true).and_then(|()| bounded(&stream, &at)).map_err(lost)?;
        // What it says to `message`: whether it takes it, and its words.
        let mut said = |message: Out| -> Result<(bool, String), Fault> {
            let answer = message.send(&mut stream).and_then(|()| In::receive(&mut stream));
            let mut m = answer.map_err(|e| at.lost_by(&e, |e| format!("refused the connection: {e}")))?;
            Ok((m.u32().map_err(wrong)? != 0, m.str().map_err(wrong)?))
        };
        let mut taken = |message: Out| match said(message)? {
            (true, said) => Ok(said),
            (false, why) => Err(Fault::Refused(format!("{at} refused the connection: {why}"))),
        };
        taken(Out::new().bytes(&reach.key.0))?;
        let runs = taken(told.put(Out::new().str(machine).u64(section as u64)))?;
        if runs != identity {
            return Err(Fault::Refused(format!("{at}: {}", differs(machine, &runs, identity))));
        }
        let holds = told.clone();
        let state = State { stream: Ok(stream), failed: false, holds, restarted: vec![], given: HashMap::new(), left: false, got: Default::default(), told: vec![] };
        Ok(Session { at, identity: identity.into(), looks: Mutex::new(()), state: Mutex::new(state) })
    }

    /// The machine and its address, as messages say them.
    fn at(&self) -> String {
        self.at.to_string()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Has the far side run as `told` from now on, taking over what it runs, where it runs as
    /// told otherwise or values entering it are made otherwise from now on (`otherwise`, by the
    /// input nodes they are there: what is made of them starts over). Refused in its words, what
    /// it runs unchanged.
    fn tell(&self, told: &Told, otherwise: &[String]) -> Result<(), Fault> {
        self.state().tell(&self.at, told, otherwise)
    }

    /// Sets knob `knob` of node instance `instance` there to `value`, answered at once: no run is
    /// made for it. Refused in the far side's words.
    fn set_knob(&self, instance: &str, knob: &str, value: f64) -> Result<(), String> {
        let change = Out::new().u32(worker::KNOB).str(instance).str(knob).f64(value);
        self.state().begin(&self.at, change).map_err(|f| f.to_string())
    }

    /// Has node instance `instance` there start over ([`CompiledPipeline::start_over`]), answered
    /// at once: no run is made for it. Refused in the far side's words.
    fn start_over(&self, instance: &str) -> Result<(), String> {
        let change = Out::new().u32(worker::OVER).str(instance);
        self.state().begin(&self.at, change).map_err(|f| f.to_string())
    }

    /// The input nodes `came` there are given their first value next, and `others` what is made
    /// otherwise with it ([`CompiledPipeline::first_entered`]), answered at once: no run is made for
    /// it. Refused in the far side's words.
    fn first_came(&self, came: &[String], others: &[String]) -> Result<(), String> {
        let names = |m: Out, all: &[String]| all.iter().fold(m.u64(all.len() as u64), |m, name| m.str(name));
        let change = names(names(Out::new().u32(worker::FIRST), came), others);
        self.state().begin(&self.at, change).map_err(|f| f.to_string())
    }

    /// Has the pipeline there restart, given nothing yet ([`CompiledPipeline::restart_unfed`]):
    /// stopped by an error, it runs again. Refused in the far side's words.
    fn begin_anew(&self) -> Result<(), String> {
        let mut state = self.state();
        state.change(&self.at, Out::new().u32(worker::AFRESH)).map_err(|f| f.to_string())?;
        // What crossed last is kept at both ends, and said again as it was only where it is.
        let State { stream: _, failed, holds: _, restarted, given, left, got: _, told } = &mut *state;
        (*failed, *left) = (false, false);
        (*restarted, *given, *told) = (vec![], HashMap::new(), vec![]);
        Ok(())
    }

    /// The run here that its last shot was for is left: the far side leaves the one it made for it,
    /// and the next shot goes on with that ([`CompiledPipeline::leave_given`]). Of the values given
    /// it since, one it was given in that run is no news, changes neither; `once` names the input
    /// nodes there whose changes nothing here gives again, so that what begins again there takes
    /// them too. A connection lost by it is found so by whatever asks next.
    fn left(&self, once: &[&str]) {
        let mut state = self.state();
        let message = once.iter().fold(Out::new().u32(worker::LEFT).u64(once.len() as u64), |m, name| m.str(name));
        state.left = state.change(&self.at, message).is_ok();
    }

    /// What reads it here begins over: the next shot gives again all that is made there by node
    /// instances told so ([`CompiledPipeline::tell_next`]). A connection lost by it is found so by
    /// that shot.
    fn tell_next(&self) {
        _ = self.state().change(&self.at, Out::new().u32(worker::ANEW));
    }

    /// The changes the next shot gives at the input nodes `names` there were given before
    /// ([`CompiledPipeline::takes_told`]); a connection lost as in [`Session::tell_next`].
    fn gives_again(&self, names: &[&str]) {
        let message = names.iter().fold(Out::new().u32(worker::AGAIN).u64(names.len() as u64), |m, name| m.str(name));
        _ = self.state().change(&self.at, message);
    }

    /// The input nodes there filling state that started over since this was last asked
    /// ([`CompiledPipeline::restarted`]). Asking takes them.
    fn restarted(&self) -> Vec<String> {
        std::mem::take(&mut self.state().restarted)
    }

    /// One shot asked of the far side, running as `told`: given of `values` those that are news to
    /// it ([`Given`]), told what of `knobs` it was not told before.
    fn run(&self, told: &Told, values: Vec<(InputValue, Given)>, knobs: Vec<Knob>) -> Result<Shown, Fault> {
        let at = &self.at;
        let mut state = self.state();
        state.tell(at, told, &[])?;
        let news: Vec<Knob> = knobs.iter().filter(|k| !state.told.contains(k)).cloned().collect();
        let left = std::mem::take(&mut state.left);
        let other = |((name, _, words), given): &(InputValue, Given)| {
            let other = state.given.get(name).is_none_or(|g| g.0 != *words);
            match given {
                Given::Whole => other,
                Given::Changes => other || !left && !words.is_empty(),
                Given::News => other && !words.is_empty(),
            }
        };
        let (values, how): (Vec<InputValue>, Vec<Given>) = values.into_iter().filter(other).unzip();
        let mut got = std::mem::take(&mut state.got);
        let shot = state.asking(at, |stream| shoot(stream, &news, &values, &mut got));
        state.got = got;
        let shot = shot?;
        let failed = |f: Failure| Fault::Refused(format!("{at}: {}: {}", f.at, f.reason));
        let shot = shot.and_then(|shot| {
            let refused = (!shot.refused.is_empty()).then(|| Failure::new("what it is given", shot.refused.join("; ")));
            Ok(((shot.outputs?, shot.warned, (shot.due, shot.awaits, shot.own_waits)), shot.restarted, refused))
        });
        // A value refused is no failure of the pipeline there.
        state.failed |= shot.is_err();
        let (outputs, restarted, refused) = shot.map_err(failed)?;
        refused.map_or(Ok(()), |f| Err(failed(f)))?;
        state.told = knobs;
        state.given.extend(values.into_iter().zip(how).map(|((name, _, words), how)| (name, (words, how))));
        if !restarted.is_empty() {
            state.says_again();
        }
        state.restart(restarted);
        Ok(outputs)
    }
}

impl State {
    /// `talk` on the connection to the far side, `at`; broken, there is none from then on.
    fn asking<T>(&mut self, at: &At, talk: impl FnOnce(&mut TcpStream) -> io::Result<T>) -> Result<T, Lost> {
        let stream = self.stream.as_mut().map_err(|lost| lost.clone())?;
        bounded(stream, at).and_then(|()| talk(stream)).map_err(|e| self.lost(at, &e))
    }

    /// There is no connection to the far side, `at`, from now on, by `e`: what is said of it.
    fn lost(&mut self, at: &At, e: &io::Error) -> Lost {
        let lost = at.lost_by(e, failed);
        self.stream = Err(lost.clone());
        lost
    }

    /// Whether the connection goes on. The far side speaks only when asked, so between two askings
    /// there is nothing to read of a connection that goes on; one that ended reads as its end.
    fn lives(&mut self, at: &At) -> bool {
        let Ok(stream) = &self.stream else { return false };
        let read = stream.set_nonblocking(true).and_then(|()| stream.peek(&mut [0]));
        let why = match (read, stream.set_nonblocking(false)) {
            (Err(e), Ok(())) if e.kind() == io::ErrorKind::WouldBlock => return true,
            (Ok(0), _) => io::Error::other("closed there"),
            (Ok(_), _) => io::Error::other("it spoke unasked"),
            (Err(e), _) => e,
        };
        self.lost(at, &why);
        false
    }

    /// `change` asked of the far side's pipeline, between two of its runs, which may start state
    /// over ([`changed`]); refused in its words.
    fn change(&mut self, at: &At, change: Out) -> Result<(), Fault> {
        let (answer, failed) = self.asking(at, |stream| {
            change.send(stream)?;
            let mut m = In::receive(stream)?;
            Ok(match m.u32()? {
                1 => (Ok(worker::list(&mut m, In::str)?), false),
                refused => (Err(m.str()?), refused == 2),
            })
        })?;
        self.failed |= failed;
        self.restart(answer.map_err(|e| Fault::Refused(format!("{at}: {e}")))?);
        Ok(())
    }

    /// [`State::change`] by which a node instance there may begin again.
    fn begin(&mut self, at: &At, change: Out) -> Result<(), Fault> {
        self.change(at, change)?;
        self.says_again();
        Ok(())
    }

    /// A node instance there may have started over: what was said to it is said to the new one too,
    /// though it stands still.
    fn says_again(&mut self) {
        self.given.retain(|name, _| !run::is_heard(name));
    }

    fn restart(&mut self, inputs: Vec<String>) {
        for i in inputs {
            if !self.restarted.contains(&i) {
                self.restarted.push(i);
            }
        }
    }

    /// [`Session::tell`]. An input node there may hold no value of the parts it now holds, so
    /// each is given its value again; not changes, which it holds for one run, made and held as
    /// they were.
    fn tell(&mut self, at: &At, told: &Told, otherwise: &[String]) -> Result<(), Fault> {
        if self.holds.alike(told) && otherwise.is_empty() {
            return Ok(());
        }
        let message = told.put(Out::new().u32(worker::TOLD)).u64(otherwise.len() as u64);
        self.begin(at, otherwise.iter().fold(message, |m, name| m.str(name)))?;
        let was = std::mem::replace(&mut self.holds, told.clone());
        let as_it_was = |name: &String| !otherwise.contains(name) && was.holds_alike(told, name);
        self.given.retain(|name, (_, how)| matches!(how, Given::Changes) && as_it_was(name));
        Ok(())
    }
}

/// Each answer on `stream`, the connection to `at`, and each message sent, waited for as long as is
/// asked ([`At::waits`]).
fn bounded(stream: &TcpStream, at: &At) -> io::Result<()> {
    let wait = at.waits();
    stream.set_read_timeout(wait).and_then(|()| stream.set_write_timeout(wait))
}

/// The far side's answer to a change of its pipeline ([`State::change`]): the input nodes filling
/// state it started over, or why it is refused (0) or fails the pipeline (2).
fn changed(renderer: &RendererThread, change: impl FnOnce(&mut CompiledPipeline) -> Result<(), String> + Send + 'static) -> Out {
    let out = renderer.ask(move |p| Ok((change(p).map(|()| p.restarted()), p.failure().is_some()))).wait();
    let said = |f: Failure| format!("{}: {}", f.at, f.reason);
    let (out, failed) = out.map_or_else(|f| (Err(said(f)), true), |out| out.unwrap_or_else(|e| (Err(e), false)));
    match out {
        Ok(restarted) => restarted.iter().fold(Out::new().u32(1).u64(restarted.len() as u64), |m, i| m.str(i)),
        Err(e) => Out::new().u32(if failed { 2 } else { 0 }).str(&e),
    }
}

/// One shot asked of a far side, `knobs` and `values` set first: its shot, saying those it
/// refuses, or its failure; the outputs it gave last are `got`, those it gives now from then on.
fn shoot(stream: &mut TcpStream, knobs: &[Knob], values: &[InputValue], got: &mut worker::Crossed) -> io::Result<Result<Shot, Failure>> {
    worker::asking(knobs, values, true, &[]).send(stream)?;
    // What it set first, then the shot.
    let mut set = In::receive(stream)?;
    if set.u32()? != 0 {
        worker::knobs_in(&mut set)?;
        worker::list(&mut set, In::u32)?;
    }
    let mut m = In::receive(stream)?;
    worker::answered(&mut m, Some(got))
}

/// Serves as far machine for callers of the same pipeline: listens on `address` (127.0.0.1 and a
/// port the system takes, where `None`), says on the standard output where it listens (the
/// address alone), and serves each caller showing `key` on a thread of its own: its compiled
/// pipeline is the pipeline `build` builds, as the machine the caller names runs it ([`cut`]),
/// compiled by
/// `compile`. An error only if it cannot listen or build.
pub fn serve<E: Into<Unmade>>(
    address: Option<SocketAddr>,
    key: Key,
    build: impl Fn() -> Result<Assembled, String> + Send + Sync + 'static,
    compile: impl Fn(&Assembled) -> Result<CompiledPipeline, E> + Send + Sync + 'static,
) -> Result<(), String> {
    let address = address.unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 0)));
    let listener = TcpListener::bind(address).map_err(|e| format!("cannot listen on {address}: {e}"))?;
    let at = listener.local_addr().map_err(|e| format!("cannot listen on {address}: {e}"))?;
    let built = Arc::new(build()?);
    let unknown = underived(&built.pipeline, &built.library);
    if !unknown.is_empty() {
        return Err(unknown.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"));
    }
    println!("far machine listening on {at}");
    let compile = Arc::new(compile);
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let (key, built, compile) = (key.clone(), built.clone(), compile.clone());
        let _ = std::thread::Builder::new().name("far caller".into()).spawn(move || {
            caller(stream, &key, built, move |a| compile(a).map_err(Into::into));
        });
    }
    Ok(())
}

/// One caller: its key checked, reading no more than [`KEY_MOST`] bytes before; told what this
/// side runs as the section it names of the machine it names ([`cut`], [`identity`]); then served that as it tells of
/// the values crossing ([`Told`]), at first and as told anew.
fn caller(
    mut stream: TcpStream,
    key: &Key,
    built: Arc<Assembled>,
    compile: impl Fn(&Assembled) -> Result<CompiledPipeline, Unmade> + Send + 'static,
) {
    let _ = stream.set_nodelay(true);
    let shown = shown_key(&mut stream);
    if !shown.as_deref().is_some_and(|s| key.is(s)) {
        let _ = Out::new().u32(0).str("the key shown is not the one it was started with").send(&mut stream);
        return;
    }
    if Out::new().u32(1).str("").send(&mut stream).is_err() {
        return;
    }
    let asking = |m: &mut In| -> io::Result<(String, usize, Told)> { Ok((m.str()?, m.u64()? as usize, Told::take(m)?)) };
    let Ok((machine, section, told)) = In::receive(&mut stream).and_then(|mut m| asking(&mut m)) else {
        return;
    };
    let cuts = cut(&built.pipeline, &built.library, &machine).and_then(|mut cuts| match section < cuts.len() {
        true => Ok(cuts.swap_remove(section)),
        false => Err(format!("the pipeline has no section {} on machine `{machine}`: it has {}", section + 1, cuts.len())),
    });
    let mut pipeline = match cuts {
        Ok(pipeline) => pipeline,
        Err(e) => {
            let _ = Out::new().u32(0).str(&e).send(&mut stream);
            return;
        }
    };
    let ran = identity(&pipeline, &built.library);
    let untold = pipeline.clone();
    told.tell(&mut pipeline);
    if Out::new().u32(1).str(&ran).send(&mut stream).is_err() {
        return;
    }
    let made = move |_: &str| -> Result<CompiledPipeline, Unmade> {
        compile(&Assembled { own: built.own.clone(), ..Assembled::of(pipeline.clone(), built.library.clone()) })
    };
    let more = move |kind: u32, m: &mut In, renderer: &RendererThread| match kind {
        worker::TOLD => {
            let (told, otherwise) = (Told::take(m).ok()?, worker::list(m, In::str).ok()?);
            let mut pipeline = untold.clone();
            told.tell(&mut pipeline);
            Some(changed(renderer, move |p| p.told_anew(&pipeline, otherwise)))
        }
        worker::KNOB => {
            let (instance, knob, value) = (m.str().ok()?, m.str().ok()?, m.f64().ok()?);
            Some(changed(renderer, move |p| p.set_knob(&instance, &knob, value)))
        }
        worker::FIRST => {
            let (came, others) = (worker::list(m, In::str).ok()?, worker::list(m, In::str).ok()?);
            Some(changed(renderer, move |p| p.first_entered(&came, &others)))
        }
        worker::AFRESH => Some(changed(renderer, CompiledPipeline::restart_unfed)),
        worker::OVER => {
            let instance = m.str().ok()?;
            Some(changed(renderer, move |p| p.start_over(&instance)))
        }
        worker::AGAIN => {
            let names = worker::list(m, In::str).ok()?;
            Some(changed(renderer, move |p| {
                p.takes_told(&names);
                Ok(())
            }))
        }
        worker::ANEW => Some(changed(renderer, |p| {
            p.tell_next();
            Ok(())
        })),
        worker::LEFT => {
            let once = worker::list(m, In::str).ok()?;
            Some(changed(renderer, move |p| {
                p.leave_given(once);
                Ok(())
            }))
        }
        _ => None,
    };
    worker::answer(stream, worker::Asker::OtherMachine, (&worker::Built::default(), None), machine, made, more);
}

/// The key a caller's first message shows: its length read, and the rest only where it ends
/// within [`KEY_MOST`] bytes; `None` where it does not, or is no key's message.
fn shown_key(stream: &mut TcpStream) -> Option<Vec<u8>> {
    let mut len = [0; 8];
    stream.read_exact(&mut len).ok()?;
    let n = u64::from_le_bytes(len);
    if n > KEY_MOST - 8 {
        return None;
    }
    let mut message = len.to_vec();
    stream.take(n).read_to_end(&mut message).ok()?;
    In::receive(&mut &message[..]).ok()?.bytes().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A connection that ended is found lost by one looking while another looks at it: a look is no
    /// shot, which alone is not waited for.
    #[test]
    fn one_looking_hides_no_loss_from_another() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let stream = TcpStream::connect(address).unwrap();
        drop(listener.accept().unwrap());
        // Its end is there: read, not taken.
        assert_eq!(stream.peek(&mut [0]).unwrap(), 0);
        let at = At { machine: "looked".into(), address, wait: AtomicU32::new(0) };
        let state = State { stream: Ok(stream), failed: false, holds: Told::default(), restarted: vec![], given: HashMap::new(), left: false, got: Default::default(), told: vec![] };
        let session = Session { at, identity: String::new(), looks: Mutex::new(()), state: Mutex::new(state) };
        std::thread::scope(|threads| {
            let (session, (say, said)) = (&session, std::sync::mpsc::channel());
            let early = session.look(|_| {
                threads.spawn(move || say.send(session.lost().is_some()));
                // Answered while this one still looks, it could not have known.
                said.recv_timeout(Duration::from_millis(200))
            });
            let found = early.expect("no shot is under way").or_else(|_| said.recv());
            assert!(found.unwrap(), "the loss was hidden by one looking");
        });
        // In the middle of a shot it is not waited for, and not known.
        let shot = session.state();
        assert!(session.lost().is_none());
        drop(shot);
        assert!(session.lost().is_some());
    }
}
