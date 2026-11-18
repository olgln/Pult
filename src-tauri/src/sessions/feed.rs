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

use pult_core::launch::{Launcher, Opened};
use pult_core::processes::SystemProcesses;
use pult_core::sessions::{Paths, Session, Snapshotter};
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

    /// Opens conversation `id` with `launcher` (see `pult_core::launch`), checking it
    /// against the live process table.
    pub fn open(&self, launcher: &Launcher, id: &str) -> Opened {
        let mut inner = self.lock();
        launcher.open(id, inner.snapshotter(&self.paths), &SystemProcesses)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
