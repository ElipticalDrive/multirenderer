//! The sources of a pipeline's input nodes ([`crate::asking::Source`]): each a task of its
//! scheduler, heard and taken from here.
use std::sync::Arc;

use super::{Failure, CompiledPipeline};
use crate::InputElement;
use crate::asking::{Answer, Request, Source, Sourced};
use crate::input::GivenWhole;
use crate::scheduler::Work;

impl CompiledPipeline {
    /// Input node `input` is given its values by `source` from now on, in place of any it had: a
    /// task of the pipeline's scheduler, asked when what the input's readers want becomes another
    /// ([`crate::asking`]), when their state started over, and when what this gives is roused
    /// ([`Sourced::rouse`]); so between two runs and while none is asked for. What it gives is set
    /// at the input node as the next run begins ([`CompiledPipeline::set_input`]), or before, as a
    /// value is set there by hand or the pipeline settles ([`CompiledPipeline::settle`]); what it
    /// says of a value before it. Refused where the pipeline has no such input node, or no thread
    /// could run it.
    pub fn source(&mut self, input: &str, source: Box<dyn Source>) -> Result<Arc<Sourced>, String> {
        self.sourced_of(input, None, source)
    }

    /// [`CompiledPipeline::source`], the values `source` gives made of `element`: one the input
    /// node does not hold fails the run its first value is set in, as a value set so is refused
    /// ([`CompiledPipeline::set_input`]).
    pub fn source_of(&mut self, input: &str, element: InputElement, source: Box<dyn Source>) -> Result<Arc<Sourced>, String> {
        self.sourced_of(input, Some(element), source)
    }

    fn sourced_of(&mut self, input: &str, element: Option<InputElement>, source: Box<dyn Source>) -> Result<Arc<Sourced>, String> {
        self.input_element(input)?;
        let less = self.less.iter().any(|b| b == input);
        let sourced = Sourced::of(input, element, source, less, &self.scheduler);
        self.scheduler.staffed(sourced.task())?;
        self.sourced(sourced.clone());
        sourced.rouse();
        Ok(sourced)
    }

    /// `sourced` gives its input node its values from now on, in place of any it had.
    fn sourced(&mut self, sourced: Arc<Sourced>) {
        let input = sourced.input();
        self.caller.sources.retain(|s| s.0.input() != input);
        // What its readers said before it was there stands.
        if let Some(wants) = self.scheduler.asked.heard_by(input, crate::asking::Hearer::Source(Arc::downgrade(&sourced))) {
            sourced.wants(wants);
        }
        self.caller.sources.push((sourced, true));
    }

    /// What crosses between this pipeline and the sources of its input nodes that are in another
    /// process, whenever whoever holds the connection to that asks, a run asked for or not: the
    /// `answers` those gave, each by its input node, arrive, to be set as the next run begins; and
    /// per such input node whose request the far end has not heard yet, the request standing
    /// ([`Request`]): what its readers want, made one, and whether they hold nothing any more.
    /// The far end of an input node is where it is said to be: every one of which less than all is
    /// wanted and no source here gives the values, and every one an answer names. An answer for an
    /// input node no combination of the switchable set has is given to nobody.
    pub fn carry(&mut self, answers: Vec<(String, Answer)>) -> Vec<(String, Request)> {
        let named = answers.iter().map(|a| &a.0);
        let far: Vec<String> = self.less.iter().chain(named).filter(|i| !self.caller.sources.iter().any(|s| s.0.input() == **i)).cloned().collect();
        for input in far {
            if self.any_element(&input).is_some() && !self.caller.sources.iter().any(|s| s.0.input() == input) {
                let less = self.less.contains(&input);
                self.sourced(Sourced::far(&input, less, &self.scheduler));
            }
        }
        for (input, answer) in answers {
            if let Some((source, _)) = self.caller.sources.iter().find(|s| s.0.is_far() && s.0.input() == input) {
                source.arrive(answer);
            }
        }
        if self.failed.is_none() {
            self.gather_restarted();
            self.sources_anew();
            self.sources_held();
        }
        self.caller.sources.iter().filter(|s| s.0.is_far()).filter_map(|s| Some((s.0.input().to_string(), s.0.crosses()?))).collect()
    }

    /// Each source hears how its readers stand now: an input node no combination of the switchable
    /// set holds any more is given nothing, its source going on; held again, its readers hold
    /// nothing. One only another combination has keeps what it is given for when a switch brings
    /// it ([`CompiledPipeline::set_input`]).
    fn sources_held(&mut self) {
        let mut sources = std::mem::take(&mut self.caller.sources);
        for (source, held) in &mut sources {
            let now = self.any_element(source.input()).is_some();
            if now && !std::mem::replace(held, now) {
                source.anew();
            }
            *held = now;
            // An end made since (its readers made otherwise) is heard by the source as well.
            if let Some(wants) = self.scheduler.asked.heard_by(source.input(), crate::asking::Hearer::Source(Arc::downgrade(source))) {
                source.wants(wants);
            }
            source.wants_less(self.less.iter().any(|b| b == source.input()));
        }
        self.caller.sources = sources;
    }

    /// A run begins, or the pipeline settles: each source hears how its readers stand now, those
    /// not settled are asked again, and what each gave is set at its input node. Deterministic,
    /// they run here first, each once at most.
    pub(super) fn take_answers(&mut self) {
        if self.caller.sources.is_empty() || self.failed.is_some() {
            return;
        }
        self.gather_restarted();
        self.sources_anew();
        self.sources_held();
        let sources = std::mem::take(&mut self.caller.sources);
        sources.iter().for_each(|s| s.0.poll());
        self.scheduler.round(sources.iter().map(|s| &*s.0 as &dyn Work).collect());
        for (source, held) in &sources {
            self.take_given(source, *held);
        }
        self.caller.sources = sources;
    }

    /// All the sources give as they are asked now is waited for and set at their input nodes: what
    /// comes during the wait too. Not deterministic, where they are asked as a run begins.
    pub(super) fn take_waited(&mut self) {
        self.take_answers();
        self.caller.sources.iter().for_each(|s| s.0.wait());
        self.take_answers();
    }

    /// What the source of input node `input`, if it has one, gave so far is set there: a value to
    /// be set there by hand comes after it. Deterministic, it is asked first, where its request is
    /// not answered.
    pub(super) fn take_answered(&mut self, input: &str) {
        let input = crate::asking::told_of(input).unwrap_or(input);
        let source = self.caller.sources.iter().find(|s| s.0.input() == input).cloned();
        if let Some((source, held)) = source.filter(|_| self.failed.is_none()) {
            self.scheduler.round(vec![&*source as &dyn Work]);
            self.take_given(&source, held);
        }
    }

    /// Sets what `source` gave at its input node, where that is `held`; one that crashed fails the
    /// pipeline.
    fn take_given(&mut self, source: &Sourced, held: bool) {
        let (answers, crashed) = source.take();
        let taken = answers.into_iter().filter(|_| held).try_for_each(|a| self.take_answer(source, a));
        if let Some(reason) = crashed.or(taken.err()) {
            self.failed.get_or_insert(Failure::new(format!("the source of input node `{}`", source.input()), reason));
        }
    }

    /// Sets `answer` of `source` at its input node, what it says before it.
    fn take_answer(&mut self, source: &Sourced, answer: Answer) -> Result<(), String> {
        let input = source.input();
        let told = crate::asking::told(input);
        if !answer.says.is_empty()
            && let Some(element) = self.any_element(&told).cloned()
        {
            self.keep_input(&told, &element, answer.says)?;
        }
        let element = match source.element() {
            Some(element) => element.clone(),
            None => self.any_element(input).ok_or_else(|| format!("no input node `{input}`"))?.clone(),
        };
        self.caller.answered = true;
        self.keep_input(input, &element, answer.value)?;
        self.is_sourced(input);
        self.is_sourced(&told);
        Ok(())
    }

    /// The readers of each input node named as started over that has a source hold nothing: its
    /// source is told, and what it gives next comes after what waits there, which a reader that did
    /// not start over has still to take; what it says of its values, a state, replaces what it said.
    pub(super) fn sources_anew(&mut self) {
        let named = std::mem::take(&mut self.caller.restarted);
        for input in named {
            // What a source says of its values is the source's too.
            let of = crate::asking::told_of(&input).unwrap_or(&input);
            match self.caller.sources.iter().find(|s| s.0.input() == of) {
                Some((source, _)) => {
                    let whole = if of == input {
                        source.anew();
                        GivenWhole::Joins
                    } else {
                        GivenWhole::Replaces
                    };
                    self.caller.whole.insert(input, whole);
                }
                None => self.caller.restarted.push(input),
            }
        }
    }

    /// Whether a section began over what a source fills, in a run of its own, and the source is not
    /// told yet ([`CompiledPipeline::sources_anew`]). Deterministic, it is as the next run begins.
    pub(super) fn sources_to_tell(&self) -> bool {
        let sources = &self.caller.sources;
        let sourced = |input: &str| sources.iter().any(|s| s.0.input() == crate::asking::told_of(input).unwrap_or(input));
        !self.options.deterministic && !sources.is_empty() && self.producers.iter().any(|p| p.has_restarted(sourced))
    }

    /// Whether every source does nothing until something changes for it ([`Sourced::settled`]).
    pub(super) fn sources_settled(&self, taken: bool) -> bool {
        self.caller.sources.iter().all(|s| s.0.settled(taken))
    }
}
