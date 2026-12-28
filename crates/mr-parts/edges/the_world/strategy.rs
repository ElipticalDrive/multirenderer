//! What a storage wants of a world's edge, decided by its strategy ([`mr_core::strategy`]): one is
//! written once, for every storage, source and device. It is a function of its storage
//! ([`Strategy::wants`]) given values alone, each saying what it was made from, and never the
//! storage's state; what it is to know of what it wanted before it keeps itself, beside the storage. So it runs at a pace of its own, on the host wherever that state lives, and what it
//! decides is a request, made of what was so.
//!
//! What runs it is written once too ([`asking`]), one function of every storage, `wish`, whichever
//! strategy is picked for it: that is a knob of the object the function is called on, so another
//! picked goes on with what the last was told. It reads what the storage's runs take of what the
//! source tells with each value of the edge (`took`), made on the host, and what the strategies read;
//! and says over the edge what the strategy picked wants. So what a wish brings is no reason for
//! another until the storage took it: a source and a strategy wanting something new of every value
//! do not drive each other. It counts the
//! states it says, sets which value of the edge each was made from, and answers itself for
//! information the edge does not hold: *cannot ever*. Where nothing it reads is another than before
//! the strategy is not asked; and where it wants the same as before the same state is said again, of
//! the value it was first made from: the source runs no more for it.
use std::collections::HashMap;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use crate::boxes::Cuboid;
use super::in_pieces::InPieces;
use super::world_state::{self, Entry, Hints, Mark, State, Value};
use mr_core::{Access, AskedBy, Choice, Node, Domain, DynInstance, FnDecl, InputRole, Io, KnobDecl, Knobs, MakeInstance, OutputRole, PartBits, Port, PortRole, Receiver, instance_maker, strategy::STRATEGY};

mr_core::roles! { in { told, took, heuristic } out { wish } }

/// A strategy: what a storage wants of its edge.
pub trait Strategy: Default + Send + 'static {
    /// Its name, one of its own among the strategies of a node: a mode of the knob `strategy`.
    const NAME: &'static str;
    /// Its parameters, knobs of the node.
    const KNOBS: &'static [KnobDecl] = &[];
    /// What it reads beside what its storage and the source say: optional inputs of the node, each a
    /// port of a [`world_state`].
    const INPUTS: &'static [fn() -> Port] = &[];
    /// Whether it asks for anything: one wanting all, always, has nothing to say, and costs nothing.
    const ASKS: bool = true;
    /// The boxes wanted, each with its priority and what of it, by what its storage says of itself
    /// (`own`: the value of the edge it took in last, and its hints), what the source told with that
    /// value (`told`), what its inputs hold (`inputs`, in the order of [`Strategy::INPUTS`]; none
    /// where nothing is bound), and the node's knobs. Which value a wish was made from is set for it.
    /// Asked again of the same it wants the same.
    fn wants(&mut self, own: &State, told: &State, inputs: &[Option<&State>], knobs: &Knobs) -> Vec<Entry>;
    /// What the other side is told is taken cheapest, `own` what its storage says.
    fn hints(&self, own: Hints) -> Hints {
        own
    }
}

/// A strategy whose type is not known.
trait Wants: Send {
    fn wants(&mut self, own: &State, told: &State, inputs: &[Option<&State>], knobs: &Knobs) -> Vec<Entry>;
    fn hints(&self, own: Hints) -> Hints;
    /// It as first made.
    fn anew(&self) -> Box<dyn Wants>;
}

impl<S: Strategy> Wants for S {
    fn wants(&mut self, own: &State, told: &State, inputs: &[Option<&State>], knobs: &Knobs) -> Vec<Entry> {
        Strategy::wants(self, own, told, inputs, knobs)
    }
    fn hints(&self, own: Hints) -> Hints {
        Strategy::hints(self, own)
    }
    fn anew(&self) -> Box<dyn Wants> {
        Box::new(S::default())
    }
}

/// What makes a strategy, as its choice holds it: one a node.
type MakeWants = fn() -> Box<dyn Wants>;

/// The strategy `S` as a choice: stated by a storage, or given one by a pipeline
/// ([`mr_core::pipeline::NodeInstance::choice`]).
pub fn strategy<S: Strategy>() -> Choice {
    let make: MakeWants = || Box::new(S::default());
    let choice = Choice::new::<S>(STRATEGY, S::NAME, S::KNOBS, make).reading(S::INPUTS);
    if S::ASKS { choice } else { choice.idle() }
}

/// The strategies every storage states: all is wanted, unless another is picked.
pub fn stated() -> [Choice; 3] {
    [strategy::<All>(), strategy::<ByPriority>(), strategy::<InPieces>()]
}

/// How any receiver of a world's edge may ask: by the strategies [`stated`], run by an object beside
/// its node's.
pub fn asked_by() -> AskedBy {
    let runs = |c: Node| {
        let first = c.functions.len();
        let (c, by) = asking(c);
        Node { beside: Some((first, by)), ..c }
    };
    AskedBy { strategies: stated().into(), runs: Arc::new(runs) }
}

/// Every cell there is.
pub const EVERYWHERE: Cuboid = ([i32::MIN; 3], [i32::MAX; 3]);

/// A box wanted, all that the edge holds of it, at `priority`.
pub fn wanted((lo, hi): Cuboid, priority: f32) -> Entry {
    Entry { lo, hi, info: 0, priority, mark: Mark::Wanted, as_of: 0 }
}

/// Wants all the edge holds.
#[derive(Default)]
pub struct All;

impl Strategy for All {
    const NAME: &'static str = "all";
    const ASKS: bool = false;
    fn wants(&mut self, _: &State, _: &State, _: &[Option<&State>], _: &Knobs) -> Vec<Entry> {
        vec![wanted(EVERYWHERE, 0.0)]
    }
}

/// Wants what the heuristic names, the highest priority first, but what the source cannot ever give,
/// and lets go what it names as not needed; all, where no heuristic is bound: nothing says then what
/// matters.
#[derive(Default)]
pub struct ByPriority;

impl Strategy for ByPriority {
    const NAME: &'static str = "by_priority";
    const INPUTS: &'static [fn() -> Port] = &[|| world_state::port(In::heuristic)];
    fn wants(&mut self, _: &State, told: &State, inputs: &[Option<&State>], _: &Knobs) -> Vec<Entry> {
        let let_go = inputs[0].into_iter().flat_map(|h| &h.entries).filter(|e| e.mark == Mark::LetGo);
        by_what_matters(told, inputs[0]).into_iter().chain(let_go.copied()).collect()
    }
}

/// What `heuristic` names, each box to be wanted but those it lets go, the highest priority first,
/// but what the source cannot ever give, as it `told`; everything without a heuristic.
pub(super) fn by_what_matters(told: &State, heuristic: Option<&State>) -> Vec<Entry> {
    let Some(heuristic) = heuristic else { return vec![wanted(EVERYWHERE, 0.0)] };
    let never = |e: &&Entry| told.entries.iter().any(|t| t.mark == Mark::CannotEver && t.covers(e));
    let of = |e: &Entry| Entry { mark: Mark::Wanted, ..*e };
    let mut wanted: Vec<Entry> = heuristic.entries.iter().filter(|e| e.mark != Mark::LetGo && !never(e)).map(of).collect();
    wanted.sort_by(|a, b| b.priority.total_cmp(&a.priority));
    wanted
}

/// The storage `c`, its first input the edge its strategies are of, with what runs the one picked:
/// the node, and the maker of what its function `wish` is called on (see the module's
/// documentation).
fn asking(mut c: Node) -> (Node, MakeInstance) {
    let Some(Receiver::Strategies(all)) = c.inputs[0].receiver.clone() else { unreachable!("strategies stated") };
    let strategies: Vec<(Choice, Vec<PortRole>)> = all.iter().map(|s| (s.clone(), s.inputs().map(|p| p.role()).collect())).collect();
    let over = c.inputs[0].name;
    c.inputs.extend([world_state::port(In::told).hears(over), world_state::port(In::took).reads_own(In::told).optional()]);
    c.outputs.push(world_state::port(Out::wish).says(over));
    // What two strategies read is read once.
    let heard = |role: &PortRole| strategies.iter().any(|s| s.1.contains(role));
    c.functions.push(FnDecl {
        reads: c.inputs.iter().map(Port::role).filter(heard).map(|role| role.read(Access::AtAny)).chain([In::took.read(Access::AtAny)]).collect(),
        writes: vec![Out::wish.write(mr_core::Out::Emit)],
        apis: vec!["scalar"],
        // It goes by the newest of what it read, whenever that came.
        pure: false,
        // A wish is whole and follows from what is heard: any call says it again.
        anew: true,
        ..FnDecl::new("wish", Domain::Once)
    });
    let over = c.inputs[0].standing().unwrap_or_else(|| c.inputs[0].clone());
    // The states its nodes said, counted here and not in one of them: it goes on where one starts over.
    let said = Arc::new(AtomicU32::new(0));
    let by = instance_maker(move |k| {
        Box::new(Asks {
            strategies: strategies.iter().map(|(s, heard)| (s.does::<MakeWants>().map(|make| make()), heard.clone())).collect(),
            holds: over.held,
            knobs: k.clone(),
            count: said.clone(),
            own: State::default(),
            source: State::default(),
            past: 0,
            inputs: HashMap::new(),
            never: 0,
            wish: None,
            another: true,
        })
    });
    (c, by)
}

/// A strategy, none where its code runs elsewhere, and the inputs it reads.
type Stated = (Option<Box<dyn Wants>>, Vec<PortRole>);

/// What `wish` is called on: what it goes by.
struct Asks {
    strategies: Vec<Stated>,
    /// The information the edge holds, as bits of its type's parts.
    holds: PartBits,
    knobs: Knobs,
    count: Arc<AtomicU32>,
    /// The newest of what its storage says of itself, of what the source told it and of what each
    /// input holds.
    own: State,
    source: State,
    /// The number of what its storage took last before nothing was told here: it answers what is
    /// asked no more; 0: none, as once nothing of it comes any more: whoever tells may have begun
    /// over since, and numbers what it tells now from the start.
    past: u32,
    inputs: HashMap<PortRole, State>,
    /// The information wanted so far that the edge does not hold.
    never: PartBits,
    /// What it said last.
    wish: Option<State>,
    /// The strategy is to be asked: something it goes by is another than when it was last.
    another: bool,
}

impl DynInstance for Asks {
    fn call(&mut self, _: usize, io: &mut Io) {
        let took = io.read_if::<Value>(In::took).and_then(Value::state);
        if took.is_none() {
            self.past = 0;
        }
        if let Some(took) = took.filter(|t| t.serial == 0 || t.serial != self.past) {
            let own = State { as_of: took.serial, ..State::default() };
            let source = State { as_of: 0, hints: Default::default(), ..took };
            self.another |= (&self.own, &self.source) != (&own, &source);
            (self.own, self.source) = (own, source);
        }
        let mut known = true;
        let picked = self.picked();
        for &role in &self.strategies[picked].1 {
            let Some(now) = io.read_if::<Value>(role) else { continue };
            if let Some(now) = now.state().filter(|now| self.inputs.get(&role) != Some(now)) {
                self.inputs.insert(role, now);
                self.another = true;
            }
            known &= self.inputs.contains_key(&role);
        }
        // What an input bound says is not known yet, so what is wanted is not.
        if !known {
            return io.write(Out::wish, Value::default());
        }
        if std::mem::take(&mut self.another) {
            self.decide();
        }
        io.write(Out::wish, self.wish.as_ref().map_or_else(Value::default, State::value));
    }
    fn set_knobs(&mut self, knobs: &Knobs) {
        if self.knobs.values != knobs.values {
            (self.knobs, self.another) = (knobs.clone(), true);
        }
    }
    fn goes_on_untold(&mut self) {
        self.strategies.iter_mut().for_each(|(s, _)| *s = s.as_ref().map(|s| s.anew()));
        // Said by a number of its own again, so that it is answered again.
        self.past = if self.own.as_of == 0 { self.past } else { self.own.as_of };
        (self.own, self.source, self.wish, self.another) = (State::default(), State::default(), None, true);
    }
}

impl Asks {
    /// The strategy picked, by its number.
    fn picked(&self) -> usize {
        self.knobs.get(STRATEGY) as usize
    }

    /// Asks the strategy what it wants now; asked again at once where it wanted information the edge
    /// does not hold, told so.
    fn decide(&mut self) {
        let picked = self.picked();
        let (strategy, heard) = &mut self.strategies[picked];
        let strategy = strategy.as_mut().expect("a strategy of a world's edge (`strategy`)");
        let inputs: Vec<Option<&State>> = heard.iter().map(|role| self.inputs.get(role)).collect();
        let mut wanted = loop {
            let mut told = self.source.clone();
            if self.never != 0 {
                let (lo, hi) = EVERYWHERE;
                told.entries.push(Entry { lo, hi, info: self.never, priority: 0.0, mark: Mark::CannotEver, as_of: self.own.as_of });
            }
            let wanted = strategy.wants(&self.own, &told, &inputs, &self.knobs);
            let never = wanted.iter().fold(self.never, |all, e| all | (e.info & !self.holds));
            if never == self.never {
                break wanted;
            }
            self.never = never;
        };
        // None named is all the edge holds; of one naming nothing it holds, nothing is left to want.
        wanted.retain_mut(|e| {
            let all = e.info == 0;
            e.info &= self.holds;
            e.as_of = self.own.as_of;
            all || e.info != 0
        });
        let (as_of, hints) = (self.own.as_of, strategy.hints(self.own.hints));
        // What was wanted already is no other wish for being wanted still.
        let alike = |a: &Entry, b: &Entry| Entry { as_of: b.as_of, ..*a } == *b;
        let same = self.wish.as_ref().is_some_and(|w| w.hints == hints && w.entries.len() == wanted.len() && w.entries.iter().zip(&wanted).all(|(a, b)| alike(a, b)));
        if !same {
            let serial = self.count.fetch_add(1, Ordering::Relaxed) + 1;
            self.wish = Some(State { serial, as_of, hints, entries: wanted });
        }
    }
}
