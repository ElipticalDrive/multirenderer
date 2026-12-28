//! A node asking to be called: after a time, or at an interval. It is a parameter of a function
//! called one at a time (`timer: &Timer`, read from its signature: [`crate::Signature::timer`]). The
//! node only asks; the system makes the call, the section's ordinary next run, so one call of a
//! node instance at a time holds.
use std::{
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// What a node instance asked last of the time of its calls: one thing at once, the newest in the
/// place of the one before. Until that is due the node instance is called for something new it reads
/// alone, which leaves what it asked for as it is.
#[derive(Debug, Default)]
pub struct Timer(Mutex<Option<Due>>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Due {
    at: Instant,
    /// Again and again, so far apart.
    every: Option<Duration>,
}

impl Timer {
    /// Asks for one call once `wait` has passed from now. One too far off to be told by the clock
    /// never comes.
    pub fn after(&self, wait: Duration) {
        *self.lock() = Instant::now().checked_add(wait).map(|at| Due { at, every: None });
    }

    /// Asks for a call each time `interval` has passed, from now on. Asked again with the same
    /// interval, its beat goes on; a beat passed while a call could not be made is made up by none.
    pub fn every(&self, interval: Duration) {
        let mut due = self.lock();
        if due.is_none_or(|d| d.every != Some(interval)) {
            *due = Instant::now().checked_add(interval).map(|at| Due { at, every: Some(interval) });
        }
    }

    /// When it is due.
    pub(crate) fn due(&self) -> Option<Instant> {
        self.lock().map(|d| d.at)
    }

    /// The call it asked for is made, where it is due at `now` (none: whenever that is): what it
    /// asks for from now on. Whether one is.
    pub(crate) fn called(&self, now: Option<Instant>) -> bool {
        let mut due = self.lock();
        let Some(d) = due.filter(|d| now.is_none_or(|now| d.at <= now)) else { return false };
        *due = d.every.and_then(|every| next(d.at, every, now.unwrap_or(d.at))).map(|at| Due { at, ..d });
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
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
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
        timer.every(MS);
        let first = timer.due().expect("asked");
        timer.every(MS);
        assert_eq!(timer.due(), Some(first));
        timer.after(1000 * MS);
        let due = timer.due().expect("asked");
        assert!(due > first);
        timer.called(Some(first));
        assert_eq!(timer.due(), Some(due), "not due yet");
        timer.called(Some(due));
        assert_eq!(timer.due(), None);
        timer.after(Duration::MAX);
        assert_eq!(timer.due(), None, "never");
    }
}
