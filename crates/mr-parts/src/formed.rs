//! How the stand-alone form of a node's function takes and gives a value of an edge type: stated
//! once by the edge type ([`Taken`], [`Given`]), used by the code the attribute on a node's
//! functions writes (`mr_macros::functions`), which no node names. One form comes from the other
//! here: a finished buffer is read by a closure ([`Taken::taken`]), a closure is run over every
//! cell into a buffer ([`Given::made`]).
use mr_core::{InputRole, Io};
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

/// What is asked over an edge carrying a value per cell of a grid: the value of each.
pub trait Each<E> {
    /// The value at the caller's own cell: asked once, called per cell in any order.
    fn own(self) -> impl Fn([u32; 2]) -> E + Sync;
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
