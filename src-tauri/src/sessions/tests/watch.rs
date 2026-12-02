//! The watcher end to end on a temporary home: real file events (FSEvents on macOS), the
//! debounce, the session feed and a recording subscriber; hook records, job states, the
//! state folder appearing later and the cleanup at the start. No tmux, never the real home.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use pult_core::hooks::state::HookStatus;
use pult_core::sessions::{JobState, Status};
use pult_core::testing::hook_record;
use pult_core::time::now_ms;

use super::super::SessionFeed;
use super::super::watch::{Timing, WatchHandle, spawn_watch, watch_feed};
use crate::test_support::{Lists, TempHome, recording_subscriber, wait_until};

/// Short delays; no tick during a test.
const FAST: Timing = Timing {
    quiet: Duration::from_millis(30),
    max_delay: Duration::from_millis(300),
    tick: Duration::from_secs(60),
};

/// Starts the watcher on `feed`, counting refreshes; returns once it is set up, checking
/// that `folders` folders are watched.
fn start(feed: &SessionFeed, folders: usize) -> (WatchHandle, Arc<AtomicUsize>) {
    let refreshes = Arc::new(AtomicUsize::new(0));
    let (count, f) = (refreshes.clone(), feed.clone());
    let (ready, is_ready) = mpsc::channel();
    let handle = spawn_watch(
        feed.paths().clone(),
        FAST,
        move || {
            f.refresh();
            count.fetch_add(1, Ordering::SeqCst);
        },
        move |n| ready.send(n).unwrap(),
        || {},
    )
    .expect("watch thread");
    assert_eq!(is_ready.recv_timeout(Duration::from_secs(5)), Ok(folders));
    (handle, refreshes)
}

#[test]
fn file_changes_reach_the_subscriber_once_and_noise_does_not() {
    let home = TempHome::with_fixtures();
    let feed = SessionFeed::new(home.paths(), None);
    let (handle, refreshes) = start(&feed, 2);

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
    let handle = spawn_watch(
        feed.paths().clone(),
        FAST,
        || {},
        move |n| ready.send(n).unwrap(),
        || {},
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
    let handle = watch_feed(feed.clone(), ticking).unwrap();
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

#[test]
fn a_hook_record_reaches_the_subscriber() {
    let home = TempHome::with_fixtures();
    let id = "00000000-0000-4000-8000-0000000000c2";
    home.add_live_entry(id);
    std::fs::create_dir_all(home.paths().state_dir).unwrap();
    let feed = SessionFeed::new(home.paths(), None);
    let (handle, _) = start(&feed, 3);
    let (sub, lists) = recording_subscriber();
    feed.subscribe(sub);
    assert_eq!(lists.status(id), Some(Status::Idle));

    home.add_hook_state(&hook_record(id, HookStatus::Working, now_ms()));
    assert!(wait_until(|| lists.status(id) == Some(Status::Working)));
    home.add_hook_state(&hook_record(id, HookStatus::Done, now_ms()));
    assert!(wait_until(|| lists.status(id) == Some(Status::Done)));
    handle.stop();
}

#[test]
fn the_slow_timer_picks_up_the_state_folder_at_the_first_hook() {
    let home = TempHome::with_fixtures();
    let id = "00000000-0000-4000-8000-0000000000c3";
    home.add_live_entry(id);
    let feed = SessionFeed::new(home.paths(), None);
    let ticking = Timing {
        tick: Duration::from_millis(50),
        ..FAST
    };
    let handle = watch_feed(feed.clone(), ticking).unwrap();
    let (sub, lists) = recording_subscriber();
    feed.subscribe(sub);
    assert_eq!(lists.status(id), Some(Status::Idle));

    // The first hook creates the folder and its first record together.
    home.add_hook_state(&hook_record(id, HookStatus::Done, now_ms()));
    assert!(wait_until(|| lists.status(id) == Some(Status::Done)));
    home.add_hook_state(&hook_record(id, HookStatus::Working, now_ms()));
    assert!(wait_until(|| lists.status(id) == Some(Status::Working)));
    handle.stop();
}

#[test]
fn a_job_state_reaches_the_subscriber() {
    let home = TempHome::with_fixtures();
    let id = "00000000-0000-4000-8000-0000000000d1";
    home.add_live_entry(id);
    let job =
        |state: &str| serde_json::json!({"state": state, "detail": "nightly", "sessionId": id});
    home.add_job("d1d1d1d1", &job("working"));
    let feed = SessionFeed::new(home.paths(), None);
    let (handle, _) = start(&feed, 3);
    let (sub, lists) = recording_subscriber();
    feed.subscribe(sub);
    let state = |lists: &Lists| lists.row(id).and_then(|r| r.job).map(|j| j.state);
    assert_eq!(state(&lists), Some(JobState::Working));

    home.add_job("d1d1d1d1", &job("blocked"));
    assert!(wait_until(|| state(&lists) == Some(JobState::Blocked)));
    assert_eq!(
        lists.status(id),
        Some(Status::Idle),
        "a job never changes the status"
    );
    handle.stop();
}

#[test]
fn the_watch_removes_old_hook_records_when_it_starts() {
    let home = TempHome::empty();
    let id = "00000000-0000-4000-8000-0000000000c4";
    home.add_hook_state(&hook_record(id, HookStatus::Done, 1_000));
    let feed = SessionFeed::new(home.paths(), None);
    let handle = watch_feed(feed, FAST).unwrap();
    assert!(wait_until(|| !home.hook_file(id).exists()));
    handle.stop();
}
