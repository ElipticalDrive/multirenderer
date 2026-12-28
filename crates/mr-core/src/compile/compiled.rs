//! Compiling: a pipeline and its library made into a compiled pipeline, step by step.

use std::{borrow::Cow, cell::RefCell, collections::{BTreeMap, BTreeSet, HashMap, HashSet}, panic::{AssertUnwindSafe, catch_unwind}, sync::Arc};

use crate::{
    Library,
    asynchronous::{self, Arrival, Feed, Lines, Producer},
    backend::Plan,
    gate,
    model::Domain,
    pipeline::BuiltPipeline,
    far::{Fault, Lost},
    input::InputSet,
    of_system::Requests,
    renderer::Knob,
    scheduler::{Placed, Scheduler},
};
use super::{
    Call, CallerSet, Counted, NodeInstance, InstanceState, CompiledPipeline, Slot, Source,
    asked::Asked,
    arrived::{Arriving, arrived_shadows, far_after, far_open, sized_after},
    bind::{Edges, Slots, bind_edges, observed, offers, outputs, slots},
    builds::{FusedCode, build_now, to_build, unfit, unfit_why},
    edges::{EdgeHow, EdgeShown, bound, check_marks, edge_report},
    engines::Engine,
    failure::{Invalid, Refusals, Why, panic_text},
    fuse::{Taken, fused_schedule, fusions, mark_unread, used, used_and_read, used_for},
    late::{LATE, Late, shadow_copies},
    node_instances::{Given, Making, Planned, SystemInstance, make_instances, units_refused},
    options::Options,
    order::order,
    over_gates::{OverGates, crossed_shadows, given_after},
    place::{handles, host_reads, place, words_refused},
    rounds::rounds_of,
};

/// The node instances made again for what arrives, late or across a gate.
struct MadeAgain {
    arriving: Vec<Arriving>,
    over_gates: OverGates,
    /// Per node instance made again, its original (itself where it is given words).
    shadow: HashMap<usize, usize>,
}

/// Makes the node instances made again for what arrives, late or across a gate. What arrived first:
/// open functions crossing a gate may call it; then the gates, making the late edges' node
/// instances their open functions call; then the other late edges'.
fn made_again(m: &mut Making, given: Given, late: &mut Late, errors: &mut Vec<Invalid>) -> MadeAgain {
    let mut shadow = HashMap::new();
    // Refused only where the library lacks a node the split found in it: never beside another.
    let arriving = arrived_shadows(m, given, &mut shadow).unwrap_or_else(|e| {
        errors.extend(e);
        vec![]
    });
    let arrived_own: HashMap<Call, usize> = arriving.iter().flat_map(|a| a.own.iter().copied()).collect();
    let (over_gates, refused) = crossed_shadows(m, given, late, &arrived_own);
    errors.extend(refused);
    if let Err(e) = late.make(m, &late.rest()) {
        errors.extend(e);
    }
    shadow.extend(late.of.iter().map(|(&o, &s)| (s, o)));
    for c in &over_gates.all {
        shadow.extend(c.shadows.iter().map(|&s| (s, s)));
    }
    MadeAgain { arriving, over_gates, shadow }
}

/// What the compiler makes of a pipeline before its inputs are expanded ([`stages`]): the library
/// with the generic parts made for the types bound to them; the pipeline with its features traced
/// ([`crate::features`]: what each output supports, per edge the edge given it is kept of); that
/// pipeline with its members traced (per edge the edge of `featured` it is of); what the stages
/// refused, in their order, `lacking` of them refusals of support (given where no other masks them).
pub(crate) struct Staged<'a> {
    pub(crate) lib: Cow<'a, Library>,
    pub(crate) featured: BuiltPipeline,
    pub(crate) features: Vec<crate::features::Supported>,
    pub(crate) origins: Vec<usize>,
    pub(crate) traced: BuiltPipeline,
    pub(crate) split_of: Vec<usize>,
    pub(crate) refused: Vec<Invalid>,
    pub(crate) lacking: usize,
    pub(crate) unread: Vec<String>,
}

/// What the first of [`stages`] make, the prefix ending with features traced
/// ([`crate::members::Through::Features`]); its fields as [`Staged`]'s.
pub(crate) struct Featured<'a> {
    pub(crate) lib: Cow<'a, Library>,
    pub(crate) featured: BuiltPipeline,
    pub(crate) features: Vec<crate::features::Supported>,
    pub(crate) origins: Vec<usize>,
    pub(crate) refused: Vec<Invalid>,
    pub(crate) lacking: usize,
    /// The edges standing unread ([`CompiledPipeline::unread`]).
    pub(crate) unread: Vec<String>,
    /// The refusals of what its views request that no reader supports, given by [`stages`]: judged
    /// here, where the readers a feature turned off leaves out still stand.
    unsupported: Vec<Invalid>,
}

/// The first of [`stages`] of `pipeline`, each node instance of a stem one of the sibling running it
/// ([`super::siblings::chosen`]), what its input nodes' sources tell wired
/// ([`crate::asking::wired`]) and each node instance of it made with its strategies
/// ([`crate::strategy::with_strategies`]), picked by the knobs `knobs` set since it was stated.
pub(crate) fn featured<'a>(pipeline: &BuiltPipeline, lib: &'a Library, knobs: &[Knob]) -> Featured<'a> {
    let pipeline = &*crate::features::as_used(pipeline, lib);
    let (of_siblings, mut refused) = super::siblings::chosen(pipeline, lib);
    let pipeline = of_siblings.as_ref().unwrap_or(pipeline);
    let (told, wrong) = crate::asking::wired(pipeline, lib);
    refused.extend(wrong);
    let pipeline = told.as_ref().unwrap_or(pipeline);
    let (with, wrong) = crate::strategy::with_strategies(pipeline, lib, knobs);
    let made = match &with {
        None => featured_with(pipeline, lib),
        Some((pipeline, lib)) => {
            let Featured { lib, featured, features, origins, refused, lacking, unread, unsupported } = featured_with(pipeline, lib);
            Featured { lib: Cow::Owned(lib.into_owned()), featured, features, origins, refused, lacking, unread, unsupported }
        }
    };
    refused.extend(wrong);
    refused.extend(made.refused);
    Featured { refused, ..made }
}

/// [`featured`], its node instances made with their strategies: the edges into optional inputs its
/// nodes do without left out ([`crate::meta::taken`]; one observed refused), its node instances
/// given the members of their lists ([`crate::lists::listed`]), its generic parts made for the
/// types bound to them ([`crate::split::typed`]), its features traced; what each refuses gathered.
fn featured_with<'a>(pipeline: &BuiltPipeline, lib: &'a Library) -> Featured<'a> {
    let given = pipeline;
    let (pipeline, kept) = crate::meta::taken(given, lib);
    // An edge observed is read or refused: one left out has no input whose value to hand out.
    let left: Vec<_> = given.edges.iter().enumerate().filter(|(k, _)| !kept.contains(k)).map(|(_, e)| e).collect();
    let unread = left.iter().map(|e| given.edge_said(e)).collect();
    let unseen = left.iter().filter_map(|e| {
        let why = format!("observed as `{}`, and the node of `{}` does without the input `{}`", e.observe.as_ref()?, e.to.instance, e.to.port);
        Some(Invalid::new(Why::Unknown, given.edge_said(e), why))
    });
    let mut refused: Vec<Invalid> = unseen.collect();
    let (pipeline, listed_with, wrong) = crate::lists::listed(pipeline, lib);
    refused.extend(wrong);
    let ((typed, made_with), wrong) = crate::split::typed(&pipeline, &listed_with);
    refused.extend(wrong);
    // Parts made for types are in a library of their own, holding the lists' too.
    let split_with = if let Cow::Owned(l) = made_with { Some(l) } else { None };
    let made_with = split_with.map_or(listed_with, Cow::Owned);
    let ((featured, features, origins, lacking), wrong) = crate::features::gathered(&typed, &made_with);
    let origins = origins.into_iter().map(|k| kept[k]).collect();
    let count = lacking.len();
    refused.extend(wrong.into_iter().chain(lacking));
    // Unknown where an edge is refused, and in a far machine's part, some of whose readers the rest
    // of its pipeline has.
    let known = typed.given.is_none() && featured.refused.is_empty();
    let unsupported = if known { crate::parts::unsupported(&typed, &made_with) } else { vec![] };
    Featured { lib: made_with, featured, features, origins, refused, lacking: count, unread, unsupported }
}

/// The stages a pipeline goes through before its inputs are expanded, in their order: the first
/// ([`featured`]), the knobs `knobs` set on the node instances as made, the mode of each edge
/// ([`crate::asking::modes`]), its members traced
/// ([`crate::members`]; a second input node of a type of which it has one refused before,
/// [`crate::input::second`]), and what the two sides of its edges say to each other given its
/// ends ([`crate::asking::carried`]); what each refuses gathered, those after it going on.
pub(crate) fn stages<'a>(pipeline: &'a BuiltPipeline, lib: &'a Library, knobs: &[Knob]) -> Staged<'a> {
    let Featured { lib, mut featured, features, origins, mut refused, lacking: count, unread, unsupported } = featured(pipeline, lib, knobs);
    refused.extend(unsupported);
    refused.extend(crate::input::second(pipeline, &lib));
    for (instance, knob, value) in knobs {
        if let Some(n) = featured.instances.iter_mut().find(|n| n.id == *instance) {
            n.knobs.retain(|(k, _)| k != knob);
            n.knobs.push((knob.clone(), *value));
        }
    }
    refused.extend(crate::asking::modes(&mut featured, &lib));
    let ((mut traced, mut split_of), wrong) = crate::members::gathered(&featured, &lib);
    refused.extend(wrong);
    refused.extend(super::told::untold(&traced, &lib));
    refused.extend(crate::asking::carried(&mut traced, &mut split_of, &lib));
    Staged { lib, featured, features, origins, traced, split_of, refused, lacking: count, unread }
}

/// What the refusals of a pipeline are gathered for ([`CompiledPipeline::gathered`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum To {
    /// To say them.
    Judge,
    /// To say those of a pipeline on a fallback, its other fallbacks judged apart.
    JudgeDiverted,
    /// To make its pipeline where there is none.
    Make,
}

/// What a pipeline compiled anew from a running one takes of it as it is compiled
/// ([`CompiledPipeline::running`]).
pub(super) struct Running {
    pub(super) engines: Vec<Engine>,
    /// Its producers, as their sections compiled anew go on from them.
    pub(super) producers: Vec<asynchronous::RunsOn>,
    /// Its producers' lines.
    pub(super) lines: Lines,
    /// The knobs set on it: the node instances made anew take the values its node instances run
    /// with.
    pub(super) knobs: Vec<Knob>,
    /// The outputs it computes.
    pub(super) computes: Asked,
    /// Where its gates count: those of the new pipeline too.
    pub(super) traffic: Arc<gate::Traffic>,
    /// What its views request of the system: the new pipeline's too.
    pub(super) requests: Arc<Requests>,
    /// The far machines lost that it runs without: the new pipeline too ([`super::diverted`]).
    pub(super) diverted: Vec<Lost>,
    /// The connections its parts ask far machines over; none where no pipeline runs yet.
    pub(super) asks: Option<crate::far::Asked>,
}

/// What gathering a pipeline's refusals came to, where it has none
/// ([`CompiledPipeline::gathered_on`]).
enum Gathered {
    /// Nothing made, as asked.
    Judged,
    Made(Box<Beside>),
    /// Far machines naming a fallback do not answer: what is to run without them, from this.
    Without(Box<Running>),
}

/// A pipeline made that does not run yet: its producers are neither started nor taken over.
pub(super) struct Beside {
    compiled: CompiledPipeline,
    unstarted: Unstarted,
}

/// What a pipeline made still does once it is to run: its producers started, or taken over from
/// the pipeline it takes over from and compiled anew as a recompile does, and its edges shown.
struct Unstarted {
    split: asynchronous::Split,
    gated: gate::Expanded,
    inputs: Vec<crate::input::Input>,
    lib: Library,
    joined: Vec<crate::groups::Joined>,
    /// The lines it was compiled to go on with.
    lines: Lines,
}

impl Beside {
    /// Whether it can take over from the pipeline `now` runs in: compiled beside it, or beside one
    /// whose producers' lines are the same ones, on its engines (and any more), and without every
    /// machine that one runs without, its node instances on far machines going on with what runs
    /// there ([`crate::far::Run::goes_on`]).
    pub(super) fn goes_on(&self, now: &Running) -> bool {
        let over = now.asks.as_ref().expect("a running pipeline's");
        if !self.unstarted.gated.gates.iter().filter_map(gate::Gate::far).all(|run| run.goes_on(over)) {
            return false;
        }
        let without = |lost: &Lost| self.compiled.diverted.iter().any(|l| l.machine == lost.machine);
        self.unstarted.lines.are(&now.lines) && self.compiled.on_engines(&now.engines) && now.diverted.iter().all(without)
    }

    /// Whether it can take over from `old`, asked as [`Beside::takes_over`] asks it, nothing
    /// changed: refused as that would be; false where a producer's run is under way and `waits`
    /// does not wait for its end.
    pub(super) fn can_take_over(&mut self, old: &mut CompiledPipeline, waits: bool) -> Result<bool, Vec<Invalid>> {
        let Unstarted { split, gated, inputs, lib, .. } = &mut self.unstarted;
        let producers = std::mem::take(&mut old.producers);
        let can = split.can_take_over(&producers, (lib, &gated.gates, inputs), (&mut *old, &mut self.compiled), waits);
        old.producers = producers;
        can
    }

    /// The pipeline, its producers started.
    fn starts(mut self) -> Result<CompiledPipeline, Vec<Invalid>> {
        self.compiled.finish(self.unstarted, None)?;
        Ok(self.compiled)
    }

    /// The pipeline, taking over what runs in `old` ([`CompiledPipeline::take_over`]); refused
    /// where it cannot be made ready, `old` then unchanged.
    pub(super) fn takes_over(mut self, old: &mut CompiledPipeline) -> Result<CompiledPipeline, Vec<Invalid>> {
        self.compiled.finish(self.unstarted, Some(old))?;
        self.compiled._alive = super::aside::Alive::new();
        Ok(self.compiled)
    }
}

/// `make`, compiling `pipeline`, counted; a crash in it a refusal of the compiler's.
fn compiling<T>(pipeline: &BuiltPipeline, make: impl FnOnce() -> Result<T, Vec<Invalid>>) -> Result<T, Vec<Invalid>> {
    let key = crate::tally::key(&pipeline.to_string());
    crate::tally::time("compile", Some(key), || {
        catch_unwind(AssertUnwindSafe(make))
            .unwrap_or_else(|panic| Err(vec![Invalid::new(Why::Failed, "the compiler", format!("panicked: {}", panic_text(&*panic)))]))
    })
}

impl CompiledPipeline {
    /// Checks `pipeline` and prepares it to run on the devices the library's APIs reach on this
    /// host, with the default [`Options`]. Every problem found is returned, each on the node
    /// instance or edge at fault.
    pub fn compile(pipeline: &BuiltPipeline, lib: &Library) -> Result<CompiledPipeline, Vec<Invalid>> {
        CompiledPipeline::compile_with(pipeline, lib, Options::default())
    }

    /// [`CompiledPipeline::compile`] with `options`. A crash while compiling (in the compiler, or
    /// in a part it calls into) is returned as a problem of "the compiler"; the caller lives on.
    /// With the switchable set the pipeline states ([`super::switch`]): its refusals among the
    /// pipeline's, its members checked once the pipeline is not refused, and the combinations one
    /// switch away compiled in the background.
    pub fn compile_with(
        pipeline: &BuiltPipeline,
        lib: &Library,
        options: Options,
    ) -> Result<CompiledPipeline, Vec<Invalid>> {
        let pipeline = &*crate::features::as_used(pipeline, lib);
        let (set, mut refused) = super::switch::stated(pipeline, lib);
        let made = || {
            compiling(pipeline, || CompiledPipeline::gathered(pipeline, lib, options, None, To::Make)?.expect("made").starts())
        };
        if set.is_empty() && refused.is_empty() {
            return made();
        }
        // The pipeline's refusals and the set's together, before any code is made; then the
        // members'.
        let mut errors = CompiledPipeline::refused(pipeline, lib, options);
        errors.append(&mut refused);
        if errors.is_empty() {
            errors = super::switch::unswitchable(pipeline, lib, options, &set);
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let mut compiled = made()?;
        compiled.switch = Some(Box::new(super::switch::Switches::start(&compiled, set, pipeline, options, lib)));
        Ok(compiled)
    }

    /// Every refusal of `pipeline` as [`CompiledPipeline::compile_with`] gathers them before any
    /// code of it is made; none if it is made. No code is made.
    pub fn refused(pipeline: &BuiltPipeline, lib: &Library, options: Options) -> Vec<Invalid> {
        compiling(pipeline, || CompiledPipeline::gathered(pipeline, lib, options, None, To::Judge)).err().unwrap_or_default()
    }

    /// [`CompiledPipeline::compile_with`] of `pipeline`, beside a running pipeline (`running`), to
    /// take over from it later ([`super::switch`], [`super::asked`]): no switchable set of its own.
    pub(super) fn compiled_beside(
        pipeline: &BuiltPipeline,
        lib: &Library,
        options: Options,
        running: Running,
    ) -> Result<Beside, Vec<Invalid>> {
        let made = || CompiledPipeline::gathered(pipeline, lib, options, Some(running), To::Make);
        compiling(pipeline, made).map(|p| p.expect("made"))
    }

    /// Every refusal of `pipeline` gathered ([`Refusals`]), directly before any code of it is
    /// made, those of each fallback its machines name among them
    /// ([`CompiledPipeline::on_fallbacks`]); with none, its pipeline made if `to` make it (nothing
    /// made else): compiled anew from the pipeline `running` where one is given. What stands on the
    /// machines that one runs without stands on the fallbacks they name, and so does what stands on
    /// one that does not answer now, gathered again so: at most once a machine.
    fn gathered(
        pipeline: &BuiltPipeline,
        lib: &Library,
        options: Options,
        mut running: Option<Running>,
        to: To,
    ) -> Result<Option<Beside>, Vec<Invalid>> {
        loop {
            let lost: Vec<String> = running.iter().flat_map(|r| &r.diverted).map(|l| l.machine.clone()).collect();
            let on = (!lost.is_empty()).then(|| crate::far::diverted(pipeline, lost.iter().map(String::as_str)));
            running = match CompiledPipeline::gathered_on(on.as_ref().unwrap_or(pipeline), lib, options, running, to)? {
                Gathered::Judged => return Ok(None),
                Gathered::Made(made) => return Ok(Some(*made)),
                Gathered::Without(without) => Some(*without),
            };
        }
    }

    /// [`CompiledPipeline::gathered`] of `pipeline` as it stands, what a pipeline runs without left
    /// out.
    fn gathered_on(
        pipeline: &BuiltPipeline,
        lib: &Library,
        options: Options,
        running: Option<Running>,
        to: To,
    ) -> Result<Gathered, Vec<Invalid>> {
        super::aside::goes_on()?;
        let mut refused = Refusals::default();
        let (asked_of_system, wrong) = Requests::of(pipeline, lib);
        let asked_at = asked_of_system.instances();
        let beside = running.is_some();
        // Compiled anew, the pipeline goes on with the running one's producers' lines.
        let running = running.unwrap_or_else(|| {
            // First: what a topology cannot be depends on nothing else of the pipeline.
            let topology = &pipeline.topology;
            let machine = crate::cores::Pool::machine();
            let mut driven = topology.driven(lib, machine.size());
            refused.add(std::mem::take(&mut driven.refused));
            let units = topology.units.iter().map(|u| &u.name);
            let scheduler = Scheduler::new(driven, units, options.deterministic).sharing(&machine.group());
            let lines = Lines::of(&[], None, Arc::new(scheduler));
            let (traffic, requests) = (Arc::default(), Arc::new(asked_of_system));
            Running { engines: vec![], producers: vec![], lines, knobs: vec![], computes: None, traffic, requests, diverted: vec![], asks: None }
        });
        refused.add(units_refused(pipeline, lib));
        refused.add(wrong);
        let Running { engines, producers, lines, knobs, computes, traffic, requests, mut diverted, asks } = running;
        // The generic parts made for the types bound to them; the pipeline as given is kept.
        let (given_pipeline, given_lib) = (pipeline, lib);
        // What it puts on each far machine it names, as that machine is asked.
        let there = crate::far::there(pipeline, lib, &knobs);
        refused.add(crate::far::underived(pipeline, lib));
        let Staged { lib: made_with, featured, features, origins, traced, split_of, refused: wrong, unread, .. } =
            stages(pipeline, lib, &knobs);
        refused.add(wrong);
        let lib = &*made_with;
        let joined = crate::groups::joins(&featured, &traced, &split_of);
        let apart = if to == To::Make { crate::identity::apart_in((given_pipeline, given_lib), &traced, lib) } else { vec![] };
        let mut featured = traced;
        // The system's own knobs are read as it runs: no part is compiled for them.
        for n in featured.instances.iter_mut().filter(|n| asked_at.contains(&n.id)) {
            n.knobs.retain(|(k, _)| crate::model::NODE_KNOBS.iter().all(|d| d.name != k));
        }
        let own = crate::own::read(&featured, lib);
        // Made of no edge of the pipeline as given, each is its own origin, past those.
        let own_origins = (0..own.edges.len()).map(|k| given_pipeline.edges.len() + k);
        let origins: Vec<usize> = split_of.iter().map(|&k| origins[k]).chain(own_origins).collect();
        featured.edges.extend(own.edges);
        featured.instances.extend(own.instances);
        featured.refused.extend(own.wired);
        refused.add(own.refused);
        let lib = own.lib.as_ref().unwrap_or(lib);
        let (expanded, inputs) = &refused.of(crate::input::expand(&featured, lib));
        let mut gated = refused.of(gate::expand(expanded, lib, inputs, (&there, &origins)));
        let mut together = gated.together(&joined);
        together.extend(crate::asking::with_told(&featured));
        together.extend(own.together);
        gated.sharing(&traffic, &requests);
        let mut split = refused.of(asynchronous::split(&gated.pipeline, lib, &gated.gates, inputs, &lines, &together, options.merge));
        // Every producer's section and the caller's checked, no code made: what makes each,
        // kept for where it is made.
        let around = (&gated.gates[..], &inputs[..]);
        let caller = (lines.scheduler(), &engines[..], computes.as_deref());
        let (wrong, callers) = split.checked(lib, options, &requests, around, &producers, caller);
        refused.add(wrong);
        refused.add(super::kept_data::in_the_callers(&split.callers, lib, given_pipeline));
        let make_callers = callers.map_err(|e| refused.add(e));
        if to != To::JudgeDiverted {
            let own = refused.found().to_vec();
            refused.add(CompiledPipeline::on_fallbacks(given_pipeline, given_lib, options, &own));
        }
        // Directly before any code is made: every refusal of the pipeline, or none.
        refused.done()?;
        let Ok(make_callers) = make_callers else { unreachable!("not made only where something is refused") };
        if to != To::Make {
            return Ok(Gathered::Judged);
        }
        // What fails from here on is no validity fault of the pipeline: a machine not reached, a
        // build, what the machine gives, what the running compiled pipeline can take over.
        let (mut faults, mut lost): (Vec<Invalid>, Vec<Lost>) = (vec![], vec![]);
        for run in gated.gates.iter_mut().filter_map(gate::Gate::far_mut) {
            super::aside::goes_on()?;
            run.read_by(super::entered::arriving(expanded, lib, run));
            match run.connect(options.machine_wait, split.asker(&run.instance()), asks.as_ref()) {
                Ok(()) => {}
                Err(Fault::Lost(l)) if l.fallback.is_some() => {
                    if !lost.iter().any(|m| m.machine == l.machine) {
                        lost.push(l);
                    }
                }
                Err(fault) => faults.push(Invalid::new(Why::Failed, run.instance(), fault)),
            }
        }
        if !faults.is_empty() {
            return Err(faults);
        }
        if !lost.is_empty() {
            lost.iter().for_each(|l| eprintln!("{}", l.warning()));
            // The node instances there are of this machine from now on.
            let on = crate::far::diverted(given_pipeline, lost.iter().map(|l| l.machine.as_str()));
            requests.hold_too(Requests::of(&on, given_lib).0, &knobs);
            diverted.extend(lost);
            let without = Running { engines, producers, lines, knobs, computes, traffic, requests, diverted, asks };
            return Ok(Gathered::Without(Box::new(without)));
        }
        let given = (&split.arrivals[..], &gated.gates[..], &inputs[..]);
        let mut compiled = (make_callers.make)(&split.callers, lib, given)?;
        if beside {
            split.make_ahead(lib, &gated.gates, inputs, &producers)?;
        }
        compiled.hold_back(&featured);
        compiled.hold_said(&split.callers);
        compiled.heard_by(crate::asking::Hearer::Callers);
        compiled.labels.begin(&split.asking);
        compiled.counted.traffic = traffic;
        compiled.edge_of = origins;
        compiled.source = Source::BuiltPipeline(Box::new(given_pipeline.clone()));
        compiled.features = features;
        compiled.apart = apart;
        compiled.unread = unread;
        compiled.entering = super::entered::entering(expanded, lib, inputs);
        compiled.meetings = super::entered::meetings(expanded, lib, &compiled.entering);
        compiled.diverted = diverted;
        let unstarted = Unstarted { split, gated, inputs: inputs.clone(), lib: lib.clone(), joined, lines };
        Ok(Gathered::Made(Box::new(Beside { compiled, unstarted })))
    }

    /// The refusals of `pipeline` with each far machine naming a fallback lost, one at a time (a
    /// node instance's place depends on its own unit alone), its node instances on that
    /// ([`crate::far::diverted`]): each saying so, but for those it has anyway (`own`). Whether a
    /// machine answers changes none.
    fn on_fallbacks(pipeline: &BuiltPipeline, lib: &Library, options: Options, own: &[Invalid]) -> Vec<Invalid> {
        let mut refused = vec![];
        for machine in pipeline.topology.far_machines() {
            let Some(unit) = pipeline.topology.fallback(machine) else { continue };
            let there = |n: &crate::pipeline::InstanceSpec| pipeline.topology.machine_of(n).far() == Some(machine);
            if !pipeline.instances.iter().any(there) {
                continue;
            }
            let on = crate::far::diverted(pipeline, [machine]);
            let wrong = CompiledPipeline::gathered(&on, lib, options, None, To::JudgeDiverted).err().unwrap_or_default();
            refused.extend(wrong.into_iter().filter(|e| !own.contains(e)).map(|mut e| {
                e.reason = format!("with machine `{machine}` lost, on its fallback unit `{}`: {}", unit.name, e.reason);
                e
            }));
        }
        refused
    }

    /// Does what `unstarted` says is still to do ([`Unstarted`]): over `over` (the running compiled
    /// pipeline it takes over from), each producer there compiled anew
    /// from its part here where that differs, with the queues an observation adds, taking over
    /// what it runs, and the queues no longer needed removed (nothing changed where any part
    /// cannot take over); with none, its producers started. A recompile and a switch both
    /// take over so.
    fn finish(&mut self, unstarted: Unstarted, over: Option<&mut CompiledPipeline>) -> Result<(), Vec<Invalid>> {
        let Unstarted { mut split, gated, inputs, lib, joined, .. } = unstarted;
        let (lib, inputs) = (&lib, &inputs[..]);
        let gives = split.gives.take();
        let split_lockstep = std::mem::take(&mut split.lockstep);
        let in_callers = std::mem::take(&mut split.edges);
        match over {
            Some(old) => {
                let asked = !old.labels.asking.none();
                let switch = super::another();
                // Asked before its producers, which hold some, are taken.
                let was = old.input_elements();
                let mut producers = std::mem::take(&mut old.producers);
                let remade = split.remake(&mut producers, lib, &gated.gates, inputs, (&mut *old, &mut *self, switch));
                old.producers = producers;
                let mut taken = remade?;
                let (map, brought) = taken.callers();
                self.take_over(old, &map, &brought, &was, switch);
                self.entering_anew(&old.entering, &old.meetings);
                taken.settle(self);
                self.given_as_said(old, inputs);
                taken.restarted.iter().for_each(|i| self.names_restarted(i.clone()));
                // An input node a producer has only now holds what the caller set before (at one
                // new here or holding other parts, it was given with the rest).
                let held = |set: &&InputSet| was.iter().any(|(n, e)| *n == set.name && self.input_element(n).ok() == Some(e));
                let set: Vec<InputSet> = self.caller.inputs.iter().filter(held).cloned().collect();
                let labels: Vec<_> = set.iter().map(|set| self.entry(&set.name)).collect();
                for p in &mut self.producers {
                    let new = set.iter().zip(&labels).filter(|(set, _)| taken.is_new(p, &set.name)).collect::<Vec<_>>();
                    new.into_iter().for_each(|(set, label)| p.given_before(set, label));
                }
                // A part going on as it was brings what it does to others' readers.
                for run in self.every_far_run() {
                    if let Some(new) = gated.gates.iter().filter_map(gate::Gate::far).find(|new| new.instance() == run.instance()) {
                        run.read_as(new);
                    }
                }
                self.tell_labels(asked);
                split.prune();
                asynchronous::mark_read(&self.feeds, &self.producers, gives.as_ref());
                taken.end(self, switch);
                self.asks().iter().for_each(|(_, s)| s.runs());
            }
            None => {
                self.producers = split.start(lib, &gated.gates, inputs)?;
                self.entering_anew(&[], &[]);
                asynchronous::mark_read(&self.feeds, &self.producers, gives.as_ref());
            }
        }
        let mut shown = vec![None; gated.pipeline.edges.len()];
        for (k, e) in in_callers.into_iter().zip(std::mem::take(&mut self.edges)) {
            shown[k] = Some(e);
        }
        for (k, e) in self.producers.iter().flat_map(|p| &p.edges) {
            shown[*k] = Some(e.clone());
        }
        // What this pipeline's caller's section gives, none of what the old one's did; what waits
        // goes on, on the line both are on.
        if let Some(gives) = gives {
            self.hold_gives(gives);
        }
        self.say_what_replaces(&gated.pipeline, &mut shown);
        // An edge in lockstep is shown as asked, with how it came out within its part.
        for ((e, shown), lockstep) in gated.pipeline.edges.iter().zip(&mut shown).zip(split_lockstep) {
            let (Some(shown), Some(lockstep)) = (shown, lockstep) else { continue };
            shown.lockstep = Some(lockstep.map(|()| {
                let waiting = asynchronous::waiting(e).expect("checked when the pipeline was split");
                std::mem::replace(&mut shown.how, EdgeHow::Asynchronous { waiting })
            }));
        }
        self.edges = gated.show(shown);
        for j in &joined {
            j.reads.iter().flatten().for_each(|&e| self.edges[e].joined = Some(j.join.name.clone()));
        }
        self.joins = joined.into_iter().map(|j| j.join).collect();
        self.not_read();
        Ok(())
    }

    /// The far runs of all its parts.
    pub(super) fn every_far_run(&self) -> impl Iterator<Item = &crate::far::Run> {
        self.far_runs().map(|r| r.run()).chain(self.producers.iter().flat_map(|p| p.far_runs()))
    }

    /// The connections its parts ask far machines over.
    fn asks(&self) -> crate::far::Asked {
        let own = self.far_runs().map(|r| (None, r.run()));
        let producers = self.producers.iter().flat_map(|p| p.far_runs().map(|r| (Some(p.runs_on().instances), r)));
        own.chain(producers).filter_map(|(part, run)| Some((part, run.session()?.clone()))).collect()
    }

    /// What the caller's section gives the producers reading it, if any does.
    pub(crate) fn gives(&self) -> Option<&asynchronous::Gives> {
        self.gives.as_ref().map(|g| &g.0)
    }

    /// The node instances of the pipeline this part has, and its runs of far machines, but for the
    /// input nodes and what arrives.
    pub(crate) fn own_instances(&self) -> BTreeSet<String> {
        let own = |n: &usize| !self.plan.instances[*n].node.is_empty() || self.far_run(*n).is_some();
        (0..self.plan.instances.len()).filter(own).map(|n| self.plan.instances[n].id.clone()).collect()
    }

    /// What it takes from the producers it reads.
    pub(crate) fn feeds(&self) -> &[Feed] {
        &self.feeds
    }

    /// What a pipeline compiled anew from it takes of it as it is compiled ([`Running`]).
    pub(super) fn running(&self) -> Running {
        Running {
            engines: self.engines.clone(),
            producers: self.producers.iter().map(Producer::runs_on).collect(),
            lines: Lines::of(&self.producers, self.gives.as_ref().map(|g| &g.0), self.scheduler.clone()),
            knobs: self.caller.knobs.clone(),
            computes: self.computes.clone(),
            traffic: self.counted.traffic.clone(),
            requests: self.requests.clone(),
            diverted: self.diverted.clone(),
            asks: Some(self.asks()),
        }
    }

    /// Holds what the caller's section gives its readers: the outputs it gives are no outputs of
    /// the pipeline.
    fn hold_gives(&mut self, gives: asynchronous::Gives) {
        let names: HashSet<&String> = gives.names().collect();
        let (given, outputs) = self.outputs.drain(..).partition(|(n, _)| names.contains(n));
        self.outputs = outputs;
        self.gives = Some((gives, given));
        self.gave.clear();
    }

    /// The ends of the whole `pipeline` at which requests stand are those of its pipeline from now
    /// on ([`crate::asking::Standing::ends`]), each with the outputs its readers, in whatever
    /// part, say what they want by; of its own input nodes among them less than all is wanted.
    fn hold_back(&mut self, pipeline: &BuiltPipeline) {
        let mut ends: Vec<(String, Vec<String>)> = vec![];
        for (end, name) in &pipeline.back {
            match ends.iter_mut().find(|e| e.0 == *end) {
                Some((_, all)) => all.push(name.clone()),
                None => ends.push((end.clone(), vec![name.clone()])),
            }
        }
        self.scheduler.asked.ends(&ends);
        self.less = ends.into_iter().map(|e| e.0).filter(|end| !crate::asking::is_asked(end)).collect();
    }

    /// Holds what the node instances of its part `pipeline` say back over their edges: the outputs
    /// they say it by are no outputs of the pipeline; and the ends of it that hear what is asked.
    pub(crate) fn hold_said(&mut self, pipeline: &BuiltPipeline) {
        self.back.clear();
        for (end, name) in &pipeline.back {
            let Some(at) = self.outputs.iter().position(|o| o.0 == *name) else { continue };
            let (_, slot) = self.outputs.remove(at);
            match self.back.iter_mut().find(|b| b.0 == *end) {
                Some((_, all)) => all.push((name.clone(), slot)),
                None => self.back.push((end.clone(), vec![(name.clone(), slot)])),
            }
        }
        let held = pipeline.inputs.iter().map(|i| &i.name).chain(pipeline.instances.iter().map(|n| &n.id));
        self.hears = held.filter(|i| crate::asking::is_asked(i)).cloned().collect();
        self.hears.dedup();
    }

    /// What is asked of its ends is heard by `hearer` from now on.
    pub(crate) fn heard_by(&self, hearer: crate::asking::Hearer) {
        self.hears.iter().for_each(|end| _ = self.scheduler.asked.heard_by(end, hearer.clone()));
    }

    /// Whether a node instance of it hears what is asked of it.
    pub(crate) fn hears_any(&self) -> bool {
        !self.hears.is_empty()
    }

    /// Whether another part asks it for something it has not heard yet: it is to run for it.
    pub(crate) fn is_asked(&self) -> bool {
        self.scheduler.asked.asks(&self.hears)
    }

    /// Whether another request stands at a node instance of it than that heard last, whoever made
    /// it: what is new to it.
    pub(crate) fn is_asked_anew(&self) -> bool {
        self.scheduler.asked.is_new(&self.hears)
    }

    /// It began anew, or may have: what is asked of it is heard again, in its next run, which it is
    /// to make for that where it `runs` so.
    pub(crate) fn hear_again(&self, runs: bool) {
        self.scheduler.asked.again(&self.hears, runs);
    }

    /// Says of the edges of `pipeline` (its gates expanded; `shown`, per edge) whose reader is not
    /// all their source's part runs for that values left untaken are replaced: the caller asks its
    /// own part and sets input nodes, and a part several read runs for any of them.
    fn say_what_replaces(&self, pipeline: &BuiltPipeline, shown: &mut [Option<EdgeShown>]) {
        for (e, shown) in pipeline.edges.iter().zip(shown).filter(|(e, _)| e.timing.is_asynchronous()) {
            let callers = self.gives.as_ref().is_some_and(|(g, _)| g.gives(&e.from.instance)) && self.producers.iter().any(|p| p.has(&e.to.instance));
            if let Some(shown) = shown {
                shown.replaces = callers || self.producers.iter().any(|p| p.gives(&e.from.instance) && p.outruns_a_reader());
            }
        }
    }

    /// A part of a pipeline (the caller's, a producer's), expanded and split, laid out as
    /// [`CompiledPipeline::compile_with`] compiles it, its arrivals, gates and input nodes given,
    /// its node instances
    /// `planned` ([`plan_instances`]), run by `scheduler`, handing `gifts` on to other parts, a
    /// list per thing given (the caller's section: said so by the outputs it computes, all where it
    /// names none), what the views request of the system in `requests`, on the engines `reuse`
    /// where it runs on them, else on those of the other sections (the second), none opened: what
    /// it needs of devices and of other parts, by which what is read is known, and what checks it
    /// then ([`Laid`]): the engines asked for opened, no code made (the node instance objects asked
    /// whether they take words made: [`words_refused`]), every refusal of it but those of `planned`
    /// and those marked in `pipeline` (none where nothing else is), or what makes its objects, its
    /// code and its pipeline. A check that needs what is refused of a node instance passes that
    /// node instance over, and only it. Its making fails only where what is made says so: a
    /// backend's build, a mark read from built code, a gate's link that cannot be opened.
    pub(crate) fn laid<'a>(
        pipeline: &'a BuiltPipeline,
        lib: &'a Library,
        options: Options,
        (arrivals, gates, inputs): Around<'a>,
        reuse: (&[Engine], &'a RefCell<Vec<Engine>>),
        planned: &[Option<Planned>],
        (scheduler, requests, gifts, asked): Among<'a>,
    ) -> Laid<'a> {
        // The caller's section is given the outputs it computes (none named: all); those of its
        // outputs another part reads it computes whatever is asked.
        let callers = asked.is_some();
        let mut computes: Asked = asked.flatten().map(<[String]>::to_vec);
        let given = Given { arrivals, gates, inputs };
        let mut errors = vec![];
        let mut m = make_instances(pipeline, lib, given, reuse, planned);
        let mut edges = bind_edges(&mut m, pipeline, arrivals, &mut errors);
        // The caller's section waits for no disk: refused there
        // ([`super::kept_data::in_the_callers`]).
        let mut keeping = if callers { vec![] } else { super::kept_data::bind(&mut m, &mut errors) };
        let MadeAgain { arriving, over_gates, shadow } = made_again(&mut m, given, &mut edges.late, &mut errors);
        let OverGates { all: over_gates, own: crossed_own, root: crossed_root, lost } = over_gates;
        let far_open = far_open(&m, given, &arriving);
        // The open functions leaving a far machine's part of a pipeline: their state is handed on.
        let handed = |o: &crate::pipeline::Opened| pipeline.outputs.iter().any(|(n, _)| *n == o.name);
        let hands: Vec<(String, asynchronous::Gift)> =
            pipeline.opened.iter().filter(|o| handed(o)).filter_map(|o| Some((o.name.clone(), o.over.as_ref()?.gift()))).collect();
        let Slots { late, copies, ports, writer } = slots(&mut m, &edges.late.stored, &edges.iterated);
        // The node instances of which it is not known what they do or where they run, refused
        // already: an input bound to what is refused, or left without what it needs, or no engine.
        let mut unsure = std::mem::take(&mut edges.unsure);
        unsure.extend(lost);
        unsure.extend((0..m.instances.len()).filter(|&n| m.exec[n].is_empty()));
        for (n, instance) in m.instances.iter_mut().enumerate() {
            // A late edge whose node instances were refused as they were made.
            for b in instance.bound.iter_mut().filter(|b| **b == Some(LATE)) {
                *b = None;
                unsure.insert(n);
            }
        }
        offers(&mut m, &ports, &pipeline.unoffered);
        let mut outputs = outputs(&m, pipeline, &mut unsure, &mut errors);
        let observed = observed(&m, pipeline, &edges, &crossed_root, &arriving, &mut outputs, &mut unsure, &mut errors);
        let Edges { mut iterated, ends, .. } = edges;
        let within = |e: &crate::pipeline::EdgeSpec| e.timing.is_asynchronous() && !arrivals.iter().any(|a| a.instance == e.from.instance);
        let across: HashSet<(usize, usize)> = pipeline.edges.iter().zip(&ends).filter(|(e, _)| within(e)).filter_map(|(_, end)| *end).collect();
        // An input whose start is left unbound by what is refused starts no rounds.
        iterated.retain(|it| m.instances[it.input.0].bound[it.input.1].is_some());
        let Making { instances, mut objects, mut exec, engines, slot_count, empty, feature_own, mut misfits, homeless, .. } = m;
        // A gate on an edge hands on what it reads; a far machine's run makes what it gives.
        let is_gate = |n: &NodeInstance| matches!(SystemInstance::of(given, &n.id), Some(SystemInstance::Gate(g)) if given.gates[g].far().is_none());
        let mut hands_on: HashSet<usize> = (0..instances.len()).filter(|&n| is_gate(&instances[n])).collect();
        let mut plan = Plan {
            instances,
            writer,
            late,
            copies,
            ports,
            shadow,
            empty,
            inline: HashSet::new(),
            for_machine: options.for_machine,
            fold: options.fold,
            caches: lib.apis().iter().map(|(_, api)| api.cache).collect(),
        };
        let mut states: Vec<InstanceState> = plan
            .instances
            .iter()
            .enumerate()
            .map(|(n, instance)| InstanceState {
                // A node instance writing state is never split: its one engine.
                owner: exec[n]
                    .first()
                    .copied()
                    .filter(|&e| !engines[e].facts.native && instance.decl.functions.iter().any(|f| f.writes_state())),
                ..InstanceState::default()
            })
            .collect();
        let (first, refused) = pieces_first(&plan, pipeline);
        errors.extend(refused);
        let after = [given_after(&plan, &over_gates), far_after(&plan, &far_open, &arriving), first].concat();
        let ((full, blocks), refused) = order(&plan, &iterated, &after, sized_after(&plan, given, &hands_on), &unsure);
        errors.extend(refused);
        let (mut rounds, refused) = rounds_of(&plan, &iterated, blocks, &outputs);
        errors.extend(refused);
        // What the part itself reads beside its functions' reads: what rounds feed back, what open
        // functions handed over gates and machines are made over, the outputs asked for, and what is
        // observed (what observes open functions reads their value, as the outputs are read).
        let mut handed = Taken::default().and(rounds.iter().flat_map(|r| &r.fed).map(|f| f.slot));
        over_gates.iter().for_each(|c| handed.open(&plan, &c.closure, &c.values));
        handed.slots.extend(keeping.iter().map(|k| plan.instances[k.instance].slots[k.output]));
        // One made of what another gives back is read after it.
        keeping.sort_by_key(|k| full.iter().position(|c| c.0 == k.instance));
        let far = far_open.iter().flat_map(|o| &o.gifts).map(|g| &g.1);
        hands.iter().map(|h| &h.1).chain(far).for_each(|g| handed.gift(&plan, g));
        let given_on = |name: &String| gifts.iter().copied().flatten().any(|g| g.stored() == Some(name));
        let said_back = |name: &String| pipeline.back.iter().any(|(_, o)| o == name);
        let asked_for = |o: &&(String, usize)| !given_on(&o.0) && (said_back(&o.0) || computes.as_ref().is_none_or(|c| c.contains(&o.0)));
        let own = handed.and(outputs.iter().filter(asked_for).map(|o| o.1)).and(observed.iter().map(|o| plan.instances[o.1.0].slots[o.1.1]));
        // What nothing reads is asked nowhere whether it can run where it stands; what only an
        // output not asked for reads is, as that may be asked for as the pipeline runs.
        let any = gifts.iter().fold(own.clone(), |any, g| any.given(&plan, &outputs, g)).and(outputs.iter().map(|o| o.1));
        let needs = |taken: &Taken| Needs::of(&plan, &exec, &arriving, taken);
        let laid = (needs(&own), gifts.iter().map(|g| needs(&own.clone().given(&plan, &outputs, g))).collect());
        let open = (0..engines.len()).filter(|&e| engines[e].opened().is_some()).collect();
        let check = move |demand: &Demand| {
            let made = || gifts.iter().zip(&demand.made).filter(|g| *g.1).map(|g| *g.0);
            let kept = match demand.idle {
                true => Taken::default(),
                false => made().fold(own, |kept, g| kept.given(&plan, &outputs, g)),
            };
            // A producer computes what it makes of what it gives, that alone.
            if !callers && demand.made.contains(&false) {
                computes = Some(made().flatten().filter_map(asynchronous::Gift::stored).cloned().collect());
            }
            // What is read stands on open devices; a node instance on one that cannot be opened
            // runs on nothing known.
            for (&e, readers) in &demand.open {
                let Err(why) = engines[e].open() else { continue };
                let names = readers.iter().map(|&n| plan.instances[n].id.as_str()).collect::<Vec<_>>();
                errors.push(super::not_opened(engines[e].device, engines[e].api, why, &names));
                for &n in readers {
                    (exec[n], states[n].owner) = (vec![], None);
                    unsure.insert(n);
                }
            }
            let full = if demand.idle { vec![] } else { full };
            let used = used(&plan, &any);
            misfits.retain(|(n, _)| used.iter().any(|c| c.0 == *n));
            unsure.extend(misfits.iter().map(|u| u.0).filter(|n| homeless.contains(n)));
            let ((mut native_open, shadow_engines, wanted), mut misplaced) = place(&plan, &engines, &exec, &states, &unsure, &used);
            misplaced.append(&mut misfits);
            let wanted = wanted.into_iter().filter(|(n, _)| !unsure.contains(n)).collect();
            misplaced.extend(words_refused(wanted, &mut objects, &plan.instances, given));
            // What cannot run where it stands and is used for a feature alone is refused for it.
            let needed_for = if misplaced.is_empty() { vec![] } else { used_for(&plan, &any) };
            let (misplaced, unplaced): (Vec<usize>, Vec<Invalid>) = misplaced
                .into_iter()
                .map(|(n, mut e)| {
                    let features: Vec<&str> = needed_for.iter().filter(|f| e.why.unfit() && f.1.contains(&n)).map(|f| f.0).collect();
                    if !features.is_empty() {
                        let what = if features.len() == 1 { "the feature" } else { "the features" };
                        e.reason = format!("{}; it runs for {what} {} alone", e.reason, crate::features::named(features));
                    }
                    (n, e)
                })
                .unzip();
            errors.extend(unplaced);
            // What nothing reads is written nowhere, and joined over no rounds.
            let (read, states_read) = match demand.idle {
                true => Default::default(),
                false => mark_unread(&mut plan, &full, &kept),
            };
            rounds.iter_mut().for_each(|r| r.collect.retain(|c| read.contains(&c.0)));
            // What arrives where nothing reads it is not taken.
            let heard = heard(&plan, &arriving, &read, &states_read);
            let (scheduler, requests) = (scheduler.clone(), requests.clone());
            // Where the calls of the node instances the pipeline placed run; the system's own run
            // where their part does.
            let place = |spec: &crate::pipeline::InstanceSpec| {
                SystemInstance::of(given, &spec.id).is_none().then(|| (spec.id.clone(), scheduler.placed(&spec.id, spec.unit.as_deref(), callers)))
            };
            let by_id: HashMap<String, Placed> = pipeline.instances.iter().filter_map(place).collect();
            let places: Vec<Option<Placed>> = plan.instances.iter().map(|n| by_id.get(&n.id).cloned()).collect();
            // Where each member of a work group runs its share of a node instance on the group.
            let shared = |spec: &crate::pipeline::InstanceSpec| {
                let group = pipeline.topology.unit(spec.unit.as_deref()?).filter(|u| u.is_group())?;
                let members = group.members.iter().map(|m| scheduler.placed(&spec.id, Some(m), false)).collect();
                Some((spec.id.clone(), members))
            };
            let by_id: HashMap<String, Vec<Placed>> = pipeline.instances.iter().filter_map(shared).collect();
            let members: Vec<Vec<Placed>> = plan.instances.iter().map(|n| by_id.get(&n.id).cloned().unwrap_or_default()).collect();
            let marks: HashMap<(usize, usize), bool> = pipeline
                .edges
                .iter()
                .zip(&ends)
                .filter_map(|(e, end)| Some(((*end)?, e.timing.fuse()?)))
                .collect();
            let on = options.fuse;
            // The marks asked, as it stands before any build: whether an edge fuses
            // needs both its ends known and placed (not the order, which decides of open functions
            // alone), so nothing is said of one at a node instance refused.
            let refused: HashSet<usize> = unsure.iter().copied().chain(misplaced).collect();
            let (inline, why) = fusions(&plan, &engines, &exec, &marks, on, (&full, &kept), (&refused, &places));
            let known = |&(_, (n, i)): &(_, (usize, usize))| {
                let writer = plan.instances[n].bound[i].and_then(|s| plan.writer.get(&s));
                !refused.contains(&n) && writer.is_some_and(|w| !refused.contains(&w.0))
            };
            let marked: Vec<_> = bound(pipeline, &ends).into_iter().filter(known).collect();
            let shown = edge_report(&plan, &engines, &exec, pipeline, &marked, &inline, &why);
            errors.extend(check_marks(&marked, &shown, options.fuse).err().into_iter().flatten());
            if !errors.is_empty() || !unsure.is_empty() {
                return Err(errors);
            }
            let shadow_copy = shadow_copies(&plan, &full, &rounds, &states, &shadow_engines);
            let opened = engines.clone();
            // Functions running apart from their node instance's others need no object of the node
            // where the part runs none of them (what they say has no hearer), nor where each is
            // called on the one beside it.
            let run = if demand.idle || pipeline.halves.is_empty() { vec![] } else { used_and_read(&plan, &kept).0 };
            for (n, instance) in plan.instances.iter_mut().enumerate() {
                let functions = 0..instance.decl.functions.len();
                if pipeline.half(&instance.id).is_none() || instance.decl.apart().len() < functions.len() {
                    continue;
                }
                let own = |f: usize| feature_own.iter().find(|(call, _)| *call == (n, f)).map_or(f, |o| o.1);
                let on_beside = |f: usize| instance.decl.beside.as_ref().is_some_and(|(first, _)| own(f) >= *first);
                if functions.clone().all(|f| !run.contains(&(n, f)) || on_beside(f)) {
                    super::system::stands_uncalled(&mut instance.decl);
                }
            }
            let make = move |pipeline: &BuiltPipeline, lib: &Library, (arrivals, gates, inputs): Around| {
                let given = Given { arrivals, gates, inputs };
                // The node instance objects not made for a check; a gate's link that cannot be
                // opened is a failure of the machine's network, no fault of the pipeline.
                let mut made = vec![];
                let mut refused = vec![];
                for (object, instance) in objects.into_iter().zip(&plan.instances) {
                    match object.make(instance, given) {
                        Ok(object) => made.push(object),
                        Err(e) => refused.push(e),
                    }
                }
                if !refused.is_empty() {
                    return Err(refused);
                }
                let mut dynamic = made;
                let arrives = |n: usize| arrivals.iter().any(|a| a.instance == plan.instances[n].id);
                let crossed_once = match !arrivals.is_empty() && (0..dynamic.len()).all(|n| hands_on.contains(&n) || arrives(n)) {
                    true => hands_on.iter().copied().filter(|&n| crate::gate::sends(&*dynamic[n])).collect(),
                    false => HashSet::new(),
                };
                let stored = |n: &usize| plan.instances[*n].decl.functions.iter().all(|f| f.domain != Domain::Open);
                let holds = |n: &usize| arrivals.iter().any(|a| a.holds && a.instance == plan.instances[*n].id);
                let holding = (0..dynamic.len()).filter(holds).filter(stored).collect();
                hands_on.extend((0..dynamic.len()).filter(|&n| dynamic[n].hands_on()));
                let handles = handles(&plan, &engines, &exec, &states, &dynamic, &mut native_open, observed);
                let bound = bound(pipeline, &ends);
                let (inline, why) = fusions(&plan, &engines, &exec, &marks, on, (&full, &kept), (&HashSet::new(), &places));
                let edges = edge_report(&plan, &engines, &exec, pipeline, &bound, &inline, &why);
                check_marks(&bound, &edges, options.fuse)?;
                let schedule = fused_schedule(&plan, &inline, &full, &kept);
                let host_reads = host_reads(&plan, &exec, &engines, &schedule, &native_open, &outputs, &rounds, options.join_on_device);
                let form = FusedCode { inline, host_reads, schedule };
                plan.inline = form.inline.clone();
                // A back end's own failure to build.
                let keys = to_build(&plan, &exec, &engines, &form);
                let (built, build_costs) = build_now(&plan, &engines, keys)?;
                // A node instance made by other than its node's code: wrapped, substituted.
                let unfit = unfit(&engines, &mut dynamic, &built);
                if !unfit.is_empty() {
                    let mut unfit: Vec<usize> = unfit.into_iter().collect();
                    unfit.sort_unstable();
                    return Err(unfit.into_iter().map(|m| Invalid::new(Why::Part, &plan.instances[m].id, unfit_why())).collect());
                }
                let known = super::Known::of(&plan, arrivals);
                let compiled = CompiledPipeline {
                    timers: super::timers::Timers::new(&plan, &dynamic),
                    told: super::told::Told::new(&plan, &dynamic),
                    plan,
                    dynamic,
                    exec,
                    places,
                    members,
                    mates: HashMap::new(),
                    beside: HashMap::new(),
                    pieces: HashMap::new(),
                    scheduler,
                    engines,
                    schedule: form.schedule,
                    rounds,
                    keys: HashMap::new(),
                    native_open,
                    shadow_engines,
                    shadow_copy,
                    empty_now: HashSet::new(),
                    left_out: HashMap::new(),
                    arrived_but: vec![],
                    news: crate::asynchronous::News { given: true, arrived: vec![] },
                    takes_nothing: false,
                    held_only: false,
                    own_waits: false,
                    turns: super::turns::Turns::default(),
                    began: None,
                    stands: super::gone_on::Stands::default(),
                    own_fn: arriving.iter().flat_map(|a| a.own.iter().copied()).chain(crossed_own).chain(feature_own).collect(),
                    over_gates,
                    far_open,
                    hands,
                    given: HashMap::new(),
                    given_knobs: HashMap::new(),
                    kept_instances: HashSet::new(),
                    arrived_root: arriving.iter().flat_map(|a| a.shadows.iter().map(move |&s| (s, a.root))).collect(),
                    arriving,
                    slots: (0..slot_count).map(|_| Slot::default()).collect(),
                    numbers: vec![None; slot_count],
                    starting: HashSet::new(),
                    last: (0..slot_count).map(|_| Slot::default()).collect(),
                    scratch: vec![vec![]; slot_count],
                    read: HashMap::new(),
                    outputs_read: 0,
                    words_copied: 0,
                    shares: HashMap::new(),
                    unwanted: HashSet::new(),
                    host_reads: form.host_reads,
                    outputs,
                    across,
                    hands_on,
                    crossed_once,
                    holding,
                    handles,
                    source: Source::Part,
                    features: vec![],
                    apart: vec![],
                    unread: vec![],
                    entering: vec![],
                    meetings: vec![],
                    edge_of: vec![],
                    joins: vec![],
                    built,
                    number: super::another(),
                    ahead: vec![],
                    building: None,
                    states,
                    emit_room: HashMap::new(),
                    there: HashMap::new(),
                    lent: HashMap::new(),
                    round: 0,
                    waits: 0,
                    uploaded: 0,
                    downloaded: 0,
                    rounds_run: 0,
                    runs_of_calls: 0,
                    times: vec![],
                    parts: vec![],
                    shot: None,
                    host_words: HashMap::new(),
                    edges,
                    options,
                    running: vec![],
                    submitted: vec![],
                    inside: None,
                    failed: None,
                    half_changed: false,
                    producers: vec![],
                    feeds: asynchronous::feeds(arrivals, &heard),
                    gives: None,
                    gave: HashMap::new(),
                    back: vec![],
                    hears: vec![],
                    less: vec![],
                    known,
                    labels: super::Labels::default(),
                    keeping,
                    caller: CallerSet::default(),
                    counted: Counted { build_costs, ..Counted::default() },
                    lib: lib.clone(),
                    unchanged: Default::default(),
                    requests,
                    switch: None,
                    computes,
                    asking: Default::default(),
                    diverted: vec![],
                    diverting: None,
                    _alive: super::aside::Alive::new(),
                };
                Ok(compiled)
            };
            Ok(Checked { engines: opened, make: Box::new(make) })
        };
        Laid { own: laid.0, gives: laid.1, open, check: Box::new(check) }
    }
}

/// A part of a pipeline laid out, no device opened for it ([`CompiledPipeline::laid`]).
pub(crate) struct Laid<'a> {
    /// What it needs to run at all, and to make each thing it gives too.
    pub(crate) own: Needs,
    pub(crate) gives: Vec<Needs>,
    /// Its engines open already.
    pub(crate) open: HashSet<usize>,
    /// What checks it, what is read of it known.
    pub(crate) check: Check<'a>,
}

/// What some of a part needs: the engines it runs on, each with the node instances running there,
/// and the arriving node instances it reads, by name, each with the output read (its index).
pub(crate) struct Needs {
    pub(crate) engines: BTreeMap<usize, BTreeSet<usize>>,
    pub(crate) heard: HashSet<(String, usize)>,
}

impl Needs {
    /// Of what runs where `taken` is taken of `plan`, its node instances on the engines `exec`.
    fn of(plan: &Plan, exec: &[Vec<usize>], arriving: &[Arriving], taken: &Taken) -> Needs {
        let (runs, read, states) = used_and_read(plan, taken);
        let mut engines: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for n in runs.into_iter().map(|c| c.0) {
            exec[n].iter().for_each(|&e| _ = engines.entry(e).or_default().insert(n));
        }
        Needs { engines, heard: heard(plan, arriving, &read, &states) }
    }
}

/// The outputs of arriving node instances something reads, where the slots `read` and the states of
/// the node instances
/// `states` are: themselves or as the node instances made again for the open functions arriving
/// there.
fn heard(plan: &Plan, arriving: &[Arriving], read: &HashSet<usize>, states: &HashSet<usize>) -> HashSet<(String, usize)> {
    let of_instance = |n: usize| {
        let instance = &plan.instances[n];
        let is_read = move |s: &usize| states.contains(&n) || read.contains(s);
        instance.slots.iter().enumerate().filter(move |(_, s)| is_read(s)).map(|(port, _)| (instance.id.clone(), port))
    };
    let mut heard: HashSet<(String, usize)> = (0..plan.instances.len()).flat_map(of_instance).collect();
    let made_again = arriving.iter().filter(|a| a.shadows.iter().any(|&s| of_instance(s).next().is_some()));
    heard.extend(made_again.filter_map(|a| a.tap.arriving().map(|(instance, port)| (instance.to_string(), port))));
    heard
}

/// What is asked of a part laid out, once what is read of every part is known
/// ([`crate::asynchronous::demanded`]).
#[derive(Default)]
pub(crate) struct Demand {
    /// The engines to open, each with the node instances read that run there.
    pub(crate) open: BTreeMap<usize, BTreeSet<usize>>,
    /// Per thing it gives, whether it makes it: what is read, and all it can of a part nothing is
    /// read of.
    pub(crate) made: Vec<bool>,
    /// Whether it makes nothing, and so need not run: nobody reads what it gives.
    pub(crate) idle: bool,
}

/// What a part has of the pipeline's others ([`CompiledPipeline::laid`]): what runs it, what the
/// views request, what it gives, a list per source, and what the caller's section is asked for (a
/// producer's: none).
pub(crate) type Among<'a> =
    (&'a Arc<Scheduler>, &'a Arc<Requests>, Vec<&'a [asynchronous::Gift]>, Option<CallersAsked<'a>>);

/// What checks a part laid out, what is read of it known.
type Check<'a> = Box<dyn FnOnce(&Demand) -> Result<Checked, Vec<Invalid>> + 'a>;

/// What the caller's section is asked to compute ([`CompiledPipeline::laid`]): the outputs asked
/// for (all where none are named).
pub(crate) type CallersAsked<'a> = Option<&'a [String]>;

/// The arrivals, gates and input nodes of a part of a pipeline ([`CompiledPipeline::laid`]).
pub(crate) type Around<'a> = (&'a [Arrival], &'a [gate::Gate], &'a [crate::input::Input]);

/// A part of a pipeline checked ([`Laid`]): the engines it runs on, those read opened, and what
/// makes its objects, its code and its pipeline, given the part again.
pub(crate) struct Checked {
    pub(crate) engines: Vec<Engine>,
    pub(crate) make: Make,
}

/// What makes a checked part's objects, code and pipeline ([`Checked`]).
pub(crate) type Make = Box<dyn FnOnce(&BuiltPipeline, &Library, Around) -> Result<CompiledPipeline, Vec<Invalid>> + Send>;

/// What must run before what for the pieces a work group's members write of a type stating no
/// split, kept as pieces: a node instance on a group of the same members, each member reading its
/// own, before any other reader (what joins them) takes them all. Each pair: the later call, the
/// earlier; per edge. A member reading its own piece and, directly or through others, what is
/// made of the reader taking them all cannot be ordered so: refused, naming both reads.
fn pieces_first(plan: &Plan, pipeline: &BuiltPipeline) -> (Vec<(Call, Call)>, Vec<Invalid>) {
    let group = |s: &crate::pipeline::InstanceSpec| pipeline.topology.unit(s.unit.as_deref()?).filter(|u| u.is_group());
    let by_id: HashMap<&str, &Vec<String>> = pipeline.instances.iter().filter_map(|s| Some((s.id.as_str(), &group(s)?.members))).collect();
    let on: Vec<Option<&Vec<String>>> = plan.instances.iter().map(|n| by_id.get(n.id.as_str()).copied()).collect();
    // Per slot of pieces, its readers on a group of its writer's members, and the others.
    let mut readers: HashMap<usize, [Vec<usize>; 2]> = HashMap::new();
    for (m, instance) in plan.instances.iter().enumerate() {
        for &slot in instance.bound.iter().flatten() {
            let Some(&(w, _)) = plan.writer.get(&slot) else { continue };
            if on[w].is_none() || !plan.ports[slot].splittings.is_empty() || plan.late.contains_key(&slot) {
                continue;
            }
            readers.entry(slot).or_default()[usize::from(on[m] != on[w])].push(m);
        }
    }
    if readers.values().all(|[each, all]| each.is_empty() || all.is_empty()) {
        return (vec![], vec![]);
    }
    let calls = |n: usize| (0..plan.instances[n].decl.functions.len()).map(move |f| (n, f));
    let before = super::order::read_before(plan);
    // Whether a call of node instance `e` runs after one of node instance `a` by what it reads.
    let reads_of = |e: usize, a: usize| calls(e).any(|c| before(c).iter().any(|b| b.0 == a));
    let mut after = vec![];
    let mut refused = vec![];
    let mut slots: Vec<_> = readers.iter().collect();
    slots.sort_unstable_by_key(|s| s.0);
    for (&slot, [each, all]) in slots {
        for (&a, &e) in all.iter().flat_map(|a| each.iter().map(move |e| (a, e))) {
            if reads_of(e, a) {
                refused.push(made_of_the_join(plan, (slot, e, a), &before));
                continue;
            }
            after.extend(calls(a).flat_map(|later| calls(e).map(move |earlier| (later, earlier))));
        }
    }
    (after, refused)
}

/// Why member node instance `e` cannot read its own piece of `slot` and also what is made of node
/// instance `a` taking all the pieces ([`pieces_first`]): its two reads by name.
fn made_of_the_join(plan: &Plan, (slot, e, a): (usize, usize, usize), before: &impl Fn(Call) -> HashSet<Call>) -> Invalid {
    let instance = &plan.instances[e];
    let input = |i: usize| instance.decl.inputs[i].name.to_string();
    let own = instance.bound.iter().position(|s| *s == Some(slot)).map_or_else(String::new, input);
    let of_join = |s: usize| plan.writer.get(&s).is_some_and(|&w| w.0 == a || before(w).iter().any(|b| b.0 == a));
    let other = instance.bound.iter().position(|s| s.is_some_and(|s| s != slot && of_join(s))).map_or_else(String::new, input);
    let (writer, taker) = (&plan.instances[plan.writer[&slot].0].id, &plan.instances[a].id);
    Invalid::new(
        Why::Conflict,
        &instance.id,
        format!(
            "reads on `{own}` the piece its own member of `{writer}` wrote, and on `{other}` what is made of `{taker}` \
             taking all those pieces: they are taken whole once every member read its own, so no member reads what \
             comes of them"
        ),
    )
}
