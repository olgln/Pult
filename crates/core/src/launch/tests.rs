//! Tests of opening a session, one file per module, plus `decision_table` (every combination
//! of the fields the decision reads). This file holds the rows the decision tests share;
//! `env` is the world of the launcher tests (a private tmux server, a temp home, a stand-in
//! `claude`).

use std::path::PathBuf;

use super::*;
use crate::sessions::{Place, ProcessKind, Session, SessionLiveness, Status};

mod argv;
mod by_target;
mod create;
mod decision;
mod decision_table;
mod env;
mod guard;
mod hint;
mod id;
mod launcher;
mod locate;
mod opened;
mod recheck;
mod remove;
mod target;

const ID: &str = "0b5e6c1a-7d2f-4e88-9a10-3c4d5e6f7a8b";
const CWD: &str = "/home/dev/acme-api";

/// A row that may be started: nothing runs it, its folder and id are plain.
fn not_running() -> Session {
    Session {
        id: ID.to_string(),
        title: "Fix the login bug".to_string(),
        detail: None,
        project: "acme-api".to_string(),
        cwd: Some(CWD.to_string()),
        branch: Some("main".to_string()),
        status: Status::NotRunning,
        since: 1_700_000_000_000,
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

/// A row with a confirmed live interactive process in `place`.
fn alive(place: Place, tmux_session: Option<&str>) -> Session {
    Session {
        status: Status::Idle,
        place: Some(place),
        liveness: SessionLiveness::Alive,
        pids: vec![4242],
        tmux_session: tmux_session.map(String::from),
        kind: Some(ProcessKind::Interactive),
        ..not_running()
    }
}

/// The decision for [`not_running`].
fn start() -> OpenAction {
    OpenAction::Start {
        session_id: ID.to_string(),
        cwd: PathBuf::from(CWD),
    }
}

fn is_unknown(action: &OpenAction) -> bool {
    matches!(action, OpenAction::Unknown { .. })
}
