//! Dispatch: a parsed [`Command`] goes to its handler in [`crate::commands`], which writes
//! to the given `out` and `err`. A new command is one variant and one arm here.

use std::io::Write;
use std::process::ExitCode;

use pult_core::processes::ProcessTable;

use crate::cli::{self, Command};
use crate::commands::{help, list};
use crate::context::Context;

/// Runs the command line and returns the process exit code.
pub fn run<P: ProcessTable>(
    args: &[String],
    ctx: &Context<P>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ExitCode {
    match cli::parse_args(args) {
        Ok(Command::Help) => cli::written(help::write_help(out)),
        Ok(Command::Version) => cli::written(help::write_version(out)),
        Ok(Command::List { json }) => list::run(ctx, json, out, err),
        Err(e) => cli::usage_error(&e, err),
    }
}

#[cfg(test)]
mod tests;
