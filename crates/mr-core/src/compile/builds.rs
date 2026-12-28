//! Builds: what one costs, which a run needs, and how they are made.

use std::collections::{HashMap, HashSet};

use crate::{DynInstance, Group, backend::{Backend, Bind, Built, Plan}, model::{Bound, Domain}};
use super::{CompiledPipeline, engines::Engine, failure::Invalid};

crate::wire::wired! {
    /// One build made for the pipeline (at compilation, for a knob change), and what it cost.
    #[derive(Clone, Debug, PartialEq)]
    pub struct BuildCost {
        /// `instance.function`.
        pub function: String,
        /// The API it was built in.
        pub api: &'static str,
        /// When it was built.
        pub when: BuildWhen,
        /// The wall time the build took.
        pub seconds: f64,
        /// What making it took, as its back end says (compiled, found in a cache), or why it
        /// failed.
        pub how: Result<String, String>,
        /// The size of what it made, as its back end counts it, where it says.
        pub bytes: Option<u64>,
    }
}

/// When a build was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildWhen {
    /// While the pipeline was compiled, before its first run.
    Compile,
    /// For a knob change, its code holding the knob's value.
    Knob,
}

impl std::fmt::Display for BuildCost {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let when = match self.when {
            BuildWhen::Compile => "at compilation",
            BuildWhen::Knob => "for a knob change",
        };
        let how = match &self.how {
            Ok(how) => how.clone(),
            Err(why) => format!("failed: {}", why.lines().next().unwrap_or("")),
        };
        write!(f, "{} ({}, {when}): {:.3} s, {how}", self.function, self.api, self.seconds)
    }
}

/// Builds function `f` of node instance `n` on `backend` (of API `api`), timed.
pub(super) fn build_timed(
    backend: &dyn Backend,
    api: &'static str,
    plan: &Plan,
    (n, f): (usize, usize),
    when: BuildWhen,
) -> (Result<(Built, Vec<Bind>), Invalid>, BuildCost) {
    let start = std::time::Instant::now();
    let made = backend.build(plan, n, f);
    let seconds = start.elapsed().as_secs_f64();
    let how = match &made {
        Ok((built, _)) => Ok(backend.build_note(built)),
        Err(e) => Err(e.reason.clone()),
    };
    let bytes = made.as_ref().ok().and_then(|(built, _)| backend.build_size(built));
    let cost = BuildCost {
        function: plan.name(n, f),
        api,
        when,
        seconds,
        how,
        bytes,
    };
    (made, cost)
}

/// What a run does: the reads fused, the functions in order, the slots the host reads.
pub(super) struct FusedCode {
    pub(super) inline: HashSet<(usize, usize, usize)>,
    pub(super) schedule: Vec<(usize, usize)>,
    pub(super) host_reads: HashSet<usize>,
}

/// What `code` needs built (node instance, function, engine): code of an API that is not native, or
/// of one that is, for a function with fused reads.
pub(super) fn to_build(plan: &Plan, exec: &[Vec<usize>], engines: &[Engine], fused: &FusedCode) -> Vec<(usize, usize, usize)> {
    let wants = |n: usize, f: usize, e: usize| {
        let fused = fused.inline.iter().any(|&(m, g, _)| (m, g) == (n, f));
        (!engines[e].facts.native || fused) && plan.instances[n].decl.functions[f].domain != Domain::Open
    };
    let keys = fused.schedule.iter().flat_map(|&(n, f)| exec[n].iter().map(move |&e| (n, f, e)));
    keys.filter(|&(n, f, e)| wants(n, f, e)).collect()
}

/// Builds by the (node instance, function, engine) they are of, and what each cost.
type BuiltNow = (HashMap<(usize, usize, usize), (Built, Vec<Bind>)>, Vec<BuildCost>);

/// Builds `keys` before the first run.
pub(super) fn build_now(plan: &Plan, engines: &[Engine], keys: Vec<(usize, usize, usize)>) -> Result<BuiltNow, Vec<Invalid>> {
    let (mut built, mut costs, mut errors) = (HashMap::new(), vec![], vec![]);
    for (n, f, e) in keys {
        super::aside::goes_on()?;
        let (made, cost) = build_timed(&**engines[e].backend(), engines[e].api, plan, (n, f), BuildWhen::Compile);
        costs.push(cost);
        match made {
            Ok(b) => {
                built.insert((n, f, e), b);
            }
            Err(e) => errors.push(e),
        }
    }
    if errors.is_empty() { Ok((built, costs)) } else { Err(errors) }
}

/// The node instances whose objects are not of the types the native builds in `built` take (a node
/// instance made by other than its node's own code: wrapped, substituted), each build asked with
/// its node instances bound alone ([`Group::probing`]).
pub(super) fn unfit<'a>(
    engines: &[Engine],
    objects: &mut [Box<dyn DynInstance>],
    built: impl IntoIterator<Item = (&'a (usize, usize, usize), &'a (Built, Vec<Bind>))>,
) -> HashSet<usize> {
    let mut unfit = HashSet::new();
    for (&(_, _, e), (b, binds)) in built {
        if !engines[e].facts.native {
            continue;
        }
        let mut objects: Vec<Option<&mut Box<dyn DynInstance>>> = objects.iter_mut().map(Some).collect();
        let bound = binds.iter().map(|b| match *b {
            Bind::State(m, _) => match objects[m].take() {
                Some(o) => Bound::NodeInstance(crate::AsAny::as_any_mut(&mut **o)),
                None => Bound::Other,
            },
            _ => Bound::Other,
        });
        let binds_now = bound.collect();
        let (extent, extents) = ([0; 2], vec![]);
        let mut group = Group { binds: binds_now, extent, extents, probe: true, unfit: vec![] };
        // What a back end does beyond its built code (a wrapped one) is no answer: a panic
        // there leaves the build as it is, its failures named when it runs.
        let probe = std::panic::AssertUnwindSafe(|| engines[e].backend().call_built(b, &mut group));
        let _ = std::panic::catch_unwind(probe);
        unfit.extend(group.unfit.iter().filter_map(|&k| match binds[k] {
            Bind::State(m, _) => Some(m),
            _ => None,
        }));
    }
    unfit
}

/// Builds made, by the (node instance, function, engine) they are of.
pub(super) type Made = Vec<((usize, usize, usize), (Built, Vec<Bind>))>;

impl CompiledPipeline {
    /// Waits for what is being compiled for a change (a far machine lost, a pipeline handed, a
    /// knob's code, other outputs asked for), and runs it from now on. Does nothing where nothing is.
    pub fn finish_builds(&mut self) {
        self.follow_lost(None, true);
        self.follow_handed(true);
        self.follow_knobs(true);
        self.finish_asked();
    }

    /// Every build made for the pipeline so far (at compilation, for knob changes; failed ones
    /// too), in order, with what each cost.
    pub fn builds(&self) -> &[BuildCost] {
        &self.counted.build_costs
    }
}

/// Why a node instance's code cannot be built: its object is not of the type the code takes.
pub(super) fn unfit_why() -> String {
    "its object is not of the type its node's code takes (wrapped or substituted)".into()
}
