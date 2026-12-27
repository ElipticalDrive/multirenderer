//! What runs in the sections of a program taken over by those of the one compiled anew from it,
//! whichever of its nodes each has: one rule for every section, the caller's part and producers
//! alike.
//!
//! State goes with its node. A section goes on from one that ran, whose line, engines and program
//! are its ([`Lines::goes_on`](super::Lines::goes_on)), or from none; the nodes it has of others it
//! brings from there ([`Program::brings`]). What starts over is decided once for all its nodes, by
//! what is made otherwise in any section they come from.
//!
//! A value goes with the edge it waits on. Where the section reading it has nodes of another
//! section now, what waited goes to each section having some ([`Queue::after`]); where the edge
//! lies within one section now, its readers take what waited first
//! ([`Program::takes_what_waited`]); where it did before, what the last run gave waits between the
//! two ([`Program::not_taken`]).
//!
//! An input node several sections had may hold for each other changes no run of it took: where they
//! differ, one is taken and the state the others fill is given again whole.
use std::{collections::{BTreeSet, HashSet}, sync::Arc};

use crate::compile::{Brought, Invalid, Mapping, Program};
use super::{
    producer::{Producer, Remade, refused},
    queue::{Mark, Queue, ReadBy, Reader, Words},
    run::{Shared, Stopped},
};

/// The programs of the sections that ran and of those taking over. Each is known by its number: of
/// those that ran, the producers', then the caller's part's; of the others, those compiled anew of
/// a producer, those started, then the caller's part's.
pub(super) struct Sections<'a> {
    producers: &'a [Producer],
    old: &'a mut Program,
    new: &'a mut Program,
    pub(super) remade: Vec<(usize, Remade)>,
    pub(super) started: Vec<Producer>,
    /// The nodes of each, but for the input nodes, which several may have.
    before: Vec<BTreeSet<String>>,
    now: Vec<BTreeSet<String>>,
}

/// Nodes section `to` has of `from`, another than the one it goes on from.
struct Bring {
    to: usize,
    from: usize,
    map: Mapping,
}

/// How what runs is taken over, everything that can fail done ([`Sections::ready`]).
pub(super) struct Ready {
    brings: Vec<Bring>,
    callers: Mapping,
}

/// What is left to do for a section once it took over all the nodes it has of others.
#[derive(Default)]
pub(super) struct After {
    waited: Vec<Waited>,
    /// Nodes whose state is filled again, and by which input nodes ([`Program::fill_again`]).
    fill: Vec<(BTreeSet<String>, Vec<String>)>,
}

/// The values that waited over an asynchronous edge between two sections, now within one.
struct Waited {
    node: String,
    ports: Vec<&'static str>,
    readers: BTreeSet<String>,
    places: Vec<(Vec<Words>, Mark)>,
}

impl After {
    pub(super) fn settle(self, program: &mut Program) {
        for w in &self.waited {
            program.takes_what_waited(&w.node, &w.ports, &w.readers, &w.places);
        }
        self.fill.iter().for_each(|(nodes, inputs)| program.fill_again(nodes, inputs));
    }
}

/// What waited at a queue of the sections that ran.
struct Waiting {
    /// The name it arrives under, and the node making it.
    name: String,
    of: String,
    /// The section making it, its line, and the one reading it.
    from: usize,
    line: Arc<Shared>,
    reader: (usize, Reader),
    queue: Queue,
}

impl<'a> Sections<'a> {
    pub(super) fn new(
        producers: &'a [Producer],
        (old, new): (&'a mut Program, &'a mut Program),
        (remade, started): (Vec<(usize, Remade)>, Vec<Producer>),
        is_input: impl Fn(&str) -> bool,
    ) -> Sections<'a> {
        let own = |nodes: &BTreeSet<String>| nodes.iter().filter(|n| !is_input(n)).cloned().collect::<BTreeSet<_>>();
        let before = producers.iter().map(|p| own(&p.nodes)).chain([own(&old.own_nodes())]).collect();
        let nodes = remade.iter().map(|r| &r.1.nodes).chain(started.iter().map(|p| &p.nodes));
        let now = nodes.map(|n| own(n)).chain([own(&new.own_nodes())]).collect();
        Sections { producers, old, new, remade, started, before, now }
    }

    /// The section that ran which section `to` goes on from.
    fn goes_on(&self, to: usize) -> Option<usize> {
        match self.remade.get(to) {
            Some((k, _)) => Some(*k),
            None => (to + 1 == self.now.len()).then_some(self.producers.len()),
        }
    }

    /// The others section `to` has nodes of.
    fn others(&self, to: usize) -> Vec<usize> {
        let of = self.goes_on(to);
        (0..self.before.len()).filter(|k| Some(*k) != of && !self.before[*k].is_disjoint(&self.now[to])).collect()
    }

    /// Those of its nodes section `to` has of section `from`.
    fn shared(&self, from: usize, to: usize) -> BTreeSet<String> {
        self.before[from].intersection(&self.now[to]).cloned().collect()
    }

    /// `f` of the program of section `from` that ran, between two of its runs.
    fn at<T>(&mut self, from: usize, f: impl FnOnce(&mut Program) -> T) -> Result<T, Stopped> {
        match self.producers.get(from) {
            Some(p) => p.shared.change(|r| f(&mut r.program)),
            None => Ok(f(self.old)),
        }
    }

    /// `f` of the program of section `to` and of that of section `from` that ran.
    fn both<T>(&mut self, to: usize, from: usize, f: impl FnOnce(&mut Program, &mut Program) -> T) -> Result<T, Stopped> {
        let Sections { producers, old, new, remade, started, .. } = self;
        let mut there = |f: &mut dyn FnMut(&mut Program)| match producers.get(from) {
            Some(p) => p.shared.change(|r| f(&mut r.program)),
            None => {
                f(old);
                Ok(())
            }
        };
        let (mut f, mut out) = (Some(f), None);
        let mut run = |to: &mut Program| there(&mut |from| out = f.take().map(|f| f(to, from)));
        let remade_count = remade.len();
        match remade.get_mut(to) {
            Some((_, made)) => run(&mut made.anew.as_mut().expect("it has other nodes").program)?,
            None => match started.get(to - remade_count) {
                Some(p) => p.shared.change(|r| run(&mut r.program))??,
                None => run(new)?,
            },
        }
        Ok(out.expect("run"))
    }

    /// Each program made ready to take over what it does, all that can fail: nothing that runs
    /// changed.
    pub(super) fn ready(&mut self) -> Result<Ready, Vec<Invalid>> {
        let last = self.now.len() - 1;
        let (mut brings, mut callers) = (vec![], None);
        for to in std::iter::once(last).chain(0..last) {
            if self.remade.get(to).is_some_and(|r| r.1.anew.is_none()) {
                continue;
            }
            let (of, others) = (self.goes_on(to), self.others(to));
            // Made otherwise than where it comes from, in whichever of them.
            let mut otherwise = vec![];
            if !others.is_empty() {
                for &from in of.iter().chain(&others) {
                    let changed = self.both(to, from, |new, old| new.changed_since(old, Some(from) != of));
                    otherwise.extend(changed.map_err(refused)?);
                }
            }
            let at = if to == last { "the program" } else { "the producer's program" };
            if let Some(from) = of {
                let map = self.both(to, from, |new, old| new.ready(old, false, &otherwise, at)).map_err(refused)??;
                match self.remade.get_mut(to) {
                    Some((_, made)) => made.anew.as_mut().expect("compiled anew").map = Some(map),
                    None => callers = Some(map),
                }
            }
            for from in others {
                let map = self.both(to, from, |new, old| new.ready(old, true, &otherwise, at)).map_err(refused)??;
                brings.push(Bring { to, from, map });
            }
        }
        // A run under way when they were made to wait may have failed since.
        let anew = self.remade.iter().filter(|(_, r)| r.anew.is_some()).map(|(k, _)| *k);
        let mut ran = anew.chain(brings.iter().map(|b| b.from));
        let failed = ran.find_map(|k| self.producers.get(k)?.shared.lock().failed.clone());
        match failed {
            Some(f) => Err(refused(Stopped::Failed(f))),
            None => Ok(Ready { brings, callers: callers.expect("the caller's part goes on") }),
        }
    }

    /// The line of section `to`; `callers`, the caller's part's.
    fn line(&self, to: usize, callers: Option<&Arc<Shared>>) -> Option<Arc<Shared>> {
        let of = |k: usize| self.producers[k].shared.clone();
        match self.remade.get(to) {
            Some((k, _)) => Some(of(*k)),
            None => self.started.get(to - self.remade.len()).map(|p| p.shared.clone()).or(callers.cloned()),
        }
    }

    /// The section now known as `reader`.
    fn reading(&self, reader: &Reader) -> usize {
        let nodes = self.remade.iter().map(|r| &r.1.nodes).chain(self.started.iter().map(|p| &p.nodes));
        let named = reader.as_ref().and_then(|r| nodes.into_iter().position(|n| n == r));
        named.unwrap_or(self.now.len() - 1)
    }

    /// What waited at every queue of what ran.
    fn waiting(&self) -> Vec<Waiting> {
        let lines = self.producers.iter().map(|p| (&p.shared, &p.sources)).enumerate();
        let callers = self.old.gives().map(|g| (self.producers.len(), (&g.shared, &g.sources)));
        let mut all = vec![];
        for (from, (line, sources)) in lines.chain(callers) {
            for ((name, reader), queue) in &line.lock().queues {
                let Some(source) = sources.iter().find(|s| s.node == *name) else { continue };
                let by = match reader {
                    None => Some(self.producers.len()),
                    Some(nodes) => self.producers.iter().position(|p| p.nodes == *nodes),
                };
                let Some(by) = by else { continue };
                all.push(Waiting {
                    name: name.clone(),
                    of: source.of.clone(),
                    from,
                    line: line.clone(),
                    reader: (by, reader.clone()),
                    queue: queue.clone(),
                });
            }
        }
        all
    }

    /// What waited on the edges of what ran waits on them still, on the lines and for the readers
    /// they have now, `queues` those: made there but where one goes on as it is. What each section
    /// is to do for it once it took over; `callers`, the line of the caller's part.
    pub(super) fn hand_on(
        &mut self,
        queues: &[(Arc<Shared>, (String, Reader), Queue)],
        callers: Option<&Arc<Shared>>,
    ) -> Vec<After> {
        let mut after: Vec<After> = self.now.iter().map(|_| After::default()).collect();
        let same = |to: usize| self.goes_on(to).is_some_and(|from| self.before[from] == self.now[to]);
        if self.before.len() == self.now.len() && (0..self.now.len()).all(same) {
            return after;
        }
        // Finished as the sections were, it is given so.
        for p in self.producers {
            let _ = p.shared.change(|r| r.give_finished(&p.shared));
        }
        let waiting = self.waiting();
        for (line, key, queue) in queues {
            let to = self.reading(&key.1);
            let goes_on = self.goes_on(to);
            let of = |k: usize| goes_on == Some(k) || !self.before[k].is_disjoint(&self.now[to]);
            let reads = |w: &&Waiting| w.name == key.0 && w.queue.carries == queue.carries && of(w.reader.0);
            let before: Vec<&Waiting> = waiting.iter().filter(reads).collect();
            let made = match &before[..] {
                [one] if Arc::ptr_eq(&one.line, line) && one.reader.1 == key.1 => continue,
                [] => match self.within(line, queue, to, callers) {
                    Some(value) => queue.clone().holding(value),
                    None => continue,
                },
                several => {
                    let has = |k: usize| &self.before[several[k].reader.0];
                    // What one section was still to take is none for the nodes of the others, and of
                    // the nodes of none the first's alone is.
                    let none = |k: usize| -> BTreeSet<String> {
                        let others = self.now[to].difference(has(k));
                        let read = |n: &&String| several.len() > 1 && (k > 0 || (1..several.len()).any(|j| has(j).contains(*n)));
                        others.filter(read).cloned().collect()
                    };
                    let of = |(k, w): (usize, &&Waiting)| {
                        let was = w.queue.clone();
                        (if Arc::ptr_eq(&w.line, line) { was } else { was.given() }, none(k).into())
                    };
                    queue.clone().after(several.iter().enumerate().map(of).collect())
                }
            };
            line.lock().queues.insert(key.clone(), made);
        }
        for w in waiting.iter().filter(|w| matches!(w.queue.by, ReadBy::Edge { .. })) {
            for to in (0..self.now.len()).filter(|&to| self.now[to].contains(&w.of)) {
                let readers = self.shared(w.reader.0, to);
                if w.from != w.reader.0 && !readers.is_empty() {
                    let (ports, places) = (w.queue.ports.clone(), w.queue.waiting());
                    after[to].waited.push(Waited { node: w.of.clone(), ports, readers, places });
                }
            }
        }
        // What else a line holds for a node goes to the line the node is on.
        for (from, p) in self.producers.iter().enumerate() {
            for to in (0..self.now.len()).filter(|&to| !self.before[from].is_disjoint(&self.now[to])) {
                let Some(line) = self.line(to, callers).filter(|l| !Arc::ptr_eq(l, &p.shared)) else { continue };
                let (begun, labels) = {
                    let was = p.shared.lock();
                    let here = |node: &String| self.now[to].contains(node);
                    let begun = was.begun_again.iter().filter(|b| here(&b.node)).cloned().collect::<Vec<_>>();
                    (begun, was.labels.iter().filter(|l| here(&l.0)).cloned().collect::<Vec<_>>())
                };
                let mut line = line.lock();
                line.begun_again.extend(begun);
                line.labels.extend(labels);
            }
        }
        after
    }

    /// What the last run gave on the edges `queue`, on `line` and read by section `to`, is of,
    /// which were within one section.
    fn within(
        &mut self,
        line: &Arc<Shared>,
        queue: &Queue,
        to: usize,
        callers: Option<&Arc<Shared>>,
    ) -> Option<(Vec<Words>, Mark)> {
        let ReadBy::Edge { .. } = queue.by else { return None };
        let by = (0..self.now.len()).find(|&k| self.line(k, callers).is_some_and(|l| Arc::ptr_eq(&l, line)))?;
        let from = (0..self.before.len()).find(|&k| self.before[k].contains(&queue.of) && self.now[by].contains(&queue.of))?;
        let readers = self.shared(from, to);
        if readers.is_empty() {
            return None;
        }
        match self.producers.get(from) {
            Some(p) => p.shared.change(|r| r.program.not_taken(&queue.of, &queue.ports, &readers)).ok()?,
            None => self.old.not_taken(&queue.of, &queue.ports, &readers),
        }
    }

    /// Every section takes over what it does of others, but for the one it goes on from: what each
    /// brought, by its number, and the caller's part's mapping onto the one it goes on from.
    pub(super) fn bring(&mut self, ready: Ready, after: &mut [After], switch: u64) -> (Vec<Brought>, Mapping) {
        self.fill_apart(&ready.brings, after);
        let mut brought: Vec<Brought> = self.now.iter().map(|_| Brought::default()).collect();
        for Bring { to, from, map } in ready.brings {
            // One that crashes meanwhile fails its section, as one in a run.
            let _ = self.both(to, from, |new, old| new.brings(old, map, &mut brought[to], switch));
        }
        (brought, ready.callers)
    }

    /// Of an input node of changes several sections had that are one now, the first's value is
    /// taken: what others were still to take otherwise is given again whole to the state it fills.
    fn fill_apart(&mut self, brings: &[Bring], after: &mut [After]) {
        let mut several: Vec<usize> = brings.iter().map(|b| b.to).collect();
        several.dedup();
        for to in several {
            let others = brings.iter().filter(|b| b.to == to).map(|b| b.from);
            let from: Vec<usize> = self.goes_on(to).into_iter().chain(others).collect();
            let mut first: Vec<(String, Arc<[u32]>)> = vec![];
            for from in from {
                let held = self.at(from, |old| old.not_run()).unwrap_or_default();
                let other = |(input, words): &&(String, Arc<[u32]>)| first.iter().any(|(i, w)| i == input && w != words);
                let inputs: Vec<String> = held.iter().filter(other).map(|h| h.0.clone()).collect();
                if !inputs.is_empty() {
                    let nodes = self.shared(from, to);
                    after[to].fill.push((nodes, inputs));
                }
                let had: HashSet<String> = first.iter().map(|f| f.0.clone()).collect();
                first.extend(held.into_iter().filter(|h| !had.contains(&h.0)));
            }
        }
    }
}
