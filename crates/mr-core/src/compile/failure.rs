//! Why a pipeline cannot run and why a run failed; crashes contained.

use crate::far::Lost;
pub use crate::model::refusal::{Invalid, REQUIRE_GPU, Why, not_opened, refuse, said, unfinished, unreachable};
use crate::model::refusal::{Refusal, Unfinished};
use super::{Call, CompiledPipeline};

/// The refusals of a pipeline, gathered before any code of it is made: each check adds its own and
/// hands on what it made beside what it refused, so none hides another; what is refused is marked
/// where it stands ([`crate::pipeline::BuiltPipeline::refused`]), and what follows from it is
/// said by no check after.
#[derive(Default)]
pub(crate) struct Refusals(Vec<Invalid>);

impl Refusals {
    /// Adds `refused`; the checks after it go on.
    pub(crate) fn add(&mut self, refused: impl IntoIterator<Item = Invalid>) {
        self.0.extend(refused);
    }

    /// What a check made beside what it refused, for the checks after it, its refusals added.
    pub(crate) fn of<T>(&mut self, (made, refused): (T, Vec<Invalid>)) -> T {
        self.add(refused);
        made
    }

    /// Every refusal found so far.
    pub(crate) fn found(&self) -> &[Invalid] {
        &self.0
    }

    /// Every refusal found, if one was.
    pub(crate) fn done(self) -> Result<(), Vec<Invalid>> {
        if self.0.is_empty() { Ok(()) } else { Err(self.0) }
    }
}

/// What a check made, or its refusals if it has any: for who asks one check alone.
pub(crate) fn unrefused<T>((made, refused): (T, Vec<Invalid>)) -> Result<T, Vec<Invalid>> {
    if refused.is_empty() { Ok(made) } else { Err(refused) }
}

/// A run that failed (a crash in a node instance's call or in the system itself): where, and
/// why. Defined behaviour: the pipeline lives on and keeps giving this failure for every later
/// run, since its state may be half-written, until it is restarted
/// ([`CompiledPipeline::restart`]; a held renderer: [`crate::Isolated::restart`]).
#[derive(Clone, Debug, PartialEq, Eq, mr_macros::Wire)]
pub struct Failure {
    /// Where it failed: the node instance the system was calling into, the calls running
    /// (`instance.function`), or "the system"; of a device that did not finish, every call this
    /// part submitted to it since it last read it.
    pub at: String,
    /// `panicked: ...`, `refused: ...`, `unfinished: ...` or `lost: ...`, with the text given.
    pub reason: String,
    /// The far machine lost, where that is why ([`crate::far`]).
    pub lost: Option<Box<Lost>>,
}

impl Failure {
    /// The failure at `at`, for `reason`; no machine lost.
    pub fn new(at: impl Into<String>, reason: impl Into<String>) -> Failure {
        Failure { at: at.into(), reason: reason.into(), lost: None }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} failed: {}", self.at, self.reason)
    }
}

/// The message a panic carried.
pub(crate) fn panic_text(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
        .or_else(|| panic.downcast_ref::<Unfinished>().map(|u| u.0.clone()))
        .unwrap_or_default()
}

impl CompiledPipeline {
    /// Why a run failed, if one did: every later run gives the same failure.
    pub fn failure(&self) -> Option<&Failure> {
        self.failed.as_ref()
    }

    /// Runs `run` with a crash in it contained: it becomes this pipeline's failure, naming
    /// the calls running then (or the system), and the pipeline lives on, failed.
    pub(super) fn contained<T>(&mut self, work: impl FnOnce(&mut Self) -> T) -> Result<T, Failure> {
        if let Some(f) = &self.failed {
            return Err(f.clone());
        }
        self.running.clear();
        self.inside = None;
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&mut *self)));
        out.map_err(|panic| {
            let named = |calls: Vec<Call>| {
                calls.iter().map(|&(n, f)| self.plan.name(n, f)).collect::<Vec<_>>().join(", ")
            };
            let running = named(self.running.clone());
            let submitted = named(super::each_once(self.submitted.iter().map(|s| s.1)));
            let at = match (self.inside, running.is_empty()) {
                (Some(m), true) => self.plan.instances[m].id.clone(),
                (Some(m), false) => format!("{} (during {running})", self.plan.instances[m].id),
                (None, false) => running,
                (None, true) => "the system".to_string(),
            };
            let failure = if let Some(Unfinished(why)) = panic.downcast_ref() {
                // The device is shared: another part's work may be what it did not finish.
                if submitted.is_empty() {
                    let none = "this part submitted no call since it last read it";
                    Failure::new(at, format!("unfinished: {why}; {none}"))
                } else {
                    let named = "named is what this part submitted since it last read it";
                    Failure::new(submitted, format!("unfinished: {why}; {named}"))
                }
            } else if let Some(lost) = panic.downcast_ref::<Lost>() {
                Failure { lost: Some(Box::new(lost.clone())), ..Failure::new(at, format!("lost: {lost}")) }
            } else if let Some(found) = panic.downcast_ref::<Failure>() {
                // Of a value that arrived in the call: it says itself whose input it is.
                found.clone()
            } else if let Some(Refusal(why)) = panic.downcast_ref() {
                Failure::new(at, format!("refused: {why}"))
            } else {
                Failure::new(at, format!("panicked: {}", panic_text(&*panic)))
            };
            self.failed = Some(failure.clone());
            failure
        })
    }
}
