//! Devices kept open across pipelines. What a pipeline opens closes with it (a device's driver
//! may work on threads of its own, and one at work when the process runs its exit handlers
//! crashes it), but opening a device can cost a tenth of a second or more. Whoever makes many
//! pipelines one after another holds a [`Keep`] for that span: every back end opened for it
//! meanwhile is held until it is dropped, so the pipelines of the span find their devices
//! open. Dropped before the process ends, it leaves nothing open.
//!
//! Opened for it is what the thread that took it opens, and what is opened by those doing work of
//! that thread's ([`Keeps::during`]: the pieces of [`crate::scheduler::at_once`], a renderer, what
//! is compiled beside a pipeline). A pipeline of anybody else's goes with all it opened, whoever
//! holds a keep beside it.
//!
//! Where `MR_OPENS` names a file, each back end of a device that is not native opened by a
//! thread no keep holds for, while no other back end that thread opened of that device and API is
//! alive (an opening of the device, were the thread alone), appends a line to it: the thread's
//! name (a test's, under the test harness), a tab, its id, a tab, the device and the API.
//! Counted per thread, other threads' pipelines, which hold the device only by chance, hide none.
//! `scripts/check.py` counts them per test and reports a test opening devices many times: one
//! that should hold a keep.
use std::{
    cell::RefCell,
    collections::BTreeMap,
    io::Write,
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
};

use crate::backend::Backend;

/// A device and an API.
type Key = (&'static str, &'static str);

/// What a keep holds: one back end per device and API opened for it.
#[derive(Default)]
struct Held(Mutex<BTreeMap<Key, Arc<dyn Backend>>>);

impl Held {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<Key, Arc<dyn Backend>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Lets go of all of it, outside the lock: closing a device may wait for its driver.
    fn lets_go(&self) {
        let gone = std::mem::take(&mut *self.lock());
        drop(gone);
    }
}

/// The keeps alive, whoever took them.
static ALL: Mutex<Vec<Weak<Held>>> = Mutex::new(Vec::new());

thread_local! {
    /// The keeps that hold what this thread opens.
    static HERE: RefCell<Keeps> = const { RefCell::new(Keeps(Vec::new())) };
    /// The back ends this thread opened that may be alive, per device and API.
    static MINE: RefCell<BTreeMap<Key, Vec<Weak<dyn Backend>>>> = const { RefCell::new(BTreeMap::new()) };
}

/// While it lives, the devices opened for the thread that took it stay open after the pipelines
/// opening them (module doc). Keeps may overlap; a device closes with the last holding it (or the
/// last pipeline doing so, if later).
#[must_use = "devices are kept only while it lives"]
pub struct Keep(Arc<Held>);

impl Keep {
    /// A keep, alive until dropped.
    pub fn new() -> Keep {
        let held = Arc::new(Held::default());
        let joins = |keeps: &mut Vec<Weak<Held>>| {
            keeps.retain(|k| k.strong_count() > 0);
            keeps.push(Arc::downgrade(&held));
        };
        joins(&mut ALL.lock().unwrap_or_else(PoisonError::into_inner));
        HERE.with_borrow_mut(|here| joins(&mut here.0));
        Keep(held)
    }

    /// Lets go of the devices held for the keeps alive: pipelines still working hold theirs until
    /// they end, pipelines made later open devices anew, and the keeps go on. A driver's host
    /// memory per device (a software one's) is freed once the last pipeline on it ends, though
    /// keeps live on.
    pub(crate) fn recycle() {
        let all = ALL.lock().unwrap_or_else(PoisonError::into_inner).clone();
        all.iter().filter_map(Weak::upgrade).for_each(|k| k.lets_go());
    }
}

impl Default for Keep {
    fn default() -> Keep {
        Keep::new()
    }
}

impl Drop for Keep {
    fn drop(&mut self) {
        self.0.lets_go();
    }
}

/// The keeps that hold what a thread opens, for another doing work of its.
#[derive(Clone)]
pub(crate) struct Keeps(Vec<Weak<Held>>);

impl Keeps {
    /// Those of the thread calling.
    pub(crate) fn here() -> Keeps {
        HERE.with_borrow(Clone::clone)
    }

    /// Does `work`, what it opens held by these keeps alone and those it takes itself.
    pub(crate) fn during<T>(self, work: impl FnOnce() -> T) -> T {
        /// Gives the thread its own back when dropped, on a panic too.
        struct Back(Keeps);
        impl Drop for Back {
            fn drop(&mut self) {
                HERE.with_borrow_mut(|here| std::mem::swap(here, &mut self.0));
            }
        }
        let _back = Back(HERE.replace(self));
        work()
    }

    /// `work`, to be done on a thread of its own for the one calling.
    pub(crate) fn following<T>(work: impl FnOnce() -> T) -> impl FnOnce() -> T {
        let keeps = Keeps::here();
        move || keeps.during(work)
    }
}

/// `backend`, just opened on `device` for `api` (`native`: an API of the host's): held by the
/// keeps of the thread calling; written down where `MR_OPENS` asks, if it counts (module doc).
pub(super) fn opened(
    device: &'static str,
    api: &'static str,
    native: bool,
    backend: &Arc<dyn Backend>,
) {
    let keeps: Vec<Arc<Held>> = Keeps::here().0.iter().filter_map(Weak::upgrade).collect();
    for k in &keeps {
        k.lock().entry((device, api)).or_insert_with(|| backend.clone());
    }
    let anew = MINE.with_borrow_mut(|mine| {
        let alive = mine.entry((device, api)).or_default();
        alive.retain(|b| b.strong_count() > 0);
        let anew = alive.is_empty();
        alive.push(Arc::downgrade(backend));
        anew
    });
    if anew && keeps.is_empty() && !native && let Some(path) = std::env::var_os("MR_OPENS") {
        let thread = std::thread::current();
        // Written at once, so lines of several threads do not mix.
        let line = format!("{}\t{:?}\t{device} {api}\n", thread.name().unwrap_or(""), thread.id());
        let file = std::fs::OpenOptions::new().create(true).append(true).open(path);
        let _ = file.and_then(|mut f| f.write_all(line.as_bytes()));
    }
}
