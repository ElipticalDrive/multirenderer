//! The parts' tests linked against the library as other crates link it: each part's
//! `linked.rs`, and of a node type the files of its `tests/` testing it alone, found by the build script
//! as it finds the parts. A part's tests reaching
//! mr-testing live there, since its unit tests may not (`one_library.rs`): mr-testing links the
//! library as a dylib, so the unit-test binary would hold a second copy beside its own.
include!(concat!(env!("OUT_DIR"), "/linked.rs"));
