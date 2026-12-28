//! A node's declaration and the corner cases it states a policy for.
use std::sync::Arc;

use super::*;

/// A node as it declares itself: everything the system knows of it. Its name is its
/// directory's, given by the library. A declaration starts from [`Node::new`] and states
/// only what differs from it.
#[derive(Clone)]
pub struct Node {
    /// What the node is and does.
    pub doc: &'static str,
    /// Its node type, by the type's identity ([`NodeType::is`](field@NodeType::is)): the library's
    /// parts are given it where they are listed ([`node_of`]); none is of no type.
    pub is: Option<TypeId>,
    /// Its inputs, in order: those its node type requires ([`NodeType::inputs`]) and its own, each
    /// of a role of the type ([`NodeType::input_roles`]) and stating whether it needs it
    /// ([`Port::need`]).
    pub inputs: Vec<Port>,
    /// Its outputs, in order: those its node type says every node gives
    /// ([`NodeType::outputs`]) and its own, each of a role of the type ([`NodeType::output_roles`]).
    pub outputs: Vec<Port>,
    /// What it states of the data of its inputs and outputs, where one of them is of a role not
    /// every node of its type has ([`OwnFacts`]).
    pub own: OwnFacts,
    /// Its knobs, in order.
    pub knobs: Vec<KnobDecl>,
    /// The files it reads, each lent by whoever runs the pipeline ([`crate::Host`]), in order.
    pub files: Vec<crate::FileDecl>,
    /// Of one that makes what others read: which features what it makes uses, by its knobs. A view
    /// that says nothing of one of them requests it ([`crate::features`]).
    pub uses: Option<MakeUses>,
    /// Its functions, in order (a function is named by its index here).
    pub functions: Vec<FnDecl>,
    /// Makes a node in the dynamic code: its state, and its code for a native API.
    pub new: MakeInstance,
    /// Per API whose code is text, the code of the functions whose `apis` name it, in the form
    /// that API's part describes.
    pub code: Vec<(&'static str, &'static str)>,
    /// What it is within its node type: its value of the metadata whose form the type
    /// declares ([`NodeType::form`]), as (field, value) pairs, one per field of the form. The
    /// checks read what it is from here ([`crate::meta`]), never from its name.
    pub meta: &'static [(&'static str, &'static str)],
    /// The reference it is compared with, a node of its own node type, by its name.
    /// None: it is unchecked, unless its metadata says what
    /// else it is to the checks, or it is a source, whose type says what checks it
    /// ([`NodeType::checked_by`]). What job of its type it does is that reference's to say
    /// ([`MetaField::subtype`]).
    pub tested: Option<&'static str>,
    /// Of one written for one API alone: that API. Said by the name of its file (`STEM-API`), by the
    /// build; none: its code says which it has code for.
    pub api: Option<&'static str>,
    /// Of such a one: what it does alike with its siblings, those of its node type of the same stem
    /// ([`Library::siblings`]), by which a pipeline may name whichever fits; from its file's name too.
    pub stem: Option<&'static str>,
    /// Of such a one keeping a state: the module its node type's nodes share that lays its words out,
    /// by its path. A sibling naming the same one goes on from the state it left; said by its JSON.
    pub layout: Option<&'static str>,
    /// Its name in the library it is listed in; set where it is made for it ([`Library::node`]).
    pub listed: Option<&'static str>,
    /// For a probe ([`Meaning::Probe`]): the input (by index) whose value it probes, the others
    /// fed by generators; none for any other node. The checks find a type's probe by it,
    /// never by the order of the library or by its other inputs' types.
    pub probes: Option<usize>,
    /// Its corner cases ([`Cases`]): on a reference, the ones it covers; on a technique, the
    /// answer it gives to each.
    pub cases: Cases,
    /// Whether it may score below 100 % against its type's reference, and why ([`Loss`]): said by
    /// the JSON beside its code, read by the guard ([`crate::guard::unstated`]), never searched
    /// for in its doc.
    pub loss: Loss,
    /// Of one that needs time to settle, building up its result from run to run: how many
    /// runs that takes at most, a power of two up to [`crate::scoring::settling::MOST`]. Its score
    /// is then also measured over that many runs of inputs standing still from the second
    /// ([`crate::scoring::settling`]); none: it is not.
    pub settles: Option<u32>,
    /// Of a generator no check is fed by: why. One that feeds none and states none is refused by the
    /// checks, as forgotten.
    pub unlisted: Option<&'static str>,
    /// Of a node a pipeline defines, what tells it in another run of the pipeline; set by
    /// [`crate::pipeline::BuildsIn::assembled`].
    pub defined: Option<crate::pipeline::Defined>,
    /// Of one an input of which states strategies ([`Port::strategies`](fn@Port::strategies)): what
    /// a node of it is made of, whichever is picked ([`crate::strategy`]).
    pub asks: Option<MakeAsking>,
    /// Of one some of whose functions, the last, know nothing of its node: the index of the first,
    /// and what makes the object they are called on, beside the node's, by their index from that
    /// one. It keeps what it holds as the node's object does, and is made anew with it; what is set
    /// of the node's strategies while it runs it is told ([`DynInstance::set_knobs`]), and where it
    /// was not told what its node was given ([`DynInstance::goes_on_untold`]).
    pub beside: Option<(usize, MakeInstance)>,
    /// Of one a function of which names a role ([`Role`]) it gave no port: which and what, for the
    /// refusal of it ([`crate::meta::refused`]). Set where it is made ([`node_maker`]), the fact
    /// taken out. Or of one whose code states what the JSON beside it says: which ([`unsaid`]).
    pub misnamed: Option<String>,
}

/// What a node states of its inputs and outputs that its node type cannot, one of them being
/// of a role not every node of the type has; what is so of those every node has, the type
/// states ([`NodeType::same`](field@NodeType::same), [`NodeType::of`](field@NodeType::of),
/// [`NodeType::before`](field@NodeType::before)). Each statement is made by the type's roles:
///
/// ```
/// mr_core::roles! { in { hits, query, volume } out { met } }
/// # fn main() {
/// let own = mr_core::OwnFacts::default().same([In::hits, In::query]).of(Out::met, [In::volume]);
/// assert_eq!((own.same, own.of), (vec![vec!["hits", "query"]], vec![("met", vec!["volume"])]));
/// # }
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnFacts {
    /// Groups of inputs expected to be of the same data, as [`NodeType::same`](field@NodeType::same).
    pub same: Vec<Vec<&'static str>>,
    /// Per output, the inputs its data comes from, as [`NodeType::of`](field@NodeType::of).
    pub of: Vec<(&'static str, Vec<&'static str>)>,
    /// Inputs that are the value another had in the run before, each with that other, as
    /// [`NodeType::before`](field@NodeType::before).
    pub before: Vec<(&'static str, &'static str)>,
    /// Features that hide others or knobs, by name, each with those that show nothing in what the
    /// node gives while it is requested too (occlusion, which bounces stand for): a check
    /// shows one of them with those hiding it left out ([`crate::scoring::mode_sets`]).
    pub hides: Vec<(&'static str, Vec<&'static str>)>,
}

impl OwnFacts {
    /// These, and that its inputs `inputs` are expected to be of the same data.
    pub fn same<const N: usize>(mut self, inputs: [impl InputRole; N]) -> OwnFacts {
        self.same.push(inputs.map(Role::name).to_vec());
        self
    }

    /// These, and that the data of its output `output` comes from its inputs `inputs`.
    pub fn of<const N: usize>(mut self, output: impl OutputRole, inputs: [impl InputRole; N]) -> OwnFacts {
        self.of.push((output.name(), inputs.map(Role::name).to_vec()));
        self
    }

    /// These, and that its input `then` is the value its input `now` had in the run before.
    pub fn before(mut self, then: impl InputRole, now: impl InputRole) -> OwnFacts {
        self.before.push((then.name(), now.name()));
        self
    }

    /// These, and that its feature `over` hides its features and knobs `under`, by name.
    pub fn hides<const N: usize>(mut self, over: &'static str, under: [&'static str; N]) -> OwnFacts {
        self.hides.push((over, under.to_vec()));
        self
    }
}

/// The node `n` as its code declares it, held to state nothing the JSON beside its code says: what it
/// does, its type, what it is within it, its reference, what it loses against it, how long it settles
/// and why it feeds no edge type; nor what its file's name says, its API and stem. One stating any is refused, naming it ([`Node::misnamed`]).
pub fn unsaid(n: Node) -> Node {
    let stated = [
        ("doc", !n.doc.is_empty()),
        ("is", n.is.is_some()),
        ("meta", !n.meta.is_empty()),
        ("tested", n.tested.is_some()),
        ("settles", n.settles.is_some()),
        ("unlisted", n.unlisted.is_some()),
        ("loss", n.loss != Loss::None),
        ("api", n.api.is_some()),
        ("stem", n.stem.is_some()),
        ("layout", n.layout.is_some()),
    ];
    let named: Vec<String> = stated.iter().filter(|s| s.1).map(|s| format!("`{}`", s.0)).collect();
    match named.is_empty() {
        true => n,
        false => Node { misnamed: Some(format!("its code states {}, which the JSON beside it says", named.join(", "))), ..n },
    }
}

/// A node whose input states strategies with what runs them and says what the one its node
/// instance's knob picks wants ([`Port::says`](fn@Port::says)).
pub type MakeAsking = std::sync::Arc<dyn Fn(Node) -> Node + Send + Sync>;

/// Which features what a node makes uses, its node instance's knobs given ([`Node::uses`]).
pub type MakeUses = std::sync::Arc<dyn Fn(&crate::Knobs) -> Vec<&'static str> + Send + Sync>;

/// What a node states of its scores against its type's reference: a score below 100 % of
/// a node stating [`Loss::None`] is shown loudly when first recorded
/// ([`crate::guard::unstated`]); the others are expected to score lower. A stated precision is no
/// line of failure: a rounding beyond it is said beside the score
/// ([`crate::guard::Judged::beyond`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Loss {
    /// Exact: equal to the reference wherever its regions and cases hold.
    #[default]
    None,
    /// Right, but rounding otherwise than the reference does (f32 in another order against a
    /// once-rounded f64): a few rounding steps where the problem is well conditioned, amplified
    /// where it is badly conditioned (a ray grazing a plane, a divisor near zero). It states the
    /// largest difference in steps seen, per device it runs on.
    Rounding(Steps),
    /// [`Loss::Rounding`] whose precision depends on what the node is made with: the largest
    /// difference seen at the defaults, then at each value departing from one it was seen at,
    /// the rest at their defaults. Made with several, the larger holds; at a value of a knob
    /// named here that is neither its default nor listed, none is stated ([`Loss::stated_at`]).
    RoundingAt(Steps, &'static [(Departs, Steps)]),
    /// Lossy by design: a technique giving up exactness (fewer rays, fixed steps, another
    /// filter or pattern than the reference's, choices by rounded comparisons its reference
    /// decides exactly: where nearly equal numbers turn one, it chooses otherwise, and differs by
    /// what the choices differ by, which no number of rounding steps bounds).
    Design,
}

/// The largest difference seen per device, in rounding steps (device, steps; as a placement's
/// key names the device).
pub type Steps = &'static [(&'static str, u64)];

/// One way a node instance is made otherwise than by its node's defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Departs {
    /// The knob named, at the value given, not its default.
    Knob(&'static str, f64),
    /// The feature named, left out.
    Without(&'static str),
}

impl Departs {
    /// How a node of `c` departs from its defaults, its knobs set to `values` and made without
    /// the features `without`.
    pub fn of(c: &Node, values: &[(&'static str, f64)], without: &[&'static str]) -> Vec<Departs> {
        let default = |(name, value): &&(&str, f64)| c.knobs.iter().any(|d| d.name == *name && d.default_value() == *value);
        let knobs = values.iter().filter(|v| !default(v)).map(|(name, value)| Departs::Knob(name, *value));
        knobs.chain(without.iter().map(|f| Departs::Without(f))).collect()
    }
    /// Whether both are of one knob, or of one feature.
    fn alike(&self, other: &Departs) -> bool {
        match (self, other) {
            (Departs::Knob(a, _), Departs::Knob(b, _)) | (Departs::Without(a), Departs::Without(b)) => a == b,
            _ => false,
        }
    }
}

impl std::fmt::Display for Departs {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Departs::Knob(name, value) => write!(f, "at `{name}` {value}"),
            Departs::Without(name) => write!(f, "without `{name}`"),
        }
    }
}

/// The precision a node states for one situation ([`Loss::stated_at`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatedSteps {
    /// The largest difference stated, in rounding steps; `None` where none is stated.
    pub steps: Option<u64>,
    /// What the statement is of, or what none is stated for; `None`: the defaults.
    pub departs: Option<Departs>,
}

impl Loss {
    /// The steps it states, of the defaults first; none where it states no rounding.
    fn all(&self) -> impl Iterator<Item = Steps> + use<> {
        let (own, departing): (Option<Steps>, &'static [(Departs, Steps)]) = match *self {
            Loss::Rounding(own) => (Some(own), &[]),
            Loss::RoundingAt(own, departing) => (Some(own), departing),
            Loss::None | Loss::Design => (None, &[]),
        };
        own.into_iter().chain(departing.iter().map(|(_, s)| *s))
    }
    /// What it states for each value departing from a default ([`Loss::RoundingAt`]).
    pub fn departing(&self) -> &'static [(Departs, Steps)] {
        if let Loss::RoundingAt(_, departing) = *self { departing } else { &[] }
    }
    /// Whether it states rounding.
    pub fn rounds(&self) -> bool {
        matches!(self, Loss::Rounding(_) | Loss::RoundingAt(..))
    }
    /// Every (device, steps) it states, at any value.
    pub fn stated(&self) -> impl Iterator<Item = (&'static str, u64)> + use<> {
        self.all().flatten().copied()
    }
    /// The largest difference in rounding steps it states on `device` (as a placement's key names
    /// it), at any value; `None` where it states none there.
    pub fn bound_on(&self, device: &str) -> Option<u64> {
        self.stated().filter(|(d, _)| *d == device).map(|(_, n)| n).max()
    }
    /// What it states on `device` of a node departing from its defaults by `departs`: of those
    /// whose knob or feature it names, the larger statement, none where one has none; naming none
    /// of them, that of the defaults. `None` where it states no rounding.
    pub fn stated_at(&self, device: &str, departs: &[Departs]) -> Option<StatedSteps> {
        let own = self.all().next()?;
        let on = |s: Steps| s.iter().find(|(d, _)| *d == device).map(|(_, n)| *n);
        let mut held: Option<StatedSteps> = None;
        for d in departs.iter().filter(|d| self.departing().iter().any(|(s, _)| s.alike(d))) {
            let steps = self.departing().iter().find(|(s, _)| s == d).and_then(|(_, s)| on(s));
            // None stated of one is none of them together; else the larger.
            if held.is_none_or(|h| h.steps.is_some() && steps.is_none_or(|n| Some(n) > h.steps)) {
                held = Some(StatedSteps { steps, departs: Some(*d) });
            }
        }
        Some(held.unwrap_or(StatedSteps { steps: on(own), departs: None }))
    }
    /// The most rounding steps a node departing by `departs` may lose on `device`, as far as it
    /// states: what it states of that ([`Loss::stated_at`]); where none, the largest it states
    /// there, then anywhere; 0 where it states no rounding.
    pub(crate) fn rounding_on(&self, device: &str, departs: &[Departs]) -> u64 {
        let here = self.stated_at(device, departs).and_then(|s| s.steps);
        here.or_else(|| self.bound_on(device)).or_else(|| self.stated().map(|(_, n)| n).max()).unwrap_or(0)
    }
    /// Why a statement of it says nothing of node `name` (`c`), if one does: of a knob or a
    /// feature `c` has not (declared by a port, or read as its value states it), of a knob's default (which the statement of the defaults is of), or
    /// of a value stated before.
    pub(crate) fn misfit(&self, name: &str, c: &Node) -> Option<String> {
        let departing = self.departing();
        departing.iter().enumerate().find_map(|(i, (d, _))| {
            let has = |f: &str| c.inputs.iter().chain(&c.outputs).any(|p| p.reads_stated(f) || p.features().iter().any(|x| x.name == f));
            let why = match d {
                Departs::Knob(k, value) => match c.knobs.iter().find(|x| x.name == *k) {
                    None => "it declares no such knob",
                    Some(x) if x.default_value() == *value => "the knob's default, which its statement of the defaults is of",
                    Some(_) => "",
                },
                Departs::Without(f) if !has(f) => "no port of it declares the feature or reads it as stated",
                Departs::Without(_) => "",
            };
            let twice = departing[..i].iter().any(|(e, _)| e == d);
            let why = if why.is_empty() && twice { "stated twice" } else { why };
            (!why.is_empty()).then(|| format!("node `{name}` states its rounding {d}: {why}"))
        })
    }
}

/// What a node states of the corner cases its node type describes ([`Case`]). A technique
/// decides its own policy and states the answer it gives to each; a reference of its type says
/// which it covers and by which knob, and the checks set it to the technique's answers
/// ([`crate::scoring`]).
#[derive(Clone, Debug, Default)]
pub struct Cases {
    /// On a reference: each case it covers; the checks do not try their knobs' modes as
    /// ordinary ones.
    pub covers: Vec<Covers>,
    /// On a reference covering a case that can be left free: which of the allowed answers it
    /// gives where cases are free.
    pub rank: Option<Rank>,
    /// On a technique: the answer it gives to each case it states, by the case's name.
    pub keeps: Vec<Keeps>,
}

/// A reference's rank: with the cases left free set to their free answers ([`Case::any`]), it
/// gives of each element the answer of this rank among the distinct answers those cases allow
/// (the last of them where there are fewer); with no case free the rank changes nothing.
#[derive(Clone, Copy, Debug)]
pub struct Rank {
    /// The knob of the reference taking the rank: 0, 1, 2, ...
    pub knob: &'static str,
    /// The most distinct answers it gives of one element: at this rank none is new.
    pub most: usize,
}

/// A corner case (= edge case) that can arise in a node type, described once by the type
/// ([`crate::NodeType::cases`]): inputs on which several answers are each right by some policy (a
/// ray starting on a face two cells share, two hits of equal distance).
#[derive(Clone, Copy, Debug)]
pub struct Case {
    /// Its name, one to a node type.
    pub name: &'static str,
    /// What it is, and what each of its answers says.
    pub doc: &'static str,
    /// Its possible answers, each a policy deciding it: a mode of the knob of a reference
    /// covering it.
    pub answers: &'static [Mode],
    /// Its free answer, if it may be left free: any of those the case allows. A value of that
    /// knob beside its modes, a reference giving the allowed ones by rank ([`Cases::rank`]); an
    /// element equal to one of them is equal.
    pub any: Option<Mode>,
    /// Regions of values that exercise it, each of the type of a value the check makes (an
    /// input of the node, what a probe asks of an open output, or what an input is made from):
    /// the check also samples inside them, by providers and probes stating they can stay inside ([`Port::within`]).
    pub made: &'static [Region],
}

impl Case {
    /// A case stating nothing: no name, answers or regions (a declaration states what
    /// differs: `..Case::NONE`, or `..Default::default()` outside a constant).
    pub const NONE: Case = Case { name: "", doc: "", answers: &[], any: None, made: &[] };

    /// The knob of a reference covering it, named as it is: its modes the answers, its default
    /// the value `default` the reference states.
    pub fn knob(&self, default: f64) -> KnobDecl {
        KnobDecl { name: self.name, default: Some(default), doc: self.doc, modes: self.answers, ..KnobDecl::NONE }
    }

    /// Its answers by name, the free one last.
    pub fn answered(&self) -> impl Iterator<Item = &'static str> {
        self.answers.iter().chain(self.any.as_ref()).map(|a| a.name).collect::<Vec<_>>().into_iter()
    }

    /// The regions of [`Case::made`] in which `c` is compared with `reference`, which covers the
    /// case: all but those of an input the reference takes and `c` does not, there being
    /// no such value.
    pub fn made_for(&self, reference: &Node, c: &Node) -> Vec<Region> {
        let takes = |c: &Node, m: &Region| c.inputs.iter().any(|p| p.typed() == (m.ty)());
        self.made.iter().filter(|m| takes(c, m) || !takes(reference, m)).copied().collect()
    }
}

impl Default for Case {
    fn default() -> Case {
        Case::NONE
    }
}

/// A corner case a reference covers: its knob `knob` decides the case, the modes the answers it
/// gives (of those the case has, all but where the reference lags behind).
#[derive(Clone, Copy, Debug)]
pub struct Covers {
    /// The case, as the node type describes it.
    pub case: Case,
    /// The knob of the reference deciding it.
    pub knob: &'static str,
}

impl Covers {
    /// `case`, covered by the knob of its name ([`Case::knob`]).
    pub fn of(case: Case) -> Covers {
        Covers { case, knob: case.name }
    }
}

/// The answer a technique gives to a case: the reference's knob covering `case` is set to its mode
/// `mode` when the technique runs on one of `apis` (empty: every API). A case, or an answer, its
/// node type does not describe is refused ([`crate::meta::refused`]).
#[derive(Clone, Copy, Debug)]
pub struct Keeps {
    /// The case, by its name.
    pub case: &'static str,
    /// The answer to it the technique gives.
    pub mode: &'static str,
    /// The APIs it keeps that mode on; empty: every API.
    pub apis: &'static [&'static str],
}

impl Keeps {
    /// A kept mode stating nothing: no case or mode, every API (a declaration states what differs:
    /// `..Keeps::NONE`, or `..Default::default()` outside a constant).
    pub const NONE: Keeps = Keeps { case: "", mode: "", apis: &[] };
}

impl Default for Keeps {
    fn default() -> Keeps {
        Keeps::NONE
    }
}

impl Node {
    /// Its functions that run apart from its nodes' others, by index: each that reads an input
    /// reading what the node made or its runs took ([`Port::reads_own`](fn@Port::reads_own)), or
    /// says alone what the node wants, neither reads nor writes the node's state and is run by the
    /// system (an open function runs where it is called).
    pub(crate) fn apart(&self) -> Vec<usize> {
        let own = |f: &FnDecl| (0..self.inputs.len()).any(|i| self.inputs[i].reads_own.is_some() && f.reads_input(&self.outputs, i));
        let apart = |f: &FnDecl| f.domain != Domain::Open && !f.reads_state() && !f.writes_state() && (own(f) || self.says_alone(f));
        (0..self.functions.len()).filter(|&f| apart(&self.functions[f])).collect()
    }

    /// Whether function `f` says what the node wants of edges into it
    /// ([`Node::asks`](field@Node::asks)), and gives nothing else.
    fn says_alone(&self, f: &FnDecl) -> bool {
        let of_input = |p: &Port| p.says.is_some_and(|over| self.inputs.iter().any(|i| i.name == over));
        let mut written = (0..self.outputs.len()).filter(|&p| f.writes_output(p)).peekable();
        self.asks.is_some() && !f.writes_state() && written.peek().is_some() && written.all(|p| of_input(&self.outputs[p]))
    }

    /// Whether at most what the node wants goes by its input `input`, whichever of its functions it
    /// is held with ([`Node::holding`]): nothing it keeps or gives is made of that.
    pub(crate) fn only_wishes_by(&self, input: usize) -> bool {
        self.asks.is_some() && self.functions.iter().filter(|f| f.reads_input(&self.outputs, input)).all(|f| self.says_alone(f))
    }

    /// It as a part of a pipeline holding only the functions named `functions` of its node has
    /// it ([`crate::pipeline::Half`]): those functions alone, each input none of them reads
    /// optional and given back nothing kept ([`Port::kept_as`](fn@Port::kept_as)), each output
    /// another of the node's functions writes not this part's to label
    /// ([`Port::labelled`](fn@Port::labelled)): the part holding its writer does, once; and the
    /// index of each among the functions it had.
    pub(crate) fn holding(mut self, functions: &[&'static str]) -> (Node, Vec<usize>) {
        let all = std::mem::take(&mut self.functions);
        let mut kept = vec![];
        for (k, f) in all.into_iter().enumerate() {
            if functions.contains(&f.name) {
                kept.push(k);
                self.functions.push(f);
            } else {
                (0..self.outputs.len()).filter(|&p| f.writes_output(p)).for_each(|p| self.outputs[p].labelled = false);
            }
        }
        for i in 0..self.inputs.len() {
            if !self.functions.iter().any(|f| f.reads_input(&self.outputs, i)) {
                self.inputs[i].need = Need::Optional;
                self.inputs[i].kept_as = None;
            }
        }
        (self, kept)
    }

    /// Whether what its nodes give is the same in every run: every function pure and reading
    /// nothing, no state either, and no output of changes, which would be given anew each run.
    pub(crate) fn always_the_same(&self) -> bool {
        let same = |f: &FnDecl| f.pure && f.reads.is_empty();
        !self.functions.is_empty() && self.functions.iter().all(same) && self.outputs.iter().all(|p| p.changes.is_none())
    }

    /// Whether one of its functions asks for calls ([`crate::Timer`]).
    pub(crate) fn takes_timer(&self) -> bool {
        self.functions.iter().any(FnDecl::takes_timer)
    }

    /// Whether its nodes are told that readers of the changes they give begin over
    /// ([`crate::Anew`]): a function giving some takes that, and so does every one giving some that
    /// writes state. One only reading the state may take it, as a storage's that gives what it holds
    /// where it is asked, or give all of it again as it is.
    pub(crate) fn takes_anew(&self) -> bool {
        let changes = |f: &&FnDecl| self.outputs.iter().enumerate().any(|(p, o)| o.changes.is_some() && f.writes_output(p));
        let mut giving = self.functions.iter().filter(changes);
        giving.clone().any(FnDecl::takes_anew) && giving.all(|f| f.takes_anew() || !f.writes_state())
    }

    /// Whether what its nodes give follows from what they read alone: every function pure, none
    /// writing its node's state.
    pub(crate) fn keeps_nothing(&self) -> bool {
        self.functions.iter().all(|f| f.pure && !f.writes_state())
    }

    /// A node whose node instances `new` makes, stating nothing else: not what it does, no node
    /// type, ports, knobs, functions, code or metadata,
    /// no cases, no loss, no time to settle. A declaration states what differs from it
    /// (`..Node::new(new)`); what the JSON beside a node's code says is stated there alone
    /// ([`unsaid`]).
    pub fn new(new: MakeInstance) -> Node {
        Node {
            doc: "",
            is: None,
            inputs: vec![],
            outputs: vec![],
            own: OwnFacts::default(),
            knobs: vec![],
            files: vec![],
            uses: None,
            functions: vec![],
            new,
            code: vec![],
            meta: &[],
            tested: None,
            api: None,
            stem: None,
            layout: None,
            listed: None,
            probes: None,
            cases: Cases::default(),
            loss: Loss::None,
            settles: None,
            unlisted: None,
            defined: None,
            asks: None,
            beside: None,
            misnamed: None,
        }
    }
    /// The groups of its inputs expected to be of the same data: those its node type `ty` states,
    /// then its own.
    pub fn same<'a>(&'a self, ty: &'a NodeType) -> impl Iterator<Item = &'a [&'static str]> {
        ty.same.iter().chain(&self.own.same).map(Vec::as_slice)
    }

    /// Its inputs that are another's value of the run before, each with that other: those its node
    /// type `ty` states, then its own.
    pub fn before<'a>(&'a self, ty: &'a NodeType) -> impl Iterator<Item = (&'static str, &'static str)> + 'a {
        ty.before.iter().chain(&self.own.before).copied()
    }

    /// The inputs the data of its output `output` comes from, as it states it itself, or else its
    /// node type `ty` does ([`NodeType::data_of`]).
    pub fn data_of(&self, ty: &NodeType, output: &str) -> Option<Vec<&'static str>> {
        let own = self.own.of.iter().find(|(o, _)| *o == output).map(|(_, inputs)| inputs.clone());
        own.or_else(|| ty.data_of(output))
    }

    /// The code the node gives for API `api`, if any.
    pub fn code(&self, api: &str) -> Option<&'static str> {
        self.code.iter().find(|(a, _)| *a == api).map(|(_, c)| *c)
    }

    /// The features its ports declare ([`Port::features`]) that its code for API `api` does not
    /// have, by name, in their declared order: read from its code text there, which has a
    /// feature where a line chooses by it (`$with FEATURE`) or by a part read only with it
    /// (`$holds PORT.PART`, the port reading the part only with the feature). Code choosing by
    /// neither is the same with the feature on and off. None where it gives no text there, or one that
    /// is the paths of its functions alone ([`Formed::by_path`](field@crate::Formed::by_path)): a
    /// native API's code is then the node's object, which chooses by [`Knobs::with`].
    pub fn lacks(&self, api: &str) -> Vec<&'static str> {
        let Some(text) = self.code(api) else { return vec![] };
        if self.functions.iter().any(|f| f.formed.is_some_and(|f| f.by_path == Some(api))) {
            return vec![];
        }
        let port = |name: &str| self.inputs.iter().chain(&self.outputs).find(|p| p.name == name);
        let mut had: Vec<&str> = vec![];
        for line in text.lines().map(str::trim) {
            if let Some(f) = line.strip_prefix("$with ") {
                had.push(f.trim());
            } else if let Some((p, part)) = line.strip_prefix("$holds ").and_then(|c| c.trim().split_once('.')) {
                let Some(p) = port(p) else { continue };
                had.extend(p.reads.iter().filter(|(r, _)| *r == part).filter_map(|(_, f)| f.map(|f| f.name)));
                had.extend(p.members_with(part).iter().map(|f| f.name));
            }
        }
        let mut out: Vec<&'static str> = vec![];
        for f in self.inputs.iter().chain(&self.outputs).flat_map(Port::features).map(|f| f.name) {
            if !had.contains(&f) && !out.contains(&f) {
                out.push(f);
            }
        }
        out
    }

    /// The features and knobs it states change nothing of what its code for API `api` gives
    /// (`native`: an API of the host's own code), by name, read from that code and its
    /// declaration. A feature the code chooses by where it does nothing, neither with it nor
    /// without: every block chosen by it (`$with FEATURE`, `$holds PORT.PART` of a part read only
    /// with it, or of one that is what an input node states) holds no code, a comment at most
    /// saying why; of a native API, whose text names the function alone and not what it is
    /// given, only one no input exists with. And a knob counting only with a feature
    /// ([`KnobDecl::only_with`](field@crate::KnobDecl::only_with)) the code lacks.
    pub fn unmoved(&self, api: &str, native: bool) -> Vec<&'static str> {
        let Some(text) = self.code(api) else { return vec![] };
        let chooses = |line: &str| -> Vec<&'static str> {
            if let Some(f) = line.strip_prefix("$with ") {
                return self.inputs.iter().chain(&self.outputs).flat_map(Port::features).map(|g| g.name).filter(|g| *g == f.trim()).collect();
            }
            let Some((p, part)) = line.strip_prefix("$holds ").and_then(|c| c.trim().split_once('.')) else { return vec![] };
            let Some(p) = self.inputs.iter().chain(&self.outputs).find(|q| q.name == p) else { return vec![] };
            let stated = p.parts.as_ref().map_or(&[][..], |t| t.stated).iter().copied().filter(|s| *s == part);
            stated.chain(p.reads.iter().filter(|(r, _)| *r == part).filter_map(|(_, f)| f.map(|f| f.name))).collect()
        };
        // The features each open block is chosen by, and those choosing any block, whether one
        // of those holds code.
        let mut open: Vec<Vec<&'static str>> = vec![];
        let mut found: Vec<(&'static str, bool)> = vec![];
        for line in text.lines().map(str::trim) {
            if ["$if ", "$with ", "$holds ", "$each "].iter().any(|c| line.starts_with(c)) {
                let by = chooses(line);
                for f in &by {
                    if !found.iter().any(|(g, _)| g == f) {
                        found.push((*f, false));
                    }
                }
                open.push(by);
            } else if line == "$end" {
                open.pop();
            } else if !(line.is_empty() || line == "$else" || line.starts_with("//")) {
                found.iter_mut().filter(|(f, _)| open.iter().flatten().any(|g| g == f)).for_each(|(_, code)| *code = true);
            }
        }
        let given = |f: &str| native && self.inputs.iter().flat_map(Port::exists_with).any(|g| g.name == f);
        let lacks = self.lacks(api);
        let knobs = self.knobs.iter().filter(|k| k.only_with.is_some_and(|f| lacks.contains(&f))).map(|k| k.name);
        found.into_iter().filter(|(f, code)| !code && !given(f)).map(|(f, _)| f).chain(knobs).collect()
    }

    /// Whether function `f` can run in API `api` (`native`: an API of the host's own code): it
    /// lists the API and, unless native, the node gives code text for it. The compiler
    /// refuses a function running anywhere else; a called function runs where its node instance is
    /// put, an open one where its callers run.
    pub(crate) fn runs_in(&self, f: usize, api: &str, native: bool) -> bool {
        self.functions[f].apis.contains(&api) && (native || self.code(api).is_some())
    }
}

/// What a node a pipeline defines is told by, in two runs of the pipeline: what makes it, and how
/// two such are compared.
#[derive(Clone)]
pub struct Defined {
    pub(crate) by: Arc<dyn Any + Send + Sync>,
    pub(crate) same: fn(&dyn Any, &dyn Any) -> bool,
}

impl std::fmt::Debug for Defined {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("defined by its pipeline")
    }
}

impl Defined {
    /// By `v`, equal to what tells the same node in another run.
    pub(crate) fn by<T: PartialEq + Send + Sync + 'static>(v: T) -> Defined {
        Defined { by: Arc::new(v), same: |a, b| a.downcast_ref::<T>().is_some_and(|a| Some(a) == b.downcast_ref::<T>()) }
    }
    /// Whether what this says, and `other`, of another run of the pipeline, are surely one node.
    pub(crate) fn same(&self, other: &Defined) -> bool {
        (self.same)(&*self.by, &*other.by)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn maker() -> MakeInstance {
        instance_maker(|_| unreachable!())
    }

    /// A node whose native code is its functions' paths has there every feature its ports declare, as
    /// the object those are of chooses by its knobs; its code as text elsewhere has those it names, and
    /// so does native code it writes itself.
    #[test]
    fn functions_by_their_paths_lack_no_feature() {
        const ON: crate::Feature = crate::Feature { name: "on", doc: "", concerns: &[] };
        let form = || crate::Signature {
            name: "f", called: Called::Plain, takes: vec![], gives: vec![("o", None)], writes: false, afresh: false, chooses: None,
            extent: false, choices: false, held: None, native: true, timer: false, anew: false,
        };
        let ports = || Node {
            inputs: vec![Port::of::<u32>("i").only_with(ON).optional()],
            outputs: vec![Port::of::<u32>("o")],
            code: vec![("text", "fn f() {}")],
            ..Node::new(maker())
        };
        let by_path = ports().formed(vec![form()], "native", Some("own::f"));
        assert_eq!((by_path.lacks("native"), by_path.lacks("text")), (vec![], vec!["on"]));
        let mut written = ports();
        written.code.push(("native", "own::f"));
        assert_eq!(written.formed(vec![form()], "native", None).lacks("native"), ["on"]);
    }

    /// What the JSON beside a node's code says is stated there alone: each of it in the code is refused
    /// by name.
    #[test]
    fn what_the_json_says_is_not_stated_in_the_code_too() {
        let said = |n: Node| unsaid(n).misnamed;
        let plain = || Node::new(maker());
        assert_eq!(said(plain()), None);
        let rounds = || Node { loss: Loss::Rounding(&[("cpu", 1)]), ..plain() };
        for (n, field) in [
            (Node { doc: "Does.", ..plain() }, "`doc`"),
            (Node { meta: &[("is", "reference")], ..plain() }, "`meta`"),
            (Node { tested: Some("one"), settles: Some(8), ..plain() }, "`tested`, `settles`"),
            (Node { unlisted: Some("asked by name"), ..plain() }, "`unlisted`"),
            (rounds(), "`loss`"),
        ] {
            let why = said(n).expect(field);
            assert!(why.starts_with(&format!("its code states {field}, ")), "{why}");
        }
    }

    /// Made with two values stated, the larger holds, in either order; with a value of a knob
    /// named that has no statement, or none on the device, none does; what no statement names
    /// leaves the statement of the defaults.
    #[test]
    fn of_two_values_stated_the_larger_holds() {
        const FAR: Departs = Departs::Knob("far", 8.0);
        const PLAIN: Departs = Departs::Without("shine");
        let loss = Loss::RoundingAt(&[("cpu", 4)], &[(PLAIN, &[("cpu", 0), ("gpu", 3)]), (FAR, &[("cpu", 6)])]);
        let on = |device, departs: &[Departs]| loss.stated_at(device, departs).unwrap();
        let of = |steps, departs| StatedSteps { steps, departs };
        assert_eq!(on("cpu", &[]), of(Some(4), None));
        assert_eq!(on("cpu", &[Departs::Knob("other", 2.0)]), of(Some(4), None));
        assert_eq!(on("cpu", &[PLAIN]), of(Some(0), Some(PLAIN)));
        assert_eq!(on("cpu", &[PLAIN, FAR]), of(Some(6), Some(FAR)));
        assert_eq!(on("cpu", &[FAR, PLAIN]), of(Some(6), Some(FAR)));
        let unstated = Departs::Knob("far", 7.0);
        for departs in [[unstated, PLAIN], [PLAIN, unstated]] {
            assert_eq!(on("cpu", &departs), of(None, Some(unstated)));
        }
        assert_eq!(on("gpu", &[PLAIN, FAR]), of(None, Some(FAR)));
        // Asked how much it may lose: where nothing is stated, the largest stated.
        assert_eq!(loss.rounding_on("cpu", &[PLAIN]), 0);
        assert_eq!(loss.rounding_on("cpu", &[unstated]), 6);
        assert_eq!(loss.rounding_on("other", &[]), 6);
        assert_eq!((loss.bound_on("cpu"), loss.bound_on("gpu"), loss.bound_on("other")), (Some(6), Some(3), None));
        assert_eq!((Loss::None.stated_at("cpu", &[]), Loss::Design.stated_at("cpu", &[])), (None, None));
    }

    /// What its code states changes nothing: a feature all it chooses by is empty but for comments,
    /// in no other choice's code either; natively none an input exists with; and a knob counting
    /// only with a feature the code lacks.
    #[test]
    fn what_changes_nothing_is_read_from_the_code() {
        let port = |name: &'static str| Port::of::<u32>(name).only_with(Feature { name, doc: "", concerns: &[] });
        let knob = KnobDecl { name: "k", only_with: Some("a"), ..KnobDecl::NONE };
        let of = |text: &'static str, native| {
            let c = Node { inputs: vec![port("a")], outputs: vec![port("b")], knobs: vec![knob], code: vec![("x", text)], doc: "", ..Node::new(maker()) };
            assert!(c.unmoved("y", native).is_empty());
            c.unmoved("x", native)
        };
        assert_eq!(of("$with a\n  // Why.\n$else\n\n$end\ncode", false), ["a"]);
        assert_eq!(of("$with a\n$end\n$with b\n$end\ncode", true), ["b"]);
        assert_eq!(of("$with a\n$end\n$with a\ncode\n$end", false), Vec::<&str>::new());
        assert_eq!(of("$with a\n$else\ncode\n$end", false), Vec::<&str>::new());
        assert_eq!(of("$with a\n$with b\n$end\ncode\n$end", false), ["b"]);
        assert_eq!(of("$with a\n$with b\ncode\n$end\n$end", false), Vec::<&str>::new());
        assert_eq!(of("code", false), ["k"]);
    }

    /// A statement of what the node has not, of a knob's default, or made twice is refused.
    #[test]
    fn a_statement_of_no_value_the_node_can_be_made_at_is_refused() {
        let c = Node { knobs: vec![KnobDecl { name: "far", default: Some(4.0), ..KnobDecl::NONE }], doc: "", ..Node::new(maker()) };
        let why = |departing| Loss::RoundingAt(&[], departing).misfit("a", &c);
        assert_eq!(why(&[(Departs::Knob("far", 8.0), &[]), (Departs::Knob("far", 2.0), &[])]), None);
        for (departing, said) in [
            (&[(Departs::Knob("near", 8.0), &[] as Steps)][..], "declares no such knob"),
            (&[(Departs::Knob("far", 4.0), &[])], "the knob's default"),
            (&[(Departs::Without("shine"), &[])], "declares the feature"),
            (&[(Departs::Knob("far", 8.0), &[]), (Departs::Knob("far", 8.0), &[])], "stated twice"),
        ] {
            assert!(why(departing).is_some_and(|w| w.contains(said)), "{said}: {:?}", why(departing));
        }
    }

    /// Left out may be a feature an input reads as its value states it, though no port exists only
    /// with it: a check makes the node without it. Unread, it is none of the node's.
    #[test]
    fn a_feature_read_as_the_view_states_it_may_be_left_out() {
        const PARTS: &[crate::TypePart] = &[crate::TypePart { name: "lit", doc: "", needs: &[] }];
        let view = |_| Port::of::<u32>("view");
        let port = view(0).parts(crate::Parts { parts: PARTS, variant: crate::variant(view), stated: &["lit"], members: false, input_knobs: &[] });
        let why = |view: Port| {
            let c = Node { inputs: vec![view], ..Node::new(maker()) };
            Loss::RoundingAt(&[], &[(Departs::Without("lit"), &[])]).misfit("a", &c)
        };
        assert!(why(port.clone()).is_some_and(|w| w.contains("reads it as stated")));
        assert_eq!(why(port.reads("lit")), None);
    }
}
