//! The input side of a PTY: a writer thread fed from a queue, writing to our own duplicate
//! of the master fd.
//!
//! Input goes through our own duplicate of the master fd, never portable-pty's writer:
//! dropping that writer types a newline and Ctrl-D into the terminal, which a `tmux attach`
//! client would pass on to the session.

use std::fs::File;
use std::io::Write;
use std::os::fd::BorrowedFd;
use std::sync::mpsc::Receiver;

use portable_pty::MasterPty;

use super::PtyError;

/// Writes queued input until the queue closes or the PTY stops accepting it.
pub fn write_all(mut writer: File, input: &Receiver<Vec<u8>>) {
    for data in input {
        if writer.write_all(&data).is_err() {
            break;
        }
    }
}

/// A writable duplicate of the master fd; dropping it only closes it.
pub fn master_writer(master: &dyn MasterPty) -> Result<File, PtyError> {
    let fd = master
        .as_raw_fd()
        .ok_or_else(|| PtyError::Open("the PTY has no file descriptor".into()))?;
    // SAFETY: `fd` is owned by `master`, which is alive for the whole call; it is only
    // borrowed here to duplicate it.
    let owned = unsafe { BorrowedFd::borrow_raw(fd) }
        .try_clone_to_owned()
        .map_err(|e| PtyError::Open(e.to_string()))?;
    Ok(File::from(owned))
}
