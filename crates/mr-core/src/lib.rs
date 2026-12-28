//! The core: what every part of the bench shares, and the system that drives the parts. It
//! names no node and no edge type; what it needs to know of one, the part declares.

#![warn(missing_docs)]

pub mod asking;
mod asynchronous;
pub mod backend;
pub mod scoring;
pub mod choice;
pub mod sample;
pub mod compile;
pub mod cores;
pub mod far;
pub mod features;
pub mod of_system;
pub mod fuzz;
pub mod gate;
pub mod groups;
pub mod guard;
pub mod identity;
pub mod input;
pub mod known;
pub mod label;
pub mod lists;
mod lockstep;
pub mod math;
pub mod members;
pub mod meta;
pub mod model;
pub mod on_disk;
mod own;
pub mod parts;
pub mod renderer;
pub mod requested;
mod scheduler;
pub mod source;
pub mod speed;
pub mod split;
pub mod strategy;
pub mod stream;
pub mod pipeline;
pub mod wire;
pub mod worker;

pub use backend::{
    ApiDecl, ApiFacts, Backend, OpenApi, opener, Join, Tie, Bind, Buf, Built, Calls, Plan, PlanInstance, Reach,
    nearest_key,
};
pub use compile::{Asking, BuildCost, BuildWhen, EdgeHow, EdgeShown, FnGiven, Failure, Given, Invalid, Keep, Merge, Options, CompiledPipeline, REPLACES, Why, refuse, unfinished};
pub use on_disk::{BUILDS_LIMIT, Cache, DATA_LIMIT, Kept, KeptFile, Removal, kept_limit, remove_kept, trim_kept};
pub use model::{open_calls::OpenCalls, picked, tally};
pub use split::{Across, Cells, Joins, Split, Splitting, joining};
pub use choice::Choice;
pub use stream::{Stream, Streaming, Way, way};
pub use pipeline::{BuiltPipeline, Pipeline, tested_by};
pub use math::{Ray, Vec3};
pub use model::{
    Access, ApiType, AsAny, Breach, Called, Case, Cases, Category, CheckedBy, Combine, Node, Covers, Cursor, CursorValue, DataCheck, DataTest, Difference, Domain, DynInstance, EdgeFn, EdgeOf, Element, Empty, Family, Feature, FnDecl, GridSize, GridSize::Extent, Group, InputOf, InputRole, Io, InformationKind, InstanceRef,
    AskedBy, Field, Follows, Keeps, KnobDecl, Knobs, Library, Loss, Departs, StatedSteps, Steps, MakeNode, MakeAsking, MakeInstance, MakeNodeType, MakeUses, Meaning, Measure, Meets, MeetsTest, MetaField, MetaValue, Mode, NodeType, Need, Number, OnBroken, Out, OutputOf, OutputRole, OwnFacts, in_steps, PartBits, Parts, Passed, Port, PortRole, AskedLacking, ChangesJoin, PILE_FLOOR, end_to_end, Rank, Read, Receiver, Region, Role, Said, SaidBack, InputKnob, KnobShape, Samplings, Shape, Spacing, Stored, Takes, Test, Tested, TypeFn, TypePart, Use, Value, Within, Write,
    Variant, chosen, chosen_code, code_item, node_maker, node_of, measure_of, Combining, CombineCode, NativeCombine, Form, FormCode, NativeForm, instance_maker, unsaid, variant,
};
pub use model::{Combined, Emitted, InGrid, Nearest, Unique};
pub use model::{Bytes, File, FileDecl, Host};
pub use model::{AtRun, Choices, No, Off, On, offers_chosen};
pub use model::{Anew, Asked, Chooses, Formed, GivenSoFar, GivesEdge, Holds, HoldsParts, Signature, Sink, TakesEdge, Timer};
pub use model::{Chosen, ElementPart, Has, Laid, Members, Nil, Not, Set, named};
pub use asynchronous::{AskedInRuns, Paused};
pub use input::InputElement;
pub use renderer::{InputValue, Isolated, Knob, InstanceTime, RendererThread, Reply, Restarted, Shot, Status, Unmade};
pub(crate) use pipeline::topology;
pub use pipeline::topology::{Fallback, Machine, RanOn, Topology, UnitSpec};
pub use worker::Worker;

/// What a library part is. Roles (storage, shading, walk, ...) are not kinds: they only
/// group nodes for people.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryPartKind {
    /// A kind of reusable unit; a node is an instance of one in a pipeline.
    Node,
    /// The contract of what an edge carries.
    EdgeType,
    /// What nodes taking and giving some edge types are: the fields of their metadata.
    NodeType,
    /// A way of speaking to devices, and its back ends.
    Api,
}

/// One part found in the library: its directory name is its name.
#[derive(Clone, Copy, Debug)]
pub struct LibraryPart {
    /// The part's name: its directory's.
    pub name: &'static str,
    /// What the part is.
    pub kind: LibraryPartKind,
}
