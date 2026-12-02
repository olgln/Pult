//! The debounce, the slow timer and the hourly throttle, with explicit times.

use std::time::Instant;

use super::super::Timing;
use super::super::debounce::{Debounce, Due, Every, Schedule};
use super::{T, ms};

#[test]
fn the_default_timing_is_the_documented_one() {
    assert_eq!(Timing::DEFAULT, T);
}

#[test]
fn a_single_event_is_due_after_the_quiet_time() {
    let t0 = Instant::now();
    let mut d = Debounce::default();
    assert_eq!(d.deadline(&T), None);
    d.event(t0);
    assert_eq!(d.deadline(&T), Some(t0 + ms(250)));
    d.event(t0 + ms(100));
    assert_eq!(d.deadline(&T), Some(t0 + ms(350)));
    d.clear();
    assert_eq!(d.deadline(&T), None);
}

#[test]
fn a_steady_stream_of_events_is_due_after_the_max_delay() {
    let t0 = Instant::now();
    let mut d = Debounce::default();
    for i in 0..20 {
        d.event(t0 + ms(i * 100));
    }
    assert_eq!(d.deadline(&T), Some(t0 + ms(1000)));
}

#[test]
fn the_schedule_refreshes_once_per_burst() {
    let t0 = Instant::now();
    let mut s = Schedule::new(t0, T);
    assert_eq!(s.next_wake(), t0 + ms(5000));
    assert_eq!(s.due(t0 + ms(10)), Due::default());

    s.event(t0 + ms(100));
    s.event(t0 + ms(200));
    assert_eq!(s.next_wake(), t0 + ms(450));
    assert_eq!(s.due(t0 + ms(449)), Due::default());
    assert_eq!(
        s.due(t0 + ms(450)),
        Due {
            refresh: true,
            tick: false
        }
    );
    // The burst is over and the slow timer restarted from the refresh.
    assert_eq!(s.due(t0 + ms(460)), Due::default());
    assert_eq!(s.next_wake(), t0 + ms(5450));
}

#[test]
fn the_slow_timer_fires_without_events_and_takes_over_a_pending_burst() {
    let t0 = Instant::now();
    let mut s = Schedule::new(t0, T);
    let tick = Due {
        refresh: true,
        tick: true,
    };
    assert_eq!(s.due(t0 + ms(5000)), tick);
    assert_eq!(s.next_wake(), t0 + ms(10_000));

    s.event(t0 + ms(9900));
    assert_eq!(s.next_wake(), t0 + ms(10_000));
    assert_eq!(s.due(t0 + ms(10_000)), tick);
    assert_eq!(s.next_wake(), t0 + ms(15_000), "the burst was served");
}

#[test]
fn rare_work_is_due_at_once_and_then_once_per_period() {
    let t0 = Instant::now();
    let mut every = Every::new(ms(1000));
    assert!(every.due(t0));
    assert!(!every.due(t0));
    assert!(!every.due(t0 + ms(999)));
    assert!(every.due(t0 + ms(1000)));
    assert!(!every.due(t0 + ms(1500)));
    assert!(every.due(t0 + ms(2500)));
}
