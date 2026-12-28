//! The two forms a node's function is written in, and the facts that follow from one
//! ([`Node::formed`]). A function giving a closure is asked once, with a shared reference to its
//! node instance, and what it gives is called at will until its caller ends: it writes nothing but
//! what it is handed. Over the items of a set it is handed a sink for each output it does not
//! return ([`Sink`]), and called once per item.
//! Any other is called one at a time, may write its node instance (where it takes it by `&mut`)
//! and gives its output's finished value, or none. Which of the two a function is its author's
//! signature says, read by the attribute on a node's functions; what one item of an output is the
//! output's edge type says, how many there are its port ([`Port::sized`]).
use super::role::unplaced;
use super::*;

/// How a function takes one of its inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Through the functions of its edge type: the provider's code may be compiled into the
    /// caller's.
    Functions,
    /// As its finished value.
    Value,
    /// As the set it runs over, each item by its index.
    Items,
}

/// How what a function puts into an output it does not return comes together there: the type of
/// the sink its closure is handed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sink {
    /// Landing at any index of the output's grid ([`Port::sized`]), several on one combined so
    /// ([`Nearest`], [`Unique`], [`Combined`]).
    Lands(Combine),
    /// Any number of items of a set ([`Emitted`]).
    Emits,
}

/// One function of a node as its signature says.
#[derive(Clone, Debug)]
pub struct Signature {
    /// The function's name.
    pub name: &'static str,
    /// Which of the two forms what it returns has: a closure, or a value. A value asked through
    /// functions called over its edges is a closure too ([`Node::formed`]).
    pub called: Called,
    /// The inputs it takes, by their roles' names, in the order of its parameters.
    pub takes: Vec<(&'static str, Asked)>,
    /// The outputs it gives, by their roles' names: the one it returns, if it returns one (no sink),
    /// then each it is handed a sink for.
    pub gives: Vec<(&'static str, Option<Sink>)>,
    /// Whether it may write its node instance.
    pub writes: bool,
    /// Whether what it gives, and writes there if it may, follows from its inputs alone, not from
    /// what a function before it wrote there.
    pub afresh: bool,
    /// Of one that may: that its state only chooses among samplings held equally good.
    pub chooses: Option<Samplings>,
    /// Whether it takes the extent of what it gives.
    pub extent: bool,
    /// Whether it takes the choices its inputs' offers make.
    pub choices: bool,
    /// The output, by its role's name, the parts of whose elements it takes, as a set, if it does.
    pub held: Option<&'static str>,
    /// Whether its code in the native API is written: of a signature alone, without a body, the
    /// function has code in the other APIs alone.
    pub native: bool,
    /// Whether it takes its node instance's [`Timer`], by which it asks to be called: one called one
    /// at a time.
    pub timer: bool,
    /// Whether it is told that readers begin over ([`crate::Anew`]): one called one at a time.
    pub anew: bool,
}

/// What the code of a function written in one of the two forms takes beside its inputs, after
/// its node instance: the choices its inputs' offers make, then the parts what it gives holds, then
/// the extent of what it gives. (One taking a timer is called with it by its node's own call alone.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Formed {
    /// The extent of what it gives.
    pub extent: bool,
    /// The choices its inputs' offers make.
    pub choices: bool,
    /// The parts what it gives on the output of this role holds, as a set.
    pub held: Option<&'static str>,
    /// Its node instance's timer.
    pub timer: bool,
    /// The native API whose code of it is its path alone: its node instance, which chooses by its
    /// knobs ([`Knobs::with`](fn@crate::Knobs::with)), whatever features it is made with.
    pub by_path: Option<&'static str>,
    /// Whether its signature takes that readers begin over ([`crate::Anew`]), called alone then
    /// too ([`crate::FnDecl::anew`]).
    pub anew: bool,
}

/// The edge type of the input of role `ROLE` (the role as a number) of the roles it is
/// implemented for, as their node type states it.
pub trait TakesEdge<const ROLE: usize> {
    /// What an edge to that input carries.
    type Edge;
}

/// The edge type of the output of role `ROLE` (the role as a number) of the roles it is
/// implemented for, as their node type states it.
pub trait GivesEdge<const ROLE: usize> {
    /// What an edge from that output carries.
    type Edge;
}

/// A node instance whose code is chosen by what its inputs offer: the choices it was made with.
pub trait Chooses {
    /// Its choices, in the order its node states them.
    fn choices(&self) -> AtRun;
}

/// A node instance giving a value whose elements hold what its readers read: the parts it was made
/// to give.
pub trait HoldsParts {
    /// The bits of those parts ([`Knobs::gives`](fn@crate::Knobs::gives)).
    fn held(&self) -> PartBits;
}

impl Node {
    /// It with the functions `forms`, the facts of each as its form says: written in the native
    /// API `api`, their code built together there `code` where they have one name for every node
    /// instance. A function has code in `api` and in every API the node states code for; one
    /// writing its node instance, which may well be done on the host for code elsewhere, only in
    /// those whose text has it (`$self.NAME`).
    ///
    /// A function giving a closure whose output's edge type has functions called over its edges
    /// gives those; one asking a set by the item runs over that set, a value it returns being one per
    /// item and what it puts into its sinks written as they say; any other closure is one value per
    /// cell of the output's grid ([`Port::sized`]). One called one at a time runs once a run, gives the output's value
    /// whole and writes its node's state where it may. Whoever does not write the state of a node
    /// that has some reads it; whoever writes it reads it too; neither where it says `afresh`. An
    /// input asked through its functions is called where its edge type has functions called over
    /// its edges, and is else read at the caller's own cell; a finished value is read anywhere. One
    /// whose signature stands without a body has code in the node's other APIs alone. One
    /// taking a timer has no code but in `api` and is not pure: what it gives depends on when it is
    /// called.
    pub fn formed(mut self, forms: Vec<Signature>, api: &'static str, code: Option<&'static str>) -> Node {
        self.code.extend(code.map(|code| (api, code)));
        let mut apis: Vec<&'static str> = self.code.iter().map(|(api, _)| *api).chain([api]).collect();
        apis.sort_unstable();
        apis.dedup();
        let holds_state = forms.iter().any(|f| f.writes);
        let texts = self.code.clone();
        let has = |of: &str, name: &str| {
            let named = format!("$self.{name}");
            let ends = |rest: &str| !rest.starts_with(|c: char| c == '_' || c.is_alphanumeric());
            texts.iter().any(|(a, text)| *a == of && text.split(&named).skip(1).any(ends))
        };
        for form in forms {
            let name = form.name;
            let port = |gives: &str| {
                let output = self.outputs.iter().find(|p| p.name == gives);
                output.unwrap_or_else(|| panic!("`{name}` gives `{gives}`, which is no output of its node"))
            };
            let returned: Vec<&Port> = form.gives.iter().filter(|g| g.1.is_none()).map(|g| port(g.0)).collect();
            assert!(returned.len() < 2, "`{name}` returns one value, and gives two outputs without a sink");
            let output = returned.first().copied();
            let items = form.takes.iter().find(|t| t.1 == Asked::Items).map(|t| t.0);
            assert!(items.is_some() || form.gives.iter().all(|g| g.1.is_none()), "`{name}` is handed a sink, and asks no set by the item");
            let called = output.is_some_and(|o| o.called().next().is_some());
            assert!(!(called && form.writes), "`{name}` gives functions called over the edges of an output, and may write its node instance: they are given by `&self`");
            assert!(!(called && items.is_some()), "`{name}` gives functions called over the edges of an output, and one value per item of a set");
            let closure = called || form.called == Called::Closure;
            assert!(closure || items.is_none(), "`{name}` asks a set by the item, and gives no closure of one");
            let extent = output.and_then(|o| o.extent);
            assert!(form.held.is_none_or(|of| port(of).parts.is_some()), "`{name}` takes the parts what it gives holds, and gives nothing whose type states parts");
            let (domain, how) = match (items, closure, called, extent) {
                (Some(set), ..) => (Domain::Items { input: unplaced(set) }, Out::One),
                (_, true, true, _) => (Domain::Open, Out::Callable),
                (_, true, false, Some(extent)) => (Domain::Grid(extent), Out::One),
                (_, true, false, None) => panic!("`{name}` gives a closure over the cells of an output whose port states no extent"),
                (_, false, _, Some(extent)) => (Domain::Once, Out::Whole(extent)),
                (_, false, _, None) => (Domain::Once, Out::One),
            };
            let written = |&(gives, sink): &(&'static str, Option<Sink>)| {
                let how = match sink {
                    None => how,
                    Some(Sink::Lands(combine)) => Out::Scatter(combine),
                    Some(Sink::Emits) => Out::Emit,
                };
                Write::Output { port: unplaced(gives), how }
            };
            let read = |(role, asked): &(&'static str, Asked)| {
                let input = self.inputs.iter().find(|p| p.name == *role);
                let input = input.unwrap_or_else(|| panic!("`{name}` takes `{role}`, which is no input of its node"));
                let how = match (asked, input.called().next().is_some()) {
                    (Asked::Functions, true) => Access::Calls,
                    (Asked::Items, _) => Access::AtOwn,
                    (Asked::Functions, false) if items.is_some() => {
                        panic!("`{name}` runs over the items of a set, and asks `{role}` at a cell of its own")
                    }
                    (Asked::Functions, false) if closure => Access::AtOwn,
                    (Asked::Functions, false) | (Asked::Value, _) => Access::AtAny,
                };
                Read::Input { input: unplaced(role), how }
            };
            self.functions.push(FnDecl {
                reads: (holds_state && !form.afresh).then_some(Read::State).into_iter().chain(form.takes.iter().map(read)).collect(),
                writes: form.writes.then_some(Write::State).into_iter().chain(form.gives.iter().map(written)).collect(),
                apis: apis.iter().copied().filter(|of| match (*of == api, form.timer || form.anew) {
                    (true, _) => form.native,
                    (false, alone) => !alone && (!form.writes || has(of, name)),
                }).collect(),
                chooses: form.chooses,
                pure: !form.timer,
                anew: form.anew,
                formed: Some(Formed { extent: form.extent, choices: form.choices, held: form.held, timer: form.timer, anew: form.anew, by_path: code.map(|_| api) }),
                ..FnDecl::new(name, domain)
            });
        }
        self
    }
}
