//! The open terminals of the window, keyed by a numeric id. Lives in Tauri state; the
//! invoke commands find a PTY here by the id the UI got from `terminal_open`.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::pty::{PtyError, PtyEvent, PtySession, Spawn, TermSize};

/// Every open PTY.
#[derive(Debug, Default)]
pub struct Terminals {
    next_id: AtomicU32,
    open: Mutex<HashMap<u32, PtySession>>,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::Recorder;

    fn cat() -> Spawn {
        Spawn {
            argv: vec!["/bin/cat".into()],
            ..Spawn::default()
        }
    }

    fn size() -> TermSize {
        TermSize::new(80, 24).unwrap()
    }

    #[test]
    fn ids_are_distinct_and_route_input() {
        let terminals = Terminals::default();
        let (a, b) = (Recorder::default(), Recorder::default());
        let ida = terminals.open(&cat(), size(), a.sink()).unwrap();
        let idb = terminals.open(&cat(), size(), b.sink()).unwrap();
        assert_ne!(ida, idb);
        assert_eq!(terminals.len(), 2);
        terminals.write(idb, b"to-b\n").unwrap();
        assert!(b.wait_for(|r| r.text().contains("to-b")));
        assert!(!a.text().contains("to-b"));
        terminals
            .resize(ida, TermSize::new(100, 30).unwrap())
            .unwrap();
        terminals.close(ida);
        assert!(a.exited());
        assert_eq!(terminals.len(), 1);
        assert_eq!(terminals.close_all(), 1);
        assert!(b.exited());
        assert_eq!(terminals.len(), 0);
    }

    #[test]
    fn unknown_ids_are_closed() {
        let terminals = Terminals::default();
        assert_eq!(terminals.write(42, b"x"), Err(PtyError::Closed));
        assert_eq!(terminals.resize(42, size()), Err(PtyError::Closed));
        terminals.close(42);
        assert_eq!(terminals.close_all(), 0);
    }

    #[test]
    fn a_failed_open_registers_nothing() {
        let terminals = Terminals::default();
        let rec = Recorder::default();
        assert_eq!(
            terminals.open(&Spawn::default(), size(), rec.sink()),
            Err(PtyError::EmptyCommand)
        );
        assert_eq!(terminals.len(), 0);
    }

    #[test]
    fn a_poisoned_lock_still_works() {
        let terminals = std::sync::Arc::new(Terminals::default());
        let t = terminals.clone();
        let _ = std::thread::spawn(move || {
            let _guard = t.open.lock().unwrap();
            panic!("poison the lock");
        })
        .join();
        assert!(terminals.open.is_poisoned());
        assert_eq!(terminals.len(), 0);
    }
}
