//! `pult attach <target>`: a Pult session number (`3` for `pult-3`) or a session id (or a
//! unique prefix of one). Opened by `pult_core`'s launcher with the app's safety steps, then
//! connected to this terminal.

use std::io::Write;
use std::process::ExitCode;

use pult_core::launch::AttachTarget;
use pult_core::processes::ProcessTable;
use pult_core::sessions::{Paths, Snapshotter};

use crate::connect;
use crate::context::Context;

/// Opens what `word` names and connects to it; fails when it cannot be opened.
pub fn run<P: ProcessTable>(ctx: &Context<P>, word: &str, err: &mut dyn Write) -> ExitCode {
    let target = match AttachTarget::parse(word) {
        Ok(target) => target,
        Err(why) => return connect::refuse(&why.to_string(), err),
    };
    let Some(home) = ctx.require_home(err) else {
        return ExitCode::FAILURE;
    };
    let Some(tmux) = ctx.require_tmux(err) else {
        return ExitCode::FAILURE;
    };
    let mut snap = Snapshotter::new(Paths::from_home(home), Some(tmux.clone()));
    let opened = ctx
        .launcher(tmux)
        .open_target(&target, &mut snap, &ctx.procs);
    connect::connect(&opened, tmux, ctx.inside_tmux, err)
}

#[cfg(test)]
mod tests;
