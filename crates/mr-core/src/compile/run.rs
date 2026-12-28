//! The caller asking for the next values of its outputs: one run of a part of the pipeline, the
//! schedule's functions in order, and what it gives. The scheduler runs a producer's section by
//! asking its pipeline the same way ([`crate::scheduler`]); no part is run otherwise.

use std::{collections::{HashMap, HashSet}, sync::Arc};

use crate::{Backend, Cells, DynInstance, Io, Value, asynchronous, model::{Access, Combine, Domain, Out, Read, Write}, scheduler::{self, Placed}};
use super::{CompiledPipeline, Slot, Source, bind::written, failure::Failure, native::io_of, share::{Format, Shared}};

/// What a share of a split call wrote, in the order of the outputs, and by slot the keys of its
/// nearest-wins scatters.
type Share = (Vec<Value>, HashMap<usize, Vec<u64>>);

/// What a member's native call left in its [`Io`], per output: the values, and the keys handed.
type Left = (Vec<Option<Value>>, Vec<Option<Vec<u64>>>);

/// One output of a run: the output node's name, its type ([`crate::Port::category_name`]), its
/// value in its stored form and, when its writer wrote it over a grid, that grid's width and
/// height. The pipeline outside decides how to show or save it. Its words are shared with the
/// pipeline, which hands the same words out again while their slot is not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// The output node's name.
    pub name: String,
    /// Its type's name ([`crate::Port::category_name`]).
    pub ty: String,
    /// The parts of its type it holds, by name ([`crate::parts::given`]): with `ty`, what tells
    /// its stored form ([`crate::Port::holding_parts`]).
    pub parts: Vec<String>,
    /// Its value in its stored form.
    pub words: Arc<[u32]>,
    /// The width and height of the grid it was written over, if it was.
    pub extent: Option<[u32; 2]>,
    /// Where it lives, when it is asked for there ([`Format::Here`]) and lives on a device: then
    /// not read back, and its `words` are empty.
    pub lives: Option<Lives>,
    /// The memory holding it for other processes, when it is asked for so ([`Format::Shared`])
    /// and its device gives it: then not read back, and its `words` are empty.
    pub shared: Option<Shared>,
    /// Why it is given as its words, where it is asked for otherwise
    /// ([`CompiledPipeline::give_as`]).
    pub instead: Option<String>,
}

/// An output where it lives: the device's buffer holding it in its type's stored form (its
/// first `words` words, `stored.words` per element, element after element as the grid's rows
/// run), for a reader sharing that device to bind. The handle keeps the buffer alive, and
/// what it holds the run's value: a later run writes only into a buffer nothing holds.
#[derive(Clone)]
pub struct Lives {
    /// The name of the device it lives on ([`crate::Backend::device_name`]).
    pub device: String,
    /// The buffer, as its back end holds it (the type its back end's buffers have).
    pub buffer: crate::Buf,
    /// How many words of it the value fills.
    pub words: usize,
    /// Its type's stored form.
    pub stored: crate::Stored,
    /// The engine of the pipeline holding it.
    pub(super) engine: usize,
}

impl std::fmt::Debug for Lives {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Lives {{ device: {:?}, words: {} }}", self.device, self.words)
    }
}

/// The same buffer, as much of it, on the same device.
impl PartialEq for Lives {
    fn eq(&self, o: &Lives) -> bool {
        Arc::ptr_eq(&self.buffer, &o.buffer) && (self.words, self.engine) == (o.words, o.engine)
    }
}

impl Eq for Lives {}

/// Why an output living on the host is given as its words.
pub(super) const ON_HOST: &str = "its value is on the host, in no memory of a device";

/// One output of a run as [`CompiledPipeline::next_stored`] gives it: its name, its words (shared
/// as [`Output::words`] are) and its type's stored form.
pub type StoredOutput = (String, Arc<[u32]>, crate::Stored);

impl CompiledPipeline {
    /// The next value of every output asked for ([`Output`]; all unless
    /// [`CompiledPipeline::want_outputs`] names fewer; one the running compiled pipeline does not
    /// compute yet is not given, [`CompiledPipeline::asking`]), made by one run of the caller's
    /// section on the thread asking, or why it failed. It waits for no other part: an asynchronous
    /// edge gives it the value that is there, and so does an output another part makes (outputs
    /// made apart, [`crate::asynchronous`]): the last value it finished (the empty value before the
    /// first).
    pub fn next_values(&mut self) -> Result<Vec<Output>, Failure> {
        let mut values = self.next_stated()?;
        // Open functions leaving a far machine's part of a pipeline: the state they are made over.
        for (name, gift) in self.hands.clone() {
            let asynchronous::Gift::Open(ids, read, empties) = gift else { continue };
            let words = self.closure_words(&ids, &read, &empties)?.into();
            values.push(Output { name, ty: String::new(), parts: vec![], words, extent: None, lives: None, shared: None, instead: None });
        }
        Ok(values)
    }

    /// [`CompiledPipeline::next_values`] of the outputs the pipeline states.
    fn next_stated(&mut self) -> Result<Vec<Output>, Failure> {
        self.next_as(|p, name, slot| {
            let (mut lives, mut shared, mut instead) = (None, None, None);
            match p.format(&name) {
                Format::Words if p.gives.is_none() => lives = p.taken_there(&name, slot),
                Format::Words => {}
                Format::Here => match p.where_it_lives(slot) {
                    Some(l) => lives = Some(l),
                    None => instead = Some(ON_HOST.into()),
                },
                Format::Shared => match p.share(&name, slot) {
                    Ok(s) => shared = Some(s),
                    Err(why) => instead = Some(why),
                },
            }
            let words = match lives.is_some() || shared.is_some() {
                true => Arc::from([]),
                false => p.output_words(slot),
            };
            let port = &p.plan.ports[slot];
            Output { name, ty: port.category_name(), parts: crate::parts::given(port), words, extent: p.slots[slot].extent, lives, shared, instead }
        })
    }

    /// The next value of every output asked for ([`CompiledPipeline::next_values`]) as its words
    /// (also of those asked for in another format) and its type's stored form (words of one
    /// element, measure).
    pub fn next_stored(&mut self) -> Result<Vec<StoredOutput>, Failure> {
        self.next_as(|p, name, slot| {
            let stored = p.plan.ports[slot].stored.expect("checked: an output is stored");
            (name, p.output_words(slot), stored)
        })
    }

    /// One run of its part: takes what arrived from the producers it reads, runs the schedule,
    /// gives the producers reading it theirs, and gives each output asked for as `of` says it
    /// (its name and slot). Where the schedule is deterministic, its producers run after it.
    ///
    /// A far machine naming a fallback lost before it or in it is run without from then on
    /// ([`super::diverted`]), and the run gone on with ([`super::gone_on`]).
    fn next_as<T>(&mut self, mut of: impl FnMut(&mut CompiledPipeline, String, usize) -> T) -> Result<Vec<T>, Failure> {
        if matches!(self.source, Source::Part) {
            // Left, where a machine is lost, by the pipeline holding the run.
            return self.run_as(&mut of);
        }
        self.before_fed();
        self.take_answers();
        self.caller.answered = false;
        self.look_at_due();
        // One it cannot run without: found before the run where it is known, else by it.
        let mut found = self.far_runs().find_map(crate::far::Running::lost);
        loop {
            if found.is_some() {
                self.follow_lost(found.take(), false);
            }
            let out = self.run_as(&mut of);
            found = self.leave_lost();
            if found.is_none() {
                self.caller.fed = false;
                if out.is_ok() {
                    self.say_sizeless();
                }
                return out;
            }
        }
    }

    /// The next run is about to be fed: whatever compiled pipeline waits to take over from this one
    /// and is ready (without a far machine lost, of a pipeline handed, of other outputs asked for,
    /// of a switch), and whatever knob waited for its code, does so now, once a run, and none does
    /// from here to that run, which so runs what it is fed. The one place this is looked at, passed
    /// by whatever a run's inputs pass: what is to be given anew is asked
    /// ([`CompiledPipeline::restarted`]), a value is set ([`CompiledPipeline::set_input`]), or the
    /// run begins, fed nothing. A far machine lost that the run itself asks is run without at once
    /// all the same ([`super::diverted`]), as is what the caller itself changes meanwhile (a knob,
    /// an edge observed).
    pub(super) fn before_fed(&mut self) {
        if matches!(self.source, Source::Part) || std::mem::replace(&mut self.caller.fed, true) {
            return;
        }
        self.follow_lost(None, false);
        self.follow_waiting();
    }

    /// Whatever pipeline is ready to take over from this one does: of the pipeline handed, then one
    /// computing the outputs asked for, then the one a switch waits for; and the knobs whose code
    /// is built are set.
    fn follow_waiting(&mut self) {
        self.follow_handed(false);
        self.follow_knobs(false);
        self.follow_asked(false);
        if self.switch.is_some() && self.diverting.is_none() {
            // Made between two runs; one refused is said there (`CompiledPipeline::switching`) and
            // the pipeline runs on.
            let _ = self.switch_waiting();
        }
    }

    /// [`CompiledPipeline::next_as`], once.
    fn run_as<T>(&mut self, of: &mut impl FnMut(&mut CompiledPipeline, String, usize) -> T) -> Result<Vec<T>, Failure> {
        self.producers_turn();
        if let Some((gives, _)) = &self.gives {
            let there = gives.taken_there();
            self.hands_there(there);
        }
        crate::tally::time("run", None, || {
            self.parts.clear();
            self.began = None;
            let holds = self.takes_nothing;
            // What a far machine started over may be owed something made here.
            if self.may_tell() && self.far_runs().next().is_some() {
                self.gather_restarted();
            }
            self.part("feed the producers", CompiledPipeline::feed_producers);
            if self.failed.is_none() {
                self.known.runs(&self.plan);
            }
            self.part("read what is kept on disk", CompiledPipeline::read_kept);
            let out = self.contained(|p| {
                p.hear(holds);
                p.run(holds);
                p.part("give to the producers", CompiledPipeline::give);
                if !matches!(p.source, Source::Part) {
                    p.news = Default::default();
                }
                p.say_back();
                let given = |o: &&(String, usize)| p.wants(&o.0) && p.computes(&o.0);
                let outputs: Vec<_> = p.outputs.iter().filter(given).cloned().collect();
                let out = p.part("read the outputs back", |p| {
                    let mut given = |p: &mut CompiledPipeline, (name, slot): (String, usize)| {
                        // Told for some reader, it is nothing new to the caller, who took it.
                        let again = p.given_before(slot).then(|| (slot, p.slot_of(slot, &[])));
                        let mut out = None;
                        p.with_slots(again.into_iter().collect(), |p| out = Some(of(p, name, slot)));
                        out.expect("given")
                    };
                    outputs.into_iter().map(|o| given(p, o)).collect()
                });
                p.changes_received();
                p.label_outputs();
                p.part("keep on disk", CompiledPipeline::keep);
                p.made_to_its_end();
                p.own_waits = p.finds_own_waits();
                out
            })?;
            if self.options.deterministic && !self.producers.is_empty() {
                self.part("run the producers", |p| asynchronous::round(&p.producers));
            }
            Ok(out)
        })
    }

    /// Where slot `slot`'s value lives, if on a back end holding words and not on the host: where
    /// its writer made it, also once it was read back to the host as well.
    pub(super) fn where_it_lives(&self, slot: usize) -> Option<Lives> {
        let s = &self.slots[slot];
        let made_on = |e: usize| self.plan.writer.get(&slot).is_some_and(|w| self.exec[w.0].contains(&e));
        if s.native.is_some() && !s.held.first().is_some_and(|h| made_on(h.0)) {
            return None;
        }
        let stored = self.plan.ports[slot].stored.expect("checked: an output is stored");
        let (engine, buffer, count) = s.held.first().cloned().expect("a value was not produced");
        let device = self.engines[engine].backend().device_name();
        Some(Lives { device, buffer, words: count * stored.words, stored, engine })
    }

    /// Where slot `slot` lives, given other sections as `name`, if that is where they all read it
    /// ([`CompiledPipeline::hands_there`]): whole there, and none of their changes, which are
    /// joined as words.
    fn taken_there(&mut self, name: &str, slot: usize) -> Option<Lives> {
        let on = self.there.get(name)?;
        let whole = self.plan.writer.get(&slot).is_some_and(|w| self.exec[w.0].len() == 1);
        let lives = self.where_it_lives(slot).filter(|l| whole && Arc::ptr_eq(on, self.engines[l.engine].backend()))?;
        // From now on its buffers come back only once their readers let them go.
        self.lent.entry(slot).or_default();
        Some(lives)
    }

    /// `lives`, an output of its own, as it is handed another section.
    pub(crate) fn there(&self, lives: &Lives) -> asynchronous::Crossing {
        let (backend, buffer) = (self.engines[lives.engine].backend().clone(), lives.buffer.clone());
        asynchronous::Crossing::There(asynchronous::There { backend, buffer, count: lives.words / lives.stored.words.max(1) })
    }

    /// The words `lives` holds, an output of this pipeline handed out where it lives: read back
    /// to the host now (counted in [`CompiledPipeline::downloaded`]), for a reader not sharing its
    /// device; or why the pipeline failed.
    pub fn read_lives(&mut self, lives: &Lives) -> Result<Vec<u32>, Failure> {
        self.contained(|p| p.download(lives.engine, &lives.buffer, lives.words))
    }

    /// Slot `slot`'s value in its stored form for an output or a producer: the words last read
    /// back from it again, shared, not copied, when they were read this run (after its run,
    /// for a producer and then an output), or this run gave it the last run's value (its writer
    /// not run) and no run of its writer wrote it since they were read; else read now into the
    /// slot's scratch memory and copied once into the shared words: into the memory of the words
    /// read last if nothing outside holds them and they are as long, else into new memory.
    pub(super) fn output_words(&mut self, slot: usize) -> Arc<[u32]> {
        let (writes, run) = (self.unwritten(slot), self.counted.runs_begun);
        let last = self.read.remove(&slot);
        if let Some((w, f, words)) = &last && (*f == run || Some(*w) == writes) {
            let words = words.clone();
            self.read.insert(slot, last.expect("matched"));
            return words;
        }
        let mut read = std::mem::take(&mut self.scratch[slot]);
        self.read_words(slot, &mut read);
        self.outputs_read += 1;
        self.words_copied += read.len();
        let mut kept = last.map(|(_, _, k)| k).filter(|k| k.len() == read.len());
        let words = match kept.as_mut().and_then(Arc::get_mut) {
            Some(k) => {
                k.copy_from_slice(&read);
                kept.expect("matched")
            }
            None => Arc::from(&read[..]),
        };
        self.scratch[slot] = read;
        self.read.insert(slot, (self.writes(slot), run, words.clone()));
        words
    }

    /// Runs `run`, part `name` of the run outside its functions: with
    /// `Options::time_functions` on, its wall time is added to the part's
    /// ([`CompiledPipeline::parts`]). Off, `run` alone.
    pub(crate) fn part<T>(&mut self, name: &'static str, run: impl FnOnce(&mut CompiledPipeline) -> T) -> T {
        if !self.options.time_functions {
            return run(self);
        }
        let start = std::time::Instant::now();
        let out = run(self);
        self.add_part(name, start.elapsed());
        out
    }

    /// Adds `took` to the time of part `name` of the last shot.
    pub(crate) fn add_part(&mut self, name: &'static str, took: std::time::Duration) {
        match self.parts.iter_mut().find(|(n, _)| *n == name) {
            Some((_, t)) => *t += took,
            None => self.parts.push((name, took)),
        }
    }

    /// With `Options::time_functions` on, each part of the last shot asking for values outside the
    /// functions it ran (setting knobs and inputs, feeding producers, taking builds, carrying
    /// values over, comparing built code, reading outputs back), by name in the order first
    /// run, and its wall time on the thread making the run. Off, empty.
    pub fn parts(&self) -> Vec<(String, std::time::Duration)> {
        self.parts.iter().map(|&(n, t)| (n.to_string(), t)).collect()
    }

    /// With `Options::time_functions` on, the wall time of the last shot asking for values: its
    /// functions' measured times and its parts ([`CompiledPipeline::parts`]) are inside it. Off,
    /// none.
    pub fn shot_time(&self) -> Option<std::time::Duration> {
        self.shot
    }

    /// Whether the times of a run's functions and parts are measured.
    pub(crate) fn timing(&self) -> bool {
        self.options.time_functions
    }

    /// Keeps `took`, the wall time of the last shot taking a run, if timing.
    pub(crate) fn shot_took(&mut self, took: std::time::Duration) {
        self.shot = self.timing().then_some(took);
    }

    /// After a run: what its node instances said back over their edges stands, at the end each is
    /// said to, in place of what they said before ([`crate::asking::Standing::said`]); where the
    /// request there becomes another by it, a source outside the pipeline is asked and another
    /// section roused. One saying nothing new (nothing arrived for it) goes on wanting what it
    /// said.
    fn say_back(&mut self) {
        for (end, says) in std::mem::take(&mut self.back) {
            let said: Vec<(String, Arc<[u32]>)> = says.iter().map(|(by, slot)| (by.clone(), self.output_words(*slot))).filter(|s| !s.1.is_empty()).collect();
            if !said.is_empty() {
                let (join, own) = (self.plan.ports[says[0].1].together, self.hears.contains(&end));
                match self.scheduler.asked.said(&end, said, join, own) {
                    Some((wants, Some(crate::asking::Hearer::Source(source)))) => _ = source.upgrade().map(|s| s.wants(wants)),
                    Some((_, Some(crate::asking::Hearer::Section(section)))) => _ = section.upgrade().map(|s| self.scheduler.rouse(s)),
                    _ => {}
                }
            }
            self.back.push((end, says));
        }
    }

    /// A run begins: each node instance of it that hears what is asked of it hears the request
    /// standing, where it has not yet. A run made of what it holds is none for a request become
    /// another.
    fn hear(&mut self, holds: bool) {
        for k in 0..self.hears.len() {
            if self.stands_on(&self.hears[k]) {
                continue;
            }
            let Some(wants) = self.scheduler.asked.hear(&self.hears[k], holds) else { continue };
            self.news.given = true;
            let end = self.hears[k].clone();
            let given = self.own_input(&end).cloned().ok_or_else(|| format!("no input node `{end}`"));
            let given = given.and_then(|element| {
                // Nothing is asked any more: what holds nothing said.
                let wants = if wants.is_empty() { crate::input::empty(&self.giver(&end)?.port).into() } else { wants };
                self.give_input(&end, &element, wants, crate::label::Labelled::Unasked)
            });
            if let Err(reason) = given {
                self.failed.get_or_insert(Failure::new(format!("what is asked at `{end}`"), reason));
            }
        }
    }

    /// What the node instances `begun`, asking from nothing again, said they want is void
    /// ([`crate::asking::Standing::void`]).
    pub(super) fn void_said(&self, begun: &HashSet<String>) {
        self.scheduler.asked.void(begun);
    }

    /// What the node instances `made`, made otherwise, want they are to say anew
    /// ([`crate::asking::Standing::awaits`]).
    pub(crate) fn await_said(&self, made: &HashSet<String>) {
        self.scheduler.asked.awaits(made);
    }

    /// The section running function `function` of node instance `instance` starts no run until what
    /// this gives is dropped; none where that is of the section the caller asks, or of no node
    /// instance.
    pub fn pause(&self, instance: &str, function: &str) -> Option<crate::Paused> {
        let at = self.producers.iter().find(|p| p.runs(instance, function))?;
        Some(crate::Paused::new(std::slice::from_ref(at)))
    }

    /// After a run: what it gives the producers reading it joins what waits for them. A value kept,
    /// the functions making it not run since the last was given ([`super::unchanged`]), is no news to
    /// them; changes are ever new, as they are to who reads them in the run.
    fn give(&mut self) {
        let Some((gives, given)) = self.gives.take() else { return };
        let mut beside = vec![];
        for (of, gifts, told) in gives.sources() {
            let labels = self.gift_labels(of, gifts, &given);
            let kept = self.kept_since(of, (of, gifts), &given, &labels) || self.gave_already(gifts, &given);
            beside.push((asynchronous::Mark { labels, ..self.mark_of(of, told) }, kept));
        }
        let news = std::mem::take(&mut self.news);
        gives.give(&news, beside, |g| match g {
            asynchronous::Gift::Stored(n) => {
                let slot = given.iter().find(|g| g.0 == *n).expect("every output made is kept").1;
                let handed = match self.taken_there(n, slot) {
                    Some(lives) => self.there(&lives),
                    None => asynchronous::Crossing::Words(self.output_words(slot)),
                };
                (handed, self.slots[slot].extent)
            }
            asynchronous::Gift::Open(ids, values, empties) => (asynchronous::Crossing::Words(self.closure_state(ids, values, empties).into()), None),
        });
        self.gives = Some((gives, given));
    }

    /// Whether `gifts`, given of node instance `of` with `labels` beside them (`given`: the slots of
    /// those stored), are what was given last as `source`; from now on they are that.
    fn kept_since(&mut self, source: &str, (of, gifts): (&str, &[asynchronous::Gift]), given: &[(String, usize)], labels: &asynchronous::OfPorts) -> bool {
        let now = self.made_by_counts(gifts, given).map(|counts| (counts, self.known.since(of), labels.clone()));
        let kept = now.is_some() && self.gave.get(source) == now.as_ref();
        match now {
            Some(now) => _ = self.gave.insert(source.into(), now),
            None => _ = self.gave.remove(source),
        }
        kept
    }

    /// As a producer's section, after a run: whether `gifts`, which its source `source` hands on of
    /// node instance `of`, are the value it handed on last, kept.
    pub(crate) fn keeps_gifts(&mut self, source: &str, of: &str, gifts: &[asynchronous::Gift], labels: &asynchronous::OfPorts) -> bool {
        let outputs = std::mem::take(&mut self.outputs);
        let kept = self.kept_since(source, (of, gifts), &outputs, labels);
        self.outputs = outputs;
        kept
    }

    /// Per source node instance of an asynchronous edge, or node instance making an output in a
    /// part of its own, the most values a part reading it never took because a newer value replaced
    /// them as they waited (its part ran for another reader or as the caller asked), or because
    /// they were made before a switch what would read them started over with ([`super::since`]).
    /// Reported by the edge as drawn:
    /// under its source node instance, whatever gates stand on it.
    pub fn replaced(&self) -> Vec<(String, u64)> {
        let mut all = self.gives.as_ref().map_or(vec![], |(g, _)| g.replaced());
        all.extend(self.producers.iter().flat_map(|p| p.replaced()));
        per_source(all, u64::max).into_iter().filter(|&(_, k)| k > 0).collect()
    }

    /// Tells every producer this pipeline reads that it runs; a producer that failed
    /// fails the pipeline with its failure. The run and a producer reading producers alike.
    fn feed_producers(&mut self) {
        if self.failed.is_some() {
            return;
        }
        self.held_only = std::mem::take(&mut self.takes_nothing);
        if self.held_only {
            self.labels.next(vec![]);
            return;
        }
        // A value arriving says itself whom it is none for.
        let known = &self.known;
        self.arrived_but.retain(|(n, _)| !known.arrives(*n));
        let begun_again = self.gives.as_ref().map_or(vec![], |g| g.0.begins());
        begun_again.iter().for_each(|b| self.leave_out_before(b));
        let mut taken: Vec<(String, asynchronous::Mark)> = vec![];
        // One with no far machine to do without is made to its end, or fails.
        let kept = !self.feeds.is_empty() && self.may_be_left();
        let mut anew = vec![];
        self.failed = self.feeds.iter().find_map(|f| f.next(&self.known, &mut taken, (&mut anew, &mut self.news), kept));
        self.arrived_anew(&anew);
        if self.failed.is_some() || taken.is_empty() {
            self.labels.next(vec![]);
            return;
        }
        let at = |id: &String| self.plan.instances.iter().position(|n| n.id == *id).expect("an arriving node instance");
        let but: Vec<_> = taken.iter().filter(|t| !t.1.but.is_empty()).map(|(id, m)| (at(id), self.none_here(&m.but))).collect();
        self.arrived_but.extend(but);
        let (taken, mut labels): (Vec<_>, Vec<_>) = taken.into_iter().map(|(id, m)| ((id.clone(), m.since), (id, m.labels))).unzip();
        // Made otherwise since the value before, what is made of it starts over.
        match self.contained(|p| p.arrived_since(taken)) {
            Ok(Ok(stale)) => {
                // Held since an earlier run it is as stale: nothing is made of it and what is new.
                self.feeds.iter().for_each(|f| f.drop_stale(&self.known, &mut anew));
                self.arrived_anew(&anew);
                labels.retain(|(id, _)| !stale.contains(id));
                self.labels.next(labels);
            }
            Ok(Err(reason)) => {
                // Where a machine lost is why, it may be run without.
                let lost = self.far_runs().find_map(crate::far::Running::lost).map(Box::new);
                self.failed = Some(Failure { lost, ..Failure::new("what arrived made otherwise", reason) });
            }
            Err(_) => {}
        }
    }

    /// The next run takes nothing that arrived: it is made of what it holds.
    pub(crate) fn takes_nothing_next(&mut self) {
        self.takes_nothing = true;
    }

    /// Tells every producer this pipeline reads that it runs, taking nothing: a pipeline waiting
    /// for something new lets them start before its first run. A producer that failed fails
    /// the pipeline with its failure, which its next run gives.
    pub(crate) fn start_producers(&mut self) {
        if self.failed.is_none() {
            self.failed = self.feeds.iter().find_map(asynchronous::Feed::start);
        }
    }

    /// What was new in the run just made, taken.
    pub(crate) fn take_news(&mut self) -> asynchronous::News {
        std::mem::take(&mut self.news)
    }

    /// Whether something new waits for this pipeline in a queue of any producer it reads.
    pub(crate) fn has_news(&self) -> bool {
        self.feeds.iter().any(asynchronous::Feed::has_news)
    }

    /// Per source node instance of an asynchronous edge, how many of its values have arrived in
    /// runs so far (each in one run; a run in which none arrived holds the empty value). Reported
    /// by the edge as drawn: under its source node instance, the values its reader took, whatever
    /// gates stand on it (their part taking a value is no arrival). Of several parts reading one,
    /// the least; a part nobody reads takes none and is not counted while another is read.
    pub fn arrived(&self) -> Vec<(String, u64)> {
        let mut all: Vec<(String, asynchronous::Taken)> = self.producers.iter().flat_map(|p| p.arrived()).collect();
        all.extend(self.gives.iter().flat_map(|(g, _)| g.arrived()));
        per_source(all, asynchronous::Taken::min).into_iter().map(|(n, (_, k))| (n, k)).filter(|&(_, k)| k > 0).collect()
    }

    /// How many tasks its scheduler runs: its producers, those made only of input nodes (which
    /// run nothing) left out. Parts in lockstep are one.
    pub fn tasks(&self) -> usize {
        self.producers.iter().filter(|p| p.is_task()).count()
    }

    /// What ran on the cores of each of its units so far: its node instances', each call where the
    /// pipeline placed its node instance. What the caller's thread ran itself (the caller's
    /// section, but for node instances placed on other cores than the default unit's) is on none.
    /// Producers may be running: what they do meanwhile may be counted or not.
    pub fn ran_on(&self) -> Vec<crate::RanOn> {
        self.scheduler.ran_on()
    }

    /// Where its units together own more cores than the machine has: the cores they own, and
    /// those it has. They run all the same, sharing the machine's as the operating system does.
    pub fn cores_over(&self) -> Option<(usize, usize)> {
        let (owned, there) = self.scheduler.owned();
        (owned > there).then_some((owned, there))
    }

    /// What the relays of its gates did so far, its producers' and those of the pipelines it
    /// was compiled from included: shared, so read while it runs.
    pub fn traffic(&self) -> std::sync::Arc<crate::gate::Traffic> {
        self.counted.traffic.clone()
    }

    /// The count of calls through open values' dynamic code that its node instances' values make:
    /// shared, kept by a pipeline compiled from it.
    pub fn open_calls(&self) -> std::sync::Arc<crate::OpenCalls> {
        self.counted.open_calls.clone()
    }

    /// Its producers as they are now, to count the changes asked of them while they ran:
    /// shared, so read while it runs.
    pub fn asked_in_runs(&self) -> crate::AskedInRuns {
        asynchronous::asked_in_runs(&self.producers)
    }

    /// Whether every producer it owns runs nothing until something changes for it (the caller
    /// asks for values or sets something): each waits, seen at one moment, and none roused
    /// another. What the producers did so far is then all they do. So with its sources
    /// ([`CompiledPipeline::source`]): each answered what is wanted of it and says it is settled,
    /// and nothing one gave waits for a run to take it.
    pub fn settled(&self) -> bool {
        self.producers_turn();
        !self.caller.answered && self.rests()
    }

    /// Waits until it is settled ([`CompiledPipeline::settled`]), its producers started where no
    /// run did yet: a run taken then shows, whatever the pace of its sections, what was given it
    /// before they first ran. What its sources give meanwhile is set at their input nodes as it
    /// arrives, for the sections as for that run; what a section made before that waits before what
    /// it makes of it, so whoever takes one picture to trust asks whether it is made of all
    /// ([`CompiledPipeline::settled_as`]).
    pub fn settle(&mut self) {
        // All the sources give as they are asked now is there before a section first runs: one that
        // ran on less has no room for a value more until a run takes that one. Deterministic, a
        // source is asked as a run begins. So of a section reading another: it first runs once
        // that one gave.
        if !self.options.deterministic {
            self.take_waited();
            asynchronous::hold_first(&self.producers);
        }
        self.start_producers();
        loop {
            // Asked before anything is looked at: a task idle since is seen, or waited for no more.
            let seen = self.scheduler.idled();
            if !self.options.deterministic {
                self.take_answers();
            }
            if self.failed.is_some() {
                while asynchronous::release_first(&self.producers) {}
                return;
            }
            // Asked once a turn: ending between two askings, they would rest with one still held.
            if asynchronous::settled(&self.producers) {
                if asynchronous::release_first(&self.producers) {
                    continue;
                }
                if self.rests() {
                    return;
                }
            }
            // Whatever changes how it stands, a section or a source does in a step.
            let sources = self.caller.sources.iter().filter_map(|s| s.0.task_of(&self.scheduler));
            self.scheduler.until_idle(asynchronous::tasks(&self.producers).chain(sources), seen);
            std::thread::yield_now();
        }
    }

    /// Whether the values its last run gave are made of everything given it so far, wherever that
    /// entered: what its caller set and its sources gave, and what they give for what is wanted of
    /// them since. Taken settled ([`CompiledPipeline::settle`]) they need not be: what a section
    /// made before a source answered it waits before what it makes of the answer, and each run
    /// moves one value on. Told by the numbers of the values taken ([`crate::asynchronous`]), so
    /// also of a section that always makes a next value, of which something ever waits; no before a
    /// section is done.
    ///
    /// What a late edge carries is the value of the run before, as the pipeline says, and is not
    /// asked for its own; but what a node instance made, took or is told there and has not heard is,
    /// on a far machine too ([`CompiledPipeline::own_waits`]).
    pub fn holds_all(&self) -> bool {
        self.producers_turn();
        let told = |input: &String| self.caller.sources.iter().any(|s| s.0.input() == crate::asking::told_of(input).unwrap_or(input));
        let taken = !self.news.given && !self.caller.answered && self.caller.handed.is_none() && self.caller.waiting.knobs.is_empty() && !self.is_asked_anew();
        taken
            && !self.own_waits()
            && self.told_all()
            && asynchronous::settled(&self.producers)
            && self.caller.sources.iter().all(|s| s.0.took_all())
            && !self.caller.restarted.iter().any(told)
            && !self.producers.iter().any(|p| p.has_restarted(|input| told(&input.to_string())))
            && asynchronous::hold_all(&self.feeds, &self.producers)
            && self.switching().is_none_or(|s| s.waiting.is_none())
    }

    /// Whether, after its last run, something waits over a late edge for the node instance it is of,
    /// which hears it in the next: what it made or took, or is told ([`crate::Port::reads_own`],
    /// [`crate::Port::hears`]). What it then says may ask for more. Of node instances on a far
    /// machine, as the last shot said.
    pub(crate) fn own_waits(&self) -> bool {
        self.own_waits || self.far_runs().any(crate::far::Running::own_waits)
    }

    /// [`CompiledPipeline::own_waits`] of its own node instances, a run just made. What is said is a
    /// state: the same as was heard in that run says nothing new. So is any whole value; of other
    /// changes, any wait.
    fn finds_own_waits(&mut self) -> bool {
        if self.plan.late.is_empty() {
            return false;
        }
        let mut own = vec![];
        for n in &self.plan.instances {
            for (input, &slot) in n.decl.inputs.iter().zip(&n.bound) {
                let Some((late, &source)) = slot.and_then(|s| Some((s, self.plan.late.get(&s)?))) else { continue };
                let of = input.reads_own.and_then(|own| n.decl.inputs.iter().find(|i| i.name == own));
                if input.hears.is_some() || input.reads_own.is_some() {
                    own.push((late, source, input.changes.is_some(), input.hears.or(of.and_then(|i| i.hears)).is_some()));
                }
            }
        }
        own.into_iter().any(|(late, source, changes, said)| {
            let made = |s: &super::Slot| s.native.is_some() || !s.held.is_empty();
            if !made(&self.slots[source]) || changes && self.is_empty(source) {
                return false;
            }
            if changes && !said || !made(&self.slots[late]) {
                return true;
            }
            let [mut now, mut heard] = [vec![], vec![]];
            self.read_words(source, &mut now);
            self.read_words(late, &mut heard);
            now != heard
        })
    }

    /// Runs settled ([`CompiledPipeline::settle`]), `run` each, until what one gave is made of
    /// everything given so far ([`CompiledPipeline::holds_all`]): that. What makes one picture to
    /// be trusted makes it so. An output of a type of changes ([`crate::Port::changes`]) holds
    /// those of every run it took, joined, none lost; `words`: the name and the words of what a run
    /// gives. A pipeline whose every picture asks its sources for something else never comes to
    /// that, nor does one whose source goes on giving: after `most` it fails, and says so.
    pub fn settled_as<T>(&mut self, most: std::time::Duration, mut run: impl FnMut(&mut CompiledPipeline) -> Result<Vec<T>, Failure>, words: fn(&mut T) -> (&str, &mut Arc<[u32]>)) -> Result<Vec<T>, Failure> {
        let began = std::time::Instant::now();
        let mut before: HashMap<String, Vec<Arc<[u32]>>> = HashMap::new();
        loop {
            // What a run was fed already is that run's.
            if !self.caller.fed {
                self.follow_handed(true);
                self.follow_knobs(true);
            }
            self.settle();
            let mut out = run(self)?;
            // Its sections done with what the run left them: until then none can say.
            self.settle();
            let all = self.holds_all();
            if !all && began.elapsed() > most {
                let why = format!("in {} s no run was made of everything given: what is given or asked for goes on changing", most.as_secs_f32());
                return Err(Failure::new("the pipeline", why));
            }
            for (name, words) in out.iter_mut().map(words) {
                let Some(join) = self.outputs.iter().find(|o| o.0 == name).and_then(|o| self.plan.ports[o.1].changes) else { continue };
                let given = before.entry(name.into()).or_default();
                given.push(words.clone());
                if all && given.len() > 1 {
                    *words = crate::model::joined(join, &given.iter().map(|w| &w[..]).collect::<Vec<_>>());
                }
            }
            if all {
                return Ok(out);
            }
        }
    }

    /// [`CompiledPipeline::next_values`] settled so ([`CompiledPipeline::settled_as`]), within
    /// [`CompiledPipeline::MOST`].
    pub fn settled_values(&mut self) -> Result<Vec<Output>, Failure> {
        self.settled_as(CompiledPipeline::MOST, CompiledPipeline::next_values, |o| (&o.name, &mut o.words))
    }

    /// [`CompiledPipeline::next_stored`] settled so, within [`CompiledPipeline::MOST`].
    pub fn settled_stored(&mut self) -> Result<Vec<StoredOutput>, Failure> {
        self.settled_as(CompiledPipeline::MOST, CompiledPipeline::next_stored, |o| (&o.0, &mut o.1))
    }

    /// How long whoever has no reason for another time waits for a picture made of everything given.
    pub const MOST: std::time::Duration = std::time::Duration::from_secs(60);

    /// Whether no producer has anything to run, and then no source anything to answer: neither one
    /// it has not given, nor one not taken, nor that the readers of its input node began over in a
    /// run, which it is not told yet.
    fn rests(&self) -> bool {
        asynchronous::settled(&self.producers) && !self.sources_to_tell() && self.sources_settled(true)
    }

    /// Asked from work holding a core (a check), its producers may need that core: they have a
    /// turn on it.
    fn producers_turn(&self) {
        if !self.producers.is_empty() && !self.options.deterministic {
            scheduler::turn();
        }
    }

    /// Runs one run: every function of the schedule; `holds`: on what it holds alone.
    fn run(&mut self, holds: bool) {
        let far = self.far_waiting();
        self.begin_told();
        self.timers.called(self.options.deterministic, holds, far, &self.told);
        // The last run's values stay in `last` while this run goes: a late edge gives them, a
        // writer not run gives them again, and a new value may take their memory.
        for (s, l) in self.slots.iter_mut().zip(&mut self.last) {
            *l = std::mem::take(s);
        }
        self.waits = 0;
        self.uploaded = 0;
        self.downloaded = 0;
        self.rounds_run = 0;
        self.follow_requests();
        self.outputs_read = 0;
        self.words_copied = 0;
        self.runs_of_calls = 0;
        self.times.clear();
        self.part("carry values over", |p| {
            p.carry_late();
            p.begin_empty();
            p.follow_left_out();
            p.carry_open();
            p.carry_arrived();
            p.give_what_stands();
        });
        let len = self.schedule.len();
        let in_rounds = |p: &CompiledPipeline, i: usize| p.rounds.iter().position(|r| r.body.contains(&p.schedule[i]));
        let mut i = 0;
        while i < len {
            let start = i;
            match in_rounds(self, i) {
                Some(k) => {
                    while i < len && in_rounds(self, i) == Some(k) {
                        i += 1;
                    }
                    // All of it does, or nothing.
                    if (start..i).any(|i| self.stands_now(self.schedule[i])) {
                        continue;
                    }
                    self.unchanged.all = true;
                    self.run_rounds(k, start..i);
                    self.unchanged.all = false;
                }
                None => {
                    while i < len && in_rounds(self, i).is_none() {
                        i += 1;
                    }
                    self.run_span(start..i);
                }
            }
        }
    }

    /// Runs the functions of `span` of the schedule once, in order: those of a node instance some
    /// of what it reads is none for ([`CompiledPipeline::leaves_out`]), or taking it by turns
    /// ([`super::turns`]), apart from the rest.
    pub(super) fn run_span(&mut self, span: std::ops::Range<usize>) {
        let mut start = span.start;
        for i in span.clone() {
            let n = self.schedule[i].0;
            let turns = self.takes_turns(n);
            if turns || self.leaves_out(n) {
                self.run_calls(start..i);
                match turns {
                    true => self.in_turn(n, |p| p.run_calls(i..i + 1)),
                    false => self.leaving_out(n, |p| p.run_calls(i..i + 1)),
                }
                start = i + 1;
            }
        }
        self.run_calls(start..span.end);
    }

    /// [`CompiledPipeline::run_span`] of functions reading what their slots hold.
    fn run_calls(&mut self, span: std::ops::Range<usize>) {
        let mut i = span.start;
        while i < span.end {
            let (n, f) = self.schedule[i];
            i += 1;
            if self.stands_now((n, f)) || self.waits_now((n, f)) {
                continue;
            }
            if let Some(e) = self.engine_of_run(n, f) {
                // An open function no native caller reads does nothing here (it is compiled
                // into its callers), so it does not end the run of calls.
                let mut calls = vec![(n, f)];
                while i < span.end {
                    let (m, g) = self.schedule[i];
                    if self.engine_of_run(m, g) == Some(e) && self.runs_beside(&calls, m) && !self.fitted_by(&calls, m, g) {
                        calls.push((m, g));
                    } else if !self.compiled_in(m, g) {
                        break;
                    }
                    i += 1;
                }
                calls.retain(|&(m, g)| !self.stands_now((m, g)) && !self.waits_now((m, g)) && self.runs_now(m, g));
                if calls.is_empty() {
                    continue;
                }
                for &(m, g) in &calls {
                    self.fit_late(m, g);
                }
                self.running = calls.clone();
                self.placed(self.lead(&calls), calls.len(), |p| p.run_of_calls(e, &calls, None));
                if self.options.time_functions {
                    // Run on a device: the host's wait for a run of calls is no function's time.
                    calls.iter().for_each(|&c| self.add_time(c, None));
                }
            } else if self.plan.instances[n].decl.functions[f].domain == Domain::Open {
                self.open_call(n, f);
            } else if let [e] = self.exec[n][..]
                && !(0..self.plan.instances[n].bound.len()).any(|i| self.of_split_type(n, i) || self.given_pieces(n, i).is_some())
            {
                if !self.runs_now(n, f) {
                    continue;
                }
                self.fit_late(n, f);
                self.running = vec![(n, f)];
                let native = self.engines[e].facts.native;
                self.placed(n, 1, |p| p.timed((n, f), native, |p| match p.over_gates.iter().position(|c| c.gate == n) {
                    Some(k) => p.cross_closure(k, f, e),
                    None => {
                        // What it gave last is let go first: a node instance keeping it may patch
                        // it in place.
                        written(&p.plan.instances[n], f).into_iter().for_each(|s| p.last[s].native = None);
                        match p.far_open.iter().position(|o| o.instance == n) {
                            Some(k) => p.cross_far(k, f, e),
                            None => p.run_on(n, f, e, None),
                        }
                    }
                }));
            } else {
                self.runs_now(n, f);
                self.fit_late(n, f);
                self.running = vec![(n, f)];
                let native = self.exec[n].iter().all(|&e| self.engines[e].facts.native);
                let run = |p: &mut CompiledPipeline| p.timed((n, f), native, |p| p.split_call(n, f));
                // On a work group, each member's share runs on its own cores.
                if self.members[n].is_empty() { self.placed(n, 1, run) } else { run(self) }
            }
            // Whatever engine it ran on.
            std::mem::take(&mut self.running).into_iter().for_each(|(n, _)| self.told.was_called(n));
        }
    }

    /// Runs `run`, `calls` calls of node instance `n` (and of those beside it), on a core of its
    /// unit; of a node instance of the system's own, where the part runs.
    fn placed(&mut self, n: usize, calls: usize, run: impl FnOnce(&mut CompiledPipeline)) {
        match self.places[n].clone() {
            Some(place) => place.run(calls, || run(self)),
            None => run(self),
        }
    }

    /// The node instance of `calls` that says where they run: the first the pipeline placed.
    fn lead(&self, calls: &[(usize, usize)]) -> usize {
        calls.iter().find(|c| self.places[c.0].is_some()).unwrap_or(&calls[0]).0
    }

    /// Whether the calls of node instance `m` run where `calls` do.
    fn runs_beside(&self, calls: &[(usize, usize)], m: usize) -> bool {
        match (&self.places[self.lead(calls)], &self.places[m]) {
            (Some(a), Some(b)) => a.beside(b),
            _ => true,
        }
    }

    /// Whether function `f` of node instance `n` is an open function only compiled into its
    /// callers.
    fn compiled_in(&self, n: usize, f: usize) -> bool {
        self.plan.instances[n].decl.functions[f].domain == Domain::Open
            && !self.native_open.contains_key(&(n, f))
    }

    /// The engine function `f` of node instance `n` runs on as part of a run of calls: one engine
    /// holding words (not split, not an open function).
    fn engine_of_run(&self, n: usize, f: usize) -> Option<usize> {
        if self.plan.instances[n].decl.functions[f].domain == Domain::Open {
            return None;
        }
        match self.exec[n][..] {
            [e] if !self.engines[e].facts.native => Some(e),
            _ => None,
        }
    }

    /// Makes the value of open function `f` of node instance `n` for its native callers, if one
    /// reads it at run time: holding its type's empty value (or made for what arrived, none having
    /// arrived), it is not called.
    pub(super) fn open_call(&mut self, n: usize, f: usize) {
        let empty = self.arrived_root.get(&n).is_some_and(|r| self.empty_now.contains(r))
            || self.plan.instances[n].slots.iter().any(|s| self.empty_now.contains(s));
        if let Some(&caller) = self.native_open.get(&(n, f)).filter(|_| !empty)
            && self.runs_now(n, f)
        {
            self.running = vec![(n, f)];
            self.take_back(n);
            self.timed((n, f), true, |p| p.native_call(n, f, caller, None));
        }
    }

    /// Runs `run`, function `call` of the run: with `Options::time_functions` on, its wall
    /// time on this thread is added to the function's when `measured` (it runs in the process's
    /// own code; threads it starts are inside that time, not summed), else the function is
    /// said not measured. Off, `run` alone.
    fn timed(&mut self, call: (usize, usize), measured: bool, run: impl FnOnce(&mut CompiledPipeline)) {
        if !self.options.time_functions {
            return run(self);
        }
        let start = measured.then(std::time::Instant::now);
        run(self);
        self.add_time(call, start.map(|s| s.elapsed()));
    }

    /// Adds `took` to the time of function `call` this run: not measured once, not measured.
    fn add_time(&mut self, call: (usize, usize), took: Option<std::time::Duration>) {
        match self.times.iter_mut().find(|(c, _)| *c == call) {
            Some((_, t)) => *t = t.zip(took).map(|(a, b)| a + b),
            None => self.times.push((call, took)),
        }
    }

    /// Runs function `f` of node instance `n` (not an open function) on engine `e`, over `cells` of
    /// its grid if it is a function over a grid (none: all of it).
    pub(super) fn run_on(&mut self, n: usize, f: usize, e: usize, cells: Option<&Cells>) {
        if !self.engines[e].facts.native {
            return self.run_of_calls(e, &[(n, f)], cells);
        }
        if self.built.contains_key(&(n, f, e)) {
            self.group_call(n, f, e);
            return self.mark_extents(n, f);
        }
        self.bring_read(n, f);
        self.native_call(n, f, e, cells);
        self.mark_extents(n, f);
    }

    /// The values function `f` of node instance `n` reads stored brought to the host as Rust
    /// values.
    fn bring_read(&mut self, n: usize, f: usize) {
        for r in self.plan.instances[n].decl.functions[f].reads.clone() {
            if let Read::Input { input, how } = r
                && how != Access::Calls
                && let Some(slot) = self.plan.instances[n].bound[input]
                && self.given_pieces(n, input).is_none()
            {
                self.bring_native(slot);
            }
        }
    }

    /// Runs function `f` of node instance `n` split across its engines, one per device it names or
    /// per member of its work group: each runs its share, as the type written divides
    /// ([`crate::Splitting`]), and the shares are joined into the whole value as each output's
    /// type joins them; a grid each share scatters into whole, by the scatter's combine
    /// ([`CompiledPipeline::joined_by_combine`]). The members of a work group run theirs at once,
    /// each on its own cores, where all are native.
    fn split_call(&mut self, n: usize, f: usize) {
        let (engines, members) = (self.exec[n].clone(), self.members[n].clone());
        let outs = written(&self.plan.instances[n], f);
        let decl = &self.plan.instances[n].decl;
        let items = match decl.functions[f].domain {
            Domain::Items { input } => Some(input),
            _ => None,
        };
        // Over a set, as its own type divides; over the pieces its members wrote, those; over a
        // grid, as the split it reads the pieces of divides, else as the first value it writes at
        // its own index does, read or not, else evenly.
        let scattered = self.scatters(n, f);
        let how = |p: usize| decl.functions[f].how_written(p);
        let own = (0..decl.outputs.len()).find(|&p| how(p).is_some_and(|how| !matches!(how, Out::Scatter(..))));
        let given = items.and_then(|input| self.given_pieces(n, input));
        let given = given.map(|pieces| pieces.iter().map(|p| p.0.clone()).collect::<Vec<Cells>>());
        let by = match (items, own) {
            _ if given.is_some() => None,
            (Some(input), _) => Some(self.splitting(n, input).clone()),
            (None, _) if self.divided_by(n, f).is_some() => self.divided_by(n, f).cloned(),
            (None, Some(port)) => Some(self.joined_by(self.plan.instances[n].slots[port]).expect("checked: what is split says how")),
            (None, None) if decl.functions[f].writes.is_empty() => return,
            (None, None) => None,
        };
        let extent = match items {
            Some(input) => {
                self.bring_read(n, f);
                [self.read_by(n, input).zip(by.as_ref()).map_or(0, |(v, by)| by.count(v) as u32), 1]
            }
            None => self.known_extent(n, f),
        };
        let shares = match (given, by) {
            (Some(given), _) => given,
            (None, Some(by)) => by.shares(extent, engines.len()).unwrap_or_else(|why| super::refuse(why)),
            (None, None) => Cells::even(extent, engines.len()),
        };
        let mut pieces: Vec<Share> = vec![];
        if !members.is_empty() && engines.iter().all(|&e| self.engines[e].facts.native) {
            pieces = self.at_once(n, f, &shares, &members);
        } else {
            for (k, (&e, share)) in engines.iter().zip(&shares).enumerate() {
                match members.get(k) {
                    Some(member) => member.run(1, || self.run_on(n, f, e, Some(share))),
                    None => self.run_on(n, f, e, Some(share)),
                }
                let piece = |&slot: &usize| {
                    self.bring_native(slot);
                    std::mem::take(&mut self.slots[slot]).native.expect("a share was not produced")
                };
                let values = outs.iter().map(piece).collect();
                // Before the next share's take their place.
                let asked = scattered.iter().map(|s| s.0).filter(|&s| self.keyed(s)).collect::<Vec<_>>();
                pieces.push((values, asked.into_iter().map(|s| (s, self.host_keys(s))).collect()));
            }
        }
        let (pieces, mut keys): (Vec<_>, Vec<_>) = pieces.into_iter().unzip();
        let mut pieces: Vec<_> = pieces.into_iter().map(Vec::into_iter).collect();
        for slot in outs {
            let own = pieces.iter_mut().map(|p| p.next().expect("a piece of every output"));
            self.slots[slot] = Slot::default();
            // Each share's grid whole, joined by the scatter's combine; of a type stating no
            // split, nothing but the join the bundle carries joins them.
            if let Some(&(_, combine)) = scattered.iter().find(|(s, _)| *s == slot) {
                let keys = keys.iter_mut().map(|k| k.remove(&slot).unwrap_or_default());
                self.joined_by_combine(slot, combine, own.zip(keys).collect());
            } else if self.joined_by_a_part(slot) || self.plan.ports[slot].splittings.is_empty() {
                self.pieces.insert(slot, shares.iter().cloned().zip(own).collect());
            } else {
                self.slots[slot].native = Some(self.joined(slot, shares.iter().cloned().zip(own).collect()));
            }
        }
        self.mark_extents(n, f);
    }

    /// The slots function `f` of node instance `n` scatters into, each with its combine.
    pub(super) fn scatters(&self, n: usize, f: usize) -> Vec<(usize, Combine)> {
        let instance = &self.plan.instances[n];
        let into = |w: &Write| match *w {
            Write::Output { port, how: Out::Scatter(c) } => Some((instance.slots[port], c)),
            _ => None,
        };
        instance.decl.functions[f].writes.iter().filter_map(into).collect()
    }

    /// The value of `slot` whose pieces, each with the cells it holds, are `pieces`.
    pub(super) fn joined(&mut self, slot: usize, pieces: Vec<(Cells, Value)>) -> Value {
        let reuse = self.last[slot].native.take();
        self.joined_by(slot).expect("checked: what is split says how").join(pieces, reuse)
    }

    /// The split whose join joins the pieces of `slot`: the one its joining section joins by (the
    /// bundle's, or a pipeline's in its place), else that of the type written.
    fn joined_by(&self, slot: usize) -> Option<crate::Splitting> {
        let reader = (0..self.plan.instances.len()).filter(|&m| self.plan.instances[m].bound.contains(&Some(slot)));
        let carried = reader.filter_map(|m| self.dynamic[m].joins()).next();
        carried.or(self.plan.ports[slot].splitting()).cloned()
    }

    /// Whether nothing but joining sections of this run reads `slot`: they join its pieces.
    fn joined_by_a_part(&self, slot: usize) -> bool {
        let mut readers = (0..self.plan.instances.len()).filter(|&m| self.plan.instances[m].bound.contains(&Some(slot))).peekable();
        readers.peek().is_some()
            && readers.all(|m| self.dynamic[m].hands_on())
            && !self.outputs.iter().any(|o| o.1 == slot)
            && !self.plan.late.values().chain(self.plan.copies.values()).any(|&s| s == slot)
    }

    /// The pieces on input `input` of node instance `n`, one per member of its work group, each
    /// with the cells it holds, where they are those the members of a group of the same members
    /// wrote: member k reads piece k.
    fn given_pieces(&self, n: usize, input: usize) -> Option<&[(Cells, Value)]> {
        let pieces = self.pieces.get(&self.plan.instances[n].bound[input]?)?;
        (!self.members[n].is_empty() && pieces.len() == self.members[n].len()).then_some(&pieces[..])
    }

    /// How the value on input `input` of node instance `n` splits: as what is bound says (the
    /// pieces of a split, by the way it divides), else as the type taken does.
    fn splitting(&self, n: usize, input: usize) -> &crate::Splitting {
        let bound = self.plan.instances[n].bound[input].and_then(|s| self.plan.ports[s].splitting());
        let taken = self.plan.instances[n].decl.inputs[input].splitting();
        bound.or(taken).expect("checked: what is read in pieces says how")
    }

    /// The split whose pieces function `f` of node instance `n` reads at its own index, the edge
    /// between them of whatever timing and gates; of several, all divide by one algorithm
    /// ([`crate::split`]). None: it reads none's.
    fn divided_by(&self, n: usize, f: usize) -> Option<&crate::Splitting> {
        let instance = &self.plan.instances[n];
        instance.decl.functions[f].reads.iter().find_map(|r| {
            let Read::Input { input, how: Access::AtOwn } = *r else { return None };
            let mut slot = instance.bound[input]?;
            loop {
                let &(w, _) = self.plan.writer.get(&slot)?;
                let (writer, gives) = (&self.plan.instances[w], &self.dynamic[w]);
                match gives.splits() {
                    None if self.hands_on.contains(&w) && gives.joins().is_none() => slot = writer.bound[0]?,
                    split => return split,
                }
            }
        })
    }

    /// Whether input `input` of node instance `n` is given a bundle of a split type of its own:
    /// then each member is given its own piece.
    fn of_split_type(&self, n: usize, input: usize) -> bool {
        let Some(slot) = self.plan.instances[n].bound[input] else { return false };
        let port = &self.plan.ports[slot];
        port.splitting().is_some_and(|s| s.piece_type() == Some(port.ty))
    }

    /// The Rust value on input `input` of node instance `n`.
    fn read_by(&self, n: usize, input: usize) -> Option<&Value> {
        self.slots[self.plan.instances[n].bound[input]?].native.as_ref()
    }

    /// Function `f` of node instance `n`, on a work group whose members all run native code: each
    /// member's call over its share of `shares`, all at once, each with an object of its own on a
    /// core of its own (`members`); deterministic, one after the other. Per member, what it wrote.
    fn at_once(&mut self, n: usize, f: usize, shares: &[Cells], members: &[Placed]) -> Vec<Share> {
        self.bring_read(n, f);
        let extent = self.known_extent(n, f);
        let grids = self.grids(n, f);
        let fitted = self.fitted(n, f, extent);
        let decl = &self.plan.instances[n].decl.functions[f];
        // Over items, what is read at a call's own index is given as the member's piece of it;
        // a bundle of a split type of its own, however it is read.
        let own = decl.reads.iter().filter_map(|r| match *r {
            Read::Input { input, how: Access::AtOwn } if matches!(decl.domain, Domain::Items { .. }) => Some(input),
            Read::Input { input, .. } if self.of_split_type(n, input) => Some(input),
            _ => None,
        });
        let mut own: Vec<usize> = own.filter(|&i| self.given_pieces(n, i).is_none()).collect();
        own.sort_unstable();
        own.dedup();
        let cut = |share: &Cells| -> Vec<(usize, Value)> {
            own.iter().filter_map(|&i| Some((i, self.splitting(n, i).piece(self.read_by(n, i)?, share)))).collect()
        };
        let cut: Vec<Vec<(usize, Value)>> = shares.iter().map(cut).collect();
        let instance = &self.plan.instances[n];
        let mut mates = self.mates.remove(&n).unwrap_or_else(|| members.iter().map(|_| (instance.decl.new)(&instance.knobs)).collect());
        let function = self.own_fn.get(&(n, f)).copied().unwrap_or(f);
        // The shares hold together each item of the set once.
        let items = shares.iter().map(Cells::len).sum::<usize>() as u32;
        let wanted = self.keys_wanted((n, f));
        let mut ios = vec![];
        for k in 0..members.len() {
            let given = if own.is_empty() { &fitted } else { &cut[k] };
            let cells = matches!(decl.domain, Domain::Grid(_)).then(|| &shares[k]);
            let mut io = io_of(&self.plan, &self.slots, (n, f), (extent, cells), given, (&self.counted.open_calls, &self.feeds, &self.numbers));
            io.share = matches!(decl.domain, Domain::Items { .. }).then(|| (shares[k].clone(), items));
            io.keys_wanted = wanted.clone();
            io.grids = grids.clone();
            for (i, slot) in instance.bound.iter().enumerate() {
                let piece = slot.and_then(|s| self.pieces.get(&s)).filter(|p| p.len() == members.len());
                if let Some(piece) = piece.map(|p| &p[k].1) {
                    io.inputs[i] = Some(piece);
                }
            }
            ios.push(io);
        }
        let mut calls = vec![];
        for (k, ((mate, member), io)) in mates.iter_mut().zip(members).zip(ios).enumerate() {
            calls.push((member.share().clone(), (member, &**self.engines[self.exec[n][k]].backend(), mate, io)));
        }
        let run = |(member, backend, mate, mut io): (&Placed, &dyn Backend, &mut Box<dyn DynInstance>, Io)| {
            member.run(1, || backend.call(mate.as_mut(), function, &mut io));
            (io.outputs, io.keys)
        };
        let gave: Vec<Left> = scheduler::at_once(calls, usize::MAX, run);
        self.mates.insert(n, mates);
        let own = |(k, (gave, keys)): (usize, Left)| {
            let read = |p: usize| !self.plan.instances[n].decl.functions[f].leaves_unread(p);
            let gave = gave.into_iter().enumerate().filter(|g| read(g.0)).filter_map(|(p, v)| Some(self.checked_output((n, f), self.exec[n][k], p, v?)));
            (gave.collect(), self.handed(n, &wanted, keys))
        };
        gave.into_iter().enumerate().map(own).collect()
    }
}

/// Counts per source node instance as drawn, those of one node instance given by several producers
/// (a gated edge's source and its gates) joined by `join`, sorted.
fn per_source<T: Copy>(all: Vec<(String, T)>, join: impl Fn(T, T) -> T) -> Vec<(String, T)> {
    let mut per: Vec<(String, T)> = vec![];
    for (n, k) in all {
        match per.iter_mut().find(|(m, _)| *m == n) {
            Some((_, j)) => *j = join(*j, k),
            None => per.push((n, k)),
        }
    }
    per.sort_by(|a, b| a.0.cmp(&b.0));
    per
}
