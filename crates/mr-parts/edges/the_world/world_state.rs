//! What one side of a world's edge says to the other: its maker's state, never a single message.
//! A head says which value of the edge it was made from, and hints of what its maker takes
//! cheapest; then come entries, each a box of cells with what is so of it (it is wanted, held,
//! given, cannot be given). A state is whole, so a newer one of its maker stands in place of all its
//! older ones. Which is the newer says the order they are made in, which whatever carries them
//! keeps: no number a maker counts can, as it begins again where the maker does (a node switched
//! off and on, a machine started anew), and an old state would stand in place of all its new ones.
//! A maker is what writes an edge: where the states of several are made one, whoever makes it is
//! its maker.
use std::collections::HashMap;
use std::sync::Arc;

use crate::boxes::{Asked, Cuboid};
use mr_core::{ApiType, Category, Difference, Element, Field, Number, PartBits, Port, Role, Stored, math};

/// What an edge carrying a state holds: its words, the head's and then each entry's; none where
/// nothing is stated.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Value(Arc<[u32]>);

/// A state, as its maker says it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Which of its maker's values it is, counted by the maker: by it the other side says which one
    /// it had taken in ([`State::as_of`]). It begins again with the maker, so it says of no two
    /// states which is the newer: the one that comes later is.
    pub serial: u32,
    /// The serial of the edge's value its maker had taken in when it made this one; 0: none.
    pub as_of: u32,
    /// What its maker takes cheapest.
    pub hints: Hints,
    /// What is so of which boxes.
    pub entries: Vec<Entry>,
}

/// What the maker of a state knows of itself, in cells and in one unit of cost: taking one cell
/// alone. Each is optional, 0 where not stated.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hints {
    /// The side of the aligned cubes it takes in cheapest.
    pub unit: u32,
    /// The cells it has room for yet.
    pub room: u32,
    /// The cost of taking in a cell of a whole unit.
    pub take: f32,
    /// The cost of giving a cell.
    pub give: f32,
    /// The cost of dropping a cell.
    pub drop: f32,
}

/// What is so of one box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    /// Its lowest cell.
    pub lo: [i32; 3],
    /// The cell past its highest on each axis; any box, of whatever sides and place.
    pub hi: [i32; 3],
    /// Which information about it, as bits of the parts of the type the state is about; 0: all the
    /// edge holds.
    pub info: PartBits,
    /// How much it matters: the higher, the sooner.
    pub priority: f32,
    /// What is so of it.
    pub mark: Mark,
    /// The serial of the edge's value of which this is so.
    pub as_of: u32,
}

/// What is so of a box, by its number in the stored form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// It is to be received.
    Wanted = 1,
    /// Its maker holds it.
    Held = 2,
    /// It is seen from the view.
    Seen = 3,
    /// It was given.
    Given = 4,
    /// It cannot be given now, and is to be asked for again.
    NotNow = 5,
    /// It cannot be given at all.
    CannotEver = 6,
    /// Its maker does not need it any more; of a source: what it gave of it before the value named is
    /// no more, and what it has of it now is to be asked for.
    LetGo = 7,
    /// Its maker may hold cells of it from before it wanted what it wants now: it is to be told of
    /// those cleared.
    MayHold = 8,
    /// It was given and is held no more by who reads: it is to be given again whole, wherever its
    /// cells lie.
    Again = 9,
}

impl Entry {
    /// Whether `cell` lies in its box.
    #[inline]
    pub fn holds(&self, cell: [i32; 3]) -> bool {
        (0..3).all(|a| self.lo[a] <= cell[a] && cell[a] < self.hi[a])
    }
    /// Whether what it says is said of all `other` is of: its whole box, all its information.
    pub fn covers(&self, other: &Entry) -> bool {
        let within = (0..3).all(|a| self.lo[a] <= other.lo[a] && other.hi[a] <= self.hi[a]);
        within && (self.info == 0 || (other.info != 0 && other.info & !self.info == 0))
    }
}

impl Mark {
    /// Whether a box of it is to be given.
    fn is_asked(self) -> bool {
        matches!(self, Mark::Wanted | Mark::Again)
    }

    /// Every mark.
    pub const ALL: [Mark; 9] = [Mark::Wanted, Mark::Held, Mark::Seen, Mark::Given, Mark::NotNow, Mark::CannotEver, Mark::LetGo, Mark::MayHold, Mark::Again];
}

/// What a storage is asked for by `asked`, in WGSL, of the input `asked` of the node whose code it
/// joins: its entries, each by its number a mark, its lowest cell and the cell past its highest
/// (unbound, one: everything is wanted), the side of the cubes its next cells are named by, and
/// whether a box is given only where its cells lie in one of these; and
/// what it says of the cells it gives ([`answered`]), written to its output `state`.
pub(crate) const ASKED_WGSL: &str = "
fn $self.entries() -> u32 {
    if (!$bound.asked) { return 1u; }
    if ($count.asked < 7u) { return 0u; }
    return ($count.asked - 7u) / 10u;
}
fn $self.mark(i: u32) -> u32 {
    if (!$bound.asked) { return 1u; }
    return $any.asked(15u + 10u * i);
}
fn $self.is_asked(i: u32) -> bool { return $self.mark(i) == 1u || $self.mark(i) == 9u; }
fn $self.asked_cell(k: u32, open: i32) -> vec3<i32> {
    if (!$bound.asked) { return vec3<i32>(open); }
    return bitcast<vec3<i32>>(vec3<u32>($any.asked(k), $any.asked(k + 1u), $any.asked(k + 2u)));
}
fn $self.asked_lo(i: u32) -> vec3<i32> { return $self.asked_cell(7u + 10u * i, -2147483647 - 1); }
fn $self.asked_hi(i: u32) -> vec3<i32> { return $self.asked_cell(10u + 10u * i, 2147483647); }
fn $self.asked_side() -> i32 {
    if (!$bound.asked || $count.asked < 7u) { return 1; }
    return i32(clamp($any.asked(2u), 1u, 65536u));
}
fn $self.in_pieces() -> bool { return $bound.asked && $count.asked >= 7u && $any.asked(2u) != 0u; }
fn $self.lies_in(cube: vec4<i32>) {
    if (cube.w == 0) { return; }
    for (var a = 0; a < 3; a++) { $emit.state(bitcast<u32>(cube[a])); }
    for (var a = 0; a < 3; a++) { $emit.state(bitcast<u32>(cube[a] + $self.asked_side())); }
    $emit.state(0u);
    $emit.state(0u);
    $emit.state(2u);
    $emit.state($any.asked(1u));
}
fn $self.state() {
    for (var k = 0u; k < 7u; k++) {
        if (k < 2u) { $emit.state($any.asked(k)); } else { $emit.state(0u); }
    }
    if (!$bound.asked) { return; }
    for (var i = 0u; i < $self.entries(); i++) {
        if (!$self.is_asked(i)) { continue; }
        let left = $self.left(i);
        if (left.w != 0) { $self.lies_in(left); continue; }
        for (var k = 0u; k < 8u; k++) { $emit.state($any.asked(7u + 10u * i + k)); }
        $emit.state(4u);
        $emit.state($any.asked(1u));
    }
    $self.lies_in($self.next());
}
";
const _: () = assert!(HEAD == 7 && ENTRY == 10 && Mark::Held as u32 == 2 && Mark::Given as u32 == 4 && Mark::MayHold as u32 == 8 && Mark::Again as u32 == 9 && MOST_SIDE == 65536, "as the WGSL has them");

/// The largest side of the cubes a storage names its next cells by.
const MOST_SIDE: u32 = 1 << 16;

impl Hints {
    /// The side of the aligned cubes its maker takes in cheapest, as the other side names where
    /// cells lie: 1 where it states none.
    pub fn side(&self) -> i32 {
        self.unit.clamp(1, MOST_SIDE) as i32
    }
}

/// What a storage says of the cells it gives for `asked`: of every box wanted that it is given, as of
/// the value of the edge the asker had taken in, or, where `left` has one for it, the first cube of
/// its cells ([`Hints::side`]), which then were not given; and that it holds more in the box `next`,
/// the first of what nothing was said of. Nothing asked: a state of no box.
pub fn answered(asked: Option<&Value>, left: &[Option<Cuboid>], next: Option<Cuboid>) -> Value {
    let Some(state) = asked.and_then(Value::state) else { return State::default().value() };
    let lies = |(lo, hi)| Entry { lo, hi, info: 0, priority: 0.0, mark: Mark::Held, as_of: state.as_of };
    let wanted = state.entries.iter().filter(|e| e.mark.is_asked());
    let given = wanted.zip(left).map(|(e, left)| left.map_or(Entry { mark: Mark::Given, as_of: state.as_of, ..*e }, lies));
    let next = next.map(lies);
    State { hints: Hints::default(), entries: given.chain(next).collect(), ..state }.value()
}

impl Asked {
    /// What the state `asked` asks for: everything where there is none to read (nothing is bound);
    /// nothing where it states nothing.
    pub fn stated(asked: Option<&Value>) -> Asked {
        let Some(asked) = asked else { return Asked::everything() };
        let Some(State { hints, entries, .. }) = asked.state() else { return Asked::default() };
        let of = |mark| entries.iter().filter(|e| e.mark == mark).map(|e| (e.lo, e.hi)).collect();
        let wanted = entries.iter().filter(|e| e.mark.is_asked()).map(|e| (e.lo, e.hi)).collect();
        Asked { wanted, again: of(Mark::Again), held: of(Mark::Held), let_go: of(Mark::LetGo), may_hold: of(Mark::MayHold), unit: (hints.unit != 0).then(|| hints.side()) }
    }
}

/// The words of the head, and of an entry.
const HEAD: usize = 7;
const ENTRY: usize = 10;

impl State {
    /// It as an edge carries it.
    pub fn value(&self) -> Value {
        collect(self.words())
    }

    /// Its stored form.
    pub fn words(&self) -> Vec<u32> {
        let h = &self.hints;
        let mut words = vec![self.serial, self.as_of, h.unit, h.room, h.take.to_bits(), h.give.to_bits(), h.drop.to_bits()];
        for e in &self.entries {
            words.extend(e.lo.iter().chain(&e.hi).map(|&c| c as u32));
            words.extend([e.info, e.priority.to_bits(), e.mark as u32, e.as_of]);
        }
        words
    }
}

impl Value {
    /// The state it holds; none where nothing is stated, or its words are those of no state.
    pub fn state(&self) -> Option<State> {
        let (&[serial, as_of, unit, room, take, give, drop], entries) = self.0.split_first_chunk::<HEAD>()?;
        let [take, give, drop] = [take, give, drop].map(f32::from_bits);
        let (entries, []) = entries.as_chunks::<ENTRY>() else { return None };
        let entry = |&[x, y, z, u, v, w, info, priority, mark, as_of]: &[u32; ENTRY]| {
            let mark = Mark::ALL.into_iter().find(|m| *m as u32 == mark)?;
            let [lo, hi] = [[x, y, z], [u, v, w]].map(|c| c.map(|c| c as i32));
            Some(Entry { lo, hi, info, priority: f32::from_bits(priority), mark, as_of })
        };
        let entries = entries.iter().map(entry).collect::<Option<Vec<Entry>>>()?;
        Some(State { serial, as_of, hints: Hints { unit, room, take, give, drop }, entries })
    }
}

/// The state whose stored form is `words` (scalar code built together pushes them as items).
#[inline]
pub fn collect(words: Vec<u32>) -> Value {
    Value(words.into())
}

/// The check that a value is a state, or states nothing.
const STATED: mr_core::DataCheck = mr_core::DataCheck::of::<Value>("stated", |_, words| {
    (!words.is_empty() && Value(words.into()).state().is_none()).then(|| format!("its {} words are those of no state", words.len()))
});

/// A port carrying the states of one maker: of those made since a reader's last run it takes the
/// newest alone.
pub fn port(role: impl Role) -> Port {
    const FIELDS: &[Field] = &[Field { name: "word", word: 0, number: Number::U32 }];
    let up = |v: &mr_core::Value| v.downcast_ref::<Value>().expect("a state").0.to_vec();
    let down = |words: &[u32], _: Option<mr_core::Value>, _: PartBits| Box::new(Value(words.into())) as mr_core::Value;
    Port::of::<Value>(role.name()).modes(mr_core::asking::Modes::SYNCHRONOUS.or_other()).nothing_back()
        .category(Category::new("world state", "What one side of a world's edge wants, holds or cannot give, box by box."))
        .code("scalar", concat!(module_path!(), "::{collect}"))
        .stored(Stored { fields: FIELDS, shared: Some("u32"), checks: Some(&[STATED]), ..Stored::new(1, up, down) })
        .changes(newest)
        .together(together)
        .asked_lacking(lacking)
}

/// What a state says of one cell, as a probe stores it: the same however its boxes are cut and
/// in whatever order they come.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub cell: [i32; 3],
    /// The marks of the entries whose box holds the cell: bit `m` for the mark of number `m`.
    pub marks: u32,
    /// The highest priority among those entries; 0 with none.
    pub priority: f32,
    /// The state's own `as_of`; 0 where nothing is stated.
    pub as_of: u32,
    /// The state's own `serial`, by which the other side answers it ([`State::as_of`]), so a wrong
    /// one is answered as another state; 0 where nothing is stated.
    pub serial: u32,
}

impl Sample {
    /// What `state` says of each of `cells`: its entries gone over once, a small box asking for its own
    /// cells, another each cell asked, so a state of very many boxes is sampled as fast as it is read.
    pub fn of(state: Option<&State>, cells: &[[i32; 3]]) -> Vec<Sample> {
        let (as_of, serial) = state.map_or((0, 0), |s| (s.as_of, s.serial));
        let mut all: Vec<Sample> = cells.iter().map(|&cell| Sample { cell, as_of, serial, ..Sample::default() }).collect();
        let mut at: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
        cells.iter().enumerate().for_each(|(k, &cell)| at.entry(cell).or_default().push(k));
        for e in state.iter().flat_map(|s| &s.entries) {
            let mut say = |k: usize| {
                let s = &mut all[k];
                s.priority = if s.marks == 0 { e.priority } else { s.priority.max(e.priority) };
                s.marks |= 1 << e.mark as u32;
            };
            let held: i64 = (0..3).map(|a| (i64::from(e.hi[a]) - i64::from(e.lo[a])).clamp(0, 1 << 20)).product();
            if held < cells.len() as i64 {
                let [x, y, z] = [0, 1, 2].map(|a| e.lo[a]..e.hi[a]);
                let own = z.flat_map(|z| y.clone().flat_map({ let x = x.clone(); move |y| x.clone().map(move |x| [x, y, z]) }));
                own.filter_map(|cell| at.get(&cell)).flatten().for_each(|&k| say(k));
            } else {
                (0..cells.len()).filter(|&k| e.holds(cells[k])).for_each(say);
            }
        }
        all
    }
}

const SAMPLE_WGSL: &str = "struct StateSample { cx: i32, cy: i32, cz: i32, marks: u32, priority: f32, as_of: u32, serial: u32 }\n";

impl Element for Sample {
    const CATEGORY: Category = Category::new("state samples", "A cell of a world and what a state says of it.");
    const WORDS: usize = 7;
    const FIELDS: &'static [Field] = &[
        Field { name: "cx", word: 0, number: Number::I32 },
        Field { name: "cy", word: 1, number: Number::I32 },
        Field { name: "cz", word: 2, number: Number::I32 },
        Field { name: "marks", word: 3, number: Number::U32 },
        Field { name: "priority", word: 4, number: Number::F32 },
        Field { name: "as_of", word: 5, number: Number::U32 },
        Field { name: "serial", word: 6, number: Number::U32 },
    ];
    const TYPES: &'static [ApiType] = &[ApiType { api: "wgsl", name: "StateSample", decls: SAMPLE_WGSL }];
    #[inline]
    fn write(&self, out: &mut Vec<u32>) {
        out.extend(self.cell.map(|c| c as u32));
        out.extend([self.marks, self.priority.to_bits(), self.as_of, self.serial]);
    }
    #[inline]
    fn read(w: &[u32]) -> Self {
        let cell = [w[0], w[1], w[2]].map(|c| c as i32);
        Sample { cell, marks: w[3], priority: f32::from_bits(w[4]), as_of: w[5], serial: w[6] }
    }
    /// Another cell asked, other marks (the priorities then say nothing), the priority in rounding
    /// steps, another value it was made from, another number of its own.
    const MEASURE: Option<fn(&Self, &Self) -> Vec<Difference>> = Some(|a, b| {
        let kinds = [("wrong place", a.cell != b.cell), ("wrong marks", a.marks != b.marks), ("wrong as_of", a.as_of != b.as_of), ("wrong serial", a.serial != b.serial)];
        let mut all: Vec<_> = kinds.into_iter().filter(|k| k.1).map(|(kind, _)| Difference { kind, steps: None }).collect();
        if a.marks == b.marks && a.priority != b.priority {
            all.push(Difference { kind: "priority", steps: Some(math::rounding_steps(a.priority, b.priority)) });
        }
        all
    });
}

/// States of one maker as one, in the order it made them: the last. A value stating nothing stands
/// in place of none.
fn newest(values: &[&[u32]], into: &mut Vec<u32>) {
    into.extend(values.iter().rfind(|v| !v.is_empty()).copied().unwrap_or_default());
}

/// The newest states of several makers, one each, as the state of one: what any of them wants is
/// wanted. Of entries of one box and mark the highest priority stands, and all the information any
/// of them names. A box is held, or let go, only where every maker says so of it; one some hold is
/// wanted, so those lacking it are given it and those holding it go on having its changes. It was made from
/// the oldest value any of them had; its serial is the sum of theirs, another whenever one of them
/// says another while they are the same makers; a hint is kept where all state the same. Nothing
/// while one of them states nothing.
fn together(values: &[&[u32]], into: &mut Vec<u32>) {
    let states: Option<Vec<State>> = values.iter().map(|v| Value((*v).into()).state()).collect();
    let Some(states) = states.filter(|s| !s.is_empty()) else { return };
    let mut entries: Vec<Entry> = vec![];
    for e in states.iter().flat_map(|s| &s.entries) {
        let mut e = *e;
        let of_all = matches!(e.mark, Mark::Held | Mark::LetGo);
        if of_all && !states.iter().all(|s| s.entries.iter().any(|o| o.mark == e.mark && o.covers(&e))) {
            if e.mark == Mark::LetGo {
                continue;
            }
            e.mark = Mark::Wanted;
        }
        match entries.iter_mut().find(|o| (o.lo, o.hi, o.mark) == (e.lo, e.hi, e.mark)) {
            Some(o) => {
                // None named is all of it.
                o.info = if o.info == 0 || e.info == 0 { 0 } else { o.info | e.info };
                (o.priority, o.as_of) = (o.priority.max(e.priority), o.as_of.min(e.as_of));
            }
            None => entries.push(e),
        }
    }
    let words = |of: fn(&Hints) -> u32| alike(states.iter().map(|s| of(&s.hints)));
    let costs = |of: fn(&Hints) -> f32| alike(states.iter().map(|s| of(&s.hints)));
    let one = State {
        serial: states.iter().fold(0, |sum, s| sum.wrapping_add(s.serial)),
        as_of: states.iter().map(|s| s.as_of).min().unwrap_or(0),
        hints: Hints { unit: words(|h| h.unit), room: words(|h| h.room), take: costs(|h| h.take), give: costs(|h| h.give), drop: costs(|h| h.drop) },
        entries,
    };
    into.extend_from_slice(&one.value().0);
}

/// What the state `asked` would ask, its maker holding nothing of what it says it holds: that is
/// given again whole, however many pieces it was given in ([`Mark::Again`]); what is wanted, in
/// pieces still.
fn lacking(asked: &[u32]) -> Vec<u32> {
    let Some(mut state) = Value(asked.into()).state() else { return asked.to_vec() };
    state.entries.iter_mut().filter(|e| e.mark == Mark::Held).for_each(|e| e.mark = Mark::Again);
    state.words()
}

/// The one value all of `values` are, or none stated (0).
fn alike<T: Copy + PartialEq + Default>(mut values: impl Iterator<Item = T>) -> T {
    let first = values.next().unwrap_or_default();
    if values.all(|v| v == first) { first } else { T::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wanting(serial: u32, x: i32) -> State {
        let entry = |mark| Entry { lo: [x, -7, 0], hi: [x + 3, 4, 1], info: 5, priority: 0.5, mark, as_of: 2 };
        let hints = Hints { unit: 4, room: 640, take: 0.25, give: 0.0, drop: 1.5 };
        State { serial, as_of: serial / 2, hints, entries: Mark::ALL.map(entry).to_vec() }
    }

    fn joined(values: &[&Value]) -> Value {
        let words: Vec<&[u32]> = values.iter().map(|v| &*v.0).collect();
        let mut into = vec![];
        port(mr_core::PortRole::UNNAMED).changes.expect("a type of changes")(&words, &mut into);
        Value(into.into())
    }

    /// Of any number of one maker's states waiting, however grouped, the last made is left whole
    /// and nothing of an older one, also where the maker began again in between and counts from
    /// less; a value stating nothing takes the place of none.
    #[test]
    fn the_newest_state_of_a_maker_replaces_its_older_ones() {
        let (first, second, none) = (wanting(8, 1).value(), wanting(9, -40).value(), Value::default());
        let third = State { entries: vec![], ..wanting(10, 0) }.value();
        assert_eq!(joined(&[&first, &second]), second);
        assert_eq!(joined(&[&second, &first]), first, "begun again, it counts from less");
        assert_eq!(joined(&[&first, &second, &third]), third);
        assert_eq!(joined(&[&joined(&[&first, &second]), &third]), third);
        assert_eq!(joined(&[&first, &joined(&[&second, &third])]), third);
        assert_eq!(joined(&[&none, &first, &none]), first);
        assert_eq!(joined(&[&none, &none]), none);
    }

    /// The states of several makers as one want what any of them wants, a box wanted twice once, at
    /// the higher priority and with all the information either names; a box one lets go stays while
    /// another does not let it go; the oldest value any had is the one it was made from, and it is
    /// newer whenever one of them is. While one of them states nothing, so does it.
    #[test]
    fn the_states_of_several_makers_are_one() {
        let entry = |x: i32, mark, info, priority| Entry { lo: [x, 0, 0], hi: [x + 3, 5, 7], info, priority, mark, as_of: 2 };
        let state = |serial, as_of, entries: &[Entry]| State { serial, as_of, hints: Hints { unit: 4, room: serial, ..Hints::default() }, entries: entries.to_vec() };
        let one = |states: &[&State]| {
            let words: Vec<Value> = states.iter().map(|s| s.value()).collect();
            let mut into = vec![];
            port(mr_core::PortRole::UNNAMED).together.expect("stated")(&words.iter().map(|v| &v.0[..]).collect::<Vec<_>>(), &mut into);
            Value(into.into()).state()
        };
        let (wanted, gone) = (Mark::Wanted, Mark::LetGo);
        let a = state(3, 9, &[entry(0, wanted, 1, 0.5), entry(1, wanted, 1, 0.1), entry(8, gone, 0, 0.0), entry(9, gone, 0, 0.0)]);
        let b = state(5, 7, &[entry(0, wanted, 4, 0.2), entry(1, wanted, 0, 0.3), entry(8, gone, 0, 0.0)]);
        let both = one(&[&a, &b]).expect("a state");
        assert_eq!(both.entries, [entry(0, wanted, 5, 0.5), entry(1, wanted, 0, 0.3), entry(8, gone, 0, 0.0)]);
        assert_eq!((both.serial, both.as_of), (8, 7));
        assert_eq!(both.hints, Hints { unit: 4, ..Hints::default() }, "a hint they differ in is none");
        let mut into = vec![];
        together(&[&a.value().0, &[]], &mut into);
        assert_eq!(into, Vec::<u32>::new());
    }

    /// What a storage answers names each box wanted as given, as of what the asker had taken in, and
    /// where its next cells lie; of a box not given, where its first do; nothing asked, nothing.
    #[test]
    fn what_is_wanted_is_answered_as_given() {
        let state = wanting(9, 4);
        let next = ([8, 0, -8], [16, 8, 0]);
        let given = Entry { mark: Mark::Given, as_of: 4, ..state.entries[0] };
        let held = Entry { lo: next.0, hi: next.1, info: 0, priority: 0.0, mark: Mark::Held, as_of: 4 };
        let said = State { serial: 9, as_of: 4, hints: Hints::default(), entries: vec![given, held] };
        assert_eq!(answered(Some(&state.value()), &[None], Some(next)).state(), Some(said.clone()));
        let left = State { entries: vec![held], ..said };
        assert_eq!(answered(Some(&state.value()), &[Some(next)], None).state(), Some(left), "not given");
        assert_eq!(answered(None, &[], None).state(), Some(State::default()));
    }

    /// Of a box one maker holds and another does not, the one lacking it is given it and the one
    /// holding it goes on having its changes: it is wanted. One both hold stays held.
    #[test]
    fn a_box_held_by_some_is_wanted() {
        let entry = |x: i32, mark| Entry { lo: [x, 0, 0], hi: [x + 3, 5, 7], info: 0, priority: 0.0, mark, as_of: 2 };
        let state = |entries: &[Entry]| State { serial: 1, as_of: 2, entries: entries.to_vec(), ..State::default() }.words();
        let mut into = vec![];
        together(&[&state(&[entry(0, Mark::Held), entry(9, Mark::Held)]), &state(&[entry(0, Mark::Held)])], &mut into);
        assert_eq!(collect(into).state().expect("a state").entries, [entry(0, Mark::Held), entry(9, Mark::Wanted)]);
    }

    /// Boxes cut otherwise, listed in another order, say the same of every cell; a cell of two boxes has
    /// both marks and the higher priority, and one of none has none.
    #[test]
    fn a_sample_does_not_tell_how_boxes_are_cut() {
        let entry = |lo: i32, hi: i32, mark, priority| Entry { lo: [lo, 0, 0], hi: [hi, 2, 2], info: 0, priority, mark, as_of: 3 };
        let state = |entries: &[Entry]| State { serial: 1, as_of: 3, entries: entries.to_vec(), ..State::default() };
        let whole = state(&[entry(0, 6, Mark::Seen, 0.5), entry(5, 8, Mark::Given, 0.25)]);
        let cut = state(&[entry(5, 8, Mark::Given, 0.25), entry(2, 6, Mark::Seen, 0.5), entry(0, 2, Mark::Seen, 0.5)]);
        // Asked of few cells each is held to every box; of many, a box asks for its own.
        for cells in [vec![[5, 1, 0], [8, 1, 0]], (-20..20).map(|x| [x, 1, 0]).chain([[5, 1, 0]]).collect()] {
            let of = |s: &State| Sample::of(Some(s), &cells);
            assert_eq!(of(&whole), of(&cut));
            let two = Sample { cell: [5, 1, 0], marks: 1 << 3 | 1 << 4, priority: 0.5, as_of: 3, serial: 1 };
            assert!(of(&whole).iter().filter(|s| s.cell == two.cell).all(|s| *s == two));
            assert!(of(&whole).contains(&Sample { cell: [8, 1, 0], as_of: 3, serial: 1, ..Sample::default() }));
        }
        assert_eq!(Sample::of(None, &[[0; 3]]), [Sample::default()]);
    }

    /// A state is the same read back from what crosses, every mark and every sign of a coordinate;
    /// words cut short, or of no mark there is, are none.
    #[test]
    fn a_state_crosses_whole() {
        let state = wanting(3, -5);
        let stored = port(mr_core::PortRole::UNNAMED).stored.unwrap();
        let words = (stored.upload)(&(Box::new(state.value()) as mr_core::Value));
        assert_eq!(words.len(), HEAD + ENTRY * state.entries.len());
        let back = |words: &[u32]| (stored.download)(words, None, 0).downcast_ref::<Value>().unwrap().state();
        assert_eq!(back(&words), Some(state));
        assert_eq!((back(&[]), back(&words[..words.len() - 1])), (None, None));
        let mut other = words;
        other[HEAD + 8] = 0;
        assert_eq!(back(&other), None);
    }
}
