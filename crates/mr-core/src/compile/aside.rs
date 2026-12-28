//! What is compiled or built for a pipeline on a thread beside what runs, and when it is waited
//! for.
//!
//! Every such thread is begun here ([`Aside`]) and held by what takes what it makes. That dropped,
//! nobody takes it: the thread is told, and ends at its next step ([`goes_on`]), of which the
//! longest are the build of one function, the judging of a pipeline and the wait for one far
//! machine to answer ([`Options::machine_wait`](super::Options)); a step begun is not broken off.
//!
//! A pipeline dropped waits for none of them where another is alive, as where one takes over from
//! it. The last one dropped waits for all left, a step each at most, side by side: one running past
//! the pipelines can still be using a device when the process ends and the device's driver is torn
//! down under it ([`Alive`]).
use std::{
    cell::RefCell,
    io,
    sync::{Arc, Mutex, MutexGuard, PoisonError, atomic::{AtomicBool, Ordering}},
    thread::JoinHandle,
};

use super::{Invalid, failure::Why};

thread_local! {
    /// On a thread begun here, whether what it makes is still taken.
    static LEFT: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// Whether this thread makes something nobody takes any more: never, but on one begun here.
pub(super) fn left() -> bool {
    LEFT.with_borrow(|l| l.as_ref().is_some_and(|l| l.load(Ordering::Relaxed)))
}

/// Asked before each step of making a pipeline: an error, which nobody hears, where it is [`left`].
pub(super) fn goes_on() -> Result<(), Vec<Invalid>> {
    match left() {
        true => Err(vec![Invalid::new(Why::Failed, "the compiler", "left off: nobody takes what it makes")]),
        false => Ok(()),
    }
}

/// A thread making something for a pipeline beside what runs, for as long as this is held.
pub(super) struct Aside {
    left: Arc<AtomicBool>,
    /// None once it is dropped.
    thread: Option<JoinHandle<()>>,
}

impl Aside {
    /// Does `work` on a thread named `name`.
    pub(super) fn begin(name: &str, work: impl FnOnce() + Send + 'static) -> io::Result<Aside> {
        let left = Arc::new(AtomicBool::new(false));
        let told = left.clone();
        let work = super::Keeps::following(move || {
            LEFT.set(Some(told));
            work();
        });
        let thread = std::thread::Builder::new().name(name.into()).spawn(work)?;
        Ok(Aside { left, thread: Some(thread) })
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        self.left.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take().filter(|t| !t.is_finished()) {
            let mut living = living();
            living.left.retain(|t| !t.is_finished());
            living.left.push(thread);
        }
    }
}

/// The pipelines alive in this process, and the threads making something for pipelines dropped.
struct Living {
    pipelines: usize,
    left: Vec<JoinHandle<()>>,
}

fn living() -> MutexGuard<'static, Living> {
    static LIVING: Mutex<Living> = Mutex::new(Living { pipelines: 0, left: vec![] });
    LIVING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Held by a pipeline while it is there, dropped after all else it holds (module doc). One made on
/// a thread begun here counts only once it takes over: until then it goes with the pipeline it is
/// made for, and its own thread, dropping it, cannot wait for itself.
pub(super) struct Alive {
    counts: bool,
}

impl Alive {
    pub(super) fn new() -> Alive {
        let counts = LEFT.with_borrow(Option::is_none);
        living().pipelines += usize::from(counts);
        Alive { counts }
    }
}

impl Drop for Alive {
    fn drop(&mut self) {
        if !self.counts {
            return;
        }
        let left = {
            let mut l = living();
            l.pipelines -= 1;
            if l.pipelines == 0 { std::mem::take(&mut l.left) } else { vec![] }
        };
        // Waited for outside the lock.
        for thread in left {
            let _ = thread.join();
        }
    }
}
