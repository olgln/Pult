//! The `pult` command.
//!
//! `pult list` prints every Claude Code session, one line each, or as JSON with `--json`.
//! It reads Claude Code's folders and writes only Pult's index cache. `pult hook` is the
//! handler Claude Code's hooks run; `pult hooks` registers it in Claude Code's settings.
//!
//! Layout: [`cli`] turns the arguments into a [`cli::Command`], [`run`] hands it to its
//! handler in [`commands`], [`output`] formats list rows, and [`context`] holds what the
//! handlers need from the outside world. This file only reads the real environment.

mod cli;
mod commands;
mod context;
mod output;
mod run;
#[cfg(test)]
mod test_support;

use std::io;
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use pult_core::log;
use pult_core::processes::SystemProcesses;
use pult_core::tmux::{self, Tmux};

use crate::context::Context;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ctx = Context {
        home: std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .map(PathBuf::from),
        tmux: tmux::locate(std::env::var_os("PATH").as_deref()).map(Tmux::new),
        procs: SystemProcesses,
        now_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64),
        utc_offset: local_offset,
        parent_pid: Some(std::os::unix::process::parent_id()),
        tmux_pane: std::env::var("TMUX_PANE").ok().filter(|p| !p.is_empty()),
        exe: std::env::current_exe().ok(),
    };
    run::run(
        &args,
        &ctx,
        &mut io::stdin().lock(),
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    )
}

/// The local offset east of UTC from `/bin/date +%z`, as `pult_core::log` asks it; 0 when
/// that fails.
fn local_offset() -> i64 {
    Command::new("/bin/date")
        .arg("+%z")
        .output()
        .ok()
        .and_then(|out| log::parse_offset(&String::from_utf8_lossy(&out.stdout)))
        .unwrap_or(0)
}
