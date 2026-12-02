//! The open terminals of the window, keyed by a numeric id. Lives in Tauri state; the
//! invoke commands find a PTY here by the id the UI got from `terminal_open`.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use super::pty::{PtyError, PtyEvent, PtySession, Spawn, TermSize};

/// Every open PTY.
#[derive(Debug, Default)]
pub struct Terminals {
    next_id: AtomicU32,
    pub(super) open: Mutex<HashMap<u32, PtySession>>,
}

impl Terminals {
    /// Starts `spec` in a new PTY and returns its id.
    pub fn open(
        &self,
        spec: &Spawn,
        size: TermSize,
        sink: impl FnMut(PtyEvent) + Send + 'static,
    ) -> Result<u32, PtyError> {
        let session = PtySession::spawn(spec, size, sink)?;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        self.lock().insert(id, session);
        Ok(id)
    }

    pub fn write(&self, id: u32, data: &[u8]) -> Result<(), PtyError> {
        self.lock().get(&id).ok_or(PtyError::Closed)?.write(data)
    }

    pub fn resize(&self, id: u32, size: TermSize) -> Result<(), PtyError> {
        self.lock().get(&id).ok_or(PtyError::Closed)?.resize(size)
    }

    /// Closes one PTY. Closing an unknown or already closed id is not an error.
    pub fn close(&self, id: u32) {
        // Taken out first, so the lock is not held while the child stops.
        let session = self.lock().remove(&id);
        if let Some(session) = session {
            session.close();
        }
    }

    /// Closes every PTY; called when the app exits.
    pub fn close_all(&self) -> usize {
        let sessions: Vec<PtySession> = self.lock().drain().map(|(_, s)| s).collect();
        let count = sessions.len();
        sessions.into_iter().for_each(PtySession::close);
        count
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u32, PtySession>> {
        // A panic while holding the lock leaves the map itself intact.
        self.open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
