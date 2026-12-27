//! What waits on an asynchronous edge: a producer's line and its queues, one per source node and
//! part reading it, and how values join and are taken.
use std::{
    any::TypeId,
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    sync::Arc,
};

use crate::{Port, compile::{Failure, OutputLabel, Since}, far::Lost, label::Labelled, structure::EdgeSpec, input::InputSet, model::{KnobDecl, Spacing}};
use super::open::HandedClosure;

/// The knobs an asynchronous edge has.
pub(crate) const KNOBS: &[KnobDecl] = &[KnobDecl {
    name: "waiting",
    default: Some(1.0),
    doc: "how many finished values may wait on the edge (a whole number from 1, or inf)",
    range: Some((1.0, 64.0)),
    step: 1.0,
    spacing: Spacing::Logarithmic,
    ..KnobDecl::NONE
}];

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

/// A part of a split structure: the caller's, or the producer of that index.
pub(crate) type PartId = Option<usize>;

/// A part reading a source, as its queue is kept under: the caller's, or the producer of these
/// nodes, the same in every program compiled anew that has a producer of just them (its index
/// there may be another). One of other nodes is another reader, whose queue what waited goes to
/// ([`super::sections`]).
pub(super) type Reader = Option<Arc<BTreeSet<String>>>;

/// What a producer and the parts reading it share.
#[derive(Default)]
pub(super) struct Line {
    /// Whether a part reading it ran; the producer runs only from then.
    pub(super) started: bool,
    /// Per source node and part reading it, what waits for that part.
    pub(super) queues: HashMap<(String, Reader), Queue>,
    pub(super) failed: Option<Failure>,
    /// It has a program to run ([`Shared::program`]): rousing it means something.
    pub(super) has_program: bool,
    /// How many changes wait for its program or are being made to it ([`Shared::change`]): it
    /// starts no run meanwhile.
    pub(super) asked: usize,
    /// Programs are being compiled anew: the producer runs nothing and gives nothing.
    pub(super) paused: bool,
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
    /// The run of the producer that began last was made for the parts it owed a value
    /// ([`Line::owes`]) alone: what it finishes is what was given before, given them again.
    pub(super) again: bool,
    /// Its input nodes among `set` given whole: that replaces what its program still holds of them.
    whole: BTreeSet<String>,
    /// Per source node, how many values of it were given: the number of the last ([`Mark::number`]).
    given: HashMap<String, u64>,
}

/// State made of what a node of a part gives, begun again in another part since that one's last run
/// began: what the part's late edges and input nodes hold for it is none for it
/// (`Program::leave_out_before`).
#[derive(Clone, PartialEq)]
pub(crate) struct Begun {
    /// The node giving it, or the source node standing for it.
    pub(crate) node: String,
    /// The nodes whose state it is.
    pub(crate) nodes: Nodes,
    /// The part's input nodes given whole since: what they hold is for it.
    pub(crate) given: BTreeSet<String>,
}

/// What the caller set at a part's input nodes since its last run began: the values, their labels
/// and which were given whole.
pub(super) type Set = (Vec<InputSet>, HashMap<String, Labelled>, BTreeSet<String>);

impl Line {
    /// Its input node `input` is given whole.
    pub(super) fn given_whole(&mut self, input: &str) {
        self.begun_again.iter_mut().for_each(|b| _ = b.given.insert(input.into()));
    }

    /// Its input node `input`, of those a run of its takes ([`Line::set`]), is.
    pub(super) fn set_whole(&mut self, input: &str) {
        self.whole.insert(input.into());
        self.given_whole(input);
    }

    /// State of `nodes`, made of what its source node `node` gives, began again.
    pub(super) fn begins_again(&mut self, node: &str, nodes: &Nodes) {
        // Begun twice, it is given whole once more: what was given between is none for it either.
        self.begun_again.retain(|b| b.node != node || b.nodes != *nodes);
        self.begun_again.push(Begun { node: node.into(), nodes: nodes.clone(), given: BTreeSet::new() });
    }

    /// The far machine lost that it failed by, where that names a fallback: the program holding
    /// the run sees to it ([`crate::compile`]).
    pub(super) fn lost(&self) -> Option<&Lost> {
        self.failed.as_ref()?.lost.as_deref().filter(|l| l.fallback.is_some())
    }

    /// The failure the parts reading it take: none of a machine lost that is seen to
    /// ([`Line::lost`]), of which they see no more than that nothing arrives.
    pub(super) fn fails(&self) -> Option<&Failure> {
        self.failed.as_ref().filter(|_| self.lost().is_none())
    }

    /// The number of the next value of source node `node`: one more than that of the one before,
    /// whoever reads it and whatever became of that; of one given again the one it had.
    pub(super) fn number(&mut self, node: &str) -> u64 {
        let given = self.given.entry(node.into()).or_default();
        if !self.again || *given == 0 {
            *given += 1;
        }
        *given
    }

    /// Whether a part reading it is owed what was given ([`Queue::owe`]).
    pub(super) fn owes(&self) -> bool {
        self.started && self.queues.values().any(|q| !q.unread && q.is_owed())
    }

    /// The nodes that took what the parts reading it are owed of changes, whichever part they are in.
    pub(super) fn owes_but(&self) -> Nodes {
        let owed = self.queues.values().filter(|q| !q.unread && q.is_owed()).filter_map(|q| q.owed.as_ref());
        owed.flat_map(|but| but.iter().cloned()).collect::<BTreeSet<_>>().into()
    }

    /// What the caller set since the last run began, taken.
    pub(super) fn taken(&mut self) -> Set {
        (std::mem::take(&mut self.set), std::mem::take(&mut self.entered), std::mem::take(&mut self.whole))
    }

    /// Whether a part reading it wants its next value: one has room for it, whatever waits for the
    /// others. A part has room while every edge and output it reads here has
    /// ([`Queue::has_room`]). An observation shows what is made for others: it wants a value
    /// only where nothing else reads any. A part only hearing what is asked of it, or what its own
    /// node took, wants none ([`Queue::runs_nobody`]).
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

    /// How many parts may each have it run, observing it aside: with two, or where the caller asks
    /// for its values, one may miss some.
    pub(super) fn readers(&self) -> usize {
        let of = self.queues.iter().filter(|(_, q)| !matches!(q.by, ReadBy::Observation) && !q.runs_nobody());
        of.map(|((_, reader), _)| reader).collect::<HashSet<_>>().len()
    }

    /// Whether the producer is to start nothing now: it stops with its program, a change waits
    /// for it, or programs are being compiled anew.
    pub(super) fn held(&self) -> bool {
        !self.has_program || self.asked > 0 || self.paused
    }
}

/// What a source's values are made of, per output read asynchronously: its type and, for open
/// functions, what the ports of the nodes they are made over hold ([`crate::parts`]).
type Carries = Vec<(TypeId, Vec<crate::parts::Held>)>;

/// Per output read asynchronously, where its type's values are changes ([`Port::changes`]), how
/// they join.
pub(super) fn changes(ports: &[Port], closures: &[Option<HandedClosure>]) -> Vec<Option<crate::ChangesJoin>> {
    ports.iter().zip(closures).map(|(p, c)| p.changes.filter(|_| c.is_none())).collect()
}

fn carries(ports: &[Port], closures: &[Option<HandedClosure>]) -> Carries {
    let over = |c: &Option<HandedClosure>| c.iter().flat_map(|c| &c.nodes).map(|n| n.held.clone()).collect();
    ports.iter().zip(closures).map(|(p, c)| (p.ty, over(c))).collect()
}

/// One output of a source handed on: its stored form and, when its writer wrote it over a
/// grid, that grid's width and height.
pub(crate) type Words = (Arc<[u32]>, Option<[u32; 2]>);

/// What goes beside a value given another part.
#[derive(Clone, Debug, Default)]
pub(crate) struct Mark {
    /// The switches it was made since.
    pub(crate) since: Since,
    /// Its labels.
    pub(crate) labels: OfPorts,
    /// The nodes whose state began again since it was made: its changes are given them again whole,
    /// so they take none of them from it ([`Queue::begin_again`]).
    pub(crate) but: Nodes,
    /// Which of its source's values it is, counted by the line from one, never by a clock: the
    /// first and the last of them where several values of changes are one, else twice the same.
    /// 0: none given yet.
    pub(crate) number: (u64, u64),
}

/// Nodes of a structure, by id, in whatever part.
pub(crate) type Nodes = Arc<BTreeSet<String>>;

impl Mark {
    /// Whether changes beside it and `other` may be joined: made since the same switches, and for
    /// the same nodes.
    fn alike(&self, other: &Mark) -> bool {
        self.since == other.since && self.but == other.but
    }

    /// Its changes are none for `nodes` either.
    fn leaves_out(&mut self, nodes: &Nodes) {
        if !nodes.is_subset(&self.but) {
            Arc::make_mut(&mut self.but).extend(nodes.iter().cloned());
        }
    }
}

/// Per output of a value given another part, its label; none where they are not asked for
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

/// The values of a source node waiting for one part reading it.
#[derive(Clone)]
pub(super) struct Queue {
    /// The places waiting, oldest first: what the producer finished and the part has not taken.
    pub(super) values: VecDeque<Place>,
    /// What they are made of.
    pub(super) carries: Carries,
    /// The names of its outputs.
    pub(super) ports: Vec<&'static str>,
    /// Per output, where its type's values are changes, how they join: where one is, a run of
    /// the reader takes every value waiting ([`Queue::take`]).
    changes: Vec<Option<crate::ChangesJoin>>,
    /// The part reading it wants another only while fewer values than this wait here.
    most: Option<u64>,
    /// How many the part took so far.
    pub(super) taken: u64,
    /// How many were never taken: replaced by a newer value, or made before what would read them
    /// started over ([`Queue::take`]).
    pub(super) replaced: u64,
    /// The value the part took when its run started, until its arriving node hands it on.
    pub(super) held: Option<Vec<Words>>,
    /// The number of the value the part took last ([`Mark::number`]): what it holds since.
    pub(super) number: (u64, u64),
    /// The switches that value was made since, while the part may hold it.
    pub(super) took: Option<Since>,
    /// What the part holds was made before what it now awaits: it holds it no more.
    pub(super) lost: bool,
    /// Where the reader's run may be left ([`super::Feed::next`]): what it took as its run started,
    /// taken again by the next one after a run left.
    pub(super) kept: Option<(Vec<Words>, Mark)>,
    pub(super) again: Option<(Vec<Words>, Mark)>,
    /// The nodes whose state began again while a run of the producer may have been under way, with
    /// the number of the run last begun then: what that run and those before it finish later is
    /// none for them either ([`Queue::begin_again`]).
    begun_again: Vec<(u64, Nodes)>,
    /// Nothing that runs reads what waits here ([`super::producer::mark_read`]): no run of the
    /// part takes it, and none is wanted for it.
    pub(super) unread: bool,
    /// The part reading it holds nothing of what was given here, and nothing waits: it is new, or
    /// began anew. A producer with nothing new to make gives it once more what it gave: of changes,
    /// none for these nodes, which took them.
    owed: Option<Nodes>,
    pub(super) by: ReadBy,
    /// Per output, how the part reads it.
    asks: Vec<Reads>,
    /// What was asked for in the value taken last that asked for anything, and the switches it was
    /// made since ([`Queue::asks_anew`]).
    heard: Option<(Vec<Arc<[u32]>>, Since)>,
    /// The node its values are reported under: the source of the edge as drawn (a gate's
    /// values: its edge's source, [`BuiltStructure::gated`]), or the node making the output.
    pub(super) shown: String,
    /// The node making them.
    pub(super) of: String,
}

/// How a part reads an output of a node of another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reads {
    /// Not at all: another part does, or nobody.
    Not,
    /// As a value: it wants the next one once it took the last.
    Values,
    /// As what is asked of it over an edge of its own, the other way ([`crate::back`]): it wants
    /// none, and runs for each that asks for something else than the one before.
    Asked,
    /// As what a node's runs took or made, read by a function of that node running apart from its
    /// others that only says what the node wants ([`Port::reads_own`](fn@Port::reads_own)): it
    /// wants none, and runs once for what waits, whether what it said last is heard or not, so
    /// what the node wants now takes the place of that.
    Own,
}

/// What reads the values of a queue.
#[derive(Clone, Copy)]
pub(super) enum ReadBy {
    /// The reader of an edge as drawn, whose values are reported per source node.
    Edge {
        /// A part made only of gates: what that part took has not yet arrived at the edge's
        /// reader, so is reported as no arrival.
        to_gates: bool,
    },
    /// The caller, observing an edge: no reader of it, so it neither has the producer run nor holds
    /// it, where something else reads it; and none of its values joined: the last made.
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
                // What is asked for is whole each time, whatever its type says of its values.
                _ if only_asked(&asks) => vec![None; ports.len()],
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
            begun_again: vec![],
            unread: false,
            owed: Some(Nodes::default()),
            by,
            asks,
            heard: None,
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

    /// Whether the part takes nothing here but what is asked of it: each is whole.
    fn only_asked(&self) -> bool {
        only_asked(&self.asks)
    }

    /// How the part reads what it takes here: as values, where it reads any so.
    pub(super) fn reads(&self) -> Reads {
        [Reads::Values, Reads::Asked, Reads::Own].into_iter().find(|how| self.asks.contains(how)).unwrap_or(Reads::Values)
    }

    /// Whether what the part takes here makes nobody run.
    pub(super) fn runs_nobody(&self) -> bool {
        self.reads() != Reads::Values
    }

    /// Whether what its own node took waits here for the part, which is to run for it.
    pub(super) fn own_waits(&self) -> bool {
        self.reads() == Reads::Own && (self.again.is_some() || !self.values.is_empty())
    }

    /// Whether a value waits here, which is new to the part. What makes nobody run is so by a rule of
    /// its own ([`Queue::asks_anew`], [`Queue::own_waits`]).
    pub(super) fn has_news(&self) -> bool {
        !self.runs_nobody() && (self.again.is_some() || !self.values.is_empty())
    }

    /// The part holds nothing of what was given here, but for what its nodes `but` took of changes.
    pub(super) fn owe(&mut self, but: &Nodes) {
        self.owed = Some(match &self.owed {
            Some(was) => was.intersection(but).cloned().collect::<BTreeSet<_>>().into(),
            None => but.clone(),
        });
    }

    /// `mark`, of what the part is given again here, none for the nodes that took it.
    pub(super) fn owed(&self, mut mark: Mark) -> Mark {
        if let Some(but) = self.owed.as_ref().filter(|_| self.of_changes()) {
            mark.leaves_out(but);
        }
        mark
    }

    /// Whether the part is to be given again what was given here.
    pub(super) fn is_owed(&self) -> bool {
        self.owed.is_some() && self.again.is_none() && self.values.is_empty()
    }

    /// Whether anything is asked of the part here.
    pub(super) fn asks(&self) -> bool {
        self.asks.contains(&Reads::Asked)
    }

    /// What `value` asks of the part, per output it hears so.
    fn asked(&self, value: &[Words]) -> Vec<Arc<[u32]>> {
        let asked = value.iter().zip(&self.asks).filter(|(_, how)| **how == Reads::Asked);
        asked.map(|(words, _)| words.0.clone()).collect()
    }

    /// Whether what waits here asks the part for something else than it heard last: it is to run,
    /// whatever its readers have room for. What asks for nothing is no news.
    pub(super) fn asks_anew(&self) -> bool {
        if !self.asks() {
            return false;
        }
        let waits = self.values.back().and_then(|p| Some((p.values.last()?, &p.mark)));
        let Some((value, mark)) = waits.or(self.again.as_ref().map(|(v, m)| (v, m))) else { return false };
        let asked = self.asked(value);
        let heard = self.heard.as_ref().is_some_and(|(heard, since)| *heard == asked && *since == mark.since);
        asked.iter().any(|a| !a.is_empty()) && !heard
    }

    /// The part began anew, or may have: what it heard is to be heard again.
    pub(super) fn forget_heard(&mut self) {
        self.heard = None;
        if self.only_asked() {
            self.owe(&Nodes::default());
        }
    }

    /// It goes on as the queue `now` of a structure compiled anew: read as that says.
    pub(super) fn read_as(&mut self, now: &Queue) {
        if self.asks != now.asks {
            self.asks.clone_from(&now.asks);
            self.changes.clone_from(&now.changes);
            self.heard = None;
        }
    }

    /// Whether an output's type states that its values are changes.
    fn of_changes(&self) -> bool {
        self.changes.iter().any(Option::is_some)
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
    /// What is asked of the part takes the place of whatever was and is not heard yet; what asks
    /// for nothing, of nothing.
    pub(super) fn put(&mut self, value: Vec<Words>, mark: Mark) {
        self.owed = None;
        if self.only_asked() {
            let asked = self.asked(&value);
            if asked.iter().all(|a| a.is_empty()) {
                return;
            }
            while let Some(older) = self.values.pop_front() {
                let same = older.values.last().is_some_and(|v| self.asked(v) == asked);
                self.replaced += if self.unread || same { 0 } else { older.count() };
            }
        }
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
            self.values.pop_front();
            self.replaced += u64::from(!self.unread);
        }
        self.values.push_back(Place { values: vec![value], mark, pile: None, piled: 0 });
    }

    /// It, just made, going on with what waited `before` for the sections whose nodes the part
    /// reading it has now, each beside those of that part's nodes the values are none for. Of
    /// changes all are taken, one section's after the other's; of any other values one section's
    /// are the other's too, but for what it took already, and the most that waited are.
    pub(super) fn after(mut self, before: Vec<(Queue, Nodes)>) -> Queue {
        self.taken = before.iter().map(|(q, _)| q.taken).min().unwrap_or(0);
        self.number = before.iter().map(|(q, _)| q.number).max().unwrap_or((0, 0));
        self.replaced = before.iter().map(|(q, _)| q.replaced).max().unwrap_or(0);
        if self.of_changes() {
            // Held by the nodes that took them, what was given is owed the others alone.
            self.owed = None;
            for (q, none) in &before {
                q.owed.iter().for_each(|but| self.owe(&but.union(none).cloned().collect::<BTreeSet<_>>().into()));
            }
        }
        let most = before.iter().map(|(q, _)| q.values.len() + usize::from(q.again.is_some())).max();
        for (q, none) in before {
            if self.of_changes() {
                self.begun_again.extend(q.begun_again);
            } else if !self.values.is_empty() || Some(q.values.len() + usize::from(q.again.is_some())) != most {
                continue;
            }
            let again = q.again.map(|(words, mark)| Place { values: vec![words], mark, pile: None, piled: 0 });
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

    /// What a run of the part reading it takes: the oldest value waiting; where an output's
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
        self.owed = None;
        self.taken += first.count();
        self.hears(&first);
        let mut mark = first.mark;
        let mut all = first.values;
        while self.of_changes()
            && let Some(next) = self.values.pop_front_if(|p| p.mark.alike(&mark))
        {
            self.taken += next.count();
            self.hears(&next);
            all.extend(next.values);
            let first = mark.number.0;
            mark = next.mark;
            mark.number.0 = first;
        }
        Some((join_all(&self.changes, all)?, mark))
    }

    /// The part takes what waited at `place`: what that asks of it is heard.
    fn hears(&mut self, place: &Place) {
        let asked = place.values.last().map_or(vec![], |v| self.asked(v));
        if asked.iter().any(|a| !a.is_empty()) {
            self.heard = Some((asked, place.mark.since.clone()));
        }
    }

    /// The changes that wait, and those the producer's runs up to number `begun` finish later, are
    /// none for `nodes`, whose state began again and is given them again whole; for whatever else
    /// reads them they are what they were.
    pub(super) fn begin_again(&mut self, nodes: &Nodes, begun: u64) {
        if !self.of_changes() {
            return;
        }
        self.begun_again.push((begun, nodes.clone()));
        let waiting = self.values.iter_mut().map(|p| &mut p.mark);
        waiting.chain(self.again.iter_mut().map(|a| &mut a.1)).for_each(|m| m.leaves_out(nodes));
    }

    /// What goes beside a value the producer's run number `run` finished, `mark`, as it is to wait
    /// here ([`Queue::begin_again`]).
    pub(super) fn finished(&mut self, mut mark: Mark, run: u64) -> Mark {
        self.begun_again.retain(|(begun, _)| run <= *begun);
        self.begun_again.iter().for_each(|(_, nodes)| mark.leaves_out(nodes));
        mark
    }

    /// What the part took as its run started changes nothing.
    pub(super) fn takes_no_change(&mut self) {
        if let Some(held) = &mut self.held {
            no_change(&self.changes, held);
        }
    }

    /// No value waits, and none the part took is one any more.
    pub(super) fn clear(&mut self) {
        self.owe(&Nodes::default());
        self.values.clear();
        (self.kept, self.again) = (None, None);
    }
}

/// Whether outputs read as `asks` are read for nothing but what is asked.
fn only_asked(asks: &[Reads]) -> bool {
    asks.contains(&Reads::Asked) && !asks.contains(&Reads::Values)
}

/// Each output of `value` of a type of changes (`changes`) changes nothing.
fn no_change(changes: &[Option<crate::ChangesJoin>], value: &mut [Words]) {
    value.iter_mut().zip(changes).filter(|(_, c)| c.is_some()).for_each(|(w, _)| *w = (Arc::from([]), None));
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
            let values: Vec<&[u32]> = all.iter().map(|v| &v[i].0[..]).collect();
            *words = (crate::model::joined(join, &values), None);
        }
    }
    Some(newest)
}

#[cfg(test)]
#[path = "queue_tests.rs"]
mod tests;
