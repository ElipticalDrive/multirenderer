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
//!
//! What a reader said is void once its state begins over, once it is there no more, and once it is
//! read again after nobody read it: what it said it holds it does not, or is not known to. One made
//! otherwise that keeps no state is waited for, what it said standing meanwhile. While nobody
//! reads it, it stands, by which others reading the end go on being given what they hold. What the
//! others said stands, made one, and with none left nothing is asked; the end hears so in its next
//! run, whatever that is made of, so that no run fills whoever begins over by what is void. A source
//! outside is not told: it knows by itself what it gave ([`super::Request::anew`]), and hears what
//! its reader says next.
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

/// What one reader of an end said last.
struct Said {
    /// The name of the output it says it by ([`crate::pipeline::BuiltPipeline::back`]).
    by: String,
    /// No words: nothing yet, or what it said is void.
    words: Arc<[u32]>,
    /// It is made otherwise since: no other request is made of what it said, which stands until it
    /// says something.
    awaited: bool,
}

/// The request standing at one end.
struct Stand {
    /// What each reader said last, in the readers' order.
    said: Vec<Said>,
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
    /// What the end heard last is void, and this was in force as it became so: heard in the next run,
    /// also one that leaves a request for the run after.
    void: Option<Arc<[u32]>>,
    hearer: Hearer,
}

impl Said {
    /// Whether an output of one of `instances` says it.
    fn is_of(&self, instances: &HashSet<String>) -> bool {
        super::said_by(&self.by).is_some_and(|instance| instances.contains(instance))
    }
}

impl Stand {
    /// Whether the request standing is another than the one heard last.
    fn is_new(&self) -> bool {
        self.number != self.heard
    }

    /// What its readers say now, made one, takes the place of the request standing where it is
    /// another; whether it did. Nothing while one of them says nothing yet.
    fn joined(&mut self) -> bool {
        if self.said.iter().any(|s| s.awaited) {
            return false;
        }
        let words: Vec<&[u32]> = self.said.iter().map(|s| &*s.words).collect();
        let one = one(self.join, &words);
        let other = !one.is_empty() && one != self.wants;
        if other {
            (self.wants, self.number) = (one, self.number.wrapping_add(1));
        }
        other
    }

    /// What some reader said is void: what the others say, made one, stands in place of it, or
    /// nothing.
    fn voided(&mut self) {
        let words: Vec<&[u32]> = self.said.iter().map(|s| &*s.words).filter(|s| !s.is_empty()).collect();
        let left = if words.is_empty() { Arc::from([]) } else { one(self.join, &words) };
        if left != self.wants {
            self.number = self.number.wrapping_add(u32::from(!left.is_empty()));
            (self.wants, self.void) = (left.clone(), Some(left));
        }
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
                void: None,
                hearer: Hearer::Callers,
            });
            let before = std::mem::take(&mut stand.said);
            let gone = before.iter().any(|s| !readers.contains(&s.by));
            let mut before: HashMap<String, Said> = before.into_iter().map(|s| (s.by.clone(), s)).collect();
            let new = |by: &String| Said { by: by.clone(), words: Arc::from([]), awaited: false };
            stand.said = readers.iter().map(|by| before.remove(by).unwrap_or_else(|| new(by))).collect();
            if gone {
                stand.voided();
            }
        }
    }

    /// The readers that are outputs of the node instances `made` are made otherwise, and are to say
    /// anew what they want: what stands does until each did.
    pub(crate) fn awaits(&self, made: &HashSet<String>) {
        for stand in self.lock().values_mut() {
            stand.said.iter_mut().filter(|s| s.is_of(made)).for_each(|s| s.awaited = true);
        }
    }

    /// What the readers that are outputs of the node instances `begun`, asking from nothing again,
    /// said is void.
    pub(crate) fn void(&self, begun: &HashSet<String>) {
        for stand in self.lock().values_mut() {
            if stand.said.iter().any(|s| s.is_of(begun)) {
                stand.said.iter_mut().filter(|s| s.is_of(begun)).for_each(|s| s.words = Arc::from([]));
                stand.voided();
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
            if let Some(s) = stand.said.iter_mut().find(|s| s.by == by) {
                (s.words, s.awaited) = (words, false);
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
    /// what the section holds, a request it has not heard is left for the next, but not that the one
    /// heard is void.
    pub(crate) fn hear(&self, end: &str, holds: bool) -> Option<Arc<[u32]>> {
        let mut all = self.lock();
        let stand = all.get_mut(end)?;
        let new = stand.is_new();
        if new && holds || !(new || stand.again && stand.number > 0) {
            return stand.void.take();
        }
        (stand.heard, stand.again, stand.roused, stand.void) = (stand.number, false, false, None);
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
            stand.said.iter_mut().for_each(|s| (s.words, s.awaited) = (Arc::from([]), false));
            (stand.wants, stand.number, stand.heard) = (Arc::from([]), 0, 0);
            (stand.again, stand.roused, stand.void) = (false, false, None);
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

#[cfg(test)]
mod tests {
    use super::*;

    const END: &str = "asked of source.wanted";

    /// An end that the readers `a` and `b` ask, what both say joined as all of their words.
    fn asked_by_both() -> (Standing, [String; 2]) {
        let by = ["a", "b"].map(|reader| format!("said to {END} by {reader}.wish"));
        let standing = Standing::default();
        standing.ends(&[(END.into(), by.to_vec())]);
        (standing, by)
    }

    fn said(standing: &Standing, by: &str, words: &[u32]) {
        let join: ChangesJoin = |values, into| into.extend(values.concat());
        standing.said(END, vec![(by.into(), words.into())], Some(join), false);
    }

    /// What a reader said is void as it begins over: the other's stands alone, heard also in a run
    /// that leaves requests for the next; with none left nothing is asked, heard once; and the same
    /// said again is another request.
    #[test]
    fn what_a_reader_said_is_void_once_it_begins_over() {
        let (standing, [a, b]) = asked_by_both();
        let hears = |holds| standing.hear(END, holds).map(|w| w.to_vec());
        said(&standing, &a, &[1]);
        assert_eq!(hears(false), None, "what the other wants is not known");
        said(&standing, &b, &[2]);
        assert_eq!((hears(true), hears(false)), (None, Some(vec![1, 2])));
        standing.void(&HashSet::from(["a".to_string()]));
        assert_eq!((hears(true), hears(true), hears(false)), (Some(vec![2]), None, Some(vec![2])));
        standing.void(&HashSet::from(["b".to_string()]));
        assert_eq!((hears(true), hears(false)), (Some(vec![]), None));
        said(&standing, &a, &[1]);
        said(&standing, &b, &[2]);
        assert_eq!(hears(false), Some(vec![1, 2]));
    }

    /// So is what one said that is there no more; what one says that is only there now is waited for.
    #[test]
    fn what_a_reader_no_more_there_said_is_void() {
        let (standing, [a, b]) = asked_by_both();
        said(&standing, &a, &[1]);
        said(&standing, &b, &[2]);
        standing.hear(END, false);
        standing.ends(&[(END.into(), vec![b.clone()])]);
        assert_eq!(standing.hear(END, false).as_deref(), Some(&[2][..]));
        standing.ends(&[(END.into(), vec![a, b])]);
        assert_eq!(standing.hear(END, false), None);
    }

    /// What one said that is made otherwise stands until it says something, also for an end that
    /// begins over; no other request is made of it meanwhile.
    #[test]
    fn what_a_reader_made_otherwise_said_stands_until_it_says_more() {
        let (standing, [a, b]) = asked_by_both();
        let hears = || standing.hear(END, false).map(|w| w.to_vec());
        said(&standing, &a, &[1]);
        said(&standing, &b, &[2]);
        standing.awaits(&HashSet::from(["a".to_string()]));
        assert_eq!(hears(), Some(vec![1, 2]));
        said(&standing, &b, &[3]);
        standing.again(&[END.into()], false);
        assert_eq!(hears(), Some(vec![1, 2]));
        said(&standing, &a, &[4]);
        assert_eq!(hears(), Some(vec![4, 3]));
    }
}
