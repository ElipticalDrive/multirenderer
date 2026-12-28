//! The scheduler of a pipeline: what runs when, and on which of its units' cores.
//!
//! What it runs are tasks ([`Work`]): the sections a pipeline falls into at its asynchronous edges
//! ([`crate::asynchronous`]). A task is roused when something changed for it (a value came or
//! was taken, the caller set something); it then does one step on a core of its unit, which
//! looks whether what it needs is there, and is ready again for as long as its steps do
//! something. No task has a thread of its own: as many threads as the unit has cores, at most,
//! run the ready ones at once, oldest first, a thread started only where a task is ready, a core
//! free and no thread idle. More were started than there are cores only where some waited.
//!
//! Every unit's work runs on one group of cores ([`crate::topology`]: its own, or those of the
//! unit driving it), each group ([`Group`]) scheduled by itself, all by the same rules. The whole
//! CPU is one group in the process ([`crate::cores::Pool::machine`]), whichever pipelines' units
//! run on it; what a pipeline ran on a group is counted for itself ([`Share`]). A task's unit is
//! that of the first node instance of its part that is the pipeline's; what the system adds to a
//! section (what arrives, joined or not, a gate, an input node) runs there. A call of a node
//! instance on another group runs on a core of that group, the task's own core another task's
//! meanwhile ([`Placed::run`]): so a value crosses between units within a section as it does
//! between devices, by one run going on there, and no group ever runs more than its cores.
//!
//! A step that waits for what no core works on (a device, a gate's gap) says so ([`waiting`]):
//! its core is another task's meanwhile, and it takes one again before it goes on, before any
//! ready task does. Who waits for tasks to have nothing left to do sleeps until one has
//! ([`Scheduler::until_idle`]): asking again and again, each time giving its core up and taking it
//! back, wakes the threads the tasks run on for nothing.
//!
//! Work that falls into pieces (the members of a work group each on its own part of a value, the
//! checks of many nodes) runs on the same groups ([`at_once`]): the pieces are offered to
//! the groups they belong on as tasks, and the thread asking does, on a core of theirs, those no
//! other has begun. So no piece needs a thread, none is started for it beyond the group's cores,
//! and a call made inside a piece ends however busy the cores are. No more pieces are begun so at
//! once than the group has cores, those waiting among them: a piece waiting for a task or a token
//! leaves its core, and a thread started for the task would otherwise begin another piece, whose
//! own pieces wait in turn, until all there are were begun, each on a thread of its own. Two rules keep a thread that
//! holds a core from waiting on work that needs one: whatever waits for another's work gives its
//! core up ([`waiting`]), and asking a pipeline for values lets what is ready have a turn
//! ([`turn`]).
//!
//! A task may be to step at a time ([`Task::call_at`]: a node of its section asked to be called,
//! [`crate::Timer`]). The time is kept with the ready tasks of its group; an idle thread waits no
//! longer than until the first of them, and the task is then roused as by anything new. A thread
//! busy looks between two steps. Where a core is free and no thread idle one is started, as for a
//! task ready; where no task has such a time, no wait ends by the clock.
//!
//! The caller's section is run by the caller, on the thread it asks on, when it asks for values: it
//! is there already, so nothing is handed over and no core is taken for what is on the default
//! unit; a node instance of it placed on other cores runs on those.
//!
//! Deterministic ([`crate::Options::deterministic`]), it has no threads: roused tasks only stand
//! ready, and each time the caller asked they run on its thread, each once at most, in the order
//! of the pipeline's sections ([`Scheduler::round`]). So the same inputs give the same order of
//! runs.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, VecDeque},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Condvar, Mutex, MutexGuard, Weak, atomic::{AtomicU64, AtomicUsize, Ordering}},
    time::Instant,
};

use crate::{compile::Keeps, cores::Pool, topology::{Driven, RanOn, WHOLE}};

/// What a step of a task did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// It ran its section.
    Ran,
    /// It gave what it had finished, running nothing.
    Gave,
    /// Nothing: what it needs is not there. It is roused when that changes.
    Waits,
}

/// Something the scheduler runs, step by step, one step at a time.
pub(crate) trait Work: Send + Sync {
    /// Where it stands with the scheduler.
    fn task(&self) -> &Task;
    /// Does one step.
    fn step(&self) -> Step;
    /// Whether another thread does what it would where no thread steps it: none is started for
    /// it beyond the cores.
    fn offered(&self) -> bool {
        false
    }
}

/// Where a task stands with its scheduler.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum At {
    /// It waits: nothing roused it since its last step, which did nothing.
    #[default]
    Idle,
    /// It is among the ready ones.
    Ready,
    /// A step of it is under way.
    Stepping,
    /// A step of it is under way, and it was roused since the step began.
    Roused,
}

/// Where a task stands with its scheduler (changed only with the state of its group of cores
/// locked) and the group it runs on.
#[derive(Debug, Default)]
pub(crate) struct Task {
    at: Mutex<At>,
    calls: Mutex<Calls>,
    home: usize,
}

/// When a task is to step though nothing rouses it.
#[derive(Debug, Default)]
struct Calls {
    /// As it said last ([`Task::call_at`]).
    at: Option<Instant>,
    /// As its group keeps it, or did until then.
    kept: Option<Instant>,
}

impl Task {
    /// A task of the group `home` ([`Scheduler::group`]).
    pub(crate) fn on(home: usize) -> Task {
        Task { home, ..Task::default() }
    }

    fn at(&self) -> At {
        *self.at.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set(&self, at: At) {
        *self.at.lock().unwrap_or_else(|e| e.into_inner()) = at;
    }

    /// Said in a step of it: it is to step at `at`, if anything else does not rouse it before; a
    /// time said before is no more.
    pub(crate) fn call_at(&self, at: Option<Instant>) {
        locked(&self.calls).at = at;
    }
}

/// A task to step at a time. It holds neither the task nor its group.
struct Due {
    at: Instant,
    share: Weak<Share>,
    work: Weak<dyn Work>,
    /// Where the task is, by which it is told: nothing is looked at there.
    task: usize,
}

impl Task {
    fn place(&self) -> usize {
        std::ptr::from_ref(self).addr()
    }
}

#[derive(Default)]
struct State {
    /// The tasks ready to step, oldest first.
    ready: VecDeque<Ready>,
    /// Of those, the ones another thread does where none steps them ([`Work::offered`]).
    offers: VecDeque<Ready>,
    /// How many of these are being stepped, those waiting for something among them.
    offering: usize,
    /// How many were made ready so far.
    made: u64,
    /// Cores no thread holds.
    free: usize,
    /// Threads with nothing to do, and how many cores were handed to them that none took yet.
    idle: usize,
    handed: usize,
    /// Threads that waited for something and want a core again.
    back: usize,
    /// Threads started, idle ones among them.
    threads: usize,
    /// The tasks to step at a time.
    due: Vec<Due>,
    /// Until when an idle thread waits for the first of them; and how many such waits began.
    watched: Option<Instant>,
    timed: u64,
    /// Nobody can ask it for anything any more: its threads end.
    closed: bool,
}

/// A task ready to step: its number among all made ready, whose it is, and it.
type Ready = (u64, Arc<Share>, Arc<dyn Work>);

impl State {
    /// `work`, of `share`, is ready from here on.
    fn push(&mut self, share: Arc<Share>, work: Arc<dyn Work>) {
        self.made += 1;
        let to = if work.offered() { &mut self.offers } else { &mut self.ready };
        to.push_back((self.made, share, work));
    }

    /// How many of the ready tasks may be stepped, on `size` cores: of those offered, no more at
    /// once than there are cores.
    fn open(&self, size: usize) -> usize {
        self.ready.len() + self.offers.len().min(size.saturating_sub(self.offering))
    }

    /// When the first of the tasks to step at a time is to.
    fn first_due(&self) -> Option<Instant> {
        self.due.iter().map(|d| d.at).min()
    }

    /// The oldest of those [`State::open`] counts.
    fn pop(&mut self, size: usize) -> Option<(Arc<Share>, Arc<dyn Work>)> {
        let offer = self.offers.front().filter(|_| self.offering < size).map(|o| o.0);
        let offered = offer.is_some_and(|o| self.ready.front().is_none_or(|r| o < r.0));
        self.offering += usize::from(offered);
        let (_, share, work) = if offered { &mut self.offers } else { &mut self.ready }.pop_front()?;
        Some((share, work))
    }
}

/// A group of cores, as the threads on it share it.
struct Cores {
    /// What its threads are called.
    name: String,
    size: usize,
    state: Mutex<State>,
    /// A core was handed to an idle thread.
    called: Condvar,
    /// A core is free for a thread that waited.
    freed: Condvar,
}

/// A group of cores and its threads, which end once it is dropped, each after the step it is in.
pub(crate) struct Group(Arc<Cores>);

impl Group {
    /// A group of `size` cores, its threads called `name`; none is started yet.
    pub(crate) fn new(name: &str, size: usize) -> Arc<Group> {
        let state = Mutex::new(State { free: size, ..State::default() });
        let name = name.replace('\0', "");
        Arc::new(Group(Arc::new(Cores { name, size, state, called: Condvar::new(), freed: Condvar::new() })))
    }
}

impl std::fmt::Debug for Group {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Group {{ name: {:?}, size: {} }}", self.0.name, self.0.size)
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        // What is ready holds its group: nothing is.
        self.0.lock().closed = true;
        self.0.called.notify_all();
    }
}

/// What one asker (a pipeline, a call of the checks) runs on a group of cores.
pub(crate) struct Share {
    group: Arc<Group>,
    /// The units whose work it is.
    units: Vec<String>,
    /// It takes no core and no thread: its work runs where the caller asks.
    deterministic: bool,
    /// Per node instance run on it, how many calls.
    calls: Mutex<BTreeMap<String, Arc<AtomicU64>>>,
    /// The cores held for it now, and the most at once.
    now: AtomicUsize,
    most: AtomicUsize,
    /// Its scheduler's, that of all its groups.
    idled: Arc<Idled>,
}

/// How often a task of a scheduler came to have nothing to do.
#[derive(Default)]
struct Idled {
    times: Mutex<u64>,
    again: Condvar,
}

impl Idled {
    /// A task has nothing to do, and is seen so.
    fn tell(&self) {
        *locked(&self.times) += 1;
        self.again.notify_all();
    }
}

impl Share {
    /// Of `group`, for the work of `units`, a task of it left with nothing to do told to `idled`.
    fn new(group: Arc<Group>, units: Vec<String>, deterministic: bool, idled: &Arc<Idled>) -> Arc<Share> {
        let (now, most) = Default::default();
        Arc::new(Share { group, units, deterministic, calls: Mutex::default(), now, most, idled: idled.clone() })
    }

    /// Of `group`, for work of no unit.
    pub(crate) fn of(group: &Arc<Group>) -> Arc<Share> {
        Share::new(group.clone(), vec![], false, &Arc::default())
    }

    fn cores(&self) -> &Arc<Cores> {
        &self.group.0
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.cores().lock()
    }

    /// Whether both are of the same cores.
    fn beside(&self, other: &Share) -> bool {
        Arc::ptr_eq(self.cores(), other.cores())
    }

    /// The core the thread calling holds is held for it from here on.
    fn enter(self: Arc<Self>) {
        self.most.fetch_max(self.now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        ON.set(Some(self));
    }

    /// Runs `run` on a core of it: the one the thread holds, or else one it takes for as long,
    /// giving up the one it holds.
    fn hold<T>(self: &Arc<Self>, run: impl FnOnce() -> T) -> T {
        /// Gives the core back when dropped and takes one of those before, on a panic too.
        struct Back {
            from: Option<Arc<Share>>,
            here: bool,
        }
        impl Drop for Back {
            fn drop(&mut self) {
                let on = exit().expect("held since");
                if !self.here {
                    on.cores().leave(&mut on.lock());
                }
                if let Some(from) = self.from.take() {
                    if !self.here {
                        from.cores().take();
                    }
                    from.enter();
                }
            }
        }
        if self.deterministic || ON.with_borrow(|on| on.as_ref().is_some_and(|on| Arc::ptr_eq(on, self))) {
            return run();
        }
        let from = exit();
        let here = from.as_ref().is_some_and(|f| f.beside(self));
        if !here {
            if let Some(from) = &from {
                from.cores().leave(&mut from.lock());
            }
            self.cores().take();
        }
        self.clone().enter();
        let _back = Back { from, here };
        run()
    }

    /// Something changed for `work`: it is ready to step.
    fn rouse(self: &Arc<Self>, work: Arc<dyn Work>) {
        let mut state = self.lock();
        match work.task().at() {
            At::Idle => {
                work.task().set(At::Ready);
                state.push(self.clone(), work);
                self.cores().dispatch(&mut state);
            }
            At::Stepping => work.task().set(At::Roused),
            At::Ready | At::Roused => {}
        }
    }
}

/// The scheduler of a pipeline (see the module's documentation).
pub(crate) struct Scheduler {
    groups: Vec<Arc<Share>>,
    /// Per unit, by name, its group.
    of: HashMap<String, usize>,
    /// The default unit's.
    default: usize,
    /// Its tasks run where the caller asks.
    deterministic: bool,
    /// Told by the tasks of all its groups.
    idled: Arc<Idled>,
    /// The requests standing between the sections it runs ([`crate::asking`]).
    pub(crate) asked: crate::asking::Standing,
}

/// Where a node instance's calls run.
#[derive(Clone)]
pub(crate) struct Placed {
    share: Arc<Share>,
    calls: Arc<AtomicU64>,
    /// On the default unit and in the caller's section: the caller's thread is what runs it.
    callers: bool,
}

impl Placed {
    /// Whether both run on the same cores.
    pub(crate) fn beside(&self, other: &Placed) -> bool {
        self.share.beside(&other.share)
    }

    /// The cores it runs on.
    pub(crate) fn share(&self) -> &Arc<Share> {
        &self.share
    }

    /// Runs `run`, `calls` calls of the node instance's, on a core of its own ([`Share::hold`]).
    pub(crate) fn run<T>(&self, calls: usize, run: impl FnOnce() -> T) -> T {
        if self.callers {
            return run();
        }
        self.calls.fetch_add(calls as u64, Ordering::Relaxed);
        self.share.hold(run)
    }
}

thread_local! {
    /// Whose work this thread does on a core it holds.
    static ON: RefCell<Option<Arc<Share>>> = const { RefCell::new(None) };
    /// The name of the thread that asked for the piece this one does.
    static ASKER: RefCell<Option<Arc<str>>> = const { RefCell::new(None) };
}

/// The core the thread calling holds, if any, is held for nobody from here on; for whom it was.
fn exit() -> Option<Arc<Share>> {
    let on = ON.take()?;
    on.now.fetch_sub(1, Ordering::SeqCst);
    Some(on)
}

/// The name of the thread whose work the thread calling does: the one that asked for the piece it
/// does ([`at_once`]), else its own.
pub(crate) fn asker() -> Arc<str> {
    ASKER.with_borrow(Clone::clone).unwrap_or_else(|| std::thread::current().name().unwrap_or("?").into())
}

/// Runs `wait`, which waits for what no core works on or for another's work: a thread holding a
/// core leaves it to another task meanwhile; on any other thread, `wait` alone.
pub(crate) fn waiting<T>(wait: impl FnOnce() -> T) -> T {
    /// Takes a core again when dropped, on a panic too.
    struct Back(Option<Arc<Share>>);
    impl Drop for Back {
        fn drop(&mut self) {
            if let Some(from) = self.0.take() {
                from.cores().take();
                from.enter();
            }
        }
    }
    let from = exit();
    if let Some(from) = &from {
        from.cores().leave(&mut from.lock());
    }
    let _back = Back(from);
    wait()
}

/// Lets a task that is ready have the core the thread calling holds, for a step: a thread asking
/// again and again for what a task makes never keeps the task from running.
pub(crate) fn turn() {
    waiting(|| ());
}

/// Runs `run` on each of `items`, each on a core of the share it is given with, at once where
/// cores are free, no more than `most` of them; what it gave, in their order. The thread asking
/// does those no other thread has begun, in their order (all of them where the shares are
/// deterministic). A crash in one is raised again here once all have ended, the first's of several.
pub(crate) fn at_once<T: Send, R: Send>(items: Vec<(Arc<Share>, T)>, most: usize, run: impl Fn(T) -> R + Sync) -> Vec<R> {
    let mut lanes: Vec<Lane> = vec![];
    let (mut lane_of, mut given, mut gave) = (vec![], vec![], vec![]);
    for (k, (share, item)) in items.into_iter().enumerate() {
        let lane = lanes.iter().position(|l| Arc::ptr_eq(&l.share, &share)).unwrap_or_else(|| {
            lanes.push(Lane { share, items: vec![], next: AtomicUsize::new(0) });
            lanes.len() - 1
        });
        lanes[lane].items.push(k);
        lane_of.push(lane);
        given.push(Mutex::new(Some(item)));
        gave.push(Mutex::new(None));
    }
    let one = |k: usize| {
        let item = locked(&given[k]).take().expect("begun once");
        let out = catch_unwind(AssertUnwindSafe(|| run(item)));
        *locked(&gave[k]) = Some(out);
    };
    let one: *const (dyn Fn(usize) + Sync) = &one;
    // SAFETY: only the lifetime changes, which a pointer does not hold anyone to (see `Call`).
    let one = unsafe { std::mem::transmute::<*const (dyn Fn(usize) + Sync), *const (dyn Fn(usize) + Sync + 'static)>(one) };
    let left = Mutex::new(lane_of.len());
    let call = Arc::new(Call { lanes, run: one, asker: asker(), keeps: Keeps::here(), left, ended: Condvar::new() });
    // The thread asking does one of the first lane's; every other may have a thread.
    let mut more = most.max(1) - 1;
    for (k, lane) in call.lanes.iter().enumerate().filter(|(_, l)| !l.share.deterministic) {
        let wanted = (lane.items.len() - usize::from(k == 0)).min(lane.share.cores().size).min(more);
        more -= wanted;
        for _ in 0..wanted {
            lane.share.rouse(Arc::new(Offer { task: Task::default(), call: call.clone(), lane: k }));
        }
    }
    for &lane in &lane_of {
        if !call.lanes[lane].begun() {
            call.lanes[lane].share.hold(|| call.next(lane));
        }
    }
    call.join();
    let gave = gave.into_iter().map(|g| g.into_inner().unwrap_or_else(|e| e.into_inner()).expect("ended"));
    let crashed = |crash: Box<dyn std::any::Any + Send>| {
        // Said where it is raised: the thread it came from may be another asker's in what it prints.
        eprintln!("a piece of the work of {} panicked: {}", call.asker, crate::compile::panic_text(&*crash));
        std::panic::resume_unwind(crash)
    };
    gave.map(|g| g.unwrap_or_else(crashed)).collect()
}

fn locked<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

/// The items of a [`Call`] on the cores of one share.
struct Lane {
    share: Arc<Share>,
    items: Vec<usize>,
    /// How many were begun (more where asked for more).
    next: AtomicUsize,
}

impl Lane {
    /// Whether every one was begun.
    fn begun(&self) -> bool {
        self.next.load(Ordering::SeqCst) >= self.items.len()
    }
}

/// One call of [`at_once`]. It may be held (by an offer still among the ready tasks) after the
/// call has returned; what `run` points at is there until then only.
struct Call {
    lanes: Vec<Lane>,
    /// Does the item of that index; it never unwinds.
    run: *const (dyn Fn(usize) + Sync),
    /// Whose work it is.
    asker: Arc<str>,
    /// Those holding what the asker opens, and so what an item does.
    keeps: Keeps,
    /// How many items have not ended.
    left: Mutex<usize>,
    ended: Condvar,
}

// SAFETY: `run` points at what any thread may call (`Sync`); the rest is shared by itself.
unsafe impl Send for Call {}
// SAFETY: as above.
unsafe impl Sync for Call {}

impl Call {
    /// Does the next item of lane `lane`; whether there was one.
    fn next(&self, lane: usize) -> bool {
        let lane = &self.lanes[lane];
        let Some(&k) = lane.items.get(lane.next.fetch_add(1, Ordering::SeqCst)) else { return false };
        let before = ASKER.replace(Some(self.asker.clone()));
        // SAFETY: an item was left to begin, and `at_once` neither returns nor unwinds before
        // every item has begun and ended: what `run` points at is there.
        self.keeps.clone().during(|| unsafe { (*self.run)(k) });
        ASKER.set(before);
        let mut left = locked(&self.left);
        *left -= 1;
        if *left == 0 {
            self.ended.notify_all();
        }
        true
    }

    /// Waits until every item has ended, holding no core and no token meanwhile.
    fn join(&self) {
        if *locked(&self.left) == 0 {
            return;
        }
        Pool::waiting(|| {
            waiting(|| {
                let left = self.ended.wait_while(locked(&self.left), |left| *left > 0);
                drop(left.unwrap_or_else(|e| e.into_inner()));
            });
        });
    }
}

/// A [`Call`]'s lane as offered to its cores: each step does one item.
struct Offer {
    task: Task,
    call: Arc<Call>,
    lane: usize,
}

impl Work for Offer {
    fn task(&self) -> &Task {
        &self.task
    }

    fn step(&self) -> Step {
        if self.call.next(self.lane) { Step::Ran } else { Step::Waits }
    }

    fn offered(&self) -> bool {
        true
    }
}

impl Cores {
    fn lock(&self) -> MutexGuard<'_, State> {
        locked(&self.state)
    }

    /// The thread calling holds one of them from here on, once one is free.
    fn take(&self) {
        let mut state = self.lock();
        state.back += 1;
        while state.free == 0 {
            state = self.freed.wait(state).unwrap_or_else(|e| e.into_inner());
        }
        state.back -= 1;
        state.free -= 1;
    }

    /// The thread calling holds its core no longer.
    fn leave(self: &Arc<Self>, state: &mut State) {
        state.free += 1;
        self.dispatch(state);
    }

    /// Hands every free core on: to the threads that waited, then, one per ready task, to idle
    /// threads or new ones.
    fn dispatch(self: &Arc<Self>, state: &mut State) {
        for _ in 0..state.back.min(state.free) {
            self.freed.notify_one();
        }
        while state.free > state.back && state.open(self.size) > state.handed {
            if state.idle == 0 && !(self.lacks(state) && self.start(state)) {
                // The threads there are take what is ready in turn.
                break;
            }
            state.idle -= 1;
            state.handed += 1;
            state.free -= 1;
            self.called.notify_one();
        }
        self.watch(state);
    }

    /// Sees that an idle thread waits for the first of the tasks to step at a time, where a core is
    /// free for it: one that is busy looks itself, between two steps ([`Cores::call_due`]).
    fn watch(self: &Arc<Self>, state: &mut State) {
        let Some(first) = state.first_due() else { return };
        if state.watched.is_some_and(|until| until <= first) || state.free <= state.back {
            return;
        }
        if state.idle > 0 || self.start(state) {
            self.called.notify_one();
        }
    }

    /// Rouses the tasks whose time to step has come.
    fn call_due<'a>(&'a self, mut state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        if state.due.is_empty() {
            return state;
        }
        let now = Instant::now();
        let (due, later) = std::mem::take(&mut state.due).into_iter().partition(|d| d.at <= now);
        state.due = later;
        // Rousing locks it, as may letting go of what only this holds.
        drop(state);
        for Due { share, work, .. } in due {
            if let (Some(share), Some(work)) = (share.upgrade(), work.upgrade()) {
                share.rouse(work);
            }
        }
        self.lock()
    }

    /// An idle thread waits until it is called, or until the first of the tasks to step at a time
    /// is to, where no other waits for that.
    fn rest<'a>(&'a self, mut state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        let first = state.first_due().filter(|&at| state.watched.is_none_or(|until| at < until));
        let Some(at) = first else {
            return self.called.wait(state).unwrap_or_else(|e| e.into_inner());
        };
        let left = at.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return self.call_due(state);
        }
        state.timed += 1;
        state.watched = Some(at);
        let (mut state, _) = self.called.wait_timeout(state, left).unwrap_or_else(|e| e.into_inner());
        if state.watched == Some(at) {
            state.watched = None;
        }
        state
    }

    /// After a step of `work`, of `share`: its group keeps the time it is to step at.
    fn keep_call(state: &mut State, share: &Arc<Share>, work: &Arc<dyn Work>) {
        let mut calls = locked(&work.task().calls);
        if calls.at == calls.kept {
            return;
        }
        calls.kept = calls.at;
        let at = calls.at;
        drop(calls);
        let task = work.task().place();
        state.due.retain(|d| d.task != task);
        if let Some(at) = at {
            state.due.push(Due { at, share: Arc::downgrade(share), work: Arc::downgrade(work), task });
        }
    }

    /// Whether what is ready needs one thread more: there are fewer than cores, or, those there
    /// are waiting, a task is ready that no other thread does.
    fn lacks(&self, state: &State) -> bool {
        state.threads < self.size || state.ready.len() > state.handed
    }

    /// Starts a thread, idle; whether it could.
    fn start(self: &Arc<Self>, state: &mut State) -> bool {
        let cores = self.clone();
        let started = std::thread::Builder::new().name(self.name.clone()).spawn(move || cores.steps()).is_ok();
        state.threads += usize::from(started);
        state.idle += usize::from(started);
        started
    }

    /// A thread of the group: steps the ready tasks while it holds a core, idle until one is
    /// handed to it, until the group is dropped.
    fn steps(self: Arc<Self>) {
        let mut state = self.lock();
        loop {
            while state.handed == 0 {
                if state.closed {
                    state.threads -= 1;
                    state.idle -= 1;
                    return;
                }
                state = self.rest(state);
            }
            state.handed -= 1;
            // A thread that waited goes on before the next task begins: this core is for it where
            // no free one is. (Leaving it where one is, it would be handed to this thread again.)
            while {
                state = self.call_due(state);
                state.back <= state.free
            } && let Some((share, work)) = state.pop(self.size)
            {
                work.task().set(At::Stepping);
                // Another is to wait for what this one looks at only after the step.
                self.watch(&mut state);
                drop(state);
                share.clone().enter();
                let step = stepped(&*work);
                drop(exit());
                state = self.lock();
                state.offering -= usize::from(work.offered());
                Cores::keep_call(&mut state, &share, &work);
                if step != Step::Waits || work.task().at() == At::Roused {
                    work.task().set(At::Ready);
                    state.push(share, work);
                } else {
                    work.task().set(At::Idle);
                    // The last hold on it, or on the group, may be this one: what goes with
                    // them needs no lock.
                    drop(state);
                    // Nobody waits so for a piece ([`Call::join`]).
                    if !work.offered() {
                        share.idled.tell();
                    }
                    drop((work, share));
                    state = self.lock();
                }
            }
            state.idle += 1;
            self.leave(&mut state);
        }
    }
}

/// One step of `work`; one that crashes past what the work itself contains does nothing more.
fn stepped(work: &dyn Work) -> Step {
    catch_unwind(AssertUnwindSafe(|| work.step())).unwrap_or(Step::Waits)
}

impl Scheduler {
    /// A scheduler of the groups of cores `driven` says, all its own, for the units named `units`;
    /// `deterministic`: tasks run only in its rounds ([`Scheduler::round`]).
    pub(crate) fn new<'a>(driven: Driven, units: impl Iterator<Item = &'a String>, deterministic: bool) -> Scheduler {
        let mut of = HashMap::new();
        for (name, &group) in units.zip(&driven.of) {
            of.entry(name.clone()).or_insert(group);
        }
        let idled = Arc::default();
        let share = |c: crate::topology::Cores| Share::new(Group::new(&c.units.join(", "), c.size), c.units, deterministic, &idled);
        let groups = driven.groups.into_iter().map(share).collect();
        Scheduler { groups, of, default: driven.default, deterministic, idled, asked: Default::default() }
    }

    /// The same, the whole CPU being `group`, others' too.
    pub(crate) fn sharing(mut self, group: &Arc<Group>) -> Scheduler {
        let whole = &mut self.groups[WHOLE];
        *whole = Share::new(group.clone(), whole.units.clone(), self.deterministic, &self.idled);
        self
    }

    /// The group of cores running the work of unit `unit` (none: of the default one).
    pub(crate) fn group(&self, unit: Option<&str>) -> usize {
        unit.and_then(|u| self.of.get(u)).copied().unwrap_or(self.default)
    }

    /// Where the calls of node instance `instance`, on unit `unit`, run; `callers`: it is of the
    /// caller's section.
    pub(crate) fn placed(&self, instance: &str, unit: Option<&str>, callers: bool) -> Placed {
        let group = self.group(unit);
        let share = self.groups[group].clone();
        let calls = locked(&share.calls).entry(instance.into()).or_default().clone();
        Placed { share, calls, callers: callers && group == self.default }
    }

    /// The cores its units own together, and the machine's: the operating system shares the
    /// machine's among them where they own more.
    pub(crate) fn owned(&self) -> (usize, usize) {
        let owned = self.groups.iter().skip(WHOLE + 1).map(|c| c.cores().size).sum();
        (owned, self.groups[WHOLE].cores().size)
    }

    /// What each group with a unit ran so far.
    pub(crate) fn ran_on(&self) -> Vec<RanOn> {
        let ran = |c: &Arc<Share>| {
            let calls = locked(&c.calls);
            let calls = calls.iter().map(|(n, k)| (n.clone(), k.load(Ordering::Relaxed))).filter(|c| c.1 > 0).collect();
            RanOn { units: c.units.clone(), cores: c.cores().size, at_once: c.most.load(Ordering::SeqCst), calls, timed_waits: c.lock().timed }
        };
        self.groups.iter().filter(|c| !c.units.is_empty()).map(ran).collect()
    }

    /// Sees that a thread is there to step `task`; why there is none otherwise.
    pub(crate) fn staffed(&self, task: &Task) -> Result<(), String> {
        let share = &self.groups[task.home];
        let mut state = share.lock();
        match self.deterministic || state.threads > 0 || share.cores().start(&mut state) {
            true => Ok(()),
            false => Err("no thread to run it could start".into()),
        }
    }

    /// Whether its tasks run only where the caller asks.
    pub(crate) fn deterministic(&self) -> bool {
        self.deterministic
    }

    /// Something changed for `work`: it is ready to step.
    pub(crate) fn rouse(&self, work: Arc<dyn Work>) {
        if !self.deterministic {
            self.groups[work.task().home].rouse(work);
        }
    }

    /// `task` is to step at no time any more: it ends.
    pub(crate) fn forget_calls(&self, task: &Task) {
        let mut calls = locked(&task.calls);
        calls.at = None;
        if calls.kept.take().is_some() {
            drop(calls);
            self.groups[task.home].lock().due.retain(|d| d.task != task.place());
        }
    }

    /// Whether none of `tasks` is ready or stepping, seen at one moment: they do nothing until
    /// something from outside them rouses one, or a time one is to step at comes.
    pub(crate) fn settled<'a>(&self, mut tasks: impl Iterator<Item = &'a Task>) -> bool {
        // Nothing else holds two groups' states at once, and the one others lock so is each one's
        // first.
        let _states: Vec<_> = self.groups.iter().map(|c| c.lock()).collect();
        self.deterministic || tasks.all(|t| t.at() == At::Idle)
    }

    /// How often a task of it came to have nothing to do so far: asked before looking at what the
    /// tasks do, for [`Scheduler::until_idle`].
    pub(crate) fn idled(&self) -> u64 {
        *locked(&self.idled.times)
    }

    /// Waits, holding no core, until a task of it came to have nothing to do since that was `seen`
    /// times so ([`Scheduler::idled`]); not where none of `tasks`, each one of its own, is ready or
    /// stepping: then none need ever tell.
    pub(crate) fn until_idle<'a>(&self, tasks: impl Iterator<Item = &'a Task>, seen: u64) {
        if self.settled(tasks) {
            // What they wait for may be a task ready on the core the thread calling holds.
            return turn();
        }
        waiting(|| {
            let times = self.idled.again.wait_while(locked(&self.idled.times), |times| *times == seen);
            drop(times.unwrap_or_else(|e| e.into_inner()));
        });
    }

    /// Deterministic: runs each of `works` once at most, in their order, those that wait for
    /// another's run after it, until none left can run. With threads of its own, nothing.
    pub(crate) fn round(&self, mut works: Vec<&dyn Work>) {
        if !self.deterministic {
            return;
        }
        loop {
            let mut did = false;
            works.retain(|w| {
                let step = stepped(*w);
                did |= step != Step::Waits;
                step != Step::Ran
            });
            if !did {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::AtomicUsize, mpsc};
    use std::time::Duration;

    /// Steps `left` times; each step does `each`.
    struct Counted<F> {
        task: Task,
        left: AtomicUsize,
        each: F,
    }

    impl<F: Fn() + Send + Sync> Work for Counted<F> {
        fn task(&self) -> &Task {
            &self.task
        }

        fn step(&self) -> Step {
            if self.left.load(Ordering::SeqCst) == 0 {
                return Step::Waits;
            }
            (self.each)();
            self.left.fetch_sub(1, Ordering::SeqCst);
            Step::Ran
        }
    }

    /// One group of `cores` cores.
    fn on(cores: usize) -> Scheduler {
        let groups = vec![crate::topology::Cores { units: vec![], size: cores }];
        Scheduler::new(Driven { groups, of: vec![], default: 0, refused: vec![] }, [].into_iter(), false)
    }

    fn counted<F: Fn() + Send + Sync + 'static>(times: usize, each: F) -> Arc<Counted<F>> {
        Arc::new(Counted { task: Task::default(), left: AtomicUsize::new(times), each })
    }

    fn settle(scheduler: &Scheduler, works: &[Arc<dyn Work>]) {
        let start = std::time::Instant::now();
        while !scheduler.settled(works.iter().map(|w| w.task())) {
            assert!(start.elapsed() < Duration::from_secs(30), "the tasks never settled");
            std::thread::yield_now();
        }
    }

    /// Twenty tasks on two cores: every step done, never more than two at once, on two threads.
    #[test]
    fn many_tasks_share_the_cores() {
        let scheduler = on(2);
        let (now, most, done) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let works: Vec<Arc<dyn Work>> = (0..20)
            .map(|_| {
                let (now, most, done) = (now.clone(), most.clone(), done.clone());
                counted(50, move || {
                    most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    std::thread::yield_now();
                    now.fetch_sub(1, Ordering::SeqCst);
                    done.fetch_add(1, Ordering::SeqCst);
                }) as Arc<dyn Work>
            })
            .collect();
        works.iter().for_each(|w| scheduler.rouse(w.clone()));
        settle(&scheduler, &works);
        assert_eq!(done.load(Ordering::SeqCst), 20 * 50);
        assert!(most.load(Ordering::SeqCst) <= 2);
        assert!(scheduler.groups[0].lock().threads <= 2);
    }

    /// Many threads and tasks giving cores up and taking them again, a core free as often as not,
    /// all end: no thread keeps handing itself a core another waits for.
    #[test]
    fn cores_given_up_and_taken_again_reach_every_thread() {
        let scheduler = on(3);
        let works: Vec<Arc<dyn Work>> = (0..6).map(|_| counted(2000, turn) as Arc<dyn Work>).collect();
        works.iter().for_each(|w| scheduler.rouse(w.clone()));
        let share = scheduler.groups[0].clone();
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| (0..2000).for_each(|_| share.hold(turn)));
            }
        });
        settle(&scheduler, &works);
    }

    /// Pieces within pieces within pieces, each of the innermost waiting for a task of its own: a
    /// thread more is started for a task, never for a piece more, so no more pieces are begun at
    /// once than the cores and the caller do, and no more threads than cores wait in one.
    #[test]
    fn a_thread_started_for_a_task_begins_no_piece_beyond_the_cores() {
        const CORES: usize = 4;
        let scheduler = on(CORES);
        let share = scheduler.groups[0].clone();
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let eight = || (0..8).map(|k| (share.clone(), k)).collect::<Vec<(Arc<Share>, usize)>>();
        let innermost = |k: usize| {
            most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            let (tell, told) = mpsc::channel();
            scheduler.rouse(counted(1, move || tell.send(()).unwrap()));
            waiting(|| {
                told.recv_timeout(Duration::from_secs(30)).expect("the task ran");
                // As long as another piece would need to begin.
                std::thread::sleep(Duration::from_millis(1));
            });
            now.fetch_sub(1, Ordering::SeqCst);
            k
        };
        let within = |_| at_once(eight(), usize::MAX, innermost).into_iter().sum::<usize>();
        let sums = at_once(eight(), usize::MAX, |_| at_once(eight(), usize::MAX, within).into_iter().sum::<usize>());
        assert_eq!(sums, [8 * 28; 8]);
        let (most, threads) = (most.into_inner(), share.lock().threads);
        assert!(most <= CORES + 1, "{most} pieces begun at once on {CORES} cores");
        // Those in a piece, and those stepping a task.
        assert!(threads <= 2 * CORES, "{threads} threads on {CORES} cores");
    }

    /// Who waits for a task looks again once each time one has nothing left to do, however long
    /// that takes and however many steps, and not at all where none does anything.
    #[test]
    fn waiting_for_tasks_asks_only_once_one_is_idle() {
        let scheduler = on(1);
        let share = scheduler.groups[0].clone();
        let works: [Arc<dyn Work>; 2] = [1, 20].map(|n| counted(n, || std::thread::sleep(Duration::from_millis(5))) as Arc<dyn Work>);
        let tasks = || works.iter().map(|w| w.task());
        // Holding the only core: the tasks run on it while this waits.
        let looked = share.hold(|| {
            works.iter().for_each(|w| scheduler.rouse(w.clone()));
            let mut looked = 0;
            loop {
                let seen = scheduler.idled();
                if scheduler.settled(tasks()) {
                    break looked;
                }
                looked += 1;
                scheduler.until_idle(tasks(), seen);
            }
        });
        assert!((1..=2).contains(&looked), "two tasks looked at {looked} times");
        assert_eq!(scheduler.idled(), 2);
        scheduler.until_idle(tasks(), 2);
    }

    /// On one core, a step waiting for what another task does (as one does whose pipeline a caller
    /// holds, changing or dropping it) leaves it the core: the other runs on a thread more, so two
    /// threads ran on the one core, though never two at once.
    #[test]
    fn a_step_that_waits_leaves_its_core() {
        let scheduler = on(1);
        let (tell, told) = mpsc::channel();
        let told = Mutex::new(told);
        let waits = counted(1, move || {
            waiting(|| told.lock().unwrap().recv_timeout(Duration::from_secs(30))).expect("the other task ran");
        });
        let tells = counted(1, move || tell.send(()).unwrap());
        let works: [Arc<dyn Work>; 2] = [waits.clone(), tells];
        works.iter().for_each(|w| scheduler.rouse(w.clone()));
        settle(&scheduler, &works);
        assert_eq!(waits.left.load(Ordering::SeqCst), 0);
        let share = &scheduler.groups[0];
        assert_eq!((share.lock().threads, share.most.load(Ordering::SeqCst)), (2, 1));
    }

    /// Steps each time it is called, asking `most` times to be called again after `wait`.
    struct Called {
        task: Task,
        wait: Duration,
        most: usize,
        steps: AtomicUsize,
        tell: Mutex<Option<mpsc::Sender<()>>>,
    }

    impl Called {
        fn new(wait: Duration, most: usize, tell: Option<mpsc::Sender<()>>) -> Arc<Called> {
            Arc::new(Called { task: Task::default(), wait, most, steps: AtomicUsize::new(0), tell: Mutex::new(tell) })
        }

        fn steps(&self) -> usize {
            self.steps.load(Ordering::SeqCst)
        }

        fn until(&self, steps: usize) {
            let start = Instant::now();
            while self.steps() < steps {
                assert!(start.elapsed() < Duration::from_secs(30), "it was not called");
                std::thread::yield_now();
            }
        }
    }

    impl Work for Called {
        fn task(&self) -> &Task {
            &self.task
        }

        fn step(&self) -> Step {
            let steps = self.steps.fetch_add(1, Ordering::SeqCst) + 1;
            self.task.call_at((steps <= self.most).then(|| Instant::now() + self.wait));
            if steps > 1 && let Some(tell) = &*locked(&self.tell) {
                tell.send(()).unwrap();
            }
            Step::Waits
        }
    }

    /// A task asking for a time is stepped once for each it asked, with nothing rousing it, by the
    /// one thread there is, that of the one core (of more, a free one may start another); of tasks
    /// asking for none, no wait ends by the clock.
    #[test]
    fn a_task_is_stepped_when_it_asked_to_be() {
        let scheduler = on(1);
        let plain = counted(5, || ());
        scheduler.rouse(plain.clone());
        settle(&scheduler, &[plain as Arc<dyn Work>]);
        assert_eq!(scheduler.groups[0].lock().timed, 0);
        let work = Called::new(Duration::from_millis(2), 10, None);
        scheduler.rouse(work.clone());
        work.until(11);
        settle(&scheduler, &[work.clone() as Arc<dyn Work>]);
        assert_eq!(work.steps(), 11);
        let state = scheduler.groups[0].lock();
        assert!(state.timed > 0 && state.due.is_empty());
        assert_eq!(state.threads, 1);
    }

    /// The only thread started steps a task that ends once another is called at its time: a free
    /// core has a thread waiting for that.
    #[test]
    fn a_time_comes_while_every_thread_steps() {
        let scheduler = on(2);
        let (tell, told) = mpsc::channel();
        let work = Called::new(Duration::from_millis(20), 1, Some(tell));
        scheduler.rouse(work.clone());
        work.until(1);
        let told = Mutex::new(told);
        let waits = counted(1, move || told.lock().unwrap().recv_timeout(Duration::from_secs(30)).expect("the other was called"));
        scheduler.rouse(waits.clone());
        settle(&scheduler, &[waits.clone() as Arc<dyn Work>, work.clone()]);
        assert_eq!((waits.left.load(Ordering::SeqCst), work.steps()), (0, 2));
    }

    /// A task forgotten is not stepped at the time it asked for, nor is one gone.
    #[test]
    fn a_task_that_ends_is_not_called_after() {
        let scheduler = on(1);
        let wait = Duration::from_millis(20);
        let (ends, goes) = (Called::new(wait, usize::MAX, None), Called::new(wait, usize::MAX, None));
        let both: [Arc<dyn Work>; 2] = [ends.clone(), goes.clone()];
        both.iter().for_each(|w| scheduler.rouse(w.clone()));
        ends.until(1);
        goes.until(1);
        settle(&scheduler, &both);
        scheduler.forget_calls(&ends.task);
        settle(&scheduler, &both);
        let steps = ends.steps();
        drop((both, goes));
        std::thread::sleep(3 * wait);
        assert_eq!(ends.steps(), steps);
        let start = Instant::now();
        while !scheduler.groups[0].lock().due.is_empty() {
            assert!(start.elapsed() < Duration::from_secs(30), "one gone is still waited for");
            std::thread::yield_now();
        }
    }
}
