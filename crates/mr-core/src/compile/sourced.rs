//! The sources of a program's input nodes ([`crate::asking::Source`]): each a task of its
//! scheduler, heard and taken from here.
use std::sync::Arc;

use super::{Failure, Program};
use crate::asking::{Answer, Source, Sourced};
use crate::scheduler::Work;

impl Program {
    /// Input node `input` is given its values by `source` from now on, in place of any it had: a
    /// task of the program's scheduler, asked when what the input's readers want becomes another
    /// ([`crate::back`]), when their state started over, and when what this gives is roused
    /// ([`Sourced::rouse`]); so between two runs and while none is asked for. What it gives is set
    /// at the input node as the next run begins ([`Program::set_input`]), what it says of a value
    /// before it. Refused where the program has no such input node, or no thread could run it.
    pub fn source(&mut self, input: &str, source: Box<dyn Source>) -> Result<Arc<Sourced>, String> {
        self.input_element(input)?;
        let less = self.back.iter().any(|b| b.0 == input);
        let sourced = Sourced::new(input, source, less, self.scheduler.clone());
        self.scheduler.staffed(sourced.task())?;
        self.caller.sources.retain(|s| s.0.input() != input);
        self.caller.sources.push((sourced.clone(), true));
        self.caller.back.retain(|b| b.0 != input);
        sourced.rouse();
        Ok(sourced)
    }

    /// A run begins: each source hears how its readers stand now, those not settled are asked
    /// again, and what each gave is set at its input node. Deterministic, they run here first,
    /// each once at most. An input node the program holds no more is given nothing, its source
    /// going on; held again, its readers hold nothing.
    pub(super) fn take_answers(&mut self) {
        if self.caller.sources.is_empty() || self.failed.is_some() {
            return;
        }
        self.gather_restarted();
        self.sources_anew();
        let mut sources = std::mem::take(&mut self.caller.sources);
        for (source, held) in &mut sources {
            let now = self.input_element(source.input()).is_ok();
            if now && !std::mem::replace(held, now) {
                source.anew();
            }
            *held = now;
            source.wants_less(self.back.iter().any(|b| b.0 == source.input()));
            source.poll();
        }
        self.scheduler.round(sources.iter().map(|s| &*s.0 as &dyn Work).collect());
        for (source, held) in &sources {
            let (answers, crashed) = source.take();
            let taken = answers.into_iter().filter(|_| *held).try_for_each(|a| self.take_answer(source.input(), a));
            if let Some(reason) = crashed.or(taken.err()) {
                self.failed.get_or_insert(Failure::new(format!("the source of input node `{}`", source.input()), reason));
            }
        }
        self.caller.sources = sources;
    }

    /// Sets `answer` at input node `input`, what it says before it.
    fn take_answer(&mut self, input: &str, answer: Answer) -> Result<(), String> {
        let told = crate::back::told(input);
        if !answer.says.is_empty()
            && let Ok(element) = self.input_element(&told).cloned()
        {
            self.set_input(&told, &element, answer.says)?;
        }
        let element = self.input_element(input)?.clone();
        self.set_input(input, &element, answer.value)
    }

    /// The readers of each input node named as started over that has a source hold nothing: its
    /// source is told, and what it gives next replaces what waits there.
    pub(super) fn sources_anew(&mut self) {
        let named = std::mem::take(&mut self.caller.restarted);
        for input in named {
            // What a source says of its values is the source's too.
            let of = crate::back::told_of(&input).unwrap_or(&input);
            match self.caller.sources.iter().find(|s| s.0.input() == of) {
                Some((source, _)) => {
                    if of == input {
                        source.anew();
                    }
                    self.caller.whole.insert(input);
                }
                None => self.caller.restarted.push(input),
            }
        }
    }

    /// Whether every source does nothing until something changes for it ([`Sourced::settled`]).
    pub(super) fn sources_settled(&self, taken: bool) -> bool {
        self.caller.sources.iter().all(|s| s.0.settled(taken))
    }
}
