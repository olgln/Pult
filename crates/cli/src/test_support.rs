//! Helpers for this crate's unit tests: a fake home with synthetic sessions, a context
//! around it, and [`run_in`], which runs a command line and captures its output.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use pult_core::testing::{FakeProcesses, TempDir, fixture, started_at};

use crate::context::Context;
use crate::run::run;

pub const JOB_ID: &str = "00000000-0000-4000-8000-000000004243";
pub const BASIC_ID: &str = "0b7e4a52-1c3d-4e8f-9a6b-2d5c7e9f1a30";

/// A fake home folder under the system temp folder, removed when dropped.
pub struct Home(TempDir);

impl Home {
    pub fn empty() -> Self {
        Home(TempDir::new("cli"))
    }

    /// One history file and one running background job.
    pub fn with_sessions() -> Self {
        let home = Home::empty();
        let project = home.path().join(".claude/projects/-home-dev-acme-api");
        fs::create_dir_all(&project).unwrap();
        let transcript = project.join(format!("{BASIC_ID}.jsonl"));
        fs::copy(fixture("transcripts/basic.jsonl"), transcript).unwrap();
        let registry = home.path().join(".claude/sessions");
        fs::create_dir_all(&registry).unwrap();
        fs::copy(fixture("registry/4243.json"), registry.join("4243.json")).unwrap();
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

pub fn ctx(home: Option<&Path>) -> Context<FakeProcesses> {
    Context {
        home: home.map(Path::to_path_buf),
        tmux: None,
        procs: job_running(),
    }
}

pub fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// Runs `list` with `home` as the home folder: exit code, stdout, stderr.
pub fn run_in(home: Option<&Path>, list: &[&str]) -> (ExitCode, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args(list), &ctx(home), &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// Runs `list` without a home folder.
pub fn run_captured(list: &[&str]) -> (ExitCode, String, String) {
    run_in(None, list)
}

/// A writer that always fails, like a closed pipe.
pub struct Broken;

impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
