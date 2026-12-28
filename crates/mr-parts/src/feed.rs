//! Feeding a pipeline's input nodes from outside, run by run, as the pipeline's code around a
//! pipeline does: a [`World`]'s one value is split per member the pipeline holds (an input of a
//! type of members stands as its members, `INPUT.PART.PART`), each member given that world's values
//! of it (its changes: what is held first, then what changes; how it looks). Members are found by
//! their type, among several of one type by their path; no part is named. A member nobody reads is
//! not made. A reader made anew while the pipeline runs is given what is held now of an input whose
//! values are changes ([`mr_core::Port::changes`]): the first value joined with every change since.
//! So is a member the pipeline held no more for a while (an edge no longer observed) once it holds
//! it again: its feed went on meanwhile, given to nobody. Whatever gives a member's values is a
//! source outside the pipeline ([`mr_core::asking::Source`]), asked on a task of the pipeline's
//! scheduler or, for a pipeline's code in another process, at this end of the connection
//! ([`Feeder::carry`]): a shipped world's feed is one, and a pipeline may write its own
//! ([`Feeder::supplying`]). The pipeline around ticks the one [`Clock`] they share, once a run
//! while its worlds go on. Where the readers of a world's changes say what they want of them, a
//! world gives that alone, part by part ([`Parting`]); where all is wanted, all at once.
use std::collections::BTreeSet;
use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Mutex, MutexGuard};

use mr_core::asking::{Answer, Answers, Request, Source, Sourced, Sources};
use mr_core::{BuiltPipeline, ChangesJoin, Failure, InputElement, InputValue, Library, CompiledPipeline, compile::{Output, StoredOutput}, renderer::{Shot, shoot}};

use crate::World;

/// Whether the input `fed` is `input` or a member of it (`INPUT.PART`, to any depth): an input
/// of a type of members stands as its members held ([`mr_core::members`]), each fed by the
/// world chosen for the input.
pub fn is(fed: &str, input: &str) -> bool {
    fed.strip_prefix(input).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// The feed of the member at `path` (`PART` or `PART.PART`, to any depth) of a value whose type
/// has the members `parts`, by each part's own `members` (in `parts`' order): the members' rule
/// ([`mr_core::members`]), one level at a time; the shared shape of a world's [`World::feed`].
pub fn member(path: &str, parts: &[mr_core::TypePart], members: &[Member]) -> Option<crate::NewFeed> {
    let (head, rest) = path.split_once('.').unwrap_or((path, ""));
    members.get(parts.iter().position(|p| p.name == head)?)?(rest)
}

/// The feed of a member at a path within it ([`member`]).
pub(crate) type Member = fn(&str) -> Option<crate::NewFeed>;

/// A member holding no members: `new` at its own path (the empty rest of [`member`]'s), none
/// below it.
pub(crate) fn leaf(path: &str, new: crate::NewFeed) -> Option<crate::NewFeed> {
    path.is_empty().then_some(new)
}

/// The path within its input of the input node `name` (`INPUT.PART.PART`): the member it is.
fn path(name: &str) -> &str {
    name.split_once('.').map_or("", |s| s.1)
}

/// The feed of `world`'s member of type `ty` (the type input node `name` is given as): the one
/// at the input's path where the world has one there, else the first of that type. The value is
/// of the type given; an input holding another element refuses it, naming the input.
fn fed_by(world: &World, name: &str, ty: std::any::TypeId) -> Option<crate::NewFeed> {
    let of_type = world.members().into_iter().filter(|m| m.1.ty == ty);
    of_type.min_by_key(|m| m.0 != path(name)).map(|m| m.2)
}

/// The input nodes of `inputs` (name, type) some world feeds, each once: their settings are a
/// world's ([`Feeder::set`]), not the pipeline's.
pub fn fed_inputs(inputs: &[(String, String)]) -> Vec<String> {
    let (lib, all) = (crate::library(), crate::worlds());
    let mut fed: Vec<String> = vec![];
    for (name, ty) in inputs {
        let Ok(port) = mr_core::input::stored_type(&lib, ty) else { continue };
        let input = name.split('.').next().unwrap_or(name).to_string();
        if !fed.contains(&input) && all.iter().any(|w| fed_by(&w.1, name, port.ty).is_some()) {
            fed.push(input);
        }
    }
    fed
}
/// The time of a feeder's worlds, and each world's settings: what the sources of their members
/// share. The pipeline around ticks it once a run while its worlds go on ([`Feeder::feed`],
/// [`Feeder::carry`]) and rouses the sources: each gives a value for every tick, and what it is
/// asked for between two ticks moves no time.
#[derive(Clone, Default)]
pub struct Clock {
    time: Arc<Mutex<Time>>,
    /// The world of its feeder whose settings it reads; none: a pipeline's own source.
    world: Option<usize>,
}

#[derive(Default)]
struct Time {
    ticks: u32,
    worlds: Vec<Set>,
}

/// A world's settings as they stand.
#[derive(Clone, Default)]
pub(crate) struct Set {
    pub values: Vec<f64>,
    /// How often they were set, and at which tick last: the world they make begins after it.
    pub times: u32,
    pub since: u32,
}

impl Clock {
    fn time(&self) -> MutexGuard<'_, Time> {
        self.time.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// How often it ticked.
    pub fn ticks(&self) -> u32 {
        self.time().ticks
    }

    /// Its world's settings: a source seeing them set again goes over to the world they make, with
    /// its next tick.
    pub(crate) fn settings(&self) -> Set {
        self.world.map(|w| self.time().worlds[w].clone()).unwrap_or_default()
    }
}

/// How a world's values of one type are given in parts, each part when its readers want it; edge
/// types whose receivers say what they want ([`mr_core::Port::back`]) offer it
/// ([`EdgeType::parting`](crate::EdgeType)), found by type. A type offering none is given whole.
#[derive(Clone, Copy)]
pub struct Parting {
    pub ty: std::any::TypeId,
    /// The source of the parts of a world's feed, on the clock of its feeder.
    pub new: fn(crate::NewFeed, Clock) -> Box<dyn Source>,
    /// What a source giving all says with its value of a number: that all of it is given.
    pub whole: fn(u32) -> Vec<u32>,
}

/// What a world's source begins after, its settings set anew.
#[derive(Default)]
pub struct After {
    /// What its readers hold, as changes from nothing: what they are no longer to hold is taken away
    /// by its first value.
    pub held: Vec<u32>,
    /// How many values its readers were given: its own are numbered on from there.
    pub count: u32,
}

/// What the readers of an input whose values are changes hold beyond its first value: the
/// changes given since. A reader made anew is given the first value and these joined; so may one
/// that was not, which ends as it was: an element taken away since stands there as taken away.
struct Held {
    join: ChangesJoin,
    between: fn(from: &[u32], to: &[u32]) -> Vec<u32>,
    /// The changes given, oldest first, none empty: those before the newest settled now and then
    /// into what differs from the first value ([`Held::take`]).
    later: Vec<Vec<u32>>,
    /// The words of the first value, and those the changes had when last settled.
    first: usize,
    settled: usize,
    /// What was held of the world before, until the first value is given.
    before: Vec<u32>,
}

impl Held {
    /// Of an input held as `port`, its readers holding `before`; `None` where its values are no
    /// changes.
    fn of(port: &mr_core::Port, before: Vec<u32>) -> Option<Held> {
        let join = port.changes?;
        let between = crate::between().into_iter().find(|b| b.ty == port.ty).map(|b| b.changes);
        let unsaid = || panic!("`{}`: a type of changes a world feeds offers `EdgeType::between`", port.ty_name);
        let between = between.unwrap_or_else(unsaid);
        Some(Held { join, between, later: vec![], first: 0, settled: 0, before })
    }

    /// All held now, as one value: `first` and every change since.
    fn now(&self, first: &[u32]) -> Vec<u32> {
        let all: Vec<&[u32]> = std::iter::once(first).chain(self.later.iter().map(Vec::as_slice)).collect();
        let mut now = vec![];
        (self.join)(&all, &mut now);
        now
    }

    /// The feed begins with `first`: the value to give, which also takes away what readers hold
    /// of the world before.
    fn begin(&mut self, first: Vec<u32>) -> Vec<u32> {
        let before = std::mem::take(&mut self.before);
        (self.first, self.settled) = (first.len(), 0);
        self.later = if before.is_empty() { vec![] } else { vec![(self.between)(&before, &first)] };
        self.later.retain(|v| !v.is_empty());
        if self.later.is_empty() { first } else { self.now(&first) }
    }

    /// Takes in the change `value`, just given. Once the changes before it hold more words than
    /// the first value and twice what they had when last settled, they become what differs from
    /// the first value (`first` makes it): what is held stays within that, however many were
    /// given, and settling costs about as much as the changes did. What one settled took away that
    /// the first value never held is not in it: what readers may have missed stands apart
    /// ([`Whole::unheard`]).
    fn take(&mut self, value: &[u32], first: impl FnOnce() -> Vec<u32>) {
        if value.is_empty() {
            return;
        }
        if self.later.iter().map(Vec::len).sum::<usize>() > self.first + 2 * self.settled {
            let first = first();
            let differing = (self.between)(&first, &self.now(&first));
            self.settled = differing.len();
            self.later = vec![differing];
            self.later.retain(|v| !v.is_empty());
        }
        self.later.push(value.to_vec());
    }
}

/// Whether the readers of input `input` say what they want of it, by the inputs (name, type) of the
/// pipeline as compiled ([`mr_core::asking::told`]).
fn said_of(input: &str, inputs: &[(String, String)]) -> bool {
    let told = mr_core::asking::told(input);
    inputs.iter().any(|(name, _)| *name == told)
}

/// Changes made one after another, oldest first: joined into one whenever they came to twice what
/// they were when last joined, so that many cost about as much as they hold words.
#[derive(Default)]
struct Unheard {
    values: Vec<Vec<u32>>,
    joined: usize,
}

impl Unheard {
    fn as_one(&self, join: ChangesJoin) -> Vec<u32> {
        let mut one = vec![];
        join(&self.values.iter().map(Vec::as_slice).collect::<Vec<_>>(), &mut one);
        one
    }
}

/// The source of a world's member given whole: a value for each tick of its clock, the first all
/// there is and, of changes, each later one what changed. Its first answer and the one for
/// readers that hold nothing any more are what holds now: of changes the first value and every
/// change since as one, however many ticks went by unasked. Where its readers say what they want
/// it gives all the same, saying so.
struct Whole {
    new: crate::NewFeed,
    clock: Clock,
    port: mr_core::Port,
    /// The settings its feed is made at.
    settings: Set,
    /// The feed under way; `None`: its next value is its first.
    feed: Option<crate::Feed>,
    /// Of changes, what its readers hold beyond its first value.
    held: Option<Held>,
    /// Of changes: what its readers may not have had of those after the first value, which is what
    /// was made since it was last asked for the values one by one, and of a world set anew among
    /// them what that takes away.
    unheard: Unheard,
    /// The ticks its values are made up to, how many values that is in all and of its feed as
    /// set, and whether any was given.
    at: u32,
    count: u32,
    made: u32,
    answered: bool,
    /// What says of a value's number that it gives all, where the type says such things.
    whole: Option<fn(u32) -> Vec<u32>>,
}

impl Whole {
    /// Its next value: of changes, those since the value before, of the first value since nothing.
    /// With its settings set since the last, the first of the world they make, which takes away
    /// what its readers hold of the one before.
    fn next(&mut self) -> Vec<u32> {
        let now = self.clock.settings();
        if now.times != self.settings.times {
            let before = if self.held.is_some() { self.now() } else { vec![] };
            (self.settings, self.feed, self.made) = (now, None, 0);
            self.held = Held::of(&self.port, before);
        }
        (self.at, self.count, self.made) = (self.at.wrapping_add(1), self.count.wrapping_add(1), self.made + 1);
        let Some(feed) = &mut self.feed else {
            let first = self.feed.insert((self.new)(&self.settings.values))();
            let Some(held) = &mut self.held else { return first };
            let value = held.begin(first);
            let gone = held.later.clone();
            gone.into_iter().for_each(|v| self.missed(v));
            return value;
        };
        let value = feed();
        if let Some(held) = &mut self.held {
            held.take(&value, || (self.new)(&self.settings.values)());
            self.missed(value.clone());
        }
        value
    }

    /// Its readers may not have had the changes `value`, made after those they may not have had.
    fn missed(&mut self, value: Vec<u32>) {
        let join = self.port.changes.expect("asked of changes only");
        self.unheard.values.push(value);
        if self.unheard.values.iter().map(Vec::len).sum::<usize>() > 2 * self.unheard.joined {
            let one = self.unheard.as_one(join);
            self.unheard = Unheard { joined: one.len(), values: vec![one] };
        }
    }

    /// All its readers hold now, as changes for a reader made anew and for one that heard all but
    /// what is unheard. Asked of changes only.
    fn now(&self) -> Vec<u32> {
        let (join, held) = (self.port.changes.expect("asked of changes only"), self.held.as_ref().expect("of changes"));
        let held = if self.feed.is_some() { held.now(&(self.new)(&self.settings.values)()) } else { held.before.clone() };
        let mut all = vec![];
        join(&[&self.unheard.as_one(join), &held], &mut all);
        all
    }
}

impl Source for Whole {
    fn asked(&mut self, wanted: &Request, to: &mut Answers) {
        let ticks = self.clock.ticks();
        let mut values = vec![];
        // Asked for the next values, the readers took those before.
        if self.at != ticks && !wanted.anew {
            self.unheard = Unheard::default();
        }
        while self.at != ticks {
            values.push(self.next());
        }
        let says = |s: &Whole| s.whole.filter(|_| wanted.wants.is_some()).map_or(vec![], |whole| whole(s.count));
        if self.answered && !wanted.anew {
            values.into_iter().for_each(|v| to.give(v, says(self)));
            return;
        }
        // What holds now, once time began: the one value just made, or all of them as one.
        let first = values.len() == 1 && self.made == 1;
        let now = match values.pop() {
            Some(value) if first || self.held.is_none() => value,
            _ if self.at == 0 || self.held.is_none() => return,
            _ => self.now(),
        };
        self.answered = true;
        to.give(now, says(self));
    }
}

/// The source of `world`'s member the input node `name`, held as `port`, is, on `clock`: where its
/// readers say what they want (`in_parts`) and the type states how, one giving it in parts
/// ([`Parting`]), else one giving all. `None` where the world has no such member.
fn source(world: &World, name: &str, port: &mr_core::Port, clock: Clock, in_parts: bool) -> Option<Box<dyn Source>> {
    let new = fed_by(world, name, port.ty)?;
    let parting = crate::parting().into_iter().find(|p| p.ty == port.ty);
    if let Some(parting) = parting.filter(|_| in_parts) {
        return Some((parting.new)(new, clock));
    }
    let (settings, held, whole) = (clock.settings(), Held::of(port, vec![]), parting.map(|p| p.whole));
    // One first held while the others go on gives first what they hold: it began with them.
    let (port, feed, unheard, at) = (port.clone(), None, Unheard::default(), settings.since);
    Some(Box::new(Whole { new, clock, port, settings, feed, held, unheard, at, count: 0, made: 0, answered: false, whole }))
}

/// One input node fed.
struct Given {
    input: String,
    /// What its values are made of, and what is said of them: its types, with no parts.
    element: InputElement,
    told: Option<InputElement>,
    /// The world in [`Feeder::worlds`] feeding it; `None`: the pipeline's own source.
    world: Option<usize>,
    /// Its source, until it is where it runs; and there ([`CompiledPipeline::source`],
    /// [`Sources`]).
    source: Option<Box<dyn Source>>,
    sourced: Option<Arc<Sourced>>,
    /// The pipeline holds it no more: its source goes on, giving to nobody.
    gone: bool,
}

impl Given {
    fn of(input: &str, ty: &str, port: &mr_core::Port, source: Box<dyn Source>, world: Option<usize>) -> Given {
        let told = port.back.port().map(|back| InputElement::of(&back(mr_core::PortRole::UNNAMED).category_name(), &[]));
        Given { input: input.into(), element: InputElement::of(ty, &[]), told, world, source: Some(source), sourced: None, gone: false }
    }

    /// `answer` as its input's value, and before it what is said of it, if anything: a pipeline
    /// given both takes them at once ([`CompiledPipeline::set_input`]).
    fn values(&self, answer: Answer) -> Vec<InputValue> {
        let told = self.told.clone().filter(|_| !answer.says.is_empty());
        let told = told.map(|element| (mr_core::asking::told(&self.input), element, answer.says));
        told.into_iter().chain([(self.input.clone(), self.element.clone(), answer.value)]).collect()
    }
}

/// A pipeline whose views ask for what the worlds fed to it and made in it use ([`Feeder::asked`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    /// The pipeline, each feature a view says nothing of asked for (1) where a world uses it,
    /// else not (0); what a view says stays.
    pub pipeline: BuiltPipeline,
    /// Each world fed or made inside, by name, with the features it uses at its settings.
    pub uses: Vec<(&'static str, BTreeSet<&'static str>)>,
    /// What is asked for that no view said: input node, feature.
    pub requested: Vec<(String, &'static str)>,
    /// What a world uses and a view says it does without: input node, feature.
    pub left_out: Vec<(String, &'static str)>,
}

impl Asked {
    /// `pipeline` as it stands, no world fed to it.
    pub fn bare(pipeline: &BuiltPipeline) -> Asked {
        Asked { pipeline: pipeline.clone(), ..Asked::default() }
    }

    /// Whether one of the worlds uses `feature`.
    pub fn used(&self, feature: &str) -> bool {
        self.uses.iter().any(|u| u.1.contains(feature))
    }

    /// The worlds using `feature`, by name.
    pub fn using(&self, feature: &str) -> String {
        self.uses.iter().filter(|u| u.1.contains(feature)).map(|u| u.0).collect::<Vec<_>>().join(", ")
    }

    /// What each world uses and what of it is left out, a line each.
    pub fn said(&self) -> Vec<String> {
        let list = |all: &BTreeSet<&str>| if all.is_empty() { "no feature".into() } else { all.iter().copied().collect::<Vec<_>>().join(", ") };
        let uses = self.uses.iter().map(|(world, all)| format!("world `{world}` uses {}", list(all)));
        let without = self.left_out.iter().map(|(view, f)| format!("left out: {f}, which `{view}` says it does without"));
        uses.chain(without).collect()
    }

    /// Of the refusals `reasons`, how to go without what no view said and they name; `None`: they
    /// name none.
    pub fn without(&self, reasons: &[mr_core::Invalid]) -> Option<String> {
        let named = |f: &str| reasons.iter().any(|r| r.reason.contains(&format!("`{f}`")));
        let off: Vec<String> = self.requested.iter().filter(|r| named(r.1)).map(|(view, f)| format!("{view}.{f}=0")).collect();
        (!off.is_empty()).then(|| format!("asked for as the world uses it; to go without: {}", off.join(" ")))
    }
}
/// What feeds a pipeline's input nodes: worlds, each with its settings, and the pipeline's own
/// sources, all on one clock.
pub struct Feeder {
    /// The worlds feeding some input, by name; their settings' values are the clock's.
    worlds: Vec<(&'static str, World)>,
    clock: Clock,
    fed: Vec<Given>,
    /// Where its sources run for a pipeline in another process ([`Feeder::carry`]).
    apart: Sources,
}

impl Feeder {
    /// For each of `inputs` (name, type as [`mr_core::Port::category_name`] names it) that is a
    /// member a world feeds (of the input's type, at the input's path where it has several), that
    /// world at its default settings; refused, naming the input and the worlds, where several feed
    /// it: there is no default world (choose one: [`Feeder::choosing`]).
    pub fn new(inputs: &[(String, String)]) -> Result<Feeder, String> {
        Feeder::choosing(inputs, &[])
    }

    /// [`Feeder::choosing`] world `world` for every input it feeds.
    pub fn of_world(inputs: &[(String, String)], world: &str) -> Result<Feeder, String> {
        let chosen: Vec<(String, String)> = inputs.iter().map(|i| (i.0.clone(), world.to_string())).collect();
        Feeder::choosing(inputs, &chosen)
    }

    /// [`Feeder::new`], an input `chosen` names (input, world) being fed by that world where it
    /// feeds the input.
    pub fn choosing(inputs: &[(String, String)], chosen: &[(String, String)]) -> Result<Feeder, String> {
        Feeder::among(&crate::worlds(), inputs, chosen)
    }

    /// [`Feeder::choosing`] among the worlds `all` (name, world) only; one taken that is refused
    /// for what it declares ([`crate::refused_worlds`]) is refused here, saying so.
    pub fn among(all: &[(&'static str, World)], inputs: &[(String, String)], chosen: &[(String, String)]) -> Result<Feeder, String> {
        let lib = crate::library();
        // The worlds used, by their place in `all`.
        let (mut used, mut worlds, mut fed) = (vec![], vec![], vec![]);
        let clock = Clock::default();
        // Each input's member types (an input of a type of members stands as its members):
        // the world is chosen once per input, among the worlds feeding any of its members.
        let ports: Vec<Option<mr_core::Port>> =
            inputs.iter().map(|(_, ty)| mr_core::input::stored_type(&lib, ty).ok()).collect();
        let feeds = |w: usize, j: usize| fed_by(&all[w].1, &inputs[j].0, ports[j].as_ref()?.ty);
        let mut choice: Vec<(&str, usize)> = vec![];
        for (k, (name, ty)) in inputs.iter().enumerate() {
            let Some(port) = &ports[k] else { continue };
            let input = name.split('.').next().unwrap_or(name);
            let w = match choice.iter().find(|c| c.0 == input) {
                Some(c) => c.1,
                None => {
                    let of_input = |j: usize| is(&inputs[j].0, input) && ports[j].is_some();
                    let feeding: Vec<usize> = (0..all.len())
                        .filter(|&w| (0..inputs.len()).any(|j| of_input(j) && feeds(w, j).is_some()))
                        .collect();
                    let named = chosen.iter().find(|c| c.0 == input || is(name, &c.0)).map(|c| c.1.as_str());
                    let w = match feeding.iter().find(|&&w| Some(all[w].0) == named) {
                        Some(&w) => w,
                        None => match feeding[..] {
                            [] => continue,
                            [w] => w,
                            _ => {
                                let names: Vec<&str> = feeding.iter().map(|&w| all[w].0).collect();
                                let ty = if input == name { format!(" of type {ty}") } else { String::new() };
                                return Err(format!(
                                    "input node `{input}`{ty} may be fed by several worlds ({}) and none is chosen",
                                    names.join(", ")
                                ));
                            }
                        },
                    };
                    choice.push((input, w));
                    w
                }
            };
            if feeds(w, k).is_none() {
                continue;
            }
            let world = match used.iter().position(|&u| u == w) {
                Some(at) => at,
                None => {
                    if let Some(refused) = crate::refused_worlds(&all[w..=w]).pop() {
                        return Err(refused);
                    }
                    used.push(w);
                    let (name, world) = &all[w];
                    worlds.push((*name, world.clone()));
                    clock.time().worlds.push(Set { values: world.defaults(), ..Set::default() });
                    worlds.len() - 1
                }
            };
            let on = Clock { world: Some(world), ..clock.clone() };
            let source = source(&worlds[world].1, name, port, on, said_of(name, inputs)).expect("it feeds the input");
            fed.push(Given::of(name, ty, port, source, Some(world)));
        }
        Ok(Feeder { worlds, clock, fed, apart: Sources::default() })
    }

    /// Its clock, for a pipeline's own source that goes on with its worlds ([`Feeder::supplying`]).
    pub fn clock(&self) -> Clock {
        self.clock.clone()
    }

    /// Feeds input `input` (name, type; of a type of members, one of them, as
    /// [`CompiledPipeline::inputs`] names it) by `source`, the pipeline's own, in place of a
    /// world's member. Refused, saying why, for a type no input is of, and for one whose changes
    /// another source began: its readers hold them.
    pub fn supplying(&mut self, input: &(String, String), source: Box<dyn Source>) -> Result<(), String> {
        let (name, ty) = input;
        let port = mr_core::input::stored_type(&crate::library(), ty)?;
        let at = self.fed.iter().position(|f| f.input == *name);
        if at.is_some_and(|k| self.fed[k].sourced.is_some()) && self.clock.ticks() > 0 && port.changes.is_some() {
            return Err(format!("the changes of input node `{name}` were begun by another source"));
        }
        let fed = Given::of(name, ty, &port, source, None);
        match at {
            Some(k) => self.fed[k] = fed,
            None => self.fed.push(fed),
        }
        Ok(())
    }

    /// The world, by its place in `worlds`, feeding input `input` or a member of it.
    fn world_of(&self, input: &str) -> Option<usize> {
        self.fed.iter().filter(|f| is(&f.input, input)).find_map(|f| f.world)
    }

    /// `pipeline`, of `lib`, its views asking for what the worlds fed and those made inside use, at
    /// their settings: for
    /// each input whose type states features ([`mr_core::Parts::stated`](field@mr_core::Parts::stated)),
    /// each it says nothing of is asked for where a world uses it, whether the pipeline
    /// supports it or not (one that does not is then refused, naming it), else not. The one place
    /// that default is made: whoever chooses the worlds compiles what this gives.
    pub fn asked(&self, pipeline: &BuiltPipeline, lib: &Library) -> Asked {
        let set = self.clock.time().worlds.clone();
        let fed = self.worlds.iter().zip(&set).map(|((name, world), set)| (*name, world.features_at(&set.values)));
        let uses = fed.chain(mr_core::features::used_inside(pipeline, lib)).collect();
        let mut asked = Asked { uses, ..Asked::bare(pipeline) };
        let mut inputs = std::mem::take(&mut asked.pipeline.inputs);
        for i in &mut inputs {
            let parts = mr_core::input::stored_type(lib, &i.ty).ok().and_then(|p| p.parts);
            for &f in parts.map_or(&[][..], |p| p.stated) {
                let used = asked.used(f);
                match i.fields.iter().rev().find(|g| g.0 == f).map(|g| g.1) {
                    None => {
                        i.fields.push((f.into(), f64::from(u8::from(used))));
                        asked.requested.extend(used.then(|| (i.name.clone(), f)));
                    }
                    Some(said) => asked.left_out.extend((used && said == 0.0).then(|| (i.name.clone(), f))),
                }
            }
        }
        asked.pipeline.inputs = inputs;
        asked
    }

    /// Whether input `input` is fed.
    pub fn feeds(&self, input: &str) -> bool {
        self.fed.iter().any(|f| !f.gone && is(&f.input, input))
    }

    /// The world feeding input `input`.
    pub fn world(&self, input: &str) -> Option<&'static str> {
        self.world_of(input).map(|w| self.worlds[w].0)
    }

    /// The settings of the world feeding input `input`.
    pub fn settings(&self, input: &str) -> &'static [mr_core::KnobDecl] {
        self.world_of(input).map_or(&[], |w| self.worlds[w].1.settings)
    }

    /// Sets `setting` of the world feeding input `input` to `value`, on its
    /// steps ([`mr_core::KnobDecl::rounded`]); every input it feeds starts
    /// anew with the clock's next tick (the next value of its changes is the whole of the new
    /// world, and takes away what readers hold of the one before). Refused, saying why, for an
    /// input fed by none or a setting it has not.
    pub fn set(&mut self, input: &str, setting: &str, value: f64) -> Result<(), String> {
        let w = self.world_of(input).ok_or(format!("no input node `{input}` fed by a world"))?;
        let world = &self.worlds[w].1;
        let Some(i) = world.settings.iter().position(|s| s.name == setting) else {
            let names: Vec<&str> = world.settings.iter().map(|s| s.name).collect();
            return Err(format!("the world feeding `{input}` has no setting `{setting}` (it has: {})", names.join(", ")));
        };
        let mut time = self.clock.time();
        let ticks = time.ticks;
        let set = &mut time.worlds[w];
        set.values[i] = world.settings[i].rounded(value);
        (set.times, set.since) = (set.times + 1, ticks);
        Ok(())
    }

    /// The clock ticks, and every source is roused: its worlds go on by one value.
    fn tick(&mut self) {
        let mut time = self.clock.time();
        time.ticks = time.ticks.wrapping_add(1);
        drop(time);
        self.fed.iter().filter_map(|f| f.sourced.as_ref()).for_each(Sourced::rouse);
    }

    /// The fed inputs as the pipeline holds them now (`inputs`: name, type): where observing
    /// changed the members an input of a type of members stands as, one come that was never held
    /// is fed by the world chosen for its input, its source giving first what one held from the
    /// start holds now. One gone is given nothing, its source going on, and back, what holds now
    /// ([`CompiledPipeline::source`]).
    fn follow(&mut self, inputs: &[(String, String)]) {
        for f in &mut self.fed {
            f.gone = !inputs.iter().any(|(n, _)| *n == f.input);
        }
        if inputs.iter().all(|(n, _)| self.fed.iter().any(|f| f.input == *n)) {
            return;
        }
        let lib = crate::library();
        for (name, ty) in inputs {
            if self.fed.iter().any(|f| f.input == *name) {
                continue;
            }
            let input = name.split('.').next().unwrap_or(name);
            let Some(world) = self.world_of(input) else { continue };
            let Ok(port) = mr_core::input::stored_type(&lib, ty) else { continue };
            let on = Clock { world: Some(world), ..self.clock.clone() };
            let Some(source) = source(&self.worlds[world].1, name, &port, on, said_of(name, inputs)) else { continue };
            self.fed.push(Given::of(name, ty, &port, source, Some(world)));
        }
    }

    /// The next run of `compiled` shows its worlds a tick on: each fed input it holds has its
    /// source at it ([`CompiledPipeline::source`], which asks it between runs too), the clock
    /// ticks, and what the sources give for it, and for readers whose state started over, is waited
    /// for. What waits to take over from the pipeline does so first, else after that run
    /// ([`CompiledPipeline::restarted`]).
    pub fn feed(&mut self, compiled: &mut CompiledPipeline) -> Result<(), String> {
        // The pipeline that runs next is the one fed: its sources hear whose readers began over.
        compiled.restarted();
        let inputs = compiled.inputs();
        self.follow(&inputs);
        for f in self.fed.iter_mut().filter(|f| !f.gone) {
            if let Some(source) = f.source.take() {
                f.sourced = Some(compiled.source_of(&f.input, f.element.clone(), source)?);
            }
        }
        self.tick();
        self.fed.iter().filter_map(|f| f.sourced.as_ref()).for_each(Sourced::wait);
        Ok(())
    }

    /// For a pipeline in another process, or held elsewhere: its sources run here, and `cross`
    /// hands the pipeline what they gave and brings what its readers ask of them
    /// ([`mr_core::renderer::Isolated::carry`], [`CompiledPipeline::carry`]; `None`: the pipeline
    /// failed). What is asked crosses first; the clock ticks where the worlds go on (`goes_on`: a
    /// request alone moves no time); what the sources give for both crosses, and what is asked on
    /// that (by readers that hold nothing any more) is answered at once. To be called before each
    /// run is asked for, and whenever else the pipeline around likes. Whether every source has
    /// answered what is asked of it as that stands, with nothing more on its way; a source that
    /// crashed instead, and why.
    pub fn carry(
        &mut self,
        goes_on: bool,
        mut cross: impl FnMut(Vec<(String, Answer)>) -> Option<Vec<(String, Request)>>,
    ) -> Result<bool, String> {
        self.apart();
        let Some(mut requests) = cross(vec![]) else { return Ok(true) };
        if goes_on {
            self.tick();
        }
        loop {
            let answers = self.apart.carry(std::mem::take(&mut requests))?;
            if answers.is_empty() {
                break;
            }
            match cross(answers) {
                Some(asked) if !asked.is_empty() => requests = asked,
                _ => break,
            }
        }
        Ok(self.apart.settled())
    }

    /// Its sources run here, for a pipeline elsewhere ([`Feeder::carry`]).
    fn apart(&mut self) {
        for f in &mut self.fed {
            if let Some(source) = f.source.take() {
                f.sourced = Some(self.apart.source(&f.input, source));
            }
        }
    }

    /// The readers of each of `inputs` hold nothing any more, as a pipeline elsewhere named them
    /// ([`mr_core::renderer::Shot::restarted`]) before anything of them crossed: each fed one's
    /// source gives next what holds now ([`Feeder::carry`]).
    pub fn anew(&mut self, inputs: &[String]) {
        self.apart();
        inputs.iter().for_each(|input| self.apart.anew(input));
    }

    /// Its worlds a tick on, as the input values of a pipeline given them with nothing crossing
    /// (a run asked for once, a pipeline fed by hand): each fed input's next value, what its
    /// source says of it before it; of each input of `anew`, whose readers hold nothing any
    /// more, what holds now.
    pub fn values(&mut self, anew: &[String]) -> Vec<InputValue> {
        self.anew(anew);
        self.given(true, vec![])
    }

    /// What its sources give, as input values, nothing crossing but what `asked` says is asked of
    /// them; `goes_on`: a tick on.
    pub(crate) fn given(&mut self, goes_on: bool, asked: Vec<(String, Request)>) -> Vec<InputValue> {
        let (mut given, mut asked) = (vec![], Some(asked));
        let crossed = self.carry(goes_on, |answers| {
            given.extend(answers);
            Some(asked.take().unwrap_or_default())
        });
        crossed.unwrap_or_else(|crashed| panic!("{crashed}"));
        let of = |(input, answer): (String, Answer)| self.fed.iter().find(|f| f.input == input).map(|f| f.values(answer));
        given.into_iter().filter_map(of).flatten().collect()
    }
}

/// What setting an input of `compiled` came to (`set`) as a run's failure: a value it refused.
/// None of a failed pipeline, which refuses every value: its run says why.
pub(crate) fn taken(set: Result<(), String>, compiled: &CompiledPipeline) -> Result<(), Failure> {
    match set {
        Err(reason) if compiled.failure().is_none() => Err(Failure::new("the pipeline's inputs", reason)),
        _ => Ok(()),
    }
}

/// A pipeline with the worlds fed to its input nodes: each run asked of it ticks their clock
/// first ([`Feeder::feed`]), and gives the view's number where an input holds it
/// ([`crate::view_number`]). Otherwise it is the pipeline.
pub struct Fed {
    pub compiled: CompiledPipeline,
    pub feeder: Feeder,
    /// The runs asked of it so far.
    runs: u32,
}

impl Fed {
    /// `compiled` fed world `world` (at its default settings) at each input node it feeds, any
    /// other input by the one world feeding it ([`Feeder::of_world`]).
    pub fn with(compiled: CompiledPipeline, world: &str) -> Result<Fed, String> {
        let feeder = Feeder::of_world(&compiled.inputs(), world)?;
        Ok(Fed::of(compiled, feeder))
    }

    /// `compiled` fed by `feeder`, its first run to come numbered 1.
    pub fn of(compiled: CompiledPipeline, feeder: Feeder) -> Fed {
        Fed { compiled, feeder, runs: 0 }
    }

    /// [`CompiledPipeline::next_values`], the worlds and the view's number fed first; a value an
    /// input refuses fails the run.
    pub fn run_once(&mut self) -> Result<Vec<Output>, Failure> {
        self.fed()?;
        self.compiled.next_values()
    }

    /// [`Fed::run`], made of everything fed so far ([`CompiledPipeline::settled_values`]).
    pub fn run_settled(&mut self) -> Result<Vec<Output>, Failure> {
        self.fed()?;
        self.compiled.settled_values()
    }

    /// [`CompiledPipeline::next_stored`], the worlds and the view's number fed first.
    pub fn run_stored(&mut self) -> Result<Vec<StoredOutput>, Failure> {
        self.fed()?;
        self.compiled.next_stored()
    }

    /// The next run as a shot of a renderer takes it, its cost with it
    /// ([`mr_core::renderer::shoot`]): of `driven` (the view's number among it, where an input
    /// holds it) and the worlds.
    pub fn shot(&mut self, driven: Vec<InputValue>) -> Shot {
        let fed = self.feeder.feed(&mut self.compiled);
        let mut shot = shoot(&mut self.compiled, vec![], driven, true);
        if let Err(reason) = taken(fed, &self.compiled) {
            shot.outputs = Err(reason);
        }
        shot
    }

    /// The next run's inputs fed: the worlds, then its number.
    fn fed(&mut self) -> Result<(), Failure> {
        let fed = self.feeder.feed(&mut self.compiled);
        taken(fed, &self.compiled)?;
        self.runs = self.runs.wrapping_add(1);
        taken(crate::view_number::number(&mut self.compiled, self.runs), &self.compiled)
    }
}

impl Deref for Fed {
    type Target = CompiledPipeline;
    fn deref(&self) -> &CompiledPipeline {
        &self.compiled
    }
}

impl DerefMut for Fed {
    fn deref_mut(&mut self) -> &mut CompiledPipeline {
        &mut self.compiled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const SIDE: i32 = 8;

    /// A box of cells moving one cell along x a value: the box first, then the cells it enters
    /// and those it leaves; `values[0]` is where it starts.
    fn moving(values: &[f64]) -> crate::Feed {
        let (start, mut at) = (values[0] as i32, None::<i32>);
        Box::new(move || {
            let slab = |x: i32, material: u32| {
                (0..SIDE * SIDE).flat_map(move |i| [x as u32, (i % SIDE) as u32, (i / SIDE) as u32, material])
            };
            let from = at.map_or(start, |x| x + 1);
            match at.replace(from) {
                None => (0..SIDE).flat_map(|x| slab(from + x, 1)).collect(),
                Some(old) => slab(old, 0).chain(slab(old + SIDE, 1)).collect(),
            }
        })
    }

    /// The cells the box fills after `steps` moves from `start`.
    fn filled(start: i32, steps: i32) -> BTreeMap<[u32; 3], u32> {
        let at = move |x: i32| (0..SIDE * SIDE).map(move |i| ([x as u32, (i % SIDE) as u32, (i / SIDE) as u32], 1));
        (0..SIDE).flat_map(|x| at(start + steps + x)).collect()
    }

    /// The member of the library's worlds whose values are changes: its path, its port.
    fn changing() -> (String, mr_core::Port) {
        let members = crate::worlds()[0].1.members();
        members.into_iter().find(|m| m.1.changes.is_some()).map(|m| (m.0, m.1)).expect("a world that changes")
    }

    /// The settings of [`moving`].
    const START: &[mr_core::KnobDecl] = &[crate::setting::count("start", 0.0, (0.0, 100.0), "where")];

    /// The number of each value, from where it starts: a value that is no change.
    fn counting(values: &[f64]) -> crate::Feed {
        let mut at = values[0] as u32;
        Box::new(move || {
            at += 1;
            vec![at]
        })
    }

    /// The first member of the library's worlds whose values are no changes.
    fn whole() -> (String, mr_core::Port) {
        let members = crate::worlds()[0].1.members();
        members.into_iter().find(|m| m.1.changes.is_none()).map(|m| (m.0, m.1)).expect("a world with a value given whole")
    }

    /// The feeder of the members `held` of input `world`: [`moving`] and [`counting`].
    fn feeding(held: &[(String, String)]) -> Feeder {
        let feed: Member = |path| match path {
            _ if path == changing().0 => Some(moving as crate::NewFeed),
            _ if path == whole().0 => Some(counting as crate::NewFeed),
            _ => None,
        };
        let (_, one) = crate::worlds().swap_remove(0);
        let world = World { settings: START, feed, small: &[], ..one };
        Feeder::among(&[("moving", world)], held, &[]).unwrap()
    }

    /// The feeder of [`moving`] alone, as that member of input `world`.
    fn feeder() -> Feeder {
        feeding(&[(all().remove(0), changing().1.category_name())])
    }

    /// A reader of changes: the cells it holds, `values` heard.
    #[derive(Default)]
    struct Reader(BTreeMap<[u32; 3], u32>);
    impl Reader {
        fn hear(&mut self, values: &[InputValue]) {
            for c in values.iter().flat_map(|v| v.2.as_chunks::<4>().0) {
                match c[3] {
                    0 => self.0.remove(&[c[0], c[1], c[2]]),
                    m => self.0.insert([c[0], c[1], c[2]], m),
                };
            }
        }
    }

    fn all() -> Vec<String> {
        vec![format!("world.{}", changing().0)]
    }

    #[test]
    fn a_reader_made_anew_ends_as_one_that_was_not_however_long_the_feed() {
        let (mut feeder, mut kept) = (feeder(), Reader::default());
        // The feeder's source of it, seen from inside.
        let (port, held) = (changing().1, Held::of(&changing().1, vec![]));
        let clock = Clock { world: Some(0), ..Clock::default() };
        clock.time().worlds.push(Set { values: vec![0.0], ..Set::default() });
        let settings = clock.settings();
        let mut beside = Whole { new: moving, clock, port, settings, feed: None, held, unheard: Unheard::default(), at: 0, count: 0, made: 0, answered: false, whole: None };
        let (first, moved) = ((SIDE * SIDE * SIDE * 4) as usize, (2 * SIDE * SIDE * 4) as usize);
        for step in 0..3000 {
            if step % 7 == 3 {
                let (now, mut anew) = (feeder.values(&all()), Reader::default());
                kept.hear(&now);
                anew.hear(&now);
                assert_eq!(anew.0, filled(0, step), "made anew at step {step}");
            } else {
                kept.hear(&feeder.values(&[]));
            }
            assert_eq!(kept.0, filled(0, step), "kept, step {step}");
            // What differs from the first value: the first box gone and the box now.
            beside.next();
            let held: usize = beside.held.as_ref().unwrap().later.iter().map(Vec::len).sum();
            assert!(held <= first + 2 * (2 * first) + 2 * moved, "{held} words held at step {step}");
        }
    }

    /// A member whose source nobody asked for some ticks (the pipeline held it no more: an edge
    /// observed no longer, then again), its readers holding nothing then: it is given what is held
    /// now, a reader made with it ending as one that heard every value, and its feed goes on from
    /// there.
    #[test]
    fn a_member_gone_and_back_is_given_what_is_held_now() {
        let (mut feeder, mut kept) = (feeder(), Reader::default());
        let held = [(all().remove(0), changing().1.category_name())];
        (0..3).for_each(|_| kept.hear(&feeder.values(&[])));
        feeder.follow(&[]);
        assert!(!feeder.feeds("world"));
        (0..4).for_each(|_| feeder.clock.time().ticks += 1);
        feeder.follow(&held);
        let (now, mut anew) = (feeder.values(&all()), Reader::default());
        anew.hear(&now);
        kept.hear(&now);
        assert_eq!((&anew.0, &kept.0), (&filled(0, 7), &filled(0, 7)));
        kept.hear(&feeder.values(&[]));
        assert_eq!(kept.0, filled(0, 8));
    }

    /// A member held for the first time while the feeds go on (an edge begins to be observed) is
    /// given what one held from the start holds, whether its values are changes or whole, also of
    /// a world set anew since; and its feed goes on from there, value for value.
    #[test]
    fn a_member_first_held_while_running_is_given_what_is_held_now() {
        let of = |m: (String, mr_core::Port)| (format!("world.{}", m.0), m.1.category_name());
        let (moved, counted) = (of(changing()), of(whole()));
        let both = [moved.clone(), counted.clone()];
        for (first, start, steps) in [(&counted, 0, 5), (&moved, 0, 5), (&counted, 50, 2), (&moved, 50, 2), (&counted, 50, 0)] {
            let (mut always, mut late) = (feeding(&both), feeding(std::slice::from_ref(first)));
            let mut kept = Reader::default();
            // The cells of the changes among `values`, and the others.
            let split = |values: Vec<InputValue>| values.into_iter().partition::<Vec<_>, _>(|v| v.0 == moved.0);
            let run = |always: &mut Feeder, late: &mut Feeder, kept: &mut Reader, n: usize| {
                (0..n).for_each(|_| {
                    kept.hear(&split(always.values(&[])).0);
                    assert_eq!(late.values(&[]).len(), 1);
                });
            };
            if start > 0 {
                run(&mut always, &mut late, &mut kept, 3);
                [&mut always, &mut late].into_iter().for_each(|f| f.set("world", "start", f64::from(start)).unwrap());
            }
            run(&mut always, &mut late, &mut kept, steps);
            late.follow(&both);
            let ((changes, held), (now, given)) = (split(always.values(&[])), split(late.values(&[])));
            kept.hear(&changes);
            assert_eq!(kept.0, filled(start, steps as i32));
            assert!(given == held, "the count, {} held first, {steps} steps from {start}", first.0);
            if *first == counted {
                let mut anew = Reader::default();
                anew.hear(&now);
                assert!(anew.0 == kept.0, "the cells, {steps} steps from {start}");
            }
            let sorted = |f: &mut Feeder| f.values(&[]).into_iter().map(|v| (v.0, v.2)).collect::<BTreeMap<_, _>>();
            assert_eq!(sorted(&mut late), sorted(&mut always), "the feeds go on");
        }
    }

    #[test]
    fn what_is_held_now_stands_for_a_value_never_heard() {
        // Where the newest value comes as the changes before it are settled, too.
        for steps in 1..40 {
            let (mut feeder, mut kept) = (feeder(), Reader::default());
            (0..steps).for_each(|_| kept.hear(&feeder.values(&[])));
            feeder.values(&[]);
            let held = |feeder: &mut Feeder| {
                feeder.anew(&all());
                feeder.given(false, vec![])
            };
            let now = held(&mut feeder);
            assert!(held(&mut feeder) == now, "asked again, no feed goes on");
            let mut anew = Reader::default();
            anew.hear(&now);
            kept.hear(&now);
            assert_eq!((&anew.0, &kept.0), (&filled(0, steps), &filled(0, steps)), "{steps} steps");
            kept.hear(&feeder.values(&[]));
            assert_eq!(kept.0, filled(0, steps + 1), "the feed goes on after {steps} steps");
        }
    }

    /// Sixteen cells at the start, more with each value, and from the third on each takes one of the
    /// second's away, which the first never held.
    fn thinning(_: &[f64]) -> crate::Feed {
        let mut k = 0;
        Box::new(move || {
            k += 1;
            let row = |n: u32| (0..n).flat_map(move |x| [x, k, 0, 1]);
            row(16).chain((3..19).contains(&k).then(|| [k - 3, 2, 0, 0]).into_iter().flatten()).collect()
        })
    }

    /// Of a world whose clock went on some ticks nobody asked at, each taking something away, all that
    /// went stands in the whole given then as taken away: a reader that heard the values before
    /// ends as one made anew, the changes settled meanwhile or not, the world set anew among the
    /// ticks or not, given all of it or in parts.
    #[test]
    fn what_went_in_ticks_nobody_asked_at_stands_in_the_whole_as_taken_away() {
        let feed: Member = |path| (path == changing().0).then_some(thinning as crate::NewFeed);
        let told = |said: bool| said.then(|| (mr_core::asking::told(&all()[0]), changing().1.back.port().unwrap()(mr_core::PortRole::UNNAMED).category_name()));
        let mut wrong = vec![];
        for (parts, heard, unasked, set) in [false, true].into_iter().flat_map(|p| (2..6).flat_map(move |h| (1..12).flat_map(move |u| [false, true].map(|s| (p, h, u, s))))) {
            let (_, one) = crate::worlds().swap_remove(0);
            let world = World { settings: START, feed, small: &[], ..one };
            let inputs: Vec<_> = [(all().remove(0), changing().1.category_name())].into_iter().chain(told(parts)).collect();
            let (mut feeder, mut kept) = (Feeder::among(&[("thinning", world)], &inputs, &[]).unwrap(), Reader::default());
            let cells = |v: Vec<InputValue>| v.into_iter().filter(|v| v.0 == all()[0]).collect::<Vec<_>>();
            // In parts it is made beside: until it is there, nobody holds anything.
            let mut ticks = 0;
            while ticks < heard || kept.0.is_empty() {
                kept.hear(&cells(feeder.values(&[])));
                ticks += 1;
                std::thread::yield_now();
            }
            for tick in 0..unasked {
                feeder.tick();
                if set && tick == unasked / 2 {
                    feeder.set("world", "start", 1.0).unwrap();
                }
            }
            let (now, mut anew) = (cells(feeder.values(&all())), Reader::default());
            anew.hear(&now);
            kept.hear(&now);
            if kept.0 != anew.0 {
                wrong.push(format!("in parts {parts}, {heard} heard, {unasked} not asked at, set anew {set}"));
            }
        }
        assert!(wrong.is_empty(), "{} cases: {wrong:#?}", wrong.len());
    }

    /// A setting between its steps is read at the nearest, set before the first value or while
    /// the values go on; one past its range is taken as it is.
    #[test]
    fn a_setting_between_steps_is_read_at_the_nearest() {
        for (said, read) in [(49.6, 50), (50.4, 50), (1000.0, 1000)] {
            let (mut feeder, mut kept) = (feeder(), Reader::default());
            feeder.set("world", "start", said).unwrap();
            kept.hear(&feeder.values(&[]));
            assert_eq!(kept.0, filled(read, 0), "{said}");
            feeder.set("world", "start", 7.0).unwrap();
            kept.hear(&feeder.values(&[]));
            feeder.set("world", "start", said).unwrap();
            kept.hear(&feeder.values(&[]));
            assert_eq!(kept.0, filled(read, 0), "{said}, live");
        }
    }

    #[test]
    fn a_world_set_anew_takes_away_the_one_before() {
        let (mut feeder, mut kept) = (feeder(), Reader::default());
        (0..5).for_each(|_| kept.hear(&feeder.values(&[])));
        // Set twice before a value is given, that value replaced as it is given.
        feeder.set("world", "start", 50.0).unwrap();
        feeder.set("world", "start", 100.0).unwrap();
        feeder.values(&[]);
        feeder.anew(&all());
        kept.hear(&feeder.given(false, vec![]));
        assert_eq!(kept.0, filled(100, 0));
        kept.hear(&feeder.values(&[]));
        assert_eq!(kept.0, filled(100, 1));
    }

    #[test]
    fn a_value_that_is_no_change_is_not_given_again() {
        let world = crate::worlds()[0].0;
        let lib = crate::library();
        // A shipped pipeline reading a world's cells, which are changes, and more of it, the world it
        // holds an input node of the same name.
        let mut g = crate::pipelines()[0].built().unwrap();
        let made: Vec<String> = g.instances.iter().filter(|n| crate::worlds().iter().any(|w| w.0 == n.node)).map(|n| n.id.clone()).collect();
        g.instances.retain(|n| !made.contains(&n.id));
        for from in g.edges.iter_mut().map(|e| &mut e.from).filter(|from| made.contains(&from.instance)) {
            from.port = mr_core::pipeline::INPUT_PORT.into();
        }
        let handed = |name| mr_core::pipeline::InputSpec { name, ty: "world".into(), fields: vec![], knobs: vec![], places: Default::default() };
        g.inputs.extend(made.into_iter().map(handed));
        let inputs = crate::inputs_of(&g);
        let mut feeder = Feeder::of_world(&inputs, world).unwrap();
        let changes = |f: &Feeder, inputs: &[(String, String)]| -> Vec<String> {
            let of = |g: &Given| inputs.iter().find(|i| i.0 == g.input).and_then(|i| mr_core::input::stored_type(&lib, &i.1).ok());
            f.fed.iter().filter(|g| of(g).is_some_and(|p| p.changes.is_some())).map(|g| g.input.clone()).collect()
        };
        assert!((1..feeder.fed.len()).contains(&changes(&feeder, &inputs).len()), "changes and more: {inputs:?}");
        let fed: Vec<String> = feeder.fed.iter().map(|f| f.input.clone()).collect();
        feeder.anew(&fed);
        assert!(feeder.given(false, vec![]).is_empty(), "before the first tick there is no world");
        assert_eq!(feeder.values(&fed).len(), fed.len(), "each its first value");
        feeder.anew(&fed);
        let again: Vec<String> = feeder.given(false, vec![]).into_iter().map(|v| v.0).collect();
        assert!(again == changes(&feeder, &inputs), "{again:?} of {fed:?}");
    }
}
