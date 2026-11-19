//! The JSON object Claude Code passes to a hook handler on stdin, cut down to what Pult uses.
//!
//! Parsing is lenient: unknown fields are ignored, and an optional field that is missing,
//! empty or of an unexpected type reads as `None`. Prompts, messages, the last assistant
//! message, tool results and the transcript path are never read into this type.

use serde_json::{Map, Value};

/// The longest session id accepted; it becomes a file name later.
const MAX_SESSION_ID_CHARS: usize = 128;

/// One hook event as Claude Code reported it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HookInput {
    /// The conversation; only ASCII letters, digits, `-` and `_` (see [`HookInput::parse`]).
    pub session_id: String,
    /// `hook_event_name`, e.g. `PreToolUse`.
    pub event: String,
    pub cwd: Option<String>,
    pub tool_name: Option<String>,
    /// The tool's arguments; only ever passed to [`detail`](super::detail), never stored.
    pub tool_input: Option<Value>,
    pub notification_type: Option<String>,
    /// `StopFailure`'s error type, e.g. `rate_limit`.
    pub error: Option<String>,
    pub error_details: Option<String>,
    /// Present when a subagent, not the main conversation, triggered the event.
    pub agent_id: Option<String>,
    /// `SessionStart`'s source: `startup`, `resume`, `clear` or `compact`.
    pub source: Option<String>,
    /// `SessionEnd`'s reason.
    pub reason: Option<String>,
}

impl HookInput {
    /// Parses the handler's stdin. `None` when it is not a JSON object, or when
    /// `session_id` or `hook_event_name` is missing, empty or not a string, or when the
    /// session id is not safe as a file name.
    pub fn parse(json: &str) -> Option<HookInput> {
        let mut map: Map<String, Value> = serde_json::from_str(json).ok()?;
        let tool_input = map.remove("tool_input").filter(|v| !v.is_null());
        let text = |key: &str| {
            map.get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        let session_id = text("session_id").filter(|id| is_safe_session_id(id))?;
        let event = text("hook_event_name")?;
        Some(HookInput {
            session_id,
            event,
            cwd: text("cwd"),
            tool_name: text("tool_name"),
            tool_input,
            notification_type: text("notification_type"),
            error: text("error"),
            error_details: text("error_details"),
            agent_id: text("agent_id"),
            source: text("source"),
            reason: text("reason"),
        })
    }
}

/// Whether `id` is 1 to 128 ASCII letters, digits, `-` or `_`: nothing that could leave a
/// folder (`/`, `..`) or confuse a file name.
pub(super) fn is_safe_session_id(id: &str) -> bool {
    (1..=MAX_SESSION_ID_CHARS).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
