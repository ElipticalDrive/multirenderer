//! Node types: what a node is to the checks, and the fields of its metadata.
use super::*;

/// What a node instance is to the checks of nodes ([`crate::scoring`]): the four meanings the
/// checks know. A node states its type ([`Node::is`](field@Node::is));
/// the checks compare each node instance with the reference it names, on inputs generators make,
/// open outputs turned into stored values by probes. A node type's metadata fields says which of
/// its values carry which of the other meanings ([`MetaValue::meaning`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meaning {
    /// A reference of its type: written for clarity, trusted through its known answers
    /// ([`crate::known`]) before anything is scored against it; it may also stand in for
    /// its outputs' types as an input of another check. A source (no inputs) has nothing to be
    /// compared with: its type's references are those of the node types its type declares
    /// ([`NodeType::checked_by`]), taking its outputs, which only probe that a value keeps its edge type's contract (the contract's
    /// test lives with the edge type), each element of their output zero words where kept,
    /// else a breach in its type's measure.
    Reference,
    /// One compared with the reference it names ([`Node::tested`](field@Node::tested)),
    /// or a source with those its type declares: no value of a form says so ([`crate::meta::means`]).
    Compared,
    /// Makes sampled values of its outputs' types for the checks, an input it has made by other
    /// generators (the hits of a query along a camera's rays); a knob
    /// `seed`, if declared, chooses the sample, and every run may give new values.
    Generator,
    /// Turns the value on the input it states ([`Node::probes`](field@Node::probes);
    /// mostly a type of open functions) into stored values by calling it at sampled points,
    /// the same points for the same knobs and grid size (a knob `seed`, if declared, chooses
    /// them). Placed with the node it probes, so it has code in every API it is offered
    /// for.
    Probe,
}

/// A value a field of a node type's metadata fields allows, and the meaning to the checks it
/// carries, if any.
#[derive(Clone, Copy, Debug)]
pub struct MetaValue {
    /// The value's name, as a node states it.
    pub name: &'static str,
    /// What it means to the checks, if anything.
    pub meaning: Option<Meaning>,
}

impl MetaValue {
    /// `reference`: a reference of its type ([`Meaning::Reference`]).
    pub const REFERENCE: MetaValue =
        MetaValue { name: "reference", meaning: Some(Meaning::Reference) };
    /// `generator`: makes sampled values for the checks ([`Meaning::Generator`]).
    pub(crate) const GENERATOR: MetaValue =
        MetaValue { name: "generator", meaning: Some(Meaning::Generator) };
    /// `probe`: turns an open value into stored values for the checks ([`Meaning::Probe`]).
    const PROBE: MetaValue = MetaValue { name: "probe", meaning: Some(Meaning::Probe) };
}

/// A field of a node type's metadata fields: every node of the type states one of its values, or
/// is given the field's default where the fields states one. One whose values carry meanings to the
/// checks is stated by the nodes that are one of these; one that is a subtype, by its type's
/// references.
#[derive(Clone, Copy, Debug)]
pub struct MetaField {
    /// The field's name.
    pub name: &'static str,
    /// What the field says of a node.
    pub doc: &'static str,
    /// The values it allows; none for a subtype ([`MetaField::subtype`]).
    pub values: &'static [MetaValue],
    /// The value a node not stating the field has, one of `values`; none: every node states
    /// it ([`crate::meta::fit`]). None for a subtype.
    pub default: Option<&'static str>,
    /// Whether the field is a subtype, a job of the type's: the type lists no values of it and no
    /// default; every reference states one, and the values that exist are those. A node naming its
    /// reference states none, its job being read from that one ([`crate::meta::job`]).
    pub subtype: bool,
}

impl MetaField {
    /// A field stating nothing: no name, doc or values, no default (a declaration states what
    /// differs: `..MetaField::NONE`, or `..Default::default()` outside a constant).
    pub const NONE: MetaField = MetaField { name: "", doc: "", values: &[], default: None, subtype: false };
}

impl Default for MetaField {
    fn default() -> MetaField {
        MetaField::NONE
    }
}

impl MetaField {
    /// The field `is` of a type whose nodes are references or compared with one, which state
    /// none, or generators an edge type supplies that make its values from others' for the checks.
    pub const IS_COMPARED: MetaField = MetaField {
        name: "is",
        doc: "A reference of the type, or a generator making values for the checks.",
        values: &[MetaValue::REFERENCE, MetaValue::GENERATOR],
        default: None,
        subtype: false,
    };
    /// The field `is` of a type no generator is of.
    pub const IS_REFERENCE: MetaField = MetaField {
        name: "is",
        doc: "A reference of the type.",
        values: &[MetaValue::REFERENCE],
        default: None,
        subtype: false,
    };
    /// The field `is` of a source's type: generators, or sources compared with the references
    /// of the types it is checked by ([`NodeType::checked_by`]), which state none.
    pub const IS_SOURCE: MetaField = MetaField {
        name: "is",
        doc: "A generator of sampled values for the checks.",
        values: &[MetaValue::GENERATOR],
        default: None,
        subtype: false,
    };
    /// The field `is` of a probe's type.
    pub const IS_PROBE: MetaField = MetaField {
        name: "is",
        doc: "A probe turning an open value into stored values for the checks.",
        values: &[MetaValue::PROBE],
        default: None,
        subtype: false,
    };
}

/// An edge type as a node type names it: its Rust type and that type's name.
#[derive(Clone, Copy, Debug)]
pub struct EdgeOf {
    /// The edge type's Rust type.
    pub ty: TypeId,
    /// Its name, for diagnostics.
    pub ty_name: &'static str,
}

impl EdgeOf {
    /// The edge type of Rust type `T`.
    pub fn of<T: Any>() -> EdgeOf {
        EdgeOf { ty: TypeId::of::<T>(), ty_name: std::any::type_name::<T>() }
    }
}

/// A role of an input of a node type: its name, and its edge type in every node having it.
#[derive(Clone, Copy, Debug)]
pub struct InputOf {
    /// Its role's name.
    pub name: &'static str,
    /// Its edge type.
    pub edge: EdgeOf,
}

impl InputOf {
    /// The input of the role named `name`, of the edge type `edge`.
    pub fn new(name: &'static str, edge: EdgeOf) -> InputOf {
        InputOf { name, edge }
    }
}

/// A role of an output of a node type, as [`InputOf`] is of an input.
#[derive(Clone, Copy, Debug)]
pub struct OutputOf {
    /// Its role's name.
    pub name: &'static str,
    /// Its edge type.
    pub edge: EdgeOf,
}

impl OutputOf {
    /// The output of the role named `name`, of the edge type `edge`.
    pub fn new(name: &'static str, edge: EdgeOf) -> OutputOf {
        OutputOf { name, edge }
    }
}

/// A node type, declared once as a library part: its contract, the roles of the inputs every
/// node of it requires and of the outputs every one gives, and those a node's other inputs
/// and outputs may have, in no order, each with its edge type ([`InputOf`], [`OutputOf`]), and the
/// fields of the metadata every node instance of it states ([`Node::meta`]). A node states which
/// type it is of ([`Node::is`](field@Node::is)), and names its ports by the type's roles;
/// one that does not fit is refused by the role's name ([`crate::meta::refused`]). Its
/// `Default` states nothing (no edge types, checks or fields): a declaration states what differs
/// (`..Default::default()`), its fields always: it offers a value carrying a meaning to the checks
/// (one of the fields `is`, such as [`MetaField::IS_COMPARED`]), else every node of the
/// type is refused ([`crate::meta::offers_meaning`]), so being unchecked is always stated, by a
/// value of the form carrying none.
#[derive(Clone, Debug, Default)]
pub struct NodeType {
    /// What the node type is.
    pub doc: &'static str,
    /// Which type it is, whatever its ports: the Rust type of its inputs' roles, which
    /// [`node_type!`](crate::node_type) declares with it (of one made by hand, any type of its
    /// own). One without is refused ([`crate::meta::refused`]).
    pub is: Option<TypeId>,
    /// The inputs every node of it requires: each has them, and needs them connected.
    pub inputs: Vec<InputOf>,
    /// The roles its nodes' other inputs may have: whether a node has an input of one,
    /// needs it ([`crate::Port::need`]) or takes a list of them is its own to say.
    pub input_roles: Vec<InputOf>,
    /// Groups of inputs, by name, expected to be of the same data (hits, and the query they were
    /// asked of): a check feeds the inputs of a group from one source ([`crate::scoring`]). An
    /// input stands in one group at most. This, [`NodeType::of`](field@NodeType::of) and
    /// [`NodeType::before`](field@NodeType::before) are stated of inputs every node requires and
    /// outputs every one gives; what is so of another a node states ([`crate::OwnFacts`]).
    pub same: Vec<Vec<&'static str>>,
    /// Per output, by name, the inputs its data comes from, by theirs (of hits, the query they were
    /// asked of, not the camera): what its identity is followed back through
    /// ([`crate::identity`]). Asked by [`NodeType::data_of`], which says where none need be stated.
    pub of: Vec<(&'static str, Vec<&'static str>)>,
    /// Inputs that are the value another input had in the run before, by name, each with that
    /// other one's (the hits of the run before, of the hits): a check feeds the first what the
    /// second was fed the run before ([`crate::scoring`]).
    pub before: Vec<(&'static str, &'static str)>,
    /// The outputs every node of it gives.
    pub outputs: Vec<OutputOf>,
    /// The roles its nodes' other outputs may have, as [`NodeType::input_roles`]. One is compared
    /// with nothing where the reference judging a node does not give it, which its score says
    /// ([`crate::scoring::Untested`]).
    pub output_roles: Vec<OutputOf>,
    /// On a source's type (no inputs): the node types whose references check that its outputs
    /// keep their contract; empty where none does, and on every other type.
    pub checked_by: Vec<CheckedBy>,
    /// Each corner case known to arise in it, with its possible answers: described here alone. One
    /// is added as a technique brings it up; that only known ones are listed is a known limit.
    pub cases: Vec<crate::Case>,
    /// The fields of the metadata every node of the type states; it offers a value carrying a
    /// meaning to the checks ([`crate::meta::offers_meaning`]).
    pub fields: &'static [MetaField],
}

impl NodeType {
    /// The inputs the data of its output `output` comes from: those it states
    /// ([`NodeType::of`](field@NodeType::of)), else its only input, or none where it has none.
    /// `None`: it has several and states nothing, refused where that output's data is asked for by a group of
    /// [`NodeType::same`](field@NodeType::same) ([`crate::meta::refused`]).
    pub fn data_of(&self, output: &str) -> Option<Vec<&'static str>> {
        let stated = self.of.iter().find(|(o, _)| *o == output).map(|(_, inputs)| inputs.clone());
        stated.or_else(|| Some(self.input_names()).filter(|all| all.len() < 2))
    }

    /// The names of the roles of its inputs, those of the required ones first.
    pub fn input_names(&self) -> Vec<&'static str> {
        self.all_inputs().map(|i| i.name).collect()
    }

    /// The roles of its inputs, those of the required ones first.
    pub fn all_inputs(&self) -> impl Iterator<Item = &InputOf> {
        self.inputs.iter().chain(&self.input_roles)
    }

    /// The edge type of its inputs of the role named `role`; none: it has no such role.
    pub fn input_edge(&self, role: &str) -> Option<EdgeOf> {
        self.all_inputs().find(|i| i.name == role).map(|i| i.edge)
    }

    /// The names of the roles of its outputs, those every node gives first.
    pub fn output_names(&self) -> Vec<&'static str> {
        self.all_outputs().map(|o| o.name).collect()
    }

    /// The roles of its outputs, those every node gives first.
    pub fn all_outputs(&self) -> impl Iterator<Item = &OutputOf> {
        self.outputs.iter().chain(&self.output_roles)
    }

    /// The edge type of its outputs of the role named `role`, as [`NodeType::input_edge`].
    pub fn output_edge(&self, role: &str) -> Option<EdgeOf> {
        self.all_outputs().find(|o| o.name == role).map(|o| o.edge)
    }
}

/// A node type whose references check the contract of a source, named by the edge types alone:
/// those it takes (the source's outputs) and gives.
#[derive(Clone, Debug)]
pub struct CheckedBy {
    /// The edge types it takes, in no order of ports: those of the outputs every such source
    /// gives.
    pub inputs: Vec<EdgeOf>,
    /// The edge types it gives.
    pub outputs: Vec<EdgeOf>,
}

/// Gives a node type's declaration.
pub type MakeNodeType = fn() -> NodeType;

/// Declares a node type, once: `node_type()` (its [`NodeType`]) and its roles ([`Role`](crate::Role)),
/// each a value of the enum `In`, of inputs, or `Out`, of outputs, with its edge type
/// ([`TakesEdge`](crate::TakesEdge), [`GivesEdge`](crate::GivesEdge)). It describes and no more:
/// `In` is the type's identity ([`NodeType::is`](field@crate::NodeType::is)), and `by_role!`, made
/// beside it, hands what it is and its roles to a macro of whoever writes code by their names (typed
/// methods to wire a node by, say).
///
/// `takes` names the inputs every node of the type requires and `gives` the outputs every one gives,
/// `roles` after either the roles a node's other inputs, or outputs, may have
/// ([`NodeType::input_roles`](field@crate::NodeType::input_roles)), each role with its edge type,
/// the same in every node. `same` lists the groups
/// of inputs expected to be of the same data ([`NodeType::same`](crate::NodeType::same)), `before`
/// each input that is another's value of the run before, as `input: that other`
/// ([`NodeType::before`](crate::NodeType::before)), `of` per output the inputs its data comes
/// from, as `output: [inputs]` ([`NodeType::of`](field@crate::NodeType::of)); the three speak of
/// roles of `takes` and `gives` alone, a node of its others ([`OwnFacts`](crate::OwnFacts)).
/// `checked_by` the node types checking a source's
/// contract ([`CheckedBy`](crate::CheckedBy)), each as `(what it takes) -> (what it gives)`,
/// `cases` its corner cases ([`Case`](crate::Case)).
///
/// A node names its ports by the roles, in what it declares and in its node instances' code. So a
/// node type is declared one to a module, and a role misspelled does not compile:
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
                is: Some(std::any::TypeId::of::<In>()),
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

        $crate::node_type!(@told ($) $doc $name
            { $($input: $takes,)* } { $($($own: $fits,)*)? } { $($output: $gives,)* } { $($($extra: $more,)*)? });
    };
    // `$d`: a dollar sign, for the macro made to state its own pattern by.
    (@told ($d:tt) $($told:tt)*) => {
        /// Hands the macro `then` what the node type is, its name and its roles, each with its edge
        /// type as written here (a path of this module's): the inputs every node has, those one may
        /// have, and the outputs likewise.
        #[allow(unused_macros)]
        macro_rules! by_role {
            ($d($d then:tt)+) => {
                $d($d then)+! { $($told)* }
            };
        }
        #[allow(unused_imports)]
        pub(crate) use by_role;
    };
}
