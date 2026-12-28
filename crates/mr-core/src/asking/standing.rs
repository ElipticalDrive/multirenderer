//! The requests standing in a pipeline ([`Standing`]): per end that hears what is asked of it, the
//! one request of its readers together, whichever sections those and the end are of.
//!
//! A reader says what it wants after a run of its section; what several say is made one of the
//! newest of each, as the type of it states ([`crate::Port::together`]), whichever said it first.
//! A request that is another than the one standing takes its place, heard or not, and has the
//! next number; one equal to it changes nothing. The end hears the request standing as the next
//! run of its section begins, once: in a run in which no other stands it hears nothing new. Its
//! section runs for a request another section made, whatever its readers have room for; for one of
//! its own it does not, so a section asking itself does not drive itself. An end whose state
//! started over hears the request standing again.
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use super::Sourced;
use crate::ChangesJoin;
use crate::scheduler::Work;

/// What hears the requests of an end. It is not held here: a section or a source holds the
/// scheduler these stand in, and is gone once its pipeline is.
#[derive(Clone)]
pub(crate) enum Hearer {
    /// The caller's section: its next run.
    Callers,
    /// Another section, by what runs it.
    Section(Weak<dyn Work>),
    /// A source outside the pipeline.
    Source(Weak<Sourced>),
}

/// The request standing at one end.
struct Stand {
    /// What each reader said last, by the name of the output it says it by
    /// ([`crate::pipeline::BuiltPipeline::back`]), in the readers' order; no words: nothing yet.
    said: Vec<(String, Arc<[u32]>)>,
    /// How what several say is made one.
    join: Option<ChangesJoin>,
    /// What they want, made one, in the stored form of its type; no words: nothing is said yet.
    wants: Arc<[u32]>,
    /// Rises by one whenever the request becomes another.
    number: u32,
    /// The number of the request the end heard last; 0: none.
    heard: u32,
    /// It is to hear the request standing once more, heard or not.
    again: bool,
    /// Another section than the end's asked since the end last heard: its section runs for it.
    roused: bool,
    hearer: Hearer,
}

impl Stand {
    /// Whether the request standing is another than the one heard last.
    fn is_new(&self) -> bool {
        self.number != self.heard
    }

    /// What its readers say now, made one, takes the place of the request standing where it is
    /// another; whether it did. Nothing while one of them says nothing yet.
    fn joined(&mut self) -> bool {
        let words: Vec<&[u32]> = self.said.iter().map(|s| &*s.1).collect();
        let one = one(self.join, &words);
        let other = !one.is_empty() && one != self.wants;
        if other {
            (self.wants, self.number) = (one, self.number.wrapping_add(1));
        }
        other
    }
}

/// What the makers of `values`, one each, say together, joined by `join`; one alone as it is.
/// Nothing while one of them says nothing yet: what that one wants is not known.
fn one(join: Option<ChangesJoin>, values: &[&[u32]]) -> Arc<[u32]> {
    match (values, join) {
        ([one], _) => (*one).into(),
        (_, Some(join)) if values.iter().all(|v| !v.is_empty()) => crate::model::joined(join, values),
        _ => Arc::from([]),
    }
}

/// The requests standing in a pipeline, by the input node hearing each: a pipeline's own, or the
/// one the system gives an input of a node that hears ([`super::asked_of`]).
#[derive(Default)]
pub(crate) struct Standing(Mutex<HashMap<String, Stand>>);

impl Standing {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Stand>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The ends of the pipeline are `ends` from now on, each with the outputs its readers say what
    /// they want by: what a reader no more there said is in force no more, nor is anything said to
    /// an end no more there.
    pub(crate) fn ends(&self, ends: &[(String, Vec<String>)]) {
        let mut all = self.lock();
        all.retain(|end, _| ends.iter().any(|e| e.0 == *end));
        for (end, readers) in ends {
            let stand = all.entry(end.clone()).or_insert_with(|| Stand {
                said: vec![],
                join: None,
                wants: Arc::from([]),
                number: 0,
                heard: 0,
                again: false,
                roused: false,
                hearer: Hearer::Callers,
            });
            let before = std::mem::take(&mut stand.said);
            let last = |by: &String| before.iter().find(|s| s.0 == *by).map_or_else(|| Arc::from([]), |s| s.1.clone());
            stand.said = readers.iter().map(|by| (by.clone(), last(by))).collect();
            if before.iter().map(|s| &s.0).ne(stand.said.iter().map(|s| &s.0)) {
                stand.joined();
            }
        }
    }

    /// What the readers that are outputs of the node instances `made`, begun anew, said is in force
    /// no more.
    pub(crate) fn forget(&self, made: &HashSet<String>) {
        for stand in self.lock().values_mut() {
            for s in &mut stand.said {
                if super::said_by(&s.0).is_some_and(|instance| made.contains(instance)) {
                    s.1 = Arc::from([]);
                }
            }
        }
    }

    /// `hearer` hears what is asked of the end `end` from now on: what is wanted there now, if
    /// anything is said yet.
    pub(crate) fn heard_by(&self, end: &str, hearer: Hearer) -> Option<Arc<[u32]>> {
        let mut all = self.lock();
        let stand = all.get_mut(end)?;
        stand.hearer = hearer;
        Some(stand.wants.clone()).filter(|w| !w.is_empty())
    }

    /// Readers of the end `end` said `said` after a run of their section, each by the output
    /// named, their type's values made one by `join`; `own`: the end is of that section too. Where
    /// the request becomes another by it: what is wanted now, and who is to be told at once, if
    /// anybody is.
    pub(crate) fn said(&self, end: &str, said: Vec<(String, Arc<[u32]>)>, join: Option<ChangesJoin>, own: bool) -> Option<(Arc<[u32]>, Option<Hearer>)> {
        let mut all = self.lock();
        let stand = all.get_mut(end)?;
        stand.join = join;
        for (by, words) in said {
            if let Some(s) = stand.said.iter_mut().find(|s| s.0 == by) {
                s.1 = words;
            }
        }
        if !stand.joined() {
            return None;
        }
        stand.roused |= !own;
        let tell = match &stand.hearer {
            Hearer::Callers => None,
            Hearer::Section(_) if own => None,
            hearer => Some(hearer.clone()),
        };
        Some((stand.wants.clone(), tell))
    }

    /// The end `end` hears the request standing, at the start of a run of its section: what is
    /// wanted, where it has not heard that yet or is to hear it again. `holds`: of a run made of
    /// what the section holds, a request it has not heard is left for the next.
    pub(crate) fn hear(&self, end: &str, holds: bool) -> Option<Arc<[u32]>> {
        let mut all = self.lock();
        let stand = all.get_mut(end)?;
        let new = stand.is_new();
        if new && holds || !(new || stand.again && stand.number > 0) {
            return None;
        }
        (stand.heard, stand.again, stand.roused) = (stand.number, false, false);
        Some(stand.wants.clone())
    }

    /// Whether a request another section made stands at one of `ends`, not heard yet: their
    /// section is to run for it.
    pub(crate) fn asks(&self, ends: &[String]) -> bool {
        let all = self.lock();
        ends.iter().filter_map(|end| all.get(end)).any(|s| s.roused && (s.again || s.is_new()))
    }

    /// Nothing is said at any end yet, whoever hears it.
    pub(crate) fn begin_anew(&self) {
        for stand in self.lock().values_mut() {
            stand.said.iter_mut().for_each(|s| s.1 = Arc::from([]));
            (stand.wants, stand.number, stand.heard) = (Arc::from([]), 0, 0);
            (stand.again, stand.roused) = (false, false);
        }
    }

    /// Whether a request stands at one of `ends` that is another than the one heard there last.
    pub(crate) fn is_new(&self, ends: &[String]) -> bool {
        let all = self.lock();
        ends.iter().filter_map(|end| all.get(end)).any(Stand::is_new)
    }

    /// The section of `ends` began anew, or may have: each hears again what stands, in the
    /// section's next run, made for that where it `runs` for it.
    pub(crate) fn again(&self, ends: &[String], runs: bool) {
        let mut all = self.lock();
        for end in ends {
            if let Some(stand) = all.get_mut(end) {
                stand.again = true;
                stand.roused |= runs && stand.number > 0;
            }
        }
    }
}
