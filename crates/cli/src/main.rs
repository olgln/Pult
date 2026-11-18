//! The `pult` command.
//!
//! `pult list` prints every Claude Code session, one line each, or as JSON with `--json`.
//! It reads Claude Code's folders and writes only Pult's index cache.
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
use std::process::ExitCode;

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
    };
    run::run(
        &args,
        &ctx,
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    )
}
