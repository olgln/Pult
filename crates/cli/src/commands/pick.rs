//! `pult pick`: the session picker. One snapshot builds the list; the choice goes to
//! `pult_core`'s launcher, which checks again with fresh data before it starts anything
//! ("New session here" → a new conversation in the current folder, a session → open it),
//! and the result is connected to this terminal. Cancelling starts nothing and succeeds.
//!
//! [`run`] shows the picker on the terminal behind the given streams ([`Terminal`], driven
//! by [`Context::stty`]), or on the plain streams at [`FIXED_SIZE`] when the context has no
//! `stty` (tests); [`run_on`] takes any [`Screen`].

use std::io::{Read, Write};
use std::process::ExitCode;

use pult_core::processes::ProcessTable;
use pult_core::sessions::{Paths, Snapshotter};

use crate::connect;
use crate::context::Context;
use crate::picker::items::{Item, items};
use crate::picker::screen::{FIXED_SIZE, Screen, Streams};
use crate::picker::terminal::Terminal;

/// Follows the reason the picker could not be shown.
pub const USE_INSTEAD: &str = "Use 'pult list' and 'pult attach'.";

/// Runs the picker on the terminal behind `input` and `out`, or over them at
/// [`FIXED_SIZE`] when `ctx` has no `stty`.
pub fn run<P: ProcessTable>(
    ctx: &Context<P>,
    input: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ExitCode {
    match ctx.stty.as_deref() {
        Some(stty) => run_on(ctx, &mut Terminal { stty, input, out }, err),
        None => {
            let size = FIXED_SIZE;
            run_on(ctx, &mut Streams { input, out, size }, err)
        }
    }
}

/// Runs the picker on `screen`, then opens and connects what was chosen.
pub fn run_on<P: ProcessTable>(
    ctx: &Context<P>,
    screen: &mut dyn Screen,
    err: &mut dyn Write,
) -> ExitCode {
    let Some(home) = ctx.require_home(err) else {
        return ExitCode::FAILURE;
    };
    let Some(tmux) = ctx.require_tmux(err) else {
        return ExitCode::FAILURE;
    };
    let Some(cwd) = ctx.require_cwd(err) else {
        return ExitCode::FAILURE;
    };
    let mut snap = Snapshotter::new(Paths::from_home(home), Some(tmux.clone()));
    let rows = snap.snapshot(&ctx.procs);
    let choice = match screen.pick(items(&rows, cwd), ctx.now_ms) {
        Ok(choice) => choice,
        Err(e) => {
            let message = format!("Cannot show the picker: {e}. {USE_INSTEAD}");
            return connect::refuse(&message, err);
        }
    };
    let launcher = ctx.launcher(tmux);
    let opened = match choice {
        None => return ExitCode::SUCCESS,
        Some(Item::NewHere) => launcher.new_session(cwd, &[]),
        Some(Item::Session { id, .. }) => launcher.open(&id, &mut snap, &ctx.procs),
    };
    connect::connect(&opened, tmux, ctx.inside_tmux, err)
}

#[cfg(test)]
mod tests;
