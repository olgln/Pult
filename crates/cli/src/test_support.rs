//! Helpers for this crate's unit tests: a fake home with synthetic sessions, a context
//! around it, [`run_in`] and [`run_with`], which run a command line and capture its
//! output, and [`tree`], a snapshot of a folder to tell whether anything was written.
//! [`FakeTmux`] records the attach and switch calls a test has no terminal for, and
//! [`FakeStty`] stands in for `stty` behind the picker's terminal screen.

mod fake_stty;
mod fake_tmux;

pub use fake_stty::FakeStty;
pub use fake_tmux::{Call, FakeTmux};

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use pult_core::testing::{FakeProcesses, PrivateServer, TempDir, fixture, started_at};

use crate::context::Context;
use crate::run::run;

pub const JOB_ID: &str = "00000000-0000-4000-8000-000000004243";
pub const BASIC_ID: &str = "0b7e4a52-1c3d-4e8f-9a6b-2d5c7e9f1a30";

/// The clock of [`ctx`]: 2026-11-19 12:00:00 UTC.
pub const NOW_MS: u64 = 1_795_089_600_000;
/// The backup stamp at [`NOW_MS`] in [`ctx`]'s time zone (UTC).
pub const STAMP: &str = "20261119-120000";
/// The parent pid and tmux pane of [`ctx`].
pub const PARENT_PID: u32 = 4242;
pub const PANE: &str = "%7";

/// A fake home folder under the system temp folder, removed when dropped.
pub struct Home(TempDir);

impl Home {
    pub fn empty() -> Self {
        Home(TempDir::new("cli"))
    }

    /// One history file and one running background job with its job state (without one, a
    /// `bg` entry with no history file is a spare worker and gets no row).
    pub fn with_sessions() -> Self {
        let home = Home::empty();
        let project = home.path().join(".claude/projects/-home-dev-acme-api");
        fs::create_dir_all(&project).unwrap();
        let transcript = project.join(format!("{BASIC_ID}.jsonl"));
        fs::copy(fixture("transcripts/basic.jsonl"), transcript).unwrap();
        let registry = home.path().join(".claude/sessions");
        fs::create_dir_all(&registry).unwrap();
        fs::copy(fixture("registry/4243.json"), registry.join("4243.json")).unwrap();
        let job = home.path().join(".claude/jobs/a1b2c3d4");
        fs::create_dir_all(&job).unwrap();
        let state = format!(r#"{{"state":"working","sessionId":"{JOB_ID}"}}"#);
        fs::write(job.join("state.json"), state).unwrap();
        home
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }
}

/// Only the fixture's background job (pid 4243) is running.
fn job_running() -> FakeProcesses {
    FakeProcesses::new([(4243, started_at("Thu Nov  2 07:05:09 2023"))])
}

/// A context around `home`, at [`NOW_MS`] in UTC, with no known program (`exe`), no tmux,
/// no current folder, no `claude` and no `stty` (the picker runs over plain streams),
/// outside tmux.
pub fn ctx(home: Option<&Path>) -> Context<FakeProcesses> {
    Context {
        home: home.map(Path::to_path_buf),
        tmux: None,
        procs: job_running(),
        now_ms: NOW_MS,
        utc_offset: || 0,
        parent_pid: Some(PARENT_PID),
        tmux_pane: Some(PANE.to_string()),
        exe: None,
        cwd: None,
        inside_tmux: false,
        claude: None,
        stty: None,
    }
}

/// [`ctx`] around `home` whose tmux is `fake` in front of the private `server`.
pub fn tmux_ctx(home: &Path, server: &PrivateServer, fake: &FakeTmux) -> Context<FakeProcesses> {
    Context {
        tmux: Some(fake.tmux_on(server)),
        ..ctx(Some(home))
    }
}

pub fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Runs `list` with `home` as the home folder: exit code, stdout, stderr.
pub fn run_in(home: Option<&Path>, list: &[&str]) -> (ExitCode, String, String) {
    run_with(&ctx(home), list, &mut io::empty())
}

/// Runs `list` in `ctx` with `input` as stdin: exit code, stdout, stderr.
pub fn run_with(
    ctx: &Context<FakeProcesses>,
    list: &[&str],
    input: &mut dyn Read,
) -> (ExitCode, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args(list), ctx, input, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// Every folder (as `None`) and file (with its bytes) under `dir`, by relative path.
pub fn tree(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut found = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(next) = todo.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            let rel = path.strip_prefix(dir).unwrap().to_path_buf();
            if path.is_dir() {
                found.insert(rel, None);
                todo.push(path);
            } else {
                found.insert(rel, Some(fs::read(&path).unwrap()));
            }
        }
    }
    found
}

/// Runs `list` without a home folder.
pub fn run_captured(list: &[&str]) -> (ExitCode, String, String) {
    run_in(None, list)
}

/// A writer (and reader) that always fails, like a closed pipe.
pub struct Broken;

impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }
}

impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
