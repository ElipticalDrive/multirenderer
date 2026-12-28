//! Why a pipeline cannot run and why a run failed; crashes contained.

use crate::far::Lost;
use super::{Call, CompiledPipeline};

/// The kinds of refusal, each what a reader would mend differently; stated once, where the refusal
/// is made. No kind is of one part: what a part itself refuses or states wrongly is
/// [`Why::Part`], whichever it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Why {
    /// What is carried is not of the type its reader takes, or not in the form the way it is
    /// carried or read needs (stored or open, whole or in pieces, an empty value).
    TypeMismatch,
    /// An input that needs a value is given none.
    MissingInput,
    /// It names what is not there: a node instance, a port, a node, a type, a knob, a unit, a
    /// device.
    Unknown,
    /// Given again what stands once: a name, an input's edge, a device, an input node of a type of
    /// which a pipeline has one.
    Twice,
    /// A cycle with nothing to break it.
    Cycle,
    /// Late edges whose open functions call each other in a cycle: each call around it asks for a
    /// value further back, without end.
    SelfReference,
    /// A generator stands as a node instance: it belongs outside the pipeline, feeding an input
    /// node.
    Generator,
    /// A knob, a field or a setting is given a value it does not take.
    Value,
    /// Two statements that cannot both hold, or a mark or a statement standing where it can do
    /// nothing.
    Conflict,
    /// The units, their machines or where a node instance is put on them are stated wrongly.
    Placement,
    /// A library part states itself wrongly or incompletely, whatever reads it.
    Part,
    /// A feature is requested where it is not supported.
    Unsupported,
    /// The way the pipeline places or wires a node instance does not fit what the node instance's
    /// node offers: no code for the API it is placed in, a value with no stored form to cross or be
    /// written there, a state its node has no code to rebuild where it is asked, a split it cannot
    /// run as.
    Unfit,
    /// The part rule: a provider does not give the parts its readers read or carry.
    PartsNotGiven,
    /// It only cannot be reached here: the device cannot be opened on this machine, or lacks a
    /// capability the code declares (such as hardware ray queries).
    Unreachable,
    /// The pipeline is right and the system has not built what it asks for yet.
    NotBuilt,
    /// Code does not build.
    Build,
    /// Making it ready failed, by no fault of the pipeline: a crash of the compiler, a machine
    /// not reached, a running pipeline that cannot be taken over.
    Failed,
}

impl Why {
    /// Every kind, in the order of their declaration.
    const ALL: [Why; 18] = [
        Why::TypeMismatch, Why::MissingInput, Why::Unknown, Why::Twice, Why::Cycle, Why::SelfReference,
        Why::Generator, Why::Value, Why::Conflict, Why::Placement, Why::Part, Why::Unsupported, Why::Unfit,
        Why::PartsNotGiven, Why::Unreachable, Why::NotBuilt, Why::Build, Why::Failed,
    ];

    /// Whether it says only that this way of placing or wiring does not fit what a node
    /// offers: neither a fault of the code nor of this device, and another way may fit.
    pub fn unfit(self) -> bool {
        matches!(self, Why::Unfit | Why::PartsNotGiven | Why::Unsupported)
    }

    /// The kind of the refusal of a device that cannot be opened ([`not_opened`]), here: what
    /// cannot be reached, or a fault where [`REQUIRE_GPU`] is 1.
    pub fn unopened() -> Why {
        if std::env::var(REQUIRE_GPU).is_ok_and(|v| v == "1") { Why::Failed } else { Why::Unreachable }
    }
}

impl crate::wire::Wire for Why {
    fn put(&self, m: crate::wire::Out) -> crate::wire::Out {
        m.u32(*self as u32)
    }

    fn take(m: &mut crate::wire::In) -> std::io::Result<Why> {
        let k = m.u32()? as usize;
        Why::ALL.get(k).copied().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "a refusal's kind"))
    }
}

crate::wire::wired! {
    /// Why a pipeline cannot run, attached to the node instance or edge at fault.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Invalid {
        /// Its kind.
        pub why: Why,
        /// The node instance, edge, unit or device at fault, as the pipeline names it.
        pub at: String,
        /// What is wrong there.
        pub reason: String,
    }
}

impl Invalid {
    /// A refusal of kind `why` of what is at `at`, for `reason`.
    pub fn new(why: Why, at: impl ToString, reason: impl ToString) -> Invalid {
        Invalid { why, at: at.to_string(), reason: reason.to_string() }
    }

    /// It, of an end that `reader` reads: named, since what reads it is what is left without.
    pub(crate) fn read_by(mut self, reader: impl std::fmt::Display) -> Invalid {
        self.reason = format!("{}, read by {reader}", self.reason);
        self
    }
}

/// A refusal is the one of kind `.0` at `.1`, whatever words it says: how a test asks for one.
impl PartialEq<(Why, &str)> for Invalid {
    fn eq(&self, (why, at): &(Why, &str)) -> bool {
        self.why == *why && self.at == *at
    }
}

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

/// Set to 1 (as CI does where it installs a GPU), a device that cannot be opened is a fault, not
/// what cannot be reached here: the checks on it fail instead of staying unchecked. A capability
/// a device lacks stays unreachable.
pub const REQUIRE_GPU: &str = "MR_REQUIRE_GPU";

/// The refusal of `device`, which could not be opened for API `api`, on which the node instances
/// `instances` run, with error `err`; its kind: [`Why::unopened`].
pub fn not_opened(device: &str, api: &str, err: impl std::fmt::Display, instances: &[&str]) -> Invalid {
    let run = if instances.len() == 1 { "runs" } else { "run" };
    let why = format!("cannot be opened for `{api}`: {err}; `{}` {run} on it", instances.join("`, `"));
    match Why::unopened() {
        Why::Failed => Invalid::new(Why::Failed, device, format!("{why} ({REQUIRE_GPU}=1: every device is to be opened)")),
        kind => Invalid::new(kind, device, why),
    }
}

/// Whether a pipeline refused with `errors` was refused only for what cannot be reached here: at
/// least one error, and every one [`Why::Unreachable`].
pub fn unreachable(errors: &[Invalid]) -> bool {
    !errors.is_empty() && errors.iter().all(|e| e.why == Why::Unreachable)
}

/// The reasons `errors` as one text: each as `place: reason`, joined by "; ".
pub fn said(errors: &[Invalid]) -> String {
    errors.iter().map(Invalid::to_string).collect::<Vec<_>>().join("; ")
}

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}: {}", self.at, self.reason)
    }
}

crate::wire::wired! {
    /// A run that failed (a crash in a node instance's call or in the system itself): where, and
    /// why. Defined behaviour: the pipeline lives on and keeps giving this failure for every later
    /// run, since its state may be half-written, until it is restarted
    /// ([`CompiledPipeline::restart`]; a held renderer: [`crate::Isolated::restart`]).
    #[derive(Clone, Debug, PartialEq, Eq)]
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

/// A node instance's refusal of an input, carried out of the run as a contained crash is (by
/// [`refuse`]), read there as `refused: REASON`.
struct Refusal(String);

/// For a node instance's native code (any form it runs in: the node instance's own calls, unfused,
/// or fused into a generated build): refuses an input outside what the node instance accepts, with
/// `reason`, and never returns. The run fails as a crash does, naming the node instance the system
/// was calling into (or the calls running), with the reason `refused: REASON`, the very text a
/// refusal marked by code in an API holding words gives ([`crate::DynInstance::refused`]); the
/// pipeline stays failed. Nothing is printed: the panic hook is not run. A plain panic stays
/// `panicked: ...`.
pub fn refuse(reason: impl Into<String>) -> ! {
    std::panic::resume_unwind(Box::new(Refusal(reason.into())))
}

/// A device that did not finish, carried out of the run as a contained crash is (by
/// [`unfinished`]), read there as `unfinished: WHY`.
struct Unfinished(String);

/// For a back end whose device did not finish what was submitted to it (it took longer than
/// the limits of the calls [`crate::Backend::run`] was given, or was lost), with `why`: never returns. The run
/// fails naming every call its part submitted since it last read the device, since which of
/// them did not finish is not known. Nothing is printed: the panic hook is not run.
pub fn unfinished(why: impl Into<String>) -> ! {
    std::panic::resume_unwind(Box::new(Unfinished(why.into())))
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
