//! Nodes placed as Rust values: a node type's inputs as methods, its outputs as fields, over the
//! calls the structure records ([`Structure`]); the parent module's documentation shows them.
use std::marker::PhantomData;

use super::{Definition, Gate, Group, How, Input, Node, Output, Place, Setting, Structure, Timing, says_how};
use crate::source::Call;

/// A type whose value, read as it stands, gives one of type `T`: each type its own, and a type
/// of members (stated beside it) each member's.
#[diagnostic::on_unimplemented(
    message = "an input taking `{T}` is given `{Self}`",
    label = "this gives `{Self}`",
    note = "an input is handed a value of its own edge type, or of a type of members holding it"
)]
pub trait Holds<T> {}

impl<T> Holds<T> for T {}

/// What an input whose edge type is its component's own may be handed: any value, marked or not.
/// The structure's compiling checks its type.
#[diagnostic::on_unimplemented(
    message = "an input is handed `{Self}`, no value of a structure",
    label = "not a value a node gives"
)]
pub trait Connects<'s> {
    /// It, as an edge records it.
    fn read(self) -> Read<'s>;
}

/// What an input taking a `T` may be handed: a value giving one, marked or not. A value of a
/// node or an input placed by name states no type here: the structure's compiling checks it.
#[diagnostic::on_unimplemented(
    message = "an input taking `{T}` is handed `{Self}`, no value of a structure",
    label = "not a value a node gives"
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
    Node(Node<'s>, &'static str),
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
            From::Node(node, port) => node.out(port),
        }
    }
}

/// What an output gives whose edge type is its component's own: handed to any input, its type
/// checked where the structure is compiled.
#[derive(Clone, Copy)]
pub struct Untyped<'s> {
    node: Node<'s>,
    port: &'static str,
}

impl<'s> std::convert::From<Untyped<'s>> for Output<'s> {
    fn from(given: Untyped<'s>) -> Output<'s> {
        given.node.out(given.port)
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
    /// The node `node`, of this type.
    fn over(node: Node<'s>) -> Self;
}

/// A component as a Rust value: what [`Structure::add`] places. A library's are the values of one
/// enum per node type.
pub trait Part {
    /// Its name in the library.
    fn name(&self) -> &'static str;
    /// A node of it: its node type's.
    type Is<'s>: Placed<'s>;
    /// The component this value is, where the program defines it
    /// ([`Conversion`](super::Conversion)); none: the library's of that name.
    fn defines(self) -> Option<Definition>
    where
        Self: Sized,
    {
        None
    }
}

impl Structure {
    /// A node: an instance of `part`, with its node type's inputs as methods and outputs as
    /// fields. One the program defines is defined by it: each value a component of its own.
    #[track_caller]
    pub fn add<P: Part>(&self, part: P) -> P::Is<'_> {
        let name = part.name();
        let name = part.defines().map_or(name, |own| self.define(name, own));
        P::Is::over(self.node(name))
    }
}

impl<'s> Input<'s> {
    /// Its value stated to be a `T`, so that it is handed only to inputs a `T` gives a value
    /// to; that its type is that one the structure's compiling checks.
    pub fn holding<T>(self) -> Given<'s, T> {
        Given { from: From::Input(self), ty: PhantomData }
    }
}

impl<'s> Node<'s> {
    /// What its output port `port` gives, a `T` as its node type says.
    pub fn gives<T>(self, port: &'static str) -> Given<'s, T> {
        Given { from: From::Node(self, port), ty: PhantomData }
    }

    /// What its output port `port` gives, of whatever type its component says.
    pub fn gives_untyped(self, port: &'static str) -> Untyped<'s> {
        Untyped { node: self, port }
    }
}

/// Declares a node type, once: `node_type()` (its [`NodeType`](crate::NodeType)) and a struct, a
/// placed node of the type, which is the type's identity, with a method per input and a field per
/// output, by their names, beside a node's own (`named`, `knob`, `choice`, `within`, `api`, `on`, `read`; a
/// port of such a name is refused by the compiler). `takes` names the inputs every component of the
/// type requires and `gives` the outputs every one gives, each with its edge type; `roles` after
/// either names the roles a component's other inputs, or outputs, may have, whose edge type each
/// component states itself ([`NodeType::input_roles`](field@crate::NodeType::input_roles)): their
/// methods take any value and their fields are given to any input, the type checked where the
/// structure is compiled. `same` lists the groups of inputs expected to be of the
/// same data ([`NodeType::same`](crate::NodeType::same)), `before` each input that is another's
/// value of the run before, as `input: that other`
/// ([`NodeType::before`](crate::NodeType::before)), `of` per output the inputs its data comes
/// from, as `output: [inputs]` ([`NodeType::of`](field@crate::NodeType::of)),
/// `hides` each feature hiding others or knobs, as `FEATURE: [those it hides]`
/// ([`NodeType::hides`](field@crate::NodeType::hides)),
/// `checked_by` the node types checking a source's
/// contract ([`CheckedBy`](crate::CheckedBy)), each as `(what it takes) -> (what it gives)`,
/// `cases` its corner cases ([`Case`](crate::Case)).
///
/// The names are the type's roles ([`Role`](crate::Role)), each a value of the enum `In`, of inputs, or
/// `Out`, of outputs, made beside `node_type()`: a component names its ports by them, in what it
/// declares and in its nodes' code. So a node type is declared one to a module, and one misspelled
/// does not compile:
///
/// ```
/// mod walk {
///     mr_core::node_type! {
///         Walk: "Walks.";
///         takes { rays: u32 }
///         roles { eye }
///         gives { hits: u64 }
///         form: &[mr_core::MetaField::IS_COMPARED],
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
///         roles { eye }
///         gives { hits: u64 }
///         form: &[mr_core::MetaField::IS_COMPARED],
///     }
/// }
/// # fn main() {
/// mr_core::Port::of::<u32>(walk::In::eyes);
/// # }
/// ```
#[macro_export]
macro_rules! node_type {
    (
        $name:ident: $doc:literal;
        takes { $($input:ident: $takes:ty),* $(,)? }
        $(roles { $($own:ident),* $(,)? })?
        $(same { $([$($of:ident),* $(,)?]),* $(,)? })?
        $(before { $($then:ident: $now:ident),* $(,)? })?
        gives { $($output:ident: $gives:ty),* $(,)? }
        $(roles { $($extra:ident),* $(,)? })?
        $(of { $($made:ident: [$($source:ident),* $(,)?]),* $(,)? })?
        $(hides { $($over:path: [$($under:path),* $(,)?]),* $(,)? })?
        $(checked_by { $(($($checks:ty),*) -> ($($finds:ty),*)),* $(,)? })?
        $(cases { $($case:expr),* $(,)? })?
        form: $form:expr $(,)?
    ) => {
        #[doc = $doc]
        pub fn node_type() -> $crate::NodeType {
            $crate::NodeType {
                doc: $doc,
                is: Some(std::any::TypeId::of::<$name<'static>>()),
                inputs: vec![$($crate::InputOf::new(stringify!($input), $crate::EdgeOf::of::<$takes>())),*],
                input_roles: vec![$($(stringify!($own)),*)?],
                same: vec![$($(vec![$(stringify!($of)),*]),*)?],
                of: vec![$($((stringify!($made), vec![$(stringify!($source)),*])),*)?],
                before: vec![$($((stringify!($then), stringify!($now))),*)?],
                hides: vec![$($(($over.name, vec![$($under.name),*])),*)?],
                outputs: vec![$($crate::OutputOf::new(stringify!($output), $crate::EdgeOf::of::<$gives>())),*],
                output_roles: vec![$($(stringify!($extra)),*)?],
                checked_by: vec![$($($crate::CheckedBy {
                    inputs: vec![$($crate::EdgeOf::of::<$checks>()),*],
                    outputs: vec![$($crate::EdgeOf::of::<$finds>()),*],
                }),*)?],
                cases: vec![$($($case),*)?],
                form: $form,
            }
        }

        $crate::roles!(@side In InputRole "an input" $($input)* $($($own)*)?);
        $crate::roles!(@side Out OutputRole "an output" $($output)* $($($extra)*)?);

        #[doc = concat!("A placed node: ", $doc)]
        #[derive(Clone, Copy)]
        pub struct $name<'s> {
            node: $crate::structure::Node<'s>,
            $(
                #[doc = concat!("What its output `", stringify!($output), "` gives.")]
                pub $output: $crate::structure::Given<'s, $gives>,
            )*
            $($(
                #[doc = concat!("What its output `", stringify!($extra), "` gives, where its component has it, of the type that says.")]
                pub $extra: $crate::structure::Untyped<'s>,
            )*)?
        }

        impl<'s> $crate::structure::Placed<'s> for $name<'s> {
            fn over(node: $crate::structure::Node<'s>) -> Self {
                $name { node, $($output: node.gives(stringify!($output)),)* $($($extra: node.gives_untyped(stringify!($extra)),)*)? }
            }
        }

        impl<'s> $name<'s> {
            $(
                #[doc = concat!("Hands its input `", stringify!($input), "` the value `from`.")]
                #[track_caller]
                pub fn $input(self, from: impl $crate::structure::Reads<'s, $takes>) -> Self {
                    self.node.take(stringify!($input), from.read());
                    self
                }
            )*

            $($(
                #[doc = concat!("Hands its input `", stringify!($own), "`, where its component has it, the value `from`.")]
                #[track_caller]
                pub fn $own(self, from: impl $crate::structure::Connects<'s>) -> Self {
                    self.node.take(stringify!($own), from.read());
                    self
                }
            )*)?

            /// Hands its input named `port` the value `from`: the edge between them.
            #[track_caller]
            pub fn read(self, port: &str, from: impl Into<$crate::structure::Output<'s>>) -> $crate::structure::Edge<'s> {
                self.node.read(port, from)
            }

            /// What its output named `port` gives.
            #[track_caller]
            pub fn out(self, port: &str) -> $crate::structure::Output<'s> {
                self.node.out(port)
            }

            /// Names it.
            #[track_caller]
            pub fn named(self, name: &str) -> Self {
                self.node.named(name);
                self
            }

            /// Sets its knob `name`.
            #[track_caller]
            pub fn knob(self, name: &str, value: impl Into<$crate::structure::Setting>) -> Self {
                self.node.knob(name, value);
                self
            }

            /// Gives it one more choice of one of its knobs ([`Node::choice`]($crate::structure::Node::choice)).
            #[track_caller]
            pub fn choice(self, choice: $crate::Choice) -> Self {
                self.node.choice(choice);
                self
            }

            /// Puts it on the unit `unit` (else it is on the default one).
            #[track_caller]
            pub fn within(self, unit: $crate::structure::Unit<'s>) -> Self {
                self.node.within(unit);
                self
            }

            /// States the API it runs in.
            #[track_caller]
            pub fn api(self, name: &str) -> Self {
                self.node.api(name);
                self
            }

            /// States its devices, among its unit's; several split it.
            #[track_caller]
            pub fn on(self, devices: &[&str]) -> Self {
                self.node.on(devices);
                self
            }
        }
    };
}
