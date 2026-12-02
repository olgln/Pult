//! `pult hooks status | install [--yes] | uninstall [--yes]`: Pult's entries in Claude
//! Code's `settings.json` and the handler binary they run.
//!
//! The settings file is the user's own configuration, so install and uninstall are dry runs
//! that show the exact change unless `--yes` is given; the edit itself (backup, atomic
//! write, refusing invalid JSON) is `pult_core::hooks::settings`.
//!
//! - [`status`]: what is installed now.
//! - [`change`]: install and uninstall, as a dry run or for real.
//! - [`binary`]: copying the running program to the handler's place.

mod binary;
mod change;
mod status;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use pult_core::hooks::settings::{self, FileError};
use pult_core::processes::ProcessTable;
use pult_core::time::Civil;

use crate::cli::{self, Hooks};
use crate::context::Context;

/// Runs a `pult hooks` sub-command and prints its text at once: exit 0 when done, 1 (with
/// `pult: <why>` on `err`) when it could not be done or the output could not be written.
pub fn run<P: ProcessTable>(
    ctx: &Context<P>,
    sub: &Hooks,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ExitCode {
    let result = match &ctx.home {
        None => Err(Failure("HOME is not set".to_string())),
        Some(home) => {
            let places = Places::in_home(home);
            match *sub {
                Hooks::Status => status::run(&places),
                Hooks::Change { action, yes: false } => change::dry_run(ctx, &places, action),
                Hooks::Change { action, yes: true } => change::apply(ctx, &places, action),
            }
        }
    };
    match result {
        Ok(text) => cli::written(out.write_all(text.as_bytes())),
        Err(Failure(message)) => {
            let _ = writeln!(err, "pult: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Why a sub-command failed, told to the user as `pult: <message>`.
#[derive(Debug)]
pub struct Failure(pub String);

impl From<FileError> for Failure {
    fn from(error: FileError) -> Self {
        Failure(error.to_string())
    }
}

/// What a sub-command returns: the text to print, or why it failed.
pub type Outcome = Result<String, Failure>;

/// The files the sub-commands deal with.
pub struct Places {
    /// Claude Code's settings: `<home>/.claude/settings.json`.
    pub settings: PathBuf,
    /// The handler the hooks run: `<home>/.pult/bin/pult`.
    pub binary: PathBuf,
}

impl Places {
    pub fn in_home(home: &Path) -> Self {
        Places {
            settings: settings::settings_path(home),
            binary: settings::handler_path(home),
        }
    }
}

/// The backup name stamp, local time `YYYYMMDD-HHMMSS`.
fn stamp<P: ProcessTable>(ctx: &Context<P>) -> String {
    let t = Civil::from_secs((ctx.now_ms / 1000) as i64 + (ctx.utc_offset)());
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

#[cfg(test)]
mod tests;
