//! A list of one element: a set or sequence of items, any number of them. An edge type that is
//! one states its element ([`Element`]: words, fields, code and category) and what is its own;
//! what every such type does alike is written here once, for any element.
use std::sync::Arc;

use mr_core::{Across, Cells, DataCheck, Element, Port, Role, Stored, measure_of};

/// What an edge carrying a list of `T` carries.
pub type Value<T> = Arc<Vec<T>>;

/// A port carrying a list of `T`, of the element's category and generators; stored, one element
/// per item. Each element stands alone, saying nothing of another, so a list divides into runs of
/// whole elements by its stored form; a piece reads any distance into its neighbours. A type whose
/// lists native code built together reads or writes adds [`CODE`] under that API.
pub fn port<T: Element>(role: impl Role) -> Port {
    Port::of::<Value<T>>(role.name()).modes(mr_core::asking::Modes::SYNCHRONOUS.or_other()).nothing_back()
        .category(T::CATEGORY)
        .stored(stored::<T>())
        .splits_as_stored(Across::Anywhere)
        .generators(T::GENERATORS)
}

/// The check that a list of `T` holds an item. An empty one is well formed: a reader for whom it
/// lacks something names the check itself ([`mr_core::Port::goes_on`]).
pub const fn any<T: Element>() -> DataCheck {
    DataCheck::of::<Value<T>>("any", |_, words| words.is_empty().then(|| "it holds nothing".into()))
}

/// What native code built together calls: it reads a list with [`at`], [`len`] and, item by
/// item, [`items`] and writes it with [`collect`].
pub const CODE: &str = concat!(module_path!(), "::{at, len, items, collect}");

/// A list as the function run over its items asks it: the items the call is given and which of the
/// whole list's those are.
pub struct List<'a, T> {
    items: &'a [T],
    given: Cells,
    count: usize,
}

impl<T: Copy + Sync> crate::formed::Items<T> for List<'_, T> {
    #[inline]
    fn count(&self) -> usize {
        self.count
    }
    fn given(&self) -> Cells {
        self.given.clone()
    }
    #[inline]
    fn own(self) -> impl Fn(usize) -> T + Sync {
        let List { items, given, count } = self;
        let whole = items.len() == count;
        move |i| match whole {
            true => items[i],
            false => {
                // A piece: its runs' items one after the other.
                let mut before = 0;
                let run = given.runs().iter().find(|run| {
                    let within = run.contains(&(i as u32));
                    before += if within { i - run.start as usize } else { run.len() };
                    within
                });
                assert!(run.is_some(), "item {i} is none of those the call is given");
                items[before]
            }
        }
    }
}

impl<T: Copy + Send + Sync + 'static> crate::formed::Taken for Value<T> {
    type As<'a> = List<'a, T>;
    fn taken<'a>(io: &'a mr_core::Io, v: &'a Value<T>) -> List<'a, T> {
        let (given, count) = io.share_of(v.len());
        List { items: v, given, count: count as usize }
    }
}

/// The whole list, as the function run over its items asks it.
#[inline]
pub fn items<T>(v: &Value<T>) -> List<'_, T> {
    List { items: v, given: Cells::from(0..v.len() as u32), count: v.len() }
}

/// The stored form of a list of `T`.
pub fn stored<T: Element>() -> Stored {
    Stored {
        types: T::TYPES,
        shared: T::SHARED,
        measure: measure_of::<T>(),
        fields: T::FIELDS,
        checks: Some(T::CHECKS),
        ..Stored::new(T::WORDS, upload::<T>, download::<T>)
    }
}

/// The item at index `i`.
#[inline]
pub fn at<T>(v: &Value<T>, i: usize) -> &T {
    &v[i]
}

/// Its number of items.
#[inline]
pub fn len<T>(v: &Value<T>) -> usize {
    v.len()
}

/// The list of the items emitted, in order.
#[inline]
pub fn collect<T>(items: Vec<T>) -> Value<T> {
    Arc::new(items)
}

fn upload<T: Element>(v: &mr_core::Value) -> Vec<u32> {
    let list = v.downcast_ref::<Value<T>>().expect("a list of its type");
    let mut out = Vec::with_capacity(list.len() * T::WORDS);
    list.iter().for_each(|e| e.write(&mut out));
    out
}

fn download<T: Element>(words: &[u32], _: Option<mr_core::Value>, _: mr_core::PartBits) -> mr_core::Value {
    Box::new(collect(words.chunks_exact(T::WORDS).map(T::read).collect::<Vec<T>>()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formed::Items;

    /// Of a piece each item is asked by its index in the whole list, whichever runs the piece is of;
    /// one of another piece is none to give.
    #[test]
    fn an_item_of_a_piece_is_asked_by_its_index_in_the_whole() {
        let of = |runs: Vec<std::ops::Range<u32>>, items: &'static [u32]| List { items, given: Cells::new(runs), count: 9 };
        let whole: Vec<u32> = (0..9).map(|i| 10 * i).collect();
        let whole = Arc::new(whole);
        let piece = of(vec![1..3, 6..8], &[10, 20, 60, 70]);
        assert_eq!((piece.count(), piece.given().len()), (9, 4));
        let given = piece.given();
        let item = piece.own();
        let got: Vec<u32> = given.runs().iter().cloned().flatten().map(|i| item(i as usize)).collect();
        assert_eq!(got, [10, 20, 60, 70]);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| item(4))).is_err());
        let item = items(&whole).own();
        assert_eq!((0..9).map(item).collect::<Vec<_>>(), *whole);
    }
}
