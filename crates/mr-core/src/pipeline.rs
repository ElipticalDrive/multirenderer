//! A renderer's pipeline as a Rust program builds it: the pipeline creates objects (input
//! nodes, nodes, units, outputs) and hands each a reference to the objects it reads; the
//! pipeline it built is a [`BuiltPipeline`]; [`written`] gives the pipeline back.
//!
//! ```
//! use mr_core::pipeline::{Gate, Pipeline};
//!
//! mr_core::parts! { Some { Camera = "some_camera", Walk = "some_walk" } }
//! mr_core::roles! { in { pose, eye, rays, more } out { eye, rays, more, hits } }
//! # fn main() {
//! let s = Pipeline::default();
//! let k = s.unit(&["dev", "dev1"]);
//! let view = s.input("some category").named("view").field("x", 1);
//! let cam = s.add(Some::Camera).named("cam").knob("tilt", 0.5);
//! let walk = s.add(Some::Walk).within(k).api("some_api").on(&["dev1"]);
//! cam.read(In::pose, view);
//! walk.read(In::eye, cam.out(Out::eye)).late();
//! walk.read(In::rays, cam.out(Out::rays)).asynchronous().knob("waiting", f64::INFINITY);
//! walk.read(In::more, cam.out(Out::more)).observe("seen").gate(Gate::default().knob("latency", 20));
//! s.output(walk.out(Out::hits)).named("shown");
//! let pipeline = s.built().unwrap();
//! assert_eq!(pipeline.instances[1].id, "some_walk");
//! # }
//! ```
//!
//! A group ([`crate::groups`]) is an object containing others: a value of a type of members,
//! handed the output each member is. Read as it stands it is the whole, its members arriving
//! together; [`Group::out`] is a member alone.
//!
//! ```
//! # use mr_core::pipeline::Pipeline;
//! # mr_core::parts! { Some { Near = "some_near", Far = "some_far", Reader = "some_reader", Probe = "some_probe" } }
//! # mr_core::roles! { in { pair, far } out { out } }
//! # fn main() {
//! # let s = Pipeline::default();
//! let (near, far) = (s.add(Some::Near), s.add(Some::Far));
//! let both = s.group("some members").named("both");
//! both.member("near", near.out(Out::out)).member("far", far.out(Out::out));
//! s.add(Some::Reader).read(In::pair, both);
//! s.add(Some::Probe).read(In::far, both.out("far"));
//! let group = &s.built().unwrap().groups[0];
//! assert_eq!((group.name.as_str(), group.members.len()), ("both", 2));
//! # }
//! ```
//!
//! An object keeps its place among those of its kind in the order they were created, an edge
//! in the order of the reads. An object is created before it is read, and may read one created
//! after it, so cycles are closed by reading.
//!
//! Every call creating or changing an object records where in the pipeline's source it is
//! ([`crate::source`]): the pipeline's objects say it.
//!
//! **Nodes of its own.** A pipeline may define a node itself, a declaration as a
//! library node gives one ([`crate::Node`]), and place it ([`Pipeline::own_instance`]):
//! the pipeline is compiled with the library it is given and those nodes added
//! ([`Pipeline::assembled`]), so they meet the checks of the library's nodes.
//!
//! ```
//! use mr_core::{Node, Library, pipeline::Pipeline};
//!
//! fn mine() -> Node {
//!     Node { doc: "Gives nothing.", ..Node::new(mr_core::instance_maker(|_| unimplemented!())) }
//! }
//! mr_core::parts! { Some { Reader = "some_reader" } }
//! mr_core::roles! { in { r#in } out { out } }
//! # fn main() {
//! let s = Pipeline::default();
//! let n = s.own_instance("my_part", mine).knob("k", 1.0);
//! s.add(Some::Reader).read(In::r#in, n.out(Out::out));
//! let a = s.assembled(Library::new(vec![], vec![], vec![])).unwrap();
//! assert_eq!((a.own, a.pipeline.instances[0].node.as_str()), (vec!["my_part".to_string()],
//! "my_part")); assert!(a.library.node("my_part").is_some());
//! # }
//! ```
//!
//! **Node instances of a node type.** A node instance placed by its node as a Rust value
//! ([`Pipeline::add`]) has its node type's inputs as methods and outputs as fields: a wrong
//! name, a value of another type or an input it has not is refused by the compiler. A node instance
//! whose node states no node type's Rust value is placed by a value declared for it
//! ([`parts!`](crate::parts)), its inputs and outputs named by role, as above. A node type is declared once
//! ([`node_type!`](crate::node_type)); a mark is put on the value read.
//!
//! ```
//! use mr_core::pipeline::{Holds, Part, Pipeline, Timing};
//!
//! pub struct Whole;
//! pub struct Member;
//! // Read where a member is asked for, a whole gives it.
//! impl Holds<Member> for Whole {}
//!
//! mod walk {
//!     mr_core::node_type! {
//!         Walk: "Walks.";
//!         takes { rays: super::Member, eye: u32 }
//!         roles { more: u64 }
//!         gives { hits: u64 }
//!         fields: &[mr_core::MetaField::IS_COMPARED],
//!     }
//! }
//! /// The instances of the type.
//! enum Walk {
//!     Some,
//! }
//! impl Part for Walk {
//!     type Is<'s> = walk::Walk<'s>;
//!     fn name(&self) -> &'static str {
//!         match self {
//!             Walk::Some => "some_walk",
//!         }
//!     }
//! }
//!
//! # fn main() {
//! mr_core::parts! { Eyes { Some = "some_eye" } }
//! mr_core::roles! { out { eye } }
//! let s = Pipeline::default();
//! let whole = s.input("some whole").named("whole").holding::<Whole>();
//! let eye = s.add(Eyes::Some).named("eye");
//! let walk = s.add(Walk::Some).named("walk").knob("far", 9).rays(whole).eye(eye.out(Out::eye));
//! walk.more(walk.hits.late());
//! s.output(walk.hits);
//! let g = s.built().unwrap();
//! assert_eq!(g.edges.iter().map(|e| (e.to.port.as_str(), e.timing == Timing::Late)).collect::<Vec<_>>(), [("rays", false), ("eye", false), ("more", true)]);
//! # }
//! ```
//!
//! **A conversion of the pipeline's own** is a struct placed the same way: its node type is
//! declared by [`conversion!`](crate::conversion), what it does is its [`Conversion`]. Each value
//! placed is a node of its own, its fields its settings. No reference judges it, so it is
//! unchecked.
//!
//! ```
//! use mr_core::pipeline::{Conversion, Pipeline};
//!
//! mr_core::conversion! {
//!     Scaled: "Scales a number.";
//!     takes { number: f64 }
//!     gives { scaled: f64 }
//! }
//!
//! #[derive(Clone)]
//! struct Scale {
//!     by: f64,
//! }
//!
//! impl Conversion for Scale {
//!     const NAME: &'static str = "scale";
//!     const DOC: &'static str = "The number times `by`.";
//!     type Is<'s> = Scaled<'s>;
//!     fn run(&mut self, takes: Takes) -> Gives {
//!         Gives { scaled: takes.number * self.by }
//!     }
//! }
//!
//! let s = Pipeline::default();
//! let number = s.input("f64").named("number").holding::<f64>();
//! let twice = s.add(Scale { by: 2.0 }).number(number);
//! s.output(s.add(Scale { by: 3.0 }).number(twice.scaled).scaled);
//! let a = s.assembled(mr_core::Library::new(vec![], vec![], vec![])).unwrap();
//! assert_eq!(a.own, ["scale", "scale2"]);
//! assert_eq!(a.library.types().len(), 1);
//! ```
//!
//! **Knobs of its own.** A pipeline may state a knob while it builds ([`Pipeline::knob`]), declared
//! as a node declares one, and gets its value there: what it was given by name
//! ([`Pipeline::given`], `KNOB=VALUE` of [`Settings`]), else its default. One pipeline's code, with
//! its own knobs at given values, stands for one pipeline; given others it is run again, by whoever
//! holds it ([`crate::Isolated::build`]). A value outside the range is refused. One that counts is
//! walked ([`Pipeline::times`]), and what is made meanwhile is known to be made by it.
//!
//! ```
//! use mr_core::{KnobDecl, pipeline::{Settings, Pipeline}};
//!
//! mr_core::parts! { Some { Layer = "some_layer" } }
//! let compiled = |s: &Pipeline| {
//!     let layers = KnobDecl { name: "layers", default: Some(3.0), doc: "how many", range: Some((1.0, 8.0)), step: 1.0, ..KnobDecl::NONE };
//!     for k in s.times(layers) {
//!         s.add(Some::Layer).named(&format!("layer_{k}"));
//!     }
//! };
//! let built = |words: &str| {
//!     let s = Pipeline::given(&Settings::parse([words]).unwrap());
//!     compiled(&s);
//!     s.built()
//! };
//! assert_eq!(built("").unwrap().instances.len(), 3);
//! let five = built("layers=5").unwrap();
//! assert_eq!((five.instances.len(), five.knobs.0[0].makes.len()), (5, 5));
//! assert_eq!(built("layers=9").unwrap_err(), "`layers=9`: knob `layers`: 9 is outside its range, 1 to 8");
//! ```
//!
//! **Names.** An object has the name it is given. One given none is named, once the pipeline
//! is asked for ([`Pipeline::built`]), after what it is: a node instance after its node, an input
//! node after its type (its words joined by `_`), a group likewise, a unit after its devices
//! (joined by `_`), a work group `work_group`, an output after the port it shows (an input node's
//! or a whole group's: that one). Where that name is taken a number follows it, the first free from
//! 2; objects named so are named in the order they were created, after every name given. Two
//! objects given one name are refused, for a name says which is read: input nodes, node instances
//! and groups share theirs, outputs and observed edges theirs, units have their own; a knob of the
//! pipeline's own has a name none of those but a unit has.

use std::{any::Any, cell::RefCell, collections::BTreeSet, sync::Arc};

use crate::{
    Choice, Node, InputRole, KnobDecl, Library, MakeNodeType, OutputRole, PortRole, UnitSpec,
    model::knob_value,
    source::{Call, Place, Places},
};

mod building;
mod built;
pub mod chain;
mod conversion;
pub mod generic;
mod settings;
mod typed;
mod written;
pub use building::Builder;
pub use built::{BuiltPipeline, EdgeSpec, End, GateSpec, GroupSpec, Half, Kept, INPUT_PORT, TOLD_PORT, InputSpec, InstanceSpec, Opened, PipelineKnob, PipelineKnobs, Through, Timing};
pub use conversion::{CONVERSION_FIELDS, Conversion, Converted, GivesOf, TakesOf};
pub use settings::{PLACE, Said, Settings};
pub use typed::{Connects, Given, Holds, Listed, Marked, Part, Placed, Read, Reads, Untyped, resolved};
pub use written::{Typed, by_name, word, written};

/// A value given to a knob or a field: a number, or the name of one of the knob's modes.
#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    /// The number itself.
    Number(f64),
    /// A mode by name, or a number in words.
    Word(String),
}

impl From<f64> for Setting {
    fn from(v: f64) -> Setting {
        Setting::Number(v)
    }
}

impl From<i32> for Setting {
    fn from(v: i32) -> Setting {
        Setting::Number(v.into())
    }
}

impl From<&str> for Setting {
    fn from(v: &str) -> Setting {
        Setting::Word(v.into())
    }
}

type Values = Vec<(String, Setting)>;

/// The numbers `set` gives the knobs `decls` declares.
fn numbers(set: &Values, decls: &[KnobDecl]) -> Result<Vec<(String, f64)>, String> {
    let number = |(name, v): &(String, Setting)| {
        let v = match v {
            Setting::Number(v) => *v,
            Setting::Word(w) => knob_value(decls, name, w)?,
        };
        Ok((name.clone(), v))
    };
    set.iter().map(number).collect()
}

/// What an edge or an output reads, by place.
#[derive(Clone, Debug)]
enum Source {
    Input(usize),
    /// What is told of the value of an input node, or of the member of it named.
    Told(usize, Option<String>),
    NodeInstance(usize, String),
    /// A group: a member of it, or the whole.
    Group(usize, Option<String>),
}

struct MadeUnit {
    name: Option<String>,
    machine: crate::Machine,
    devices: Vec<String>,
    cores: Option<usize>,
    driver: Option<usize>,
    members: Vec<usize>,
    places: Places,
}

struct MadeInput {
    name: Option<String>,
    ty: String,
    fields: Values,
    places: Places,
}

struct MadeInstance {
    name: Option<String>,
    node: String,
    knobs: Values,
    unit: Option<usize>,
    api: Option<String>,
    on: Vec<String>,
    by: Option<String>,
    of: Option<String>,
    choices: Vec<String>,
    places: Places,
}

struct MadeGroup {
    name: Option<String>,
    ty: String,
    members: Vec<(String, Source)>,
    places: Places,
}

struct MadeEdge {
    from: Source,
    to: usize,
    port: String,
    how: How,
}

/// How an edge is read: what the calls marking it say.
#[derive(Clone, Default)]
struct How {
    /// The timing each call marking it states: one at most, else it is refused.
    marks: Vec<Timing>,
    knobs: Values,
    gates: Vec<Gate>,
    observe: Option<String>,
    /// The member it is of the list input it enters, where the value read says it.
    number: Option<usize>,
    places: Places,
}

struct MadeOutput {
    name: Option<String>,
    from: Source,
    places: Places,
}

impl How {
    /// The timing stated; refused where two are, or where a knob is set that the one stated does
    /// not have.
    fn timing(&self) -> Result<Timing, String> {
        let stated = match &self.marks[..] {
            [] => Timing::default(),
            [one] => one.clone(),
            [one, other, ..] => {
                let said = |t: &Timing| t.mark().expect("a mark's timing");
                return Err(format!(
                    "marked `{}` and `{}`: an edge has one timing, and `fuse` and `apart` are said of one read in the run it is made in",
                    said(one),
                    said(other)
                ));
            }
        };
        let knobs = numbers(&self.knobs, stated.declared_knobs());
        match (stated, self.knobs.first()) {
            (Timing::Asynchronous { .. }, _) => Ok(Timing::Asynchronous { knobs: knobs? }),
            (other, Some((name, _))) => Err(other.no_knob(name)),
            (other, None) => Ok(other),
        }
    }
}

/// A node a pipeline defines, for the library it is compiled with, and its node type where
/// the pipeline defines that too.
pub struct Definition {
    make: Box<dyn Fn(&Library) -> Node>,
    ty: Option<(&'static str, MakeNodeType)>,
    of: Defined,
}

/// What a node a pipeline defines is told by, in two runs of the pipeline: what makes it, and how
/// two such are compared.
#[derive(Clone)]
pub struct Defined {
    by: Arc<dyn Any + Send + Sync>,
    same: fn(&dyn Any, &dyn Any) -> bool,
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

struct MadeKnob {
    decl: KnobDecl,
    value: f64,
    /// The input nodes and nodes made in its rounds, by place.
    makes: (Vec<usize>, Vec<usize>),
    /// Whether it is being walked, now.
    counts: bool,
    places: Places,
}

#[derive(Default)]
struct Made {
    /// What the pipeline is given.
    settings: Settings,
    knobs: Vec<MadeKnob>,
    units: Vec<MadeUnit>,
    /// The unit of the nodes put on none.
    default: Option<usize>,
    /// Per far machine naming one, its fallback.
    fallbacks: Vec<(String, usize, Places)>,
    /// Where the default unit was said.
    places: Places,
    inputs: Vec<MadeInput>,
    instances: Vec<MadeInstance>,
    groups: Vec<MadeGroup>,
    edges: Vec<MadeEdge>,
    outputs: Vec<MadeOutput>,
    /// The nodes the pipeline defines, by name ([`Pipeline::own_instance`], [`Part::defines`]).
    own: Vec<(&'static str, Definition)>,
    /// The choices it gives nodes, by the names it has for them ([`NodeInstance::choice`]).
    choices: Vec<(&'static str, Choice)>,
    /// What was asked that no pipeline is, in words.
    wrong: Vec<String>,
}

/// The name of the struct a renderer's source defines, at its root: the one instance a host
/// linking the source makes (its [`Default`]) and builds its pipeline by ([`Build`]).
pub const RENDERER: &str = "Renderer";

/// A renderer as its source states it: a struct (named [`RENDERER`]) building its pipeline
/// from its fields.
pub trait Build: Default {
    /// Builds its pipeline in `s`.
    fn build(&self, s: &Pipeline);
}

/// Builds in `s` the pipeline of `R` as a host instantiates it (its [`Default`]).
pub fn build<R: Build>(s: &Pipeline) {
    R::default().build(s);
}

/// A pipeline being built: its objects are created here and refer to one another.
#[derive(Default)]
pub struct Pipeline {
    made: RefCell<Made>,
}

/// A pipeline made ready to compile ([`Pipeline::assembled`]).
pub struct Assembled {
    /// The pipeline it built.
    pub pipeline: BuiltPipeline,
    /// The library it is compiled with: the one given, the nodes the pipeline defines, their
    /// node types and the choices it gives node instances added.
    pub library: Library,
    /// Those nodes by name, in the order they were defined.
    pub own: Vec<String>,
    /// The node instances of the chain of post effects the builder inserted ([`Builder::build`]),
    /// in order.
    pub chained: Vec<String>,
    /// Why that chain is not in it as given, where it was refused.
    pub unchained: Option<String>,
}

/// A unit of a [`Pipeline`].
#[derive(Clone, Copy)]
pub struct Unit<'s> {
    of: &'s Pipeline,
    at: usize,
}

/// An input node of a [`Pipeline`]; read as it stands, it is its value.
#[derive(Clone, Copy)]
pub struct Input<'s> {
    of: &'s Pipeline,
    at: usize,
}

/// A node of a [`Pipeline`].
#[derive(Clone, Copy)]
pub struct NodeInstance<'s> {
    of: &'s Pipeline,
    at: usize,
}

/// A group of a [`Pipeline`]; read as it stands, it is the whole.
#[derive(Clone, Copy)]
pub struct Group<'s> {
    of: &'s Pipeline,
    at: usize,
}

/// A reference to what an object of a [`Pipeline`] gives: what another reads.
#[derive(Clone)]
pub struct Output<'s> {
    of: &'s Pipeline,
    from: Source,
}

/// An edge of a [`Pipeline`]: one port reading one output. It has one timing: of two marks, each
/// saying one, the pipeline is refused.
#[derive(Clone, Copy)]
pub struct Edge<'s> {
    of: &'s Pipeline,
    at: usize,
}

/// An output node of a [`Pipeline`].
#[derive(Clone, Copy)]
pub struct Shown<'s> {
    of: &'s Pipeline,
    at: usize,
}

/// A gate to stand on an edge ([`crate::gate`]), its knobs at their defaults until set.
#[derive(Clone, Debug, Default)]
pub struct Gate {
    knobs: Values,
    places: Places,
}

impl Gate {
    /// Sets the knob `name`.
    #[track_caller]
    pub fn knob(mut self, name: &str, value: impl Into<Setting>) -> Gate {
        self.places.say(Call::Knob, name, Place::of_caller());
        self.knobs.push((name.into(), value.into()));
        self
    }
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

impl Assembled {
    /// `pipeline`, ready to compile with `library` as it is.
    pub fn of(pipeline: BuiltPipeline, library: Library) -> Assembled {
        Assembled { pipeline, library, own: vec![], chained: vec![], unchained: None }
    }

    /// What the pipeline defines, its nodes and the choices it gives node instances, running the
    /// parts
    /// `runs` of the code ([`crate::far::Code`]), as the build derived them of its source. The
    /// library's code stays as it is, shared, where it defines none.
    pub fn running(&mut self, runs: &[String]) {
        let choices = self.library.choices().iter().map(|c| c.0.to_string());
        let own: Vec<String> = self.own.iter().cloned().chain(choices).collect();
        if !own.is_empty() {
            self.library.code_mut().runs.extend(own.into_iter().map(|name| (name, runs.to_vec())));
        }
    }
}

impl Pipeline {
    /// One whose pipeline is given `settings`: those of its own knobs ([`Pipeline::knob`]).
    pub fn given(settings: &Settings) -> Pipeline {
        Pipeline { made: RefCell::new(Made { settings: settings.clone(), ..Made::default() }) }
    }

    /// States a knob of the pipeline's own, declared as a node declares one, and gives its value:
    /// what the pipeline was given ([`Pipeline::given`]), on the knob's steps, else its default.
    #[track_caller]
    pub fn knob(&self, decl: KnobDecl) -> f64 {
        let mut made = self.made.borrow_mut();
        if made.knobs.iter().any(|k| k.decl.name == decl.name) {
            made.wrong.push(format!("the pipeline states two knobs named `{}`", decl.name));
        }
        let value = made.settings.own(&decl).unwrap_or_else(|| decl.taken(decl.default_value()));
        let value = value.unwrap_or_else(|e| {
            made.wrong.push(e);
            decl.default_value()
        });
        made.knobs.push(MadeKnob { decl, value, makes: Default::default(), counts: false, places: Places::made_at(Place::of_caller()) });
        value
    }

    /// States a knob of the pipeline's own that counts ([`Pipeline::knob`], its value a whole
    /// number), and gives its rounds: `for k in s.times(decl)`. The pipeline says what each round
    /// made ([`PipelineKnob::makes`]).
    #[track_caller]
    pub fn times(&self, decl: KnobDecl) -> Times<'_> {
        let value = self.knob(decl);
        let mut made = self.made.borrow_mut();
        let whole = value >= 0.0 && value.fract() == 0.0 && value.is_finite();
        if !whole {
            made.wrong.push(format!("knob `{}` counts, and {value} is no whole number from 0", decl.name));
        }
        Times { of: self, at: made.knobs.len() - 1, left: 0..if whole { value as usize } else { 0 } }
    }

    /// A unit of the topology ([`crate::topology`]) living on `devices` (slots of the run's
    /// device configuration). On the device the system itself runs on it owns cores, the whole
    /// CPU unless [`Unit::cores`] says how many; on any other it is driven by a unit that does.
    #[track_caller]
    pub fn unit(&self, devices: &[&str]) -> Unit<'_> {
        let all = &mut self.made.borrow_mut().units;
        all.push(MadeUnit { name: None, machine: crate::Machine::This, devices: owned(devices), cores: None, driver: None, members: vec![], places: Places::made_at(Place::of_caller()) });
        Unit { of: self, at: all.len() - 1 }
    }

    /// A work group: `units` standing together in the place of one. A node put on it
    /// ([`NodeInstance::within`]) is run by each of them, over a piece of what it reads, which a
    /// node
    /// `split` makes of a value; a node instance `join` makes one value of what they write
    /// ([`crate::split`]).
    #[track_caller]
    pub fn work_group<'s>(&'s self, units: &[Unit<'s>]) -> Unit<'s> {
        units.iter().for_each(|u| self.own(u.of, "a work group is given"));
        if units.is_empty() {
            self.made.borrow_mut().wrong.push("a work group of no unit".into());
        }
        let members = units.iter().map(|u| u.at).collect();
        let all = &mut self.made.borrow_mut().units;
        all.push(MadeUnit { name: None, machine: crate::Machine::This, devices: vec![], cores: None, driver: None, members, places: Places::made_at(Place::of_caller()) });
        Unit { of: self, at: all.len() - 1 }
    }

    /// Makes `unit` the default one: that of every node put on none ([`NodeInstance::within`]).
    #[track_caller]
    pub fn default_unit(&self, unit: Unit) {
        self.own(unit.of, "the default unit is");
        let mut made = self.made.borrow_mut();
        made.default = Some(unit.at);
        made.places.say(Call::DefaultUnit, "", Place::of_caller());
    }

    /// Names `unit` the fallback of far machine `machine` ([`Unit::on_machine`]): where that does
    /// not answer, as the pipeline is compiled or in the middle of a run, what stands on it runs on
    /// `unit` instead ([`crate::far`]). Every node there needs code for it, or the pipeline is
    /// refused, whether the machine answers or not.
    #[track_caller]
    pub fn fallback(&self, machine: &str, unit: Unit) {
        self.own(unit.of, "a machine's fallback is");
        let mut places = Places::made_at(Place::of_caller());
        places.say(Call::Fallback, machine, Place::of_caller());
        self.made.borrow_mut().fallbacks.push((machine.into(), unit.at, places));
    }

    /// An input node of the type named `ty` ([`crate::Port::category_name`]).
    #[track_caller]
    pub fn input(&self, ty: &str) -> Input<'_> {
        let made = &mut *self.made.borrow_mut();
        let all = &mut made.inputs;
        made.knobs.iter_mut().filter(|k| k.counts).for_each(|k| k.makes.0.push(all.len()));
        all.push(MadeInput { name: None, ty: ty.into(), fields: vec![], places: Places::made_at(Place::of_caller()) });
        Input { of: self, at: all.len() - 1 }
    }

    /// A node instance: an instance of the node named `node` ([`Pipeline::add`] places one by its
    /// value).
    #[track_caller]
    pub(crate) fn instance(&self, node: &str) -> NodeInstance<'_> {
        let made = &mut *self.made.borrow_mut();
        let all = &mut made.instances;
        made.knobs.iter_mut().filter(|k| k.counts).for_each(|k| k.makes.1.push(all.len()));
        let node = node.into();
        all.push(MadeInstance { name: None, node, knobs: vec![], unit: None, api: None, on: vec![], by: None, of: None, choices: vec![], places: Places::made_at(Place::of_caller()) });
        NodeInstance { of: self, at: all.len() - 1 }
    }

    /// A node instance: an instance of a node the pipeline defines, named `name` (no node of
    /// the library it is compiled with has that name), whose declaration `make` gives as a
    /// library node's `node()` does. It is defined once, by the first node instance of it;
    /// more node instances of it are placed by that one ([`NodeInstance::another`]).
    #[track_caller]
    pub fn own_instance<F: Fn() -> Node + Send + Sync + 'static>(&self, name: &'static str, make: F) -> NodeInstance<'_> {
        // One made with values of the pipeline's may be made with others.
        let same = |a: &dyn Any, b: &dyn Any| size_of::<F>() == 0 && a.is::<F>() && b.is::<F>();
        let make = Arc::new(make);
        {
            let mut made = self.made.borrow_mut();
            if made.own.iter().any(|(n, _)| *n == name) {
                made.wrong.push(format!("node `{name}`, the pipeline's own, is defined twice: more node instances of it are placed by the first (`another`)"));
            } else {
                let made_by = make.clone();
                made.own.push((name, Definition { make: Box::new(move |_| make()), ty: None, of: Defined { by: made_by, same } }));
            }
        }
        self.instance(name)
    }

    /// The name of the node `made` the pipeline defines: `name`, or where one it defined has
    /// that, followed by a number, the first free from 2.
    fn define(&self, name: &'static str, made: Definition) -> &'static str {
        let own = &mut self.made.borrow_mut().own;
        let numbered = (2..).map(|n| crate::wire::kept(&format!("{name}{n}")));
        let free = std::iter::once(name).chain(numbered).find(|n| !own.iter().any(|(o, _)| o == n)).expect("endless");
        own.push((free, made));
        free
    }

    /// The name the pipeline has for `choice`: its knob's and its own, or where another
    /// given has that, followed by a number, the first free from 2.
    fn choice_named(&self, choice: Choice) -> &'static str {
        let all = &mut self.made.borrow_mut().choices;
        if let Some((name, _)) = all.iter().find(|(_, c)| *c == choice) {
            return name;
        }
        let is = format!("{} {}", choice.knob(), choice.name());
        let numbered = (2..).map(|n| format!("{is}{n}"));
        let free = std::iter::once(is.clone()).chain(numbered).find(|n| !all.iter().any(|(o, _)| o == n)).expect("endless");
        let free = crate::wire::kept(&free);
        all.push((free, choice));
        free
    }

    /// The pipeline ready to compile: its pipeline ([`Pipeline::built_in`]) in `lib` with the
    /// nodes the pipeline's code defines added ([`Pipeline::own_instance`], [`Conversion`]), the
    /// choices it gives node instances ([`NodeInstance::choice`]) and their node types, one `lib`
    /// has by its identity being that one; `lib` as it is where it defines none. Refused where a
    /// node or another type has the name of one of `lib`.
    pub fn assembled(&self, mut lib: Library) -> Result<Assembled, String> {
        let made = self.made.borrow();
        if let Some((name, _)) = made.own.iter().find(|(n, _)| lib.listed(n).is_some()) {
            return Err(format!("node `{name}`, the pipeline's own, has the name of one of the library's"));
        }
        if !made.own.is_empty() {
            let mut types: Vec<_> = lib.made().types.iter().map(|(n, t)| (*n, t.is)).collect();
            let known = types.len();
            let mut added = vec![];
            for (name, make) in made.own.iter().filter_map(|(_, d)| d.ty) {
                let is = make().is;
                if types.iter().any(|t| t.1 == is) {
                    continue;
                }
                if let Some(at) = types.iter().position(|t| t.0 == name) {
                    let whose = if at < known { "one of the library's" } else { "another of its own" };
                    return Err(format!("node type `{name}`, the pipeline's own, has the name of {whose}"));
                }
                types.push((name, is));
                added.push((name, make));
            }
            let own = made.own.iter().map(|(n, d)| (*n, Node { defined: Some(d.of.clone()), ..(d.make)(&lib) }));
            let own: Vec<_> = own.map(|(n, c)| (n, crate::node_maker(move || c.clone()))).collect();
            lib.nodes_mut().extend(own);
            lib.types_mut().extend(added);
        }
        if !made.choices.is_empty() {
            lib.choices_mut().extend(made.choices.iter().cloned());
        }
        let pipeline = self.built_with(Some(&lib))?;
        Ok(Assembled { own: made.own.iter().map(|(n, _)| n.to_string()).collect(), ..Assembled::of(pipeline, lib) })
    }

    /// A group: a value of the type of members named `ty`, its members given by
    /// [`Group::member`].
    #[track_caller]
    pub fn group(&self, ty: &str) -> Group<'_> {
        let all = &mut self.made.borrow_mut().groups;
        all.push(MadeGroup { name: None, ty: ty.into(), members: vec![], places: Places::made_at(Place::of_caller()) });
        Group { of: self, at: all.len() - 1 }
    }

    /// An output node handing what `from` gives to the caller.
    #[track_caller]
    pub fn output<'s>(&'s self, from: impl Into<Output<'s>>) -> Shown<'s> {
        let from = from.into();
        self.own(from.of, "an output shows");
        let all = &mut self.made.borrow_mut().outputs;
        all.push(MadeOutput { name: None, from: from.from, places: Places::made_at(Place::of_caller()) });
        Shown { of: self, at: all.len() - 1 }
    }

    /// Notes an object handed over by another pipeline, `of`.
    fn own(&self, of: &Pipeline, what: &str) {
        if !std::ptr::eq(self, of) {
            self.made.borrow_mut().wrong.push(format!("{what} an object of another pipeline"));
        }
    }

    /// The pipeline built, every value a number.
    pub fn built(&self) -> Result<BuiltPipeline, String> {
        self.built_with(None)
    }

    /// [`Pipeline::pipeline`], a knob's value also given as the name of one of its modes, as
    /// `lib`'s nodes and the pipeline's own ([`Pipeline::own_instance`]) declare them.
    pub fn built_in(&self, lib: &Library) -> Result<BuiltPipeline, String> {
        let choices = self.made.borrow().choices.clone();
        if choices.is_empty() {
            return self.built_with(Some(lib));
        }
        let mut lib = lib.clone();
        lib.choices_mut().extend(choices);
        self.built_with(Some(&lib))
    }

    fn built_with(&self, lib: Option<&Library>) -> Result<BuiltPipeline, String> {
        let made = self.made.borrow();
        if let Some(wrong) = made.wrong.first() {
            return Err(wrong.clone());
        }
        let given = made.units.iter().map(|k| (k.name.as_ref(), if k.members.is_empty() { k.devices.join("_") } else { "work_group".into() }));
        let units = names("unit", given, [])?;
        let knobs: Vec<String> = made.knobs.iter().map(|k| k.decl.name.to_string()).collect();
        for knob in &knobs {
            named_well("the pipeline's own knob", knob)?;
            let named = made.inputs.iter().map(|i| &i.name).chain(made.instances.iter().map(|n| &n.name)).chain(made.groups.iter().map(|g| &g.name));
            let mut named = named.chain(made.outputs.iter().map(|o| &o.name)).chain(made.edges.iter().map(|e| &e.how.observe));
            if named.any(|n| n.as_ref() == Some(knob)) {
                return Err(format!("the pipeline's own knob `{knob}` has the name of something it makes: a setting `{knob}=` would name both"));
            }
        }
        // Input nodes, nodes and groups are named together, in that order.
        let words = |ty: &str| ty.split_whitespace().collect::<Vec<_>>().join("_");
        let given = made.inputs.iter().map(|i| (i.name.as_ref(), words(&i.ty)));
        let given = given.chain(made.instances.iter().map(|n| (n.name.as_ref(), n.node.clone())));
        let given = given.chain(made.groups.iter().map(|g| (g.name.as_ref(), words(&g.ty))));
        let mut inputs = names("input node, node instance or group", given, &knobs)?;
        let mut instances = inputs.split_off(made.inputs.len());
        let groups = instances.split_off(made.instances.len());
        let end = |from: &Source| match from {
            Source::Input(at) => End { instance: inputs[*at].clone(), port: INPUT_PORT.into() },
            Source::Told(at, member) => {
                let port = member.as_ref().map_or(TOLD_PORT, |m| crate::members::name(TOLD_PORT, m));
                End { instance: inputs[*at].clone(), port: port.into() }
            }
            Source::NodeInstance(at, port) => End { instance: instances[*at].clone(), port: port.clone() },
            Source::Group(at, member) => End { instance: groups[*at].clone(), port: member.clone().unwrap_or(INPUT_PORT.into()) },
        };
        let given = made.outputs.iter().map(|o| {
            let shown = end(&o.from);
            (o.name.as_ref(), if matches!(o.from, Source::Input(_) | Source::Group(_, None)) { shown.instance } else { shown.port })
        });
        let outputs = names("output or observed edge", given, made.edges.iter().filter_map(|e| e.how.observe.as_ref()).chain(&knobs))?;

        let mut g = BuiltPipeline::default();
        for (k, name) in made.units.iter().zip(&units) {
            let driver = k.driver.map(|d| units[d].clone());
            let members = k.members.iter().map(|&m| units[m].clone()).collect();
            g.topology.units.push(UnitSpec { name: name.clone(), machine: k.machine.clone(), devices: k.devices.clone(), cores: k.cores, driver, members, places: k.places.clone() });
        }
        g.topology.default = made.default.map(|d| units[d].clone());
        let fallback = |(machine, unit, places): &(String, usize, Places)| crate::Fallback { machine: machine.clone(), unit: units[*unit].clone(), places: places.clone() };
        g.topology.fallbacks = made.fallbacks.iter().map(fallback).collect();
        g.places = made.places.clone();
        g.knobs.0 = made.knobs.iter().map(|k| {
            let makes = k.makes.0.iter().map(|&i| &inputs[i]).chain(k.makes.1.iter().map(|&n| &instances[n]));
            PipelineKnob { decl: k.decl, value: k.value, makes: makes.cloned().collect(), places: k.places.clone() }
        }).collect();
        for (i, name) in made.inputs.iter().zip(&inputs) {
            let fields = numbers(&i.fields, &[]).map_err(|e| format!("input node `{name}`: {e}"))?;
            g.inputs.push(InputSpec { name: name.clone(), ty: i.ty.clone(), fields, knobs: vec![], places: i.places.clone() });
        }
        for (n, name) in made.instances.iter().zip(&instances) {
            let own = lib.and_then(|l| Some((made.own.iter().find(|(c, _)| *c == n.node)?.1.make)(l)));
            let decl = own.or_else(|| lib.and_then(|l| l.node(&n.node)));
            // A generic node's knobs are of the type bound to it, known once the edges are; those of
            // one given choices are theirs too.
            let later = lib.is_some() && (decl.is_none() || !n.choices.is_empty());
            let decls = decl.map_or(vec![], |c| c.knobs);
            g.instances.push(InstanceSpec {
                id: name.clone(),
                node: n.node.clone(),
                knobs: if later { vec![] } else { numbers(&n.knobs, &decls).map_err(|e| format!("node instance `{name}`: {e}"))? },
                unit: n.unit.map(|k| units[k].clone()),
                api: n.api.clone(),
                on: n.on.clone(),
                by: n.by.clone(),
                of: n.of.clone(),
                choices: n.choices.clone(),
                places: n.places.clone(),
            });
        }
        for (m, name) in made.groups.iter().zip(&groups) {
            let members = m.members.iter().map(|(member, from)| (member.clone(), end(from))).collect();
            g.groups.push(GroupSpec { name: name.clone(), ty: m.ty.clone(), members, places: m.places.clone() });
        }
        for e in &made.edges {
            let (from, to) = (end(&e.from), End { instance: instances[e.to].clone(), port: e.port.clone() });
            let said = |why: String| format!("edge {from} -> {to}: {why}");
            let gate = |g: &Gate| Ok(GateSpec { knobs: numbers(&g.knobs, crate::gate::KNOBS)?, holds: None, places: g.places.clone() });
            g.edges.push(EdgeSpec {
                timing: e.how.timing().map_err(said)?,
                gates: e.how.gates.iter().map(gate).collect::<Result<_, String>>().map_err(said)?,
                observe: e.how.observe.clone(),
                places: e.how.places.clone(),
                from,
                to,
            });
        }
        for (k, n) in made.instances.iter().enumerate().filter(|(_, n)| !n.knobs.is_empty()) {
            let Some(lib) = lib.filter(|_| g.instances[k].knobs.is_empty()) else { continue };
            let word = n.knobs.iter().any(|(_, v)| matches!(v, Setting::Word(_)));
            let decl = word.then(|| crate::split::node_of(&g, lib, &instances[k])).flatten();
            // Of no node known, refused for that when compiled, a word is no value.
            let unknown = word && decl.is_none();
            let set: Values = n.knobs.iter().filter(|(_, v)| !unknown || matches!(v, Setting::Number(_))).cloned().collect();
            let decls = decl.map_or(vec![], |c| c.knobs);
            g.instances[k].knobs = numbers(&set, &decls).map_err(|e| format!("node instance `{}`: {e}", instances[k]))?;
        }
        for (o, name) in made.outputs.iter().zip(outputs) {
            for (call, at) in [(Call::Output, o.places.made), (Call::Named, o.places.said(Call::Named, ""))] {
                at.into_iter().for_each(|at| g.places.say(call, &name, at));
            }
            g.outputs.push((name, end(&o.from)));
        }
        Ok(g)
    }
}

/// The rounds of a knob that counts ([`Pipeline::times`]): 0, 1, ... What the pipeline makes until
/// they end, or this is dropped, is made by the knob.
pub struct Times<'s> {
    of: &'s Pipeline,
    at: usize,
    left: std::ops::Range<usize>,
}

impl Iterator for Times<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        let k = self.left.next();
        self.of.made.borrow_mut().knobs[self.at].counts = k.is_some();
        k
    }
}

impl Drop for Times<'_> {
    fn drop(&mut self) {
        self.of.made.borrow_mut().knobs[self.at].counts = false;
    }
}

/// Refuses `name` as the name of a `kind`: names are said joined to a port's or a knob's
/// (`INSTANCE.PORT`, `INSTANCE.KNOB=VALUE`), so one is a word holding neither `.` nor `=`.
fn named_well(kind: &str, name: &str) -> Result<(), String> {
    match name.is_empty() || name.contains(|c: char| c.is_whitespace() || c == '.' || c == '=') {
        true => Err(format!("{kind} `{name}`: a name is one word without `.` or `=`")),
        false => Ok(()),
    }
}

/// The names of the objects `made` of one kind (each: the name given, what it is), beside the
/// names `others`: the module's rule.
fn names<'a>(
    kind: &str,
    made: impl Iterator<Item = (Option<&'a String>, String)>,
    others: impl IntoIterator<Item = &'a String>,
) -> Result<Vec<String>, String> {
    let made: Vec<_> = made.collect();
    let mut taken = BTreeSet::new();
    for name in others.into_iter().chain(made.iter().filter_map(|m| m.0)) {
        named_well(kind, name)?;
        if !taken.insert(name.clone()) {
            return Err(format!("more than one {kind} named `{name}`"));
        }
    }
    let mut name = |(given, is): (Option<&String>, String)| match given {
        Some(name) => name.clone(),
        None => {
            let is = is.replace('.', "_");
            let numbered = (2..).map(|n| format!("{is}{n}"));
            let free = std::iter::once(is.clone()).chain(numbered).find(|n| !taken.contains(n)).expect("endless");
            taken.insert(free.clone());
            free
        }
    };
    let all: Vec<String> = made.into_iter().map(&mut name).collect();
    all.iter().try_for_each(|n| named_well(kind, n))?;
    Ok(all)
}

impl<'s> Unit<'s> {
    /// `set` made on it by the method `call`, saying what it names `of`.
    #[track_caller]
    fn with(self, call: Call, of: &str, set: impl FnOnce(&mut MadeUnit)) -> Self {
        let made = &mut self.of.made.borrow_mut().units[self.at];
        made.places.say(call, of, Place::of_caller());
        set(made);
        self
    }

    /// Names it.
    #[track_caller]
    pub fn named(self, name: &str) -> Self {
        self.with(Call::Named, "", |u| u.name = Some(name.into()))
    }

    /// How many cores it owns, no other unit's.
    #[track_caller]
    pub fn cores(self, cores: usize) -> Self {
        self.with(Call::Cores, "", |u| u.cores = Some(cores))
    }

    /// The unit whose cores its work is submitted from (else the default one's), where it owns
    /// none.
    #[track_caller]
    pub fn driven_by(self, unit: Unit<'s>) -> Self {
        self.of.own(unit.of, "a unit is driven by");
        self.with(Call::DrivenBy, "", |u| u.driver = Some(unit.at))
    }

    /// Puts it on the far machine `machine`, a name of the pipeline's: where that machine is,
    /// the run says ([`crate::far::reach`]); no pipeline holds it. Its devices are slots of
    /// that machine's run; an edge between it and a unit of another machine is a gate with a
    /// real far end ([`crate::far`]).
    #[track_caller]
    pub fn on_machine(self, machine: &str) -> Self {
        self.with(Call::Machine, machine, |u| u.machine = crate::Machine::Far(machine.into()))
    }
}

impl<'s> Input<'s> {
    /// `set` made on it by the method `call`, saying what it names `of`.
    #[track_caller]
    fn with(self, call: Call, of: &str, set: impl FnOnce(&mut MadeInput)) -> Self {
        let made = &mut self.of.made.borrow_mut().inputs[self.at];
        made.places.say(call, of, Place::of_caller());
        set(made);
        self
    }

    /// Names it.
    #[track_caller]
    pub fn named(self, name: &str) -> Self {
        self.with(Call::Named, "", |i| i.name = Some(name.into()))
    }

    /// Gives its value, before the caller sets one, with the field `name` set.
    #[track_caller]
    pub fn field(self, name: &str, value: impl Into<Setting>) -> Self {
        self.with(Call::Field, name, |i| i.fields.push((name.into(), value.into())))
    }

    /// What its source tells of its values, where its type is answered back ([`crate::Port::back`]):
    /// handed to any input of the type that is told in, whether or not anybody asks for less than all.
    /// Of a value several members of which are answered back, [`Input::told_of`] says which.
    pub fn told(self) -> Output<'s> {
        Output { of: self.of, from: Source::Told(self.at, None) }
    }

    /// What its source tells of the member `name` of its values (`PART`, or `PART.PART` of a member
    /// of a member, as [`Group::out`] names one).
    pub fn told_of(self, name: &str) -> Output<'s> {
        Output { of: self.of, from: Source::Told(self.at, Some(name.into())) }
    }
}

impl<'s> From<Input<'s>> for Output<'s> {
    fn from(i: Input<'s>) -> Output<'s> {
        Output { of: i.of, from: Source::Input(i.at) }
    }
}

impl<'s> Group<'s> {
    /// `set` made on it by the method `call`, saying what it names `of`.
    #[track_caller]
    fn with(self, call: Call, of: &str, set: impl FnOnce(&mut MadeGroup)) -> Self {
        let made = &mut self.of.made.borrow_mut().groups[self.at];
        made.places.say(call, of, Place::of_caller());
        set(made);
        self
    }

    /// Names it.
    #[track_caller]
    pub fn named(self, name: &str) -> Self {
        self.with(Call::Named, "", |g| g.name = Some(name.into()))
    }

    /// Hands it a reference to `from`, which is its member `name`.
    #[track_caller]
    pub fn member(self, name: &str, from: impl Into<Output<'s>>) -> Self {
        let from = from.into();
        self.of.own(from.of, "a group is given");
        self.with(Call::Member, name, |g| g.members.push((name.into(), from.from)))
    }

    /// Its member `name` alone.
    pub fn out(self, name: &str) -> Output<'s> {
        Output { of: self.of, from: Source::Group(self.at, Some(name.into())) }
    }
}

impl<'s> From<Group<'s>> for Output<'s> {
    fn from(g: Group<'s>) -> Output<'s> {
        Output { of: g.of, from: Source::Group(g.at, None) }
    }
}

impl<'s> NodeInstance<'s> {
    /// `set` made on it by the method `call`, saying what it names `of`.
    #[track_caller]
    fn with(self, call: Call, of: &str, set: impl FnOnce(&mut MadeInstance)) -> Self {
        let made = &mut self.of.made.borrow_mut().instances[self.at];
        made.places.say(call, of, Place::of_caller());
        set(made);
        self
    }

    /// Names it.
    #[track_caller]
    pub fn named(self, name: &str) -> Self {
        self.with(Call::Named, "", |n| n.name = Some(name.into()))
    }

    /// Sets its knob `name`.
    #[track_caller]
    pub fn knob(self, name: &str, value: impl Into<Setting>) -> Self {
        self.with(Call::Knob, name, |n| n.knobs.push((name.into(), value.into())))
    }

    /// Puts it on the unit `unit` (else it is on the default one).
    #[track_caller]
    pub fn within(self, unit: Unit<'s>) -> Self {
        self.of.own(unit.of, "a node instance is put on");
        self.with(Call::Within, "", |n| n.unit = Some(unit.at))
    }

    /// States the API it runs in.
    #[track_caller]
    pub fn api(self, name: &str) -> Self {
        self.with(Call::Api, "", |n| n.api = Some(name.into()))
    }

    /// States its devices, among its unit's; several split it.
    #[track_caller]
    pub fn on(self, devices: &[&str]) -> Self {
        self.with(Call::On, "", |n| n.on = owned(devices))
    }

    /// Of a `split`: names the way it divides by, among those the type of what it splits states
    /// ([`crate::Split::NAME`]; else the type's first).
    #[track_caller]
    pub fn by(self, algorithm: &str) -> Self {
        self.with(Call::By, "", |n| n.by = Some(algorithm.into()))
    }

    /// Of a `read`: names the type of the value it reads back from its raw stream, as an input
    /// node's is named ([`Pipeline::input`]).
    #[track_caller]
    pub fn of(self, ty: &str) -> Self {
        self.with(Call::Of, "", |n| n.of = Some(ty.into()))
    }

    /// Gives it one more choice of the knob `choice` is of ([`crate::choice`]), a way of a `write` or a
    /// `read` ([`crate::way`]): a mode of that knob after those stated for it, its knobs the node's.
    #[track_caller]
    pub fn choice(self, choice: Choice) -> Self {
        let name = self.of.choice_named(choice);
        self.with(Call::Choice, name, |n| n.choices.push(name.into()))
    }

    /// Another node instance of the node it is of, nothing said of it yet.
    #[track_caller]
    pub fn another(self) -> NodeInstance<'s> {
        let node = self.of.made.borrow().instances[self.at].node.clone();
        self.of.instance(&node)
    }

    /// What its output of the role `port` gives.
    pub fn out(self, port: impl OutputRole) -> Output<'s> {
        Output { of: self.of, from: Source::NodeInstance(self.at, port.name().into()) }
    }

    /// Hands its input of the role `port` a reference to `from`: the edge between them.
    #[track_caller]
    pub fn read(self, port: impl InputRole, from: impl Into<Output<'s>>) -> Edge<'s> {
        self.take(port, Read { from: from.into(), how: How::default() })
    }

    /// Hands its list input of the role `port` ([`crate::Port::list`](fn@crate::Port::list)) a reference to each
    /// of `values`, as members after those it has: the edges, in order.
    #[track_caller]
    pub fn read_each(self, port: impl InputRole, values: impl IntoIterator<Item = impl Into<Output<'s>>>) -> Vec<Edge<'s>> {
        let mut made = vec![];
        for from in values {
            made.push(self.read(self.next_member(port), from));
        }
        made
    }

    /// The member of its list `port` after the last it is handed.
    fn next_member(self, port: impl InputRole) -> PortRole {
        let made = self.of.made.borrow();
        let into = made.edges.iter().filter(|e| e.to == self.at).filter_map(|e| crate::lists::member(&e.port));
        port.member(into.filter(|m| m.0 == port.name()).map(|m| m.1 + 1).max().unwrap_or(0))
    }

    /// Hands its input of the role `port` the value `read`, marked as it says: the edge between them.
    #[track_caller]
    pub fn take(self, port: impl InputRole, read: Read<'s>) -> Edge<'s> {
        let Read { from, mut how } = read;
        self.of.own(from.of, "a node instance reads");
        how.places.made = Some(Place::of_caller());
        let port = how.number.map_or_else(|| port.name().to_string(), |k| format!("{}.{k}", port.name()));
        let all = &mut self.of.made.borrow_mut().edges;
        all.push(MadeEdge { from: from.from, to: self.at, port, how });
        Edge { of: self.of, at: all.len() - 1 }
    }
}

/// The methods saying how an edge is read, each giving `$gives`: of an edge made
/// ([`Edge`]), and of a value a node of a node type is handed ([`Reads`]).
macro_rules! says_how {
    ($gives:ty) => {
        /// Marks it `fuse`: it must be fused.
        #[track_caller]
        pub fn fuse(self) -> $gives {
            self.said(Call::Fuse, "", |e| e.marks.push(Timing::InRun { fuse: Some(true), said: false }))
        }

        /// Marks it `apart`: it is never fused.
        #[track_caller]
        pub fn apart(self) -> $gives {
            self.said(Call::Apart, "", |e| e.marks.push(Timing::InRun { fuse: Some(false), said: false }))
        }

        /// Marks it `synchronous`: read in the run it is made in, where its type's default is the
        /// other mode and it supports this one ([`crate::asking`]).
        #[track_caller]
        pub fn synchronous(self) -> $gives {
            self.said(Call::Synchronous, "", |e| e.marks.push(Timing::InRun { fuse: None, said: true }))
        }

        /// Marks it `iterated`: its value is read in the next round.
        #[track_caller]
        pub fn iterated(self) -> $gives {
            self.said(Call::Iterated, "", |e| e.marks.push(Timing::Iterated))
        }

        /// Marks it `late`: the value read is the one before.
        #[track_caller]
        pub fn late(self) -> $gives {
            self.said(Call::Late, "", |e| e.marks.push(Timing::Late))
        }

        /// Marks it `async`: its producer runs at its own pace.
        #[track_caller]
        pub fn asynchronous(self) -> $gives {
            self.said(Call::Asynchronous, "", |e| e.marks.push(Timing::asynchronous()))
        }

        /// Sets its knob `name`, one its mark declares.
        #[track_caller]
        pub fn knob(self, name: &str, value: impl Into<Setting>) -> $gives {
            self.said(Call::Knob, name, |e| e.knobs.push((name.into(), value.into())))
        }

        /// Hands its value to the caller under `name`.
        #[track_caller]
        pub fn observe(self, name: &str) -> $gives {
            self.said(Call::Observe, "", |e| e.observe = Some(name.into()))
        }

        /// Puts a gate on it, after those it has.
        #[track_caller]
        pub fn gate(self, mut gate: Gate) -> $gives {
            gate.places.made = Some(Place::of_caller());
            self.said(Call::Gate, "", |e| e.gates.push(gate))
        }
    };
}
use says_how;

impl Edge<'_> {
    /// `set` made on it by the method `call`, saying what it names `of`.
    #[track_caller]
    fn said(self, call: Call, of: &str, set: impl FnOnce(&mut How)) -> Self {
        let made = &mut self.of.made.borrow_mut().edges[self.at].how;
        made.places.say(call, of, Place::of_caller());
        set(made);
        self
    }

    says_how!(Self);
}

impl Shown<'_> {
    /// `set` made on it by the method `call`, saying what it names `of`.
    #[track_caller]
    fn with(self, call: Call, of: &str, set: impl FnOnce(&mut MadeOutput)) -> Self {
        let made = &mut self.of.made.borrow_mut().outputs[self.at];
        made.places.say(call, of, Place::of_caller());
        set(made);
        self
    }

    /// Names it.
    #[track_caller]
    pub fn named(self, name: &str) -> Self {
        self.with(Call::Named, "", |o| o.name = Some(name.into()))
    }
}
