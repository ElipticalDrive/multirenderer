//! A number several nodes read, held by one node instance they ask: an edge type of one closure
//! taking nothing ([`edge!`]), and the node giving a knob of its own at an output of that type
//! ([`node!`]). A value read so is compiled as the reader's own knob would be.

/// `edge! { trait NAME { fn FUNCTION; } "CATEGORY", "WHAT IT SAYS", from "NODE" in "API" }`: all an
/// edge type of one held number states of itself: its closure ([`crate::formed::closure!`]), a
/// number as what answers it, `held`, the value of an edge holding one (for known answers), its
/// port, listing the node holding it, its dynamic code for the API named, and `edge_type`. It
/// states no empty value, so it is never carried late.
macro_rules! edge {
    ($(#[$doc:meta])* trait $name:ident { $(#[$does:meta])* fn $f:ident; } $category:literal, $says:literal, from $holder:literal in $api:literal) => {
        $crate::formed::closure! {
            $(#[$doc])*
            trait $name {
                $(#[$does])*
                fn $f() -> f32 => NUMBER;
            }
        }

        /// The number itself, as its holder gives it.
        impl $name for f32 {
            #[inline]
            fn $f(&self) -> f32 {
                *self
            }
        }

        /// The value of an edge holding `number`, for known answers.
        pub fn held(number: f32) -> Value {
            ::std::sync::Arc::new(number)
        }

        /// A port carrying it.
        pub fn port(role: impl ::mr_core::Role) -> ::mr_core::Port {
            ::mr_core::Port::of::<Value>(role.name()).modes(::mr_core::asking::Modes::SYNCHRONOUS).nothing_back()
                .code($api, concat!(module_path!(), "::{open}"))
                .functions(FUNCTIONS)
                .category(::mr_core::Category::new($category, $says))
                .generators(&[$holder])
        }

        pub fn edge_type() -> $crate::EdgeType {
            $crate::EdgeType::of(port)
        }
    };
}
pub(crate) use edge;

/// `node! { OUTPUT: EDGE_TYPE.FUNCTION = SETTING("KNOB", DEFAULT, RANGE, "DOC") in "NATIVE",
/// "SHADING" }`: all a node holding a number states: its knob (made by a function of
/// [`crate::setting`]), given at
/// `OUTPUT`, in the two APIs named, that of the host and that of shaders.
macro_rules! node {
    ($out:ident: $edge:ident.$f:ident = $setting:ident($knob:literal, $default:literal, $range:tt, $doc:literal) in $native:literal, $shading:literal) => {
        const WGSL: &str = concat!("fn $self.", stringify!($out), ".", stringify!($f), "() -> f32 { return $knob.", $knob, "; }");

        /// The node: the number.
        pub struct NodeInstance(f32);

        #[mr_macros::functions]
        impl NodeInstance {
            /// The number.
            #[function(gives = Out::$out)]
            #[inline]
            pub fn $out(&self) -> f32 {
                self.0
            }
        }

        pub fn node() -> ::mr_core::Node {
            NodeInstance::node($native, ::mr_core::Node {
                outputs: vec![$crate::edges::$edge::port(Out::$out)],
                knobs: vec![$crate::setting::$setting($knob, $default, $range, $doc)],
                code: vec![($shading, WGSL)],
                ..::mr_core::Node::new(::mr_core::instance_maker(|k| Box::new(NodeInstance(k.get($knob) as f32))))
            })
        }
    };
}
pub(crate) use node;

/// The known answer `of` asked with `value` at the input `port` of `node`.
#[cfg(test)]
pub(crate) fn asking(node: &mr_core::Node, mut of: mr_core::known::Known, port: &str, value: impl std::any::Any + Send + Sync + Clone) -> mr_core::known::Known {
    let at = node.inputs.iter().position(|i| i.name == port).unwrap_or_else(|| panic!("no input `{port}`"));
    of.runs.iter_mut().for_each(|run| run.inputs[at] = mr_core::known::given(value.clone()));
    of
}
