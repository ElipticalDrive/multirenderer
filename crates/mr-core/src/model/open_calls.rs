//! Calls through the dynamic code of open values, counted per pipeline.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The calls made through dynamic code of open values, while counting is on. A pipeline owns
/// one ([`crate::CompiledPipeline::open_calls`]) and hands it to every call of its nodes
/// ([`crate::Io::open_calls`]): the values a node makes count in the pipeline that holds them,
/// so no other pipeline's calls are counted.
#[derive(Debug, Default)]
pub struct OpenCalls {
    on: AtomicBool,
    calls: AtomicU64,
}

impl OpenCalls {
    /// Counts one call, if counting is on.
    #[inline]
    pub fn tick(&self) {
        if self.on.load(Ordering::Relaxed) {
            self.calls.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Turns counting on or off; the count starts again from zero.
    pub fn counting(&self, on: bool) {
        self.calls.store(0, Ordering::Relaxed);
        self.on.store(on, Ordering::Relaxed);
    }

    /// Calls counted since [`OpenCalls::counting`] last ran (by every thread of the pipeline).
    pub fn calls(&self) -> u64 {
        self.calls.load(Ordering::Relaxed)
    }
}
