//! Outputs nobody asks for, not computed.
//!
//! A pipeline computes the outputs it was compiled for: all as it starts. Asked for fewer
//! ([`CompiledPipeline::want_outputs`]), it is compiled anew for those, beside the running one and
//! on its engines, and the calls writing only what no output asked for reads are not in it (the
//! fusion rule drops them: [`super::fuse`]); what a late edge, a history or a round reads stays, as
//! everything read does. What the caller's section gives its producers is asked for where one that
//! is read reads it, and so is what a producer gives; a producer making only outputs not asked
//! for, and those only it reads, wait until one is ([`crate::asynchronous`]). A late edge whose
//! reader was left out reads, asked for again, the value of the run before, the empty value where its source did not
//! write it then, as every late edge does. Asked for an output it does not compute, it is compiled
//! anew for the outputs asked for. The pipeline compiled takes over what runs as a switch does
//! ([`Beside::takes_over`]).
//!
//! Work is linear in what is asked: one compile per set of outputs asked for, made when asked,
//! none for a set never asked. Compiled beside it, the present
//! pipeline runs on until the new one is ready, giving none of the outputs asked for that it
//! does not compute; a deterministic pipeline waits for the compile where it is asked. Fewer
//! outputs are compiled for only once they have been asked for over [`Options::narrow_after`] runs,
//! so an output kept off for a moment costs no compile. A pipeline compiled but not switched to is
//! kept for its set, up to [`Options::kept_paths`], the oldest dropped; all are dropped when a knob
//! changes what they were compiled with.
//!
//! [`Options::narrow_after`]: super::Options
//! [`Options::kept_paths`]: super::Options
use std::{
    sync::mpsc::{Receiver, Sender, channel},
    time::{Duration, Instant},
};

use super::{aside::Aside, Invalid, CompiledPipeline, Source, compiled::{Beside, Running}};

/// The outputs a pipeline computes, by name, in order: all where none are named.
pub(crate) type Asked = Option<Vec<String>>;

crate::wire::wired! {
    /// What [`CompiledPipeline::asking`] says of the outputs computed.
    #[derive(Clone, Debug, PartialEq, Eq, Default)]
    pub struct Asking {
        /// The outputs the running compiled pipeline computes, in order: all where none.
        pub computes: Option<Vec<String>>,
        /// The outputs asked for, in order: all where none.
        pub asked: Option<Vec<String>>,
        /// Whether a pipeline computing the outputs asked for is being compiled, the present one
        /// running on until it is ready.
        pub waiting: bool,
        /// How many times another pipeline took over for the outputs asked for.
        pub switches: usize,
        /// How long each pipeline compiled for outputs asked for took to compile, in order.
        pub compiles: Vec<Duration>,
        /// Sets of outputs whose pipeline could not be made, and why: never switched to.
        pub refused: Vec<(Option<Vec<String>>, String)>,
    }
}

impl Asking {
    /// Whether an output asked for is not computed yet, the pipeline computing it still to come
    /// (one that could not be made is not awaited).
    pub fn awaited(&self) -> bool {
        !covers(&self.computes, &self.asked) && !self.refused.iter().any(|r| r.0 == self.asked)
    }
}

/// What comes back from the background: the set, the generation it was asked in, how long it
/// took and the pipeline or why there is none.
type Arrived = (Asked, u64, Duration, Result<Beside, Vec<Invalid>>);

/// The pipelines compiled for outputs asked for, and what is being compiled.
pub(crate) struct Asks {
    /// The runs since the outputs asked for last changed.
    steady: u32,
    /// Compiled and not switched to, the oldest first.
    prepared: Vec<(Asked, Beside)>,
    preparing: Vec<(Asked, u64, Aside)>,
    switches: usize,
    compiles: Vec<Duration>,
    refused: Vec<(Asked, String)>,
    /// Counts changes of what the pipelines are compiled with: one compiled before is not used.
    generation: u64,
    send: Sender<Arrived>,
    arrive: Receiver<Arrived>,
}

impl Default for Asks {
    fn default() -> Asks {
        let (send, arrive) = channel();
        Asks {
            steady: 0,
            prepared: vec![],
            preparing: vec![],
            switches: 0,
            compiles: vec![],
            refused: vec![],
            generation: 0,
            send,
            arrive,
        }
    }
}

impl Asks {
    /// What was compiled is of what changed: dropped, and compiled again when asked.
    pub(super) fn forget(&mut self) {
        self.generation += 1;
        self.prepared.clear();
        self.refused.clear();
    }

    /// Takes what arrived from the background; `wait`: until nothing is being compiled. Keeps
    /// `cap` pipelines, the oldest dropped.
    fn arrived(&mut self, wait: bool, cap: usize) {
        loop {
            let next = match wait && !self.preparing.is_empty() {
                true => self.arrive.recv().ok(),
                false => self.arrive.try_recv().ok(),
            };
            let Some((asked, generation, took, made)) = next else { break };
            self.preparing.retain(|p| (&p.0, p.1) != (&asked, generation));
            if generation != self.generation {
                continue;
            }
            self.compiles.push(took);
            match made {
                Ok(p) => self.prepared.push((asked, p)),
                Err(e) => self.refused.push((asked, super::said(&e))),
            }
        }
        let over = self.prepared.len().saturating_sub(cap.max(1));
        self.prepared.drain(..over);
    }
}

/// Whether a pipeline computing `has` computes every output of `asked`.
fn covers(has: &Asked, asked: &Asked) -> bool {
    match (has, asked) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(has), Some(asked)) => asked.iter().all(|n| has.contains(n)),
    }
}

impl CompiledPipeline {
    /// The outputs computed and asked for, and the pipelines compiled for them (module doc).
    pub fn asking(&self) -> Asking {
        let a = &self.asking;
        Asking {
            computes: self.computes.clone(),
            asked: self.asked(),
            waiting: a.preparing.iter().any(|p| (&p.0, p.1) == (&self.asked(), a.generation)),
            switches: a.switches,
            compiles: a.compiles.clone(),
            refused: a.refused.clone(),
        }
    }

    /// Whether the runs compute output `name`.
    pub(super) fn computes(&self, name: &str) -> bool {
        self.computes.as_ref().is_none_or(|c| c.iter().any(|n| n == name))
    }

    /// The outputs asked for ([`CompiledPipeline::want_outputs`]), in order: all where none are
    /// named.
    pub(super) fn asked(&self) -> Asked {
        let mut names: Vec<String> = self.caller.wanted.as_ref()?.iter().cloned().collect();
        names.sort();
        Some(names)
    }

    /// Follows the outputs asked for (module doc), `changed` since the last call or not (a
    /// run): takes over from a pipeline compiled for them where it is ready, else compiles one
    /// unless this one computes them and they have not been asked for long enough yet.
    /// Nothing for a producer's pipeline.
    pub(super) fn follow_asked(&mut self, changed: bool) {
        // A pipeline handed is compiled for the outputs asked for, and so is what is to run without
        // a machine lost.
        if matches!(self.source, Source::Part) || self.awaits_pipeline() || self.diverting.is_some() {
            return;
        }
        let cap = self.options.kept_paths as usize;
        let asked = self.asked();
        let a = &mut self.asking;
        a.arrived(false, cap);
        a.steady = if changed { 0 } else { a.steady.saturating_add(1) };
        let covered = covers(&self.computes, &asked);
        let settling = covered && a.steady < self.options.narrow_after;
        if asked == self.computes || settling || a.refused.iter().any(|r| r.0 == asked) {
            return;
        }
        if !a.prepared.iter().any(|p| p.0 == asked) {
            self.prepare_asked(asked.clone());
            if self.options.deterministic {
                self.asking.arrived(true, cap);
            }
        }
        let a = &mut self.asking;
        let Some(k) = a.prepared.iter().position(|p| p.0 == asked) else { return };
        let new = a.prepared.remove(k).1;
        if let Err(e) = self.become_asked(new) {
            self.asking.refused.push((asked, e));
        }
    }

    /// Waits for the pipeline being compiled for the outputs asked for, if one is, and becomes it
    /// ([`CompiledPipeline::finish_builds`]).
    pub(super) fn finish_asked(&mut self) {
        if !self.asking.preparing.is_empty() {
            self.asking.arrived(true, self.options.kept_paths as usize);
            self.follow_asked(false);
        }
    }

    /// Compiles a pipeline computing `asked` in the background, beside this one, unless one is
    /// being compiled.
    fn prepare_asked(&mut self, asked: Asked) {
        let generation = self.asking.generation;
        if self.asking.preparing.iter().any(|p| (&p.0, p.1) == (&asked, generation)) {
            return;
        }
        let Source::BuiltPipeline(pipeline) = &self.source else { return };
        let (pipeline, lib, options) = (pipeline.clone(), self.lib.clone(), self.options);
        let running = Running { computes: asked.clone(), ..self.running() };
        let (send, of) = (self.asking.send.clone(), asked.clone());
        let compiling = Aside::begin("outputs asked for compiled", move || {
            let begun = Instant::now();
            let made = CompiledPipeline::compiled_beside(&pipeline, &lib, options, running, Some(&pipeline));
            let _ = send.send((of, generation, begun.elapsed(), made));
        });
        match compiling {
            Ok(aside) => self.asking.preparing.push((asked, generation, aside)),
            Err(e) => self.asking.refused.push((asked, format!("no thread to compile it on: {e}"))),
        }
    }

    /// Becomes `new`, compiled for the outputs asked for, which takes over what runs.
    fn become_asked(&mut self, new: Beside) -> Result<(), String> {
        let mut new = new.takes_over(self).map_err(|e| format!("taking over for the outputs asked for: {}", super::said(&e)))?;
        if let Some(mut s) = self.switch.take() {
            s.computing_as(&new);
            new.switch = Some(s);
        }
        std::mem::swap(&mut new.asking, &mut self.asking);
        new.asking.switches += 1;
        *self = new;
        Ok(())
    }
}
