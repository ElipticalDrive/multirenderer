//! The two forms a node's function is written in, and the facts that follow from one
//! ([`Node::formed`]). A function giving a closure is asked once, with a shared reference to its
//! node instance, and what it gives is called at will until its caller ends: it writes nothing.
//! Any other is called one at a time, may write its node instance (where it takes it by `&mut`)
//! and gives its output's finished value, or none. Which of the two a function is its author's signature says, read by the attribute on a
//! node's functions; what one item of an output is the output's edge type says, how many there
//! are its port ([`Port::sized`]).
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
    /// The output it gives, by its role's name, if any.
    pub gives: Option<&'static str>,
    /// Whether it may write its node instance.
    pub writes: bool,
    /// Of one that may: whether what it writes there follows from its inputs alone, not from what
    /// it finds.
    pub afresh: bool,
    /// Of one that may: that its state only chooses among samplings held equally good.
    pub chooses: Option<Samplings>,
    /// Whether it takes the extent of what it gives.
    pub extent: bool,
    /// Whether it takes the choices its inputs' offers make.
    pub choices: bool,
    /// Whether it takes the parts what it gives holds, as a set.
    pub held: bool,
    /// Whether its code in the native API is written: of a signature alone, without a body, the
    /// function has code in the other APIs alone.
    pub native: bool,
    /// Whether it takes its node instance's [`Timer`], by which it asks to be called: one called one
    /// at a time.
    pub timer: bool,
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
    /// The parts what it gives holds, as a set.
    pub held: bool,
    /// Its node instance's timer.
    pub timer: bool,
    /// The native API whose code of it is its path alone: its node instance, which chooses by its
    /// knobs ([`Knobs::with`](fn@crate::Knobs::with)), whatever features it is made with.
    pub by_path: Option<&'static str>,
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
    /// gives those; any other closure is one value per cell of the output's grid
    /// ([`Port::sized`]). One called one at a time runs once a run, gives the output's value
    /// whole and writes its node's state where it may. Whoever does not write the state of a node
    /// that has some reads it; whoever writes it reads it too, but where it makes it afresh. An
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
            let output = form.gives.map(|gives| {
                let output = self.outputs.iter().find(|p| p.name == gives);
                output.unwrap_or_else(|| panic!("`{name}` gives `{gives}`, which is no output of its node"))
            });
            let called = output.is_some_and(|o| o.called().next().is_some());
            assert!(!(called && form.writes), "`{name}` gives functions called over the edges of an output, and may write its node instance: they are given by `&self`");
            let closure = called || form.called == Called::Closure;
            let extent = output.and_then(|o| o.extent);
            assert!(!form.held || output.is_some_and(|o| o.parts.is_some()), "`{name}` takes the parts what it gives holds, and gives nothing whose type states parts");
            let (domain, how) = match (closure, called, extent) {
                (true, true, _) => (Domain::Open, Out::Callable),
                (true, false, Some(extent)) => (Domain::Grid(extent), Out::One),
                (true, false, None) => panic!("`{name}` gives a closure over the cells of an output whose port states no extent"),
                (false, _, Some(extent)) => (Domain::Once, Out::Whole(extent)),
                (false, _, None) => (Domain::Once, Out::One),
            };
            let read = |(role, asked): &(&'static str, Asked)| {
                let input = self.inputs.iter().find(|p| p.name == *role);
                let input = input.unwrap_or_else(|| panic!("`{name}` takes `{role}`, which is no input of its node"));
                let how = match (asked, input.called().next().is_some()) {
                    (Asked::Functions, true) => Access::Calls,
                    (Asked::Functions, false) if closure => Access::AtOwn,
                    (Asked::Functions, false) | (Asked::Value, _) => Access::AtAny,
                };
                Read::Input { input: unplaced(role), how }
            };
            self.functions.push(FnDecl {
                reads: (holds_state && !form.afresh).then_some(Read::State).into_iter().chain(form.takes.iter().map(read)).collect(),
                writes: form.writes.then_some(Write::State).into_iter().chain(form.gives.map(|gives| Write::Output { port: unplaced(gives), how })).collect(),
                apis: apis.iter().copied().filter(|of| match (*of == api, form.timer) {
                    (true, _) => form.native,
                    (false, timer) => !timer && (!form.writes || has(of, name)),
                }).collect(),
                chooses: form.chooses,
                pure: !form.timer,
                formed: Some(Formed { extent: form.extent, choices: form.choices, held: form.held, timer: form.timer, by_path: code.map(|_| api) }),
                ..FnDecl::new(name, domain)
            });
        }
        self
    }
}
