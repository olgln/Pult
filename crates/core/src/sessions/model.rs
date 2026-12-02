//! The session list's data types, shared by every part of Pult and mirrored by the UI
//! (`ui/src/lib/sessions/model/session.ts`, `ui/src/lib/sessions/model/status.ts`).

use serde::{Deserialize, Serialize};

/// The state of a session as shown by its lamp in the list.
///
/// "Elsewhere" is not a status: a session that runs outside Pult's tmux keeps its normal
/// status and gets an extra tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Claude is busy: a prompt was submitted or a tool is running.
    Working,
    /// Claude waits for the user: a permission request or a question.
    NeedsYou,
    /// Claude finished a turn and the user has not opened the session since.
    Done,
    /// Claude finished and the result was seen, or the registry reports it idle.
    Idle,
    /// The last turn stopped with an error.
    Error,
    /// No live process; only the history file exists.
    NotRunning,
}

impl Status {
    /// Every status, in declaration order. The UI keeps the same list
    /// (`ui/src/lib/sessions/model/status.ts`); `tests/fixtures/statuses.json` is the shared
    /// copy both sides test against.
    pub const ALL: [Status; 6] = [
        Status::Working,
        Status::NeedsYou,
        Status::Done,
        Status::Idle,
        Status::Error,
        Status::NotRunning,
    ];

    /// The status's name as it is serialized, e.g. `needs_you`.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Working => "working",
            Status::NeedsYou => "needs_you",
            Status::Done => "done",
            Status::Idle => "idle",
            Status::Error => "error",
            Status::NotRunning => "not_running",
        }
    }
}

/// Where a live session runs. The TS mirror is `Place` in
/// `ui/src/lib/sessions/model/session.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// In a tmux session Pult started (no tag).
    Pult,
    /// In a tmux session Pult did not start: can be opened, not managed.
    External,
    /// A plain `claude` outside tmux: status only.
    Terminal,
    /// A background job: status only.
    Background,
}

impl Place {
    /// The place's name as it is serialized, e.g. `background`.
    pub fn as_str(self) -> &'static str {
        match self {
            Place::Pult => "pult",
            Place::External => "external",
            Place::Terminal => "terminal",
            Place::Background => "background",
        }
    }
}

/// How sure Pult is that a process runs the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionLiveness {
    /// A process runs it and Pult knows where.
    Alive,
    /// A process may run it, or runs it somewhere Pult cannot confirm. Never start it.
    Unknown,
    /// No process claims it.
    NotRunning,
}

/// The kind of process that runs a session, from the registry; one type with the
/// registry's own.
pub use crate::processes::ProcessKind;

/// The state of the background job on a session; one type with the job registry's own.
pub use crate::jobs::JobState;

/// What Claude Code's registry of background jobs says about the conversation (`Job` in
/// `ui/src/lib/sessions/model/session.ts`). Says nothing about whether a process runs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionJob {
    /// The job's short id, its folder name under `jobs/` (e.g. `0c3f563e`): what
    /// `claude rm` accepts.
    pub id: String,
    pub state: JobState,
    /// What a blocked job needs, a finished job's result, else its status line; one line.
    pub summary: Option<String>,
}

/// What a working session is doing right now, e.g. `Bash` + `npm run build`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doing {
    pub tool: String,
    pub detail: String,
}

/// One conversation in the list, as sent to the UI (`Session` in
/// `ui/src/lib/sessions/model/session.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    /// The conversation id (`session_id`).
    pub id: String,
    pub title: String,
    /// A second line to tell apart rows with the same title: the generated title or the first
    /// prompt, whichever comes first and differs from `title`; `None` when none does.
    pub detail: Option<String>,
    /// Display name of the project folder.
    pub project: String,
    pub cwd: Option<String>,
    pub branch: Option<String>,
    pub status: Status,
    /// When the current status began, milliseconds since the Unix epoch, when hooks know
    /// it; otherwise the last activity.
    pub since: u64,
    /// Where the process runs; `None` when nothing runs or the place cannot be confirmed.
    pub place: Option<Place>,
    /// The tool being used or asked about, from hooks; only while working or needing you.
    pub doing: Option<Doing>,
    /// The error of the last turn, from hooks; only with [`Status::Error`].
    pub error: Option<String>,
    /// Subagents working now, from hooks; 0 when none or when hooks do not know.
    pub subagents: u32,
    pub liveness: SessionLiveness,
    /// More than one live (or possibly live) process claims this conversation.
    pub conflict: bool,
    /// Every process that claims it, the one the row describes first.
    pub pids: Vec<u32>,
    /// The tmux session to attach to, when it is confirmed to exist.
    pub tmux_session: Option<String>,
    /// The kind of the process the row describes.
    pub kind: Option<ProcessKind>,
    /// The user archived it in Pult (`<home>/.pult/sessions.json`): the CLI picker leaves it
    /// out and the app lists it apart. Says nothing about whether a process runs it.
    pub archived: bool,
    /// The background job on this conversation, from `<home>/.claude/jobs`; `None` when no
    /// job is on it. Never changes `status` or `liveness`.
    pub job: Option<SessionJob>,
}

#[cfg(test)]
mod tests;
