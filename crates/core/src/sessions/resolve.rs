//! Merges the three sources Pult reads (the history index, the registry of running processes
//! and the tmux session list) into one row per conversation. Pure: no I/O, no clock.
//!
//! A row is live only when a registry entry that passed [`crate::processes::is_alive`] claims
//! it *and* its place is confirmed. Anything in between (liveness unknown, or a tmux session
//! the registry names but tmux does not list) is reported as [`SessionLiveness::Unknown`]: such
//! a row is never "not running", so nothing will offer to start a second copy of it.
//!
//! This file only puts a row together; each field's rule lives in its own module: `title`,
//! `project` (display names), `process` (which claim describes the row, its place, liveness
//! and status) and `activity` (times).

mod activity;
mod process;
mod project;
mod title;

use std::cmp::Reverse;
use std::collections::HashMap;

use super::model::{Session, SessionLiveness};
use crate::history::IndexedSession;
use crate::processes::{Liveness, RegistryEntry};
use crate::tmux::SessionInfo;
use activity::{history_rank, last_activity};
use process::{Claim, claims_by_id, locate, process_kind, row_liveness, row_status};
use project::ProjectNames;

pub use project::UNKNOWN_PROJECT;
pub use title::UNTITLED;

/// Everything [`resolve`] merges.
#[derive(Debug, Clone, Copy)]
pub struct Sources<'a> {
    pub history: &'a [IndexedSession],
    /// Registry entries with their liveness, already computed by the caller.
    pub registry: &'a [(RegistryEntry, Liveness)],
    /// The tmux sessions; empty when tmux is not running.
    pub tmux: &'a [SessionInfo],
}

/// One row per conversation, sorted by project, then newest activity first, then id.
pub fn resolve(sources: &Sources) -> Vec<Session> {
    let history = history_by_id(sources.history);
    let claims = claims_by_id(sources.registry);
    let names = ProjectNames::new(sources.history);
    let mut ids: Vec<&str> = history.keys().chain(claims.keys()).copied().collect();
    ids.sort_unstable();
    ids.dedup();
    let mut rows: Vec<Session> = ids
        .into_iter()
        .map(|id| {
            let claims = claims.get(id).map_or(&[][..], Vec::as_slice);
            build_row(id, history.get(id).copied(), claims, sources.tmux, &names)
        })
        .collect();
    rows.sort_by(|a, b| sort_key(a).cmp(&sort_key(b)));
    rows
}

/// The output order: project, then newest activity first, then id.
fn sort_key(row: &Session) -> (&str, Reverse<u64>, &str) {
    (&row.project, Reverse(row.since), &row.id)
}

/// One history file per conversation; when two files share an id, the newest wins.
fn history_by_id(history: &[IndexedSession]) -> HashMap<&str, &IndexedSession> {
    let mut by_id: HashMap<&str, &IndexedSession> = HashMap::new();
    for item in history {
        let slot = by_id.entry(&item.session_id).or_insert(item);
        if history_rank(item) > history_rank(slot) {
            *slot = item;
        }
    }
    by_id
}

/// Builds the row of one conversation from what each source knows about it.
fn build_row(
    id: &str,
    history: Option<&IndexedSession>,
    claims: &[Claim],
    tmux: &[SessionInfo],
    names: &ProjectNames,
) -> Session {
    let primary = claims.first();
    let located = primary.and_then(|c| locate(c.entry, tmux));
    let liveness = row_liveness(primary, located.as_ref());
    let live_name = primary
        .filter(|_| liveness == SessionLiveness::Alive)
        .and_then(|c| c.entry.name.as_deref());
    let cwd = history
        .and_then(|h| h.meta.cwd.clone())
        .or_else(|| primary.and_then(|c| c.entry.cwd.clone()));
    Session {
        id: id.to_string(),
        title: title::title(history, live_name),
        project: names.name(cwd.as_deref(), history.map(|h| h.project_dir.as_str())),
        cwd,
        branch: history.and_then(|h| h.meta.git_branch.clone()),
        status: row_status(primary),
        since: last_activity(history, claims),
        place: located.as_ref().map(|l| l.place),
        doing: None,
        error: None,
        liveness,
        conflict: claims.len() > 1,
        pids: claims.iter().map(|c| c.entry.pid).collect(),
        tmux_session: located.and_then(|l| l.tmux_session),
        kind: primary.map(|c| process_kind(&c.entry.kind)),
    }
}

#[cfg(test)]
mod tests;
