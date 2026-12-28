//! How the stand-alone form of a node's function takes and gives a value of an edge type: stated
//! once by the edge type ([`Taken`], [`Given`]), used by the code the attribute on a node's
//! functions writes (`mr_macros::functions`), which no node names. One form comes from the other
//! here: a finished buffer is read by a closure ([`Taken::taken`]), a closure is run over every
//! cell into a buffer ([`Given::made`]), or per item of a set ([`Items`]) into sinks each of which
//! its output's edge type makes and takes the value of ([`Lands`]).
use mr_core::{Cells, Emitted, InputRole, Io, Nearest, PartBits, Unique};
use std::any::Any;

/// An edge type whose inputs are asked through its functions: what stands for a carried value
/// while its reader's call runs.
pub trait Taken: Any {
    /// The carried value as its reader asks it, implementing the edge type's trait: of a type
    /// whose functions are called over its edges the value itself, which a closure may hold for
    /// longer than its maker's call.
    type As<'a>;
    /// That of the value `v`, read in the call `io` sees.
    fn taken<'a>(io: &'a Io, v: &'a Self) -> Self::As<'a>;
}

/// An edge type whose outputs are given as a `C`: the value carried, made of it in the call `io`
/// sees. `How` says by which rule, found by the compiler: a finished value is what is carried
/// ([`Finished`]), a closure is run over the cells ([`PerCell`]), a provider's own value of the
/// type's functions is carried as its dynamic code ([`Called`]).
pub trait Given<C, How>: Sized {
    /// The value an edge carries of `given`.
    fn made(io: &Io, given: C) -> Self;
}

/// Given as its finished value.
pub struct Finished;
/// Given as a closure of the cell.
pub struct PerCell;
/// Given as what answers the functions called over the type's edges.
pub struct Called;

/// An edge type whose values hold what their readers read of each element's parts.
pub trait OfParts {
    /// The set of parts an element holds, as native code knows it, at run time.
    type Held: mr_core::Members;
    /// That of the bits `bits`.
    fn held(bits: mr_core::PartBits) -> Self::Held;
}

/// One of two, both answering what is asked: how code built together hands on the members of a
/// list, each a provider of a type of its own, as items of one type (`This` the first, the others
/// in `Rest`, the last bare). What implements the edge type's trait for it calls the one it is.
#[derive(Clone, Copy)]
pub enum Among<A, B> {
    /// The first of them.
    This(A),
    /// One of the others.
    Rest(B),
}

impl<T> Given<T, Finished> for T {
    #[inline]
    fn made(_: &Io, given: T) -> T {
        given
    }
}

/// An edge type whose functions are called over its edges, its value `$value` answering them by
/// the trait `$asked`: its [`Taken`] and [`Given`], the dynamic code counting its calls.
macro_rules! called {
    ($value:ty, $asked:path) => {
        impl $crate::formed::Taken for $value {
            type As<'a> = $value;
            #[inline]
            fn taken<'a>(_: &'a ::mr_core::Io, v: &'a $value) -> $value {
                v.clone()
            }
        }

        impl<T: $asked + Send + Sync + 'static> $crate::formed::Given<T, $crate::formed::Called> for $value {
            #[inline]
            fn made(io: &::mr_core::Io, given: T) -> $value {
                ::std::sync::Arc::new($crate::indirect::Indirect(given, io.open_calls().clone()))
            }
        }
    };
}
pub(crate) use called;

/// `closure! { trait NAME { fn FUNCTION(ARG: TYPE => PASSED, ..) -> TYPE => PASSED; } }`: all an edge
/// type of one closure states of it, once: the trait a provider writes and a reader asks; the
/// same as code of every API gives and calls it (`FUNCTIONS`, each argument and the answer by its
/// name in [`crate::passed`]); what an edge of it carries, `Value`, and its dynamic code
/// ([`called!`], `open`); and each way a value of it is held asked as itself.
macro_rules! closure {
    ($(#[$doc:meta])* trait $name:ident { $(#[$does:meta])* fn $f:ident($($a:ident: $t:ty => $p:ident),+ $(,)?) -> $r:ty => $g:ident; }) => {
        $(#[$doc])*
        pub trait $name {
            $(#[$does])*
            fn $f(&self, $($a: $t),+) -> $r;
        }

        /// The same as code of every API gives and calls it.
        const FUNCTIONS: &[::mr_core::EdgeFn] = &[::mr_core::EdgeFn::closure(stringify!($f), &[$((stringify!($a), $crate::passed::$p)),+], $crate::passed::$g)];

        /// What an edge of the type carries.
        pub type Value = ::std::sync::Arc<dyn $name + Send + Sync>;

        /// A reference to one is asked (code built together holds its providers' values so).
        impl<T: $name + ?Sized> $name for &T {
            #[inline]
            fn $f(&self, $($a: $t),+) -> $r {
                (**self).$f($($a),+)
            }
        }

        /// A shared one is asked (the value an edge carries, taken by whoever asks it).
        impl<T: $name + ?Sized> $name for ::std::sync::Arc<T> {
            #[inline]
            fn $f(&self, $($a: $t),+) -> $r {
                (**self).$f($($a),+)
            }
        }

        /// Its dynamic code: each call counted.
        impl<T: $name> $name for $crate::indirect::Indirect<T> {
            fn $f(&self, $($a: $t),+) -> $r {
                self.tick();
                self.0.$f($($a),+)
            }
        }

        /// What the edge carries, as its dynamic code (scalar code calling it at run time).
        #[inline]
        pub fn open(v: &Value) -> &(dyn $name + Send + Sync + 'static) {
            &**v
        }

        $crate::formed::called!(Value, $name);
    };
}
pub(crate) use closure;

/// The input of the role `role` as its reader asks it.
#[inline]
pub fn taken<'a, T: Taken>(io: &'a Io, role: impl InputRole) -> T::As<'a> {
    T::taken(io, io.read::<T>(role))
}

/// The same of an input that need not be there.
#[inline]
pub fn taken_if<'a, T: Taken>(io: &'a Io, role: impl InputRole) -> Option<T::As<'a>> {
    io.read_if::<T>(role).map(|v| T::taken(io, v))
}

/// The members of the list input of the role `role`, in their order, each as its reader asks it.
#[inline]
pub fn members<'a, T: Taken>(io: &'a Io, role: impl InputRole) -> impl Iterator<Item = T::As<'a>> {
    io.members(role).into_iter().map(|member| taken::<T>(io, member))
}

/// What is asked over an edge carrying a value per cell of a grid: the value of each.
pub trait Each<E> {
    /// The value at the caller's own cell: asked once, called per cell in any order.
    fn own(self) -> impl Fn([u32; 2]) -> E + Sync;
}

/// What is asked over an edge carrying a set by the function run over its items.
pub trait Items<E> {
    /// How many items the set has.
    fn count(&self) -> usize;
    /// Which of them the call is given: all, or a member's piece of them.
    fn given(&self) -> Cells;
    /// The item of an index in the whole set, of those given: asked once, called per item in any
    /// order.
    fn own(self) -> impl Fn(usize) -> E + Sync;
}

/// An edge type whose outputs a function may put values into by the sink `S` ([`mr_core::Sink`]).
pub trait Lands<S>: Sized {
    /// The sink, holding nothing yet: over a grid of `extent` (of a set, any), its elements holding
    /// the parts set in `bits`.
    fn sink(extent: [u32; 2], bits: PartBits) -> S;
    /// The value an edge carries of what landed in `sink`.
    fn landed(sink: S, bits: PartBits) -> Self;
}

/// An edge type of one value per cell of a grid, as a sink over a grid needs it, stated once for
/// those keeping one of what lands on a cell.
pub trait Gridded: Sized {
    /// What one cell holds.
    type Element: Clone;
    /// What a cell nothing lands on holds, the parts set in `bits` among it.
    fn empty(bits: PartBits) -> Self::Element;
    /// The value an edge carries of `values`, one per cell, row by row.
    fn gridded(values: Vec<Self::Element>, bits: PartBits) -> Self;
}

impl<V: Gridded> Lands<Nearest<V::Element>> for V {
    fn sink(extent: [u32; 2], bits: PartBits) -> Nearest<V::Element> {
        Nearest::new(extent, V::empty(bits))
    }
    fn landed(sink: Nearest<V::Element>, bits: PartBits) -> V {
        V::gridded(sink.into_values(), bits)
    }
}

impl<V: Gridded> Lands<Unique<V::Element>> for V {
    fn sink(extent: [u32; 2], bits: PartBits) -> Unique<V::Element> {
        Unique::new(extent, V::empty(bits))
    }
    fn landed(sink: Unique<V::Element>, bits: PartBits) -> V {
        V::gridded(sink.into_values(), bits)
    }
}

/// Items put into a set.
impl<T: Send + Sync + 'static> Lands<Emitted<T>> for crate::list::Value<T> {
    fn sink(_: [u32; 2], _: PartBits) -> Emitted<T> {
        Emitted::default()
    }
    fn landed(sink: Emitted<T>, _: PartBits) -> Self {
        crate::list::collect(sink.into_values())
    }
}

/// The one cell `0` of a grid, where its reader runs inside the loop of its writer: the value
/// its writer made for the cell both are at.
pub struct Cell<'a, E>(&'a E);

impl<E: Copy + Sync> Each<E> for Cell<'_, E> {
    #[inline]
    fn own(self) -> impl Fn([u32; 2]) -> E + Sync {
        move |_| *self.0
    }
}

/// The grid asked at the cell holding `e`, for scalar code built together.
#[inline]
pub fn own<E>(e: &E) -> Cell<'_, E> {
    Cell(e)
}
