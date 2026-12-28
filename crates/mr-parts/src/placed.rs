//! The placed node instances of the library's node types, a module per type: a struct with a method
//! per input and a field per output, by which a pipeline's source wires a node it placed by its value
//! ([`parts`](super::parts)). A contract only describes; what stands here the builder's
//! [`placed!`](mr_core::placed) writes from what each contract's `by_role!` hands it.
//!
//! `build.rs` writes the list from the directories of the node types: a type added has no line of
//! its own here.

/// The modules of the node types listed.
macro_rules! nodes {
    ($($module:ident $ty:ident { $($name:ident $value:ident)* })*) => {
        $(
            #[doc = concat!("A placed node of the node type `", stringify!($module), "`.")]
            pub mod $module {
                use super::super::nodes::$module::{In, Out, by_role};

                by_role! { mr_core::placed }
            }
        )*
    };
}
include!(concat!(env!("OUT_DIR"), "/nodes.rs"));
