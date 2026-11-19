//! The warning `pult hook` gives when a conversation starts in a second `claude` process
//! (PLAN §5.4).
//!
//! On `SessionStart`, Claude Code's registry is searched for another live process running
//! the same conversation. The hook's own `claude` is excluded by its parent chain: the hook
//! runs as a child of the `claude` that fired it, possibly through a shell in between.
//! Liveness must be exactly [`Liveness::Alive`]; an entry that cannot be checked never
//! warns, and neither does a hook whose parent is unknown (it could be warning about
//! itself).

use std::path::Path;

use super::state::HookInput;
use crate::processes::{Liveness, ProcessTable, RegistryEntry, ancestors, is_alive, read_dir};
use crate::tmux::OWNED_PREFIX;

/// The event that starts or resumes a conversation in a process.
const SESSION_START: &str = "SessionStart";

/// Another live process that already runs the conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecondCopy {
    pub pid: u32,
    /// The tmux session it runs in, when the registry says.
    pub tmux_session: Option<String>,
}

/// The live entry, other than the pids in `own`, that runs conversation `session_id`. One in
/// tmux is preferred, since the user can attach to it; otherwise the first in registry order.
pub fn find(
    entries: &[RegistryEntry],
    session_id: &str,
    own: &[u32],
    procs: &impl ProcessTable,
) -> Option<SecondCopy> {
    let mut candidates: Vec<&RegistryEntry> = entries
        .iter()
        .filter(|e| e.session_id.as_deref() == Some(session_id) && !own.contains(&e.pid))
        .collect();
    candidates.sort_by_key(|e| e.tmux.is_none());
    candidates
        .into_iter()
        .find(|e| is_alive(e, procs) == Liveness::Alive)
        .map(|e| SecondCopy {
            pid: e.pid,
            tmux_session: e.tmux.as_ref().map(|t| t.session.clone()),
        })
}

/// One line telling the user where the conversation already runs and how to get there.
pub fn message(copy: &SecondCopy) -> String {
    let pid = copy.pid;
    match copy.tmux_session.as_deref() {
        Some(name) => {
            let go = match owned_number(name) {
                Some(n) => format!("pult attach {n}"),
                None => format!("tmux attach -t {name}"),
            };
            format!(
                "This session is already open in tmux session {name} (pid {pid}). \
                 Exit this copy and run: {go}"
            )
        }
        None => format!(
            "This session is already open in another terminal (pid {pid}). \
             Exit this copy and continue there."
        ),
    }
}

/// The `n` of an owned-style name `pult-<n>`.
fn owned_number(name: &str) -> Option<u64> {
    let digits = name.strip_prefix(OWNED_PREFIX)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The whole check for one hook event: the warning when `event_json` is a `SessionStart`
/// whose conversation already runs in another live process, else `None`. `sessions_dir` is
/// Claude Code's registry folder, `hook_parent` the hook process's parent pid. The registry
/// is read only for a `SessionStart` with a known parent.
pub fn check(
    sessions_dir: &Path,
    event_json: &str,
    hook_parent: Option<u32>,
    procs: &impl ProcessTable,
) -> Option<String> {
    let input = HookInput::parse(event_json)?;
    if input.event != SESSION_START {
        return None;
    }
    let own = ancestors(procs, hook_parent?);
    let entries = read_dir(sessions_dir);
    find(&entries, &input.session_id, &own, procs).map(|copy| message(&copy))
}

#[cfg(test)]
mod tests;
