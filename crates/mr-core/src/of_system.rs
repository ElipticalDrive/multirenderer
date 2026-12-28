//! What the system itself reads while a pipeline runs: knobs of its own at views, and knobs every
//! node instance may have ([`crate::model::NODE_KNOBS`]).
//!
//! A view's knob of the system sets what the system does of its own accord, whatever the values it
//! moves. It changes no picture and so is no feature: no edge asks for it, no node supports it
//! and no type holds a part for it. The system declares it once ([`OF_SYSTEM`]), and every input
//! node whose type states features ([`crate::Parts::stated`]: a view) has it, said as those are
//! (`input view : T NAME=0`), read by nothing or not.
//!
//! It is of the whole pipeline, the caller's section and its producers alike: on while any view has
//! it on, and as it is where nothing is said ([`SystemKnob::default`]) where the pipeline has no
//! view. The parts share one [`Requests`], read as each run begins, so
//! setting the knob ([`crate::CompiledPipeline::set_knob`]) compiles nothing and what runs goes on.
//! A far machine's pipeline is told with the shots asked of it ([`crate::far`]).
//!
//! A knob of the system's at a node instance is held here too, of the node instances of this
//! machine: no code holds it, so setting it remakes no node instance and builds nothing, and no
//! part is compiled anew for it. One of a node instance on a far machine is set there, as any knob
//! of it.
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError, atomic::{AtomicBool, Ordering::SeqCst}};
use std::time::Duration;

use crate::{BuiltPipeline, Library, compile::{Invalid, Why}, model::TIME_LIMIT};

/// A view's knob of the system itself (see the module's text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemKnob {
    /// Its name at a view.
    pub name: &'static str,
    /// What it sets.
    pub doc: &'static str,
    /// Whether it is on at a view saying nothing of it.
    pub default: bool,
}

/// Every knob of the system at a view.
pub const OF_SYSTEM: &[SystemKnob] = &[crate::compile::SKIP_UNCHANGED];

/// The view's knob of the system named `name`.
pub fn of_system(name: &str) -> Option<&'static SystemKnob> {
    OF_SYSTEM.iter().find(|f| f.name == name)
}

/// How long a call may take by the value `value` of [`TIME_LIMIT`], `None` without end; or why
/// it is no such value of node instance `instance`.
pub(crate) fn time_limit(instance: &str, value: f64) -> Result<Option<Duration>, String> {
    if !(value.is_finite() && value >= 0.0) {
        return Err(format!("knob `{}` of `{instance}` is a number of milliseconds, 0 for no limit, not {value}", TIME_LIMIT.name));
    }
    let ms = TIME_LIMIT.rounded(value);
    Ok((ms > 0.0).then(|| Duration::from_millis(ms as u64)))
}

/// What a pipeline is asked of the system: the system's knobs at its views and at its node
/// instances, shared by its parts.
#[derive(Debug)]
pub(crate) struct Requests {
    /// Per view, whether each is on of [`OF_SYSTEM`].
    views: Mutex<Vec<(String, Vec<bool>)>>,
    /// Whether each of [`OF_SYSTEM`] is on.
    asked: Vec<AtomicBool>,
    /// Per node instance of this machine having [`TIME_LIMIT`], how long a call of it may take.
    limits: Mutex<HashMap<String, Option<Duration>>>,
}

impl Default for Requests {
    /// Those of a pipeline with no view.
    fn default() -> Requests {
        Requests { views: Mutex::default(), asked: OF_SYSTEM.iter().map(|f| AtomicBool::new(f.default)).collect(), limits: Mutex::default() }
    }
}

impl Requests {
    /// What `pipeline` requests, and what is refused of it.
    pub(crate) fn of(pipeline: &BuiltPipeline, lib: &Library) -> (Requests, Vec<Invalid>) {
        let (out, mut refused) = (Requests::default(), vec![]);
        let views = pipeline.inputs.iter().filter(|i| !crate::features::stated_by(lib, &i.ty).is_empty());
        let given = views.map(|i| (i.name.clone(), &i.fields));
        // A generator's output states what the input node it feeds would.
        for (view, fields) in given.chain(pipeline.stated.iter().map(|(end, fields)| (end.to_string(), fields))) {
            out.views().push((view.clone(), OF_SYSTEM.iter().map(|f| f.default).collect()));
            for (name, value) in fields {
                refused.extend(out.set(&view, name, *value).and_then(Result::err).map(|e| Invalid::new(Why::Value, &view, e)));
            }
        }
        out.join();
        for n in &pipeline.instances {
            let has = |c| lib.node_knobs(&c).iter().any(|k| k.name == TIME_LIMIT.name);
            if !lib.node(&n.node).is_some_and(has) {
                continue;
            }
            let said = n.knobs.iter().rev().find(|k| k.0 == TIME_LIMIT.name).map_or(TIME_LIMIT.default_value(), |k| k.1);
            let limit = time_limit(&n.id, said).unwrap_or_else(|e| {
                refused.push(Invalid::new(Why::Value, &n.id, e));
                None
            });
            if crate::far::machine_of(pipeline, &n.id).far().is_none() {
                out.limits().insert(n.id.clone(), limit);
            }
        }
        (out, refused)
    }

    fn views(&self) -> MutexGuard<'_, Vec<(String, Vec<bool>)>> {
        self.views.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn limits(&self) -> MutexGuard<'_, HashMap<String, Option<Duration>>> {
        self.limits.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How long a call of node instance `instance` may take, `None` without end.
    pub(crate) fn time_limit(&self, instance: &str) -> Option<Duration> {
        let default = || Some(Duration::from_millis(TIME_LIMIT.default_value() as u64));
        self.limits().get(instance).copied().unwrap_or_else(default)
    }

    /// The node instances whose knobs of the system are held here.
    pub(crate) fn instances(&self) -> HashSet<String> {
        self.limits().keys().cloned().collect()
    }

    /// From each part's next run on, what `other` holds.
    pub(crate) fn follow(&self, other: Requests) {
        *self.limits() = std::mem::take(&mut *other.limits());
        *self.views() = std::mem::take(&mut *other.views());
        self.join();
    }

    /// The node instances of `other` held here too, those not yet, with what `knobs` sets at them.
    pub(crate) fn hold_too(&self, other: Requests, knobs: &[crate::Knob]) {
        for (instance, knob, value) in knobs.iter().filter(|k| k.1 == TIME_LIMIT.name) {
            // One of another node instance is not its.
            let _ = other.set(instance, knob, *value);
        }
        let mut limits = self.limits();
        for (instance, limit) in std::mem::take(&mut *other.limits()) {
            limits.entry(instance).or_insert(limit);
        }
    }

    /// On is what is on at any view.
    fn join(&self) {
        let views = self.views();
        for (k, f) in OF_SYSTEM.iter().enumerate() {
            let asked = if views.is_empty() { f.default } else { views.iter().any(|v| v.1[k]) };
            self.asked[k].store(asked, SeqCst);
        }
    }

    /// Whether `knob` is on now.
    pub(crate) fn ask(&self, knob: &SystemKnob) -> bool {
        OF_SYSTEM.iter().position(|f| f == knob).is_some_and(|k| self.asked[k].load(SeqCst))
    }

    /// Knob `name` of the view or node instance `view` set to `value`, from each part's next run
    /// on; `None` where `view` is neither, or a node instance of a far machine, or `name` no knob
    /// of the system.
    pub(crate) fn set(&self, view: &str, name: &str, value: f64) -> Option<Result<(), String>> {
        if name == TIME_LIMIT.name {
            let mut limits = self.limits();
            let limit = limits.get_mut(view)?;
            return Some(time_limit(view, value).map(|l| *limit = l));
        }
        let k = OF_SYSTEM.iter().position(|f| f.name == name)?;
        self.views().iter().find(|v| v.0 == view)?;
        if value != 0.0 && value != 1.0 {
            return Some(Err(format!("knob `{name}` is 1 (on) or 0 (off), not {value}")));
        }
        self.views().iter_mut().filter(|v| v.0 == view).for_each(|v| v.1[k] = value == 1.0);
        self.join();
        Some(Ok(()))
    }
}
