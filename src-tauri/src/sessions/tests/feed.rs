//! The feed on a temp home: a first list at once, later lists only when they changed, one
//! subscriber at a time.

use pult_core::sessions::{Paths, Session, SessionLiveness, Status};

use super::super::SessionFeed;
use super::super::feed::should_send;
use crate::test_support::{TempHome, recording_subscriber};

fn session(id: &str) -> Session {
    Session {
        id: id.into(),
        title: "Example".into(),
        project: "example".into(),
        cwd: None,
        branch: None,
        status: Status::Idle,
        since: 0,
        place: None,
        doing: None,
        error: None,
        liveness: SessionLiveness::NotRunning,
        conflict: false,
        pids: Vec::new(),
        tmux_session: None,
        kind: None,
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
