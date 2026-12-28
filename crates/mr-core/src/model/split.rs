//! How values of a type divide into pieces and join back, as the type states it ([`Split`]) and its
//! ports carry it ([`Splitting`]): what each means stands in [`crate::split`].
use std::any::TypeId;
use std::marker::PhantomData;
use std::ops::Range;
use std::sync::Arc;

use crate::{DynInstance, Field, Io, Node, Port, Stored, Value};

/// How far a piece of a value reads into its neighbours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Across {
    /// Not at all: no query crosses pieces, so none has to be answered by another. A reader
    /// reading at any index is refused.
    Never,
    /// Any distance: the piece holding an index answers for it, and where that is another
    /// member's the reader reads it there, in the memory the members share.
    Anywhere,
}

/// Cells of a grid, counted row by row, or items of a set, counted in order: the runs of
/// consecutive ones, ascending and apart. What a share of a value holds, and what a call covers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cells(Vec<Range<u32>>);

impl Cells {
    /// The cells of `runs`, given in ascending order, none meeting a cell twice.
    pub fn new(runs: impl IntoIterator<Item = Range<u32>>) -> Cells {
        let mut all: Vec<Range<u32>> = vec![];
        for run in runs.into_iter().filter(|r| !r.is_empty()) {
            match all.last_mut() {
                Some(last) if last.end == run.start => last.end = run.end,
                last => {
                    assert!(last.is_none_or(|l| l.end < run.start), "runs of cells not in ascending order: {run:?} after {all:?}");
                    all.push(run);
                }
            }
        }
        Cells(all)
    }
    /// All of a grid of `extent`.
    pub fn whole([w, h]: [u32; 2]) -> Cells {
        Cells::from(0..w * h)
    }
    /// The cells of a grid of `extent` in `members` shares, each one run, as equal as whole cells
    /// are.
    pub fn even([w, h]: [u32; 2], members: usize) -> Vec<Cells> {
        let at = |k: usize| (w as usize * h as usize * k / members) as u32;
        (0..members).map(|k| Cells::from(at(k)..at(k + 1))).collect()
    }
    /// How many.
    pub fn len(&self) -> usize {
        self.0.iter().map(ExactSizeIterator::len).sum()
    }
    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Their runs, ascending, no two touching.
    pub fn runs(&self) -> &[Range<u32>] {
        &self.0
    }
    /// Their runs in a grid `width` wide, cut where its rows end: each a row and the columns of it.
    pub fn spans(&self, width: u32) -> impl Iterator<Item = (u32, Range<u32>)> + use<> {
        self.0.clone().into_iter().flat_map(move |run| {
            (run.start / width..=(run.end - 1) / width).map(move |y| (y, run.start.max(y * width) - y * width..(run.end - y * width).min(width)))
        })
    }
    /// The elements of `all` lying at them, `each` to a cell: one slice per run.
    pub fn of<'a, T>(&'a self, all: &'a [T], each: usize) -> impl Iterator<Item = &'a [T]> {
        self.0.iter().map(move |r| &all[r.start as usize * each..r.end as usize * each])
    }
}

impl From<Range<u32>> for Cells {
    /// One run.
    fn from(run: Range<u32>) -> Cells {
        Cells::new(std::iter::once(run))
    }
}

/// The elements of `pieces` in the order of the cells they lie at, `each` to a cell: those of the
/// value split, where the pieces hold together every cell of it once ([`Split::join`]).
pub fn joined<T>(pieces: Vec<(Cells, Vec<T>)>, each: usize) -> Vec<T> {
    let mut runs: Vec<(Range<u32>, usize)> = vec![];
    let mut all = Vec::with_capacity(pieces.iter().map(|p| p.1.len()).sum());
    let mut rest: Vec<std::vec::IntoIter<T>> = vec![];
    for (k, (cells, elements)) in pieces.into_iter().enumerate() {
        assert_eq!(elements.len(), cells.len() * each, "a piece holds one value per cell of its share");
        runs.extend(cells.0.into_iter().map(|r| (r, k)));
        rest.push(elements.into_iter());
    }
    runs.sort_unstable_by_key(|r| r.0.start);
    for (run, k) in runs {
        match run.len() * each {
            // The last of its piece, moved at once.
            n if n == rest[k].len() => all.extend(std::mem::take(&mut rest[k])),
            n => all.extend(rest[k].by_ref().take(n)),
        }
    }
    all
}

/// How values of a type divide into pieces and join back, stated once by the type.
pub trait Split: 'static {
    /// Its name, by which a pipeline chooses it among those of the type.
    const NAME: &'static str;
    /// The value an edge of the type carries.
    type Value: Clone + Send + Sync + 'static;
    /// A piece of one, the split type: `Self::Value` where a piece is a value of the type
    /// itself.
    type Piece: Send + Sync + 'static;
    /// How far a piece reads into its neighbours.
    const REACH: Across;
    /// The number of elements of `v`.
    fn count(v: &Self::Value) -> usize;
    /// The cells of each of `members` pieces of a value over a grid of `extent` (a set of n items:
    /// `[n, 1]`), together every cell once: as equal as whole cells are, each one run, unless the
    /// type says otherwise.
    fn shares(extent: [u32; 2], members: usize) -> Vec<Cells> {
        Cells::even(extent, members)
    }
    /// The elements of `v` at `cells`, in their order, as a value of its own.
    fn piece(v: &Self::Value, cells: &Cells) -> Self::Piece;
    /// The value whose pieces are `pieces`, each with the cells it holds, together every cell once:
    /// of any division, not only those [`Split::shares`] gives; `reuse` as [`Stored::download`]
    /// takes it.
    fn join(pieces: Vec<(Cells, Self::Piece)>, reuse: Option<Self::Value>) -> Self::Value;
}

/// A join a pipeline states in place of the one a bundle carries ([`joining`]).
pub trait Joins: 'static {
    /// The split type it takes.
    type Piece: Send + Sync + 'static;
    /// The value it gives.
    type Whole: Send + Sync + 'static;
    /// The value whose pieces are `pieces`, in the members' order; `reuse` as [`Split::join`] takes
    /// it.
    fn join(pieces: Vec<Self::Piece>, reuse: Option<Self::Whole>) -> Self::Whole;
}

/// A join a pipeline states, over values whose type is not known: what it takes and gives.
#[derive(Clone)]
pub(crate) struct Rejoin {
    pub(crate) piece: (TypeId, &'static str),
    pub(crate) whole: (TypeId, &'static str),
    join: Arc<dyn Fn(Vec<Value>, Option<Value>) -> Value + Send + Sync>,
}

/// The node of a joining section joining by `J` in place of the join a bundle carries: a node
/// instance of it, bound to a bundle of `J::Piece` whose split gives `J::Whole`, is that bundle's
/// `join` ([`crate::split::typed`]); bound otherwise, it is refused saying what it takes and gives.
pub fn joining<J: Joins>() -> Node {
    let rejoin = Rejoin {
        piece: (TypeId::of::<J::Piece>(), std::any::type_name::<J::Piece>()),
        whole: (TypeId::of::<J::Whole>(), std::any::type_name::<J::Whole>()),
        join: Arc::new(|pieces: Vec<Value>, reuse: Option<Value>| {
            let taken = |v: Value| *v.downcast::<J::Piece>().expect("a piece of the type joined");
            let reuse = reuse.map(|v| *v.downcast::<J::Whole>().expect("a value of the type joined"));
            Box::new(J::join(pieces.into_iter().map(taken).collect(), reuse)) as Value
        }),
    };
    let marked = Splitting {
        name: "stated by the pipeline",
        reach: Across::Never,
        by: Arc::new(Unsplit),
        identity: Identity::Own(TypeId::of::<Unsplit>()),
        pieces: Some(rejoin.piece),
        rejoin: Some(rejoin),
    };
    let mut c = Node { doc: "Joins pieces as the pipeline states, in place of the join they carry.", ..Node::new(crate::instance_maker(|_| Box::new(Unsplit))) };
    c.inputs = vec![Port { splittings: vec![marked], ..Port::of::<J::Piece>(PIECES) }];
    c.outputs = vec![Port::of::<J::Whole>(WHOLE)];
    c
}

/// What a joining section of a pipeline's own is before it is made for the bundle bound to it
/// ([`crate::split::typed`]): nothing runs it.
struct Unsplit;

impl DynInstance for Unsplit {
    fn call(&mut self, _: usize, _: &mut Io) {
        unreachable!("a joining section is made for what is bound to it before it runs")
    }
}

impl Divides for Unsplit {
    fn count(&self, _: &Value) -> usize {
        unreachable!("a joining section's own statement only joins")
    }
    fn shares(&self, _: [u32; 2], _: usize) -> Vec<Cells> {
        unreachable!("a joining section's own statement only joins")
    }
    fn piece(&self, _: &Value, _: &Cells) -> Value {
        unreachable!("a joining section's own statement only joins")
    }
    fn join(&self, _: Vec<(Cells, Value)>, _: Option<Value>) -> Value {
        unreachable!("a joining section's own statement joins by its pipeline's join")
    }
    fn same(&self, _: &Value) -> Value {
        unreachable!("a joining section's own statement only joins")
    }
}

/// The name of the split a type's stored form gives ([`Port::splits_as_stored`]): each piece one run
/// of elements.
const AS_STORED: &str = "runs";

/// A split of a type as its ports carry it: its own [`Split`] ([`Port::splits`]), or its stored form
/// with a reach ([`Port::splits_as_stored`]).
#[derive(Clone)]
pub struct Splitting {
    pub(crate) name: &'static str,
    /// How far a piece reads into its neighbours.
    pub reach: Across,
    by: Arc<dyn Divides>,
    identity: Identity,
    /// The split type, where it is another than the type split.
    pub(crate) pieces: Option<(TypeId, &'static str)>,
    /// The join a pipeline states in its place.
    pub(crate) rejoin: Option<Rejoin>,
}

/// Which split a [`Splitting`] is: what tells two stated of one type apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Identity {
    /// The type's own [`Split`], by its Rust type.
    Own(TypeId),
    /// By the type's stored form, as far as it says what it is (its functions tell nothing), and
    /// how far a piece reads.
    Stored { words: usize, held: crate::PartBits, fields: &'static [Field], reach: Across },
}

impl std::fmt::Debug for Splitting {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("Splitting").field("name", &self.name).field("reach", &self.reach).finish_non_exhaustive()
    }
}

impl Splitting {
    /// The split `S`.
    pub fn of<S: Split>() -> Splitting {
        let own = TypeId::of::<S::Piece>() == TypeId::of::<S::Value>();
        let pieces = (!own).then(|| (TypeId::of::<S::Piece>(), std::any::type_name::<S::Piece>()));
        Splitting { name: S::NAME, reach: S::REACH, by: Arc::new(Own::<S>(PhantomData)), identity: Identity::Own(TypeId::of::<S>()), pieces, rejoin: None }
    }
    /// The split every stored form gives, for a type whose elements stand each alone: whole
    /// elements, their words one after the other.
    pub(crate) fn as_stored(stored: Stored, reach: Across) -> Splitting {
        let identity = Identity::Stored { words: stored.words, held: stored.held, fields: stored.fields, reach };
        Splitting { name: AS_STORED, reach, by: Arc::new(stored), identity, pieces: None, rejoin: None }
    }
    /// Its name among those its type states ([`Split::NAME`]).
    pub fn name(&self) -> &'static str {
        self.name
    }
    /// Whether a piece is a value of the type split, not of a split type of its own.
    pub fn is_own(&self) -> bool {
        self.pieces.is_none()
    }
    /// Whether it states only a pipeline's join in place of one ([`joining`]): no split.
    pub fn is_rejoin(&self) -> bool {
        self.rejoin.is_some()
    }
    /// Which split it is.
    pub(crate) fn identity(&self) -> Identity {
        self.identity
    }
    /// The split type, where it is another than the type split.
    pub fn piece_type(&self) -> Option<TypeId> {
        self.pieces.map(|p| p.0)
    }
    /// This split, joined by `rejoin` in place of its own join.
    pub(crate) fn rejoined(&self, rejoin: Rejoin) -> Splitting {
        Splitting { rejoin: Some(rejoin), ..self.clone() }
    }
    /// [`Split::count`].
    pub fn count(&self, v: &Value) -> usize {
        self.by.count(v)
    }
    /// [`Split::shares`]; or why they are none: not one per member, or a cell in no share or in
    /// two.
    pub fn shares(&self, extent: [u32; 2], members: usize) -> Result<Vec<Cells>, String> {
        let shares = self.by.shares(extent, members);
        let ([w, h], given) = (extent, shares.len());
        let of = |why: String| Err(format!("its type divides {w} by {h} cells among {members} members wrong: {why}"));
        if given != members {
            return of(format!("{given} shares"));
        }
        let mut runs: Vec<&Range<u32>> = shares.iter().flat_map(Cells::runs).collect();
        runs.sort_unstable_by_key(|r| r.start);
        let mut next = 0;
        for run in runs {
            if run.start != next {
                return of(format!("cell {} is in {}", run.start.min(next), if run.start < next { "two shares" } else { "none" }));
            }
            next = run.end;
        }
        match next == w * h {
            true => Ok(shares),
            false => of(format!("its shares end at cell {next}")),
        }
    }
    /// [`Split::piece`].
    pub fn piece(&self, v: &Value, cells: &Cells) -> Value {
        self.by.piece(v, cells)
    }
    /// [`Split::join`], or the join a pipeline states in its place ([`Joins`]).
    pub fn join(&self, pieces: Vec<(Cells, Value)>, reuse: Option<Value>) -> Value {
        match &self.rejoin {
            Some(r) => (r.join)(pieces.into_iter().map(|p| p.1).collect(), reuse),
            None => self.by.join(pieces, reuse),
        }
    }
    /// The value itself, handed on (through its words where only its stored form is known).
    pub fn same(&self, v: &Value) -> Value {
        self.by.same(v)
    }
}

/// What a [`Splitting`] does, over values whose type is not known.
trait Divides: Send + Sync {
    fn count(&self, v: &Value) -> usize;
    fn shares(&self, extent: [u32; 2], members: usize) -> Vec<Cells>;
    fn piece(&self, v: &Value, cells: &Cells) -> Value;
    fn join(&self, pieces: Vec<(Cells, Value)>, reuse: Option<Value>) -> Value;
    fn same(&self, v: &Value) -> Value;
}

/// As the type's own [`Split`] says.
struct Own<S>(PhantomData<fn() -> S>);

impl<S: Split> Own<S> {
    fn held(v: &Value) -> &S::Value {
        v.downcast_ref().expect("a value of the type split")
    }
    fn taken(v: Value) -> S::Value {
        *v.downcast().expect("a value of the type split")
    }
    fn piece_taken(v: Value) -> S::Piece {
        *v.downcast().expect("a piece of the type split")
    }
}

impl<S: Split> Divides for Own<S> {
    fn count(&self, v: &Value) -> usize {
        S::count(Self::held(v))
    }
    fn shares(&self, extent: [u32; 2], members: usize) -> Vec<Cells> {
        S::shares(extent, members)
    }
    fn piece(&self, v: &Value, cells: &Cells) -> Value {
        Box::new(S::piece(Self::held(v), cells))
    }
    fn join(&self, pieces: Vec<(Cells, Value)>, reuse: Option<Value>) -> Value {
        let pieces = pieces.into_iter().map(|(cells, p)| (cells, Self::piece_taken(p)));
        Box::new(S::join(pieces.collect(), reuse.map(Self::taken)))
    }
    fn same(&self, v: &Value) -> Value {
        Box::new(Self::held(v).clone())
    }
}

/// As the words of the elements lie.
impl Divides for Stored {
    fn count(&self, v: &Value) -> usize {
        (self.upload)(v).len() / self.words
    }
    fn shares(&self, extent: [u32; 2], members: usize) -> Vec<Cells> {
        Cells::even(extent, members)
    }
    fn piece(&self, v: &Value, cells: &Cells) -> Value {
        let words = (self.upload)(v);
        (self.download)(&cells.of(&words, self.words).collect::<Vec<_>>().concat(), None, self.held)
    }
    fn join(&self, pieces: Vec<(Cells, Value)>, reuse: Option<Value>) -> Value {
        let pieces = pieces.into_iter().map(|(cells, p)| (cells, (self.upload)(&p)));
        (self.download)(&joined(pieces.collect(), self.words), reuse, self.held)
    }
    fn same(&self, v: &Value) -> Value {
        (self.download)(&(self.upload)(v), None, self.held)
    }
}

/// The two ports: a value, and it in pieces.
pub(crate) const WHOLE: &str = "whole";

pub(crate) const PIECES: &str = "pieces";

#[cfg(test)]
mod tests {
    use super::{Cells, joined};

    #[test]
    fn runs_touching_are_one_and_are_cut_where_rows_end() {
        let cells = Cells::new([1..1, 2..4, 4..9, 11..12]);
        assert_eq!((cells.runs(), cells.len()), (&[2..9, 11..12][..], 8));
        assert_eq!(cells.spans(4).collect::<Vec<_>>(), [(0, 2..4), (1, 0..4), (2, 0..1), (2, 3..4)]);
        assert!(std::panic::catch_unwind(|| Cells::new([2..4, 3..5])).is_err(), "a cell twice");
        assert_eq!(Cells::even([5, 1], 7).iter().map(Cells::len).sum::<usize>(), 5);
    }

    #[test]
    fn pieces_join_where_their_cells_lie() {
        let all: Vec<u32> = (0..12).collect();
        let shares = [Cells::new([3..4, 5..6]), Cells::new([]), Cells::new([0..3, 4..5])];
        let pieces = shares.map(|c| (c.clone(), c.of(&all, 2).collect::<Vec<_>>().concat()));
        assert_eq!(joined(pieces.to_vec(), 2), all);
    }
}
