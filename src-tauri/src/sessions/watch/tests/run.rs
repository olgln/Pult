//! The loop itself, driven through its channel with short delays.

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::super::{Timing, Wake, run};
use super::{T, ms};

#[test]
fn the_loop_debounces_ticks_and_stops() {
    let timing = Timing {
        quiet: ms(20),
        max_delay: ms(200),
        tick: ms(150),
    };
    let (tx, rx) = mpsc::channel();
    let refreshes = Arc::new(Mutex::new(Vec::new()));
    let seen = refreshes.clone();
    let started = Instant::now();
    let thread = std::thread::spawn(move || {
        let ticks = std::cell::Cell::new(0);
        run(
            &rx,
            timing,
            Instant::now,
            || ticks.set(ticks.get() + 1),
            || seen.lock().unwrap().push(ticks.get()),
        );
        ticks.get()
    });
    for _ in 0..5 {
        tx.send(Wake::Changed).unwrap();
    }
    // One refresh for the burst (no tick yet), then the slow timer's.
    let deadline = started + Duration::from_secs(1);
    while refreshes.lock().unwrap().len() < 2 && Instant::now() < deadline {
        std::thread::sleep(ms(5));
    }
    tx.send(Wake::Stop).unwrap();
    let ticks = thread.join().unwrap();
    let refreshes = refreshes.lock().unwrap().clone();
    assert_eq!(refreshes[..2], [0, 1], "burst first, then the tick");
    assert!(ticks >= 1);
}

#[test]
fn the_loop_ends_when_every_sender_is_gone() {
    let (tx, rx) = mpsc::channel::<Wake>();
    drop(tx);
    run(&rx, T, Instant::now, || {}, || panic!("no refresh"));
}
