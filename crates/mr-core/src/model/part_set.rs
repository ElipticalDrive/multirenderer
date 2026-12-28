//! The parts an element holds as a type ([`Set`]): code generic over it gives and reads each
//! part where held and computes nothing of a part not held, every choice a constant of the type,
//! so no part is a branch while running. Code knowing the set only at run time is one instance for
//! every set of the shape ([`Chosen`]).
use std::any::Any;
use std::fmt::Debug;
use std::marker::PhantomData;

use super::{Difference, Number, PartBits, TypePart};

/// A part of an element given on demand ([`TypePart`]), as a type: its value and its words.
pub trait ElementPart: Send + Sync + 'static {
    /// Its name (unique among the parts of a type) and what it is.
    const PART: TypePart;
    /// Its value.
    type Value: Copy + Default + Debug + PartialEq + Send + Sync + 'static;
    /// Its value where nothing gave it.
    const NONE: Self::Value;
    /// Its numbers, each one word, in the order written; by default none (a feature).
    const FIELDS: &'static [(&'static str, Number)] = &[];
    /// Writes its words (as many as its fields); by default none.
    fn write(_: &Self::Value, _: &mut Vec<u32>) {}
    /// Its value from its words; by default [`ElementPart::NONE`].
    fn read(_: &[u32]) -> Self::Value {
        Self::NONE
    }
    /// How two values differ in its own measure; by default a difference of its name where
    /// they are not equal.
    fn differ(a: &Self::Value, b: &Self::Value) -> Option<Difference> {
        (a != b).then_some(Difference { kind: Self::PART.name, steps: None })
    }
}

/// The members a value holds and their values, as code generic over them reads them: a set as a
/// type ([`Set`], each choice a constant of it) or known at run time ([`Chosen`]).
pub trait Members: Copy + Debug + PartialEq + Send + Sync + 'static {
    /// `f`'s value as member `X` where held; nothing computed where not.
    fn with<X: ElementPart>(self, f: impl FnOnce() -> X::Value) -> Self;
    /// Member `X`'s value, where held.
    fn get<X: ElementPart>(&self) -> Option<X::Value>;
    /// Whether it holds member `X` (of a [`Set`], a constant).
    #[inline]
    fn holds<X: ElementPart>(&self) -> bool {
        self.get::<X>().is_some()
    }
    /// The bits of the members it holds (bit `i` member `i` of its shape).
    fn bits(&self) -> PartBits;
    /// `to` with each member both hold set to this one's value.
    fn keep_in<T: Members>(&self, to: T) -> T;
}

/// Which parts of a shape (a list of parts, the first outermost, at bit 0) are held, and their
/// values: [`Has`] a part held, [`Not`] one not held, [`Nil`] the end. Every type of one shape
/// lists the same parts in the same order.
pub trait Set: Members + Default {
    /// How many parts its shape lists.
    const COUNT: u32;
    /// Bit `i` set where part `i` is held.
    const BITS: PartBits;
    /// The words of the parts held.
    const WORDS: usize;
    /// Every part held at its value [`ElementPart::NONE`].
    const NONE: Self;
    /// The bit of part `X` in its shape, if it lists it.
    fn position<X: ElementPart>() -> Option<u32>;
    /// `to` with each part held here whose bit is set in `bits` (bit 0 this one's first) set to
    /// this one's value.
    fn keep_held<T: Members>(&self, bits: PartBits, to: T) -> T;
    /// Writes the words of the parts held, in order.
    fn write(&self, out: &mut Vec<u32>);
    /// The parts held from their words.
    fn read(words: &[u32]) -> Self;
    /// How the parts held differ from `other`'s, in order.
    fn differ(&self, other: &Self, out: &mut Vec<Difference>);
    /// The parts of its shape, in order.
    fn parts(out: &mut Vec<TypePart>);
    /// The fields of the parts held, in order.
    fn fields(out: &mut Vec<(&'static str, Number)>);
    /// The fields of the parts of this shape set in `bits`, in order: [`Set::fields`] of the
    /// set holding them, for code knowing the set only at run time.
    fn fields_held(bits: PartBits, out: &mut Vec<(&'static str, Number)>);
    /// Where the parts of the set of this shape holding those set in `bits` (bit 0 its first)
    /// lie in a value of it, by the rules of `#[repr(C)]` (every set type is): computed from the
    /// bits, for code knowing the set only at run time.
    fn laid_held(bits: PartBits) -> Laid;
    /// The offset of each part, where held, in a value this set lies in at offset `at`: where
    /// the compiler laid them (`offset_of!`), to check [`Set::laid_held`] against.
    fn placed(at: usize, out: &mut Vec<Option<usize>>);
    /// `to` with the parts of this shape set in `bits` read from `words`, their fields in order
    /// (as [`Set::write`] writes those of a set holding them).
    fn read_held<T: Members>(bits: PartBits, words: &[u32], to: T) -> T;
    /// The words of the parts of this shape set in `bits`, `from`'s values of them, in order.
    fn write_held<T: Members>(bits: PartBits, from: &T, out: &mut Vec<u32>);
    /// How the parts of this shape set in `bits` differ between `a` and `b`, in order.
    fn differ_held<T: Members>(bits: PartBits, a: &T, b: &T, out: &mut Vec<Difference>);
}

/// Where the parts of a set lie in a value of it: its size and alignment and the offset of each
/// part of its shape (by bit; `None` where not held), in bytes ([`Set::laid_held`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Laid {
    /// Its size in bytes.
    pub size: usize,
    /// Its alignment in bytes.
    pub align: usize,
    /// The offset of each part from its start, by bit; `None` where not held.
    pub at: Vec<Option<usize>>,
}

impl Laid {
    /// It after part `X` held at its start (`#[repr(C)]`: the rest at the next offset of its
    /// alignment).
    fn after<X: ElementPart>(self) -> Laid {
        let from = size_of::<X::Value>().next_multiple_of(self.align);
        let align = align_of::<X::Value>().max(self.align);
        let at = [Some(0)].into_iter().chain(self.at.into_iter().map(|a| a.map(|a| a + from))).collect();
        Laid { size: (from + self.size).next_multiple_of(align), align, at }
    }
    /// It after a part not held (no room: the rest at its start).
    fn without(self) -> Laid {
        Laid { at: [None].into_iter().chain(self.at).collect(), ..self }
    }
}

/// The end of a shape.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Nil;

/// Part `X` held, at value `.0`; the parts after it `.1`.
#[repr(C)]
pub struct Has<X: ElementPart, R>(pub X::Value, pub R);

/// Part `X` not held; the parts after it `.1`.
#[repr(C)]
pub struct Not<X, R>(pub PhantomData<X>, pub R);

/// The members of shape `Shape` held, known at run time: `bits` (bit `i` member `i`) and the
/// values of those held. Code generic over [`Members`] made with it is one instance for every
/// set of the shape, each member's work done where held, nothing where not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chosen<Shape> {
    bits: PartBits,
    values: Shape,
}

impl<Shape: Set> Chosen<Shape> {
    /// The members set in `bits` held, each at its value of none.
    pub fn new(bits: PartBits) -> Chosen<Shape> {
        assert!(bits >> Shape::COUNT == 0, "members held beyond the {} its shape lists", Shape::COUNT);
        Chosen { bits, values: Shape::NONE }
    }
    #[inline]
    fn held<X: ElementPart>(&self) -> bool {
        Shape::position::<X>().is_some_and(|b| self.bits >> b & 1 == 1)
    }
}

impl<Shape: Set> Members for Chosen<Shape> {
    #[inline]
    fn with<X: ElementPart>(self, f: impl FnOnce() -> X::Value) -> Self {
        if self.held::<X>() { Chosen { values: self.values.with::<X>(f), ..self } } else { self }
    }
    #[inline]
    fn get<X: ElementPart>(&self) -> Option<X::Value> {
        if self.held::<X>() { self.values.get::<X>() } else { None }
    }
    #[inline]
    fn bits(&self) -> PartBits {
        self.bits
    }
    #[inline]
    fn keep_in<T: Members>(&self, to: T) -> T {
        self.values.keep_held(self.bits, to)
    }
}

/// Whether parts `X` and `Y` are one part (their names: a constant).
const fn same<X: ElementPart, Y: ElementPart>() -> bool {
    named(X::PART.name, Y::PART.name)
}

/// Whether two names are one (a constant).
pub const fn named(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// `v` as the value of a part found the same as its own ([`same`]).
fn cast<A: Any + Copy, B: Any + Copy>(v: A) -> B {
    *(&v as &dyn Any).downcast_ref::<B>().expect("one part, one value type")
}

impl Members for Nil {
    #[inline]
    fn with<X: ElementPart>(self, _: impl FnOnce() -> X::Value) -> Nil {
        Nil
    }
    #[inline]
    fn get<X: ElementPart>(&self) -> Option<X::Value> {
        None
    }
    #[inline]
    fn bits(&self) -> PartBits {
        0
    }
    #[inline]
    fn keep_in<T: Members>(&self, to: T) -> T {
        to
    }
}

impl Set for Nil {
    const COUNT: u32 = 0;
    const BITS: PartBits = 0;
    const WORDS: usize = 0;
    const NONE: Nil = Nil;
    #[inline]
    fn position<X: ElementPart>() -> Option<u32> {
        None
    }
    #[inline]
    fn keep_held<T: Members>(&self, _: PartBits, to: T) -> T {
        to
    }
    #[inline]
    fn write(&self, _: &mut Vec<u32>) {}
    #[inline]
    fn read(_: &[u32]) -> Nil {
        Nil
    }
    fn differ(&self, _: &Nil, _: &mut Vec<Difference>) {}
    fn parts(_: &mut Vec<TypePart>) {}
    fn fields(_: &mut Vec<(&'static str, Number)>) {}
    fn fields_held(_: PartBits, _: &mut Vec<(&'static str, Number)>) {}
    fn laid_held(_: PartBits) -> Laid {
        Laid { size: 0, align: 1, at: vec![] }
    }
    fn placed(_: usize, _: &mut Vec<Option<usize>>) {}
    fn read_held<T: Members>(_: PartBits, _: &[u32], to: T) -> T {
        to
    }
    fn write_held<T: Members>(_: PartBits, _: &T, _: &mut Vec<u32>) {}
    fn differ_held<T: Members>(_: PartBits, _: &T, _: &T, _: &mut Vec<Difference>) {}
}

impl<X: ElementPart, R: Set> Members for Has<X, R> {
    #[inline]
    fn with<Y: ElementPart>(self, f: impl FnOnce() -> Y::Value) -> Self {
        if const { same::<X, Y>() } { Has(cast(f()), self.1) } else { Has(self.0, self.1.with::<Y>(f)) }
    }
    #[inline]
    fn get<Y: ElementPart>(&self) -> Option<Y::Value> {
        if const { same::<X, Y>() } { Some(cast(self.0)) } else { self.1.get::<Y>() }
    }
    #[inline]
    fn bits(&self) -> PartBits {
        <Self as Set>::BITS
    }
    #[inline]
    fn keep_in<T: Members>(&self, to: T) -> T {
        self.keep_held(PartBits::MAX, to)
    }
}

impl<X: ElementPart, R: Set> Set for Has<X, R> {
    const COUNT: u32 = R::COUNT + 1;
    const BITS: PartBits = R::BITS << 1 | 1;
    const WORDS: usize = X::FIELDS.len() + R::WORDS;
    const NONE: Self = Has(X::NONE, R::NONE);
    #[inline]
    fn position<Y: ElementPart>() -> Option<u32> {
        if const { same::<X, Y>() } { Some(0) } else { R::position::<Y>().map(|b| b + 1) }
    }
    #[inline]
    fn keep_held<T: Members>(&self, bits: PartBits, to: T) -> T {
        let v = self.0;
        let to = if bits & 1 == 1 { to.with::<X>(|| v) } else { to };
        self.1.keep_held(bits >> 1, to)
    }
    #[inline]
    fn write(&self, out: &mut Vec<u32>) {
        X::write(&self.0, out);
        self.1.write(out);
    }
    #[inline]
    fn read(w: &[u32]) -> Self {
        let n = X::FIELDS.len();
        Has(X::read(&w[..n]), R::read(&w[n..]))
    }
    fn differ(&self, other: &Self, out: &mut Vec<Difference>) {
        out.extend(X::differ(&self.0, &other.0));
        self.1.differ(&other.1, out);
    }
    fn parts(out: &mut Vec<TypePart>) {
        out.push(X::PART);
        R::parts(out);
    }
    fn fields(out: &mut Vec<(&'static str, Number)>) {
        out.extend_from_slice(X::FIELDS);
        R::fields(out);
    }
    fn fields_held(bits: PartBits, out: &mut Vec<(&'static str, Number)>) {
        if bits & 1 == 1 {
            out.extend_from_slice(X::FIELDS);
        }
        R::fields_held(bits >> 1, out);
    }
    fn laid_held(bits: PartBits) -> Laid {
        let rest = R::laid_held(bits >> 1);
        if bits & 1 == 1 { rest.after::<X>() } else { rest.without() }
    }
    fn placed(at: usize, out: &mut Vec<Option<usize>>) {
        out.push(Some(at + std::mem::offset_of!(Self, 0)));
        R::placed(at + std::mem::offset_of!(Self, 1), out);
    }
    fn read_held<T: Members>(bits: PartBits, words: &[u32], to: T) -> T {
        if bits & 1 == 0 {
            return R::read_held(bits >> 1, words, to);
        }
        let n = X::FIELDS.len();
        R::read_held(bits >> 1, &words[n..], to.with::<X>(|| X::read(&words[..n])))
    }
    fn write_held<T: Members>(bits: PartBits, from: &T, out: &mut Vec<u32>) {
        if bits & 1 == 1 {
            X::write(&from.get::<X>().unwrap_or(X::NONE), out);
        }
        R::write_held(bits >> 1, from, out);
    }
    fn differ_held<T: Members>(bits: PartBits, a: &T, b: &T, out: &mut Vec<Difference>) {
        if bits & 1 == 1 {
            let (a_, b_) = (a.get::<X>().unwrap_or(X::NONE), b.get::<X>().unwrap_or(X::NONE));
            out.extend(X::differ(&a_, &b_));
        }
        R::differ_held(bits >> 1, a, b, out);
    }
}

impl<X: ElementPart, R: Set> Members for Not<X, R> {
    #[inline]
    fn with<Y: ElementPart>(self, f: impl FnOnce() -> Y::Value) -> Self {
        Not(PhantomData, self.1.with::<Y>(f))
    }
    #[inline]
    fn get<Y: ElementPart>(&self) -> Option<Y::Value> {
        self.1.get::<Y>()
    }
    #[inline]
    fn bits(&self) -> PartBits {
        <Self as Set>::BITS
    }
    #[inline]
    fn keep_in<T: Members>(&self, to: T) -> T {
        self.keep_held(PartBits::MAX, to)
    }
}

impl<X: ElementPart, R: Set> Set for Not<X, R> {
    const COUNT: u32 = R::COUNT + 1;
    const BITS: PartBits = R::BITS << 1;
    const WORDS: usize = R::WORDS;
    const NONE: Self = Not(PhantomData, R::NONE);
    #[inline]
    fn position<Y: ElementPart>() -> Option<u32> {
        if const { same::<X, Y>() } { Some(0) } else { R::position::<Y>().map(|b| b + 1) }
    }
    #[inline]
    fn keep_held<T: Members>(&self, bits: PartBits, to: T) -> T {
        self.1.keep_held(bits >> 1, to)
    }
    #[inline]
    fn write(&self, out: &mut Vec<u32>) {
        self.1.write(out);
    }
    #[inline]
    fn read(w: &[u32]) -> Self {
        Not(PhantomData, R::read(w))
    }
    fn differ(&self, other: &Self, out: &mut Vec<Difference>) {
        self.1.differ(&other.1, out);
    }
    fn parts(out: &mut Vec<TypePart>) {
        out.push(X::PART);
        R::parts(out);
    }
    fn fields(out: &mut Vec<(&'static str, Number)>) {
        R::fields(out);
    }
    fn fields_held(bits: PartBits, out: &mut Vec<(&'static str, Number)>) {
        R::fields_held(bits >> 1, out);
    }
    fn laid_held(bits: PartBits) -> Laid {
        R::laid_held(bits >> 1).without()
    }
    fn placed(at: usize, out: &mut Vec<Option<usize>>) {
        out.push(None);
        R::placed(at + std::mem::offset_of!(Self, 1), out);
    }
    fn read_held<T: Members>(bits: PartBits, words: &[u32], to: T) -> T {
        R::read_held(bits >> 1, words, to)
    }
    fn write_held<T: Members>(bits: PartBits, from: &T, out: &mut Vec<u32>) {
        R::write_held(bits >> 1, from, out);
    }
    fn differ_held<T: Members>(bits: PartBits, a: &T, b: &T, out: &mut Vec<Difference>) {
        R::differ_held(bits >> 1, a, b, out);
    }
}

// The traits a set needs, written out: derived ones would ask them of the part's marker type.
impl<X: ElementPart, R: Copy> Clone for Has<X, R> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<X: ElementPart, R: Copy> Copy for Has<X, R> {}
impl<X: ElementPart, R: Default> Default for Has<X, R> {
    fn default() -> Self {
        Has(X::Value::default(), R::default())
    }
}
impl<X: ElementPart, R: PartialEq> PartialEq for Has<X, R> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0 && self.1 == other.1
    }
}
impl<X: ElementPart, R: Debug> Debug for Has<X, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {:?}, {:?}", X::PART.name, self.0, self.1)
    }
}
impl<X, R: Copy> Clone for Not<X, R> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<X, R: Copy> Copy for Not<X, R> {}
impl<X, R: Default> Default for Not<X, R> {
    fn default() -> Self {
        Not(PhantomData, R::default())
    }
}
impl<X, R: PartialEq> PartialEq for Not<X, R> {
    fn eq(&self, other: &Self) -> bool {
        self.1 == other.1
    }
}
impl<X, R: Debug> Debug for Not<X, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.1.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct A;
    struct B;

    impl ElementPart for A {
        const PART: TypePart = TypePart { name: "a", doc: "", needs: &[] };
        type Value = u32;
        const NONE: u32 = 0;
        const FIELDS: &'static [(&'static str, Number)] = &[("a", Number::U32)];
        fn write(v: &u32, out: &mut Vec<u32>) {
            out.push(*v);
        }
        fn read(w: &[u32]) -> u32 {
            w[0]
        }
    }

    impl ElementPart for B {
        const PART: TypePart = TypePart { name: "b", doc: "", needs: &[] };
        type Value = [f32; 2];
        const NONE: [f32; 2] = [0.0; 2];
        const FIELDS: &'static [(&'static str, Number)] = &[("bx", Number::F32), ("by", Number::F32)];
        fn write(v: &[f32; 2], out: &mut Vec<u32>) {
            out.extend(v.map(f32::to_bits));
        }
        fn read(w: &[u32]) -> [f32; 2] {
            [f32::from_bits(w[0]), f32::from_bits(w[1])]
        }
    }

    type Shape = Has<A, Has<B, Nil>>;

    /// A set's bits are the parts it holds, its words theirs.
    #[test]
    fn a_set_knows_its_bits_and_words() {
        fn seen<S: Set>() -> (PartBits, usize) {
            (S::BITS, S::WORDS)
        }
        let sets = [seen::<Not<A, Not<B, Nil>>>(), seen::<Has<A, Not<B, Nil>>>(), seen::<Not<A, Has<B, Nil>>>(), seen::<Shape>()];
        assert_eq!(sets, [(0, 0), (1, 1), (2, 2), (3, 3)]);
    }

    /// A part is computed only where held; a set kept in another keeps what both hold.
    #[test]
    fn a_part_not_held_is_not_computed() {
        let none = Not::<A, Has<B, Nil>>::NONE.with::<A>(|| panic!("computed")).with::<B>(|| [1.0, 2.0]);
        assert_eq!((none.get::<A>(), none.get::<B>()), (None, Some([1.0, 2.0])));
        let both: Shape = none.keep_in(Shape::NONE.with::<A>(|| 7));
        assert_eq!((both.get::<A>(), both.get::<B>()), (Some(7), Some([1.0, 2.0])));
        let mut words = vec![];
        both.write(&mut words);
        assert_eq!(Shape::read(&words), both);
        assert_eq!(words.len(), Shape::WORDS);
    }

    /// A set known at run time is one type for every set of its shape: it holds the members its
    /// bits say, at the values given, and computes nothing of a member not held.
    #[test]
    fn a_set_chosen_at_run_time_holds_what_its_bits_say() {
        for bits in 0..4 {
            let chosen = Chosen::<Shape>::new(bits).with::<A>(|| 7).with::<B>(|| [1.0, 2.0]);
            assert_eq!(chosen.bits(), bits);
            assert_eq!((chosen.get::<A>(), chosen.get::<B>()), ((bits & 1 == 1).then_some(7), (bits & 2 == 2).then_some([1.0, 2.0])));
            assert_eq!((chosen.holds::<A>(), chosen.holds::<B>()), (bits & 1 == 1, bits & 2 == 2));
        }
        let none = Chosen::<Shape>::new(2).with::<A>(|| panic!("computed"));
        assert_eq!(none.get::<A>(), None);
        assert_eq!((Shape::position::<A>(), Shape::position::<B>(), Nil::position::<A>()), (Some(0), Some(1), None));
    }
}
