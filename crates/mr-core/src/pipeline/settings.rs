//! Named settings: values a pipeline's code is given by name wherever it is named (a command line,
//! a worker, a host's pipeline's code, a test, the editor's open), applied to the pipeline it built
//! before it is compiled. A pipeline's own knob is given to it as it builds
//! ([`Pipeline::given`](super::Pipeline::given)), and changes what it builds; no other setting
//! changes the pipeline: the node instances, their types and the edges stay, and it chooses what
//! each holds.
//!
//! - `KNOB=VALUE`: a knob the pipeline states of its own
//!   ([`Pipeline::knob`](super::Pipeline::knob)), a number or the name of one of its modes, within
//!   its range. `KNOB?=VALUE` sets it where the pipeline states it, and else nothing: a pipeline
//!   may state one only where another has some value.
//! - `INSTANCE=NODE`: the node the node instance runs, one of its node type's. The knobs the
//!   pipeline wrote belong to the node it wrote them for: those the chosen one does not
//!   declare fall away.
//! - `INSTANCE.place=UNIT`: the unit it runs on: one of the pipeline's units by name, else a unit
//!   added on the device slot of that name that some API of the library reaches, named after it
//!   (as a unit given no name is).
//! - `INSTANCE.KNOB=VALUE`: a knob of the node instance, its node's or one the system gives it
//!   ([`Library::node_knobs`]), a number or the name of one of its modes.
//! - `INPUT.FIELD=VALUE`: a field of an input node, a number.
//!
//! `place` names a node instance's unit, never a knob: a node declaring a knob `place` cannot have
//! it set by name, and setting `INSTANCE.place` of a node instance running one is refused, saying
//! so. An input node has no unit: `INPUT.place` is its field. A name without a dot that is no node
//! instance but an output of the pipeline is no setting (the output's connection, `OUTPUT=SINK`),
//! and one naming both is refused. An input node another feeds (a world, by its settings) is left
//! to that one.
//!
//! Their order does not matter but among those of one key: the nodes are chosen first, then
//! the rest is set, so a knob a setting names is one of the chosen node's, else refused by
//! name, whichever is said first.
//!
//! ```
//! use mr_core::pipeline::{Settings, Pipeline};
//!
//! mr_core::parts! { Some { Camera = "some_camera" } }
//! mr_core::roles! { in { pose } }
//!
//! # fn main() {
//! let s = Pipeline::default();
//! let view = s.input("some category").named("view").field("w", 4);
//! s.add(Some::Camera).named("cam").read(In::pose, view);
//! let mut pipeline = s.built().unwrap();
//! let set = Settings::parse(["view.w=8", "--not-a-setting", "320x200"]).unwrap();
//! set.apply(&mut pipeline, &mr_core::Library::new(vec![], vec![], vec![]), &[]).unwrap();
//! assert_eq!(pipeline.inputs[0].fields, [("w".to_string(), 8.0)]);
//! # }
//! ```
use super::PipelineKnobs;
use crate::{BuiltPipeline, KnobDecl, Library, UnitSpec, model::knob_value};

/// The key of a node instance's unit: `INSTANCE.place=UNIT`.
pub const PLACE: &str = "place";

/// One setting: the object it names, the key after its dot (none: a node instance's node), its
/// value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    /// The node instance or input node named.
    pub name: String,
    /// What of it is set: `None` its node, else a knob, a field or [`PLACE`].
    pub key: Option<String>,
    /// The value, as written.
    pub value: String,
    /// Written `?=`: of a knob of the pipeline's own, nothing is set where it does not state it.
    pub if_stated: bool,
}

impl std::fmt::Display for Said {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let is = if self.if_stated { "?=" } else { "=" };
        match &self.key {
            Some(key) => write!(f, "{}.{key}{is}{}", self.name, self.value),
            None => write!(f, "{}{is}{}", self.name, self.value),
        }
    }
}

/// Settings in the order said; a later one of the same key wins.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings(pub Vec<Said>);

impl Settings {
    /// The settings among `words`: each `NAME=VALUE` or `NAME.KEY=VALUE` not starting with
    /// `--`; other words are not settings and are left out. Refused where a name or a key is
    /// empty.
    pub fn parse<'a>(words: impl IntoIterator<Item = &'a str>) -> Result<Settings, String> {
        let mut all = vec![];
        for w in words.into_iter().filter(|w| !w.starts_with("--")) {
            let Some((named, value)) = w.split_once('=') else { continue };
            let (named, if_stated) = named.strip_suffix('?').map_or((named, false), |n| (n, true));
            let (name, key) = match named.split_once('.') {
                Some((n, k)) => (n, Some(k)),
                None => (named, None),
            };
            if name.is_empty() || key.is_some_and(str::is_empty) {
                return Err(format!("`{w}` is not INSTANCE=NODE or NAME.KEY=VALUE"));
            }
            if if_stated && key.is_some() {
                return Err(format!("`{w}`: `?=` is of a knob of the pipeline's own, `KNOB?=VALUE`"));
            }
            all.push(Said { name: name.into(), key: key.map(String::from), value: value.into(), if_stated });
        }
        Ok(Settings(all))
    }

    /// The settings this process's command line gives.
    pub fn given() -> Result<Settings, String> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        Settings::parse(args.iter().map(String::as_str))
    }

    /// Whether none is said.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The words saying them, as [`Settings::parse`] takes them.
    pub fn words(&self) -> Vec<String> {
        self.0.iter().map(Said::to_string).collect()
    }

    /// Those naming `name`, each its key and value: what another feeding that input node reads.
    pub fn of<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        self.0.iter().filter(move |s| s.name == name).filter_map(|s| Some((s.key.as_deref()?, s.value.as_str())))
    }

    /// Sets the pipeline's own knob `knob` to `value` (`None`: to its default) where the pipeline
    /// states it (`?=`), over what they said of it.
    pub fn set_own(&mut self, knob: &str, value: Option<f64>) {
        self.0.retain(|s| s.key.is_some() || s.name != knob);
        self.0.extend(value.map(|v| Said { name: knob.into(), key: None, value: v.to_string(), if_stated: true }));
    }

    /// The settings a pipeline's code builds a pipeline of the own knobs `knobs` by.
    pub fn building(knobs: &PipelineKnobs) -> Settings {
        let mut all = Settings::default();
        knobs.0.iter().for_each(|k| all.set_own(k.decl.name, Some(k.value)));
        all
    }

    /// What they give the pipeline's own knob `decl` ([`KnobDecl::taken`]), if they say it.
    pub fn own(&self, decl: &KnobDecl) -> Option<Result<f64, String>> {
        let said = self.0.iter().rev().find(|s| s.key.is_none() && s.name == decl.name)?;
        let value = knob_value(std::slice::from_ref(decl), decl.name, &said.value).and_then(|v| decl.taken(v));
        Some(value.map_err(|e| format!("`{said}`: {e}")))
    }

    /// Applies them to `pipeline`, a pipeline built with `lib` (with the pipeline's own
    /// nodes), the input nodes `others` feed left to those: the nodes first, then the
    /// rest. Refused at the first one naming what the pipeline or the library has not, saying
    /// what there is; `pipeline` is then partly set.
    pub fn apply(&self, pipeline: &mut BuiltPipeline, lib: &Library, others: &[&str]) -> Result<(), String> {
        let (chosen, rest): (Vec<&Said>, Vec<&Said>) = self.0.iter().partition(|s| s.key.is_none());
        let mut all = chosen.into_iter().chain(rest);
        all.try_for_each(|s| one(s, pipeline, lib, others).map_err(|e| format!("`{s}`: {e}")))
    }
}

/// `names` joined for a message.
pub(super) fn listed<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let all: Vec<&str> = names.into_iter().collect();
    if all.is_empty() { "none".into() } else { all.join(", ") }
}

fn one(s: &Said, g: &mut BuiltPipeline, lib: &Library, others: &[&str]) -> Result<(), String> {
    if others.contains(&s.name.as_str()) {
        return Ok(());
    }
    if let Some(own) = g.knobs.named(&s.name).filter(|_| s.key.is_none()) {
        // Given as it was built.
        return match knob_value(&[own.decl], own.decl.name, &s.value).and_then(|v| own.decl.taken(v))? == own.value {
            true => Ok(()),
            false => Err(format!("a knob of the pipeline's own, which built this pipeline with {}: another value builds another", own.value)),
        };
    }
    if s.if_stated {
        return Ok(());
    }
    let is_output = g.outputs.iter().any(|(o, _)| *o == s.name);
    if let Some(i) = g.inputs.iter_mut().find(|i| i.name == s.name) {
        let Some(key) = &s.key else {
            return Err(format!("`{}` is an input node, which runs no node", s.name));
        };
        let v: f64 = s.value.parse().map_err(|_| format!("a field's value is a number, not `{}`", s.value))?;
        i.fields.retain(|(f, _)| f != key);
        i.fields.push((key.clone(), v));
        return Ok(());
    }
    let Some(at) = g.instances.iter().position(|n| n.id == s.name) else {
        if s.key.is_none() && is_output {
            return Ok(());
        }
        let instances = g.instances.iter().map(|n| n.id.as_str()).chain(g.inputs.iter().map(|i| i.name.as_str()));
        let own = if s.key.is_none() && !g.knobs.0.is_empty() { format!("; knobs of the pipeline's own: {}", g.knobs.listed()) } else { String::new() };
        return Err(format!("no node instance or input node `{}` (there are: {}{own})", s.name, listed(instances)));
    };
    let running = g.instances[at].node.clone();
    let decl = crate::split::node_of(g, lib, &s.name);
    match s.key.as_deref() {
        None if is_output => Err(format!("`{}` names a node instance and an output", s.name)),
        None => {
            let made = lib.made();
            let type_of = |c: &str| made.part(c).and_then(|p| made.type_name(p));
            let Some(chosen) = made.part(&s.value) else {
                let all = made.parts.iter().map(|p| p.name);
                return Err(format!("no node `{}` (there are: {})", s.value, listed(all)));
            };
            let ty = type_of(&running);
            if ty.is_none() || made.type_name(chosen) != ty {
                let theirs = ty.map_or(vec![], |t| made.of_type(t).map(|p| p.name).collect());
                let ty = ty.map_or("no node type".to_string(), |t| format!("node type `{t}`"));
                let other = made.type_name(chosen).map_or("no node type".to_string(), |t| format!("node type `{t}`"));
                return Err(format!(
                    "`{}` is of {other}, the node instance of {ty}: a node of another type is another pipeline (those of its type: {})",
                    s.value,
                    listed(theirs)
                ));
            }
            let declared = lib.node(&s.value).map_or(vec![], |c| lib.node_knobs(&c));
            g.instances[at].knobs.retain(|(k, _)| declared.iter().any(|d| d.name == k.as_str()));
            g.instances[at].node = s.value.clone();
            Ok(())
        }
        Some(PLACE) => {
            if decl.as_ref().is_some_and(|c| c.knobs.iter().any(|k| k.name == PLACE)) {
                return Err(format!("`{PLACE}` names the node instance's unit, and `{running}` declares a knob `{PLACE}`, which cannot be set by name"));
            }
            if !g.topology.units.iter().any(|u| u.name == s.value) {
                let mut slots: Vec<&str> = vec![];
                for r in lib.apis().iter().flat_map(|(_, a)| (a.reaches)()) {
                    if !slots.contains(&r.device) {
                        slots.push(r.device);
                    }
                }
                if !slots.contains(&s.value.as_str()) {
                    let units = g.topology.units.iter().map(|u| u.name.as_str());
                    return Err(format!(
                        "no unit `{}` (units: {}; device slots: {})",
                        s.value,
                        listed(units),
                        listed(slots.iter().copied())
                    ));
                }
                let unit = UnitSpec { name: s.value.clone(), devices: vec![s.value.clone()], ..UnitSpec::default() };
                g.topology.units.push(unit);
            }
            g.instances[at].unit = Some(s.value.clone());
            Ok(())
        }
        Some(knob) => {
            let declared = decl.as_ref().map(|c| lib.node_knobs(c));
            if let Some(knobs) = declared.as_ref().filter(|d| !d.iter().any(|k| k.name == knob)) {
                let all = knobs.iter().map(|k| k.name);
                return Err(format!("`{running}` has no knob `{knob}` (its knobs: {})", listed(all)));
            }
            // Of no node known, refused for that when compiled, a word is no value.
            let v = match (&declared, knob_value(declared.as_deref().unwrap_or_default(), knob, &s.value)) {
                (None, Err(_)) => return Ok(()),
                (_, v) => v?,
            };
            let knobs = &mut g.instances[at].knobs;
            knobs.retain(|(k, _)| k != knob);
            knobs.push((knob.into(), v));
            Ok(())
        }
    }
}
