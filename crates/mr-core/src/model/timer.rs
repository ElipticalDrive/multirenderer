//! A node asking to be called: after a time, or at an interval. It is a parameter of a function
//! called one at a time (`timer: &Timer`, read from its signature: [`crate::Signature::timer`]). The
//! node only asks; the system makes the call, the section's ordinary next run, so one call of a
//! node instance at a time holds.
use std::{
    sync::{Mutex, MutexGuard, atomic::{AtomicBool, Ordering::Relaxed}},
    time::{Duration, Instant},
};

/// What a node instance asked last of the time of its calls: one thing at once, the newest in the
/// place of the one before. Until that is due the node instance is called for something new it reads
/// alone, which leaves what it asked for as it is; one that asked for nothing is called in every run.
#[derive(Debug, Default)]
pub struct Timer {
    due: Mutex<Option<Due>>,
    /// Whether the call under way is one it asked for.
    came: AtomicBool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Due {
    /// None: never.
    at: Option<Instant>,
    /// Again and again, so far apart.
    every: Option<Duration>,
}

impl Timer {
    /// Asks for one call once `seconds` have passed from now. One too far off to be told by the clock
    /// never comes.
    pub fn after(&self, seconds: f64) {
        *self.lock() = Some(Due { at: length(seconds).and_then(|wait| Instant::now().checked_add(wait)), every: None });
    }

    /// Asks for no call: from now on it is called for something new it reads alone.
    pub fn never(&self) {
        *self.lock() = Some(Due { at: None, every: None });
    }

    /// Whether this call is one it asked for, not one for something new it reads alone.
    pub fn came(&self) -> bool {
        self.came.load(Relaxed)
    }

    /// Asks for a call each time `seconds` have passed, from now on. Asked again with the same
    /// interval, its beat goes on; a beat passed while a call could not be made is made up by none.
    pub fn every(&self, seconds: f64) {
        let Some(interval) = length(seconds) else { return self.never() };
        let mut due = self.lock();
        if due.is_none_or(|d| d.every != Some(interval)) {
            *due = Some(Due { at: Instant::now().checked_add(interval), every: Some(interval) });
        }
    }

    /// When it is due.
    pub(crate) fn due(&self) -> Option<Instant> {
        self.lock().and_then(|d| d.at)
    }

    /// Whether it waits for what it asked for, be that never.
    pub(crate) fn waits(&self) -> bool {
        self.lock().is_some()
    }

    /// A run begins, in which it is called because it asked, or not.
    pub(crate) fn comes(&self, asked: bool) {
        self.came.store(asked, Relaxed);
    }

    /// The call it asked for is made, where it is due at `now` (none: whenever that is): what it
    /// asks for from now on. Whether one is.
    pub(crate) fn called(&self, now: Option<Instant>) -> bool {
        let mut due = self.lock();
        let Some((d, at)) = due.and_then(|d| Some((d, d.at.filter(|at| now.is_none_or(|now| *at <= now))?))) else { return false };
        *due = d.every.map(|every| Due { at: next(at, every, now.unwrap_or(at)), ..d });
        true
    }

    /// It is as `other` was, which asks for nothing any more.
    pub(crate) fn goes_on(&self, other: &Timer) {
        *self.lock() = other.lock().take();
    }

    /// Nothing is asked for.
    pub(crate) fn begin_anew(&self) {
        *self.lock() = None;
    }

    fn lock(&self) -> MutexGuard<'_, Option<Due>> {
        self.due.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// So many seconds; none: no length of time, or one longer than any told.
fn length(seconds: f64) -> Option<Duration> {
    Duration::try_from_secs_f64(seconds).ok()
}

/// The first beat after `now` of those `every` apart, one of them at `at`, no later than `now`.
fn next(at: Instant, every: Duration, now: Instant) -> Option<Instant> {
    let late = now.duration_since(at);
    if every > late {
        return at.checked_add(every);
    }
    let into = late.as_nanos().checked_rem(every.as_nanos()).unwrap_or(0);
    // Less than `late`, a time this process ran.
    now.checked_add(every - Duration::from_nanos(into as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    /// The beat holds however late a call is made, none made up for; no interval at all is due
    /// again at once.
    #[test]
    fn a_beat_missed_is_made_up_by_none() {
        let start = Instant::now();
        let after = |now: u32| next(start, 10 * MS, start + now * MS).map(|at| at - start);
        assert_eq!([0, 9, 10, 25, 30].map(after), [10, 10, 20, 30, 40].map(|t| Some(t * MS)));
        assert_eq!(next(start, Duration::ZERO, start + MS), Some(start + MS));
    }

    /// The newest asked for stands in the place of the one before, and is over once called for,
    /// not before; an interval asked for again goes on as it was.
    #[test]
    fn one_thing_is_asked_for_at_once() {
        let timer = Timer::default();
        timer.every(0.001);
        let first = timer.due().expect("asked");
        timer.every(0.001);
        assert_eq!(timer.due(), Some(first));
        timer.after(1.0);
        let due = timer.due().expect("asked");
        assert!(due > first);
        timer.called(Some(first));
        assert_eq!(timer.due(), Some(due), "not due yet");
        timer.called(Some(due));
        assert_eq!((timer.due(), timer.waits()), (None, false));
        for never in [|t: &Timer| t.after(f64::MAX), Timer::never] {
            timer.begin_anew();
            never(&timer);
            assert_eq!((timer.due(), timer.waits()), (None, true), "never");
            assert!(!timer.called(None), "no run is that call");
        }
    }
}
