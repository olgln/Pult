//! Dispatch: a parsed [`Command`] goes to its handler in [`crate::commands`], which writes
//! to the given `out` and `err`. A new command is one variant and one arm here.

use std::io::{Read, Write};
use std::process::ExitCode;

use pult_core::processes::ProcessTable;

use crate::cli::{self, Command};
use crate::commands::{help, hook, hooks, list};
use crate::context::Context;

/// Runs the command line and returns the process exit code. Only `pult hook` reads `input`.
pub fn run<P: ProcessTable>(
    args: &[String],
    ctx: &Context<P>,
    input: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ExitCode {
    match cli::parse_args(args) {
        Ok(Command::Help) => cli::written(help::write_help(out)),
        Ok(Command::Version) => cli::written(help::write_version(out)),
        Ok(Command::List { json }) => list::run(ctx, json, out, err),
        Ok(Command::Hook) => hook::run(ctx, input),
        Ok(Command::Hooks(sub)) => hooks::run(ctx, &sub, out, err),
        Err(e) => cli::usage_error(&e, err),
    }
}

#[cfg(test)]
mod tests;
