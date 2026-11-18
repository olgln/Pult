//! `pult list [--json]`: builds the session snapshot and prints it as text rows or JSON.

use std::io::{self, Write};
use std::process::ExitCode;

use pult_core::processes::ProcessTable;
use pult_core::sessions::{Paths, Session, Snapshotter};

use crate::cli;
use crate::context::Context;
use crate::output;

/// Prints every session; fails when `$HOME` is not set or the output cannot be written.
pub fn run<P: ProcessTable>(
    ctx: &Context<P>,
    json: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ExitCode {
    let Some(home) = &ctx.home else {
        let _ = writeln!(err, "pult: HOME is not set");
        return ExitCode::FAILURE;
    };
    let mut snap = Snapshotter::new(Paths::from_home(home), ctx.tmux.clone());
    cli::written(write_list(&snap.snapshot(&ctx.procs), json, out))
}

fn write_list(sessions: &[Session], json: bool, out: &mut dyn Write) -> io::Result<()> {
    if json {
        serde_json::to_writer(&mut *out, sessions)?;
        writeln!(out)
    } else {
        sessions
            .iter()
            .try_for_each(|s| writeln!(out, "{}", output::list_line(s)))
    }
}

#[cfg(test)]
mod tests;
