//! The nodes there are, as Rust values: per node type an enum of its nodes, any of them
//! ([`Nodes`]), and the node types ([`NodeTypes`]). A program places a node by its value
//! (`s.add(TYPE::NODE)`) and a component names its reference by one, so one misspelled does not
//! compile. A value's text is the node's name in the library ([`Part::name`]); text is resolved to
//! the value by `FromStr` ([`Nodes`], [`NodeTypes`]), which refuses one that names none, saying
//! the nearest there is.
//!
//! `build.rs` writes the list from the directories of the parts and the type each node states
//! (`pub type Is`): a node added is a value here with no line of its own.
use mr_core::structure::{Node, Part, resolved};

/// The enums of the node types listed: each type's module and name, and its nodes' names in the
/// library and as values.
macro_rules! nodes {
    ($($module:ident $ty:ident { $($name:ident $value:ident)* })*) => {
        $(
            #[doc = concat!("The nodes of the node type `", stringify!($module), "`.")]
            #[allow(clippy::enum_variant_names)]
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub enum $ty {
                $(
                    #[doc = concat!("The node `", stringify!($name), "`.")]
                    $value,
                )*
            }

            impl Part for $ty {
                // (By `super`: what names a node by its value runs no node type's code, as the
                // build tells it by the paths of the crate, `build/code.rs`.)
                type Is<'s> = super::nodes::$module::$ty<'s>;
                fn name(&self) -> &'static str {
                    match *self {
                        $($ty::$value => stringify!($name),)*
                    }
                }
            }
        )*

        /// Any node: what a text naming one is resolved to.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Nodes {
            $(
                #[doc = concat!("One of the node type `", stringify!($module), "`.")]
                $ty($ty),
            )*
        }

        impl Nodes {
            /// Every node, by its type.
            pub const ALL: &'static [Nodes] = &[$($(Nodes::$ty($ty::$value),)*)*];

            /// Its name in the library.
            pub fn name(self) -> &'static str {
                match self {
                    $(Nodes::$ty(n) => n.name(),)*
                }
            }

            /// Its node type.
            pub fn of(self) -> NodeTypes {
                match self {
                    $(Nodes::$ty(_) => NodeTypes::$ty,)*
                }
            }
        }

        /// The node types.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum NodeTypes {
            $(
                #[doc = concat!("The node type `", stringify!($module), "`.")]
                $ty,
            )*
        }

        impl NodeTypes {
            /// Every node type, by name.
            pub const ALL: &'static [NodeTypes] = &[$(NodeTypes::$ty,)*];

            /// Its name in the library.
            pub fn name(self) -> &'static str {
                match self {
                    $(NodeTypes::$ty => stringify!($module),)*
                }
            }
        }
    };
}
include!(concat!(env!("OUT_DIR"), "/nodes.rs"));

impl Nodes {
    /// It as a program names it, in this module: `TYPE::NODE`.
    pub fn value(self) -> String {
        // As `Debug` writes it: `TYPE(NODE)`.
        format!("{self:?}").replace('(', "::").replace(')', "")
    }
}

/// A node placed by it is of no stated type: it may be of any.
impl Part for Nodes {
    type Is<'s> = Node<'s>;
    fn name(&self) -> &'static str {
        Nodes::name(*self)
    }
}

impl std::str::FromStr for Nodes {
    type Err = String;
    fn from_str(text: &str) -> Result<Nodes, String> {
        resolved("node", text, Nodes::ALL, |n| n.name())
    }
}

impl std::str::FromStr for NodeTypes {
    type Err = String;
    fn from_str(text: &str) -> Result<NodeTypes, String> {
        resolved("node type", text, NodeTypes::ALL, |t| t.name())
    }
}
