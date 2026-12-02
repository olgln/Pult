//! The output side of a PTY: blocking reads of the master, and the coalescing that merges
//! chunks arriving close together before they go to the sink.

use std::io::{ErrorKind, Read};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// How output chunks are merged before they go to the sink: a chunk is held while more
/// arrive within `gap` of each other, for at most `max_delay` or `max_bytes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Coalesce {
    pub gap: Duration,
    pub max_delay: Duration,
    pub max_bytes: usize,
}

/// A typed key's echo waits at most 2 ms; a fast stream goes out in batches of up to 8 ms
/// or 256 KiB, so the webview gets a few large messages instead of thousands of small ones.
pub const COALESCE: Coalesce = Coalesce {
    gap: Duration::from_millis(2),
    max_delay: Duration::from_millis(8),
    max_bytes: 256 * 1024,
};

/// Receives chunks until the channel closes and passes them to `emit` in merged batches.
pub fn forward(chunks: &Receiver<Vec<u8>>, policy: Coalesce, mut emit: impl FnMut(Vec<u8>)) {
    while let Ok(mut batch) = chunks.recv() {
        let deadline = Instant::now() + policy.max_delay;
        while batch.len() < policy.max_bytes {
            // A zero wait at the deadline returns `Timeout` at once.
            let left = deadline.saturating_duration_since(Instant::now());
            match chunks.recv_timeout(policy.gap.min(left)) {
                Ok(more) => batch.extend_from_slice(&more),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
            }
        }
        emit(batch);
    }
}

/// Reads until end of output and sends each chunk on.
pub fn read_all(mut reader: Box<dyn Read + Send>, chunks: &Sender<Vec<u8>>) {
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if chunks.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            // macOS reports the end of a PTY as EIO.
            Err(_) => break,
        }
    }
}
