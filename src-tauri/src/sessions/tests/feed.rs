//! The feed on a temp home: a first list at once, later lists only when they changed, one
//! subscriber at a time; a seen turn sends its list at once; old hook records are removed,
//! and so are the labels of gone conversations once a snapshot has refreshed the index.

use pult_core::hooks::state::HookStatus;
use pult_core::sessions::{Labels, Paths, Session, SessionLiveness, Status};
use pult_core::testing::hook_record;
use pult_core::time::now_ms;

use super::super::SessionFeed;
use super::super::feed::should_send;
use crate::test_support::{TempHome, recording_subscriber};

fn session(id: &str) -> Session {
    Session {
        id: id.into(),
        title: "Example".into(),
        detail: None,
        project: "example".into(),
        cwd: None,
        branch: None,
        status: Status::Idle,
        since: 0,
        place: None,
        doing: None,
        error: None,
        subagents: 0,
        liveness: SessionLiveness::NotRunning,
        conflict: false,
        pids: Vec::new(),
        tmux_session: None,
        kind: None,
        archived: false,
        job: None,
    }
}

#[test]
fn only_a_different_list_is_sent() {
    let a = vec![session("a")];
    let b = vec![session("a"), session("b")];
    assert!(should_send(None, &a));
    assert!(should_send(None, &[]));
    assert!(!should_send(Some(&a), &a));
    assert!(should_send(Some(&a), &b));
    let mut renamed = a.clone();
    renamed[0].title = "Renamed".into();
    assert!(should_send(Some(&a), &renamed));
}

fn feed(home: &TempHome) -> SessionFeed {
    SessionFeed::new(Paths::from_home(home.path()), None)
}

#[test]
fn subscribe_sends_at_once_and_refresh_only_on_change() {
    let home = TempHome::with_fixtures();
    let feed = feed(&home);
    assert!(!feed.refresh(), "no subscriber yet");

    let (sub, lists) = recording_subscriber();
    let count = feed.subscribe(sub);
    assert_eq!(lists.len(), 1);
    assert_eq!(lists.last().len(), count);
    assert!(count > 0, "the fixtures hold transcripts");

    assert!(!feed.refresh(), "nothing changed");
    assert_eq!(lists.len(), 1);

    home.add_live_entry("00000000-0000-4000-8000-000000000007");
    assert!(feed.refresh());
    assert_eq!(lists.len(), 2);
    assert!(
        lists
            .ids()
            .contains(&"00000000-0000-4000-8000-000000000007".to_string())
    );
}

#[test]
fn a_new_subscriber_replaces_the_old_one_and_a_gone_one_is_dropped() {
    let home = TempHome::with_fixtures();
    let feed = feed(&home);
    let (first, first_lists) = recording_subscriber();
    feed.subscribe(first);
    let (second, second_lists) = recording_subscriber();
    feed.subscribe(second);
    assert_eq!(second_lists.len(), 1, "sent at once even though unchanged");

    home.append_to_transcript();
    assert!(feed.refresh());
    assert_eq!(first_lists.len(), 1);
    assert_eq!(second_lists.len(), 2);

    feed.subscribe(Box::new(|_| false));
    home.add_live_entry("00000000-0000-4000-8000-000000000008");
    assert!(!feed.refresh(), "the subscriber is gone");
    assert_eq!(second_lists.len(), 2);
}

#[test]
fn marking_a_done_turn_seen_sends_the_list_with_the_row_idle() {
    let home = TempHome::with_fixtures();
    let id = "00000000-0000-4000-8000-0000000000d1";
    home.add_live_entry(id);
    home.add_hook_state(&hook_record(id, HookStatus::Done, now_ms() - 1000));
    let feed = feed(&home);
    feed.mark_seen(id).unwrap();
    assert!(
        !feed.refresh(),
        "marked before any subscriber: nothing sent"
    );

    let other = "00000000-0000-4000-8000-0000000000d2";
    home.add_live_entry(other);
    home.add_hook_state(&hook_record(other, HookStatus::Done, now_ms() - 1000));
    let (sub, lists) = recording_subscriber();
    feed.subscribe(sub);
    assert_eq!(lists.status(other), Some(Status::Done));

    feed.mark_seen(other).unwrap();
    assert_eq!(lists.len(), 2, "the seen file is not watched: sent at once");
    assert_eq!(lists.status(other), Some(Status::Idle));

    // Already seen later than now: nothing changes, nothing is sent.
    home.set_seen(other, u64::MAX);
    feed.mark_seen(other).unwrap();
    assert_eq!(lists.len(), 2);
}

#[test]
fn cleanup_removes_old_hook_records_only() {
    let home = TempHome::empty();
    let feed = feed(&home);
    assert_eq!(feed.cleanup(), 0, "no state folder yet");

    let (old, fresh) = (
        "00000000-0000-4000-8000-0000000000e1",
        "00000000-0000-4000-8000-0000000000e2",
    );
    home.add_hook_state(&hook_record(old, HookStatus::Done, 1_000));
    home.add_hook_state(&hook_record(fresh, HookStatus::Done, now_ms()));
    assert_eq!(feed.cleanup(), 1);
    assert!(!home.hook_file(old).exists());
    assert!(home.hook_file(fresh).exists());
    assert_eq!(feed.cleanup(), 0);
}

#[test]
fn cleanup_drops_labels_of_gone_conversations_after_a_snapshot() {
    let home = TempHome::with_fixtures();
    let feed = feed(&home);
    let (kept, gone) = (
        "00000000-0000-4000-8000-0000000000e3",
        "00000000-0000-4000-8000-0000000000e4",
    );
    home.add_history(kept, &home.path().join("project"));
    let file = home.paths().labels_file;
    let mut labels = Labels::default();
    labels.rename(kept, "Kept");
    labels.set_archived(gone, true);
    labels.save(&file).unwrap();

    feed.cleanup();
    assert!(Labels::load(&file).is_archived(gone), "no snapshot yet");

    assert!(feed.session(kept).is_some());
    feed.cleanup();
    let after = Labels::load(&file);
    assert!(!after.is_archived(gone));
    assert_eq!(after.title(kept), Some("Kept"));
}

#[test]
fn session_finds_a_row_of_a_fresh_list() {
    let home = TempHome::with_fixtures();
    let feed = feed(&home);
    let id = "00000000-0000-4000-8000-0000000000f1";
    assert_eq!(feed.session(id), None);
    home.add_live_entry(id);
    assert_eq!(feed.session(id).map(|row| row.id), Some(id.to_string()));
    assert!(!feed.refresh(), "nothing is sent without a subscriber");
}
