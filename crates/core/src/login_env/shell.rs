//! Running the user's shell as an interactive login shell, with a time limit.
//!
//! Its output goes to a private temp file rather than a pipe, so a background process an rc
//! file leaves behind cannot keep the read open, and no reader thread is needed (the app
//! calls this before it starts any thread). On timeout the shell is killed through its own
//! child handle, never by name.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{LoginEnv, SCRIPT, parse};

/// How often the shell is checked for having finished.
const POLL: Duration = Duration::from_millis(10);

/// Why the login shell gave no environment.
#[derive(Debug)]
pub enum Failure {
    /// The output file could not be made or read, or the shell could not be started.
    Io(io::Error),
    /// The shell did not finish in time and was killed.
    TimedOut(Duration),
    /// The shell finished with an error.
    Exited(ExitStatus),
    /// The shell finished but printed no marked line.
    NoMarker,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Io(e) => write!(f, "could not run it: {e}"),
            Failure::TimedOut(limit) => write!(f, "no answer within {} ms", limit.as_millis()),
            Failure::Exited(status) => write!(f, "it failed ({status})"),
            Failure::NoMarker => write!(f, "its output had no environment line"),
        }
    }
}

/// Runs `[shell, -l, -i, -c, SCRIPT]` with no input and stderr discarded, waits up to
/// `timeout`, and parses what it printed.
pub fn read(shell: &Path, timeout: Duration) -> Result<LoginEnv, Failure> {
    let out = OutFile::create().map_err(Failure::Io)?;
    let mut child = Command::new(shell)
        .args(["-l", "-i", "-c", SCRIPT])
        .stdin(Stdio::null())
        .stdout(out.file.try_clone().map_err(Failure::Io)?)
        .stderr(Stdio::null())
        .spawn()
        .map_err(Failure::Io)?;
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(POLL),
            Ok(None) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failure::TimedOut(timeout));
            }
        }
    };
    if !status.success() {
        return Err(Failure::Exited(status));
    }
    let text = fs::read(&out.path).map_err(Failure::Io)?;
    parse(&String::from_utf8_lossy(&text)).ok_or(Failure::NoMarker)
}

/// A new file only this user may read, in the temp folder; removed on drop.
struct OutFile {
    path: PathBuf,
    file: File,
}

impl OutFile {
    fn create() -> io::Result<Self> {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let name = format!("pult-login-env-{}-{nanos}-{n}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        Ok(OutFile { path, file })
    }
}

impl Drop for OutFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
