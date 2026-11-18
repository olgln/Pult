//! Data types shared by every part of Pult.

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
    /// Every status, in declaration order. The UI keeps the same list (`ui/src/lib/status.ts`);
    /// `tests/fixtures/statuses.json` is the shared copy both sides test against.
    pub const ALL: [Status; 6] = [
        Status::Working,
        Status::NeedsYou,
        Status::Done,
        Status::Idle,
        Status::Error,
        Status::NotRunning,
    ];
}

/// Where a live session runs. The TS mirror is `Place` in `ui/src/lib/session.ts`.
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

/// The kind of process that runs a session, from the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessKind {
    Interactive,
    Background,
    /// Any other or missing value.
    Other,
}

/// What a working session is doing right now, e.g. `Bash` + `npm run build`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doing {
    pub tool: String,
    pub detail: String,
}

/// One conversation in the list, as sent to the UI (`Session` in `ui/src/lib/session.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    /// The conversation id (`session_id`).
    pub id: String,
    pub title: String,
    /// Display name of the project folder.
    pub project: String,
    pub cwd: Option<String>,
    pub branch: Option<String>,
    pub status: Status,
    /// Last activity, milliseconds since the Unix epoch.
    pub since: u64,
    /// Where the process runs; `None` when nothing runs or the place cannot be confirmed.
    pub place: Option<Place>,
    /// Filled from hooks in a later step.
    pub doing: Option<Doing>,
    /// Filled from hooks in a later step.
    pub error: Option<String>,
    pub liveness: SessionLiveness,
    /// More than one live (or possibly live) process claims this conversation.
    pub conflict: bool,
    /// Every process that claims it, the one the row describes first.
    pub pids: Vec<u32>,
    /// The tmux session to attach to, when it is confirmed to exist.
    pub tmux_session: Option<String>,
    /// The kind of the process the row describes.
    pub kind: Option<ProcessKind>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [(Status, &str); 6] = [
        (Status::Working, "working"),
        (Status::NeedsYou, "needs_you"),
        (Status::Done, "done"),
        (Status::Idle, "idle"),
        (Status::Error, "error"),
        (Status::NotRunning, "not_running"),
    ];

    #[test]
    fn serializes_to_snake_case_strings() {
        for (status, name) in ALL {
            let json = serde_json::to_string(&status).unwrap();
            assert_eq!(json, format!("\"{name}\""));
        }
    }

    #[test]
    fn round_trips_through_json() {
        for (status, _) in ALL {
            let json = serde_json::to_string(&status).unwrap();
            let back: Status = serde_json::from_str(&json).unwrap();
            assert_eq!(back, status);
        }
    }

    /// Fails to compile when a variant is added, so `Status::ALL` cannot fall behind.
    fn position(status: Status) -> usize {
        match status {
            Status::Working => 0,
            Status::NeedsYou => 1,
            Status::Done => 2,
            Status::Idle => 3,
            Status::Error => 4,
            Status::NotRunning => 5,
        }
    }

    #[test]
    fn all_lists_every_variant_in_order() {
        for (index, status) in Status::ALL.into_iter().enumerate() {
            assert_eq!(position(status), index, "{status:?}");
        }
        assert_eq!(Status::ALL, ALL.map(|(s, _)| s));
    }

    #[test]
    fn matches_the_list_shared_with_the_ui() {
        let shared: Vec<String> =
            serde_json::from_str(include_str!("../tests/fixtures/statuses.json")).unwrap();
        let ours: Vec<String> = Status::ALL
            .iter()
            .map(|s| {
                serde_json::to_value(s)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert_eq!(ours, shared);
    }

    #[test]
    fn rejects_unknown_values() {
        assert!(serde_json::from_str::<Status>("\"elsewhere\"").is_err());
        assert!(serde_json::from_str::<Status>("\"Working\"").is_err());
    }
}
