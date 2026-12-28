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
    /// The carried value as its reader asks it, implementing the edge type's trait.
    type As<'a>;
    /// That of the value `v`, read in the call `io` sees.
    fn taken<'a>(io: &'a Io, v: &'a Self) -> Self::As<'a>;
}

/// An edge type whose outputs are given as a closure `C`: the value carried, made of it in the
/// call `io` sees.
pub trait Given<C>: Sized {
    /// The value an edge carries of `closure`.
    fn made(io: &Io, closure: C) -> Self;
}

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

/// The value on the input of the role `role`, held: what a closure that outlives its maker's call
/// asks.
#[inline]
pub fn owned<T: Any + Clone>(io: &Io, role: impl InputRole) -> T {
    io.read::<T>(role).clone()
}

/// The same of an input that need not be there.
#[inline]
pub fn owned_if<T: Any + Clone>(io: &Io, role: impl InputRole) -> Option<T> {
    io.read_if::<T>(role).cloned()
}
