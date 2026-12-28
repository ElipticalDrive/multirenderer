//! Ports: what a node's inputs and outputs carry, what a node instance needs of them and the
//! features they exist only with.
use super::*;

/// A value on an edge, as the system holds it. Its concrete type is the port's carried type.
pub type Value = Box<dyn Any + Send + Sync>;

/// An input or output of a node. Two ports match when they carry the same Rust type; each
/// edge type defines the carried type of its values (an `Arc` of a trait object for a type of
/// open functions, a stored form for a grid or a set of items). Edge types give constructors
/// that also say what code of each API needs of the type ([`Port::code`], [`Port::stored`]).
#[derive(Clone, Debug)]
pub struct Port {
    /// The port's name on its node.
    pub name: &'static str,
    /// The Rust type the port carries; ports match when these are equal.
    pub ty: TypeId,
    /// The carried type's name, for diagnostics.
    pub ty_name: &'static str,
    /// Per API, the declarations code using values of this type needs: its type's own, stated
    /// before the type's parts ([`Port::parts`](fn@Port::parts)).
    pub code: Vec<(&'static str, &'static str)>,
    /// Per API, the declarations this port states beyond its type's, a type with parts: stated
    /// after them, kept whatever parts it holds ([`Port::holding`]).
    pub own_code: Vec<(&'static str, &'static str)>,
    /// The type's stored form, if it has one: values as words, how they cross between
    /// devices and how code of an API that holds words sees them. Of a node's port as
    /// declared, ask [`Port::stored_form`]: a port standing as one member has none of its own.
    /// This field is the form of a port of a plan, whose members are ports of their own.
    pub stored: Option<Stored>,
    /// The ways its type states for values of it to divide into pieces and join back
    /// ([`crate::Split`], or by its stored form), each of a name of its own; a pipeline names one
    /// where it splits ([`crate::pipeline::NodeInstance::by`]), and the first is the type's
    /// default. None: a value of it is not split.
    pub splittings: Vec<crate::Splitting>,
    /// The ways its type states of its own for a value to become a raw stream and be read back
    /// ([`crate::Way`]); with the one its stored form gives, [`Port::ways`].
    pub streamings: Vec<crate::Streaming>,
    /// Why no value of its type is sent, where nothing else it states says how or why
    /// ([`Port::unsent`]): stated by the edge type ([`Port::never_sent`]).
    pub never_sent: Option<&'static str>,
    /// For a type of open functions answering with elements of a stored type (a ray query's
    /// hits): the stored form of a container of them, so code names the element as a stored
    /// port's (its declarations are the port's).
    pub element: Option<Stored>,
    /// For an input: whether the node needs it connected.
    pub need: Need,
    /// For an optional input existing only with a feature: whether its node does the feature
    /// without it too ([`Port::spare`](fn@Port::spare)). Of any other such input the feature needs
    /// it: left unconnected, its node does not support the feature ([`crate::features`]).
    pub spare: bool,
    /// The modes of its type's edges ([`Port::modes`](fn@Port::modes)); none stated: the library
    /// refuses the type.
    pub modes: Option<crate::asking::Modes>,
    /// For an input: whether its node reads the number beside its value
    /// ([`Port::reads_number`](fn@Port::reads_number)).
    pub reads_number: bool,
    /// For an input: the input (by name) whose value of the same run it holds where no value came
    /// before, over a late edge or an iterated one ([`Port::starts_as`](fn@Port::starts_as));
    /// none: over a late edge the empty value of its type, and no iterated edge feeds it.
    pub starts_as: Option<&'static str>,
    /// For an input: the output (by name) of its node that the system keeps on disk and gives back
    /// here ([`Port::kept_as`](fn@Port::kept_as)); no edge enters it.
    pub kept_as: Option<&'static str>,
    /// For an input: the output (by name) of its own node that it reads
    /// ([`Port::reads_own`](fn@Port::reads_own)), by an asynchronous edge the system makes; no
    /// edge of a pipeline enters it.
    pub reads_own: Option<&'static str>,
    /// For an input: whether it is a list ([`Port::list`](fn@Port::list)).
    pub list: bool,
    /// Regions of its type's values ([`Region`]): on an input, the node accepts only values
    /// inside each region whose knob setting it is made with; on an output, it gives only
    /// values inside each region whose knob setting it is made with.
    pub within: Vec<Within>,
    /// On an input, what its node does where a check of its type's data finds something
    /// ([`Port::goes_on`], [`Port::stops_at`]), or that it is not asked ([`Port::leaves_out`]).
    pub on_broken: Vec<(crate::DataCheck, crate::OnBroken)>,
    /// For a type of members: the checks of two of them where they meet ([`crate::Meets`]).
    pub meets: &'static [crate::Meets],
    /// The optional functions its type states ([`TypeFn`]), stated by the edge type.
    pub type_fns: Vec<TypeFn>,
    /// The functions called over its type's edges that every provider gives ([`EdgeFn`]), stated by
    /// the edge type; with those of the optional ones, [`Port::called`].
    pub functions: &'static [EdgeFn],
    /// For an output of one value per cell of a grid: the grid's extent, how many cells there
    /// are ([`Port::sized`]). What one cell is its type says; a function giving the output in
    /// one of the two forms ([`crate::Signature`]) runs over it.
    pub extent: Option<GridSize>,
    /// For an output of items emitted: whether they are work that ends when fed back
    /// ([`Port::work`](fn@Port::work)).
    pub work: bool,
    /// For an output: the optional functions of its type its node gives itself (the others
    /// are its type's default where a reader calls them).
    pub offers: Vec<&'static str>,
    /// For an input: the optional functions of its type its node's code depends on, and how
    /// ([`Use`]).
    pub uses: Vec<(&'static str, Use)>,
    /// For a type of open functions: its empty value, if the type states one ([`Empty`]).
    pub empty: Option<Empty>,
    /// The features it exists only with ([`Feature`]), all of them together; none: always. An
    /// input not bound, an output not written, a function writing only such outputs not built
    /// or called, where one of them is off for the node.
    pub only_with: Vec<Feature>,
    /// For an output: the inputs (by name) whose features it carries: it supports every
    /// feature the value bound to one of them supports. Of an input whose type states parts of
    /// the same names (its own type, or another), it also passes on the demand for parts
    /// ([`Parts`]): what its readers read, the input must hold.
    pub carries: Vec<&'static str>,
    /// The parts its type states that providers give on demand ([`Parts`]), stated by the
    /// edge type.
    pub parts: Option<Parts>,
    /// The parts of its type it holds, as bits, as [`Port::holding`] made it; 0: none, the type
    /// as declared.
    pub held: crate::PartBits,
    /// For an input: the parts of its type (by name) the node reads, each always or only with
    /// one of the node's own features on.
    pub reads: Vec<(&'static str, Option<Feature>)>,
    /// For an input: of the parts it reads, those read only while what reaches its node from the
    /// input nodes says so, all of what is listed ([`Port::reads_while`](fn@Port::reads_while)).
    pub only_while: Vec<(&'static str, &'static [Said])>,
    /// For an input the node can do without ([`Port::spare`](field@Port::spare)): what the input nodes
    /// say, all of it, while it cannot ([`Port::needed_while`](fn@Port::needed_while)); none: it always can.
    pub needed_while: &'static [Said],
    /// For an output: the parts of its type (by name) its node gives on demand, beside those
    /// it carries ([`Port::carries`](field@Port::carries)); a part held and not given is its
    /// type's value of none, and a reader reading it is refused ([`crate::parts`]).
    pub gives: Vec<&'static str>,
    /// The category of information its type carries, as its edge type declares it
    /// ([`Category`]); none: not declared.
    pub category: Option<Category>,
    /// For an output of a reference: the output (by name) of the same type whose truth it
    /// gives: what that output's contract approximates, worked without the contract's rounding.
    /// It is no part of the node instance's type; a node compared with the reference is held to
    /// the contract and scored against the truth beside it ([`crate::scoring::TRUTH`]). For an
    /// output of a generator: the output whose value approximates it, so a check knows the truth of
    /// what it feeds ([`Port::towards`](field@Port::towards)).
    pub truth_of: Option<&'static str>,
    /// For an output: the input (by name) of its type whose truth it is made to come nearer to
    /// than that input is. A check then feeds that input by the generators giving the truth of
    /// what they give too ([`Port::truth_of`](field@Port::truth_of)), which feed no other input, and
    /// measures how far the output and the input each are from it ([`crate::scoring::Towards`]):
    /// a measurement beside the comparison with the reference, failing nothing.
    pub towards: Option<&'static str>,
    /// For an output: whether its values are labelled ([`Port::labelled`](fn@Port::labelled)).
    pub labelled: bool,
    /// Where its type's values are changes ([`Port::changes`](fn@Port::changes)), how they
    /// join: a part reading it less often than they are made receives every one, in order, none
    /// twice.
    pub changes: Option<ChangesJoin>,
    /// What its receivers say back over an edge of its type, as the type states it
    /// ([`Port::back`](fn@Port::back), [`Port::nothing_back`]).
    pub back: SaidBack,
    /// Where its type is answered back: by what strategies any receiver of it may ask, and what runs
    /// them ([`Port::asked_by`](fn@Port::asked_by)).
    pub asked_by: Option<fn() -> AskedBy>,
    /// For an input of a type answered back: how it has its part in that ([`Receiver`]).
    pub receiver: Option<Receiver>,
    /// For an output: the port of its node over whose edge it is said to the other side
    /// ([`Port::says`](fn@Port::says)).
    pub says: Option<&'static str>,
    /// For an input: the port of its node over whose edge the other side says it
    /// ([`Port::hears`](fn@Port::hears)).
    pub hears: Option<&'static str>,
    /// For an input that hears: it holds what is asked in every run while that stands
    /// ([`Port::standing_asked`]).
    pub holds_asked: bool,
    /// Where values of its type are said by several makers at once: how those of one moment, one of
    /// each, are one value ([`Port::together`](fn@Port::together)).
    pub together: Option<ChangesJoin>,
    /// The field of its type's stored form holding which run a value is of
    /// ([`Port::numbered`](fn@Port::numbered)).
    pub numbered: Option<&'static str>,
    /// Whether a pipeline has one input node of its type and no second
    /// ([`Port::one_input`](fn@Port::one_input)).
    pub one_input: bool,
    /// The generators its type supplies, by name (nodes meaning
    /// [`crate::Meaning::Generator`]), stated by the edge type and nowhere else: all that a
    /// check feeds an input of the type, so a part added to the library feeds nobody until a
    /// type lists it. Of those giving what the input reads, the first is its reference
    /// generator, feeding it in every run, each other tried in a run of its own
    /// ([`crate::scoring`]). One may be made from other generators' values (the hits of a query
    /// along a camera's rays).
    pub generators: &'static [&'static str],
    /// For a type with parts: those it gives itself of a value whose provider does not give
    /// them, and how ([`Follows`]), stated by the edge type.
    pub follows: Option<Follows>,
    /// For an output: whether its node instance only hands on a value written before
    /// (an input node, a gate, an arrival): the system's own say so, no node of a library.
    pub handed_on: bool,
}

/// The category of information an edge type carries, as the user sees it (not its Rust type):
/// a name and one sentence saying what it is, declared once by the edge type with its port
/// ([`Port::category`](field@Port::category)). A container type's category is of its
/// element's ([`Category::of`]): its name is the container's, "of", and the element's. It
/// declares, knowing no node, the kinds of information its values carry ([`InformationKind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Category {
    /// The category's own name (for a container, without its element's).
    pub name: &'static str,
    /// What the category is, in one sentence.
    pub doc: &'static str,
    /// For a container type: its element's category.
    pub of: Option<&'static Category>,
    /// The kinds of information its values carry (a container's: these and its element's).
    pub kinds: &'static [InformationKind],
}

/// A kind of information values of a type carry, declared by the library: a name and what it
/// is. An edge type's category declares the kinds its values carry ([`Category::carrying`]), a
/// feature the kinds it concerns ([`Feature::concerns`](field@Feature::concerns)); an output is
/// asked a feature only by a reader whose type carries a kind it concerns ([`crate::features`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InformationKind {
    /// The kind's name.
    pub name: &'static str,
    /// What the kind is.
    pub doc: &'static str,
}

impl Category {
    /// A category named `name` saying `doc`, carrying no kind of information.
    pub const fn new(name: &'static str, doc: &'static str) -> Category {
        Category { name, doc, of: None, kinds: &[] }
    }
    /// This category, its values carrying the kinds of information `kinds`.
    pub const fn carrying(self, kinds: &'static [InformationKind]) -> Category {
        Category { kinds, ..self }
    }
    /// Whether its values carry kind `kind`: its own kinds or, for a container, its element's.
    pub fn carries(&self, kind: &InformationKind) -> bool {
        self.kinds.contains(kind) || self.of.is_some_and(|e| e.carries(kind))
    }
    /// This container category holding elements of category `element`.
    pub const fn of(self, element: &'static Category) -> Category {
        Category { of: Some(element), ..self }
    }
    /// The whole name: the container's, "of", and its element's whole name.
    pub fn named(&self) -> String {
        match self.of {
            Some(e) => format!("{} of {}", self.name, e.named()),
            None => self.name.to_string(),
        }
    }
    /// What a value of the category is, in one sentence: its own for an element; for a
    /// container "A NAME OF ELEMENT: " its own, then "each value:" and its element's.
    pub fn sentence(&self) -> String {
        match self.of {
            Some(e) => format!(
                "A {}: {}; each value: {}",
                self.named(),
                lowered(self.doc.trim_end_matches('.')),
                lowered(&e.sentence())
            ),
            None => self.doc.to_string(),
        }
    }
}

/// `s` with its first letter in lower case.
fn lowered(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect())
}

/// A feature of the rendered result (lighting, transparency, ...), declared by the library: a
/// name and what it is. A port states those it exists only with ([`Port::only_with`]); which
/// features a pipeline's output supports is traced from such facts ([`crate::features`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feature {
    /// The feature's name: what a pipeline's outputs say they support ([`crate::features`]).
    pub name: &'static str,
    /// What the feature is.
    pub doc: &'static str,
    /// The kinds of information it concerns ([`InformationKind`]): a reader is asked to have it
    /// supported only where its type carries one of them.
    pub concerns: &'static [InformationKind],
}

/// What an input node says of itself, reaching a node through the values it is fed
/// ([`Port::reads_while`](fn@Port::reads_while)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Said {
    /// It requests the part of this name ([`Parts::stated`](field@Parts::stated)).
    Requested(&'static str),
    /// It does not.
    Unrequested(&'static str),
    /// Its knob needing recompilation of this name ([`crate::InputKnob::recompiles`]) is at most this.
    AtMost(&'static str, f64),
    /// Such a knob is more than this.
    Above(&'static str, f64),
}

impl Said {
    /// Whether it holds where `requested` says which parts are requested and `knob` what each knob
    /// needing recompilation is; one that does not reach the node says nothing, so it does not hold.
    pub fn holds(&self, requested: impl Fn(&str) -> bool, knob: impl Fn(&str) -> Option<f64>) -> bool {
        match *self {
            Said::Requested(part) => requested(part),
            Said::Unrequested(part) => !requested(part),
            Said::AtMost(name, most) => knob(name).is_some_and(|v| v <= most),
            Said::Above(name, least) => knob(name).is_some_and(|v| v > least),
        }
    }
}

/// What a node needs of one of its inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// It must be connected.
    Always,
    /// It may be left unconnected.
    Optional,
    /// One of a group of alternative interfaces: at least one input of the group named so must
    /// be connected.
    OneOf(&'static str),
}

/// How a type whose values are changes ([`Port::changes`](fn@Port::changes)) joins values made
/// one after another into one: the join of the earlier and the later, given as `values` in
/// their stored form, oldest first, so that any number made since a reader's last run join at
/// once, written into `into` (empty when called). Grouping them otherwise gives the same (the
/// join of three is that of the first two's join and the third), and it costs about the sum of
/// their sizes.
pub type ChangesJoin = fn(values: &[&[u32]], into: &mut Vec<u32>);

/// The words values of changes piled up waiting may hold before they are joined: at least, a
/// pile is joined once it holds twice this many and twice what it held when last joined.
pub const PILE_FLOOR: usize = 4096;

/// The join of changes applied one after another, in order: their elements end to end.
pub fn end_to_end(values: &[&[u32]], into: &mut Vec<u32>) {
    into.extend(values.iter().flat_map(|v| v.iter()));
}

/// `values` joined by `join` ([`ChangesJoin`]).
pub(crate) fn joined(join: ChangesJoin, values: &[&[u32]]) -> std::sync::Arc<[u32]> {
    let mut into = Vec::with_capacity(values.iter().map(|v| v.len()).sum());
    join(values, &mut into);
    into.into()
}

impl Port {
    /// A port named `name` (that of its role, [`Role::name`]), carrying values of type `T`: no code, no
    /// stored form, needed always, not asynchronous, with no regions, optional functions or parts. The
    /// edge types' constructors build on it.
    pub fn of<T: Any + Send + Sync>(name: &'static str) -> Port {
        Port {
            name,
            ty: TypeId::of::<T>(),
            ty_name: std::any::type_name::<T>(),
            code: vec![],
            own_code: vec![],
            stored: None,
            splittings: vec![],
            streamings: vec![],
            never_sent: None,
            element: None,
            need: Need::Always,
            spare: false,
            reads_number: false,
            modes: None,
            starts_as: None,
            kept_as: None,
            reads_own: None,
            list: false,
            within: vec![],
            on_broken: vec![],
            meets: &[],
            type_fns: vec![],
            functions: &[],
            extent: None,
            work: false,
            offers: vec![],
            uses: vec![],
            empty: None,
            only_with: vec![],
            carries: vec![],
            parts: None,
            held: 0,
            reads: vec![],
            only_while: vec![],
            needed_while: &[],
            gives: vec![],
            category: None,
            truth_of: None,
            towards: None,
            labelled: false,
            changes: None,
            back: SaidBack::Unsaid,
            asked_by: None,
            receiver: None,
            says: None,
            hears: None,
            holds_asked: false,
            together: None,
            numbered: None,
            one_input: false,
            generators: &[],
            follows: None,
            handed_on: false,
        }
    }
    /// A port named `name` of its type, holding the parts it holds, stating what the type states and
    /// nothing this one states of its node: the one place telling the two apart.
    pub(crate) fn of_its_type(&self, name: &'static str) -> Port {
        // Every field named: one added says here whose it is. First the type's.
        let Port {
            ty, ty_name, code, own_code, stored, splittings, streamings, never_sent, element, type_fns, functions, empty, parts, held, category, changes, back, asked_by, together,
            numbered, one_input, generators, follows, modes, meets,
            // Its node's.
            name: _, need: _, spare: _, reads_number: _, starts_as: _, kept_as: _, reads_own: _, list: _, within: _, on_broken: _, offers: _, uses: _,
            only_with: _, carries: _, reads: _, only_while: _, needed_while: _, gives: _, truth_of: _, towards: _, labelled: _, receiver: _,
            says: _, hears: _, holds_asked: _, handed_on: _, extent: _, work: _,
        } = self.clone();
        Port {
            ty, ty_name, code, own_code, stored, splittings, streamings, never_sent, element, type_fns, functions, empty, parts, held, category, changes, back, asked_by, together,
            numbered, one_input, generators, follows, modes, meets,
            ..Port::of::<()>(name)
        }
    }
    /// The member of its type, to any depth, that is of Rust type `ty`, as a port reads or gives it
    /// (`PART`, `PART.SUB`), if one alone is.
    pub(crate) fn member_of(&self, ty: TypeId) -> Option<&'static str> {
        match self.members_of(ty)[..] {
            [path] => Some(path),
            _ => None,
        }
    }
    /// Its type as declared, whatever of its parts it holds: a port holding some is of the variant
    /// of its type holding them ([`Port::holding`]).
    pub(crate) fn declared_ty(&self) -> TypeId {
        self.parts.as_ref().map_or(self.ty, |p| (p.variant)(0).ty)
    }
    /// The member of its type that is or holds what the input `to` takes, where `to` is of the type
    /// of one, to any depth, and not of its own: an edge from it to `to` carries that one alone.
    pub(crate) fn taken_by(&self, to: &Port) -> Option<&'static str> {
        let ty = to.declared_ty();
        let path = self.member_of(ty).filter(|_| self.declared_ty() != ty)?;
        Some(path.split_once('.').map_or(path, |(part, _)| part))
    }
    fn members_of(&self, ty: TypeId) -> Vec<&'static str> {
        let Some(parts) = self.parts.as_ref().filter(|p| p.members) else { return vec![] };
        let of = |(k, part): (usize, &TypePart)| {
            let m = self.member(k);
            let deeper = m.members_of(ty).into_iter().map(|sub| crate::members::name(part.name, sub));
            (m.declared_ty() == ty).then_some(part.name).into_iter().chain(deeper).collect::<Vec<_>>()
        };
        parts.parts.iter().enumerate().flat_map(of).collect()
    }
    /// The name the user sees for its type: its category's whole name ([`Category::named`]); a
    /// type declaring none (only tests' own types) by its Rust type's name, paths cut.
    pub fn category_name(&self) -> String {
        match &self.category {
            Some(c) => c.named(),
            None => crate::input::shortened(self.ty_name),
        }
    }
    /// A port of a type of category `category` (for the edge type's constructor).
    pub fn category(mut self, category: Category) -> Port {
        self.category = Some(category);
        self
    }
    /// A port of a type of members two of which are held against each other by `checks` where they
    /// meet (for the edge type's constructor).
    pub fn meets(mut self, checks: &'static [crate::Meets]) -> Port {
        self.meets = checks;
        self
    }
    /// A port of a type supplying the generators `names`, its reference generator first (for the
    /// edge type's constructor; [`Port::generators`](field@Port::generators)).
    pub fn generators(mut self, names: &'static [&'static str]) -> Port {
        self.generators = names;
        self
    }
    /// A port of a type whose values divide into pieces as `S` states, beside the ways stated
    /// before (for the edge type's constructor). Panics where one of its name is.
    pub fn splits<S: crate::Split>(self) -> Port {
        self.split_so(crate::Splitting::of::<S>())
    }
    /// A port of a type whose values divide into pieces as its stored form, stated before
    /// ([`Port::stored`]), gives them: runs of whole elements, each standing alone, a piece
    /// reading as far as `reach` into its neighbours (for the edge type's constructor).
    pub fn splits_as_stored(self, reach: crate::Across) -> Port {
        let stored = self.stored.expect("a stored form, stated before the split by it");
        self.split_so(crate::Splitting::as_stored(stored, reach))
    }
    fn split_so(mut self, by: crate::Splitting) -> Port {
        assert!(self.splitting_named(by.name()).is_none(), "{} states two splits named `{}`", self.category_name(), by.name());
        self.splittings.push(by);
        self
    }
    /// How values of its type divide where no pipeline says: the first way stated.
    pub fn splitting(&self) -> Option<&crate::Splitting> {
        self.splittings.first()
    }
    /// The way of dividing its type states by the name `name`.
    pub fn splitting_named(&self, name: &str) -> Option<&crate::Splitting> {
        self.splittings.iter().find(|s| s.name() == name)
    }
    /// A port of a type whose values become a raw stream and are read back as `W` states, beside
    /// the ways stated before and the one its stored form, stated before, gives (for the edge
    /// type's constructor).
    pub fn streams<W: crate::Way>(mut self) -> Port {
        assert!(self.stored.is_some(), "{} states a way into a raw stream and no stored form to compare values by", self.category_name());
        assert!(!self.ways().iter().any(|w| w.name() == W::NAME), "{} states two ways named `{}`", self.category_name(), W::NAME);
        self.streamings.push(crate::Streaming::of::<W>());
        self
    }
    /// A port of a type no value of which is sent, as `why` says (for the edge type's constructor): of
    /// one with neither a stored form, a way into a stream, functions called over it nor members,
    /// from which that follows ([`Port::unsent`]).
    pub fn never_sent(mut self, why: &'static str) -> Port {
        self.never_sent = Some(why);
        self
    }
    /// Why no value of its type is sent as bytes, to another machine, device or into a stream; none:
    /// one is, by its stored form or a way of its type's own. It follows from what the type
    /// states: of members, each is sent alone; functions called over an edge run where their caller
    /// does, and what crosses is the state of their node; else its type says why.
    pub fn unsent(&self) -> Option<&'static str> {
        if self.stored.is_some() || !self.streamings.is_empty() {
            None
        } else if self.has_members() {
            Some("its members are values of their own, each written alone")
        } else if self.called().next().is_some() {
            Some("it is functions called where their caller runs, and what crosses is the state of their node instance")
        } else {
            Some(self.never_sent.unwrap_or("its type states no way for it"))
        }
    }
    /// Every way a value of its type becomes a raw stream and is read back: the one its stored form
    /// gives, first, and its own. None: a value of it is not serialized.
    pub fn ways(&self) -> Vec<crate::Streaming> {
        self.stored.map(crate::Streaming::as_stored).into_iter().chain(self.streamings.iter().cloned()).collect()
    }
    /// A port of a type whose providers give `parts` on demand ([`Parts`]; for the edge
    /// type's constructor, after the type's code). Panics past [`Parts::MOST`] of them.
    pub fn parts(mut self, parts: Parts) -> Port {
        let n = parts.parts.len();
        assert!(n <= Parts::MOST, "{} states {n} parts: a set of them is held as the bits of one word, {} at most", self.category_name(), Parts::MOST);
        self.parts = Some(parts);
        self
    }
    /// An input whose node reads the part `part` of its type.
    pub fn reads(self, part: &'static str) -> Port {
        self.reads_part(part, None)
    }
    /// An input whose node reads the part `part` of its type only with its feature `feature`. A
    /// part its providers give on demand so read declares the feature ([`Port::features`]); a
    /// part its input nodes state, only with a feature a port of it exists only with
    /// ([`Port::only_with`](field@Port::only_with)): another is refused
    /// ([`crate::meta::refused`]).
    pub fn reads_with(self, part: &'static str, feature: Feature) -> Port {
        self.reads_part(part, Some(feature))
    }
    /// An input whose node reads the part `part` of its type only while all of `said` holds of
    /// what reaches the node from the pipeline's input nodes: a part of that kind its code asks
    /// nothing of otherwise is then neither held nor computed. It declares no feature: whether the
    /// node supports one is said by its other ports.
    pub fn reads_while(mut self, part: &'static str, said: &'static [Said]) -> Port {
        self.only_while.push((part, said));
        self.reads_part(part, None)
    }
    fn reads_part(mut self, part: &'static str, feature: Option<Feature>) -> Port {
        self.stating(part);
        // A part held in a member existing only with a feature is read only with it.
        let feature = feature.or_else(|| self.members_with(part).first().copied());
        self.reads.push((part, feature));
        self
    }
    /// An output of a reference, or of a generator, giving the truth of its output `output`
    /// ([`Port::truth_of`](field@Port::truth_of)).
    pub fn truth_of(mut self, output: impl OutputRole) -> Port {
        self.truth_of = Some(output.name());
        self
    }
    /// An output made to come nearer to the truth of input `input` than that is
    /// ([`Port::towards`](field@Port::towards)).
    pub fn towards(mut self, input: impl InputRole) -> Port {
        self.towards = Some(input.name());
        self
    }
    /// An output whose node gives the part `part` of its type on demand.
    pub fn gives(mut self, part: &'static str) -> Port {
        self.stating(part);
        self.gives.push(part);
        self
    }
    /// The features the members on the way to `part` (`PART.SUB`: the member `PART`, then its
    /// member `SUB`, to any depth) exist only with, as their type states them; none for a part
    /// that is no member.
    pub(crate) fn members_with(&self, part: &str) -> Vec<Feature> {
        let Some(parts) = self.parts.as_ref().filter(|p| p.members) else { return vec![] };
        let (head, sub) = part.split_once('.').map_or((part, None), |(h, s)| (h, Some(s)));
        let Some(k) = parts.parts.iter().position(|p| p.name == head) else { return vec![] };
        let m = self.member(k);
        let mut out: Vec<Feature> = m.only_with.iter().filter(|f| !self.only_with.contains(f)).copied().collect();
        out.extend(sub.map_or(vec![], |s| m.members_with(s)));
        out
    }
    /// The features it exists only with ([`Port::only_with`](field@Port::only_with)), those
    /// the members it reads exist only with ([`Port::members_with`]) and those it reads a part
    /// given on demand only with ([`Port::read_with`]): each declares its feature.
    pub fn features(&self) -> Vec<Feature> {
        let mut out = self.exists_with();
        for f in self.read_with() {
            if !out.contains(&f) {
                out.push(f);
            }
        }
        out
    }
    /// The features it exists only with ([`Port::only_with`](field@Port::only_with)) and those
    /// the members it reads exist only with ([`Port::members_with`]): an input so declaring a
    /// feature must be fed for its node to support it ([`crate::features::supported_by`]).
    pub fn exists_with(&self) -> Vec<Feature> {
        let mut out = self.only_with.clone();
        for f in self.reads.iter().flat_map(|(p, _)| self.members_with(p)) {
            if !out.contains(&f) {
                out.push(f);
            }
        }
        out
    }
    /// The features it reads a part only with, of the parts its providers give on demand (not
    /// those its input nodes state, [`Parts::stated`](field@Parts::stated)).
    pub fn read_with(&self) -> Vec<Feature> {
        let stated = self.parts.as_ref().map_or(&[][..], |p| p.stated);
        let on_demand = |part: &str| !stated.contains(&part.split('.').next().unwrap_or(part));
        self.reads.iter().filter(|(p, _)| on_demand(p)).filter_map(|(_, f)| *f).collect()
    }
    /// Whether it reads the feature `f` as a value of its type states it
    /// ([`Parts::stated`](field@Parts::stated)): a node with such an input is made with `f` or
    /// without it, as the value says, whether or not a port of it exists only with it.
    pub(crate) fn reads_stated(&self, f: &str) -> bool {
        self.parts.as_ref().is_some_and(|t| t.stated.contains(&f)) && self.reads.iter().any(|(r, _)| *r == f)
    }
    /// Every feature it or a member of it, to any depth, declares ([`Port::features`]).
    pub(crate) fn all_features(&self) -> Vec<Feature> {
        let mut out = self.features();
        let n = self.parts.as_ref().filter(|p| p.members).map_or(0, |p| p.parts.len());
        for f in (0..n).flat_map(|k| self.member(k).all_features()) {
            if !out.contains(&f) {
                out.push(f);
            }
        }
        out
    }
    /// Checks that its type states `part`; `PART.SUB`: that `PART` is a member whose type
    /// states `SUB`, to any depth.
    fn stating(&self, part: &str) {
        let parts = self.parts.as_ref().unwrap_or_else(|| panic!("{} states no parts", self.category_name()));
        let (head, sub) = part.split_once('.').map_or((part, None), |(h, s)| (h, Some(s)));
        let k = parts.parts.iter().position(|p| p.name == head);
        let k = k.unwrap_or_else(|| panic!("{} states no part `{head}`", self.category_name()));
        if let Some(sub) = sub {
            assert!(parts.members, "{}: `{part}` names a part of a part, and its parts are no members", self.category_name());
            self.member(k).stating(sub);
        }
    }
    /// Why `value`, put on this output, is none: its Rust type is not the one the port carries
    /// (that of the member it stands as, [`Port::typed`]).
    pub(crate) fn refuses(&self, value: &Value) -> Option<String> {
        // The value's own type, not the box's.
        ((**value).type_id() != self.typed()).then(|| format!("put a value of another type on output `{}`, which carries {}", self.name, self.category_name()))
    }
    /// This port as the variant of its type holding `held` ([`Parts::variant`]; bits past its
    /// parts ignored): its type's Rust type, stored form, declarations and functions, the
    /// node's facts and the port's own code kept. It and its stored form say what it holds
    /// ([`Port::held`], [`Stored::held`]).
    pub fn holding(&self, held: crate::PartBits) -> Port {
        let Some(parts) = &self.parts else { return self.clone() };
        let held = held & parts.all();
        let v = (parts.variant)(held);
        Port {
            name: self.name,
            ty: v.ty,
            ty_name: v.ty_name,
            code: v.code,
            held,
            stored: v.stored.map(|s| Stored { held, ..s }),
            splittings: v.splittings,
            streamings: v.streamings,
            never_sent: v.never_sent,
            element: v.element,
            type_fns: v.type_fns,
            functions: v.functions,
            empty: v.empty,
            // Joined in the variant's own form, where its values are changes here.
            changes: self.changes.and(v.changes),
            ..self.clone()
        }
    }
    /// The member of this port's type holding its part `part` alone ([`Parts::members`]):
    /// named `PORT.PART`, of the type's variant holding that part, the node's facts kept. The
    /// member's type may state parts of its own (on demand, or members again): the port's
    /// parts `PART.SUB` read or given are the member's `SUB`, and an output carrying an input
    /// carries that input's member of the same part.
    /// It has the generators its type states, or, stating none, those of this port's.
    pub fn member(&self, part: usize) -> Port {
        let parts = self.parts.as_ref().expect("a type of members");
        let v = (parts.variant)(1 << part);
        let own = parts.parts[part].name;
        let sub = |p: &'static str| p.split_once('.').filter(|(h, _)| *h == own).map(|(_, s)| s);
        Port {
            parts: v.parts,
            reads: self.reads.iter().filter_map(|&(p, f)| Some((sub(p)?, f))).collect(),
            only_while: self.only_while.iter().filter_map(|&(p, said)| Some((sub(p)?, said))).collect(),
            gives: self.gives.iter().filter_map(|&p| sub(p)).collect(),
            carries: self.carries.iter().map(|c| crate::members::name(c, own)).collect(),
            starts_as: self.starts_as.map(|s| crate::members::name(s, own)),
            name: crate::members::name(self.name, parts.parts[part].name),
            ty: v.ty,
            ty_name: v.ty_name,
            code: v.code,
            own_code: vec![],
            held: 0,
            stored: v.stored,
            splittings: v.splittings,
            streamings: v.streamings,
            never_sent: v.never_sent,
            element: v.element,
            type_fns: v.type_fns,
            functions: v.functions,
            empty: v.empty,
            category: v.category,
            meets: v.meets,
            changes: v.changes,
            back: v.back,
            asked_by: v.asked_by,
            numbered: v.numbered,
            one_input: v.one_input,
            generators: if v.generators.is_empty() { self.generators } else { v.generators },
            offers: vec![],
            uses: vec![],
            only_with: self.only_with.iter().chain(v.only_with.iter().filter(|f| !self.only_with.contains(f))).copied().collect(),
            ..self.clone()
        }
    }
    /// The member it stands as: for a port of members whose node reads, or gives, one member
    /// alone (`PART`, `PART.SUB`, to any depth), that member; none for any other port. Such a
    /// port is of that member's type wherever ports are told apart by type (node types,
    /// providers, references, probes), and its node reads or writes it as that member.
    pub fn standing(&self) -> Option<Port> {
        let mut paths = self.reads.iter().map(|r| r.0).chain(self.gives.iter().copied());
        let first = paths.next()?;
        if !self.has_members() || paths.any(|p| p != first) {
            return None;
        }
        let mut m = self.clone();
        for part in first.split('.') {
            let parts = m.parts.as_ref().filter(|p| p.members)?;
            let k = parts.parts.iter().position(|p| p.name == part)?;
            m = m.member(k);
        }
        Some(m)
    }
    /// Its stored form: that of the member it stands as ([`Port::standing`]), else its own.
    pub fn stored_form(&self) -> Option<Stored> {
        self.standing().map_or(self.stored, |m| m.stored)
    }
    /// This port as the output of a node that only hands on a value another wrote, or its caller
    /// gave: every node the system makes to carry one (input nodes, gates, far runs, arrivals,
    /// splits and joins). The value is as it was given: the form its type states ([`Form`]) is
    /// asked of the node writing it alone, whose knobs say it, and not again here, where they
    /// need not reach.
    pub(crate) fn handed_on(self) -> Port {
        Port { handed_on: true, ..self }
    }
    /// The form its node puts what it writes here in ([`Stored::form`]), if any: none of a value
    /// only handed on.
    pub(crate) fn form_asked(&self) -> Option<Form> {
        self.stored.filter(|_| !self.handed_on)?.form
    }
    /// Its type as ports are told apart by: the type of the member it stands as
    /// ([`Port::standing`]), else its own.
    pub fn typed(&self) -> TypeId {
        self.standing().map_or(self.ty, |m| m.ty)
    }
    /// Whether its type's parts are members ([`Parts::members`]).
    pub fn has_members(&self) -> bool {
        self.parts.as_ref().is_some_and(|p| p.members)
    }
    /// This port as the variant of its type holding the parts named `parts`, in the order of its
    /// parts (none: when its type states no such parts).
    pub fn holding_parts(&self, parts: &[String]) -> Option<Port> {
        let Some(p) = &self.parts else { return parts.is_empty().then(|| self.clone()) };
        let held = p.bits(parts.iter().map(String::as_str));
        (p.names(held) == parts).then(|| self.holding(held))
    }
    /// A port that exists only with `feature`, and with every other it says so of
    /// ([`Port::only_with`](field@Port::only_with)).
    pub fn only_with(mut self, feature: Feature) -> Port {
        self.only_with.push(feature);
        self
    }
    /// Whether it exists where a node is made with the features `on` says (by name).
    pub fn exists(&self, on: impl Fn(&'static str) -> bool) -> bool {
        self.only_with.iter().all(|f| on(f.name))
    }
    /// An output carrying the features of the input named `input`, and the demand for the parts
    /// of its own type that input states by name ([`crate::parts`])
    /// ([`Port::carries`](field@Port::carries)).
    pub fn carries(mut self, input: impl InputRole) -> Port {
        self.carries.push(input.name());
        self
    }
    /// States the parts of the port's type that follow from what every value holds, given by
    /// the type where a provider does not give them ([`Follows`]; for the edge type's
    /// constructor).
    pub fn follows(mut self, follows: Follows) -> Port {
        self.follows = Some(follows);
        self
    }
    /// The bits of the parts its value holds that its type gives itself ([`Follows`]): of an
    /// output holding `held`, those that follow which it neither gives nor carries.
    pub fn given_bits(&self, held: crate::PartBits) -> crate::PartBits {
        let (Some(parts), Some(follows)) = (&self.parts, &self.follows) else { return 0 };
        if !self.carries.is_empty() {
            return 0;
        }
        held & parts.bits(follows.parts.iter().copied()) & !parts.bits(self.gives.iter().copied())
    }
    /// States an optional function of the port's type (for the edge type's constructor).
    pub fn type_fn(mut self, f: TypeFn) -> Port {
        self.type_fns.push(f);
        self
    }
    /// The optional function of its type named `name`, if it states one.
    pub fn type_fn_named(&self, name: &str) -> Option<&TypeFn> {
        self.type_fns.iter().find(|f| f.name == name)
    }
    /// An output whose node gives the optional function `name` of its type itself.
    pub fn offers(mut self, name: &'static str) -> Port {
        assert!(self.type_fn_named(name).is_some(), "{} states no optional function `{name}`", self.category_name());
        self.offers.push(name);
        self
    }
    /// An input whose node has code with the optional function `name` and code without
    /// ([`Use::Chooses`]).
    pub fn chooses(mut self, name: &'static str) -> Port {
        assert!(self.type_fn_named(name).is_some(), "{} states no optional function `{name}`", self.category_name());
        self.uses.push((name, Use::Chooses));
        self
    }
    /// An input whose node needs the optional function `name` ([`Use::Requires`]).
    pub fn requires(mut self, name: &'static str) -> Port {
        assert!(self.type_fn_named(name).is_some(), "{} states no optional function `{name}`", self.category_name());
        self.uses.push((name, Use::Requires));
        self
    }
    /// Values inside `region` only, when the node's knobs are set as `when` says (see
    /// [`Port::within`](field@Port::within)); the region must be of the port's type.
    pub fn within(mut self, region: Region, when: &'static [(&'static str, f64)]) -> Port {
        assert!((region.ty)() == self.typed(), "region `{}` is not of {}", region.name, self.category_name());
        self.within.push(Within { region, when });
        self
    }
    /// An output whose values are labelled ([`crate::label`]): each known by a digest of all it
    /// was made from and by, which the system works out ([`crate::CompiledPipeline::labels`]).
    pub fn labelled(mut self) -> Port {
        self.labelled = true;
        self
    }
    /// An input that, where no value came before, holds this run's value of the input `input`, of
    /// the same type: over a late edge in the first run and the first after its state started over
    /// or its grid changed size (the empty value where that one is not connected), over an
    /// iterated edge in the first round (refused where that one is not connected). A function
    /// reading such an input reads the value it starts as, and need not say so. What such an input
    /// may name is checked ([`crate::meta::refused`]).
    pub fn starts_as(mut self, input: impl InputRole) -> Port {
        self.starts_as = Some(input.name());
        self
    }
    /// An output of items of work, which ends when fed back: bound to the input the node runs over
    /// by an iterated edge, a round's work leads to less, until none is emitted (a tile split into
    /// smaller tiles, until none is left to split). Only such an output may be fed back to its own
    /// node.
    pub fn work(mut self) -> Port {
        self.work = true;
        self
    }
    /// An input given back what its node's output `output`, of the same type, was kept as on disk
    /// ([`crate::on_disk`]), by the system and no edge: the value made of the very data the node
    /// reads in this run, in the run it reads it. It stands for all that data, and what a node
    /// holding state had taken in before: the node takes it in place of both, and answers from then
    /// on as if it had made it anew ([`crate::scoring::given_back`] shows one that does not).
    ///
    /// It is empty where nothing was kept, and once the data was taken in: a node folding changes
    /// into its state has it in the run its state begins with, any other as long as its data
    /// stands. The part of the pipeline the node is in waits for the disk, so the caller's
    /// section, which waits for nothing, refuses such a node. The input is optional, and its type
    /// has a stored form.
    pub fn kept_as(mut self, output: impl OutputRole) -> Port {
        self.kept_as = Some(output.name());
        self
    }
    /// Its type's edges have `modes`: their mode where a pipeline says nothing, and whether they
    /// support the other ([`crate::asking`]). Said once, by the type's own constructor of ports.
    pub fn modes(mut self, modes: crate::asking::Modes) -> Port {
        self.modes = Some(modes);
        self
    }

    /// An input whose node reads, beside its value, which of its source's values that is
    /// ([`crate::Io::read_number`]): the number an asynchronous edge gives each. One not stating it
    /// pays nothing.
    pub fn reads_number(mut self) -> Port {
        self.reads_number = true;
        self
    }

    /// An input reading its own node's output `output`, of the same type, as a value that node
    /// gives: by an asynchronous edge from that output, which the system makes and no pipeline
    /// states. So it holds each value the functions writing that output finished, in one run, the
    /// oldest first, and the empty value of its type in a run in which none arrived; where the
    /// pipeline running those functions reads it itself, each value in its next run, as over a
    /// late edge ([`crate::asynchronous`]). A function reading such an input that neither reads
    /// nor writes its node's state runs apart from the node's other functions: what joins it to
    /// anything is the edges of the ports it reads and writes, as they join nodes.
    ///
    /// `output` may be an input of the node instead, of a stored form: then each value is what a run
    /// of the node's other functions took at that input, made on the host whatever they run on; none
    /// arrives where nothing is bound there.
    pub fn reads_own(mut self, output: impl Role) -> Port {
        self.reads_own = Some(output.name());
        self
    }
    /// An input taking several edges, each a member of its own (`PORT.0`, `PORT.1`, ...) with its
    /// own timing, all of this port's type and as this port states ([`crate::lists`]). Its need
    /// is of the list as a whole, connected where it has a member. The members are in the order of
    /// their numbers.
    pub fn list(mut self) -> Port {
        self.list = true;
        self
    }
    /// A type of open functions with an empty value ([`Empty`]).
    pub fn empty(mut self, empty: Empty) -> Port {
        self.empty = Some(empty);
        self
    }
    /// An input the node can do without.
    pub fn optional(mut self) -> Port {
        self.need = Need::Optional;
        self
    }
    /// An input the node can do without, and the features it exists only with too: read only with
    /// them, and left unconnected they are supported as with it
    /// ([`Port::spare`](field@Port::spare)).
    pub fn spare(mut self) -> Port {
        self.spare = true;
        self.optional()
    }
    /// An input the node can do without ([`Port::spare`](fn@Port::spare)) but while all of `said`, of
    /// features alone, holds of what the input nodes request: left unconnected, the last feature it
    /// says requested that is not, or the last of all where each is, is then lost to the node
    /// ([`crate::features`]), so a pipeline requesting them all is refused and any other is not.
    /// Connected, it brings its node no feature.
    pub fn needed_while(mut self, said: &'static [Said]) -> Port {
        assert!(!said.iter().any(|s| matches!(s, Said::AtMost(..) | Said::Above(..))), "`{}`: needed by a knob's value", self.name);
        self.needed_while = said;
        self.spare()
    }
    /// An input that is one of the alternatives in `group`.
    pub fn one_of(mut self, group: &'static str) -> Port {
        self.need = Need::OneOf(group);
        self
    }
    /// What code of `api` needs of the type; stated of a type whose parts are stated, this
    /// port's own ([`Port::own_code`](field@Port::own_code)).
    pub fn code(mut self, api: &'static str, decls: &'static str) -> Port {
        match self.parts {
            Some(_) => self.own_code.push((api, decls)),
            None => self.code.push((api, decls)),
        }
        self
    }
    /// Its type's code and then its own ([`Port::code`](field@Port::code),
    /// [`Port::own_code`](field@Port::own_code)), each with its API.
    pub fn all_code(&self) -> impl Iterator<Item = &(&'static str, &'static str)> {
        self.code.iter().chain(&self.own_code)
    }
    /// States the stored form of the type's values ([`Stored`]), for a port whose values cross
    /// between devices or sit in buffers.
    pub fn stored(mut self, stored: Stored) -> Port {
        self.stored = Some(stored);
        self
    }
    /// A port of a type whose values are changes, joined by `join`, its stored form stated
    /// before (for the edge type's constructor): a value is a set of changes, none an empty one.
    /// Where a part reads such an edge less often than it is written (an asynchronous edge, an
    /// input node the caller sets between a producer's runs, a full queue whose writer is never
    /// held back), the run takes every value made since its last, joined by `join` into one;
    /// where nothing new arrived it takes the empty value, never one twice. Any other type gives
    /// a run one value as before. An input node of such a type in a producer's section, set nothing
    /// since a run began, takes the empty value in the next. Where values pile up for a reader
    /// that does not run (its writer never held back), they are joined as they pile, so what
    /// waits is within twice the join of all of them ([`PILE_FLOOR`]): a join keeping each
    /// element's last change stays at what was changed, but [`end_to_end`], the join of changes
    /// applied one after another, grows with every value made.
    pub fn changes(mut self, join: ChangesJoin) -> Port {
        assert!(self.stored.is_some(), "`{}`: a type whose values are changes states its stored form first", self.ty_name);
        self.changes = Some(join);
        self
    }
    /// States the field of the type's stored form (for the edge type's constructor) holding which
    /// run a value is of, where the value holds it: it goes on from run to run though all
    /// else of the value stands still ([`crate::pipeline::Kept::Still`]).
    pub fn numbered(mut self, field: &'static str) -> Port {
        self.numbered = Some(field);
        self
    }
    /// A port of a type of which a pipeline has one input node (for the edge type's constructor): a
    /// second is refused naming both, whatever reads it.
    pub fn one_input(mut self) -> Port {
        self.one_input = true;
        self
    }
    /// States the stored form of the elements the type's open functions answer with
    /// ([`Port::element`](field@Port::element)).
    pub fn element(mut self, stored: Stored) -> Port {
        self.element = Some(stored);
        self
    }
    /// Every declaration code of `api` using this port needs.
    pub fn decls(&self, api: &'static str) -> Vec<&'static str> {
        let stored = self
            .stored
            .iter()
            .chain(&self.element)
            .filter_map(|s| s.element(api))
            .map(|t| t.decls);
        let code = self.all_code().filter(|(a, _)| *a == api).map(|(_, d)| *d);
        stored.chain(code).collect()
    }
}
