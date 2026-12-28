//! What the library declares, as the editor needs it: from declarations only.
use std::{
    any::TypeId,
    borrow::Cow,
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, LazyLock},
};

use mr_core::of_system::{OF_SYSTEM, SystemKnob};
use mr_core::{
    scoring,
    Node, Feature, BuiltPipeline, KnobDecl, Library, Meaning, MetaField, Mode, Need, Number, Port, Stored, TypeFn, ApiDecl, ApiFacts, Cache, NodeType,
    compile::Output,
    pipeline::{CONVERSION_FIELDS, EdgeSpec, End, InputSpec, InstanceSpec},
    input, meta,
    worker::{Declared, Reported},
};

use mr_parts::{Dimensions, Viewpoint};

use crate::{
    boundary::By,
    doc::{EdgeId, Item},
};

/// The fields of a value of `port`'s type, their defaults those of its empty value.
fn held_fields(port: &mr_core::Port) -> Vec<KnobDecl> {
    let fields = port.stored.map_or(&[][..], |s| s.fields);
    let words = if fields.is_empty() { vec![] } else { input::empty(port) };
    let decl = |f: &mr_core::Field| {
        let word = words.get(f.word).copied().unwrap_or(0);
        let empty = match f.number {
            Number::F32 => f32::from_bits(word) as f64,
            Number::U32 => word as f64,
            Number::I32 => word as i32 as f64,
        };
        KnobDecl { name: f.name, default: Some(empty), ..KnobDecl::NONE }
    };
    fields.iter().map(decl).collect()
}

/// What field `field` of an input node of the type named `ty` is where nothing says it: a field of
/// its value, or a knob of the input node; `None`: neither.
pub(crate) fn field_default(lib: &Library, ty: &str, field: &str) -> Option<f64> {
    let port = input::stored_type(lib, ty).ok()?;
    let knobs = input::declared(&port).map(|k| k.knob);
    held_fields(&port).into_iter().chain(knobs).find(|k| k.name == field).map(|k| k.default_value())
}

/// The declared default of knob `knob` of node instance `instance` of `graph`; `None`: it has none
/// of that name.
pub(crate) fn knob_default(lib: &Library, graph: &BuiltPipeline, instance: &str, knob: &str) -> Option<f64> {
    lib.node_knobs(&mr_core::split::node_of(graph, lib, instance)?).iter().find(|k| k.name == knob).map(|k| k.default_value())
}

/// A port, as its node declares it (or only as an edge names it).
#[derive(Clone, Debug, PartialEq)]
pub struct PortAbout {
    pub name: String,
    /// Its type's name; `None`: not declared, no edge at it tells.
    pub ty: Option<String>,
    /// What its type is, in its category's sentence (declared beside the type).
    pub ty_doc: Option<String>,
    pub need: Need,
    /// Whether it takes an asynchronous edge.
    pub asynchronous: bool,
    /// Of an input, the one it starts as ([`mr_core::Port::starts_as`](field@mr_core::Port::starts_as)).
    pub starts_as: Option<&'static str>,
    /// Of an input, whether it is a list ([`mr_core::Port::list`](field@mr_core::Port::list)),
    /// each edge into it entering a member of its own ([`Described::instance`]).
    pub list: bool,
    /// Whether its type, or the one member it stands as, has a stored form (a value an output node can hand out).
    pub stored: bool,
    /// Whether its node declares it, or does without it ([`Described::unread`]).
    pub declared: bool,
    /// What else its declaration says, a line each.
    pub notes: Vec<String>,
}

impl PortAbout {
    /// Whether the port named `end` is of its role: it, or a member of a list of it, whichever of the two
    /// its node takes ([`mr_core::lists::entered`]).
    pub fn takes(&self, end: &str) -> bool {
        self.name == end || mr_core::lists::member(end).is_some_and(|m| m.0 == self.name)
    }

    /// The port an edge more into it at node instance `id` of `graph` enters: it, or of a list the
    /// member after those there.
    pub fn entered(&self, graph: &BuiltPipeline, id: &str) -> String {
        if !self.list {
            return self.name.clone();
        }
        let there = graph.edges.iter().filter(|e| e.to.instance == id).filter_map(|e| mr_core::lists::member(&e.to.port));
        format!("{}.{}", self.name, there.filter(|m| m.0 == self.name).map(|m| m.1 + 1).max().unwrap_or(0))
    }
}

/// A node.
#[derive(Clone)]
pub struct About {
    pub doc: &'static str,
    pub inputs: Vec<PortAbout>,
    pub outputs: Vec<PortAbout>,
    pub knobs: Vec<KnobDecl>,
    /// Its node type's name and doc, if one is declared for its ports.
    pub node_type: Option<(&'static str, &'static str)>,
    /// What it is within its node type: (field, value) ([`meta::facts`]).
    pub meta: Vec<(&'static str, &'static str)>,
    /// Whether it is a reference of its type.
    pub reference: bool,
    /// Whether it is unchecked: it names no reference and is nothing else to the checks.
    pub unchecked: bool,
    /// The corner cases of its type, and the inputs and outputs of its own, its checks leave
    /// untested, in words ([`scoring::untested`]).
    pub untested: Vec<String>,
    /// The APIs it has code in.
    pub apis: Vec<&'static str>,
    /// Why the library refuses its description, if it does ([`meta::refusal`]).
    pub refused: Option<String>,
}

impl About {
    /// What is said of its correctness: that it is unchecked, or each corner case of its type,
    /// input and output it is not tested at; of one fully tested, nothing.
    pub fn correctness(&self) -> Option<String> {
        if self.unchecked { Some("unchecked".into()) } else { scoring::not_fully_tested(&self.untested) }
    }
}

/// A node type, as its part declares it.
#[derive(Clone)]
pub struct NodeTypeAbout {
    pub name: &'static str,
    pub doc: &'static str,
    /// The edge types its nodes take and give.
    pub takes: Vec<String>,
    pub gives: Vec<String>,
    /// The fields of the metadata each states.
    pub fields: &'static [MetaField],
}

/// An edge type of the library.
#[derive(Clone, Debug)]
pub struct EdgeTypeAbout {
    pub name: String,
    /// What it is, in its category's sentence (declared beside the type).
    pub doc: Option<String>,
    /// The words of an element's stored form; `None`: an open value.
    pub words: Option<usize>,
    pub fields: Vec<&'static str>,
    /// Its optional functions, and what there is of each where its provider has not its own.
    pub functions: Vec<String>,
    /// The parts given on demand: name and doc.
    pub parts: Vec<(&'static str, &'static str)>,
    /// The ports carrying it, `node.port`, those that give it apart from those that take it.
    pub given: Vec<String>,
    pub taken: Vec<String>,
}

impl EdgeTypeAbout {
    /// What it is, in a line.
    pub fn said(&self) -> String {
        let mut out = vec![match self.words {
            Some(1) => "stored, 1 word an element".to_string(),
            Some(n) => format!("stored, {n} words an element"),
            None => "open: functions, not stored".into(),
        }];
        if !self.fields.is_empty() {
            out.push(format!("fields {}", self.fields.join(", ")));
        }
        if !self.parts.is_empty() {
            out.push(format!("parts {}", self.parts.iter().map(|p| p.0).collect::<Vec<_>>().join(", ")));
        }
        out.join("; ")
    }
}

/// An API: what it states of itself, and the device slots it reaches here.
#[derive(Clone, Debug)]
pub struct ApiAbout {
    pub name: &'static str,
    pub facts: Vec<String>,
    pub slots: Vec<(&'static str, bool)>,
}

/// A device slot of this host.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub name: &'static str,
    /// Whether the default unit lives on it.
    pub host: bool,
    /// The APIs that reach it.
    pub apis: Vec<&'static str>,
}

/// A node instance of a pipeline: its node's declaration, and the ports its edges name that it has
/// not.
#[derive(Clone)]
pub struct InstanceAbout {
    /// `None`: the library has no such node.
    pub node: Option<About>,
    pub inputs: Vec<PortAbout>,
    pub outputs: Vec<PortAbout>,
}

/// Something off (0) or on (1) as a knob is declared, `on` by default.
pub(crate) fn feature(name: &'static str, on: bool, doc: &'static str) -> KnobDecl {
    const OFF_ON: &[Mode] = &[Mode { value: 0.0, name: "off" }, Mode { value: 1.0, name: "on" }];
    KnobDecl { name, default: Some(f64::from(u8::from(on))), doc, modes: OFF_ON, ..KnobDecl::NONE }
}

/// A field of an input node's value, as the pipeline gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldAbout {
    pub name: String,
    pub value: f64,
    /// How it is declared: a knob of the input node's as its type does, a field with its value
    /// in the type's empty value as its default, a feature off and on; `None`: the type has no
    /// such field.
    pub decl: Option<KnobDecl>,
}

/// A world the pipeline may feed input nodes with.
#[derive(Clone)]
pub struct WorldAbout {
    pub name: &'static str,
    pub doc: &'static str,
    /// Its settings.
    pub settings: &'static [KnobDecl],
    /// The types it feeds.
    types: Vec<TypeId>,
    /// Their names.
    pub feeds: Vec<String>,
    /// Its members' feeds, each made from its settings' values.
    made: Vec<(TypeId, mr_parts::NewFeed)>,
    /// Its picture, made at the first asking.
    picture: std::sync::Arc<std::sync::OnceLock<Option<Picture>>>,
}

/// A picture of a world: its first value, of the first type it feeds an edge type shows, as that
/// edge type's observer shows it.
pub type Picture = std::sync::Arc<mr_parts::image::Image>;

impl WorldAbout {
    /// Its picture at its settings' defaults, made at the first asking and kept; `None` when no
    /// type it feeds is shown.
    pub fn picture(&self) -> Option<Picture> {
        let make = || {
            let defaults: Vec<f64> = self.settings.iter().map(|s| s.default_value()).collect();
            let observers = mr_parts::observers();
            self.made.iter().find_map(|(ty, feed)| {
                let o = observers.iter().find(|o| o.ty == *ty)?;
                (o.seen)(&feed(&defaults)(), [0, 0]).map(|s| std::sync::Arc::new(s.image()))
            })
        };
        self.picture.get_or_init(make).clone()
    }
}

/// Where a reason or a failure belongs.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// A node or edge, and the port of it, if one is named.
    Item(Item, Option<String>),
    Unit(String),
    /// A knob of the pipeline's own.
    Knob(String),
}

/// What a document's nodes are looked up in: the library described, one for all of them, and
/// beside it what the document's own pipeline defines, no other's.
pub struct Described {
    shared: Arc<Shared>,
    /// The nodes the pipeline defines, as it declares them: found by name, not listed among
    /// the library's.
    own: HashMap<&'static str, About>,
    /// The library described, with what the pipeline defines added: what a node instance's node is
    /// made from ([`Described::of_instance`]).
    lib: Library,
    /// What was last said of node instances whose node is made for what is bound to them.
    typed: RefCell<Vec<(BuiltPipeline, String, Option<About>)>>,
}

impl Default for Described {
    /// This crate's library, described once in this process, and nothing of a pipeline's own.
    fn default() -> Described {
        static LIBRARY: LazyLock<(Arc<Shared>, Library)> = LazyLock::new(|| {
            let lib = mr_parts::library();
            (Arc::new(Shared::new(&lib)), lib)
        });
        Described { shared: LIBRARY.0.clone(), own: HashMap::new(), lib: LIBRARY.1.clone(), typed: RefCell::default() }
    }
}

impl std::ops::Deref for Described {
    type Target = Shared;
    fn deref(&self) -> &Shared {
        &self.shared
    }
}

/// The library described, whatever a pipeline defines.
pub struct Shared {
    nodes: HashMap<&'static str, About>,
    /// The name each type a port carries is shown by.
    names: HashMap<TypeId, String>,
    /// The stored types, by name.
    types: Vec<(String, Port)>,
    pub apis: Vec<&'static str>,
    pub devices: Vec<Device>,
    pub worlds: Vec<WorldAbout>,
    pub node_types: Vec<NodeTypeAbout>,
    pub edge_types: Vec<EdgeTypeAbout>,
    pub api_facts: Vec<ApiAbout>,
    pub features: BTreeMap<&'static str, Feature>,
    viewpoints: Vec<Viewpoint>,
    dimensions: Vec<Dimensions>,
    /// The types an observer shows, by name.
    shown: HashSet<String>,
}

/// The device slots some API of `lib` reaches here, the default unit's the one the system runs on.
fn devices(lib: &Library) -> Vec<Device> {
    let system = lib.system().map(|(_, on)| on);
    let mut out: Vec<Device> = vec![];
    for (api, decl) in lib.apis() {
        for reach in (decl.reaches)() {
            match out.iter_mut().find(|d| d.name == reach.device) {
                Some(d) => d.apis.push(api),
                None => out.push(Device { name: reach.device, host: system == Some(reach.device), apis: vec![api] }),
            }
        }
    }
    out
}

/// What is said of an input an edge stands unread at.
pub const UNREAD: &str = "an input the node there does without, or whose role it reads from an earlier edge: the edge stands unread, and a node having the input reads it";

/// A port of a node; `name`: its type's.
fn port(p: &Port, name: String) -> PortAbout {
    let mut notes = vec![];
    match p.need {
        Need::Always => {}
        Need::Optional => notes.push("may be left unconnected".into()),
        Need::OneOf(group) => notes.push(format!("one of the group `{group}` must be connected")),
    }
    if p.modes.is_some_and(|m| m.takes(true)) {
        notes.push("takes an async edge".into());
    }
    if let Some(input) = p.starts_as {
        notes.push(format!("fed late or iterated, starts as this run's `{input}`"));
    }
    if let Some(output) = p.kept_as {
        notes.push(format!("given back what `{output}` was kept as on disk, by the system: no edge enters it"));
    }
    if let Some(output) = p.reads_own {
        notes.push(format!("reads its own node instance's `{output}` as an async edge the system makes: no edge enters it"));
    }
    if p.list {
        notes.push(format!("a list: each edge enters a member of its own (`{0}.0`, `{0}.1`), in the order of their numbers", p.name));
    }
    if !p.only_with.is_empty() {
        notes.push(format!("exists only with {}", mr_core::features::named(p.only_with.iter().map(|f| f.name))));
    }
    if p.spare && p.needed_while.is_empty() {
        notes.push("the node instance does those features without it too".into());
    }
    if !p.needed_while.is_empty() {
        let asked = p.needed_while.iter().filter_map(|s| if let mr_core::Said::Requested(f) = s { Some(*f) } else { None });
        notes.push(format!("needed only where {} are requested together", mr_core::features::named(asked)));
    }
    if !p.offers.is_empty() {
        notes.push(format!("offers {}", p.offers.join(", ")));
    }
    if !p.uses.is_empty() {
        notes.push(format!("uses {}", p.uses.iter().map(|u| u.0).collect::<Vec<_>>().join(", ")));
    }
    if !p.carries.is_empty() {
        notes.push(format!("carries the features of {}", p.carries.join(", ")));
    }
    if !p.reads.is_empty() {
        notes.push(format!("reads the parts {}", p.reads.iter().map(|r| r.0).collect::<Vec<_>>().join(", ")));
    }
    let stored = p.stored_form().is_some();
    // A port of several members is as each of them is.
    if !stored && !p.has_members() {
        notes.push("an open value: functions, not stored".into());
    }
    PortAbout { name: p.name.into(), ty: Some(name), ty_doc: p.category.map(|k| k.sentence()), need: p.need, asynchronous: p.modes.is_some_and(|m| m.takes(true)), starts_as: p.starts_as, list: p.list, stored, declared: true, notes }
}

/// The edge types of `lib`, by name, each with the ports carrying it.
fn edge_types(lib: &Library, names: &HashMap<TypeId, String>) -> Vec<EdgeTypeAbout> {
    let made = lib.made();
    let named = |p: &Port| names.get(&p.ty).cloned().unwrap_or_else(|| p.category_name());
    let about = |p: &Port| EdgeTypeAbout {
        name: named(p),
        doc: p.category.map(|k| k.sentence()),
        words: p.stored.map(|s| s.words),
        fields: p.stored.map_or(vec![], |s| s.fields.iter().map(|f| f.name).collect()),
        functions: p.type_fns.iter().map(function).collect(),
        parts: p.parts.as_ref().map_or(vec![], |p| p.parts.iter().map(|p| (p.name, p.doc)).collect()),
        given: vec![],
        taken: vec![],
    };
    let mut out: BTreeMap<String, EdgeTypeAbout> = made.edges.iter().map(|p| (named(p), about(p))).collect();
    for part in &made.parts {
        let c = &part.node;
        for (p, gives) in c.inputs.iter().map(|p| (p, false)).chain(c.outputs.iter().map(|p| (p, true))) {
            let t = out.get_mut(&named(p)).expect("the library lists every type a port carries");
            let ports = if gives { &mut t.given } else { &mut t.taken };
            ports.push(format!("{}.{}", part.name, p.name));
        }
    }
    out.into_values().collect()
}

/// An optional function, and what there is of it without a provider's own.
fn function(f: &TypeFn) -> String {
    let apis = |list: &[(&str, &str)]| list.iter().map(|l| l.0).collect::<Vec<_>>().join(", ");
    let mut out = f.name.to_string();
    if !f.default.is_empty() {
        out += &format!("; default in {}", apis(f.default));
    }
    out
}

/// What an API states of itself.
fn api(name: &'static str, decl: &ApiDecl) -> ApiAbout {
    let ApiFacts { native, shader, fuses, ties, repeats, band } = decl.facts;
    let either = |is, yes: &str, no: &str| if is { yes.to_string() } else { no.to_string() };
    let mut facts = vec![
        either(native, "native: runs nodes' own Rust code on values of the process", "runs code as text, on words in buffers of its device"),
        either(fuses, "fuses: computes a value read at its own index in place", "does not fuse"),
    ];
    if shader {
        facts.push("its text is a shader, checked for well-formedness without a device".into());
    }
    facts.extend(ties.iter().map(|t| format!("ties of {:?} scatters: {} {}", t.combine, t.case, t.mode)));
    if !repeats.is_empty() {
        facts.push(format!("runs functions scattering by {} several times per call", repeats.iter().map(|c| format!("{c:?}")).collect::<Vec<_>>().join(", ")));
    }
    facts.push(match band {
        1 => "runs each call of a function alone".into(),
        u32::MAX => "runs any number of a function's calls as one band, sharing room".into(),
        n => format!("runs up to {n} calls of a function as one band, sharing room"),
    });
    facts.push(match decl.cache {
        Cache::None(why) => format!("keeps no builds on disk: {why}"),
        Cache::Kept { .. } => "keeps builds on disk".into(),
    });
    ApiAbout { name, facts, slots: (decl.reaches)().iter().map(|r| (r.device, r.host)).collect() }
}

/// Whether `c`, of a type of form `form`, fits it and is nothing to the checks.
fn unchecked(fields: &'static [MetaField], c: &Node) -> bool {
    meta::means(&NodeType { fields, ..NodeType::default() }, c) == Ok(None)
}

/// The node `c` of `lib`, named `name`, described; the types its ports carry named by
/// `names` (those not there added).
fn about(lib: &Library, names: &mut HashMap<TypeId, String>, name: &str, c: Node) -> About {
    let apis = lib.apis().iter().map(|a| a.0).filter(|a| lib.has_code(&c, a)).collect();
    let mut all = |ports: &[Port]| ports.iter().map(|p| port(p, names.entry(p.ty).or_insert_with(|| p.category_name()).clone())).collect();
    About {
        doc: c.doc,
        inputs: all(&c.inputs),
        outputs: all(&c.outputs),
        node_type: meta::type_of(lib, &c).map(|(n, t)| (n, t.doc)),
        meta: meta::facts(&lib.made(), &c),
        reference: meta::meaning(lib, &c) == Some(Meaning::Reference),
        unchecked: meta::type_of(lib, &c).is_some_and(|(_, t)| unchecked(t.fields, &c)),
        untested: scoring::untested(lib, name, &c),
        refused: meta::refusal(lib, name, &c),
        knobs: lib.node_knobs(&c),
        apis,
    }
}

impl Shared {
    fn new(lib: &Library) -> Shared {
        let types = input::stored_types(lib);
        let mut names: HashMap<TypeId, String> = types.iter().map(|(n, p)| (p.ty, n.clone())).collect();
        let made = lib.made();
        let nodes = made.parts.iter().map(|p| (p.name, about(lib, &mut names, p.name, p.node.clone()))).collect();
        let named = |ty: TypeId, else_: &str| names.get(&ty).cloned().unwrap_or_else(|| else_.into());
        let world = |(name, w): (_, mr_parts::World)| {
            let made: Vec<(TypeId, mr_parts::NewFeed)> = w.members().into_iter().map(|m| (m.1.ty, m.2)).collect();
            let types: Vec<TypeId> = made.iter().map(|f| f.0).collect();
            let feeds = types.iter().map(|t| named(*t, "a type no port carries")).collect();
            WorldAbout { name, doc: w.doc, settings: w.settings, feeds, types, made, picture: Default::default() }
        };
        let node_type = |(name, t): &(&'static str, NodeType)| {
            let own = |role: &str, e: &mr_core::EdgeOf| format!("{} (`{role}`) where a node has it", made.edge_named(e));
            let takes = t.inputs.iter().map(|i| made.edge_named(&i.edge)).chain(t.input_roles.iter().map(|i| own(i.name, &i.edge))).collect();
            let gives = t.outputs.iter().map(|o| made.edge_named(&o.edge)).chain(t.output_roles.iter().map(|o| own(o.name, &o.edge))).collect();
            NodeTypeAbout { name, doc: t.doc, takes, gives, fields: t.fields }
        };
        let observers = mr_parts::observers();
        Shared {
            nodes,
            node_types: made.types.iter().map(node_type).collect(),
            edge_types: edge_types(lib, &names),
            api_facts: lib.apis().iter().map(|(n, d)| api(n, d)).collect(),
            shown: types.iter().filter(|(_, p)| observers.iter().any(|o| o.ty == p.ty)).map(|t| t.0.clone()).collect(),
            types,
            apis: lib.apis().iter().map(|a| a.0).collect(),
            devices: devices(lib),
            worlds: mr_parts::worlds().into_iter().map(world).collect(),
            features: mr_core::features::declared(lib),
            viewpoints: mr_parts::viewpoints(),
            dimensions: mr_parts::dimensions(),
            names,
        }
    }
}

impl Described {
    /// The library `lib` described, nothing of a pipeline's own beside it.
    pub fn new(lib: &Library) -> Described {
        Described { shared: Arc::new(Shared::new(lib)), own: HashMap::new(), lib: lib.clone(), typed: RefCell::default() }
    }

    /// This crate's library and what a pipeline defines, its nodes and the choices it gives
    /// node instances, as its host reported them.
    pub fn of_pipeline(reported: &Reported) -> Described {
        let (library, lib) = (Described::default(), mr_parts::host::library(reported));
        let mut names = library.names.clone();
        let described = |d: &Declared| {
            let c = lib.node(d.name)?;
            let alone = unchecked(CONVERSION_FIELDS, &c);
            let about = about(&lib, &mut names, d.name, c);
            // Of a type the pipeline defines too, which no library here holds: its own holds
            // the node to it, and its fields is that of every such type.
            Some((d.name, match (about.node_type, d.node_type) {
                (None, Some(ty)) => {
                    let (node_type, refused) = (Some((ty, "A node type the pipeline defines.")), None);
                    About { node_type, refused, unchecked: alone, ..about }
                }
                _ => about,
            }))
        };
        Described { own: reported.own.iter().filter_map(described).collect(), lib, ..library }
    }

    /// The library described, with what the pipeline defines added.
    pub fn lib(&self) -> &Library {
        &self.lib
    }

    /// Every node, by name.
    pub fn nodes(&self) -> Vec<(&'static str, &About)> {
        let mut all: Vec<_> = self.nodes.iter().map(|(n, a)| (*n, a)).collect();
        all.sort_by_key(|c| c.0);
        all
    }

    /// Every stored type an input node may be of: its name, its fields' names.
    pub fn stored_types(&self) -> Vec<(&str, Vec<&'static str>)> {
        let fields = |p: &Port| p.stored.map_or(vec![], |s| s.fields.iter().map(|f| f.name).collect());
        self.types.iter().map(|(n, p)| (n.as_str(), fields(p))).collect()
    }

    /// The features an input node of type `ty` requests by its knobs
    /// ([`mr_core::Parts::stated`](field@mr_core::Parts::stated)).
    pub fn stated(&self, ty: &str) -> &'static [&'static str] {
        self.types.iter().find(|t| t.0 == ty).and_then(|t| t.1.parts.as_ref()).map_or(&[], |p| p.stated)
    }

    /// The knobs of the system ([`mr_core::of_system`]) an input node of type `ty` has: all, of a
    /// type stating features.
    pub fn of_system(&self, ty: &str) -> &'static [SystemKnob] {
        if self.stated(ty).is_empty() { &[] } else { OF_SYSTEM }
    }

    /// The stored type named `ty`.
    fn stored_type(&self, ty: &str) -> Option<TypeId> {
        self.types.iter().find(|t| t.0 == ty).map(|t| t.1.ty)
    }

    /// The stored form of `output`'s values: of its type holding its parts.
    pub fn value(&self, output: &Output) -> Option<Stored> {
        self.types.iter().find(|t| t.0 == output.ty)?.1.holding_parts(&output.parts)?.stored
    }

    /// Whether an observer shows values of type `ty`.
    pub fn shows(&self, ty: &str) -> bool {
        self.shown.contains(ty)
    }

    /// The worlds feeding inputs of type `ty`: of a type of members, those feeding one of its
    /// members, to any depth ([`mr_core::members`]).
    pub fn feeding(&self, ty: &str) -> Vec<&WorldAbout> {
        let Some(port) = self.types.iter().find(|t| t.0 == ty).map(|t| &t.1) else { return vec![] };
        let mut types = vec![];
        let mut todo = vec![port.clone()];
        while let Some(p) = todo.pop() {
            types.push(p.ty);
            if let Some(parts) = p.parts.as_ref().filter(|q| q.members) {
                todo.extend((0..parts.parts.len()).map(|k| p.member(k)));
            }
        }
        self.worlds.iter().filter(|w| types.iter().any(|t| w.types.contains(t))).collect()
    }

    /// The viewpoint steering values of type `ty`.
    pub(crate) fn viewpoint(&self, ty: &str) -> Option<&Viewpoint> {
        let ty = self.stored_type(ty)?;
        self.viewpoints.iter().find(|v| v.ty == ty)
    }

    /// How values of type `ty` are given a width and height.
    pub fn dimensions(&self, ty: &str) -> Option<&Dimensions> {
        let ty = self.stored_type(ty)?;
        self.dimensions.iter().find(|d| d.ty == ty)
    }

    /// What drives field `field` of an input of type `ty` unless it is typed, if anything does.
    pub(crate) fn driver(&self, ty: &str, field: &str) -> Option<By> {
        if self.viewpoint(ty).is_some_and(|v| v.fields.contains(&field)) {
            return Some(By::Flown);
        }
        self.dimensions(ty).filter(|d| d.fields.contains(&field)).map(|_| By::View)
    }

    /// The device the default unit lives on.
    pub fn host(&self) -> Option<&Device> {
        self.devices.iter().find(|d| d.host)
    }

    /// The devices of a node's unit (those of them this host has).
    pub(crate) fn devices_of(&self, graph: &BuiltPipeline, unit: Option<&str>) -> Vec<&Device> {
        match unit {
            None => self.host().into_iter().collect(),
            Some(k) => {
                let on = graph.topology.unit(k).map_or(&[][..], |u| &u.devices);
                on.iter().filter_map(|d| self.devices.iter().find(|e| e.name == d)).collect()
            }
        }
    }

    /// Whether what an output hands on has a stored form (`true` where that is not known).
    pub fn stored(&self, graph: &BuiltPipeline, from: &End) -> bool {
        let Some(n) = graph.instances.iter().find(|n| n.id == from.instance) else { return true };
        let about = self.of_instance(graph, n);
        about.and_then(|c| c.outputs.iter().find(|p| p.name == from.port).map(|p| p.stored)).unwrap_or(true)
    }

    pub fn node(&self, name: &str) -> Option<&About> {
        self.nodes.get(name).or_else(|| self.own.get(name))
    }

    /// The node that node instance `instance` of `graph` is an instance of: the one of the name it
    /// gives, or the one the compiler makes of that name for what is bound to it
    /// ([`mr_core::split::node_of`]).
    pub fn of_instance(&self, graph: &BuiltPipeline, instance: &InstanceSpec) -> Option<Cow<'_, About>> {
        if let Some(about) = self.node(&instance.node) {
            return Some(Cow::Borrowed(about));
        }
        let kept = |t: &&(BuiltPipeline, String, Option<About>)| t.1 == instance.id && t.0 == *graph;
        if let Some(t) = self.typed.borrow().iter().find(kept) {
            return t.2.clone().map(Cow::Owned);
        }
        let made = mr_core::split::node_of(graph, &self.lib, &instance.id);
        let made = made.map(|c| about(&self.lib, &mut self.names.clone(), &instance.node, c));
        let mut typed = self.typed.borrow_mut();
        // As many as the generic nodes of the graphs open are likely to be.
        if typed.len() >= 64 {
            typed.remove(0);
        }
        typed.push((graph.clone(), instance.id.clone(), made.clone()));
        made.map(Cow::Owned)
    }

    /// The input `port` that node `name` does without: it has none, and another node of
    /// its node type has it ([`meta::does_without`], over the descriptions, a
    /// pipeline's own nodes among them). An edge into it stays, unread while `name` is there.
    pub fn unread(&self, name: &str, port: &str) -> Option<&PortAbout> {
        let c = self.node(name)?;
        let ty = c.node_type?.0;
        if c.inputs.iter().any(|p| p.takes(port)) {
            return None;
        }
        let of_type = self.nodes.values().chain(self.own.values()).filter(|o| o.node_type.is_some_and(|t| t.0 == ty));
        of_type.flat_map(|o| &o.inputs).find(|p| p.takes(port))
    }

    /// Whether the edge `e` stands unread: into an input the node there does without, or of a role
    /// it reads from an earlier edge ([`mr_core::lists::entered`]).
    pub fn stands_unread(&self, graph: &BuiltPipeline, e: &EdgeSpec) -> bool {
        let Some(n) = graph.instances.iter().find(|n| n.id == e.to.instance) else { return false };
        let of_another = || {
            let c = self.node(&n.node)?;
            let inputs: Vec<(&str, bool)> = c.inputs.iter().map(|p| (p.name.as_str(), p.list)).collect();
            let edges: Vec<&EdgeSpec> = graph.edges.iter().filter(|e| e.to.instance == n.id).collect();
            let into: Vec<&str> = edges.iter().map(|e| e.to.port.as_str()).collect();
            let at = edges.iter().position(|o| o.from == e.from && o.to == e.to)?;
            Some(mr_core::lists::entered(&inputs, &into)[at].is_none())
        };
        self.unread(&n.node, &e.to.port).is_some() || of_another() == Some(true)
    }

    /// The type an edge's end carries, as its node or input node declares it.
    pub fn carried(&self, graph: &BuiltPipeline, end: &End, output: bool) -> Option<String> {
        if let Some(n) = graph.instances.iter().find(|n| n.id == end.instance) {
            let c = self.of_instance(graph, n)?;
            let ports = if output { &c.outputs } else { &c.inputs };
            return ports.iter().find(|p| p.takes(&end.port))?.ty.clone();
        }
        // A group's whole; a member alone is the output it is given.
        if let Some(g) = graph.groups.iter().find(|g| output && g.name == end.instance) {
            return match &graph.sources(end)[..] {
                [one] if one != end => self.carried(graph, one, output),
                _ => Some(g.ty.clone()),
            };
        }
        // What is told of its value has the type of whatever reads it.
        let value = output && end.port == mr_core::pipeline::INPUT_PORT;
        graph.inputs.iter().find(|i| value && i.name == end.instance).map(|i| i.ty.clone())
    }

    /// The type an edge is of: its source's, else its target's.
    pub fn edge_type(&self, graph: &BuiltPipeline, e: &EdgeSpec) -> Option<String> {
        self.carried(graph, &e.from, true).or_else(|| self.carried(graph, &e.to, false))
    }

    /// What there is to say of `instance`, its ports as `graph` has them: a list stands as its
    /// members bound, in the order of their numbers, and the one an edge more enters; an input
    /// taking one value as itself and the members of its role bound for another node, of which it
    /// reads the first.
    pub fn instance(&self, graph: &BuiltPipeline, instance: &InstanceSpec) -> InstanceAbout {
        let node = self.of_instance(graph, instance).map(Cow::into_owned);
        let (declared, mut outputs) = node.as_ref().map_or((vec![], vec![]), |c| (c.inputs.clone(), c.outputs.clone()));
        let mut inputs = vec![];
        for p in declared {
            let of = |e: &&EdgeSpec| e.to.instance == instance.id && e.to.port != p.name && p.takes(&e.to.port);
            let mut names: Vec<String> = graph.edges.iter().filter(of).map(|e| e.to.port.clone()).collect();
            names.sort_by_key(|n| mr_core::lists::member(n).map(|m| m.1));
            names.dedup();
            if !p.list {
                let need = if names.is_empty() { p.need } else { Need::Optional };
                inputs.push(PortAbout { need, ..p.clone() });
                let left = |name: &str| graph.edges.iter().any(|e| e.to.instance == instance.id && e.to.port == *name && self.stands_unread(graph, e));
                inputs.extend(names.into_iter().map(|name| {
                    let notes = if left(&name) { vec![UNREAD.into()] } else { vec![] };
                    PortAbout { name, need, notes, ..p.clone() }
                }));
                continue;
            }
            // With a member the list is connected: one more is as may be.
            let need = if names.is_empty() { p.need } else { Need::Optional };
            names.push(p.entered(graph, &instance.id));
            inputs.extend(names.into_iter().map(|name| PortAbout { name, need, ..p.clone() }));
        }
        let named = |list: &mut Vec<PortAbout>, end: &End, ty: Option<String>| {
            if end.instance == instance.id && !list.iter().any(|p| p.name == end.port) {
                list.push(PortAbout { name: end.port.clone(), ty, ty_doc: None, need: Need::Optional, asynchronous: false, starts_as: None, list: false, stored: true, declared: false, notes: vec!["no such port is declared".into()] });
            }
        };
        for e in graph.edges.iter().filter(|e| e.to.instance == instance.id) {
            if let Some(p) = self.unread(&instance.node, &e.to.port).filter(|_| !inputs.iter().any(|i| i.name == e.to.port)) {
                inputs.push(PortAbout { name: e.to.port.clone(), notes: vec![UNREAD.into()], ..p.clone() });
            }
        }
        for e in &graph.edges {
            named(&mut inputs, &e.to, self.carried(graph, &e.from, true));
            named(&mut outputs, &e.from, self.carried(graph, &e.to, false));
        }
        for (_, end) in &graph.outputs {
            named(&mut outputs, end, None);
        }
        InstanceAbout { node, inputs, outputs }
    }

    /// The knob `name` of the node `of`, or of an input node of the type `of`.
    pub fn knob(&self, of: &str, name: &str) -> Option<KnobDecl> {
        let instances = self.node(of).into_iter().flat_map(|a| a.knobs.iter().copied());
        let ports = self.types.iter().filter(|(n, _)| n == of).map(|(_, port)| port);
        let inputs = ports.flat_map(|port| input::declared(port).map(|k| k.knob));
        instances.chain(inputs).find(|k| k.name == name)
    }

    /// The fields of input node `i` with their values as the pipeline gives them (the type's
    /// empty value where it does not); those the type has not are shown too, but none of how a
    /// viewpoint moves: whoever steers it tells that ([`mr_parts::motion`]).
    pub fn fields(&self, i: &InputSpec) -> Vec<FieldAbout> {
        let given = |name: &str| i.fields.iter().rev().find(|(n, _)| n == name).map(|f| f.1);
        let mut out = vec![];
        let about = |k: KnobDecl| FieldAbout { name: k.name.into(), value: given(k.name).unwrap_or(k.default_value()), decl: Some(k) };
        if let Some((_, port)) = self.types.iter().find(|(n, _)| *n == i.ty) {
            let told = self.viewpoint(&i.ty).map_or(&[][..], |v| v.motion);
            out.extend(held_fields(port).into_iter().filter(|k| !told.contains(&k.name)).map(about));
            // The features it requests by its knobs: 0 (not requested) where unsaid.
            for &name in port.parts.as_ref().map_or(&[][..], |p| p.stated) {
                out.push(about(feature(name, false, "")));
            }
            // A view's knobs of the system: as the system has them where unsaid.
            for f in self.of_system(&i.ty) {
                out.push(about(feature(f.name, f.default, f.doc)));
            }
            // The input node's knobs, no part of its value: their defaults where unsaid.
            out.extend(input::declared(port).map(|k| about(k.knob)));
        }
        for (name, value) in &i.fields {
            if !out.iter().any(|f| f.name == *name) {
                out.push(FieldAbout { name: name.clone(), value: *value, decl: None });
            }
        }
        out
    }
}

/// Where the place `at`, as the compiler or a failed pipeline writes it, is in `graph`: an edge
/// (`a.out -> b.in`), a node or a port or function of one (`a`, `a.x`), several of them
/// between commas, an input or output node, a unit or a device of units, a knob of the pipeline's
/// own. Empty: nowhere.
pub fn places(graph: &BuiltPipeline, at: &str) -> Vec<Place> {
    if let Some((from, to)) = at.split_once(" -> ") {
        let edge = graph.edges.iter().find(|e| e.from.to_string() == from && e.to.to_string() == to);
        return match edge {
            Some(e) => vec![Place::Item(Item::Edge(EdgeId::of(e)), None)],
            None => [from, to].iter().flat_map(|end| places(graph, end)).collect(),
        };
    }
    let mut out: Vec<Place> = vec![];
    for part in at.split(", ") {
        let (name, port) = part.split_once('.').map_or((part, None), |(n, p)| (n, Some(p.to_string())));
        if graph.instances.iter().any(|n| n.id == name) {
            out.push(Place::Item(Item::NodeInstance(name.into()), port.clone()));
        }
        if graph.inputs.iter().any(|i| i.name == name) {
            out.push(Place::Item(Item::Input(name.into()), None));
        }
        if graph.outputs.iter().any(|(o, _)| o == part) {
            out.push(Place::Item(Item::Output(part.into()), None));
        }
        out.extend(graph.topology.units.iter().filter(|u| u.name == part || u.devices.iter().any(|d| d == part)).map(|u| Place::Unit(u.name.clone())));
        out.extend(graph.knobs.named(part).map(|k| Place::Knob(k.decl.name.into())));
    }
    out.dedup();
    out
}


/// The hash's start: one that spreads the hues of types met together.
const SEED: u64 = 73_848;

/// A colour of `name`, the same wherever it is shown: its hue from a hash of the name, of one
/// lightness and saturation, the hues of errors and warnings left out.
pub fn colour(name: &str) -> [u8; 3] {
    let hash = name.bytes().fold(SEED, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    let hash = (hash ^ hash >> 29).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let hue = (50.0 + (hash >> 32) as f64 / 2f64.powi(32) * 300.0).to_radians();
    // OKLCH, which keeps the lightness seen alike over the hues.
    let (l, a, b) = (0.76, 0.125 * hue.cos(), 0.125 * hue.sin());
    let cube = |x: f64| x * x * x;
    let (l, m, s) = (
        cube(l + 0.396_337_777_4 * a + 0.215_803_757_3 * b),
        cube(l - 0.105_561_345_8 * a - 0.063_854_172_8 * b),
        cube(l - 0.089_484_177_5 * a - 1.291_485_548 * b),
    );
    let rgb = [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_700_9 * s,
    ];
    rgb.map(|c: f64| {
        let c = c.clamp(0.0, 1.0);
        let c = if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
        (c * 255.0).round() as u8
    })
}
