//! The node instances the system itself makes of any type of value, as Rust values, placed as a
//! library's are ([`Pipeline::add`](super::Pipeline::add)): [`Split`] and [`Join`] (a value and its
//! pieces, one per member of a work group: [`crate::split`]), [`Write`] and [`Read`] (a value and
//! the raw stream it is written as: [`crate::stream`]). A library's own node of such a name goes
//! before.
//!
//! ```
//! use mr_core::pipeline::{Pipeline, generic::{Join, Split}};
//!
//! let s = Pipeline::default();
//! let whole = s.input("some category");
//! let cut = s.add(Split).by("some way").whole(whole);
//! s.output(s.add(Join).pieces(cut.pieces).whole);
//! assert_eq!(s.built().unwrap().instances[0].by.as_deref(), Some("some way"));
//! ```
use super::{Part, Typed};

/// The generic nodes: each one's module, value and name, the input it takes and the output it gives.
macro_rules! generic {
    ($($module:ident $value:ident $name:literal $doc:literal { $takes:ident } -> { $gives:ident })*) => {
        $(
            #[doc = $doc]
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub struct $value;

            impl Part for $value {
                type Is<'s> = $module::$value<'s>;
                fn name(&self) -> &'static str {
                    $name
                }
            }

            mod $module {
                use crate::pipeline::{Connects, NodeInstance, Placed, Untyped};

                // No node type: its edge type is what each node is made for.
                crate::roles! { in { $takes } out { $gives } }

                #[doc = concat!("A placed node instance: ", $doc)]
                #[derive(Clone, Copy)]
                pub struct $value<'s> {
                    instance: NodeInstance<'s>,
                    #[doc = concat!("What its output `", stringify!($gives), "` gives, of the type it is made for.")]
                    pub $gives: Untyped<'s>,
                }

                impl<'s> Placed<'s> for $value<'s> {
                    fn over(instance: NodeInstance<'s>) -> Self {
                        $value { instance, $gives: instance.gives_untyped(Out::$gives) }
                    }
                    fn instance(self) -> NodeInstance<'s> {
                        self.instance
                    }
                }

                crate::node_type!(@any $value);

                impl<'s> $value<'s> {
                    #[doc = concat!("Hands its input `", stringify!($takes), "` the value `from`, of any type.")]
                    #[track_caller]
                    pub fn $takes(self, from: impl Connects<'s>) -> Self {
                        self.instance.take(In::$takes, from.read());
                        self
                    }

                    /// Names the way it goes by, among those the type of its value states (else the
                    /// type's first): of a split or a join ([`crate::pipeline::NodeInstance::by`]).
                    #[track_caller]
                    pub fn by(self, algorithm: &str) -> Self {
                        self.instance.by(algorithm);
                        self
                    }

                    /// Names the type of its value, as an input node's is named
                    /// ([`crate::pipeline::NodeInstance::of`]).
                    #[track_caller]
                    pub fn of(self, ty: &str) -> Self {
                        self.instance.of(ty);
                        self
                    }
                }
            }
        )*

        /// The one named `name`, as the Rust value a pipeline places.
        pub fn typed(name: &str) -> Option<Typed> {
            let of = |value: &str, input, output| Typed {
                module: "mr_core::pipeline::generic",
                value: value.into(),
                inputs: vec![input],
                outputs: vec![output],
            };
            match name {
                $($name => Some(of(stringify!($value), stringify!($takes), stringify!($gives))),)*
                _ => None,
            }
        }

        /// The names of all.
        pub const NAMES: &[&str] = &[$($name),*];
    };
}

generic! {
    split Split "split" "Divides a value into the pieces of a work group's members." { whole } -> { pieces }
    join Join "join" "Joins the pieces a work group's members wrote into one value." { pieces } -> { whole }
    write Write "write" "Writes a value as a raw stream, by a way its type states." { value } -> { stream }
    read Read "read" "Reads a value back from the raw stream it was written as." { stream } -> { value }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every generic node there is to place is one the compiler makes, and no other.
    #[test]
    fn the_values_are_the_generic_nodes_the_compiler_makes() {
        let made = crate::split::GENERIC.iter().map(|g| g.0).chain(crate::stream::GENERIC);
        assert!(made.eq(NAMES.iter().copied()));
        for (part, name) in [(Split.name(), "split"), (Join.name(), "join"), (Write.name(), "write"), (Read.name(), "read")] {
            assert_eq!((part, typed(name).is_some()), (name, true));
        }
    }
}
