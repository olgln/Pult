//! The live session list: one [`Snapshotter`] (created on first use, so the index cache is
//! not read on the main thread) and the window's current subscriber, in Tauri state.
//!
//! [`SessionFeed::subscribe`] sends a fresh list at once and keeps the subscriber; a later
//! subscriber (a reloaded webview) replaces it. [`SessionFeed::refresh`], called by the
//! watcher, sends only a list that differs from the last one sent. Both take the snapshot
//! and send it under one lock, so lists reach the window in the order they were taken.
//!
//! [`SessionFeed::open`] runs an open request with the same [`Snapshotter`] under the same
//! lock, so there is one index, and two open requests never run their checks at once.

use std::sync::{Arc, Mutex, PoisonError};

use pult_core::launcher::{Launcher, Opened};
use pult_core::model::Session;
use pult_core::registry::SystemProcesses;
use pult_core::snapshot::{Paths, Snapshotter};
use pult_core::tmux::Tmux;

/// Receives a list; returns false once it can no longer deliver (the window is gone).
pub type Subscriber = Box<dyn FnMut(&[Session]) -> bool + Send>;

/// Whether `new` must be sent, given the last list sent (`None`: nothing sent yet).
pub fn should_send(last: Option<&[Session]>, new: &[Session]) -> bool {
    last != Some(new)
}

/// Shared by the `watch_sessions` command and the watch thread.
#[derive(Clone)]
pub struct SessionFeed {
    paths: Paths,
    inner: Arc<Mutex<Inner>>,
}

struct Inner {
    tmux: Option<Tmux>,
    snapshotter: Option<Snapshotter>,
    subscriber: Option<Subscriber>,
    last_sent: Option<Vec<Session>>,
}

impl Inner {
    fn snapshotter(&mut self, paths: &Paths) -> &mut Snapshotter {
        let tmux = &self.tmux;
        self.snapshotter
            .get_or_insert_with(|| Snapshotter::new(paths.clone(), tmux.clone()))
    }

    fn snapshot(&mut self, paths: &Paths) -> Vec<Session> {
        self.snapshotter(paths).snapshot(&SystemProcesses)
    }

    /// Sends `list` to the subscriber and remembers it; drops a subscriber that is gone.
    fn send(&mut self, list: Vec<Session>) -> bool {
        if self
            .subscriber
            .as_mut()
            .is_some_and(|deliver| deliver(&list))
        {
            self.last_sent = Some(list);
            true
        } else {
            pult_core::log::log("sessions: the subscriber is gone");
            self.subscriber = None;
            self.last_sent = None;
            false
        }
    }
}

impl SessionFeed {
    /// `tmux` is `None` when tmux is not installed. Nothing is read until the first use.
    pub fn new(paths: Paths, tmux: Option<Tmux>) -> Self {
        SessionFeed {
            paths,
            inner: Arc::new(Mutex::new(Inner {
                tmux,
                snapshotter: None,
                subscriber: None,
                last_sent: None,
            })),
        }
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    /// Sends a fresh list to `subscriber` at once and makes it the subscriber; returns how
    /// many sessions were sent.
    pub fn subscribe(&self, subscriber: Subscriber) -> usize {
        let mut inner = self.lock();
        let list = inner.snapshot(&self.paths);
        let count = list.len();
        inner.subscriber = Some(subscriber);
        inner.send(list);
        count
    }

    /// Takes a snapshot and sends it if it differs from the last list sent. Without a
    /// subscriber nothing is read. Returns whether a list was sent.
    pub fn refresh(&self) -> bool {
        let mut inner = self.lock();
        if inner.subscriber.is_none() {
            return false;
        }
        let list = inner.snapshot(&self.paths);
        should_send(inner.last_sent.as_deref(), &list) && inner.send(list)
    }

    /// Opens conversation `id` with `launcher` (see `pult_core::launcher`), checking it
    /// against the live process table.
    pub fn open(&self, launcher: &Launcher, id: &str) -> Opened {
        let mut inner = self.lock();
        launcher.open(id, inner.snapshotter(&self.paths), &SystemProcesses)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempHome, recording_subscriber};
    use pult_core::model::Status;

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
            liveness: pult_core::model::SessionLiveness::NotRunning,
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
}
