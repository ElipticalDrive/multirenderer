//! The nodes there are, as Rust values: per node type an enum of its nodes, any of them
//! ([`Nodes`]), and the node types ([`NodeTypes`]). A program places a node by its value
//! (`s.add(TYPE::NODE)`) and a component names its reference by one, so one misspelled does not
//! compile. A value's text is the node's name in the library ([`Part::name`]); text is resolved to
//! the value by `FromStr` ([`Nodes`], [`NodeTypes`]), which refuses one that names none, saying
//! the nearest there is.
//!
//! `build.rs` writes the list from the directories of the parts and the type each node states
//! (`pub type Is`): a node added is a value here with no line of its own.
use mr_core::structure::Part;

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

/// The one of `all`, each a `what`, whose name is `text`; refused where none is, with the nearest.
fn resolved<T: Copy>(what: &str, text: &str, all: &[T], name: impl Fn(T) -> &'static str) -> Result<T, String> {
    all.iter().copied().find(|t| name(*t) == text).ok_or_else(|| {
        let nearest = all.iter().map(|t| name(*t)).min_by_key(|n| apart(text, n));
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
