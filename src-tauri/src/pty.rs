//! PTY lifecycle: runs an argument vector in a pseudo-terminal, streams its output to a
//! sink in coalesced chunks, and offers write, resize and close. No window needed, so it is
//! tested with plain commands.
//!
//! Three threads per PTY: a reader (blocking reads), a forwarder (merges chunks that arrive
//! close together, then calls the sink) and a writer (input is queued, so a slow child never
//! blocks the caller).
//!
//! Input goes through our own duplicate of the master fd, never portable-pty's writer:
//! dropping that writer types a newline and Ctrl-D into the terminal, which a `tmux attach`
//! client would pass on to the session.

use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::BorrowedFd;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

/// The largest terminal accepted, in either direction.
pub const MAX_CELLS: u16 = 2000;

/// How long `close` waits for the output stream to end after the child is gone.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(2);

/// What went wrong with a PTY.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtyError {
    EmptyCommand,
    InvalidSize {
        cols: u16,
        rows: u16,
    },
    Open(String),
    Spawn(String),
    Resize(String),
    /// The PTY was closed or its child has exited.
    Closed,
}

impl std::fmt::Display for PtyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PtyError::EmptyCommand => write!(f, "no command to run"),
            PtyError::InvalidSize { cols, rows } => {
                write!(f, "invalid terminal size {cols}x{rows}")
            }
            PtyError::Open(e) => write!(f, "could not open a PTY: {e}"),
            PtyError::Spawn(e) => write!(f, "could not start the command: {e}"),
            PtyError::Resize(e) => write!(f, "could not resize the PTY: {e}"),
            PtyError::Closed => write!(f, "the terminal is closed"),
        }
    }
}

impl std::error::Error for PtyError {}

/// A terminal size in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermSize {
    cols: u16,
    rows: u16,
}

impl TermSize {
    /// Both sides must be between 1 and [`MAX_CELLS`].
    pub fn new(cols: u16, rows: u16) -> Result<Self, PtyError> {
        let ok = |n: u16| (1..=MAX_CELLS).contains(&n);
        if ok(cols) && ok(rows) {
            Ok(TermSize { cols, rows })
        } else {
            Err(PtyError::InvalidSize { cols, rows })
        }
    }

    fn pty_size(self) -> PtySize {
        PtySize {
            rows: self.rows,
            cols: self.cols,
            pixel_width: 0,
            pixel_height: 0,
        }
    }
}

/// What to run in the PTY.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spawn {
    /// Program first, then its arguments. Never a shell string.
    pub argv: Vec<String>,
    pub cwd: Option<PathBuf>,
    /// Set on top of the app's environment.
    pub env: Vec<(String, String)>,
    /// Removed from the app's environment.
    pub env_remove: Vec<String>,
}

/// What the sink receives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtyEvent {
    /// Output bytes, as they came (not necessarily whole UTF-8 characters).
    Data(Vec<u8>),
    /// The output ended: the child exited or the PTY was closed. Always the last event.
    Exit,
}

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
fn read_all(mut reader: Box<dyn Read + Send>, chunks: &Sender<Vec<u8>>) {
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

/// Writes queued input until the queue closes or the PTY stops accepting it.
fn write_all(mut writer: File, input: &Receiver<Vec<u8>>) {
    for data in input {
        if writer.write_all(&data).is_err() {
            break;
        }
    }
}

/// A writable duplicate of the master fd; dropping it only closes it.
fn master_writer(master: &dyn MasterPty) -> Result<File, PtyError> {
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

fn thread(name: &str, body: impl FnOnce() + Send + 'static) -> Result<(), PtyError> {
    std::thread::Builder::new()
        .name(name.to_string())
        .spawn(body)
        .map(drop)
        .map_err(|e| PtyError::Spawn(e.to_string()))
}

fn command(spec: &Spawn) -> Result<CommandBuilder, PtyError> {
    let (program, args) = spec.argv.split_first().ok_or(PtyError::EmptyCommand)?;
    let mut cmd = CommandBuilder::new(program);
    cmd.args(args);
    if let Some(cwd) = &spec.cwd {
        cmd.cwd(cwd);
    }
    for (key, value) in &spec.env {
        cmd.env(key, value);
    }
    for key in &spec.env_remove {
        cmd.env_remove(key);
    }
    Ok(cmd)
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
        mut sink: impl FnMut(PtyEvent) + Send + 'static,
    ) -> Result<Self, PtyError> {
        let cmd = command(spec)?;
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

        let (chunk_tx, chunk_rx) = mpsc::channel();
        let (input_tx, input_rx) = mpsc::channel();
        let (finished_tx, finished_rx) = mpsc::channel();
        let session = PtySession {
            master: pair.master,
            child,
            input: Some(input_tx),
            finished: finished_rx,
            closed: false,
        };
        let started = thread("pty-reader", move || read_all(reader, &chunk_tx))
            .and_then(|()| {
                thread("pty-forwarder", move || {
                    forward(&chunk_rx, COALESCE, |batch| sink(PtyEvent::Data(batch)));
                    sink(PtyEvent::Exit);
                    let _ = finished_tx.send(());
                })
            })
            .and_then(|()| thread("pty-writer", move || write_all(writer, &input_rx)));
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
mod tests {
    use super::*;
    use crate::test_support::Recorder;

    fn argv(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| w.to_string()).collect()
    }

    fn spec(words: &[&str]) -> Spawn {
        Spawn {
            argv: argv(words),
            ..Spawn::default()
        }
    }

    fn size(cols: u16, rows: u16) -> TermSize {
        TermSize::new(cols, rows).unwrap()
    }

    #[test]
    fn sizes_are_validated() {
        assert_eq!((size(80, 24).cols, size(80, 24).rows), (80, 24));
        assert!(TermSize::new(MAX_CELLS, MAX_CELLS).is_ok());
        for (cols, rows) in [(0, 24), (80, 0), (MAX_CELLS + 1, 24), (80, MAX_CELLS + 1)] {
            assert_eq!(
                TermSize::new(cols, rows),
                Err(PtyError::InvalidSize { cols, rows })
            );
        }
    }

    #[test]
    fn errors_explain_themselves() {
        let cases = [
            (PtyError::EmptyCommand, "no command to run"),
            (
                PtyError::InvalidSize { cols: 0, rows: 1 },
                "invalid terminal size 0x1",
            ),
            (PtyError::Open("x".into()), "could not open a PTY: x"),
            (
                PtyError::Spawn("x".into()),
                "could not start the command: x",
            ),
            (PtyError::Resize("x".into()), "could not resize the PTY: x"),
            (PtyError::Closed, "the terminal is closed"),
        ];
        for (error, text) in cases {
            assert_eq!(error.to_string(), text);
        }
    }

    #[test]
    fn streams_output_and_ends_with_exit() {
        let rec = Recorder::default();
        let pty = PtySession::spawn(&spec(&["/bin/echo", "hello pty"]), size(80, 24), rec.sink())
            .unwrap();
        assert!(pty.pid().is_some());
        assert!(rec.wait_for(Recorder::exited));
        assert!(rec.text().contains("hello pty"), "{:?}", rec.text());
        // Writing after the child is gone is accepted or refused, never a hang.
        let _ = pty.write(b"late");
        pty.close();
    }

    #[test]
    fn input_reaches_the_child() {
        let rec = Recorder::default();
        let pty = PtySession::spawn(&spec(&["/bin/cat"]), size(80, 24), rec.sink()).unwrap();
        pty.write("ping привет\n".as_bytes()).unwrap();
        assert!(rec.wait_for(|r| r.text().matches("ping привет").count() >= 2));
        pty.close();
        assert!(rec.exited());
    }

    #[test]
    fn resize_reaches_the_child() {
        let rec = Recorder::default();
        let script = "read x; stty size";
        let pty =
            PtySession::spawn(&spec(&["/bin/sh", "-c", script]), size(80, 24), rec.sink()).unwrap();
        pty.resize(size(132, 41)).unwrap();
        pty.write(b"\n").unwrap();
        assert!(rec.wait_for(|r| r.text().contains("41 132")));
        assert!(rec.wait_for(Recorder::exited));
        pty.close();
    }

    #[test]
    fn cwd_and_environment_are_applied() {
        let rec = Recorder::default();
        let dir = std::env::temp_dir().canonicalize().unwrap();
        let spawn = Spawn {
            argv: argv(&["/bin/sh", "-c", "echo \"[$PULT_T|${HOME-unset}|$(pwd)]\""]),
            cwd: Some(dir.clone()),
            env: vec![("PULT_T".into(), "set".into())],
            env_remove: vec!["HOME".into()],
        };
        let pty = PtySession::spawn(&spawn, size(200, 24), rec.sink()).unwrap();
        assert!(rec.wait_for(Recorder::exited));
        let expected = format!("[set|unset|{}]", dir.display());
        assert!(rec.text().contains(&expected), "{:?}", rec.text());
        pty.close();
    }

    #[test]
    fn close_stops_a_long_running_child() {
        let rec = Recorder::default();
        let pty =
            PtySession::spawn(&spec(&["/bin/sleep", "600"]), size(80, 24), rec.sink()).unwrap();
        let pid = pty.pid().unwrap();
        pty.close();
        assert!(rec.exited());
        let alive = std::process::Command::new("/bin/kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(!alive.success(), "pid {pid} still alive");
    }

    #[test]
    fn drop_closes_and_a_closed_pty_refuses_work() {
        let rec = Recorder::default();
        let mut pty =
            PtySession::spawn(&spec(&["/bin/sleep", "600"]), size(80, 24), rec.sink()).unwrap();
        assert!(format!("{pty:?}").contains("closed: false"));
        pty.shutdown();
        assert_eq!(pty.write(b"x"), Err(PtyError::Closed));
        assert_eq!(pty.resize(size(10, 10)), Err(PtyError::Closed));
        pty.shutdown();
        drop(pty);
        assert!(rec.exited());

        let rec = Recorder::default();
        let pty =
            PtySession::spawn(&spec(&["/bin/sleep", "600"]), size(80, 24), rec.sink()).unwrap();
        drop(pty);
        assert!(rec.exited());
    }

    #[test]
    fn spawn_failures_are_reported() {
        let rec = Recorder::default();
        assert_eq!(
            PtySession::spawn(&Spawn::default(), size(80, 24), rec.sink()).unwrap_err(),
            PtyError::EmptyCommand
        );
        assert!(matches!(
            PtySession::spawn(&spec(&["/nonexistent/program"]), size(80, 24), rec.sink()),
            Err(PtyError::Spawn(_))
        ));
    }

    #[test]
    fn forward_merges_close_chunks() {
        let (tx, rx) = mpsc::channel();
        for chunk in [b"ab".to_vec(), b"cd".to_vec(), b"ef".to_vec()] {
            tx.send(chunk).unwrap();
        }
        drop(tx);
        let mut batches = Vec::new();
        forward(&rx, COALESCE, |b| batches.push(b));
        assert_eq!(batches, [b"abcdef".to_vec()]);
    }

    #[test]
    fn forward_splits_at_the_size_limit_and_after_a_gap() {
        let policy = Coalesce {
            gap: Duration::from_millis(5),
            max_delay: Duration::from_secs(1),
            max_bytes: 4,
        };
        let (tx, rx) = mpsc::channel();
        let feeder = std::thread::spawn(move || {
            for chunk in [b"abc".to_vec(), b"de".to_vec(), b"f".to_vec()] {
                tx.send(chunk).unwrap();
            }
            std::thread::sleep(Duration::from_millis(60));
            tx.send(b"g".to_vec()).unwrap();
        });
        let mut batches = Vec::new();
        forward(&rx, policy, |b| batches.push(b));
        feeder.join().unwrap();
        // "abc"+"de" reaches 4 bytes; "f" waits alone until the gap; "g" comes later.
        assert_eq!(batches, [b"abcde".to_vec(), b"f".to_vec(), b"g".to_vec()]);
    }

    #[test]
    fn forward_stops_waiting_at_the_deadline() {
        let policy = Coalesce {
            gap: Duration::from_millis(50),
            max_delay: Duration::from_millis(20),
            max_bytes: 1024,
        };
        let (tx, rx) = mpsc::channel();
        let feeder = std::thread::spawn(move || {
            // Keeps sending faster than the gap, longer than the deadline.
            for _ in 0..10 {
                tx.send(b"x".to_vec()).unwrap();
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        let mut batches = Vec::new();
        forward(&rx, policy, |b| batches.push(b));
        feeder.join().unwrap();
        assert!(batches.len() >= 2, "{batches:?}");
        assert_eq!(batches.concat(), vec![b'x'; 10]);
    }

    /// A reader that is interrupted once, then fails.
    struct Flaky(u8);

    impl Read for Flaky {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.0 += 1;
            match self.0 {
                1 => Err(ErrorKind::Interrupted.into()),
                2 => {
                    buf[0] = b'z';
                    Ok(1)
                }
                _ => Err(ErrorKind::Other.into()),
            }
        }
    }

    #[test]
    fn read_all_retries_interrupts_and_stops_on_errors() {
        let (tx, rx) = mpsc::channel();
        read_all(Box::new(Flaky(0)), &tx);
        assert_eq!(rx.try_recv(), Ok(b"z".to_vec()));
        // A closed channel stops the reader too.
        drop(rx);
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        drop(rx);
        read_all(Box::new(&b"data"[..]), &tx);
    }

    #[test]
    fn write_all_stops_when_the_pty_refuses() {
        let (tx, rx) = mpsc::channel();
        tx.send(b"x".to_vec()).unwrap();
        drop(tx);
        // A read-only file refuses writes.
        let file = File::open("/dev/null").unwrap();
        write_all(file, &rx);
    }
}
