//! What a storage wants of a world's edge, decided by its strategy ([`mr_core::strategy`]): one is
//! written once, for every storage, source and device. It is a function of its storage
//! ([`Strategy::wants`]) given values alone, each saying what it was made from, and never the
//! storage's state; so it runs at a pace of its own, on the host wherever that state lives, and what it
//! decides is a request, made of what was so.
//!
//! What runs it is written once too ([`asking`]), added to a storage where the strategy picked for it
//! wants something: its function `wish`. It reads what the storage's runs take of what the source
//! tells (`took`, at the storage's own pace, made on the host), so which value of the edge the storage
//! took in, and what the strategy reads; and says over the edge what the strategy wants. It counts the
//! states it says, sets which value of the edge each was made from, and answers itself for
//! information the edge does not hold: *cannot ever*. Where nothing it reads is another than before
//! the strategy is not asked; and where it wants the same as before the same state is said again, of
//! the value it was first made from: the source runs no more for it.
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use super::world_state::{self, Cuboid, Entry, Mark, State, Value};
use mr_core::{Access, Choice, Component, Domain, DynNode, FnDecl, Io, KnobDecl, Knobs, MakeNode, Out, PartBits, Port, Read, Write, node_maker, strategy::STRATEGY};

/// A strategy: what a storage wants of its edge.
pub trait Strategy: 'static {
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
    fn wants(own: &State, told: &State, inputs: &[Option<&State>], knobs: &Knobs) -> Vec<Entry>;
}

/// What a strategy does, as its choice holds it.
type Wants = fn(&State, &State, &[Option<&State>], &Knobs) -> Vec<Entry>;

/// The strategy `S` as a choice: stated by a storage, or given one by a program
/// ([`mr_core::structure::Node::choice`]).
pub fn strategy<S: Strategy>() -> Choice {
    let wants: Wants = S::wants;
    let choice = Choice::new::<S>(STRATEGY, S::NAME, S::KNOBS, wants).reading(S::INPUTS);
    if S::ASKS { choice } else { choice.idle() }
}

/// The strategies every storage states: all is wanted, unless another is picked.
pub fn stated() -> [Choice; 2] {
    [strategy::<All>(), strategy::<ByPriority>()]
}

/// Every cell there is.
pub const EVERYWHERE: Cuboid = ([i32::MIN; 3], [i32::MAX; 3]);

/// A box wanted, all that the edge holds of it, at `priority`.
pub fn wanted((lo, hi): Cuboid, priority: f32) -> Entry {
    Entry { lo, hi, info: 0, priority, mark: Mark::Wanted, as_of: 0 }
}

/// Wants all the edge holds.
pub struct All;

impl Strategy for All {
    const NAME: &'static str = "all";
    const ASKS: bool = false;
    fn wants(_: &State, _: &State, _: &[Option<&State>], _: &Knobs) -> Vec<Entry> {
        vec![wanted(EVERYWHERE, 0.0)]
    }
}

/// Wants what the heuristic names, the highest priority first, but what the source cannot ever give;
/// all, where no heuristic is bound: nothing says then what matters.
pub struct ByPriority;

impl Strategy for ByPriority {
    const NAME: &'static str = "by_priority";
    const INPUTS: &'static [fn() -> Port] = &[|| world_state::port("heuristic")];
    fn wants(_: &State, told: &State, inputs: &[Option<&State>], _: &Knobs) -> Vec<Entry> {
        let Some(heuristic) = inputs[0] else { return vec![wanted(EVERYWHERE, 0.0)] };
        let never = |e: &&Entry| told.entries.iter().any(|t| t.mark == Mark::CannotEver && t.covers(e));
        let of = |e: &Entry| Entry { mark: Mark::Wanted, ..*e };
        let mut wanted: Vec<Entry> = heuristic.entries.iter().filter(|e| !never(e)).map(of).collect();
        wanted.sort_by(|a, b| b.priority.total_cmp(&a.priority));
        wanted
    }
}

/// The storage `c`, its first input the edge its strategy is of, with what runs the strategy `chosen`:
/// the component, and the maker of what its function `wish` is called on (see the module's
/// documentation).
pub fn asking(mut c: Component, chosen: &Choice) -> (Component, MakeNode) {
    let named = |p: Port| c.inputs.iter().position(|q| q.name == p.name).expect("an input of its strategy's");
    let heard: Vec<usize> = chosen.inputs().map(named).collect();
    let (over, took, wish) = (c.inputs[0].name, c.inputs.len() + 1, c.outputs.len());
    c.inputs.extend([world_state::port("told").hears(over), world_state::port("took").reads_own("told").optional()]);
    c.outputs.push(world_state::port("wish").says(over));
    c.functions.push(FnDecl {
        reads: std::iter::once(took).chain(heard.iter().copied()).map(|input| Read::Input { input, how: Access::AtAny }).collect(),
        writes: vec![Write::Output { port: wish, how: Out::Emit }],
        apis: vec!["scalar"],
        // It goes by the newest of what it read, whenever that came.
        pure: false,
        ..FnDecl::new("wish", Domain::Once)
    });
    let wants: Wants = *chosen.does().expect("a strategy of a world's edge (`strategy`)");
    let over = c.inputs[0].standing().unwrap_or_else(|| c.inputs[0].clone());
    // The states its nodes said, counted here and not in one of them: it goes on where one starts over.
    let said = Arc::new(AtomicU32::new(0));
    let by = node_maker(move |k| {
        let holds = over.held;
        Box::new(Asks { took, said_at: wish, heard: heard.clone(), wants, holds, knobs: k.clone(), count: said.clone(), own: State::default(), source: State::default(), inputs: vec![None; heard.len()], never: 0, wish: None })
    });
    (c, by)
}

/// What `wish` is called on: what it goes by.
struct Asks {
    /// Its ports: the input `took`, the output `wish`, and the inputs its strategy reads.
    took: usize,
    said_at: usize,
    heard: Vec<usize>,
    wants: Wants,
    /// The information the edge holds, as bits of its type's parts.
    holds: PartBits,
    knobs: Knobs,
    count: Arc<AtomicU32>,
    /// The newest of what its storage says of itself, of what the source told it and of what each
    /// input holds.
    own: State,
    source: State,
    inputs: Vec<Option<State>>,
    /// The information wanted so far that the edge does not hold.
    never: PartBits,
    /// What it said last.
    wish: Option<State>,
}

impl DynNode for Asks {
    fn call(&mut self, _: usize, io: &mut Io) {
        let mut another = self.wish.is_none();
        if let Some(took) = io.input_if::<Value>(self.took).and_then(Value::state) {
            self.own = State { as_of: took.serial, ..State::default() };
            self.source = State { as_of: 0, hints: Default::default(), ..took };
            another = true;
        }
        let mut known = true;
        for (&i, newest) in self.heard.iter().zip(&mut self.inputs) {
            let Some(now) = io.input_if::<Value>(i) else { continue };
            if let Some(now) = now.state().filter(|now| newest.as_ref() != Some(now)) {
                (*newest, another) = (Some(now), true);
            }
            known &= newest.is_some();
        }
        // What an input bound says is not known yet, so what is wanted is not.
        if !known {
            return io.put(self.said_at, Value::default());
        }
        if another {
            self.decide();
        }
        io.put(self.said_at, self.wish.as_ref().map_or_else(Value::default, State::value));
    }
}

impl Asks {
    /// Asks the strategy what it wants now; asked again at once where it wanted information the edge
    /// does not hold, told so.
    fn decide(&mut self) {
        let inputs: Vec<Option<&State>> = self.inputs.iter().map(Option::as_ref).collect();
        let mut wanted = loop {
            let mut told = self.source.clone();
            if self.never != 0 {
                let (lo, hi) = EVERYWHERE;
                told.entries.push(Entry { lo, hi, info: self.never, priority: 0.0, mark: Mark::CannotEver, as_of: self.own.as_of });
            }
            let wanted = (self.wants)(&self.own, &told, &inputs, &self.knobs);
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
        let State { as_of, hints, .. } = self.own;
        // What was wanted already is no other wish for being wanted still.
        let alike = |a: &Entry, b: &Entry| Entry { as_of: b.as_of, ..*a } == *b;
        let same = self.wish.as_ref().is_some_and(|w| w.hints == hints && w.entries.len() == wanted.len() && w.entries.iter().zip(&wanted).all(|(a, b)| alike(a, b)));
        if !same {
            let serial = self.count.fetch_add(1, Ordering::Relaxed) + 1;
            self.wish = Some(State { serial, as_of, hints, entries: wanted });
        }
    }
}
