//! How one hook event changes a conversation's record.
//!
//! Pure: the previous record, the event and the handler's surroundings go in, the new
//! record (or "nothing changes") comes out. Hook handlers run as separate processes, so an
//! event may land a few milliseconds after the one that followed it; [`LATE_EVENT_MS`]
//! guards against a late tool event undoing "needs you", "done" or "error".

use super::detail::{clip, detail};
use super::input::HookInput;
use super::record::{HookState, HookStatus};
use crate::hooks::HookEvent;

/// For this long after the status became "needs you", "done" or "error", a tool event that
/// would contradict it is taken as late and dropped.
pub(super) const LATE_EVENT_MS: u64 = 2000;

/// The longest error text, in characters.
const MAX_ERROR_CHARS: usize = 200;

/// What the handler knows besides the event itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    /// Milliseconds since the Unix epoch.
    pub now_ms: u64,
    /// The handler's parent pid.
    pub pid: Option<u32>,
    /// `$TMUX_PANE`, e.g. `%7`.
    pub tmux_pane: Option<String>,
}

/// The record after `input`, or `None` when the event changes nothing and should not be
/// written. A `previous` record of another conversation is ignored.
pub fn apply(previous: Option<&HookState>, input: &HookInput, env: &Env) -> Option<HookState> {
    use HookStatus::*;
    let event = HookEvent::parse(&input.event)?;
    let prev = previous.filter(|p| p.session_id == input.session_id);
    let mut next = prev.cloned().unwrap_or_else(|| fresh(&input.session_id));
    match event {
        HookEvent::SessionStart => {
            let compact = input.source.as_deref() == Some("compact") && prev.is_some();
            if !compact {
                set(&mut next, Idle, None);
                next.subagents = 0;
            }
        }
        HookEvent::UserPromptSubmit => set(&mut next, Working, None),
        HookEvent::PreToolUse | HookEvent::PostToolUse | HookEvent::PostToolUseFailure => {
            if input.agent_id.is_some() || is_late(prev, event, env.now_ms) {
                return None;
            }
            let activity = match event {
                HookEvent::PreToolUse => Some(requested(input)),
                _ => None,
            };
            set(&mut next, Working, activity);
        }
        HookEvent::PermissionRequest => set(&mut next, NeedsYou, Some(requested(input))),
        // `agent_needs_input` / `agent_completed` are about another (background) session,
        // sent to every open session that watches the agents list; they change nothing here
        // (that session's own job state says it needs input).
        HookEvent::Notification => match input.notification_type.as_deref() {
            Some("permission_prompt" | "elicitation_dialog" | "elicitation_url_dialog") => {
                keep_activity(&mut next, NeedsYou)
            }
            Some("elicitation_complete" | "elicitation_response")
                if prev.is_some_and(|p| p.status == NeedsYou) =>
            {
                keep_activity(&mut next, Working)
            }
            _ => return None,
        },
        HookEvent::Stop => set(&mut next, Done, None),
        HookEvent::StopFailure => {
            set(&mut next, Error, None);
            next.error = Some(failure_text(input));
        }
        HookEvent::SubagentStart | HookEvent::SubagentStop => {
            if prev.is_none() {
                next.status = Working;
            }
            next.subagents = match event {
                HookEvent::SubagentStart => next.subagents.saturating_add(1),
                _ => next.subagents.saturating_sub(1),
            };
        }
        HookEvent::SessionEnd => {
            next.subagents = 0;
            next.tool = None;
            next.detail = None;
        }
    }
    next.event = input.event.clone();
    next.ts = env.now_ms;
    next.ended = event == HookEvent::SessionEnd;
    next.cwd = input.cwd.clone().or(next.cwd);
    next.pid = env.pid.or(next.pid);
    next.tmux_pane = env.tmux_pane.clone().or(next.tmux_pane);
    if prev.is_none_or(|p| p.status != next.status) {
        next.status_since = env.now_ms;
    }
    Some(next)
}

/// The record of a conversation Pult has not heard of: idle, nothing running.
fn fresh(session_id: &str) -> HookState {
    HookState {
        session_id: session_id.to_string(),
        event: String::new(),
        status: HookStatus::Idle,
        status_since: 0,
        ts: 0,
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

/// A tool and its detail.
type Activity = (Option<String>, Option<String>);

/// Sets the status and the tool with its detail (`None` clears both); clears the error.
fn set(next: &mut HookState, status: HookStatus, activity: Option<Activity>) {
    next.status = status;
    (next.tool, next.detail) = activity.unwrap_or_default();
    next.error = None;
}

/// Sets the status, keeping the tool and its detail; clears the error.
fn keep_activity(next: &mut HookState, status: HookStatus) {
    next.status = status;
    next.error = None;
}

/// The tool named in the event and its detail.
fn requested(input: &HookInput) -> Activity {
    let tool = input.tool_name.clone();
    let detail = tool
        .as_deref()
        .and_then(|name| detail(name, input.tool_input.as_ref()));
    (tool, detail)
}

/// Whether a tool event contradicts a status set less than [`LATE_EVENT_MS`] ago.
fn is_late(prev: Option<&HookState>, event: HookEvent, now_ms: u64) -> bool {
    prev.is_some_and(|p| {
        let blocks = match p.status {
            HookStatus::Done | HookStatus::Error => true,
            HookStatus::NeedsYou => event == HookEvent::PreToolUse,
            _ => false,
        };
        blocks && now_ms.saturating_sub(p.status_since) < LATE_EVENT_MS
    })
}

/// `type: details` of a failed turn, `unknown` without a type.
fn failure_text(input: &HookInput) -> String {
    let kind = input.error.as_deref().unwrap_or("unknown");
    let text = match &input.error_details {
        Some(details) => format!("{kind}: {details}"),
        None => kind.to_string(),
    };
    clip(&text, MAX_ERROR_CHARS).unwrap_or_else(|| "unknown".to_string())
}
