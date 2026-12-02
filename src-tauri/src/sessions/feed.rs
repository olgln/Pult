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
//!
//! [`SessionFeed::session`] finds one row in a fresh list (for "Open in VS Code").
//! [`SessionFeed::remove_job`] runs "Remove" on a row of a fresh list under the same lock and
//! sends the changed list at once.
//!
//! [`SessionFeed::mark_seen`] notes that the user looked at a finished turn and, as the seen
//! file is not watched, sends the changed list itself; [`SessionFeed::rename`] and
//! [`SessionFeed::set_archived`] do the same for Pult's own labels file.
//! [`SessionFeed::cleanup`] removes old hook records and the labels of gone conversations.
//! All of them run under the same lock, so the seen and labels files have one writer at a
//! time.

use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use pult_core::launch::{Launcher, NOT_LISTED, Opened};
use pult_core::processes::SystemProcesses;
use pult_core::sessions::{Paths, Session, Snapshotter};
use pult_core::time::now_ms;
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

    /// Takes a snapshot and sends it if it differs from the last list sent. Without a
    /// subscriber nothing is read. Returns whether a list was sent.
    fn refresh(&mut self, paths: &Paths) -> bool {
        if self.subscriber.is_none() {
            return false;
        }
        let list = self.snapshot(paths);
        should_send(self.last_sent.as_deref(), &list) && self.send(list)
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
        self.lock().refresh(&self.paths)
    }

    /// Notes that the user has seen conversation `id` now (a finished turn shows as idle)
    /// and, when that changed the seen file, sends the changed list at once.
    pub fn mark_seen(&self, id: &str) -> io::Result<()> {
        let mut inner = self.lock();
        if inner.snapshotter(&self.paths).mark_seen(id, now_ms())? {
            inner.refresh(&self.paths);
        }
        Ok(())
    }

    /// Gives conversation `id` the user's own title (`Snapshotter::rename`; a blank one
    /// restores the automatic title) and sends the list at once if it changed.
    pub fn rename(&self, id: &str, title: &str) -> io::Result<()> {
        self.edit(|snapshotter| snapshotter.rename(id, title))
    }

    /// Archives conversation `id`, or restores it (`Snapshotter::set_archived`), and sends
    /// the list at once if it changed.
    pub fn set_archived(&self, id: &str, archived: bool) -> io::Result<()> {
        self.edit(|snapshotter| snapshotter.set_archived(id, archived))
    }

    /// Runs `change` on the snapshotter under the lock; on success sends the list if it
    /// differs from the last one sent (the labels file is not watched).
    fn edit(&self, change: impl FnOnce(&Snapshotter) -> io::Result<()>) -> io::Result<()> {
        let mut inner = self.lock();
        change(inner.snapshotter(&self.paths))?;
        inner.refresh(&self.paths);
        Ok(())
    }

    /// Removes old hook records and, once a snapshot has refreshed the index, the labels of
    /// gone conversations (see `Snapshotter::cleanup`, which logs those); logs and returns
    /// how many records were removed.
    pub fn cleanup(&self) -> usize {
        let removed = self.lock().snapshotter(&self.paths).cleanup(now_ms());
        if removed > 0 {
            pult_core::log::log(format!("sessions: {removed} old hook record(s) removed"));
        }
        removed
    }

    /// Row `id` of a fresh list (taken under the lock, not sent), or `None` when the list
    /// has no such session.
    pub fn session(&self, id: &str) -> Option<Session> {
        let list = self.lock().snapshot(&self.paths);
        list.into_iter().find(|session| session.id == id)
    }

    /// Opens conversation `id` with `launcher` (see `pult_core::launch`), checking it
    /// against the live process table.
    pub fn open(&self, launcher: &Launcher, id: &str) -> Opened {
        let mut inner = self.lock();
        launcher.open(id, inner.snapshotter(&self.paths), &SystemProcesses)
    }

    /// "Remove" on conversation `id` (see `Launcher::remove`): checked against a fresh list
    /// under the lock; afterwards the list is sent at once if it changed. `Err` with a
    /// message for the user when the row is gone, may not be removed or `claude rm` failed.
    pub fn remove_job(&self, launcher: &Launcher, id: &str) -> Result<String, String> {
        let mut inner = self.lock();
        let list = inner.snapshot(&self.paths);
        let row = list.iter().find(|session| session.id == id);
        let result = row.map_or(Err(NOT_LISTED.to_string()), |row| launcher.remove(row));
        inner.refresh(&self.paths);
        result
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
