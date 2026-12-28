//! What a function over items writes into: a sink for each output, whose type says how what lands
//! combines ([`Nearest`], [`Unique`], [`Combined`], [`Emitted`]). Each thread and each member of a
//! work group writes the items it is given into sinks of its own, and two sinks join into what one
//! over the items of both holds.
use super::*;

/// An index of a grid, by one number, its cells counted row by row, or by its column and row.
pub trait InGrid {
    /// It as one number in a grid of `extent`; none past the grid's end.
    fn within(self, extent: [u32; 2]) -> Option<usize>;
}

impl InGrid for u32 {
    #[inline]
    fn within(self, [w, h]: [u32; 2]) -> Option<usize> {
        ((self as usize) < w as usize * h as usize).then_some(self as usize)
    }
}

impl InGrid for [u32; 2] {
    #[inline]
    fn within(self, [w, h]: [u32; 2]) -> Option<usize> {
        let [x, y] = self;
        (x < w && y < h).then(|| y as usize * w as usize + x as usize)
    }
}

fn count([w, h]: [u32; 2]) -> usize {
    w as usize * h as usize
}

/// What won at an index of a nearest-wins scatter, higher winning: the key of its distance
/// ([`crate::nearest_key`]), then its item, the lower the higher. 0: nothing landed. Its low half
/// is 0 where its writer does not tell the item.
#[inline]
pub(crate) fn won(key: u32, item: u32) -> u64 {
    u64::from(key) << 32 | u64::from(u32::MAX - item)
}

/// `won` with the item not told, so that of equally near ones none goes before the other.
#[inline]
pub(crate) fn untold(won: u64) -> u64 {
    won >> 32 << 32
}

/// Whether `won` tells its item, or that nothing landed.
#[inline]
pub(crate) fn tells(won: u64) -> bool {
    won == 0 || won as u32 != 0
}

/// A sink of [`Combine::Nearest`]: at each index of a grid the value landing there at the smallest
/// distance, of equally near ones the lowest item's (of one item's the first), whichever sink each
/// was put into. An index nothing lands on holds the empty value.
#[derive(Clone, Debug)]
pub struct Nearest<E> {
    extent: [u32; 2],
    values: Vec<E>,
    /// Per index, [`won`].
    won: Vec<u64>,
    item: Option<u32>,
}

impl<E: Clone> Nearest<E> {
    /// Over a grid of `extent`, `empty` at every index.
    pub fn new(extent: [u32; 2], empty: E) -> Self {
        Nearest { extent, values: vec![empty; count(extent)], won: vec![0; count(extent)], item: None }
    }
}

impl<E> Nearest<E> {
    /// What is put from now on is item `item`'s, by its index in the whole set ([`Io::items`]) or
    /// grid ([`Io::indices`]).
    #[inline]
    pub fn of_item(&mut self, item: u32) {
        self.item = Some(item);
    }
    /// `value` lands on `index` at `distance` (one below 0 is as near as 0); past the grid's end,
    /// nowhere.
    #[inline]
    pub fn put(&mut self, index: impl InGrid, distance: f32, value: E) {
        debug_assert!(!distance.is_nan(), "a value landing at a distance that is no number");
        let item = self.item.expect("the item is said before what it puts");
        let Some(k) = index.within(self.extent) else { return };
        let won = won(crate::nearest_key(distance), item);
        if won > self.won[k] {
            (self.won[k], self.values[k]) = (won, value);
        }
    }
    /// Takes in what `other`, over the same grid, holds.
    pub fn join(&mut self, other: Self) {
        assert_eq!(self.extent, other.extent, "sinks joined are over one grid");
        for ((a, best), (b, won)) in self.values.iter_mut().zip(&mut self.won).zip(other.values.into_iter().zip(other.won)) {
            if won > *best {
                (*a, *best) = (b, won);
            }
        }
    }
    /// The value at each index, row by row.
    pub fn values(&self) -> &[E] {
        &self.values
    }
    /// [`Nearest::values`], taken out.
    pub fn into_values(self) -> Vec<E> {
        self.values
    }
    /// Per index, [`won`]: the keys its grid joins others by.
    pub(crate) fn keys(&self) -> &[u64] {
        &self.won
    }
}

/// Each of these: its index, its distance, itself.
impl<I: InGrid, E> Extend<(I, f32, E)> for Nearest<E> {
    #[inline]
    fn extend<T: IntoIterator<Item = (I, f32, E)>>(&mut self, landing: T) {
        landing.into_iter().for_each(|(index, distance, value)| self.put(index, distance, value));
    }
}

/// A sink of [`Combine::Unique`]: at each index of a grid the one value put there. That none is
/// put where one was, by whichever sink, is its writer's promise, held in a build with debug
/// assertions. An index nothing lands on holds the empty value.
#[derive(Clone, Debug)]
pub struct Unique<E> {
    extent: [u32; 2],
    values: Vec<E>,
    landed: Vec<bool>,
}

impl<E: Clone> Unique<E> {
    /// Over a grid of `extent`, `empty` at every index.
    pub fn new(extent: [u32; 2], empty: E) -> Self {
        Unique { extent, values: vec![empty; count(extent)], landed: vec![false; count(extent)] }
    }
}

impl<E> Unique<E> {
    /// `value` lands on `index`; past the grid's end, nowhere.
    #[inline]
    pub fn put(&mut self, index: impl InGrid, value: E) {
        if let Some(k) = index.within(self.extent) {
            self.land(k, value);
        }
    }
    #[inline]
    fn land(&mut self, k: usize, value: E) {
        debug_assert!(!self.landed[k], "a second value landed on index {k} of a grid promised one at most on each");
        (self.landed[k], self.values[k]) = (true, value);
    }
    /// Takes in what `other`, over the same grid, holds.
    pub fn join(&mut self, other: Self) {
        assert_eq!(self.extent, other.extent, "sinks joined are over one grid");
        for (k, (value, _)) in other.values.into_iter().zip(other.landed).enumerate().filter(|(_, (_, landed))| *landed) {
            self.land(k, value);
        }
    }
    /// The value at each index, row by row.
    pub fn values(&self) -> &[E] {
        &self.values
    }
    /// [`Unique::values`], taken out.
    pub fn into_values(self) -> Vec<E> {
        self.values
    }
}

/// Each of these: its index, itself.
impl<I: InGrid, E> Extend<(I, E)> for Unique<E> {
    #[inline]
    fn extend<T: IntoIterator<Item = (I, E)>>(&mut self, landing: T) {
        landing.into_iter().for_each(|(index, value)| self.put(index, value));
    }
}

/// A sink of [`Combine::Stated`]: at each index of a grid every value put there combined as the
/// element's type states ([`Element::COMBINE`]), in the order put, those of a sink joined after
/// those of the one it joins; an index nothing lands on holds the combine's empty element.
#[derive(Clone, Debug)]
pub struct Combined<E> {
    extent: [u32; 2],
    /// The elements' words.
    words: Vec<u32>,
    combine: NativeCombine,
    /// Those of the value landing.
    landing: Vec<u32>,
    of: std::marker::PhantomData<fn() -> E>,
}

impl<E: Element> Combined<E> {
    /// Over a grid of `extent`, `combine` the native code of the combine `E` states.
    pub fn new(extent: [u32; 2], combine: NativeCombine) -> Self {
        let empty = E::COMBINE.expect("a type stating its combine").empty;
        assert_eq!(empty.len(), E::WORDS, "the empty element is one of the type");
        Combined { extent, words: empty.repeat(count(extent)), combine, landing: vec![], of: std::marker::PhantomData }
    }
    /// `value` lands on `index`; past the grid's end, nowhere.
    #[inline]
    pub fn put(&mut self, index: impl InGrid, value: E) {
        let Some(k) = index.within(self.extent) else { return };
        self.landing.clear();
        value.write(&mut self.landing);
        (self.combine)(&mut self.words[k * E::WORDS..][..E::WORDS], &self.landing);
    }
    /// Takes in what `other`, over the same grid, holds.
    pub fn join(&mut self, other: Self) {
        assert_eq!(self.extent, other.extent, "sinks joined are over one grid");
        for (a, b) in self.words.chunks_mut(E::WORDS).zip(other.words.chunks(E::WORDS)) {
            (self.combine)(a, b);
        }
    }
    /// The value at each index, row by row.
    pub fn into_values(self) -> Vec<E> {
        self.words.chunks(E::WORDS).map(E::read).collect()
    }
}

/// Each of these: its index, itself.
impl<I: InGrid, E: Element> Extend<(I, E)> for Combined<E> {
    #[inline]
    fn extend<T: IntoIterator<Item = (I, E)>>(&mut self, landing: T) {
        landing.into_iter().for_each(|(index, value)| self.put(index, value));
    }
}

/// A sink of [`Out::Emit`]: the items put into a set, in the order put, those of
/// a sink joined after those of the one it joins.
#[derive(Clone, Debug)]
pub struct Emitted<T>(Vec<T>);

impl<T> Default for Emitted<T> {
    fn default() -> Self {
        Emitted(vec![])
    }
}

impl<T> Emitted<T> {
    /// `item` goes into the set.
    #[inline]
    pub fn put(&mut self, item: T) {
        self.0.push(item);
    }
    /// How many it holds.
    pub fn len(&self) -> usize {
        self.0.len()
    }
    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Takes in what `other` holds.
    pub fn join(&mut self, mut other: Self) {
        self.0.append(&mut other.0);
    }
    /// The items, taken out.
    pub fn into_values(self) -> Vec<T> {
        self.0
    }
}

impl<T> Extend<T> for Emitted<T> {
    #[inline]
    fn extend<I: IntoIterator<Item = T>>(&mut self, items: I) {
        self.0.extend(items);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXTENT: [u32; 2] = [5, 3];
    const ITEMS: u32 = 60;

    /// The items 0 to [`ITEMS`] in shares, in the order they are joined: one after the other in
    /// each number of runs up to four.
    fn runs() -> Vec<Vec<Vec<u32>>> {
        let runs = |n: u32| (0..n).map(|k| (ITEMS * k / n..ITEMS * (k + 1) / n).collect()).collect();
        (1..=4).map(runs).collect()
    }

    /// Those, joined the last first, dealt out in turn and dealt by no order.
    fn any() -> Vec<Vec<Vec<u32>>> {
        let mut all = runs();
        for n in 2..=4 {
            all.push((0..n).map(|k| (0..ITEMS).filter(|i| i % n == k).collect()).collect());
            all.push((0..n).map(|k| (0..ITEMS).filter(|i| (i * i + 7 * i) / 5 % n == k).collect()).collect());
        }
        let backwards: Vec<_> = all.iter().map(|shares| shares.iter().rev().cloned().collect()).collect();
        all.extend(backwards);
        all
    }

    /// One sink over the items of every share, each share put by `put` into one `new`, joined.
    fn joined<S>(shares: &[Vec<u32>], new: impl Fn() -> S, put: impl Fn(u32, &mut S), join: impl Fn(&mut S, S)) -> S {
        let mut sinks = shares.iter().map(|share| {
            let mut sink = new();
            share.iter().for_each(|&i| put(i, &mut sink));
            sink
        });
        let mut all = sinks.next().expect("a share at least");
        sinks.for_each(|s| join(&mut all, s));
        all
    }

    /// The indices item `i` lands on, and its distance, of three only, so that many are as near.
    fn landing(i: u32) -> impl Iterator<Item = ([u32; 2], f32)> {
        (0..4).map(move |k| ([(i + 2 * k) % 6, (i * 7 + k) % 4], [2.0, 0.5, 1.0][((i * 5 + k) % 7 % 3) as usize]))
    }

    /// Of equally near values the lowest item's wins however the items are divided and in
    /// whichever order their sinks are joined, as in one sink over all, and as by hand.
    #[test]
    fn the_nearest_then_the_lowest_item_wins_on_every_division() {
        let mut want = [None; 15];
        let mut as_near = 0;
        for i in 0..ITEMS {
            for ([x, y], t) in landing(i).filter(|([x, y], _)| *x < EXTENT[0] && *y < EXTENT[1]) {
                let at = &mut want[(y * EXTENT[0] + x) as usize];
                as_near += u32::from(at.is_some_and(|(near, _)| t == near));
                if at.is_none_or(|(near, _)| t < near) {
                    *at = Some((t, i));
                }
            }
        }
        assert!(as_near > 15, "hardly two as near");
        let want = want.map(|w| w.map_or(u32::MAX, |w| w.1));
        for shares in any() {
            let put = |i, s: &mut Nearest<u32>| {
                s.of_item(i);
                s.extend(landing(i).map(|(at, t)| (at, t, i)));
            };
            let got = joined(&shares, || Nearest::new(EXTENT, u32::MAX), put, Nearest::join);
            assert_eq!(got.values(), want, "{shares:?}");
        }
    }

    /// Below 0 and at either 0 values are equally near; one infinitely far lands too.
    #[test]
    fn no_distance_is_nearer_than_0() {
        let mut s = Nearest::new([2, 1], 9);
        for (item, t) in [(3, 0.0), (2, -0.0), (1, -4.0), (4, 1.0)] {
            s.of_item(item);
            s.put(0, t, item);
        }
        s.put(1, f32::INFINITY, 4);
        assert_eq!(s.values(), [1, 4]);
    }

    #[test]
    fn values_landing_once_each_are_those_of_every_sink() {
        let at = |i: u32| (i < 15 && i != 4).then_some((i * 7 % 15, 100 + i));
        let mut want = vec![0; 15];
        (0..ITEMS).filter_map(at).for_each(|(k, v)| want[k as usize] = v);
        for shares in any() {
            let got = joined(&shares, || Unique::new(EXTENT, 0), |i, s: &mut Unique<u32>| s.extend(at(i)), Unique::join);
            assert_eq!(got.values(), want, "{shares:?}");
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "a second value landed on index 6")]
    fn a_second_value_on_an_index_promised_one_is_caught() {
        let mut s = Unique::new(EXTENT, 0);
        s.put([1, 1], 1);
        s.put([1, 1], 1);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "a second value landed on index 6")]
    fn a_second_value_from_another_sink_is_caught() {
        let mut s = Unique::new(EXTENT, 0);
        s.put(6, 0);
        s.join(s.clone());
    }

    /// `x -> a x + b`, combined by doing the later after the earlier: an order that matters.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Step(u32, u32);

    impl Element for Step {
        const CATEGORY: Category = Category::new("step", "One step after another.");
        const WORDS: usize = 2;
        const TYPES: &'static [ApiType] = &[];
        const COMBINE: Option<Combining> = Some(Combining { name: "after", ordered: true, each_word: false, empty: &[1, 0] });
        fn write(&self, out: &mut Vec<u32>) {
            out.extend([self.0, self.1]);
        }
        fn read(w: &[u32]) -> Self {
            Step(w[0], w[1])
        }
    }

    /// A number, combined by the sum.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Sum(u32);

    impl Element for Sum {
        const CATEGORY: Category = Category::new("sum", "A number summed.");
        const WORDS: usize = 1;
        const TYPES: &'static [ApiType] = &[];
        const COMBINE: Option<Combining> = Some(Combining { name: "u32 sum", ordered: false, each_word: true, empty: &[0] });
        fn write(&self, out: &mut Vec<u32>) {
            out.push(self.0);
        }
        fn read(w: &[u32]) -> Self {
            Sum(w[0])
        }
    }

    /// Item `i` giving `of(i)` at each index it lands on: its sinks joined over each of `divisions`
    /// hold at every index `by` of those, one after the other.
    fn combined<E: Element + Copy + PartialEq + std::fmt::Debug>(
        divisions: Vec<Vec<Vec<u32>>>, combine: NativeCombine, of: fn(u32) -> E, by: fn(E, E) -> E,
    ) {
        let mut want = vec![E::read(E::COMBINE.unwrap().empty); 15];
        for i in 0..ITEMS {
            for (at, _) in landing(i) {
                if let Some(k) = at.within(EXTENT) {
                    want[k] = by(want[k], of(i));
                }
            }
        }
        for shares in divisions {
            let put = |i, s: &mut Combined<E>| s.extend(landing(i).map(|(at, _)| (at, of(i))));
            let got = joined(&shares, || Combined::new(EXTENT, combine), put, Combined::join);
            assert_eq!(got.into_values(), want, "{shares:?}");
        }
    }

    /// A sum of any division; what depends on its order, of shares one after the other.
    #[test]
    fn values_combined_are_those_of_every_sink() {
        combined(any(), |a, b| a[0] = a[0].wrapping_add(b[0]), |i| Sum(3 * i + 1), |a, b| Sum(a.0.wrapping_add(b.0)));
        let after = |a: Step, b: Step| Step(a.0.wrapping_mul(b.0), a.1.wrapping_mul(b.0).wrapping_add(b.1));
        let words = |a: &mut [u32], b: &[u32]| (a[0], a[1]) = (a[0].wrapping_mul(b[0]), a[1].wrapping_mul(b[0]).wrapping_add(b[1]));
        combined(runs(), words, |i| Step(2 * i + 3, i), after);
    }

    #[test]
    fn items_emitted_are_those_of_every_sink_in_order() {
        let gives = |i: u32| (0..i % 3).map(move |k| 10 * i + k);
        let want: Vec<u32> = (0..ITEMS).flat_map(gives).collect();
        for shares in runs() {
            let got = joined(&shares, Emitted::default, |i, s: &mut Emitted<u32>| s.extend(gives(i)), Emitted::join);
            assert_eq!(got.into_values(), want, "{shares:?}");
        }
        let mut s = Emitted::default();
        s.put(3);
        assert_eq!(s.into_values(), [3]);
    }
}
