//! What the functions of edge types take and answer with ([`mr_core::EdgeFn`]), each by a name of
//! its own, which each API's extension knows it by: an API added names each once there, and no
//! function of an edge type again.
use mr_core::Passed;

/// A yes or no.
pub const YES: Passed = Passed::Of("yes");
/// A whole number, from 0.
pub const COUNT: Passed = Passed::Of("count");
/// A whole number.
pub const WHOLE: Passed = Passed::Of("whole");
/// A number.
pub const NUMBER: Passed = Passed::Of("number");
/// Two numbers.
pub const PAIR: Passed = Passed::Of("pair");
/// Three numbers: a point, a direction, a colour.
pub const TRIPLE: Passed = Passed::Of("triple");
/// Two whole numbers from 0: a pixel, or how wide and high a run is.
pub const PIXEL: Passed = Passed::Of("pixel");
/// Four whole numbers from 0: the first pixel of a box of them and the one past its last.
pub const PIXELS: Passed = Passed::Of("pixels");
/// A cell of the world.
pub const CELL: Passed = Passed::Of("cell");
/// A ray ([`mr_core::Ray`]).
pub const RAY: Passed = Passed::Of("ray");
/// Where a ray met a surface ([`crate::spot::Spot`]).
pub const SPOT: Passed = Passed::Of("spot");
