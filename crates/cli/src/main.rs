//! The `pult` command.
//!
//! `pult list` prints every Claude Code session, one line each, or as JSON with `--json`.
//! It reads Claude Code's folders and writes only Pult's index cache. `pult hook` is the
//! handler Claude Code's hooks run; `pult hooks` registers it in Claude Code's settings.
//! `pult attach <target>` and `pult new` open a session through `pult_core::launch`, with
//! the app's safety steps, and connect this terminal to it. `pult pick` (or `pult` alone)
//! chooses the session (or a new one here) from a list drawn by [`picker`] on this
//! terminal, then opens it the same way.
//!
//! Layout: [`cli`] turns the arguments into a [`cli::Command`], [`run`] hands it to its
//! handler in [`commands`], [`output`] formats list rows, [`connect`] attaches the terminal
//! to an opened session, and [`context`] holds what the handlers need from the outside
//! world. This file only reads the real environment.

mod cli;
mod commands;
mod connect;
mod context;
mod output;
mod picker;
mod run;
#[cfg(test)]
mod test_support;

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use pult_core::launch::locate_claude;
use pult_core::log;
use pult_core::processes::SystemProcesses;
use pult_core::time;
use pult_core::tmux::{self, Tmux};

use crate::context::Context;
use crate::picker::terminal::STTY;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path_var = std::env::var_os("PATH");
    let home = std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from);
    let ctx = Context {
        claude: home
            .as_deref()
            .and_then(|home| locate_claude(path_var.as_deref(), home)),
        home,
        tmux: tmux::locate(path_var.as_deref()).map(Tmux::new),
        procs: SystemProcesses,
        now_ms: time::now_ms(),
        utc_offset: log::local_offset,
        parent_pid: Some(std::os::unix::process::parent_id()),
        tmux_pane: std::env::var("TMUX_PANE").ok().filter(|p| !p.is_empty()),
        exe: std::env::current_exe().ok(),
        cwd: std::env::current_dir().ok(),
        inside_tmux: std::env::var_os("TMUX").is_some_and(|t| !t.is_empty()),
        stty: Some(PathBuf::from(STTY)),
    };
    run::run(
        &args,
        &ctx,
        &mut io::stdin().lock(),
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    )
}
