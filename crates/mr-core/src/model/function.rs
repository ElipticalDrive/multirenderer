//! A node's functions and the facts each states: domain, reads, writes.
#[cfg(doc)]
use super::*;
use super::{Knobs, Port};
use std::{collections::HashMap, panic::Location};

/// The name a shape states, and where it stands in the source: what it is known by. Neither its
/// function's address (each part of a build may hold a copy) nor its own (no constant can hold that
/// of another library's static on Windows).
#[derive(Clone, Copy, Debug)]
struct Named {
    name: &'static str,
    at: &'static Location<'static>,
}

impl PartialEq for Named {
    fn eq(&self, other: &Named) -> bool {
        self.name == other.name
    }
}

impl Named {
    /// Whether both are one declaration. A crate reads the path of another's source whole, its own
    /// from the workspace's root.
    fn is(&self, other: &Named) -> bool {
        let (a, b) = (self.at, other.at);
        let one_file = a.file().ends_with(b.file()) || b.file().ends_with(a.file());
        self.name == other.name && one_file && (a.line(), a.column()) == (b.line(), b.column())
    }
}

/// How a value's stored words give a grid's width and height: declared once, as a constant, and the
/// same shape is the same name. Two shapes of one name are refused where nodes are listed and
/// where a pipeline holds both ([`stated_twice`]).
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    named: Named,
    of: fn(&[u32]) -> [u32; 2],
}

impl PartialEq for Shape {
    fn eq(&self, other: &Shape) -> bool {
        self.named == other.named
    }
}

impl Shape {
    /// The shape `name`, which `of` the words gives.
    #[track_caller]
    pub const fn new(name: &'static str, of: fn(&[u32]) -> [u32; 2]) -> Shape {
        Shape { named: Named { name, at: Location::caller() }, of }
    }
    /// The width and height `words` state.
    pub fn of(&self, words: &[u32]) -> [u32; 2] {
        (self.of)(words)
    }
}

/// How a node's own knobs give a grid's width and height: declared once, as a constant, and known
/// by its name, as a [`Shape`] is.
#[derive(Clone, Copy, Debug)]
pub struct KnobShape {
    named: Named,
    of: fn(&Knobs) -> [u32; 2],
}

impl PartialEq for KnobShape {
    fn eq(&self, other: &KnobShape) -> bool {
        self.named == other.named
    }
}

impl KnobShape {
    /// The shape `name`, which `of` the knobs gives.
    #[track_caller]
    pub const fn new(name: &'static str, of: fn(&Knobs) -> [u32; 2]) -> KnobShape {
        KnobShape { named: Named { name, at: Location::caller() }, of }
    }
    /// The width and height `knobs` state.
    pub fn of(&self, knobs: &Knobs) -> [u32; 2] {
        (self.of)(knobs)
    }
}

/// Of the grids of `sizes`, each with who states it, the first two whose shapes are two
/// declarations of one name, which would pass as one: who states each, and why they are refused.
pub(crate) fn stated_twice<W: std::fmt::Display>(sizes: impl IntoIterator<Item = (W, GridSize)>) -> Option<([W; 2], String)> {
    let mut seen: HashMap<(bool, &str), (W, Named)> = HashMap::new();
    for (who, size) in sizes {
        let (of_knobs, named) = match size {
            GridSize::Extent { shape, .. } => (false, shape.named),
            GridSize::Knobs(shape) => (true, shape.named),
        };
        match seen.remove(&(of_knobs, named.name)) {
            Some((first, known)) if !known.is(&named) => {
                let why = format!(
                    "two shapes are named `{}`, one at {}:{} ({first}), one at {}:{} ({who}), and a shape is known by its name: give one another",
                    named.name, known.at.file(), known.at.line(), named.at.file(), named.at.line()
                );
                return Some(([first, who], why));
            }
            known => _ = seen.insert((of_knobs, named.name), known.unwrap_or((who, named))),
        }
    }
    None
}

/// What a grid's width and height are stated from (its indices run row by row, `width *
/// height` of them): what the running compiled pipeline changes is an input's value, what something
/// outside it controls a knob of the node.
#[derive(Clone, Copy, Debug)]
pub enum GridSize {
    /// A value: input `input` of the function's node, whose stored words `shape` turns into
    /// the size. The value's edge type states the shapes it gives. Two grids stated from the
    /// same value by the same shape are the same grid. The system reads the value before the
    /// function runs, as it reads any input the function reads. Exported by its own name
    /// (`Extent { input, shape }`).
    Extent {
        /// The input (index among the node's inputs) whose value states the size.
        input: usize,
        /// The width and height from the words of that input's stored value.
        shape: &'static Shape,
    },
    /// The node's own knobs, as they stand when the function runs: one set while the pipeline
    /// runs gives the new size from the next run on. Two functions of one node by the same
    /// shape run over the same grid; those of two nodes never, each having knobs of its own.
    Knobs(&'static KnobShape),
}

impl GridSize {
    /// The input whose value states the size; none for one the node's knobs state.
    pub fn input(self) -> Option<usize> {
        match self {
            GridSize::Extent { input, .. } => Some(input),
            GridSize::Knobs(_) => None,
        }
    }
    /// The width and height for a node made of `knobs`, `words` giving the stored words of the
    /// value on an input; none where that input has none.
    pub(crate) fn of(self, knobs: &Knobs, words: impl FnOnce(usize) -> Option<Vec<u32>>) -> Option<[u32; 2]> {
        match self {
            GridSize::Extent { input, shape } => Some(shape.of(&words(input)?)),
            GridSize::Knobs(shape) => Some(shape.of(knobs)),
        }
    }
}

impl PartialEq for GridSize {
    fn eq(&self, other: &GridSize) -> bool {
        match (self, other) {
            (GridSize::Extent { input: a, shape: x }, GridSize::Extent { input: b, shape: y }) => a == b && x == y,
            (GridSize::Knobs(x), GridSize::Knobs(y)) => x == y,
            (GridSize::Extent { .. }, GridSize::Knobs(_)) | (GridSize::Knobs(_), GridSize::Extent { .. }) => false,
        }
    }
}

impl Eq for GridSize {}

/// What one call of a function covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain {
    /// Once per run.
    Once,
    /// Once per item of the set an input carries (its index).
    /// Once per item of the set carried by input `input`, in that input's order.
    Items {
        /// The input (index among the node's inputs) carrying the set.
        input: usize,
    },
    /// Once per index of a grid of the size stated ([`GridSize`]). Calls are told their index (column
    /// and row) and the grid's width and height.
    Grid(GridSize),
    /// Called with any argument by whoever reads the output (a ray, a cell). In the dynamic
    /// form the node hands over, once per run, a value whose functions readers call.
    Open,
}

/// How a function reads one of its inputs or the node's own state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// At the call's own index (pointwise). A once-a-run function has no index and states
    /// none.
    AtOwn,
    /// At any index (gather).
    AtAny,
    /// By calling the input's open functions.
    Calls,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// What a function reads: one of its inputs, or the node's state.
pub enum Read {
    /// One of its inputs, read the way `how` says.
    Input {
        /// The input, by index among the node's inputs.
        input: usize,
        /// At which index it is read.
        how: Access,
    },
    /// The node's own state.
    State,
}

/// How a function writes an output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    /// One value at its own index (for `Once`, the run's one value).
    One,
    /// Zero or more items into a set.
    Emit,
    /// A value of open functions that readers call.
    Callable,
    /// Values written at any indices of the output, a grid of the extent its port states
    /// ([`Port::sized`]), any number per call, several landing on one index combined as stated. The
    /// domain need not be the output's: a function over items may scatter into a grid.
    Scatter(Combine),
    /// The whole grid of the size stated, by the one call of a once-a-run function (each value
    /// may follow from those before it, as errors passed on along the rows): its node's own
    /// [`DynInstance::call`] in a native API, never code built together.
    Whole(GridSize),
}

/// How a scatter combines the values landing on one index. The list grows when a technique
/// needs more; every match over it is complete, so a further one is refused by the compiler
/// wherever it is not yet handled, never taken for another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Combine {
    /// Each value comes with a distance; the nearest wins (of equally near ones the lowest item's,
    /// over rounds the earlier round's). An index nothing lands on holds what the function states as
    /// empty. Where the system asks ([`Io::write_keys`], [`Group::wants_keys`]: the scatter's grids
    /// are joined, those of the rounds it is read after or those of the shares its node is split
    /// into), the function also hands it the distance that won at each index, and its item, as
    /// the built code of every API does ([`crate::Bind::Keys`]).
    Nearest,
    /// Each index is written at most once (by one call, once); an index nothing lands on holds
    /// the empty value.
    Unique,
    /// As the element's type states ([`crate::Element::COMBINE`]): every value landing on an
    /// index combined into it by the type's combine, in the order they land where it is ordered;
    /// an index nothing lands on holds the combine's empty element.
    Stated,
}

impl Combine {
    /// Whether a scatter of it hands the key that won at each index where the system asks
    /// ([`crate::Io::write_keys`]): the grids of rounds and of shares join by those keys.
    pub fn keyed(self) -> bool {
        match self {
            Combine::Nearest => true,
            Combine::Unique | Combine::Stated => false,
        }
    }
    /// Joins `from`, a later grid of the scatter (elements of `size` words), into `into`, the
    /// join so far of earlier ones of the same extent, by this combine: unique, each index
    /// nothing landed on so far (all its words zero) taken from `from`; nearest wins, each index
    /// whose key in `keys` (`from`'s, then the join's, one per index: a distance and an item) is
    /// strictly higher, with its key (of equally near ones the lower item's, the earlier where the
    /// keys tell none); stated, each index combined by `stated`,
    /// the native code of the type's combine ([`crate::CombineCode::Native`]). Keys and that code
    /// are asked only by the combine that needs them.
    pub fn join_words(
        self,
        size: usize,
        into: &mut [u32],
        from: &[u32],
        keys: Option<(&[u64], &mut [u64])>,
        stated: Option<crate::NativeCombine>,
    ) {
        assert_eq!(into.len(), from.len(), "a scatter's grid changed size between the grids joined");
        let pairs = into.chunks_mut(size).zip(from.chunks(size));
        match self {
            Combine::Unique => {
                for (a, w) in pairs.filter(|(a, _)| a.iter().all(|&x| x == 0)) {
                    a.copy_from_slice(w);
                }
            }
            Combine::Nearest => {
                let (keys, best) = keys.expect("a nearest-wins join is given its keys");
                for ((a, w), (&k, b)) in pairs.zip(keys.iter().zip(best.iter_mut())) {
                    if k > *b {
                        *b = k;
                        a.copy_from_slice(w);
                    }
                }
            }
            Combine::Stated => {
                let op = stated.expect("a stated join is given the code of its combine");
                for (a, w) in pairs {
                    op(a, w);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// What a function writes: the node's state, or one of its outputs.
pub enum Write {
    /// The node's own state.
    State,
    /// The output `port` (index among the node's outputs), written the way `how` says.
    Output {
        /// The output, by index among the node's outputs.
        port: usize,
        /// What the function writes into it.
        how: Out,
    },
    /// An output the function's code writes and nothing of the pipeline reads: stated by the
    /// compiler alone, in the place of the [`Write::Output`] declared. Its value is kept
    /// nowhere; its place among the writes and its extent stand, as the code is written by them.
    Unread {
        /// The output, by index among the node's outputs.
        port: usize,
        /// What the function's code writes into it.
        how: Out,
    },
}

impl Write {
    /// The output written and how, read or not; none for the state.
    pub fn output(self) -> Option<(usize, Out)> {
        match self {
            Write::Output { port, how } | Write::Unread { port, how } => Some((port, how)),
            Write::State => None,
        }
    }
}

/// One function of a node and the facts it states. The list of facts may grow when a
/// technique needs more. A declaration starts from [`FnDecl::new`] and states only what
/// differs from it.
#[derive(Clone, Debug)]
pub struct FnDecl {
    /// The function's name, as the node's code and native objects know it.
    pub name: &'static str,
    /// What one call covers.
    pub domain: Domain,
    /// What it reads.
    pub reads: Vec<Read>,
    /// Of a function that lost reads to the features its node is made without
    /// ([`crate::features::strip`]): the inputs it read before, in order ([`FnDecl::takes`]).
    pub stated: Option<Vec<usize>>,
    /// What it writes.
    pub writes: Vec<Write>,
    /// Whether it has no effect beyond what `writes` declares: its result follows from its
    /// arguments and the node's state it reads, nothing else. True unless stated false.
    pub pure: bool,
    /// The APIs it has code for.
    pub apis: Vec<&'static str>,
    /// For a once-a-run function writing only state: that state only chooses among samplings
    /// the checks hold equally good ([`Samplings`]).
    pub chooses: Option<Samplings>,
    /// How many calls run as one band: consecutive calls in the domain's order (items in
    /// order; a grid row by row) that share room the node's code declares and wait for
    /// each other, as the threads of one group on a GPU. 1: each call runs alone. Above 1 only
    /// over items or a grid, reading nothing at its own index, at most the largest band each
    /// API it has code for runs ([`crate::ApiFacts::band`]); never fused as a writer or
    /// split.
    pub band: u32,
    /// Of a function written in one of the two forms ([`crate::Signature`]): what its code takes
    /// beside its inputs. None: one written per index, as its domain says.
    pub formed: Option<crate::Formed>,
    /// Whether it is told that readers begin over ([`crate::Anew`]): it takes that and gives all it
    /// gave, or what it gives follows from what is asked of it, so that any call gives it again.
    pub anew: bool,
}

/// A once-a-run function's write of state that only chooses among samplings the checks hold
/// equally good: a run counter choosing a jitter, or the phase of a checkerboard. Losing one
/// of its updates leaves a run sampled otherwise, not worse, so a check need not find it
/// worse; in return the check runs the technique with that state at several values and
/// requires its scores to agree, each share of equal elements within `spread` of the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Samplings {
    /// How far apart the shares of equal elements (0 to 1) may be for different values of the
    /// state.
    pub spread: f64,
}

impl FnDecl {
    /// The function `name` over `domain`, stating nothing else: no reads, no writes, pure,
    /// code for no API, choosing no sampling, each call alone
    /// (`pure: false, ..FnDecl::new(name, domain)`).
    pub fn new(name: &'static str, domain: Domain) -> FnDecl {
        FnDecl {
            name,
            domain,
            reads: vec![],
            stated: None,
            writes: vec![],
            pure: true,
            apis: vec![],
            chooses: None,
            band: 1,
            formed: None,
            anew: false,
        }
    }
    /// The inputs its code takes, each once, in the order its reads are stated: also those it lost to
    /// the features its node is made without ([`Knobs::left_out`]), given as none.
    pub fn takes(&self) -> Vec<usize> {
        self.stated.clone().unwrap_or_else(|| self.inputs_read())
    }
    /// The inputs its reads name, each once, in their order.
    pub(crate) fn inputs_read(&self) -> Vec<usize> {
        let mut all = vec![];
        for r in &self.reads {
            if let Read::Input { input, .. } = r
                && !all.contains(input)
            {
                all.push(*input);
            }
        }
        all
    }
    /// Whether it runs though nothing reads what it writes: it has an effect of its own, or writes
    /// nothing at all.
    pub(crate) fn runs_unread(&self) -> bool {
        !self.pure || self.writes.is_empty()
    }
    /// Whether it takes its node instance's timer ([`crate::Timer`]).
    pub fn takes_timer(&self) -> bool {
        self.formed.is_some_and(|f| f.timer)
    }
    /// Whether it is told that readers of what it gives begin over ([`crate::Anew`]).
    pub fn takes_anew(&self) -> bool {
        self.anew
    }
    /// Whether what its code gives is its output's finished value, not one item of it: one written
    /// in the form called one at a time ([`crate::Signature`]).
    pub fn gives_finished(&self) -> bool {
        self.formed.is_some() && self.domain == Domain::Once
    }
    /// Whether it is written from its signature and asks the set it runs over by the item
    /// ([`crate::Asked::Items`]).
    pub fn asks_items(&self) -> bool {
        self.formed.is_some() && matches!(self.domain, Domain::Items { .. })
    }

    /// Whether it writes the node's state.
    pub fn writes_state(&self) -> bool {
        self.writes.contains(&Write::State)
    }
    /// Whether it reads the node's state.
    pub(crate) fn reads_state(&self) -> bool {
        self.reads.contains(&Read::State)
    }
    /// Whether it reads input `input`: by a read it states, or as the value its grid's extent
    /// or that of a grid it scatters into or writes whole is stated from (a grid the node's
    /// knobs size reads no input). `outputs`: its node's, here as in the next three.
    pub fn reads_input(&self, outputs: &[Port], input: usize) -> bool {
        self.reads.iter().any(|r| matches!(r, Read::Input { input: i, .. } if *i == input))
            || self.extents(outputs).any(|e| e.input() == Some(input))
    }
    /// The extents it states: its own grid's, then those of the grids it scatters into or writes
    /// whole, read or not, in write order.
    pub fn extents<'a>(&'a self, outputs: &'a [Port]) -> impl Iterator<Item = GridSize> + 'a {
        let own = match self.domain {
            Domain::Grid(e) => Some(e),
            _ => None,
        };
        own.into_iter().chain(self.writes.iter().filter_map(|w| match w.output() {
            Some((port, Out::Scatter(_))) => outputs[port].extent,
            Some((_, Out::Whole(e))) => Some(e),
            _ => None,
        }))
    }
    /// Those of its [`FnDecl::extents`] it states itself (a scatter's is its port's), to state
    /// otherwise.
    pub(crate) fn extents_mut(&mut self) -> impl Iterator<Item = &mut GridSize> {
        let own = match &mut self.domain {
            Domain::Grid(e) => Some(e),
            _ => None,
        };
        own.into_iter().chain(self.writes.iter_mut().filter_map(|w| match w {
            Write::Output { how, .. } | Write::Unread { how, .. } => match how {
                Out::Whole(e) => Some(e),
                _ => None,
            },
            Write::State => None,
        }))
    }
    /// The extent of the grid a call knows ([`Io::extent`]): its own grid's, else that of
    /// the first grid it scatters into or writes whole.
    pub(crate) fn known_extent(&self, outputs: &[Port]) -> Option<GridSize> {
        self.extents(outputs).next()
    }
    /// The extent of the grid it writes output `port` (index) over, if it does: its own grid for
    /// one value at its own index, its port's for a scatter, the one stated for one written whole.
    pub fn grid_written(&self, outputs: &[Port], port: usize) -> Option<GridSize> {
        self.writes.iter().find_map(|w| match (*w, self.domain) {
            (Write::Output { port: p, how: Out::One }, Domain::Grid(e)) if p == port => Some(e),
            (Write::Output { port: p, how: Out::Scatter(_) }, _) if p == port => outputs[port].extent,
            (Write::Output { port: p, how: Out::Whole(e) }, _) if p == port => Some(e),
            _ => None,
        })
    }
    /// Per output (`outputs`, its node's) it scatters into, read or not, the extent of its grid.
    pub(crate) fn scatters(&self, outputs: &[Port]) -> Vec<Option<GridSize>> {
        let into = |port| matches!(self.how_written(port), Some(Out::Scatter(_)));
        outputs.iter().enumerate().map(|(k, o)| o.extent.filter(|_| into(k))).collect()
    }
    /// Its own grid's extent, where it reads input `input` at its own index of it.
    pub(crate) fn grid_read(&self, input: usize) -> Option<GridSize> {
        match self.domain {
            Domain::Grid(e) if self.reads.contains(&Read::Input { input, how: Access::AtOwn }) => Some(e),
            _ => None,
        }
    }
    /// Whether it writes output `port` (index), for something that reads it.
    pub fn writes_output(&self, port: usize) -> bool {
        self.writes
            .iter()
            .any(|w| matches!(w, Write::Output { port: p, .. } if *p == port))
    }
    /// Whether its code writes output `port` (index) and nothing reads it ([`Write::Unread`]).
    pub(crate) fn leaves_unread(&self, port: usize) -> bool {
        self.writes.iter().any(|w| matches!(w, Write::Unread { port: p, .. } if *p == port))
    }
    /// How its code writes output `port` (index), read or not, if it does.
    pub(crate) fn how_written(&self, port: usize) -> Option<Out> {
        self.writes.iter().filter_map(|w| w.output()).find(|w| w.0 == port).map(|w| w.1)
    }
}
