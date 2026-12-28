//! The code a knob's change needs, built beside what runs.
//!
//! A knob whose values code holds ([`crate::Backend::bakes_knobs`]) is set once that code is built
//! with the new one. Until then it waits ([`Program::knobs_waiting`]): its code is built on a thread
//! of its own, and every run goes on with the code and the values there are. With every build there
//! it is set between two runs ([`Program::before_fed`]) as a knob no code holds is at once, taking
//! the code built. One whose code does not build is refused, and nothing is changed
//! ([`Program::unbuilt`]).
//!
//! Those waiting are set one after the other, in the order given; one given again before its turn
//! takes its later value. Built ahead is only what the knob needs as the program stands when its
//! turn comes: what a change made meanwhile (another structure taken over, say) needs otherwise is
//! built then, the runs going on.
//!
//! A deterministic program waits for the builds where the knob is set
//! ([`Options`](super::Options)), and so does a far machine's, for its caller.
use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc::{Receiver, TryRecvError, channel}},
    thread::JoinHandle,
};

use crate::{backend::{Bind, Built, Plan}, renderer::Knob};
use super::{BuildCost, BuildWhen, Program, Source, builds::build_timed, engines::Engine, failure::{Invalid, Why, panic_text}};

/// A function on an engine, and the knobs its code holds: of each node, all it has.
type Of = ((usize, usize, usize), Vec<(usize, Vec<f64>)>);

/// Code to build ahead, for the program numbered `program`.
pub(crate) struct Wanted {
    program: u64,
    of: Of,
    plan: Arc<Plan>,
    engine: Engine,
}

/// Code built ahead, or why it does not build.
pub(crate) struct Ahead {
    program: u64,
    of: Of,
    made: Result<(Built, Vec<Bind>), Invalid>,
    cost: BuildCost,
}

/// The knobs waiting for their code, what is built for the first of them, and those refused.
#[derive(Default)]
pub(super) struct Waiting {
    pub(super) knobs: VecDeque<Knob>,
    /// Per knob whose code did not build, its node and why, not yet asked ([`Program::unbuilt`]).
    refused: Vec<(String, String)>,
}

/// The builds under way for the first knob waiting.
pub(super) struct Building {
    functions: Vec<String>,
    made: Vec<Ahead>,
    /// None once it is dropped.
    arrive: Option<Receiver<Ahead>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Building {
    /// No other build is begun; the one under way is left to end by itself ([`Alive`]).
    fn drop(&mut self) {
        self.arrive = None;
        if let Some(thread) = self.thread.take().filter(|t| !t.is_finished()) {
            let mut living = living();
            living.left.retain(|t| !t.is_finished());
            living.left.push(thread);
        }
    }
}

/// The programs alive in this process, and the threads building for programs dropped.
struct Living {
    programs: usize,
    left: Vec<JoinHandle<()>>,
}

fn living() -> MutexGuard<'static, Living> {
    static LIVING: Mutex<Living> = Mutex::new(Living { programs: 0, left: vec![] });
    LIVING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Held by a program while it is there. A program dropped while code of it is being built does not
/// wait for that where another is alive, as where one takes over from it; the last one dropped waits
/// for every build so left: one running past the programs can still be using a device when the
/// process ends and the device's driver is torn down under it.
pub(super) struct Alive(());

impl Alive {
    pub(super) fn new() -> Alive {
        living().programs += 1;
        Alive(())
    }
}

impl Drop for Alive {
    fn drop(&mut self) {
        let left = {
            let mut l = living();
            l.programs -= 1;
            if l.programs == 0 { std::mem::take(&mut l.left) } else { vec![] }
        };
        // Waited for outside the lock.
        for build in left {
            let _ = build.join();
        }
    }
}

impl Building {
    /// Begins building `wanted` on a thread of its own.
    fn begin(wanted: Vec<Wanted>) -> Result<Building, String> {
        let functions = wanted.iter().map(|w| w.plan.name(w.of.0.0, w.of.0.1)).collect();
        let (send, arrive) = channel();
        let build = move || {
            for Wanted { program, of, plan, engine } in wanted {
                let (n, f, _) = of.0;
                let build = || build_timed(&**engine.backend(), engine.api, &plan, (n, f), BuildWhen::Knob);
                let (made, cost) = catch_unwind(AssertUnwindSafe(build)).unwrap_or_else(|panic| {
                    let why = Invalid::new(Why::Failed, plan.name(n, f), format!("its build panicked: {}", panic_text(&*panic)));
                    let cost = BuildCost { function: plan.name(n, f), api: engine.api, when: BuildWhen::Knob, seconds: 0.0, how: Err(why.reason.clone()), bytes: None };
                    (Err(why), cost)
                });
                if send.send(Ahead { program, of, made, cost }).is_err() {
                    return;
                }
            }
        };
        let thread = std::thread::Builder::new().name("a knob's code built".into()).spawn(super::Keeps::following(build));
        let thread = thread.map_err(|e| format!("no thread to build its code on: {e}"))?;
        Ok(Building { functions, made: vec![], arrive: Some(arrive), thread: Some(thread) })
    }

    /// Takes what was built since; whether that is all. `wait`: until it is.
    fn done(&mut self, wait: bool) -> bool {
        let arrive = self.arrive.as_ref().expect("not dropped");
        loop {
            let next = if wait { arrive.recv().map_err(|_| TryRecvError::Disconnected) } else { arrive.try_recv() };
            match next {
                Ok(made) => self.made.push(made),
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => return true,
            }
        }
    }
}

impl Program {
    /// The functions being built for a knob waiting for its code; none: none waits.
    pub fn building(&self) -> Vec<String> {
        self.building.as_ref().map_or_else(Vec::new, |b| b.functions.clone())
    }

    /// The knobs set that wait for the code holding their values, in the order they are set in
    /// once it is built: the runs go on with the values they have.
    pub fn knobs_waiting(&self) -> impl Iterator<Item = &Knob> {
        self.caller.waiting.knobs.iter()
    }

    /// Per knob that waited for its code and was refused, its node and why, since this was last
    /// asked: the program runs on without it. Asking takes them.
    pub fn unbuilt(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.caller.waiting.refused)
    }

    /// Whether knob `knob` of node `node` at `value` waits for its code (module doc): kept, then, to
    /// be set once that is built.
    pub(super) fn waits_for_code(&mut self, node: &str, knob: &str, value: f64) -> bool {
        let at_once = self.options.deterministic || self.runs_for_a_caller() || matches!(self.source, Source::Part);
        if at_once || self.failed.is_some() || self.settable(node).is_err() {
            return false;
        }
        let same = |k: &Knob| (k.0.as_str(), k.1.as_str()) == (node, knob);
        let waits = self.caller.waiting.knobs.iter().any(same);
        // With none under way, what was built ahead before is of no use: one refused is built again.
        let begun = self.building.is_some();
        if !waits && self.all_code_needed(node, knob, value, !begun).is_empty() {
            return false;
        }
        // The first, its code being built, is set as it is.
        let mut place = 0..;
        self.caller.waiting.knobs.retain(|k| place.next() == Some(0) && begun || !same(k));
        self.caller.waiting.knobs.push_back((node.into(), knob.into(), value));
        if !begun {
            self.build_for_the_first(true);
        }
        true
    }

    /// Follows the knobs waiting (module doc): each set whose code is built, that of the first left
    /// being built. `now`: waited for in any case.
    pub(super) fn follow_knobs(&mut self, now: bool) {
        while self.diverting.is_none() && self.failed.is_none() && !self.caller.waiting.knobs.is_empty() {
            let begun = self.building.take();
            let first = begun.is_none();
            if let Some(mut b) = begun {
                if !b.done(now) {
                    self.building = Some(b);
                    return;
                }
                let mut made = std::mem::take(&mut b.made);
                self.take_built(&mut made);
                self.producers.iter().for_each(|p| p.take_built(&mut made));
            }
            if self.build_for_the_first(first) {
                continue;
            }
            let Some((node, knob, value)) = self.caller.waiting.knobs.pop_front() else { return };
            if let Err(why) = self.with_none_lost(|p| p.set_knob_at(&node, &knob, value, false)) {
                self.caller.waiting.refused.push((node, why));
            }
        }
    }

    /// Begins building what the first knob waiting needs that is not built, `anew` where none of it
    /// is; whether there is any. Where it cannot, the knob is refused.
    fn build_for_the_first(&mut self, anew: bool) -> bool {
        let Some((node, knob, value)) = self.caller.waiting.knobs.front().cloned() else { return false };
        let wanted = self.all_code_needed(&node, &knob, value, anew);
        if wanted.is_empty() {
            return false;
        }
        match Building::begin(wanted) {
            Ok(b) => self.building = Some(b),
            Err(why) => {
                self.caller.waiting.knobs.pop_front();
                self.caller.waiting.refused.push((node, why));
            }
        }
        true
    }

    /// [`Program::code_needed`] in every part whose code may hold the knob.
    fn all_code_needed(&mut self, node: &str, knob: &str, value: f64, anew: bool) -> Vec<Wanted> {
        let own = self.code_needed(node, knob, value, anew);
        own.into_iter().chain(self.producers.iter().flat_map(|p| p.code_needed(node, knob, value, anew))).collect()
    }

    /// The code setting knob `knob` of node `node` to `value` has this program build, but for what
    /// is built ahead already; `anew`: what was built ahead for another is dropped first. Nothing
    /// is changed.
    pub(crate) fn code_needed(&mut self, node: &str, knob: &str, value: f64, anew: bool) -> Vec<Wanted> {
        if anew {
            self.ahead.clear();
        }
        let mut wanted: Vec<Wanted> = vec![];
        for nodes in self.set_together(node, knob, value) {
            let of: Vec<usize> = nodes.iter().map(|n| n.0).collect();
            let keys = self.holding(self.built.keys().copied(), &of);
            let now: Vec<Of> = keys.iter().map(|&k| self.held(k)).collect();
            let had = self.put_knobs(nodes);
            let then: Vec<Of> = keys.iter().map(|&k| self.held(k)).collect();
            let there = |of: &Of| self.ahead.iter().any(|a| a.of == *of) || wanted.iter().any(|w| w.of == *of);
            let more: Vec<Of> = then.into_iter().filter(|of| !now.contains(of) && !there(of)).collect();
            if !more.is_empty() {
                let plan = Arc::new(self.plan.clone());
                let engine = |of: &Of| self.engines[of.0.2].clone();
                wanted.extend(more.into_iter().map(|of| Wanted { program: self.number, engine: engine(&of), plan: plan.clone(), of }));
            }
            self.put_knobs(had);
        }
        wanted.sort_by_key(|w| w.of.0);
        wanted
    }

    /// Build `key` and the knobs its code holds, as the plan has them.
    fn held(&self, key: (usize, usize, usize)) -> Of {
        let (n, f, e) = key;
        let bakes = |m: &usize| self.engines[e].opened().is_some_and(|b| b.bakes_knobs(&self.plan, *m));
        let values = |m: usize| self.plan.nodes[m].knobs.values.iter().map(|k| k.1).collect();
        (key, self.compiled_from(n, f).into_iter().filter(bakes).map(|m| (m, values(m))).collect())
    }

    /// Of `made`, takes what was built ahead for this program.
    pub(crate) fn take_built(&mut self, made: &mut Vec<Ahead>) {
        let (own, others): (Vec<Ahead>, Vec<Ahead>) = made.drain(..).partition(|a| a.program == self.number);
        *made = others;
        self.counted.build_costs.extend(own.iter().map(|a| a.cost.clone()));
        self.ahead.extend(own);
    }

    /// Build `key` with the knobs the plan has: as built ahead, else built now. `run`: it is to run;
    /// else only whether it builds is asked (none), and what is built ahead stays.
    pub(super) fn build_or_take(&mut self, key @ (n, f, e): (usize, usize, usize), run: bool) -> Result<Option<(Built, Vec<Bind>)>, Invalid> {
        let held = if self.ahead.is_empty() { None } else { Some(self.held(key)) };
        if let Some(k) = held.and_then(|of| self.ahead.iter().position(|a| a.of == of)) {
            return match (&self.ahead[k].made, run) {
                (Err(why), _) => Err(why.clone()),
                (Ok(_), false) => Ok(None),
                (Ok(_), true) => self.ahead.swap_remove(k).made.map(Some),
            };
        }
        let engine = &self.engines[e];
        let (made, cost) = build_timed(&**engine.backend(), engine.api, &self.plan, (n, f), BuildWhen::Knob);
        self.counted.build_costs.push(cost);
        made.map(Some)
    }
}
