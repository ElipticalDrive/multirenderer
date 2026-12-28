//! What a part declares about itself: ports typed by the value they carry, knobs, and per
//! function the facts the system needs to drive it (domain, reads, writes, purity, APIs). The
//! system holds no list of types or nodes; it compares what parts declare.
use std::any::{Any, TypeId};

mod port;
mod type_parts;
mod type_fns;
mod edge_fn;
mod choices;
mod part_set;
mod cursor;
mod data_check;
mod empty;
mod region;
mod receiver;
mod role;
mod sinks;
mod stored;
mod knobs;
mod function;
mod form;
mod node;
mod node_type;
mod instance;
mod library;
mod timer;

pub use port::*;
pub use type_parts::*;
pub use type_fns::*;
pub use edge_fn::*;
pub use choices::*;
pub use part_set::*;
pub use cursor::*;
pub use data_check::{DataCheck, DataTest, Meets, MeetsTest, OnBroken};
pub use empty::*;
pub use region::*;
pub use receiver::{AskedBy, Receiver, SaidBack};
pub(crate) use receiver::{is_at, misfit as receiver_misfit};
pub use role::{InputRole, OutputRole, PortRole, Role};
pub use sinks::{Combined, Emitted, InGrid, Nearest, Unique};
pub(crate) use sinks::{tells, untold, won};
pub use stored::*;
pub use knobs::*;
pub use function::*;
pub use form::*;
pub use node::*;
pub use node_type::*;
pub use instance::*;
pub use library::*;
pub use timer::Timer;
