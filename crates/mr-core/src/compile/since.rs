//! What a switch starts over in the sections reading what it made otherwise, however far on: all
//! that is downstream of it, whatever boundary lies between, in each section as the first new value
//! reaches it.
//!
//! What starts over inside a section is decided as its pipeline takes over ([`super::take_over`]);
//! what is made otherwise there says so by what it gives: every value crossing an asynchronous
//! edge carries the switches it was made since ([`Since`]), each a number of its own. A section
//! taking a value made since a switch the one before was not starts over the state made of it, by
//! the same rule and just before the run that reads it, and what it gives from then on is made
//! since that switch too. The input filling that state is asked for whole
//! ([`CompiledPipeline::restarted`]), and the value that arrived, which may be a part of it or the
//! whole already, is among what is given then: it is none for that state
//! ([`CompiledPipeline::filled_again`]). So nothing waits: until then the old picture stands, made
//! wholly of old state. A value made before and taken meanwhile goes into that state, which is
//! dropped with it; the state that started over holds none. No section is told of another; one that
//! runs nothing as the switch is made, no output it makes asked for, learns it the same way once it
//! is again.
//!
//! A section on a cycle with others reads back what it gave. As it starts over, the values
//! coming back that were made before are none any more: they are dropped until one made since
//! arrives, which starts nothing over again. So too where a section itself started over with the
//! switch, some of its node instances made otherwise, and reads values that are still to come made
//! so: those made before are dropped ([`CompiledPipeline::awaits`]). The same switch arriving by a
//! second way, once what it makes otherwise was given on, is said on as a change of its own, for
//! those reading it to start over again: what they took between held what the second way brought
//! before.
//!
//! Sections joined by a switch, one of them reached by an earlier one and another not, are a section
//! that was reached: nothing made before is taken any more, the state made since goes on, and that
//! of the other's node instances starts over with the next value ([`Known::behindhand`]).
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use crate::{asynchronous::{Arrival, ComesFrom, Feed}, backend::Plan};
use super::CompiledPipeline;

/// The switches a value was made since, by number: it holds nothing made before any of them of
/// what they made otherwise.
pub(crate) type Since = Arc<BTreeSet<u64>>;

/// A number no switch had yet.
pub(crate) fn another() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

/// What a section's pipeline knows of the switches its values, and those it reads, were made since.
#[derive(Default)]
pub(crate) struct Known {
    /// Per node instance made otherwise by any, by id.
    made: HashMap<String, Since>,
    /// Per arriving node instance, by id, those the last value it took was made since; none before
    /// the first.
    took: HashMap<String, Since>,
    /// Per arriving node instance, by id, where a switch joined sections one of which took a value
    /// made since more than another did: the node instances of each such other, by id, and what its
    /// last was made since. The section is reached by what those switches made otherwise, so
    /// nothing made before is taken; the state of these node instances starts over with the next
    /// value.
    behindhand: HashMap<String, Vec<(HashSet<String>, Since)>>,
    /// Per arriving node instance made of what this section gives, by id, those a value must be
    /// made since to be taken.
    awaited: HashMap<String, BTreeSet<u64>>,
    /// Per arriving node instance whose values some of what started over with a switch is made of,
    /// by id, that switch, which they are still to be made since: any made before it and every
    /// later one is not taken.
    coming: HashMap<String, u64>,
    /// The arriving node instances made of what this section gives: the node instance giving it,
    /// the arriving one.
    back: Vec<(usize, usize)>,
    /// Per arriving node instance, every node instance its values are made of, in any section
    /// ([`ComesFrom::behind`]).
    behind: HashMap<usize, Vec<String>>,
    /// Per arriving node instance, the input nodes of other sections its values are made of through
    /// node instances holding no state ([`ComesFrom::fills`]).
    fills: HashMap<usize, Vec<String>>,
    /// The arriving node instances whose values are made of those alone ([`ComesFrom::again`]).
    again: HashSet<usize>,
    /// Per one of those, where its values wait on the way ([`ComesFrom::way`]).
    way: HashMap<usize, Vec<Feed>>,
    /// Per arriving node instance, those of its changes made of nothing given again
    /// ([`ComesFrom::constants`]).
    constants: HashMap<usize, Vec<Feed>>,
    /// The arriving node instances holding the last value that arrived ([`Arrival::holds`]).
    holds: HashSet<usize>,
}

impl Known {
    /// Of the pipeline of `plan`, `arrivals` what arrives there.
    pub(super) fn of(plan: &Plan, arrivals: &[Arrival]) -> Known {
        let mut known = Known::default();
        known.holds.extend(arrivals.iter().filter(|a| a.holds).filter_map(|a| plan.instances.iter().position(|n| n.id == a.instance)));
        known.made_of(plan, arrivals.iter().map(|a| (&a.instance, &a.of)));
        known
    }

    /// The values of each of `arriving`, by id, are made of what is said beside it.
    fn made_of<'a>(&mut self, plan: &Plan, arriving: impl Iterator<Item = (&'a String, &'a ComesFrom)>) {
        let at = |id: &str| plan.instances.iter().position(|n| n.id == id);
        self.back.clear();
        self.again.clear();
        for (instance, of) in arriving {
            let Some(n) = at(instance) else { continue };
            self.back.extend(of.back.iter().filter_map(|s| Some((at(s)?, n))));
            self.fills.insert(n, of.fills.clone());
            self.behind.insert(n, of.behind.clone());
            self.again.extend(of.again.then_some(n));
            self.way.insert(n, of.way.clone());
            self.constants.insert(n, of.constants.clone());
        }
    }

    /// The values of a pipeline begun anew were made since no switch.
    pub(super) fn begin_anew(&mut self) {
        let Known { made, took, behindhand, awaited, coming, back: _, behind: _, fills: _, again: _, way: _, constants: _, holds: _ } = self;
        made.clear();
        took.clear();
        behindhand.clear();
        awaited.clear();
        coming.clear();
    }

    /// The node instances giving what comes back, each with the arriving node instance it comes
    /// back at.
    pub(super) fn back(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.back.iter().copied()
    }

    /// Whether node instance `n` is an arriving one.
    pub(super) fn arrives(&self, n: usize) -> bool {
        self.fills.contains_key(&n)
    }

    /// The node instance of another section arriving node instance `n` stands for; none where `n`
    /// is no such node instance.
    pub(super) fn stands_for(&self, n: usize) -> Option<&str> {
        self.behind.get(&n)?.first().map(String::as_str)
    }

    /// The input nodes of other sections filling what is made of arriving node instance `n`; none
    /// where
    /// `n` is no such node instance.
    pub(super) fn fills(&self, n: usize) -> Option<&[String]> {
        self.fills.get(&n).map(Vec::as_slice)
    }

    /// Whether the input nodes filling what is made of arriving node instance `n`, given again,
    /// make again all its values.
    pub(super) fn given_again(&self, n: usize) -> bool {
        self.again.contains(&n)
    }

    /// Where the values of arriving node instance `n`, made again so ([`Known::given_again`]), wait
    /// on the way from those input nodes, the first places first.
    pub(super) fn way(&self, n: usize) -> &[Feed] {
        self.way.get(&n).map_or(&[], Vec::as_slice)
    }

    /// The first places on the way of the changes arriving node instance `n` hands on that are made
    /// of nothing given again, whose makers give them once more ([`ComesFrom::constants`]).
    pub(super) fn constants(&self, n: usize) -> &[Feed] {
        self.constants.get(&n).map_or(&[], Vec::as_slice)
    }

    /// Whether any arriving node instance hands on such changes ([`Known::constants`]).
    pub(super) fn has_constants(&self) -> bool {
        self.constants.values().any(|c| !c.is_empty())
    }

    /// Whether arriving node instance `n` holds the last value that arrived in a run nothing
    /// arrives in.
    pub(super) fn holds(&self, n: usize) -> bool {
        self.holds.contains(&n)
    }

    /// Whether a value arrived at arriving node instance `id` yet.
    pub(super) fn took(&self, id: &str) -> bool {
        self.took.contains_key(id)
    }

    /// The switches what node instance `id` gives now was made since.
    pub(crate) fn since(&self, id: &str) -> Since {
        self.took.get(id).or_else(|| self.made.get(id)).cloned().unwrap_or_default()
    }

    /// Whether a value of arriving node instance `id` made since `since` is taken: none made before
    /// what is made of it started over with a switch, or before what it comes back from did.
    pub(crate) fn takes(&self, id: &str, since: &Since) -> bool {
        let reached = || !self.behindhand.contains_key(id) || since.last() >= self.took.get(id).and_then(|t| t.last());
        self.awaited.get(id).is_none_or(|a| a.is_subset(since)) && self.coming.get(id).is_none_or(|c| since.last() >= Some(c)) && reached()
    }

    /// The node instances, by id, whose values are made otherwise by `switch`.
    pub(crate) fn made_by(&self, switch: u64) -> impl Iterator<Item = &String> {
        self.made.iter().filter(move |(_, since)| since.contains(&switch)).map(|(id, _)| id)
    }
}

impl CompiledPipeline {
    /// What it knows of the switches its values were made since.
    pub(crate) fn known(&self) -> &Known {
        &self.known
    }

    /// Other parts changed, this one's pipeline did not: the values of each of `arriving`, by id,
    /// are made of what is said beside it from now on.
    pub(crate) fn arrives_from(&mut self, arriving: &[(String, ComesFrom)]) {
        self.known.made_of(&self.plan, arriving.iter().map(|(n, of)| (n, of)));
    }

    /// What `instances` give from now on is made since `switches` too; of the arriving ones among
    /// them, only what is so is taken.
    fn made_since(&mut self, instances: impl IntoIterator<Item = usize>, switches: &BTreeSet<u64>) {
        for n in instances {
            let id = &self.plan.instances[n].id;
            if self.known.arrives(n) {
                let took = self.known.took.get(id).cloned().unwrap_or_default();
                let more: Vec<u64> = switches.difference(&took).copied().collect();
                if !more.is_empty() {
                    self.known.awaited.entry(id.clone()).or_default().extend(more);
                }
            } else {
                Arc::make_mut(self.known.made.entry(id.clone()).or_default()).extend(switches);
            }
        }
    }

    /// Goes on knowing what `old`, whose node instances it takes over by `map`
    /// ([`CompiledPipeline::mapping`]), did, those made otherwise made so by `switch`. Of an
    /// arriving node instance of several, what any knows, the node instances of one that knows less
    /// behindhand.
    pub(super) fn knows_as(&mut self, old: &CompiledPipeline, map: &super::take_over::Mapping, switch: u64) {
        let had = &old.known;
        let ids: HashSet<String> = map.had.iter().map(|&n| self.plan.instances[n].id.clone()).collect();
        let arriving: HashSet<String> = self.known.fills.keys().map(|&n| self.plan.instances[n].id.clone()).collect();
        for (id, since) in had.took.iter().filter(|(id, _)| arriving.contains(*id)) {
            let known = self.known.took.entry(id.clone()).or_insert_with(|| since.clone());
            if known != since {
                Arc::make_mut(known).extend(since.iter());
            }
            // Of each its node instances, till all took over ([`CompiledPipeline::knows_new`]).
            let (mut up, each) = (ids.clone(), self.known.behindhand.entry(id.clone()).or_default());
            for (instances, since) in had.behindhand.get(id).into_iter().flatten() {
                up.retain(|n| !instances.contains(n));
                each.push((instances & &ids, since.clone()));
            }
            each.push((up, since.clone()));
        }
        for (id, &switch) in had.coming.iter().filter(|(id, _)| arriving.contains(*id)) {
            let coming = self.known.coming.entry(id.clone()).or_default();
            *coming = switch.max(*coming);
        }
        for (id, since) in had.made.iter().filter(|(id, _)| !map.apart || ids.contains(*id)) {
            Arc::make_mut(self.known.made.entry(id.clone()).or_default()).extend(since.iter());
        }
        // Awaited still only where it still comes back.
        for (id, switches) in &had.awaited {
            let from = self.known.back.iter().filter(|(_, n)| self.plan.instances[*n].id == *id);
            let given: BTreeSet<u64> = from.flat_map(|(s, _)| self.known.since(&self.plan.instances[*s].id).iter().copied().collect::<Vec<_>>()).collect();
            let still: Vec<u64> = switches.intersection(&given).copied().collect();
            if !still.is_empty() {
                self.known.awaited.entry(id.clone()).or_default().extend(still);
            }
        }
        self.made_since(map.otherwise.iter().copied(), &BTreeSet::from([switch]));
    }

    /// Of its node instances, those `never` in any pipeline it took over from are made since
    /// `switch`, but for the arriving ones.
    pub(super) fn knows_new(&mut self, never: &[usize], switch: u64) {
        let new: Vec<usize> = never.iter().copied().filter(|&n| !self.known.arrives(n)).collect();
        self.made_since(new, &BTreeSet::from([switch]));
        let Known { behindhand, took, .. } = &mut self.known;
        behindhand.retain(|id, each| {
            each.retain(|(instances, since)| !instances.is_empty() && took.get(id) != Some(since));
            !each.is_empty()
        });
        // A node instance now made of what arrived before is made since what that was.
        let took: Vec<(usize, Since)> =
            self.known.fills.keys().filter_map(|&n| Some((n, self.known.took.get(&self.plan.instances[n].id)?.clone()))).collect();
        for (n, since) in took.into_iter().filter(|(_, since)| !since.is_empty()) {
            let mut of = self.made_of(&[n]);
            for (instances, _) in self.known.behindhand.get(&self.plan.instances[n].id).into_iter().flatten() {
                of.retain(|&m| !instances.contains(&self.plan.instances[m].id));
            }
            self.made_since(of, &since);
        }
    }

    /// After every section took over at `switch`, `made` the node instances whose values it made
    /// otherwise, by id: where some of what started over here with it is made of an arriving node
    /// instance's values, themselves still to come made otherwise, those made before are not taken;
    /// and what is made of them is made since the switch only once they came, but where they come
    /// back from here.
    pub(crate) fn awaits(&mut self, made: &HashSet<String>, switch: u64) {
        let started: HashSet<usize> = (0..self.plan.instances.len()).filter(|&n| self.known.made.get(&self.plan.instances[n].id).is_some_and(|s| s.contains(&switch))).collect();
        let mut later = HashSet::new();
        for (&n, _) in self.known.behind.iter().filter(|(_, behind)| behind.iter().any(|id| made.contains(id))) {
            let of = self.made_of(&[n]);
            // Only asked for something by it, nothing here is made of it: it is taken as it comes.
            if of.is_empty() {
                continue;
            }
            let id = &self.plan.instances[n].id;
            // Come back from here, it is awaited so: were what is made of it here made since the
            // switch only once it came, each side of the cycle would wait for the other.
            if self.known.back.iter().any(|(from, to)| *to == n && started.contains(from)) {
                self.known.awaited.entry(id.clone()).or_default().insert(switch);
            }
            if self.known.awaited.get(id).is_some_and(|a| a.contains(&switch)) {
                continue;
            }
            if !of.is_disjoint(&started) {
                self.known.coming.insert(id.clone(), switch);
                later.extend(of);
            }
        }
        for n in later {
            if let Some(since) = self.known.made.get_mut(&self.plan.instances[n].id) {
                Arc::make_mut(since).remove(&switch);
            }
        }
    }

    /// What arrived for the run beginning, `taken`: per arriving node instance, the switches its
    /// value was made since. State made of one made since a switch the node instance's value before
    /// was not starts over, of a node instance of several sections before that of those it is news
    /// to; the arriving node instances whose values, taken too, were made before what they come
    /// back from started over: none any more. Refused where a far machine cannot start over what is
    /// made of them there.
    pub(super) fn arrived_since(&mut self, taken: Vec<(String, Since)>) -> Result<Vec<String>, String> {
        let mut news = vec![];
        for (id, since) in &taken {
            let was = self.known.took.get(id);
            let behindhand = self.known.behindhand.remove(id).unwrap_or_default();
            if behindhand.is_empty() && was.is_some_and(|w| Arc::ptr_eq(w, since) || w == since) {
                continue;
            }
            let n = self.plan.instances.iter().position(|n| n.id == *id).expect("an arriving node instance");
            news.extend(behindhand.into_iter().map(|(instances, was)| (n, since.difference(&was).copied().collect(), true, Some(instances))));
            let was = self.known.took.insert(id.clone(), since.clone());
            let awaited = self.known.awaited.remove(id).unwrap_or_default();
            self.known.coming.remove(id);
            let known = |s: &u64| awaited.contains(s) || was.as_ref().is_some_and(|w| w.contains(s));
            let new: BTreeSet<u64> = since.iter().filter(|s| !known(s)).copied().collect();
            if !new.is_empty() {
                news.push((n, new, was.is_some(), None));
            }
        }
        if news.is_empty() {
            return Ok(vec![]);
        }
        let (mut seeds, mut over) = (vec![], HashSet::new());
        for (n, mut new, before, instances) in news {
            let mut of = self.made_of(&[n]);
            if let Some(instances) = instances {
                of.retain(|&m| instances.contains(&self.plan.instances[m].id));
                of.extend(self.made_of(&of.iter().copied().collect::<Vec<_>>()));
            }
            if before {
                // Said on before, by another way: a change of its own to those told.
                let told = |&m: &usize| self.known.made.get(&self.plan.instances[m].id).is_some_and(|s| new.is_subset(s));
                if of.iter().any(told) {
                    new.insert(another());
                }
                seeds.push(n);
                over.extend(&of);
            }
            self.made_since(of, &new);
        }
        if !seeds.is_empty() {
            self.start_over_of(&seeds, over)?;
        }
        let stale = |(id, _): &(String, Since)| self.known.awaited.contains_key(id);
        Ok(taken.into_iter().filter(stale).map(|(id, _)| id).collect())
    }

    /// Starts over the state of the node instances `of`, made of arriving node instances `seeds`,
    /// as a switch in this section does what it makes otherwise.
    fn start_over_of(&mut self, seeds: &[usize], of: HashSet<usize>) -> Result<(), String> {
        let mut told = Ok(());
        for n in (0..self.plan.instances.len()).filter(|n| of.contains(n)) {
            let Some(run) = self.far_run(n) else { continue };
            let bound = self.plan.instances[n].bound.iter().enumerate();
            let other = |s: usize| self.plan.writer.get(&self.plan.late_source(s)).is_some_and(|w| of.contains(&w.0) || seeds.contains(&w.0));
            let inputs: Vec<usize> = bound.filter(|(_, s)| s.is_some_and(other)).map(|(k, _)| k).collect();
            if !inputs.is_empty() {
                told = told.and(run.tell(&inputs));
            }
        }
        // Never a gate, its state its link; what arrived is itself the state of a node instance
        // made again for it.
        let given = |n: &usize| self.arriving.iter().any(|a| a.shadows.contains(n) || a.carried.contains(n));
        let mut fresh: Vec<usize> = of.into_iter().filter(|n| !self.hands_on.contains(n) && !given(n)).collect();
        fresh.sort_unstable();
        for &n in &fresh {
            if super::take_over::stateful(&self.plan.instances[n].decl) {
                self.object_anew(n);
            }
        }
        self.begin_again(&fresh);
        // What keeps histories of the outputs outside starts them over too.
        self.caller.switched = true;
        // What is here started over all the same: run without the machine, it is not asked again.
        told
    }
}
