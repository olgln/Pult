//! `pult new [-- <claude flags>...]`: a new conversation in the current folder, started by
//! `pult_core`'s launcher in a new Pult tmux session and connected to this terminal. Flags
//! that would resume an existing conversation are refused there.

use std::io::Write;
use std::process::ExitCode;

use pult_core::processes::ProcessTable;

use crate::connect;
use crate::context::Context;

/// Starts a new conversation with `extra` flags and connects to it.
pub fn run<P: ProcessTable>(ctx: &Context<P>, extra: &[String], err: &mut dyn Write) -> ExitCode {
    if ctx.require_home(err).is_none() {
        return ExitCode::FAILURE;
    }
    let Some(tmux) = ctx.require_tmux(err) else {
        return ExitCode::FAILURE;
    };
    let Some(cwd) = ctx.require_cwd(err) else {
        return ExitCode::FAILURE;
    };
    let opened = ctx.launcher(tmux).new_session(cwd, extra);
    connect::connect(&opened, tmux, ctx.inside_tmux, err)
}

#[cfg(test)]
mod tests;
