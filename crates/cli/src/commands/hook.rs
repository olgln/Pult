//! `pult hook`: the handler Claude Code runs for every hook event of every session, with
//! the event's JSON on stdin. It updates the conversation's status record in
//! `<home>/.pult/state`. On a `SessionStart` whose conversation already runs in another
//! live `claude` process it also prints one line, `{"systemMessage": "<warning>"}`, which
//! Claude Code shows to the user (PLAN §5.4); for every other event it prints nothing. It
//! runs nothing but `ps` lookups and always exits 0, so it can never disturb a session.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use pult_core::hooks::second_copy;
use pult_core::hooks::state::{Env, store};
use pult_core::processes::ProcessTable;
use pult_core::sessions::Paths;

use crate::context::Context;

/// A longer input is not a hook event Pult knows; it is ignored.
pub const MAX_INPUT_BYTES: usize = 1024 * 1024;

/// Records the event on `input` and writes the second-copy warning, if any, to `out`;
/// whatever happens, with exit code 0 and nothing else on `out`.
pub fn run<P: ProcessTable>(
    ctx: &Context<P>,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> ExitCode {
    if let (Some(home), Some(event)) = (&ctx.home, read_event(input)) {
        let env = Env {
            now_ms: ctx.now_ms,
            pid: ctx.parent_pid,
            tmux_pane: ctx.tmux_pane.clone(),
        };
        // A failed write loses one status update; the next event writes the record again.
        let _ = store::record(&state_dir(home), &event, &env);
        let registry = Paths::from_home(home).registry_dir;
        if let Some(message) = second_copy::check(&registry, &event, ctx.parent_pid, &ctx.procs) {
            // A closed stdout only loses the warning; the hook still succeeds.
            let _ = writeln!(out, "{}", serde_json::json!({ "systemMessage": message }));
        }
    }
    ExitCode::SUCCESS
}

/// Where the status records live: `<home>/.pult/state`.
pub fn state_dir(home: &Path) -> PathBuf {
    home.join(".pult").join("state")
}

/// The whole input as text; `None` when it cannot be read, is not UTF-8 or is longer than
/// [`MAX_INPUT_BYTES`].
fn read_event(input: &mut dyn Read) -> Option<String> {
    let mut bytes = Vec::new();
    input
        .take(MAX_INPUT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX_INPUT_BYTES {
        return None;
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests;
