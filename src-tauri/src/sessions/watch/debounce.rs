//! When the watch loop refreshes: a burst of events is debounced, and a slow timer fires
//! when nothing happens; [`Every`] spaces out rarer work (the hourly cleanup). Pure: every
//! method takes the current time.

use std::time::{Duration, Instant};

/// The delays of the loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// Quiet time after the last event before refreshing.
    pub quiet: Duration,
    /// Longest wait after the first event of a burst.
    pub max_delay: Duration,
    /// The slow timer: refresh (and retry missing folders) this long after the last refresh.
    pub tick: Duration,
}

impl Timing {
    pub const DEFAULT: Timing = Timing {
        quiet: Duration::from_millis(250),
        max_delay: Duration::from_secs(1),
        tick: Duration::from_secs(5),
    };
}

/// A burst of events: when it started and when the last one came. Pure.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Debounce {
    burst: Option<(Instant, Instant)>,
}

impl Debounce {
    pub fn event(&mut self, now: Instant) {
        let first = self.burst.map_or(now, |(first, _)| first);
        self.burst = Some((first, now));
    }

    /// When the pending burst is due: `quiet` after its last event, at most `max_delay`
    /// after its first; `None` without a burst.
    pub fn deadline(&self, timing: &Timing) -> Option<Instant> {
        self.burst
            .map(|(first, last)| (last + timing.quiet).min(first + timing.max_delay))
    }

    pub fn clear(&mut self) {
        self.burst = None;
    }
}

/// Which work is due at a wake-up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Due {
    /// Take a snapshot.
    pub refresh: bool,
    /// The slow timer fired: retry missing folders too.
    pub tick: bool,
}

/// The debounce plus the slow timer: decides when to wake and what is due then. Pure: every
/// method takes the current time.
#[derive(Debug, Clone, Copy)]
pub struct Schedule {
    timing: Timing,
    debounce: Debounce,
    next_tick: Instant,
}

impl Schedule {
    pub fn new(now: Instant, timing: Timing) -> Self {
        Schedule {
            timing,
            debounce: Debounce::default(),
            next_tick: now + timing.tick,
        }
    }

    pub fn event(&mut self, now: Instant) {
        self.debounce.event(now);
    }

    /// The next time [`Schedule::due`] can return work.
    pub fn next_wake(&self) -> Instant {
        self.debounce
            .deadline(&self.timing)
            .map_or(self.next_tick, |d| d.min(self.next_tick))
    }

    /// The work due at `now`. A refresh ends the pending burst and restarts the slow timer.
    pub fn due(&mut self, now: Instant) -> Due {
        let tick = now >= self.next_tick;
        let burst = self
            .debounce
            .deadline(&self.timing)
            .is_some_and(|d| now >= d);
        let due = Due {
            refresh: tick || burst,
            tick,
        };
        if due.refresh {
            self.debounce.clear();
            self.next_tick = now + self.timing.tick;
        }
        due
    }
}

/// Work that runs at most once per period: due at the first call, then again once the
/// period has passed since it was last due. Pure: takes the current time.
#[derive(Debug, Clone, Copy)]
pub struct Every {
    period: Duration,
    last: Option<Instant>,
}

impl Every {
    pub fn new(period: Duration) -> Self {
        Every { period, last: None }
    }

    /// Whether the work is due at `now`; when it is, the period starts again from `now`.
    pub fn due(&mut self, now: Instant) -> bool {
        if self
            .last
            .is_some_and(|last| now.saturating_duration_since(last) < self.period)
        {
            return false;
        }
        self.last = Some(now);
        true
    }
}
