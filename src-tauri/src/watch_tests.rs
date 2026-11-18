//! The watcher end to end on a temporary home: real file events (FSEvents on macOS), the
//! debounce, the session feed and a recording subscriber. No tmux, never the real home.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::sessions::SessionFeed;
use crate::test_support::{TempHome, recording_subscriber};
use crate::watch::{self, Timing, WatchHandle};

/// Short delays; no tick during a test.
const FAST: Timing = Timing {
    quiet: Duration::from_millis(30),
    max_delay: Duration::from_millis(300),
    tick: Duration::from_secs(60),
};

/// Starts the watcher on `feed`, counting refreshes; returns once both folders are watched.
fn start(feed: &SessionFeed) -> (WatchHandle, Arc<AtomicUsize>) {
    let refreshes = Arc::new(AtomicUsize::new(0));
    let (count, f) = (refreshes.clone(), feed.clone());
    let (ready, is_ready) = mpsc::channel();
    let handle = watch::spawn(
        feed.paths().clone(),
        FAST,
        move || {
            f.refresh();
            count.fetch_add(1, Ordering::SeqCst);
        },
        move |n| ready.send(n).unwrap(),
    )
    .expect("watch thread");
    assert_eq!(is_ready.recv_timeout(Duration::from_secs(5)), Ok(2));
    (handle, refreshes)
}

fn wait_until(mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !check() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    check()
}

#[test]
fn file_changes_reach_the_subscriber_once_and_noise_does_not() {
    let home = TempHome::with_fixtures();
    let feed = SessionFeed::new(home.paths(), None);
    let (handle, refreshes) = start(&feed);

    let (sub, lists) = recording_subscriber();
    feed.subscribe(sub);
    assert_eq!(lists.len(), 1, "the first list arrives at once");

    // A new registry entry: a changed list arrives.
    let id = "00000000-0000-4000-8000-0000000000a1";
    home.add_live_entry(id);
    assert!(lists.wait_for(2));
    assert!(lists.ids().contains(&id.to_string()));

    // An appended transcript record: one changed list for the whole burst.
    home.append_to_transcript();
    home.append_to_transcript();
    assert!(lists.wait_for(3));
    assert!(wait_until(|| refreshes.load(Ordering::SeqCst) >= 2));

    // Files that cannot change the list: no refresh at all, nothing sent.
    let before = refreshes.load(Ordering::SeqCst);
    home.touch_irrelevant();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(refreshes.load(Ordering::SeqCst), before);
    assert_eq!(lists.len(), 3);

    // A relevant file rewritten with the same content: a refresh, but nothing sent.
    home.add_live_entry(id);
    assert!(wait_until(|| refreshes.load(Ordering::SeqCst) > before));
    assert_eq!(lists.len(), 3);

    // A new subscriber replaces the old one.
    let (second, second_lists) = recording_subscriber();
    feed.subscribe(second);
    home.append_to_transcript();
    assert!(second_lists.wait_for(2));
    assert_eq!(lists.len(), 3);

    handle.stop();
}

#[test]
fn a_home_without_claude_folders_starts_and_stops_cleanly() {
    let home = TempHome::empty();
    let feed = SessionFeed::new(home.paths(), None);
    let (ready, is_ready) = mpsc::channel();
    let handle = watch::spawn(
        feed.paths().clone(),
        FAST,
        || {},
        move |n| ready.send(n).unwrap(),
    )
    .unwrap();
    assert_eq!(is_ready.recv_timeout(Duration::from_secs(5)), Ok(0));
    handle.stop();
}

#[test]
fn the_slow_timer_picks_up_a_folder_created_later() {
    let home = TempHome::empty();
    let feed = SessionFeed::new(home.paths(), None);
    let ticking = Timing {
        tick: Duration::from_millis(50),
        ..FAST
    };
    let handle = watch::spawn_for(feed.clone(), ticking).unwrap();
    let (sub, lists) = recording_subscriber();
    feed.subscribe(sub);
    assert_eq!(lists.last(), Vec::new());

    std::fs::create_dir_all(home.paths().registry_dir).unwrap();
    let id = "00000000-0000-4000-8000-0000000000b2";
    home.add_live_entry(id);
    assert!(lists.wait_for(2));
    assert_eq!(lists.ids(), [id]);
    handle.stop();
}
