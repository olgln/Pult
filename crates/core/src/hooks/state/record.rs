//! The record kept for one conversation and its status.
//!
//! Records are read back by Pult, possibly written by an older or newer version, so reading
//! is lenient: every field but `session_id` and `status` has a default, and unknown fields
//! are ignored.

use serde::{Deserialize, Serialize};

/// What a conversation is doing, as far as its hooks tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HookStatus {
    /// Claude is working on a prompt.
    Working,
    /// Claude waits for the user: a permission prompt or a question.
    NeedsYou,
    /// Claude finished its turn.
    Done,
    /// The conversation started and nothing was asked yet.
    Idle,
    /// The turn ended with an API error.
    Error,
}

/// The status record of one conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookState {
    pub session_id: String,
    /// The last event applied, e.g. `Stop`.
    #[serde(default)]
    pub event: String,
    pub status: HookStatus,
    /// Milliseconds since the Unix epoch when `status` last changed.
    #[serde(default)]
    pub status_since: u64,
    /// Milliseconds since the Unix epoch of the last applied event.
    #[serde(default)]
    pub ts: u64,
    /// The tool being used or asked about.
    #[serde(default)]
    pub tool: Option<String>,
    /// A short description of the tool call (see [`detail`](super::detail)).
    #[serde(default)]
    pub detail: Option<String>,
    /// The error of a failed turn.
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub cwd: Option<String>,
    /// The parent pid of the handler; informational only, never used to kill anything.
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub tmux_pane: Option<String>,
    /// Subagents running now.
    #[serde(default)]
    pub subagents: u32,
    /// Whether `SessionEnd` was the last word.
    #[serde(default)]
    pub ended: bool,
}

impl HookState {
    /// Reads a stored record; `None` when it is not one.
    pub fn from_json(json: &str) -> Option<HookState> {
        serde_json::from_str(json).ok()
    }

    /// The record as one line of JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a HookState always serializes")
    }
}
