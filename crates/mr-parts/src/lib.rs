//! The library of parts: node types (`nodes/<type>/`) with their nodes, each a file or a directory
//! there, edge types (`edges/<name>/`) and APIs (`apis/<name>/`), found by `build.rs`. Code outside a
//! part's own files never names it; only the nodes using an edge type name that type,
//! and nodes and edge types name the APIs they have code for.

// A pipeline's text names the library as `mr_parts`, built in as through a host.
extern crate self as mr_parts;

include!(concat!(env!("OUT_DIR"), "/parts.rs"));
include!(concat!(env!("OUT_DIR"), "/code.rs"));

// What the build derives of the parts' code, tested as the crate's own, and derived of a
// renderer's source as its host's build does ([`host::derived`]).
#[allow(dead_code)]
#[path = "../build/code.rs"]
mod build_code;
// What the build reads of the nodes laid out in their types' directories, tested likewise.
#[cfg(test)]
use build_code as code;
#[cfg(test)]
#[allow(dead_code)]
#[path = "../build/nodes.rs"]
mod build_nodes;

/// A test procedure, as its JSON states it: one of a node type (`nodes/TYPE/tests/`), or one every type
/// shares (at the root of `nodes/`), which those of the types call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Procedure {
    /// Its path in the library, without the extension.
    pub at: &'static str,
    /// What it does.
    pub does: &'static str,
    /// What it judges: a node against its reference, or either alone.
    pub judges: &'static str,
    /// The gate it runs in.
    pub gate: &'static str,
    /// The nodes whose JSON names it: none of a shared one.
    pub of: &'static [&'static str],
}

/// [`FAR`]'s literal, for text assembled at compile time (`concat!`), as the WGSL prelude is.
#[macro_export]
macro_rules! far {
    () => {
        3.0e38
    };
}

/// A renderer written as a Rust program (`pipelines/<name>.rs`), built into the library.
#[derive(Clone, Copy)]
pub struct Written {
    /// Its file's name, without the extension.
    pub name: &'static str,
    /// Its file's text, as built in.
    pub text: &'static str,
    /// Builds its pipeline in the one given.
    pub pipeline: fn(&mr_core::Pipeline),
}

impl Written {
    /// The pipeline it builds.
    pub fn built(&self) -> Result<mr_core::BuiltPipeline, String> {
        self.assembled().map(|a| a.pipeline)
    }

    /// What it builds, ready to compile ([`assembled`]); what it defines running its
    /// file's code, as the build derived it ([`mr_core::far::Code`]).
    pub fn assembled(&self) -> Result<mr_core::pipeline::Assembled, String> {
        self.assembled_with(&Default::default())
    }

    /// [`Written::assembled`], the pipeline given `settings` ([`assembled_with`]).
    pub fn assembled_with(&self, settings: &mr_core::pipeline::Settings) -> Result<mr_core::pipeline::Assembled, String> {
        let mut a = assembled_with(self.pipeline, settings).map_err(|e| format!("{}: {e}", self.name))?;
        let runs = PIPELINES_RUN.iter().find(|(n, _)| *n == self.name).map_or(&[][..], |(_, r)| *r);
        a.running(&runs.iter().map(|r| r.to_string()).collect::<Vec<_>>());
        Ok(a)
    }

    /// The pipeline it builds given `settings`.
    pub fn built_with(&self, settings: &mr_core::pipeline::Settings) -> Result<mr_core::BuiltPipeline, String> {
        self.assembled_with(settings).map(|a| a.pipeline)
    }

    /// What its head comment says it is.
    pub fn description(&self) -> String {
        head_comment(self.text)
    }

    /// Its text as written anew from the pipeline it builds ([`mr_core::pipeline::written`]),
    /// under its head comment.
    pub fn rewritten(&self) -> Result<String, String> {
        let library = library();
        mr_core::pipeline::written(&self.built()?, &self.description(), |node| typed(&library, node))
    }
}

/// What the head comment of the pipeline's source `text` (its `//!` lines) says, without its marks.
pub fn head_comment(text: &str) -> String {
    let lines = text.lines().map_while(|l| l.strip_prefix("//!"));
    lines.map(|l| l.strip_prefix(' ').unwrap_or(l)).collect::<Vec<_>>().join("\n")
}

/// The node `node` of `library` as the Rust value a pipeline places ([`parts::Nodes`]),
/// where it is one.
pub fn typed(library: &mr_core::Library, node: &str) -> Option<mr_core::pipeline::Typed> {
    let instance: parts::Nodes = node.parse().ok()?;
    let (_, ty) = mr_core::meta::type_of(library, &library.node(node)?)?;
    Some(mr_core::pipeline::Typed {
        module: "mr_parts::parts",
        value: instance.value(),
        inputs: ty.input_names(),
        outputs: ty.output_names(),
    })
}

/// What `pipeline` builds, ready to compile ([`mr_core::Pipeline::assembled`]): its pipeline, and
/// the library with the nodes it defines added, as a pipeline's code built in this process and one
/// built through its host ([`host`]) are compiled.
pub fn assembled(pipeline: impl FnOnce(&mr_core::Pipeline)) -> Result<mr_core::pipeline::Assembled, String> {
    assembled_with(pipeline, &Default::default())
}

/// [`assembled`], `pipeline` given `settings`: those of its own knobs as it builds
/// ([`mr_core::Pipeline::given`]), the others applied to what it built ([`set`]).
pub fn assembled_with(pipeline: impl FnOnce(&mr_core::Pipeline), settings: &mr_core::pipeline::Settings) -> Result<mr_core::pipeline::Assembled, String> {
    let s = mr_core::Pipeline::given(settings);
    pipeline(&s);
    let mut made = s.assembled(library())?;
    set(&mut made, settings)?;
    Ok(made)
}

/// `settings` applied to the pipeline `made` ([`mr_core::pipeline::Settings::apply`]), the
/// settings of an input node a world feeds left to the world ([`feed::fed_inputs`]): the one
/// place a pipeline's named settings are applied, for a shipped pipeline and a host's alike,
/// before anything is compiled or derived from it.
pub fn set(made: &mut mr_core::pipeline::Assembled, settings: &mr_core::pipeline::Settings) -> Result<(), String> {
    if settings.is_empty() {
        return Ok(());
    }
    let fed = feed::fed_inputs(&inputs_of(&made.pipeline));
    let fed: Vec<&str> = fed.iter().map(String::as_str).collect();
    settings.apply(&mut made.pipeline, &made.library, &fed)
}

/// The renderer of [`pipelines`] named `name`.
pub fn pipeline(name: &str) -> Option<Written> {
    pipelines().into_iter().find(|p| p.name == name)
}

/// The shipped pipeline whose own file `at` is (this crate's `pipelines/NAME.rs`), by its path
/// alone: nothing is read.
pub fn pipeline_file(at: impl AsRef<std::path::Path>) -> Option<Written> {
    let full = |p: &std::path::Path| p.canonicalize().ok();
    let at = full(at.as_ref())?;
    let own = |p: &Written| full(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("pipelines").join(format!("{}.rs", p.name)));
    pipelines().into_iter().find(|p| own(p) == Some(at.clone()))
}

/// The renderer at `at`: the name of one of [`pipelines`], or the path of its own file
/// (`pipelines/<name>.rs`) holding the text built in; `None` where that is a file of anything
/// else, a renderer's source not built in among them (built through its host: [`host`]), a copy
/// of a shipped one elsewhere too: that is its own.
pub fn pipeline_at(at: impl AsRef<std::path::Path>) -> Result<Option<Written>, String> {
    let at = at.as_ref();
    if let Some(p) = at.to_str().and_then(pipeline) {
        return Ok(Some(p));
    }
    if at.extension().is_none_or(|x| x != "rs") {
        return Ok(None);
    }
    let text = std::fs::read_to_string(at).map_err(|e| e.to_string())?;
    let full = |p: &std::path::Path| p.canonicalize().ok();
    let own = |p: &Written| full(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("pipelines").join(format!("{}.rs", p.name)));
    let built = pipelines().into_iter().find(|p| p.text == text && own(p).is_some_and(|o| full(at) == Some(o)));
    Ok(built)
}

/// An edge type as its directory declares it (`pub fn edge_type()` in its `mod.rs`): the types of
/// value it states, and what it offers of them beyond their ports.
#[derive(Default)]
pub struct EdgeType {
    /// A port of each type of value it states, but for the members of one it states, which are
    /// found by it ([`mr_core::Port::member`]).
    pub ports: Vec<mr_core::Port>,
    /// How its values are shown as an image.
    pub observers: Vec<Observer>,
    /// How its values are steered as a viewpoint.
    pub viewpoints: Vec<Viewpoint>,
    /// How its values are given as a width and height.
    pub dimensions: Vec<Dimensions>,
    /// How its values hold the view's number.
    pub view_numbers: Vec<ViewNumber>,
    /// Which features a value of it uses.
    pub uses: Vec<Uses>,
    /// What lies between two of its values.
    pub between: Vec<Between>,
    /// How a world's values of it are given in parts.
    pub parting: Vec<feed::Parting>,
}

impl EdgeType {
    /// The edge type of the values `port` carries, offering nothing: what it offers is stated
    /// over it (`EdgeType { observers, ..EdgeType::of(port) }`).
    pub fn of(port: fn(mr_core::PortRole) -> mr_core::Port) -> EdgeType {
        EdgeType::default().and(port(mr_core::PortRole::UNNAMED))
    }

    /// It, stating also the values `port` carries.
    pub fn and(mut self, port: mr_core::Port) -> EdgeType {
        self.ports.push(port);
        self
    }
}

/// What the edge types offer of one kind.
fn offered<T: Copy>(of: fn(&EdgeType) -> &[T]) -> Vec<T> {
    edge_types().iter().flat_map(|(_, t)| of(t)).copied().collect()
}

/// Every way an edge type offers to show its values as an image.
pub fn observers() -> Vec<Observer> {
    offered(|t| &t.observers)
}

/// Every way an edge type offers to steer its values as a viewpoint.
pub fn viewpoints() -> Vec<Viewpoint> {
    offered(|t| &t.viewpoints)
}

/// Every way an edge type offers to give its values as a width and height.
pub fn dimensions() -> Vec<Dimensions> {
    offered(|t| &t.dimensions)
}

/// Every way an edge type offers to hold the view's number.
pub fn view_numbers() -> Vec<ViewNumber> {
    offered(|t| &t.view_numbers)
}

/// Every way an edge type offers to say which features a value of it uses.
pub fn uses() -> Vec<Uses> {
    offered(|t| &t.uses)
}

/// Every way an edge type offers to say what lies between two of its values.
pub fn between() -> Vec<Between> {
    offered(|t| &t.between)
}

/// Every way an edge type offers to give a world's values in parts.
pub fn parting() -> Vec<feed::Parting> {
    offered(|t| &t.parting)
}

/// A way to steer values of one stored type as a viewpoint (an eye and a point looked at), as
/// a fly window does; edge types offer them ([`EdgeType::viewpoints`]), found by type.
#[derive(Clone, Copy)]
pub struct Viewpoint {
    pub ty: std::any::TypeId,
    /// The type's fields (`mr_core::Field`) holding the eye's x y z, then the target's.
    pub fields: [&'static str; 6],
    /// The eye and target of a value in its stored form.
    pub of: fn(&[u32]) -> Look,
    /// Makes a value in its stored form level: the eye kept, looking up or down by its lens alone.
    pub level: fn(&mut [u32]),
    /// The type's fields holding how the viewpoint moves; whoever gives values,
    /// one after the other, has each told the motion that led to it from those before
    /// ([`motion::Told`]).
    pub motion: &'static [&'static str],
    /// The knob of an input node of the type saying in how many terms it is told.
    pub terms: &'static mr_core::KnobDecl,
    /// Tells it.
    pub tell: Tell,
}

/// An eye and the point it looks at.
pub type Look = ([f64; 3], [f64; 3]);

/// A way to give values of one stored type as a width and height, as the command line (`WxH`)
/// and a window (its size) give an image's size; edge types offer them
/// ([`EdgeType::dimensions`]), found by type.
#[derive(Clone, Copy)]
pub struct Dimensions {
    pub ty: std::any::TypeId,
    /// The type's fields (`mr_core::Field`) holding the width and the height.
    pub fields: [&'static str; 2],
}

/// A way a stored type holds the view's number (which run this one is, counted from the
/// first, 1) as a part given on demand: set from outside with its value once a run, where the
/// value holds the part ([`runs`]); edge types offer them
/// ([`EdgeType::view_numbers`]), found by type.
#[derive(Clone, Copy)]
pub struct ViewNumber {
    pub ty: std::any::TypeId,
    /// The part of the type holding it.
    pub part: &'static str,
    /// The field (`mr_core::Field`) holding it where the value holds the part.
    pub field: &'static str,
}

/// Tells a value, in its stored form, what led to it: from the values before it
/// (the newest first), given these microseconds after the newest, in so many terms; set, it has
/// jumped from them.
pub type Tell = fn(&mut [u32], &[Vec<u32>], u32, usize, bool);

/// A world the pipeline's code feeds input nodes with, value by value, as the pipeline's code
/// around a pipeline does (a pipeline makes no world of its own): one value of one type (its
/// changes, how it ideally looks), all from one set of settings, given as its members' values. Each
/// is a part under
/// `worlds/` (`pub fn world()` in its `mod.rs`), found by the members it feeds.
#[derive(Clone)]
pub struct World {
    pub doc: &'static str,
    /// Its settings, declared as any knob is.
    pub settings: &'static [mr_core::KnobDecl],
    /// The type its value is of: its members' names and types, to any depth.
    pub port: fn(mr_core::PortRole) -> mr_core::Port,
    /// Its value as its members' values: the feed of the member at path `PART.PART` (as
    /// [`mr_core::members`] names a member of a member), `None` where it holds none.
    pub feed: feed::Member,
    /// The paths of its members that only repeat another by a rule (pictures made from the
    /// materials' colours): given where they are asked for, they use no feature.
    pub repeats: &'static [&'static str],
    /// Its settings for a test running it whole at a small size (name, value; the others at
    /// their defaults): stated by the world, empty where its defaults are small already.
    pub small: &'static [(&'static str, f64)],
}

impl World {
    /// Its settings' values where nothing is said.
    pub fn defaults(&self) -> Vec<f64> {
        self.settings.iter().map(|s| s.default_value()).collect()
    }

    /// The members of its value it feeds, to any depth: path, the member's port, its feed.
    pub fn members(&self) -> Vec<(String, mr_core::Port, NewFeed)> {
        let (mut out, mut todo) = (vec![], vec![(String::new(), (self.port)(mr_core::PortRole::UNNAMED))]);
        while let Some((path, port)) = todo.pop() {
            match port.parts.as_ref().filter(|p| p.members).map(|p| p.parts) {
                Some(parts) => {
                    for (k, part) in parts.iter().enumerate().rev() {
                        let at = if path.is_empty() { part.name.to_string() } else { format!("{path}.{}", part.name) };
                        todo.push((at, port.member(k)));
                    }
                }
                None => out.extend((self.feed)(&path).map(|new| (path, port, new))),
            }
        }
        out
    }

    /// The features its value uses at the settings `set` (name, value; the others at their
    /// defaults, a name it has not ignored), derived from what its first value holds: each
    /// member's, by the type's own say ([`uses`]), but for one only repeating another
    /// ([`World::repeats`](field@World::repeats)). The view's request defaults to them
    /// ([`Feeder::asked`]).
    pub fn features(&self, set: &[(&str, f64)]) -> std::collections::BTreeSet<&'static str> {
        let mut values = self.defaults();
        for (name, value) in set {
            self.settings.iter().position(|s| s.name == *name).into_iter().for_each(|i| values[i] = self.settings[i].rounded(*value));
        }
        self.features_at(&values)
    }

    /// [`World::features`] at the values `values` of its settings, in their order.
    pub(crate) fn features_at(&self, values: &[f64]) -> std::collections::BTreeSet<&'static str> {
        let all = uses();
        let mut out = std::collections::BTreeSet::new();
        for (_, port, new) in self.members().into_iter().filter(|m| !self.repeats.contains(&m.0.as_str())) {
            let says: Vec<&Uses> = all.iter().filter(|u| u.ty == port.ty).collect();
            if says.is_empty() {
                continue;
            }
            let words = new(values)();
            says.iter().for_each(|u| out.extend((u.features)(&words)));
        }
        out
    }

    /// The feed of its member of type `ty` (the first, by [`World::members`]' order).
    pub fn member_of(&self, ty: std::any::TypeId) -> Option<NewFeed> {
        self.members().into_iter().find(|m| m.1.ty == ty).map(|m| m.2)
    }
}

/// What of the worlds `all` (name, world) is refused, each in plain words: one declaring two
/// settings of one name ([`mr_core::model::declared_twice`]).
pub fn refused_worlds(all: &[(&'static str, World)]) -> Vec<String> {
    all.iter().filter_map(|(name, w)| mr_core::model::declared_twice(&format!("world `{name}`"), w.settings)).collect()
}

/// What is warned of the library `lib` and the worlds `all` (name, world), none of it refused:
/// what the core warns of a library ([`mr_core::meta::warned`]), and of the worlds' settings the
/// same. Said where a library is read: by the command line as it starts, by the editor in its log.
pub fn warned(lib: &mr_core::Library, all: &[(&'static str, World)]) -> Vec<String> {
    let worlds = all.iter().flat_map(|(name, w)| mr_core::model::unstated(&format!("world `{name}`"), w.settings));
    mr_core::meta::warned(lib).into_iter().chain(worlds).collect()
}

/// A world's feed of one member, made from its settings' values.
pub type NewFeed = fn(&[f64]) -> Feed;

/// A world's values one by one, each in its stored form.
pub type Feed = Box<dyn FnMut() -> Vec<u32> + Send>;

/// The input nodes of `pipeline` as a pipeline of it has them: name and type, an input of a type of
/// members standing as its members held (`NAME.PART`, [`mr_core::members`]). A pipeline the parts
/// are not traced in (it does not compile) has them as written.
pub fn inputs_of(pipeline: &mr_core::BuiltPipeline) -> Vec<(String, String)> {
    inputs_in(pipeline, &library())
}

/// [`inputs_of`] of a pipeline of `lib`.
fn inputs_in(pipeline: &mr_core::BuiltPipeline, lib: &mr_core::Library) -> Vec<(String, String)> {
    let traced = mr_core::members::as_compiled(pipeline, lib).ok();
    traced.as_ref().map_or(pipeline, |t| &t.pipeline).inputs.iter().map(|i| (i.name.clone(), i.ty.clone())).collect()
}

/// [`inputs_of`] of a pipeline of `lib` with every feature an output supports and its views say
/// nothing of asked for: the inputs a world feeds before it is known what to ask for
/// ([`Feeder::asked`]), one read only for a feature among them. Where the parts are not traced so,
/// those of `pipeline` itself.
pub fn inputs_asking(pipeline: &mr_core::BuiltPipeline, lib: &mr_core::Library) -> Vec<(String, String)> {
    let Ok((_, outputs)) = mr_core::features::apply(pipeline, lib) else { return inputs_in(pipeline, lib) };
    let supported = |f: &str| outputs.iter().any(|o| o.supported.contains(&f));
    inputs_with(pipeline, lib, |i, f| supported(f) && !i.fields.iter().any(|g| g.0 == f))
}

/// [`inputs_of`] of a pipeline of `lib` with every feature its views state switchable
/// ([`mr_core::compile::SWITCHABLE`]) asked for: the inputs any pipeline it is switched to has. One
/// only another combination has takes its values all the same, held for when a switch brings it
/// ([`mr_core::CompiledPipeline::set_input`]).
pub fn inputs_switched(pipeline: &mr_core::BuiltPipeline, lib: &mr_core::Library) -> Vec<(String, String)> {
    let said = |f: &(String, f64), feature: &str| f.1 == 1.0 && f.0.strip_prefix(mr_core::compile::SWITCHABLE) == Some(feature);
    inputs_with(pipeline, lib, |i, f| i.fields.iter().any(|g| said(g, f)))
}

/// [`inputs_of`] of a pipeline of `lib` with every feature `asked` names of an input node asked
/// for; those of `pipeline` itself where the parts are not traced so.
fn inputs_with(
    pipeline: &mr_core::BuiltPipeline,
    lib: &mr_core::Library,
    asked: impl Fn(&mr_core::pipeline::InputSpec, &str) -> bool,
) -> Vec<(String, String)> {
    let mut all = pipeline.clone();
    for i in &mut all.inputs {
        let parts = mr_core::input::stored_type(lib, &i.ty).ok().and_then(|p| p.parts);
        for &f in parts.map_or(&[][..], |p| p.stated) {
            if asked(i, f) {
                i.fields.retain(|g| g.0 != f);
                i.fields.push((f.into(), 1.0));
            }
        }
    }
    let traced = mr_core::members::as_compiled(&all, lib).is_ok();
    inputs_in(if traced { &all } else { pipeline }, lib)
}

/// What input node `name` of `pipeline`, as written, holds (its type and the parts of it its
/// readers read, as a pipeline's code compiled of the pipeline holds), and the port of that
/// element: a value set at it whole is of that. A pipeline the parts are not traced in (it does not
/// compile) holds none. A pipeline as compiled says it of itself
/// ([`mr_core::members::AsCompiled::input_held`]); an input of a type of members stands there as
/// its members, so asked by its written name it is refused, naming them (each is asked by its name,
/// as [`inputs_of`] gives it).
pub fn input_held(pipeline: &mr_core::BuiltPipeline, lib: &mr_core::Library, name: &str) -> Result<(mr_core::InputElement, mr_core::Port), String> {
    if let Ok(traced) = mr_core::members::as_compiled(pipeline, lib) {
        return traced.input_held(name);
    }
    let spec = pipeline.inputs.iter().find(|i| i.name == name).ok_or(format!("no input node `{name}`"))?;
    let port = mr_core::input::stored_type(lib, &spec.ty)?;
    Ok((mr_core::InputElement::given(&spec.ty, &port, 0), port.holding(0)))
}

/// The input nodes among `inputs` (name, type as [`mr_core::Port::category_name`] names it) whose
/// type an edge type offers [`Dimensions`] of, with them.
pub fn dimensioned(inputs: &[(String, String)]) -> Vec<(String, Dimensions)> {
    let lib = library();
    let all = dimensions();
    inputs
        .iter()
        .filter_map(|(name, ty)| {
            let port = mr_core::input::stored_type(&lib, ty).ok()?;
            all.iter().find(|d| d.ty == port.ty).map(|d| (name.clone(), *d))
        })
        .collect()
}

/// Gives every input node of `pipeline` whose type offers [`Dimensions`] the image's size `[w, h]`
/// in those fields, the rest of its value kept (from the next run).
pub fn set_size(pipeline: &mut mr_core::CompiledPipeline, [w, h]: [u32; 2]) -> Result<(), String> {
    for (name, d) in dimensioned(&pipeline.inputs()) {
        pipeline.set_input_field(&name, d.fields[0], w as f64)?;
        pipeline.set_input_field(&name, d.fields[1], h as f64)?;
    }
    Ok(())
}

/// The words of every input node of `pipeline` whose type offers [`Dimensions`]: its value in the
/// pipeline with the image's size `[w, h]` set, as a renderer takes inputs whole.
pub fn sized(pipeline: &mr_core::BuiltPipeline, size: [u32; 2]) -> Result<Vec<mr_core::InputValue>, String> {
    let lib = library();
    let mut out = vec![];
    for (name, d) in dimensioned(&inputs_of(pipeline)) {
        let spec = pipeline.inputs.iter().find(|i| i.name == name).expect("an input of the pipeline");
        let (element, port) = input_held(pipeline, &lib, &name)?;
        let words = mr_core::input::with_fields(&port, None, &spec.fields)?;
        out.push((name, element, mr_core::input::with_fields(&port, words, &d.set(size))?.expect("fields given")));
    }
    Ok(out)
}

impl Dimensions {
    /// The fields to set for a width and height.
    pub fn set(&self, [w, h]: [u32; 2]) -> Vec<(String, f64)> {
        vec![(self.fields[0].into(), w as f64), (self.fields[1].into(), h as f64)]
    }
}

impl Viewpoint {
    /// The fields to set for an eye looking at a target.
    pub fn set(&self, eye: [f64; 3], target: [f64; 3]) -> Vec<(String, f64)> {
        self.fields.iter().zip(eye.iter().chain(&target)).map(|(f, v)| (f.to_string(), *v)).collect()
    }
}

/// The outputs an observer shows, as images, by name (`extent` as in [`show`]).
pub fn images(outputs: &[mr_core::compile::Output], extent: Option<[u32; 2]>) -> Vec<(String, image::Image)> {
    outputs.iter().filter_map(|o| Some((o.name.clone(), show(o, extent)?))).collect()
}

pub(crate) mod bands;
pub mod box_tree;
pub mod boxed;
pub mod boxes;
pub mod cone;
pub(crate) mod crossing;
pub mod spot;
pub(crate) mod directions;
pub mod display;
pub mod divide;
pub mod mean;
pub mod motion;
pub mod narrowing;
pub mod edits;
pub mod feed;
pub(crate) mod featured;
pub mod flown;
pub mod formed;
/// The attribute on a node's functions, for a pipeline's own nodes.
pub use mr_macros::functions;
pub mod folding;
pub mod libraries;
pub(crate) mod light_at;
pub mod list;
pub(crate) mod held;
pub mod host;
pub mod view_number;
pub mod image;
pub(crate) mod indirect;
pub mod blend;
pub mod double;
pub mod paced;
pub mod paint;
pub(crate) mod picked;
pub(crate) mod real;
pub mod parts;
pub mod passed;
pub mod probe;
pub mod reach;
pub mod tree_mesh;
pub mod truth;
pub mod random;
#[cfg(test)]
pub(crate) mod same_bits;
mod setting;
pub mod side;
pub(crate) mod sides;
pub mod sink;
pub mod through;

pub use feed::{Asked, Clock, Fed, Feeder};

/// A way a stored type says which features a value of it uses, given in its stored form (a
/// list of media holding one: media); edge types offer them ([`EdgeType::uses`]),
/// found by type. What a world uses follows from its members' values ([`World::features`]).
#[derive(Clone, Copy)]
pub struct Uses {
    pub ty: std::any::TypeId,
    pub features: fn(words: &[u32]) -> Vec<&'static str>,
}

/// A way a stored type whose values are changes ([`mr_core::Port::changes`]) says what lies
/// between two of its values, in their stored form: the changes making what `to` makes of
/// nothing out of what `from` makes of nothing. An element alike in both is left out, and one
/// `to` has not is taken away. Edge types offer them ([`EdgeType::between`]), found by type. Every
/// such type a world feeds has one: the feeder says by it what is held now ([`Feeder`]).
#[derive(Clone, Copy)]
pub struct Between {
    pub ty: std::any::TypeId,
    pub changes: fn(from: &[u32], to: &[u32]) -> Vec<u32>,
}

/// A way to show values of one stored type: what is seen of one, given in its stored form with
/// the extent of the grid it was written over; edge types offer them
/// ([`EdgeType::observers`]), found by type. `None`: the words do not fill that grid.
#[derive(Clone, Copy)]
pub struct Observer {
    pub ty: std::any::TypeId,
    pub seen: for<'a> fn(words: &'a [u32], extent: [u32; 2]) -> Option<image::Seen<'a>>,
    /// The colour of one element in the languages of APIs, each by the API's name, for pictures made
    /// on a device ([`paint`]): the function `shown` of where its first word stands among the value's
    /// `words`, giving red, green and blue in linear light as `seen` does.
    pub code: &'static [(&'static str, &'static str)],
}

impl Observer {
    /// Its code for the API `api`, if it has one.
    pub fn code_for(&self, api: &str) -> Option<&'static str> {
        self.code.iter().find(|c| c.0 == api).map(|c| c.1)
    }
}

/// How many words an element of stored type `ty` holding the parts `parts` has, and the observer
/// showing it, if an edge type offers one.
pub(crate) fn observed(ty: &str, parts: &[String]) -> Option<(usize, Observer)> {
    let port = mr_core::input::stored_type(&library(), ty).ok()?.holding_parts(parts)?;
    let observer = observers().into_iter().find(|o| o.ty == port.ty)?;
    Some((port.stored?.words, observer))
}

/// What is seen of an output of a run, for any display ([`image::Seen::on`]), if an edge type's
/// observer shows its type and its writer wrote it over a grid (else `extent`, when given, is
/// taken as that grid).
pub fn seen(output: &mr_core::compile::Output, extent: Option<[u32; 2]>) -> Option<image::Seen<'_>> {
    let (_, observer) = observed(&output.ty, &output.parts)?;
    (observer.seen)(&output.words, output.extent.or(extent)?)
}

/// What is [`seen`] of an output, as an image for the pipeline's SDR display and for files.
pub fn show(output: &mr_core::compile::Output, extent: Option<[u32; 2]>) -> Option<image::Image> {
    seen(output, extent).map(image::Seen::image)
}

/// Whether an observer shows values of stored type `ty` (named as [`mr_core::Port::category_name`]
/// names it).
pub fn shown(ty: &str) -> bool {
    mr_core::input::stored_type(&library(), ty).is_ok_and(|p| observers().iter().any(|o| o.ty == p.ty))
}

#[cfg(feature = "planted")]
#[doc(hidden)]
pub mod planted;
