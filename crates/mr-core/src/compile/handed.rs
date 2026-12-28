//! Another pipeline taken by a running compiled pipeline.
//!
//! Handed a pipeline ([`CompiledPipeline::take_pipeline`]), the compiled pipeline compiles it
//! beside itself, on its engines and any more it needs, for the outputs asked for, and runs on
//! until it is ready, its builds with it (waited for by a deterministic one:
//! [`Options`](super::Options)); it then takes over what runs, between two runs, as a switch does
//! ([`super::switch`]). Node instances are the same by their names: one of the same node reading
//! the same keeps its object and its state, and the late values of its outputs go on, whatever
//! outputs the pipeline has. What is made otherwise (another node, another edge into it) starts
//! over with all made of it, over late edges too; a node instance only the new pipeline has starts
//! as compiled, one only the old one has is dropped. The input nodes filling state that starts are
//! named ([`CompiledPipeline::restarted`]). The knobs and inputs set stay set, over what the
//! pipeline says, and so do the features switched; what was set at a node instance the pipeline has
//! not is forgotten, one of that name handed later another node instance. The set it states as
//! switchable is its own.
//!
//! Work is linear in what is handed: one compile a pipeline, made again where a node instance's
//! knob or a switch changed what it was compiled with. One handed while another is compiled
//! replaces it.
//!
//! What cannot be taken over is refused, saying why, and the pipeline runs on as it was
//! ([`CompiledPipeline::took_pipeline`]): a pipeline refused itself, one of other units (what runs
//! is placed on them) or with something else on a far machine (which runs what its own source puts
//! there, held to it by both ends, [`crate::far`]: it is handed no pipeline; what stands on a
//! machine lost runs here, [`super::diverted`], and may be anything), and what keeps its state
//! where it cannot be copied from and would have to be made anew. A renderer made of the pipeline
//! can still run it, its state lost.
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use crate::{Library, input::Input, of_system::Requests, renderer::Knob, pipeline::BuiltPipeline};
use super::{Invalid, CompiledPipeline, Source, aside::Aside, compiled::{Beside, Running}, switch::{Combination, Member, Switches}};

/// A pipeline handed, not taken over yet.
pub(super) struct Handed {
    pipeline: Box<BuiltPipeline>,
    /// The library it is compiled with.
    lib: Library,
    /// The pipeline of it being compiled; none before its first compile, or where what it was
    /// compiled with changed.
    compiling: Option<Compiling>,
}

/// What a pipeline handed is compiled with: where the switches lead, the knobs set on node
/// instances.
pub(super) type With = (Option<Combination>, Vec<Knob>);

/// The compiled pipeline of a pipeline handed and the switchable set it states, or why there is
/// none.
pub(super) type Made = Result<(Beside, Vec<Member>), Vec<Invalid>>;

/// A pipeline handed being compiled in the background.
pub(super) struct Compiling {
    pub(super) with: With,
    /// The pipeline, its features requested as switched.
    pub(super) pipeline: BuiltPipeline,
    pub(super) arrive: Receiver<Made>,
    /// The thread compiling it.
    _aside: Aside,
}

/// The pipeline of `pipeline` compiled beside one running, with the switchable set it states; its
/// members checked too. The node instances of `outer` refused where they are generators.
fn beside(pipeline: &BuiltPipeline, lib: &Library, options: super::Options, running: Running, outer: Option<&BuiltPipeline>) -> Made {
    let (set, mut refused) = super::switch::stated(pipeline, lib);
    let made = CompiledPipeline::compiled_beside(pipeline, lib, options, running, outer);
    match made {
        Ok(made) if refused.is_empty() => {
            refused = super::switch::unswitchable(pipeline, lib, options, &set);
            if refused.is_empty() { Ok((made, set)) } else { Err(refused) }
        }
        Ok(_) => Err(refused),
        Err(e) => Err(e.into_iter().chain(refused).collect()),
    }
}

/// Whether `pipeline` has a node instance or an input node `name`: what is set there stays set over
/// it.
pub(crate) fn has(pipeline: &BuiltPipeline, name: &str) -> bool {
    pipeline.instances.iter().any(|n| n.id == name) || pipeline.inputs.iter().any(|i| i.name == name)
}

impl CompiledPipeline {
    /// Takes `pipeline` over (module doc): at once where the pipeline is deterministic, else before
    /// the first run fed after it is compiled ([`CompiledPipeline::before_fed`]).
    /// [`CompiledPipeline::finish_builds`] waits for it.
    /// [`CompiledPipeline::took_pipeline`] tells when it did, or why not.
    pub fn take_pipeline(&mut self, pipeline: &BuiltPipeline) {
        self.take_pipeline_in(pipeline, &self.lib.clone());
    }

    /// [`CompiledPipeline::take_pipeline`], `pipeline` compiled with `lib`: another run of its
    /// pipeline may define other nodes ([`crate::pipeline::Builder::library`]).
    pub fn take_pipeline_in(&mut self, pipeline: &BuiltPipeline, lib: &Library) {
        self.caller.took = None;
        self.caller.handed = Some(Handed { pipeline: Box::new(pipeline.clone()), lib: lib.clone(), compiling: None });
        self.follow_lost(None, false);
        self.follow_handed(false);
    }

    /// Whether the pipeline last handed ([`CompiledPipeline::take_pipeline`]) took over, or why it
    /// did not, since this was last asked; none while it is compiled. Asking takes it.
    pub fn took_pipeline(&mut self) -> Option<Result<(), String>> {
        self.caller.took.take()
    }

    /// Whether a pipeline handed is being compiled.
    pub(crate) fn awaits_pipeline(&self) -> bool {
        self.caller.handed.is_some()
    }

    /// Whether the pipeline handed has output `name`.
    pub(super) fn awaits_output(&self, name: &str) -> bool {
        self.caller.handed.as_ref().is_some_and(|h| h.pipeline.outputs.iter().any(|o| o.0 == name))
    }

    /// The pipeline that took over since this was last asked, with what it is compiled with: what
    /// makes this pipeline again.
    pub(crate) fn makes_again(&mut self) -> Option<(BuiltPipeline, Library, super::Options)> {
        let taken = self.caller.taken.take()?;
        Some((*taken, self.lib.clone(), self.options))
    }

    /// Follows the pipeline handed (module doc): taken over where it is ready, compiled where it
    /// is not being, or no longer with what is set. After what is to run without a machine lost,
    /// where that is compiled. `now`: waited for in any case.
    pub(super) fn follow_handed(&mut self, now: bool) {
        if self.diverting.is_some() {
            return;
        }
        let Some(mut handed) = self.caller.handed.take() else { return };
        if let Some(f) = &self.failed {
            return self.caller.took = Some(Err(format!("the pipeline failed: {f}")));
        }
        loop {
            let with = self.compiled_with();
            let compiling = match handed.compiling.take().filter(|c| c.with == with) {
                Some(c) => c,
                None => match self.compile_handed(&handed.pipeline, &handed.lib, with.clone()) {
                    Ok(c) => c,
                    Err(e) => return self.caller.took = Some(Err(e)),
                },
            };
            let arrived = match now || self.options.deterministic {
                true => compiling.arrive.recv().map_err(|_| TryRecvError::Disconnected),
                false => compiling.arrive.try_recv(),
            };
            let made = match arrived {
                Ok(made) => made,
                Err(TryRecvError::Empty) => {
                    handed.compiling = Some(compiling);
                    self.caller.handed = Some(handed);
                    return;
                }
                Err(TryRecvError::Disconnected) => return self.caller.took = Some(Err("the thread compiling it ended".into())),
            };
            let took = match made {
                // A producer came or went meanwhile: compiled again beside those there now.
                Ok((made, _)) if !made.goes_on(&self.running()) => continue,
                Ok((made, set)) => self.become_handed(made, set, &compiling.pipeline),
                Err(e) => Err(super::said(&e)),
            };
            // A far machine found lost by being told of it is run without, and it takes over beside that.
            if took.is_err() && self.finds_lost() {
                self.follow_lost(None, true);
                if self.failed.is_none() {
                    continue;
                }
            }
            if took.is_ok() {
                self.caller.taken = Some(handed.pipeline);
            }
            return self.caller.took = Some(took);
        }
    }

    /// What a pipeline handed is compiled with now. A knob of an input node is its value's, set
    /// on it as it runs, but for those switched.
    pub(super) fn compiled_with(&self) -> With {
        let of_input = |instance: &str| self.input_element(instance).is_ok() || self.switched_away(instance);
        let knobs = self.caller.knobs.iter().filter(|k| !of_input(&k.0)).cloned().collect();
        (self.switch.as_ref().map(|s| s.heading()), knobs)
    }

    /// Compiles `pipeline` in the background, beside this pipeline, or says why it cannot take
    /// over whatever it compiles to.
    fn compile_handed(&self, pipeline: &BuiltPipeline, lib: &Library, with: With) -> Result<Compiling, String> {
        let Source::BuiltPipeline(present) = &self.source else {
            return Err("a producer's pipeline takes what the pipeline holding the run takes".into());
        };
        if present.topology != pipeline.topology {
            return Err("it has other units than those what runs is placed on".into());
        }
        let pipeline = self.as_switched(pipeline);
        let there = |g: &BuiltPipeline, lib: &Library, m: &str| crate::far::cut(g, lib, m).ok();
        // What it runs without runs here, whatever the pipeline puts there.
        let runs = |m: &&str| !self.diverted.iter().any(|l| l.machine == *m);
        let mut machines = present.topology.far_machines().into_iter().filter(runs);
        if let Some(m) = machines.find(|m| there(present, &self.lib, m) != there(&pipeline, lib, m)) {
            return Err(format!("it runs something else on far machine `{m}`, whose state stays with its pipeline there"));
        }
        self.compile_aside(pipeline, lib, with, Running { computes: self.asked(), ..self.running() }, true)
    }

    /// Compiles `pipeline` of `lib`, its features requested as switched, in the background with
    /// `running`;
    /// `own`: a pipeline of the caller's, whose node instances are refused where they are
    /// generators.
    pub(super) fn compile_aside(&self, pipeline: BuiltPipeline, lib: &Library, with: With, running: Running, own: bool) -> Result<Compiling, String> {
        let (lib, options) = (lib.clone(), self.options);
        let (send, arrive) = channel();
        let given = pipeline.clone();
        let aside = Aside::begin("a pipeline handed compiled", move || {
            let _ = send.send(beside(&given, &lib, options, running, own.then_some(&given)));
        });
        let aside = aside.map_err(|e| format!("no thread to compile it on: {e}"))?;
        Ok(Compiling { with, pipeline, arrive, _aside: aside })
    }

    /// Takes `pipeline` over at once, waiting for its compile: the one it runs, but for what is
    /// observed or told of its input nodes. A pipeline handed goes on being awaited.
    pub(super) fn take_now(&mut self, pipeline: &BuiltPipeline) -> Result<(), String> {
        self.follow_lost(None, true);
        let pipeline = self.as_switched(pipeline);
        let running = Running { computes: self.asked(), ..self.running() };
        let (new, set) = beside(&pipeline, &self.lib, self.options, running, None).map_err(|e| super::said(&e))?;
        self.become_handed(new, set, &pipeline)
    }

    /// Becomes `new`, compiled of `pipeline` stating the switchable set `set`, which takes over
    /// what runs; refused where it cannot, this pipeline unchanged.
    pub(super) fn become_handed(&mut self, new: Beside, set: Vec<Member>, pipeline: &BuiltPipeline) -> Result<(), String> {
        let mut new = new.takes_over(self).map_err(|e| super::said(&e))?;
        // What was compiled for other outputs asked for is of the pipeline before.
        std::mem::swap(&mut new.asking, &mut self.asking);
        new.asking.forget();
        new.caller.knobs.retain(|k| has(pipeline, &k.0));
        new.caller.waiting.knobs.retain(|k| has(pipeline, &k.0));
        // The node instances of a machine it runs without are of this one.
        let Source::BuiltPipeline(made) = &new.source else { unreachable!("made of a pipeline") };
        new.requests.follow(Requests::of(made, &new.lib).0);
        for (instance, knob, value) in &new.caller.knobs {
            // One of a view the pipeline has not is requested by nothing.
            let _ = new.requests.set(instance, knob, *value);
        }
        if !set.is_empty() {
            let (lib, options) = (new.lib.clone(), new.options);
            new.switch = Some(Box::new(Switches::start(&new, set, pipeline, options, &lib)));
        }
        *self = new;
        Ok(())
    }

    /// Gives each of `inputs` whose value the pipeline says otherwise than that of `old` did what
    /// it says now, then what the caller set there again.
    pub(super) fn given_as_said(&mut self, old: &CompiledPipeline, inputs: &[Input]) {
        let (Source::BuiltPipeline(now), Source::BuiltPipeline(was)) = (&self.source, &old.source) else { return };
        let of = |g: &BuiltPipeline, i: &Input| {
            let spec = g.inputs.iter().find(|s| s.name == i.instance)?;
            let words = crate::input::with_fields(i.port(), None, &spec.fields).ok()?;
            Some((words, crate::input::knobs(i.port(), &spec.fields).iter().map(|k| k.1).collect::<Vec<_>>()))
        };
        let other = |i: &&Input| of(was, i).is_some_and(|was| Some(was) != of(now, i));
        for i in inputs.iter().filter(other).cloned().collect::<Vec<_>>() {
            let words = i.given().cloned().unwrap_or_else(|| crate::input::empty(i.port()));
            // Refused only by a pipeline that failed, as its next run says.
            self.caller.whole.insert(i.instance.clone(), crate::input::GivenWhole::Replaces);
            let entered = self.labels.asking.as_given(&i.instance, super::another());
            let label = self.labels.asking.entry(&i.instance, entered, &[]);
            let _ = self.give_input(&i.instance, i.element(), words.into(), label);
            self.entered(&i.instance, entered);
            if let Some(at) = self.caller.inputs.iter().position(|s| s.name == i.instance) {
                let set = self.caller.inputs.remove(at);
                let _ = self.set_input_again(&set);
            }
        }
    }
}
