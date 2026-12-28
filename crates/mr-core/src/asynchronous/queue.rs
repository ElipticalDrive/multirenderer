//! What waits on an asynchronous edge: a producer's line and its queues, one per source node
//! instance and section reading it, and how values join and are taken.
use std::{
    any::TypeId,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    sync::{Arc, Weak},
};

use crate::{Backend, Buf, Port, compile::{Failure, OutputLabel, Since}, far::Lost, label::Labelled, pipeline::EdgeSpec, input::{GivenWhole, InputSet}, pipeline::closure::HandedClosure};

/// How many finished values may wait on asynchronous edge `e` (`None`: any number), or why
/// what it says is no such number.
pub(crate) fn waiting(e: &EdgeSpec) -> Result<Option<u64>, String> {
    let v = e.timing.knob("waiting").ok_or("not an asynchronous edge")?;
    if v == f64::INFINITY {
        Ok(None)
    } else if v >= 1.0 {
        Ok(Some(v as u64))
    } else {
        Err(format!(
            "knob `waiting` is how many finished values may wait: a whole number from 1, or inf, not {v}"
        ))
    }
}

/// A section of a split pipeline: the caller's, or the producer of that index.
pub(crate) type SectionId = Option<usize>;

/// A section reading a source, as its queue is kept under: the caller's, or the producer of these
/// node instances, the same in every pipeline compiled anew that has a producer of just them (its
/// index there may be another). One of other node instances is another reader, whose queue what
/// waited goes to ([`super::sections`]).
pub(super) type Reader = Option<Arc<BTreeSet<String>>>;

/// What a producer and the sections reading it share.
#[derive(Default)]
pub(super) struct Line {
    /// Whether a section reading it ran; the producer runs only from then.
    pub(super) started: bool,
    /// Per source node instance and section reading it, what waits for that section.
    pub(super) queues: HashMap<(String, Reader), Queue>,
    pub(super) failed: Option<Failure>,
    /// It has a pipeline to run ([`Shared::compiled`]): rousing it means something.
    pub(super) has_pipeline: bool,
    /// How many changes wait for its pipeline or are being made to it ([`Shared::change`]): it
    /// starts no run meanwhile.
    pub(super) asked: usize,
    /// Pipelines are being compiled anew: the producer runs nothing and gives nothing.
    pub(super) paused: bool,
    /// Its first run waits for what it reads to be given a first time ([`super::producer::hold_first`]).
    pub(super) waits_first: bool,
    /// A run of the producer is under way.
    pub(super) in_run: bool,
    /// How many runs of the producer began.
    pub(super) begun: u64,
    /// Changes asked of the producer while a run of its was under way.
    pub(super) asked_in_runs: u64,
    /// What the caller set at its input nodes since its last run began: taken as the next
    /// begins, so a caller setting one never waits for a run under way.
    pub(super) set: Vec<InputSet>,
    /// The labels of what `set` holds, by input node.
    pub(super) entered: HashMap<String, Labelled>,
    /// Those of its outputs stating they are labelled, as of its last run.
    pub(super) labels: Vec<OutputLabel>,
    /// The input nodes filling state its runs started over as a value arrived, not yet asked.
    pub(super) restarted: Vec<String>,
    /// The state made of what it gives that began again since its last run began.
    pub(super) begun_again: Vec<Begun>,
    /// The run of the producer that began last was made for the sections it owed a value
    /// ([`Line::owes`]) alone: what it finishes is what was given before, given them again.
    pub(super) again: bool,
    /// Its input nodes among `set` given whole, and what that is to what its pipeline
    /// still holds of them.
    whole: BTreeMap<String, GivenWhole>,
    /// Per source node instance, how many values of it were given: the number of the last
    /// ([`Mark::number`]).
    given: HashMap<String, u64>,
    /// Per source node instance, the number of the first value of it made since what the section
    /// takes, or was given, last became another ([`News`]): those from it on are made of all of
    /// that, those before it are not. Beside it how many sections more the news goes on through
    /// that its values come back to; what goes on through more stands before.
    pub(super) first: HashMap<String, Vec<(u64, u32)>>,
    /// It gives nothing and only says what a node instance of a section that is read wants
    /// ([`super::producer::mark_read`]): it runs for whatever it reads.
    pub(super) says: bool,
}

/// What is new in a run of a section: what its values are made of is another than in the run
/// before. A value made again of the same is none, so a section always making a next one says
/// nothing new.
#[derive(Default)]
pub(crate) struct News {
    /// Something was given the section itself: a value set, a knob, a pipeline, a wish it heard.
    pub(crate) given: bool,
    /// The arriving node instances that took the first value made of news, each with how many
    /// sections more that goes on through ([`Line::first`]).
    pub(crate) arrived: Vec<(String, u32)>,
}

/// The most sections more, of those `first` says, news goes on through that value `now` brings to
/// who took value `was` before; none where it brings none.
pub(super) fn brings(first: Option<&Vec<(u64, u32)>>, was: u64, now: u64) -> Option<u32> {
    first?.iter().filter(|f| was < f.0 && f.0 <= now).map(|f| f.1).max()
}

/// State made of what a node instance of a section gives, begun again in another section since that
/// one's last run began: what the section's late edges and input nodes hold for it is none for it
/// (`CompiledPipeline::leave_out_before`).
#[derive(Clone, PartialEq)]
pub(crate) struct Begun {
    /// The node instance giving it, or the source node instance standing for it.
    pub(crate) instance: String,
    /// The node instances whose state it is.
    pub(crate) instances: NodeInstances,
    /// The section's input nodes given whole since: what they hold is for it.
    pub(crate) given: BTreeSet<String>,
}

/// What the caller set at a section's input nodes since its last run began: the values, their
/// labels and which were given whole.
pub(super) type Set = (Vec<InputSet>, HashMap<String, Labelled>, BTreeMap<String, GivenWhole>);

impl Line {
    /// Its producer has run nothing and was given nothing; who reads it and what is under way with
    /// its pipeline stay.
    pub(super) fn begin_anew(&mut self) {
        let Line { queues, has_pipeline, asked, paused, asked_in_runs, says, .. } = std::mem::take(self);
        let queues = queues.into_iter().map(|(of, q)| (of, q.begun_anew())).collect();
        *self = Line { queues, has_pipeline, asked, paused, asked_in_runs, says, ..Line::default() };
    }

    /// Its input node `input` is given whole.
    pub(super) fn given_whole(&mut self, input: &str) {
        self.begun_again.iter_mut().for_each(|b| _ = b.given.insert(input.into()));
    }

    /// Its input node `input`, of those a run of its takes ([`Line::set`]), is, `whole` saying how:
    /// given whole twice before a run, it replaces what the pipeline holds if either does.
    pub(super) fn set_whole(&mut self, input: &str, whole: GivenWhole) {
        let is = self.whole.entry(input.into()).or_insert(whole);
        if whole == GivenWhole::Replaces {
            *is = whole;
        }
        self.given_whole(input);
    }

    /// State of `instances`, made of what its source node instance `instance` gives, began again.
    pub(super) fn begins_again(&mut self, instance: &str, instances: &NodeInstances) {
        // Begun twice, it is given whole once more: what was given between is none for it either.
        self.begun_again.retain(|b| b.instance != instance || b.instances != *instances);
        self.begun_again.push(Begun { instance: instance.into(), instances: instances.clone(), given: BTreeSet::new() });
    }

    /// The far machine lost that it failed by, where that names a fallback: the pipeline holding
    /// the run sees to it ([`crate::compile`]).
    pub(super) fn lost(&self) -> Option<&Lost> {
        self.failed.as_ref()?.lost.as_deref().filter(|l| l.fallback.is_some())
    }

    /// The failure the sections reading it take: none of a machine lost that is seen to
    /// ([`Line::lost`]), of which they see no more than that nothing arrives.
    pub(super) fn fails(&self) -> Option<&Failure> {
        self.failed.as_ref().filter(|_| self.lost().is_none())
    }

    /// The number of the next value of source node instance `instance`: one more than that of the
    /// one before, whoever reads it and whatever became of that; of one given `again` the one it
    /// had.
    pub(super) fn number(&mut self, instance: &str, again: bool) -> u64 {
        let given = self.given.entry(instance.into()).or_default();
        if !again || *given == 0 {
            *given += 1;
        }
        *given
    }

    /// Value `number` of source node instance `instance` is the first made of news, which goes on
    /// through `on` sections more of those its values come back to.
    pub(super) fn begins(&mut self, instance: &str, number: u64, on: u32) {
        let first = self.first.entry(instance.into()).or_default();
        first.retain(|f| f.1 > on);
        first.push((number, on));
    }

    /// The first value of source node instance `instance` made of all its section took and was
    /// given so far; none where it gave none.
    pub(super) fn newest(&self, instance: &str) -> Option<u64> {
        self.first.get(instance)?.last().map(|f| f.0)
    }

    /// Whether source node instance `instance` gave a value yet.
    pub(super) fn gave(&self, instance: &str) -> bool {
        self.given.contains_key(instance)
    }

    /// Whether a section reading it is owed what was given ([`Queue::owe`]).
    pub(super) fn owes(&self) -> bool {
        self.started && self.queues.values().any(|q| !q.unread && q.is_owed())
    }

    /// What the sections reading it are owed, as one: the node instances that took it, whichever
    /// section they are in, and those lacking it.
    pub(super) fn owed(&self) -> Owed {
        let owed: Vec<&Owed> = self.queues.values().filter(|q| !q.unread && q.is_owed()).filter_map(|q| q.owed.as_ref()).collect();
        let all = |of: fn(&Owed) -> &NodeInstances| owed.iter().flat_map(|o| of(o).iter().cloned()).collect::<BTreeSet<_>>().into();
        let whole = owed.iter().any(|o| o.lacking.is_empty());
        Owed { but: all(|o| &o.but), lacking: if whole { NodeInstances::default() } else { all(|o| &o.lacking) }, since: None }
    }

    /// What the caller set since the last run began, taken.
    pub(super) fn taken(&mut self) -> Set {
        (std::mem::take(&mut self.set), std::mem::take(&mut self.entered), std::mem::take(&mut self.whole))
    }

    /// Whether a section reading it wants its next value: one has room for it, whatever waits for
    /// the others. A section has room while every edge and output it reads here has
    /// ([`Queue::has_room`]). An observation shows what is made for others: it wants a value
    /// only where nothing else reads any. A section taking only what its own node instance made,
    /// took or is told wants none ([`Queue::runs_nobody`]).
    pub(super) fn is_wanted(&self) -> bool {
        let read = || self.queues.iter().filter(|(_, q)| !q.unread && !q.runs_nobody());
        let observed = |q: &Queue| matches!(q.by, ReadBy::Observation);
        let alone = read().all(|(_, q)| observed(q));
        let mut has_room: HashMap<&Reader, bool> = HashMap::new();
        for ((_, reader), queue) in read().filter(|(_, q)| alone || !observed(q)) {
            *has_room.entry(reader).or_insert(true) &= queue.has_room();
        }
        self.started && has_room.values().any(|&has| has)
    }

    /// How many sections may each have it run, observing it aside: with two, or where the caller
    /// asks for its values, one may miss some.
    pub(super) fn readers(&self) -> usize {
        let of = self.queues.iter().filter(|(_, q)| !matches!(q.by, ReadBy::Observation) && !q.runs_nobody());
        of.map(|((_, reader), _)| reader).collect::<HashSet<_>>().len()
    }

    /// Whether the producer is to start nothing now: it stops with its pipeline, a change waits
    /// for it, pipelines are being compiled anew, or its first run waits.
    pub(super) fn held(&self) -> bool {
        !self.has_pipeline || self.asked > 0 || self.paused || self.waits_first
    }
}

/// What a source's values are made of, per output read asynchronously: its type and, for open
/// functions, what the ports of the node instances they are made over hold ([`crate::parts`]).
type Carries = Vec<(TypeId, Vec<crate::parts::Held>)>;

/// Per output read asynchronously, where its type's values are changes ([`Port::changes`]), how
/// they join.
pub(super) fn changes(ports: &[Port], closures: &[Option<HandedClosure>]) -> Vec<Option<crate::ChangesJoin>> {
    ports.iter().zip(closures).map(|(p, c)| p.changes.filter(|_| c.is_none())).collect()
}

fn carries(ports: &[Port], closures: &[Option<HandedClosure>]) -> Carries {
    let over = |c: &Option<HandedClosure>| c.iter().flat_map(|c| &c.instances).map(|n| n.held.clone()).collect();
    ports.iter().zip(closures).map(|(p, c)| (p.ty, over(c))).collect()
}

/// One output of a source handed on: its stored form and, when its writer wrote it over a
/// grid, that grid's width and height.
pub(crate) type Words = (Crossing, Option<[u32; 2]>);

/// A value handed on, in its stored form.
#[derive(Clone)]
pub(crate) enum Crossing {
    /// Its words, on the host.
    Words(Arc<[u32]>),
    /// The buffer of a device holding it, for readers sharing that device.
    There(There),
}

/// A value where it lives: whoever holds the buffer may read it, and its maker writes it again only
/// once nobody does ([`crate::CompiledPipeline`]'s spare buffers).
#[derive(Clone)]
pub(crate) struct There {
    pub(crate) backend: Arc<dyn Backend>,
    pub(crate) buffer: Buf,
    /// How many elements it holds.
    pub(crate) count: usize,
}

impl Crossing {
    /// Its words: of changes and of open functions, which are handed on so alone.
    pub(crate) fn words(&self) -> &Arc<[u32]> {
        match self {
            Crossing::Words(words) => words,
            Crossing::There(_) => unreachable!("only a whole state is handed on where it lives"),
        }
    }

    /// About how much it is.
    fn len(&self) -> usize {
        match self {
            Crossing::Words(words) => words.len(),
            Crossing::There(there) => there.count,
        }
    }
}

impl Default for Crossing {
    fn default() -> Crossing {
        Crossing::Words(Arc::from([]))
    }
}

/// What goes beside a value given another section.
#[derive(Clone, Debug, Default)]
pub(crate) struct Mark {
    /// The switches it was made since.
    pub(crate) since: Since,
    /// Its labels.
    pub(crate) labels: OfPorts,
    /// The node instances whose state began again since it was made: its changes are given them
    /// again whole, so they take none of them from it ([`Queue::begin_again`]).
    pub(crate) but: NodeInstances,
    /// Which of its source's values it is, counted by the line from one, never by a clock: the
    /// first and the last of them where several values of changes are one, else twice the same.
    /// 0: none given yet.
    pub(crate) number: (u64, u64),
    /// It is the value given before it, kept, its number that one's: it waits and is taken as any,
    /// so its reader's pace is its maker's as ever, and is nothing new to who holds that one.
    pub(crate) kept: bool,
    /// It holds all that was given before it, of what can be told that readers begin over
    /// ([`crate::Anew`]): given first, or told; else it is none for who is owed that.
    pub(crate) whole: bool,
    /// Told, it is nothing new but to who is owed it.
    pub(crate) told: bool,
}

/// Node instances of a pipeline, by id, in whatever section.
pub(crate) type NodeInstances = Arc<BTreeSet<String>>;

impl Mark {
    /// Whether changes beside it and `other` may be joined: made since the same switches, and for
    /// the same node instances.
    fn alike(&self, other: &Mark) -> bool {
        self.since == other.since && self.but == other.but
    }

    /// Its changes are none for `instances` either.
    fn leaves_out(&mut self, instances: &NodeInstances) {
        if !instances.is_subset(&self.but) {
            Arc::make_mut(&mut self.but).extend(instances.iter().cloned());
        }
    }
}

/// Per output of a value given another section, its label; none where they are not asked for
/// ([`crate::label`]).
pub(crate) type OfPorts = Option<Arc<[Labelled]>>;

/// What waits at one place of a queue: a value, or where values of changes joined a full queue
/// ([`Queue::put`]) several, oldest first, each its asynchronous outputs in their stored form.
#[derive(Clone)]
pub(super) struct Place {
    values: Vec<Vec<Words>>,
    /// The switches they were made since, one and all, and the labels of the newest: of changes,
    /// those of all before it too.
    mark: Mark,
    /// Where values pile here: the pile's words, and what they were after it was last joined (0:
    /// not yet).
    pile: Option<(usize, usize)>,
    /// How many values joined into one in the pile, besides that one.
    piled: u64,
}

impl Place {
    /// How many values the producer finished are in it.
    fn count(&self) -> u64 {
        self.values.len() as u64 + self.piled
    }
}

/// The values of a source node instance waiting for one section reading it.
#[derive(Clone)]
pub(super) struct Queue {
    /// The places waiting, oldest first: what the producer finished and the section has not taken.
    pub(super) values: VecDeque<Place>,
    /// What they are made of.
    pub(super) carries: Carries,
    /// The names of its outputs.
    pub(super) ports: Vec<&'static str>,
    /// Per output, where its type's values are changes, how they join: where one is, a run of
    /// the reader takes every value waiting ([`Queue::take`]).
    changes: Vec<Option<crate::ChangesJoin>>,
    /// The section reading it wants another only while fewer values than this wait here.
    most: Option<u64>,
    /// How many the section took so far.
    pub(super) taken: u64,
    /// How many were never taken: replaced by a newer value, or made before what would read them
    /// started over ([`Queue::take`]).
    pub(super) replaced: u64,
    /// The value the section took when its run started, until its arriving node instance hands it
    /// on.
    pub(super) held: Option<Vec<Words>>,
    /// The number of the value the section took last ([`Mark::number`]): what it holds since.
    pub(super) number: (u64, u64),
    /// The switches that value was made since, while the section may hold it.
    pub(super) took: Option<Since>,
    /// What the section holds was made before what it now awaits: it holds it no more.
    pub(super) lost: bool,
    /// Where the reader's run may be left ([`super::Feed::next`]): what it took as its run started,
    /// taken again by the next one after a run left.
    pub(super) kept: Option<(Vec<Words>, Mark)>,
    pub(super) again: Option<(Vec<Words>, Mark)>,
    /// The next run of the reader goes on with one left: it takes `again` alone.
    pub(super) left: bool,
    /// The node instances whose state began again while a run of the producer may have been under
    /// way, with the number of the run last begun then: what that run and those before it finish
    /// later is none for them either ([`Queue::begin_again`]).
    begun_again: Vec<(u64, NodeInstances)>,
    /// Nothing that runs reads what waits here ([`super::producer::mark_read`]): no run of the
    /// section takes it, and none is wanted for it.
    pub(super) unread: bool,
    /// The section reading it, or state made of what it takes here, holds nothing of what was given
    /// here: it is new, or began anew. A producer with nothing new to make gives it once more what it
    /// gave.
    owed: Option<Owed>,
    /// What makes its values can be told that their reader begins over ([`crate::Anew`]): it is, as
    /// soon as something is owed, and a value alone that says it holds all serves that
    /// ([`Mark::whole`]).
    pub(super) told: bool,
    pub(super) by: ReadBy,
    /// Per output, how the section reads it.
    asks: Vec<Reads>,
    /// Per output, the back end that alone reads it in the section, as of the section's last run
    /// taking a value here; none where the host does too, or several do, or it is not known yet.
    /// Held by its reader's pipeline, not from here.
    pub(super) there: Vec<Option<Weak<dyn Backend>>>,
    /// The node instance its values are reported under: the source of the edge as drawn (a gate's
    /// values: its edge's source, [`BuiltPipeline::gated`]), or the node instance making the
    /// output.
    pub(super) shown: String,
    /// The node instance making them.
    pub(super) of: String,
}

/// What was given a section and is owed it again ([`Queue::owe`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Owed {
    /// Of changes, the node instances that took them, whom what is given again is none for.
    pub(super) but: NodeInstances,
    /// The node instances of whatever section whose state lacks them: a value that is none for
    /// these is not what is owed. None named: the section lacks all.
    pub(super) lacking: NodeInstances,
    /// Where the section lacks all, what state of its that began again meanwhile is owed: a value
    /// made before that, which serves the section, is none for it.
    pub(super) since: Option<Arc<Owed>>,
}

impl Owed {
    /// It, `more` owed too.
    fn with(&self, more: &Owed) -> Owed {
        let but = Arc::new(&*self.but & &*more.but);
        if !self.lacking.is_empty() && !more.lacking.is_empty() {
            return Owed { but, lacking: Arc::new(&*self.lacking | &*more.lacking), since: None };
        }
        let named = |o: &Owed| if o.lacking.is_empty() { o.since.as_deref().cloned() } else { Some(o.clone()) };
        let since = [self, more].into_iter().filter_map(named).reduce(|a, b| a.with(&b));
        Owed { but, lacking: NodeInstances::default(), since: since.map(Arc::new) }
    }

    /// What is owed yet, a value none for `but` given: what those of `but` that lack it are.
    fn served(self, but: &NodeInstances) -> Option<Owed> {
        let owed = if self.lacking.is_empty() { Arc::unwrap_or_clone(self.since?) } else { self };
        let lacking = &*owed.lacking & &**but;
        let but = Arc::new(&*owed.but | &(&*owed.lacking - &lacking));
        (!lacking.is_empty()).then(|| Owed { but, lacking: lacking.into(), since: None })
    }
}

/// How a section reads an output of a node instance of another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reads {
    /// Not at all: another section does, or nobody.
    Not,
    /// As a value: it wants the next one once it took the last.
    Values,
    /// As what a node instance made or its runs took ([`Port::reads_own`](fn@Port::reads_own)), or
    /// its source told it ([`Port::hears`](fn@Port::hears)), read by a function of that node
    /// instance running apart from its others that only says what the node instance wants: it wants
    /// none, and runs once for what waits, whether what it said last is heard or not, so what the
    /// node instance wants now takes the place of that.
    Own,
}

/// What reads the values of a queue.
#[derive(Clone, Copy)]
pub(super) enum ReadBy {
    /// The reader of an edge as drawn, whose values are reported per source node instance.
    Edge {
        /// A section made only of gates: what that section took has not yet arrived at the edge's
        /// reader, so is reported as no arrival.
        to_gates: bool,
    },
    /// The caller, observing an edge: no reader of it, so it neither has the producer run nor holds
    /// it back, where something else reads it; and none of its values joined: the last made.
    Observation,
    /// The caller, taking an output a producer makes.
    Output,
}

impl Queue {
    /// One nothing waits in yet, for the values of `ports` (`closures`: what those of open
    /// functions are made over).
    pub(super) fn new(ports: &[Port], closures: &[Option<HandedClosure>], most: Option<u64>, (shown, of): (String, String), (by, asks): (ReadBy, Vec<Reads>)) -> Queue {
        Queue {
            values: VecDeque::new(),
            carries: carries(ports, closures),
            ports: ports.iter().map(|p| p.name).collect(),
            changes: match by {
                ReadBy::Observation => vec![None; ports.len()],
                _ => changes(ports, closures),
            },
            most,
            taken: 0,
            replaced: 0,
            held: None,
            number: (0, 0),
            took: None,
            lost: false,
            kept: None,
            again: None,
            left: false,
            begun_again: vec![],
            unread: false,
            owed: Some(Owed::default()),
            told: false,
            by,
            asks,
            there: vec![None; ports.len()],
            shown,
            of,
        }
    }

    /// Whether one more value may wait: unread, the newest alone.
    fn has_room(&self) -> bool {
        match self.unread {
            true => self.values.is_empty(),
            false => self.most.is_none_or(|most| (self.values.len() as u64) < most),
        }
    }

    /// How the section reads what it takes here: as values, where it reads any so.
    pub(super) fn reads(&self) -> Reads {
        [Reads::Values, Reads::Own].into_iter().find(|how| self.asks.contains(how)).unwrap_or(Reads::Values)
    }

    /// Whether what the section takes here makes nobody run.
    pub(super) fn runs_nobody(&self) -> bool {
        self.reads() != Reads::Values
    }

    /// Whether what its own node instance made, took or is told waits here for the section, which
    /// is to run for it.
    pub(super) fn own_waits(&self) -> bool {
        self.reads() == Reads::Own && (self.again.is_some() || !self.values.is_empty())
    }

    /// Whether a value waits here, which is new to the section. What makes nobody run is so by a
    /// rule of its own ([`Queue::own_waits`]).
    pub(super) fn has_news(&self) -> bool {
        !self.runs_nobody() && (self.again.is_some() || !self.values.is_empty())
    }

    /// `more` is owed too, with what is already.
    pub(super) fn owe(&mut self, more: &Owed) {
        self.owed = Some(self.owed.as_ref().map_or_else(|| more.clone(), |was| was.with(more)));
    }

    /// A value none for the node instances `but` waits here, or is taken: what is owed of it is
    /// owed no more, but to those of `but` that lack it.
    fn serve(&mut self, Mark { but, whole, .. }: &Mark) {
        if self.told && !whole {
            return;
        }
        self.owed = self.owed.take().and_then(|o| o.served(but));
    }

    /// `mark`, of what the section is given again here, none for the node instances that took it.
    pub(super) fn owed(&self, mut mark: Mark) -> Mark {
        if let Some(owed) = self.owed.as_ref().filter(|_| self.of_changes()) {
            mark.leaves_out(&owed.but);
        }
        mark
    }

    /// `value`, `mark` beside it, just made by what can be told that its reader begins over, as it is
    /// to wait here: told, it is for who is owed it alone; else it is none for who is, being among
    /// what is told then.
    pub(super) fn as_owed(&self, value: &mut [Words], mut mark: Mark) -> Mark {
        let nothing = match &self.owed {
            _ if !self.told => false,
            None => mark.told,
            Some(_) if mark.told => {
                mark = self.owed(mark);
                false
            }
            Some(_) if mark.whole => false,
            Some(owed) => {
                mark.leaves_out(&owed.lacking);
                owed.lacking.is_empty()
            }
        };
        if nothing {
            no_change(&self.changes, value);
        }
        mark
    }

    /// Whether state made of the changes it takes here lacks some given here, under a number it may
    /// have taken already or made anew for it by who was told: what it is owed again, waiting or
    /// still to be made. A value kept is none.
    pub(super) fn lacks(&self) -> bool {
        let again = |p: &Place| !p.mark.kept && (p.mark.told || p.mark.number.1 <= self.number.1);
        self.of_changes() && (self.owed.is_some() || self.values.iter().any(again))
    }

    /// Whether the section is to be given again what was given here: once it took what waits, but of
    /// a maker told so, who goes on giving.
    pub(super) fn is_owed(&self) -> bool {
        self.owed.is_some() && (self.told || self.again.is_none() && self.values.is_empty())
    }

    /// It goes on as the queue `now` of a pipeline compiled anew: read as that says, of as many
    /// outputs, where each is read not known until its section took a value of them.
    pub(super) fn read_as(&mut self, now: &Queue) {
        self.told = now.told;
        if self.asks != now.asks {
            self.asks.clone_from(&now.asks);
            self.changes.clone_from(&now.changes);
            self.ports.clone_from(&now.ports);
            self.there.clone_from(&now.there);
        }
    }

    /// Whether an output's type states that its values are changes.
    fn of_changes(&self) -> bool {
        self.changes.iter().any(Option::is_some)
    }

    /// Whether nothing was put here yet, nor taken by what it goes on from.
    pub(super) fn is_new(&self) -> bool {
        self.values.is_empty() && self.again.is_none() && self.taken == 0 && self.number == (0, 0)
    }

    /// `value`, `mark` beside it, joins those waiting; whoever makes it never waits. Where as many
    /// wait as may: of changes it joins the newest waiting, taken with it, none lost; any other
    /// value replaces the oldest, counted where the queue is read. Changes made since a switch the
    /// newest was not never join it, nor those made since a state reading them began again: they
    /// wait at a place more, one a switch.
    ///
    /// The values piled on the newest are joined into one once their words reach twice what
    /// they were after the last such joining, and at least twice [`crate::PILE_FLOOR`]: what
    /// waits stays within twice the joined size (a join keeping each cell's last change: the
    /// cells changed), and joining costs a constant times the words that arrived.
    ///
    /// A value kept ([`Mark::kept`]) takes no other's place, and the next new one takes its.
    pub(super) fn put(&mut self, value: Vec<Words>, mut mark: Mark) {
        // Who is owed it holds it no more.
        mark.kept &= self.owed.is_none();
        self.serve(&mark);
        let alike = self.values.back().is_some_and(|p| p.mark.alike(&mark));
        if !self.has_room() && (alike || !self.of_changes()) {
            if self.of_changes()
                && let Some(Place { values: newest, mark: beside, pile, piled }) = self.values.back_mut()
            {
                let (words, joined) = pile.get_or_insert_with(|| (newest.iter().map(|v| words_of(v)).sum(), 0));
                *words += words_of(&value);
                newest.push(value);
                let first = beside.number.0;
                *beside = mark;
                beside.number.0 = first;
                if *words >= 2 * (*joined).max(crate::PILE_FLOOR) {
                    let all = std::mem::take(newest);
                    *piled += all.len() as u64 - 1;
                    let one = join_all(&self.changes, all).expect("values piled");
                    (*words, *joined) = (words_of(&one), words_of(&one));
                    newest.push(one);
                }
                return;
            }
            if mark.kept && self.values.back().is_some_and(|p| p.mark.number == mark.number) {
                return;
            }
            if self.values.pop_back_if(|p| p.mark.kept).is_none() {
                self.values.pop_front();
                self.replaced += u64::from(!self.unread);
            }
        }
        self.values.push_back(Place { values: vec![value], mark, pile: None, piled: 0 });
    }

    /// It, just made, going on with what waited `before` for the sections whose node instances the
    /// section reading it has now, each beside those of that section's node instances the values
    /// are none for. Of changes all are taken, one section's after the other's; of any other values
    /// one section's are the other's too, but for what it took already, and the most that waited
    /// are.
    pub(super) fn after(mut self, before: Vec<(Queue, NodeInstances)>) -> Queue {
        self.taken = before.iter().map(|(q, _)| q.taken).min().unwrap_or(0);
        self.number = before.iter().map(|(q, _)| q.number).max().unwrap_or((0, 0));
        self.replaced = before.iter().map(|(q, _)| q.replaced).max().unwrap_or(0);
        if self.of_changes() {
            // Held by the node instances that took them, what was given is owed the others alone.
            self.owed = None;
            for (q, none) in &before {
                q.owed.iter().for_each(|o| self.owe(&Owed { but: Arc::new(&*o.but | &**none), ..o.clone() }));
            }
        }
        let most = before.iter().map(|(q, _)| q.values.len() + usize::from(q.again.is_some())).max();
        for (q, none) in before {
            if self.of_changes() {
                self.begun_again.extend(q.begun_again);
            } else if !self.values.is_empty() || self.left || Some(q.values.len() + usize::from(q.again.is_some())) != most {
                continue;
            }
            let mut again = q.again;
            if q.left && !self.left {
                self.left = true;
                again.iter_mut().for_each(|a| a.1.leaves_out(&none));
                self.again = again.take();
            }
            let again = again.map(|(words, mark)| Place { values: vec![words], mark, pile: None, piled: 0 });
            for mut place in again.into_iter().chain(q.values) {
                place.mark.leaves_out(&none);
                self.values.push_back(place);
            }
        }
        self
    }

    /// It, just made, `value` waiting in it.
    pub(super) fn holding(mut self, (words, mark): (Vec<Words>, Mark)) -> Queue {
        self.values.push_back(Place { values: vec![words], mark, pile: None, piled: 0 });
        self
    }

    /// It, all given that the runs of its line begun so far finish, on another line from now on.
    pub(super) fn given(mut self) -> Queue {
        self.begun_again.clear();
        self
    }

    /// The values waiting, oldest first, each with what goes beside it.
    pub(super) fn waiting(&self) -> Vec<(Vec<Words>, Mark)> {
        let of = |p: &Place| Some((join_all(&self.changes, p.values.clone())?, p.mark.clone()));
        self.again.iter().cloned().chain(self.values.iter().filter_map(of)).collect()
    }

    /// What a run of the section reading it takes: the oldest value waiting; where an output's
    /// type states that its values are changes, every value waiting (but for those made since a
    /// switch the oldest was not, or since a state reading them began again, the next run's), an output of such a type
    /// holding theirs joined by the type's join in one call, oldest first (the cost of the sum
    /// of their sizes), and any other the newest's; with it, what goes beside the newest.
    /// Those before the first that `takes` takes by that are dropped, counted as replaced.
    pub(super) fn take(&mut self, takes: impl Fn(&Since) -> bool) -> Option<(Vec<Words>, Mark)> {
        while let Some(stale) = self.values.pop_front_if(|p| !takes(&p.mark.since)) {
            self.replaced += stale.count();
        }
        let first = self.values.pop_front()?;
        let holds = self.owed.is_none() && self.took.is_some() && self.number == first.mark.number;
        self.serve(&first.mark);
        self.taken += first.count();
        let mut mark = first.mark;
        mark.kept &= holds;
        let mut all = first.values;
        while self.of_changes()
            && let Some(next) = self.values.pop_front_if(|p| p.mark.alike(&mark))
        {
            self.taken += next.count();
            all.extend(next.values);
            let first = mark.number.0;
            mark = next.mark;
            mark.number.0 = first;
        }
        Some((join_all(&self.changes, all)?, mark))
    }

    /// The changes that wait, and those the producer's runs up to number `begun` finish later, are
    /// none for `instances`, whose state began again and is given them again whole; for whatever
    /// else reads them they are what they were.
    pub(super) fn begin_again(&mut self, instances: &NodeInstances, begun: u64) {
        if !self.of_changes() {
            return;
        }
        self.begun_again.push((begun, instances.clone()));
        let waiting = self.values.iter_mut().map(|p| &mut p.mark);
        waiting.chain(self.again.iter_mut().map(|a| &mut a.1)).for_each(|m| m.leaves_out(instances));
    }

    /// What goes beside a value the producer's run number `run` finished, `mark`, as it is to wait
    /// here ([`Queue::begin_again`]).
    pub(super) fn finished(&mut self, mut mark: Mark, run: u64) -> Mark {
        self.begun_again.retain(|(begun, _)| run <= *begun);
        self.begun_again.iter().for_each(|(_, instances)| mark.leaves_out(instances));
        mark
    }

    /// What the section took as its run started changes nothing.
    pub(super) fn takes_no_change(&mut self) {
        if let Some(held) = &mut self.held {
            no_change(&self.changes, held);
        }
    }

    /// Everything given that is here, taken out of it.
    pub(super) fn lets_go(&mut self) -> Vec<Vec<Words>> {
        let kept = [self.kept.take(), self.again.take()].into_iter().flatten().map(|k| k.0);
        let waiting = std::mem::take(&mut self.values).into_iter().flat_map(|p| p.values);
        self.held.take().into_iter().chain(kept).chain(waiting).collect()
    }

    /// It, nothing having waited in it yet.
    fn begun_anew(self) -> Queue {
        let Queue { carries, ports, changes, most, unread, told, by, asks, shown, of, .. } = self;
        let there = vec![None; ports.len()];
        Queue {
            carries, ports, changes, most, unread, told, by, asks, shown, of, there,
            values: VecDeque::new(),
            taken: 0,
            replaced: 0,
            held: None,
            number: (0, 0),
            took: None,
            lost: false,
            kept: None,
            again: None,
            left: false,
            begun_again: vec![],
            owed: Some(Owed::default()),
        }
    }

    /// No value waits, and none the section took is one any more.
    pub(super) fn clear(&mut self) {
        self.owe(&Owed::default());
        self.values.clear();
        (self.kept, self.again, self.left) = (None, None, false);
    }
}

/// Each output of `value` of a type of changes (`changes`) changes nothing.
fn no_change(changes: &[Option<crate::ChangesJoin>], value: &mut [Words]) {
    value.iter_mut().zip(changes).filter(|(_, c)| c.is_some()).for_each(|(w, _)| *w = Words::default());
}

/// The words of a value: its outputs' together.
fn words_of(value: &[Words]) -> usize {
    value.iter().map(|w| w.0.len()).sum()
}

/// `all`, values made one after another, as one: per output of a type of changes (`changes`),
/// theirs joined by its join in one call; any other output the newest's. None of none.
fn join_all(changes: &[Option<crate::ChangesJoin>], all: Vec<Vec<Words>>) -> Option<Vec<Words>> {
    let mut newest = all.last()?.clone();
    if all.len() > 1 {
        for (i, words) in newest.iter_mut().enumerate() {
            let Some(join) = changes[i] else { continue };
            let values: Vec<&[u32]> = all.iter().map(|v| &v[i].0.words()[..]).collect();
            *words = (Crossing::Words(crate::model::joined(join, &values)), None);
        }
    }
    Some(newest)
}

