//! PTY lifecycle: runs an argument vector in a pseudo-terminal, streams its output to a
//! sink in coalesced chunks, and offers write, resize and close. No window needed, so it is
//! tested with plain commands.
//!
//! Three threads per PTY: a reader (blocking reads), a forwarder (merges chunks that arrive
//! close together, then calls the sink; `reader`) and a writer (input is queued, so a slow
//! child never blocks the caller; `writer`). `command` turns a [`Spawn`] into the program to
//! run, `size` checks a [`TermSize`], `error` is [`PtyError`].

mod command;
mod error;
mod reader;
mod size;
mod writer;

use std::fs::File;
use std::io::Read;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use portable_pty::{Child, MasterPty, native_pty_system};

pub use command::Spawn;
pub use error::PtyError;
pub use size::TermSize;

use reader::{COALESCE, forward, read_all};
use writer::{master_writer, write_all};

/// How long `close` waits for the output stream to end after the child is gone.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(2);

/// What the sink receives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtyEvent {
    /// Output bytes, as they came (not necessarily whole UTF-8 characters).
    Data(Vec<u8>),
    /// The output ended: the child exited or the PTY was closed. Always the last event.
    Exit,
}

fn thread(name: &str, body: impl FnOnce() + Send + 'static) -> Result<(), PtyError> {
    std::thread::Builder::new()
        .name(name.to_string())
        .spawn(body)
        .map(drop)
        .map_err(|e| PtyError::Spawn(e.to_string()))
}

/// Starts the reader, the forwarder (which ends the output with [`PtyEvent::Exit`] and then
/// reports `finished`) and the writer of one PTY, in that order.
fn start_threads(
    reader: Box<dyn Read + Send>,
    writer: File,
    input: Receiver<Vec<u8>>,
    finished: Sender<()>,
    mut sink: impl FnMut(PtyEvent) + Send + 'static,
) -> Result<(), PtyError> {
    let (chunk_tx, chunk_rx) = mpsc::channel();
    thread("pty-reader", move || read_all(reader, &chunk_tx))
        .and_then(|()| {
            thread("pty-forwarder", move || {
                forward(&chunk_rx, COALESCE, |batch| sink(PtyEvent::Data(batch)));
                sink(PtyEvent::Exit);
                let _ = finished.send(());
            })
        })
        .and_then(|()| thread("pty-writer", move || write_all(writer, &input)))
}

/// A running command in a PTY.
pub struct PtySession {
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    input: Option<Sender<Vec<u8>>>,
    finished: Receiver<()>,
    closed: bool,
}

impl std::fmt::Debug for PtySession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PtySession")
            .field("pid", &self.pid())
            .field("closed", &self.closed)
            .finish()
    }
}

impl PtySession {
    /// Starts `spec` in a new PTY of `size`. Output goes to `sink` from a background
    /// thread; the last event is always [`PtyEvent::Exit`].
    pub fn spawn(
        spec: &Spawn,
        size: TermSize,
        sink: impl FnMut(PtyEvent) + Send + 'static,
    ) -> Result<Self, PtyError> {
        let cmd = spec.command()?;
        let pair = native_pty_system()
            .openpty(size.pty_size())
            .map_err(|e| PtyError::Open(e.to_string()))?;
        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| PtyError::Open(e.to_string()))?;
        let writer = master_writer(&*pair.master)?;
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| PtyError::Spawn(e.to_string()))?;
        // Only the child keeps the terminal side open, so its exit ends the output.
        drop(pair.slave);

        let (input_tx, input_rx) = mpsc::channel();
        let (finished_tx, finished_rx) = mpsc::channel();
        let session = PtySession {
            master: pair.master,
            child,
            input: Some(input_tx),
            finished: finished_rx,
            closed: false,
        };
        let started = start_threads(reader, writer, input_rx, finished_tx, sink);
        // On failure, dropping `session` stops the child again.
        started.map(|()| session)
    }

    /// The child's process id.
    pub fn pid(&self) -> Option<u32> {
        self.child.process_id()
    }

    /// Queues input for the child; never blocks.
    pub fn write(&self, data: &[u8]) -> Result<(), PtyError> {
        let input = self.input.as_ref().ok_or(PtyError::Closed)?;
        input.send(data.to_vec()).map_err(|_| PtyError::Closed)
    }

    /// Tells the child the new size (it gets `SIGWINCH`).
    pub fn resize(&self, size: TermSize) -> Result<(), PtyError> {
        if self.closed {
            return Err(PtyError::Closed);
        }
        self.master
            .resize(size.pty_size())
            .map_err(|e| PtyError::Resize(e.to_string()))
    }

    /// Stops the child and waits (briefly) for its output to end. For `tmux attach` this
    /// only detaches the client: the tmux session keeps running.
    pub fn close(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.input = None;
        // Signal only our own child, and only while it is not reaped yet (a reaped pid
        // could already belong to another process).
        if matches!(self.child.try_wait(), Ok(None)) {
            // SIGHUP, then SIGKILL after a short grace period.
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
        let _ = self.finished.recv_timeout(DRAIN_TIMEOUT);
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests;
