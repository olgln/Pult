//! The "may I open / start it" decision: what a click on a session row does. Pure, no I/O.
//!
//! Safety rule: there must never be two `claude` processes for one conversation. So the
//! decision never guesses towards starting: [`OpenAction::Start`] is returned only when every
//! source agrees that nothing runs the conversation (liveness not running, no pids, no
//! conflict, status not running, no place, kind or tmux session) and the id and folder are
//! plain. A live session is attached to (in tmux) or left alone (elsewhere); anything the
//! sources disagree on, or that cannot be read, is [`OpenAction::Unknown`] and does nothing.
//! Right before starting, the caller re-resolves the row and asks [`recheck`] again.

use std::path::{Path, PathBuf};

use serde::{Serialize, Serializer};

use super::id::is_valid_id;
use crate::sessions::{Place, ProcessKind, Session, SessionLiveness, Status};
use crate::tmux::SessionName;

/// What a click on a session does. The TS mirror will be `OpenAction` in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum OpenAction {
    /// Live in a tmux pane: attach to that tmux session.
    Attach {
        #[serde(serialize_with = "serialize_name")]
        tmux_session: SessionName,
    },
    /// Live outside tmux: leave it alone and show a message.
    Elsewhere { reason: ElsewhereReason },
    /// No live process: start `claude --resume <id>` in a new owned tmux session in `cwd`.
    Start { session_id: String, cwd: PathBuf },
    /// The sources disagree or cannot be read: do nothing and show why.
    Unknown { why: String },
}

/// Why a live session cannot be opened here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ElsewhereReason {
    /// A plain `claude` in another terminal.
    OtherTerminal,
    /// A background job; it must never be resumed.
    BackgroundJob,
}

impl ElsewhereReason {
    /// The text shown to the user.
    pub fn message(self) -> &'static str {
        match self {
            ElsewhereReason::OtherTerminal => {
                "Open in another terminal. Exit it there to open it here."
            }
            ElsewhereReason::BackgroundJob => {
                "Background job \u{2014} open it from claude (agents view)."
            }
        }
    }
}

impl OpenAction {
    /// The text shown to the user for [`OpenAction::Elsewhere`] and [`OpenAction::Unknown`];
    /// `None` for the actions that just happen.
    pub fn message(&self) -> Option<String> {
        match self {
            OpenAction::Elsewhere { reason } => Some(reason.message().to_string()),
            OpenAction::Unknown { why } => Some(format!(
                "Pult cannot tell whether this session is running: {why}"
            )),
            OpenAction::Attach { .. } | OpenAction::Start { .. } => None,
        }
    }
}

fn serialize_name<S: Serializer>(name: &SessionName, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(name.as_str())
}

pub(super) fn unknown(why: &str) -> OpenAction {
    OpenAction::Unknown {
        why: why.to_string(),
    }
}

pub(super) fn elsewhere(reason: ElsewhereReason) -> OpenAction {
    OpenAction::Elsewhere { reason }
}

/// Decides what a click on `session` does. See the module doc for the safety rule.
pub fn open_action(session: &Session) -> OpenAction {
    if session.conflict {
        return unknown("more than one process claims this conversation.");
    }
    match session.liveness {
        SessionLiveness::Unknown => unknown("its process could not be confirmed."),
        SessionLiveness::Alive => alive_action(session),
        SessionLiveness::NotRunning => start_action(session),
    }
}

/// A confirmed live process: attach in tmux, otherwise leave it alone.
fn alive_action(session: &Session) -> OpenAction {
    if session.pids.is_empty() || session.status == Status::NotRunning {
        return unknown("it is reported live, but no running process is recorded.");
    }
    match (session.place, session.kind) {
        (Some(Place::Pult | Place::External), _) => attach_action(session.tmux_session.as_deref()),
        (Some(Place::Background), _) | (_, Some(ProcessKind::Background)) => {
            elsewhere(ElsewhereReason::BackgroundJob)
        }
        (Some(Place::Terminal), _) => elsewhere(ElsewhereReason::OtherTerminal),
        (None, _) => unknown("where its process runs is not confirmed."),
    }
}

fn attach_action(tmux_session: Option<&str>) -> OpenAction {
    match tmux_session.map(SessionName::new) {
        Some(Ok(tmux_session)) => OpenAction::Attach { tmux_session },
        Some(Err(_)) => unknown("its tmux session name is not safe to use."),
        None => unknown("its tmux session is not known."),
    }
}

/// No process claims it: start only when nothing else says otherwise.
fn start_action(session: &Session) -> OpenAction {
    let recorded = !session.pids.is_empty()
        || session.status != Status::NotRunning
        || session.place.is_some()
        || session.kind.is_some()
        || session.tmux_session.is_some();
    if recorded {
        return unknown("it is reported not running, but a process is recorded for it.");
    }
    let Some(cwd) = session
        .cwd
        .as_deref()
        .filter(|c| Path::new(c).is_absolute())
    else {
        return unknown("its project folder is not known.");
    };
    if !is_valid_id(&session.id) {
        return unknown("its session id is not a plain id.");
    }
    OpenAction::Start {
        session_id: session.id.clone(),
        cwd: PathBuf::from(cwd),
    }
}

/// Re-checks a decision right before acting on it, with the freshly re-resolved row for the
/// same id (`None` if it vanished). `Start` survives only if `before` was `Start` and the
/// fresh row still yields `Start` with the same id; otherwise the fresh row's answer wins.
pub fn recheck(before: &OpenAction, fresh: Option<&Session>) -> OpenAction {
    let Some(fresh) = fresh else {
        return unknown("the session is no longer listed.");
    };
    let now = open_action(fresh);
    match (&now, before) {
        (
            OpenAction::Start { session_id, .. },
            OpenAction::Start {
                session_id: was, ..
            },
        ) if session_id == was => now,
        (OpenAction::Start { .. }, _) => unknown("the session changed since it was clicked."),
        _ => now,
    }
}
