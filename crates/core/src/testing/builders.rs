//! Small builders for test values: a session name, a registry entry as Claude Code writes it.

use serde_json::{Value, json};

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
