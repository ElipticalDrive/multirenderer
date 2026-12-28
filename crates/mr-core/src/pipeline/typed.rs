//! Nodes placed as Rust values: a node type's inputs as methods, its outputs as fields, over the
//! calls the pipeline records ([`Pipeline`]); the parent module's documentation shows them.
use std::marker::PhantomData;

use super::{Definition, Gate, Group, How, Input, NodeInstance, Output, Place, Setting, Pipeline, Timing, says_how};
use crate::{Library, OutputRole, PortRole, source::Call};

/// A type whose value, read as it stands, gives one of type `T`: each type its own, and a type
/// of members (stated beside it) each member's.
#[diagnostic::on_unimplemented(
    message = "an input taking `{T}` is given `{Self}`",
    label = "this gives `{Self}`",
    note = "an input is handed a value of its own edge type, or of a type of members holding it"
)]
pub trait Holds<T> {}

impl<T> Holds<T> for T {}

/// What an input of a node made for any edge type ([`generic`](super::generic)) may be handed: any
/// value, marked or not. The pipeline's compiling checks its type.
#[diagnostic::on_unimplemented(
    message = "an input is handed `{Self}`, no value of a pipeline",
    label = "not a value a node instance gives"
)]
pub trait Connects<'s> {
    /// It, as an edge records it.
    fn read(self) -> Read<'s>;
}

/// What an input taking a `T` may be handed: a value giving one, marked or not. A value of a
/// node or an input placed by name states no type here: the pipeline's compiling checks it.
#[diagnostic::on_unimplemented(
    message = "an input taking `{T}` is handed `{Self}`, no value of a pipeline",
    label = "not a value a node instance gives"
)]
pub trait Reads<'s, T>: Connects<'s> {}

/// A value handed to an input, and how it is read.
pub struct Read<'s> {
    pub(super) from: Output<'s>,
    pub(super) how: How,
}

/// What an object gives, a value of type `T`.
pub struct Given<'s, T> {
    from: From<'s>,
    ty: PhantomData<fn() -> T>,
}

#[derive(Clone, Copy)]
enum From<'s> {
    Input(Input<'s>),
    NodeInstance(NodeInstance<'s>, PortRole),
}

impl<T> Clone for Given<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Given<'_, T> {}

impl<'s, T> std::convert::From<Given<'s, T>> for Output<'s> {
    fn from(given: Given<'s, T>) -> Output<'s> {
        match given.from {
            From::Input(input) => input.into(),
            From::NodeInstance(instance, port) => instance.out(port),
        }
    }
}

/// What an output of a node made for any edge type ([`generic`](super::generic)) gives: handed to any
/// input, its type checked where the pipeline is compiled.
#[derive(Clone, Copy)]
pub struct Untyped<'s> {
    instance: NodeInstance<'s>,
    port: PortRole,
}

impl<'s> std::convert::From<Untyped<'s>> for Output<'s> {
    fn from(given: Untyped<'s>) -> Output<'s> {
        given.instance.out(given.port)
    }
}

/// The value `value`, and how it is read.
#[derive(Clone)]
pub struct Marked<V> {
    value: V,
    how: How,
}

impl<V> Marked<V> {
    /// `set` made on it by the method `call`, saying what it names `of`.
    #[track_caller]
    fn said(mut self, call: Call, of: &str, set: impl FnOnce(&mut How)) -> Self {
        self.how.places.say(call, of, Place::of_caller());
        set(&mut self.how);
        self
    }

    /// Member `k` of the list input it is handed to ([`Port::list`](fn@crate::Port::list)).
    pub fn numbered(mut self, k: usize) -> Self {
        self.how.number = Some(k);
        self
    }

    says_how!(Self);
}

/// The methods marking a value.
macro_rules! marked {
    () => {
        /// It, `set` made on how it is read ([`Marked`]).
        #[track_caller]
        fn said(self, call: Call, of: &str, set: impl FnOnce(&mut How)) -> Marked<Self> {
            Marked { value: self, how: How::default() }.said(call, of, set)
        }

        /// It as member `k` of the list input it is handed to ([`Port::list`](fn@crate::Port::list)).
        pub fn numbered(self, k: usize) -> Marked<Self> {
            Marked { value: self, how: How { number: Some(k), ..How::default() } }
        }

        says_how!(Marked<Self>);
    };
}

impl<T> Given<'_, T> {
    marked!();
}

impl Untyped<'_> {
    marked!();
}

impl Output<'_> {
    marked!();
}

impl Input<'_> {
    marked!();
}

impl Group<'_> {
    marked!();
}

/// Values handed as they stand, unmarked; [`Reads`] of any `T` where the type is not stated.
macro_rules! connects {
    ($($of:ident)*) => {
        $(
            impl<'s> Connects<'s> for $of<'s> {
                fn read(self) -> Read<'s> {
                    Read { from: self.into(), how: How::default() }
                }
            }

            impl<'s, T> Reads<'s, T> for $of<'s> {}
        )*
    };
}

connects!(Untyped Output Input Group);

impl<'s, G> Connects<'s> for Given<'s, G> {
    fn read(self) -> Read<'s> {
        Read { from: self.into(), how: How::default() }
    }
}

impl<'s, T, G: Holds<T>> Reads<'s, T> for Given<'s, G> {}

impl<'s, V: Connects<'s>> Connects<'s> for Marked<V> {
    fn read(self) -> Read<'s> {
        Read { how: self.how, ..self.value.read() }
    }
}

impl<'s, T, V: Reads<'s, T>> Reads<'s, T> for Marked<V> {}

/// A placed node of one node type ([`node_type!`](crate::node_type) makes them).
pub trait Placed<'s>: Copy {
    /// The node instance `instance`, of this type.
    fn over(instance: NodeInstance<'s>) -> Self;
    /// It as a node of no stated type: its inputs and outputs named by any role, checked where the
    /// pipeline is compiled.
    fn instance(self) -> NodeInstance<'s>;
}

/// A node instance of a node whose node type no Rust value states.
impl<'s> Placed<'s> for NodeInstance<'s> {
    fn over(instance: NodeInstance<'s>) -> Self {
        instance
    }
    fn instance(self) -> NodeInstance<'s> {
        self
    }
}

/// A node as a Rust value: what [`Pipeline::add`] places. A library's are the values of one
/// enum per node type; [`parts!`](crate::parts) declares those of nodes listed elsewhere.
pub trait Part {
    /// Its name in the library.
    fn name(&self) -> &'static str;
    /// A node of it: its node type's.
    type Is<'s>: Placed<'s>;
    /// The node this value is, where the pipeline defines it
    /// ([`Conversion`](super::Conversion)); none: the library's of that name.
    fn defines(self) -> Option<Definition>
    where
        Self: Sized,
    {
        None
    }
}

/// The reference `reference`, a value of the enum of a node's own node type, as the node
/// names it ([`crate::Node::tested`]).
pub fn tested_by(reference: impl crate::pipeline::Part) -> Option<&'static str> {
    Some(reference.name())
}

/// Declares an enum whose values are nodes of no node type's own enum (planted by a test, say),
/// each by its name in the library it is compiled with: `NAME { VALUE = "its name", .. }`. A node
/// instance of one is a [`NodeInstance`], its inputs and outputs named by any role.
///
/// ```
/// mr_core::parts! { Walks { Some = "some_walk", Other = "other_walk" } }
/// mr_core::roles! { in { rays } out { hits } }
/// # fn main() {
/// let s = mr_core::Pipeline::default();
/// s.add(Walks::Some).read(In::rays, s.add(Walks::Other).out(Out::hits));
/// assert_eq!(s.built().unwrap().instances[1].node, "other_walk");
/// # }
/// ```
#[macro_export]
macro_rules! parts {
    ($(#[$about:meta])* $vis:vis $name:ident { $($value:ident = $text:literal),* $(,)? }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        $vis enum $name {
            $(
                #[doc = concat!("The node `", $text, "`.")]
                $value,
            )*
        }

        impl $crate::pipeline::Part for $name {
            type Is<'s> = $crate::pipeline::NodeInstance<'s>;
            fn name(&self) -> &'static str {
                match *self {
                    $($name::$value => $text,)*
                }
            }
        }
    };
}

/// The one of `all`, each a `what`, whose name is `text`: what text entering from outside a
/// pipeline (a file, a command) names. Refused where none is, with the nearest.
pub fn resolved<T: Clone>(what: &str, text: &str, all: &[T], name: impl Fn(&T) -> &'static str) -> Result<T, String> {
    all.iter().find(|t| name(t) == text).cloned().ok_or_else(|| {
        let nearest = all.iter().map(&name).min_by_key(|n| apart(text, n));
        format!("no {what} is named `{text}`{}", nearest.map_or(String::new(), |n| format!("; the nearest is `{n}`")))
    })
}

/// How many characters taken out, put in or replaced make `a` into `b`.
fn apart(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut before = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let replaced = before + usize::from(x != *y);
            before = row[j + 1];
            row[j + 1] = replaced.min(before + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

/// A node of a library as its name listed there tells it ([`Library::listing`]), of whatever node
/// type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listed(&'static str);

impl Part for Listed {
    type Is<'s> = NodeInstance<'s>;
    fn name(&self) -> &'static str {
        self.0
    }
}

impl Library {
    /// The node named by the text `name`, to be placed ([`Pipeline::add`]): for a pipeline made of
    /// what a library lists, or of text given to it; or the stem of siblings ([`Library::siblings`]).
    /// Refused where none is, with the nearest.
    pub fn listing(&self, name: &str) -> Result<Listed, String> {
        let stem = if self.listed(name).is_none() { self.siblings(name).first().and_then(|c| c.stem) } else { None };
        stem.map_or_else(|| resolved("node", name, self.nodes(), |c| c.0).map(|c| Listed(c.0)), |stem| Ok(Listed(stem)))
    }
}

impl Pipeline {
    /// A node instance: an instance of `part`, with its node type's inputs as methods and outputs
    /// as fields. One the pipeline defines is defined by it: each value a node of its own.
    #[track_caller]
    pub fn add<P: Part>(&self, part: P) -> P::Is<'_> {
        let name = part.name();
        let name = part.defines().map_or(name, |own| self.define(name, own));
        P::Is::over(self.instance(name))
    }
}

impl<'s> Input<'s> {
    /// Its value stated to be a `T`, so that it is handed only to inputs a `T` gives a value
    /// to; that its type is that one the pipeline's compiling checks.
    pub fn holding<T>(self) -> Given<'s, T> {
        Given { from: From::Input(self), ty: PhantomData }
    }
}

impl<'s> NodeInstance<'s> {
    /// What its output of the role `port` gives, a `T` as its node type says.
    pub fn gives<T>(self, port: impl OutputRole) -> Given<'s, T> {
        Given { from: From::NodeInstance(self, PortRole::of(port.name())), ty: PhantomData }
    }

    /// What its output of the role `port` gives, of whatever type the node is made for.
    pub fn gives_untyped(self, port: impl OutputRole) -> Untyped<'s> {
        Untyped { instance: self, port: PortRole::of(port.name()) }
    }
}

/// Declares a node type, once: `node_type()` (its [`NodeType`](crate::NodeType)) and a struct, a
/// placed node instance of the type, which is the type's identity, with a method per input and a
/// field per output, by their names, beside a node instance's own (`named`, `knob`, `choice`,
/// `within`, `api`, `on`, `read`; a port of such a name is refused by the compiler). `takes` names
/// the inputs every node of the type requires and `gives` the outputs every one gives, `roles`
/// after either the roles a node's other inputs, or outputs, may have
/// ([`NodeType::input_roles`](field@crate::NodeType::input_roles)), each role with its edge type,
/// the same in every node: a value of another is refused by the compiler. `same` lists the groups
/// of inputs expected to be of the same data ([`NodeType::same`](crate::NodeType::same)), `before`
/// each input that is another's value of the run before, as `input: that other`
/// ([`NodeType::before`](crate::NodeType::before)), `of` per output the inputs its data comes
/// from, as `output: [inputs]` ([`NodeType::of`](field@crate::NodeType::of)); the three speak of
/// roles of `takes` and `gives` alone, a node of its others ([`OwnFacts`](crate::OwnFacts)).
/// `checked_by` the node types checking a source's
/// contract ([`CheckedBy`](crate::CheckedBy)), each as `(what it takes) -> (what it gives)`,
/// `cases` its corner cases ([`Case`](crate::Case)).
///
/// The names are the type's roles ([`Role`](crate::Role)), each a value of the enum `In`, of inputs, or
/// `Out`, of outputs, made beside `node_type()`: a node names its ports by them, in what it
/// declares and in its node instances' code. So a node type is declared one to a module, and one
/// misspelled does not compile:
///
/// ```
/// mod walk {
///     mr_core::node_type! {
///         Walk: "Walks.";
///         takes { rays: u32 }
///         roles { eye: f32 }
///         gives { hits: u64 }
///         fields: &[mr_core::MetaField::IS_COMPARED],
///     }
/// }
/// # fn main() {
/// use mr_core::{Port, Role};
/// assert_eq!([Port::of::<u32>(walk::In::eye.name()).name, walk::Out::hits.name()], ["eye", "hits"]);
/// # }
/// ```
///
/// ```compile_fail,E0599
/// mod walk {
///     mr_core::node_type! {
///         Walk: "Walks.";
///         takes { rays: u32 }
///         roles { eye: f32 }
///         gives { hits: u64 }
///         fields: &[mr_core::MetaField::IS_COMPARED],
///     }
/// }
/// # fn main() {
/// mr_core::Port::of::<u32>(walk::In::eyes);
/// # }
/// ```
///
/// Nor does a value handed to a role of another edge type, whether every node has it or not:
///
/// ```
/// mod walk {
///     mr_core::node_type! {
///         Walk: "Walks.";
///         takes { rays: u32 }
///         roles { eye: f32, last: u64 }
///         gives { hits: u64 }
///         fields: &[mr_core::MetaField::IS_COMPARED],
///     }
/// }
/// # fn main() {}
/// fn itself(w: walk::Walk) {
///     w.last(w.hits.late());
/// }
/// ```
///
/// ```compile_fail,E0277
/// mod walk {
///     mr_core::node_type! {
///         Walk: "Walks.";
///         takes { rays: u32 }
///         roles { eye: f32, last: u64 }
///         gives { hits: u64 }
///         fields: &[mr_core::MetaField::IS_COMPARED],
///     }
/// }
/// # fn main() {}
/// fn itself(w: walk::Walk) {
///     w.eye(w.hits.late());
/// }
/// ```
#[macro_export]
macro_rules! node_type {
    (
        $name:ident: $doc:literal;
        takes { $($input:ident: $takes:ty),* $(,)? }
        $(roles { $($own:ident: $fits:ty),* $(,)? })?
        $(same { $([$($of:ident),* $(,)?]),* $(,)? })?
        $(before { $($then:ident: $now:ident),* $(,)? })?
        gives { $($output:ident: $gives:ty),* $(,)? }
        $(roles { $($extra:ident: $more:ty),* $(,)? })?
        $(of { $($made:ident: [$($source:ident),* $(,)?]),* $(,)? })?
        $(checked_by { $(($($checks:ty),*) -> ($($finds:ty),*)),* $(,)? })?
        $(cases { $($case:expr),* $(,)? })?
        fields: $fields:expr $(,)?
    ) => {
        #[doc = $doc]
        pub fn node_type() -> $crate::NodeType {
            $crate::NodeType {
                doc: $doc,
                is: Some(std::any::TypeId::of::<$name<'static>>()),
                inputs: vec![$($crate::InputOf::new(stringify!($input), $crate::EdgeOf::of::<$takes>())),*],
                input_roles: vec![$($($crate::InputOf::new(stringify!($own), $crate::EdgeOf::of::<$fits>())),*)?],
                same: vec![$($(vec![$(stringify!($of)),*]),*)?],
                of: vec![$($((stringify!($made), vec![$(stringify!($source)),*])),*)?],
                before: vec![$($((stringify!($then), stringify!($now))),*)?],
                outputs: vec![$($crate::OutputOf::new(stringify!($output), $crate::EdgeOf::of::<$gives>())),*],
                output_roles: vec![$($($crate::OutputOf::new(stringify!($extra), $crate::EdgeOf::of::<$more>())),*)?],
                checked_by: vec![$($($crate::CheckedBy {
                    inputs: vec![$($crate::EdgeOf::of::<$checks>()),*],
                    outputs: vec![$($crate::EdgeOf::of::<$finds>()),*],
                }),*)?],
                cases: vec![$($($case),*)?],
                fields: $fields,
            }
        }

        $crate::roles!(@side In InputRole "an input" $($input)* $($($own)*)?);
        $crate::roles!(@side Out OutputRole "an output" $($output)* $($($extra)*)?);

        $(impl $crate::TakesEdge<{ In::$input as usize }> for In { type Edge = $takes; })*
        $($(impl $crate::TakesEdge<{ In::$own as usize }> for In { type Edge = $fits; })*)?
        $(impl $crate::GivesEdge<{ Out::$output as usize }> for Out { type Edge = $gives; })*
        $($(impl $crate::GivesEdge<{ Out::$extra as usize }> for Out { type Edge = $more; })*)?

        #[doc = concat!("A placed node instance: ", $doc)]
        #[derive(Clone, Copy)]
        pub struct $name<'s> {
            instance: $crate::pipeline::NodeInstance<'s>,
            $(
                #[doc = concat!("What its output `", stringify!($output), "` gives.")]
                pub $output: $crate::pipeline::Given<'s, $gives>,
            )*
            $($(
                #[doc = concat!("What its output `", stringify!($extra), "` gives, where its node has it.")]
                pub $extra: $crate::pipeline::Given<'s, $more>,
            )*)?
        }

        impl<'s> $crate::pipeline::Placed<'s> for $name<'s> {
            fn over(instance: $crate::pipeline::NodeInstance<'s>) -> Self {
                $name { instance, $($output: instance.gives(Out::$output),)* $($($extra: instance.gives(Out::$extra),)*)? }
            }
            fn instance(self) -> $crate::pipeline::NodeInstance<'s> {
                self.instance
            }
        }

        $crate::node_type!(@any $name);

        impl<'s> $name<'s> {
            $(
                #[doc = concat!("Hands its input `", stringify!($input), "` the value `from`.")]
                #[track_caller]
                pub fn $input(self, from: impl $crate::pipeline::Reads<'s, $takes>) -> Self {
                    self.instance.take(In::$input, $crate::pipeline::Connects::read(from));
                    self
                }
            )*

            $($(
                #[doc = concat!("Hands its input `", stringify!($own), "`, where its node has it, the value `from`.")]
                #[track_caller]
                pub fn $own(self, from: impl $crate::pipeline::Reads<'s, $fits>) -> Self {
                    self.instance.take(In::$own, $crate::pipeline::Connects::read(from));
                    self
                }
            )*)?
        }
    };
    // What a placed node of any type has, whatever its roles.
    (@any $name:ident) => {
        impl<'s> $name<'s> {
            /// It as a node of no stated type: its inputs and outputs named by any role, checked
            /// where the pipeline is compiled.
            pub fn instance(self) -> $crate::pipeline::NodeInstance<'s> {
                self.instance
            }

            /// Hands its input `port` the value `from`: the edge between them.
            #[track_caller]
            pub fn read(self, port: In, from: impl Into<$crate::pipeline::Output<'s>>) -> $crate::pipeline::Edge<'s> {
                self.instance.read(port, from)
            }

            /// What its output `port` gives.
            #[track_caller]
            pub fn out(self, port: Out) -> $crate::pipeline::Output<'s> {
                self.instance.out(port)
            }

            /// Names it.
            #[track_caller]
            pub fn named(self, name: &str) -> Self {
                self.instance.named(name);
                self
            }

            /// Sets its knob `name`.
            #[track_caller]
            pub fn knob(self, name: &str, value: impl Into<$crate::pipeline::Setting>) -> Self {
                self.instance.knob(name, value);
                self
            }

            /// Gives it one more choice of one of its knobs
            /// ([`NodeInstance::choice`]($crate::pipeline::NodeInstance::choice)).
            #[track_caller]
            pub fn choice(self, choice: $crate::Choice) -> Self {
                self.instance.choice(choice);
                self
            }

            /// Puts it on the unit `unit` (else it is on the default one).
            #[track_caller]
            pub fn within(self, unit: $crate::pipeline::Unit<'s>) -> Self {
                self.instance.within(unit);
                self
            }

            /// States the API it runs in.
            #[track_caller]
            pub fn api(self, name: &str) -> Self {
                self.instance.api(name);
                self
            }

            /// States its devices, among its unit's; several split it.
            #[track_caller]
            pub fn on(self, devices: &[&str]) -> Self {
                self.instance.on(devices);
                self
            }
        }
    };
}
