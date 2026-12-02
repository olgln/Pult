//! The answer to an open request, as the UI reads it.

use serde::Serialize;

use crate::tmux::{SessionName, TmuxError};

/// Shown when no `claude` program was found at startup.
pub const CLAUDE_NOT_FOUND: &str = "The claude command was not found.";

/// Shown when a request names a session that the fresh list no longer holds.
pub const NOT_LISTED: &str = "This session is not in the list any more.";

/// The result of an open request. As JSON (for the UI) it is tagged by `result`:
/// `{"result":"attach","tmuxSession":"pult-3","started":true}`,
/// `{"result":"elsewhere","message":"…"}` or `{"result":"unknown","message":"…"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "result",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum Opened {
    /// Attach the terminal to this tmux session; `started` when it was just created.
    Attach {
        tmux_session: SessionName,
        started: bool,
    },
    /// The session runs outside Pult's reach; show the message.
    Elsewhere { message: String },
    /// Nothing was done; show why.
    Unknown { message: String },
}

/// The answer when the tmux sessions cannot be listed.
pub(super) fn cannot_list(err: &TmuxError) -> Opened {
    unknown(format!("Cannot list the tmux sessions: {err}"))
}

pub(super) fn unknown(message: impl Into<String>) -> Opened {
    Opened::Unknown {
        message: message.into(),
    }
}

pub(super) fn attach(tmux_session: SessionName, started: bool) -> Opened {
    Opened::Attach {
        tmux_session,
        started,
    }
}
