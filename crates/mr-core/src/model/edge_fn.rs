//! The functions of an edge type that are called over its edges, declared once with the type
//! ([`EdgeFn`]): what an API holds a provider's and a reader's code to before any of it is built
//! ([`crate::ApiDecl::misfit`]).
use super::*;

/// One function of an edge type that its readers call and its providers write: its name, its form,
/// what it takes and what it answers with. The native form is the type's trait, which the compiler
/// of the native code holds both to.
#[derive(Clone, Copy, Debug)]
pub struct EdgeFn {
    /// Its name, as providers write it and readers call it.
    pub name: &'static str,
    /// How it is called.
    pub form: Called,
    /// What it takes, in order: each argument's name, said to people alone, and what it is.
    pub takes: &'static [(&'static str, Passed)],
    /// What it answers with.
    pub gives: Passed,
}

/// How a function of an edge type is called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Called {
    /// It answers now, runs one call at a time and may write its node's state: nothing that itself
    /// may be called at once calls it.
    Plain,
    /// It gives a closure over its node's state, which writes nothing and is called in any order,
    /// also at once, until its caller ends.
    Closure,
}

/// What a function of an edge type takes or answers with, as code of each API names it.
#[derive(Clone, Copy, Debug)]
pub enum Passed {
    /// A value of a type many edge types' functions pass, by the name each API's extension knows it by.
    Of(&'static str),
    /// A value of a type the edge type declares itself, as code of each API names it.
    Own(&'static [ApiType]),
    /// The element the type answers with, holding the parts the value holds
    /// ([`Port::element`](field@Port::element)).
    Element,
    /// The provider's own cursor, read and written ([`Cursor`]).
    Cursor,
}

impl EdgeFn {
    /// The function `name` giving a closure ([`Called::Closure`]).
    pub const fn closure(name: &'static str, takes: &'static [(&'static str, Passed)], gives: Passed) -> EdgeFn {
        EdgeFn { name, form: Called::Closure, takes, gives }
    }
    /// The function `name` called one at a time ([`Called::Plain`]).
    pub const fn plain(name: &'static str, takes: &'static [(&'static str, Passed)], gives: Passed) -> EdgeFn {
        EdgeFn { name, form: Called::Plain, takes, gives }
    }
}

impl Port {
    /// A port of a type whose functions called over its edges are `functions` (for the edge type's
    /// constructor); those an optional one brings stand with it ([`TypeFn::functions`]).
    pub fn functions(mut self, functions: &'static [EdgeFn]) -> Port {
        self.functions = functions;
        self
    }
    /// An output of one value per cell of the grid of extent `extent` (`In::ROLE.extent(&SHAPE)`).
    pub fn sized(mut self, extent: GridSize) -> Port {
        self.extent = Some(extent);
        self
    }
    /// Every function that may be called over an edge of its type: those of every provider, then
    /// those of each optional one.
    pub fn called(&self) -> impl Iterator<Item = &EdgeFn> {
        self.functions.iter().chain(self.type_fns.iter().flat_map(|f| f.functions))
    }
}
