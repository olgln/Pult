//! Small builders for test values: a session name, a registry entry as Claude Code writes it,
//! a hook record as `pult hook` writes it, a row of the session list.

use serde_json::{Value, json};

use crate::hooks::state::{HookState, HookStatus};
use crate::sessions::{Session, SessionLiveness, Status};
use crate::tmux::SessionName;

/// A tmux session name that must be valid. Panics when it is not.
pub fn session_name(text: &str) -> SessionName {
    SessionName::new(text).expect("a valid tmux session name")
}

/// The JSON of a registry entry (`sessions/<pid>.json`): process `pid` runs conversation
/// `id`, interactive and idle. Tests add the fields they need (`procStart`, `tmux`, …).
pub fn registry_entry(pid: u32, id: &str) -> Value {
    json!({
        "pid": pid,
        "sessionId": id,
        "kind": "interactive",
        "status": "idle",
    })
}

/// A hook record for conversation `id` with `status` since `at_ms`, its last event also at
/// `at_ms`; no tool, no error, no subagents, not ended. Tests set the fields they need.
pub fn hook_record(id: &str, status: HookStatus, at_ms: u64) -> HookState {
    HookState {
        session_id: id.to_string(),
        event: String::new(),
        status,
        status_since: at_ms,
        ts: at_ms,
        tool: None,
        detail: None,
        error: None,
        cwd: None,
        pid: None,
        tmux_pane: None,
        subagents: 0,
        ended: false,
    }
}

/// A row of the session list for conversation `id`, titled `id`, in no known folder, not
/// running, last active at 0, not archived, no job. Tests set the fields they need with `..session_row(id)`.
pub fn session_row(id: &str) -> Session {
    Session {
        id: id.to_string(),
        title: id.to_string(),
        detail: None,
        project: "project".to_string(),
        cwd: None,
        branch: None,
        status: Status::NotRunning,
        since: 0,
        place: None,
        doing: None,
        error: None,
        subagents: 0,
        liveness: SessionLiveness::NotRunning,
        conflict: false,
        pids: vec![],
        tmux_session: None,
        kind: None,
        archived: false,
        job: None,
    }
}
