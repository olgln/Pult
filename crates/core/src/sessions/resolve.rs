//! Merges the sources Pult reads (the history index, the registry of running processes, the
//! tmux session list, the hook records, the background-job registry and the user's labels)
//! into one row per conversation. Pure: no I/O; the
//! caller gives the time.
//!
//! A row is live only when a registry entry that passed [`crate::processes::is_alive`] claims
//! it *and* its place is confirmed. Anything in between (liveness unknown, or a tmux session
//! the registry names but tmux does not list) is reported as [`SessionLiveness::Unknown`]: such
//! a row is never "not running", so nothing will offer to start a second copy of it.
//!
//! This file only puts a row together; each field's rule lives in its own module: `title`,
//! `project` (display names), `process` (which claim describes the row, its place, liveness
//! and status without hooks), `hooks` (what the hook records add) and `activity` (times).
//!
//! A conversation known only from a history file with no conversation in it (no `user` or
//! `assistant` record, e.g. a stub holding only titles) gets no row unless something may run
//! it: there is nothing to open or resume. A background job on it keeps it listed.
//!
//! A spare background worker (`spare`) gets no row either: Claude Code keeps it warm for the
//! next background job, and it holds no conversation yet. Nor does a background session a
//! conversation was continued in (`continuation`) before it has a conversation of its own.
//!
//! A background job never creates a row either, and never changes a row's status or
//! liveness (those stay with the registry and the hooks); it only fills in `job`.
//!
//! Hook records never create a row and never change the place, pids or tmux session of a
//! claimed row; see `hooks` for how they change its status. Subagents that moved on with a
//! continuation no longer count for the source row (`continuation`).

mod activity;
mod continuation;
mod hooks;
mod process;
mod project;
mod spare;
mod title;

use std::cmp::Reverse;
use std::collections::HashMap;

use super::labels::Labels;
use super::model::{Session, SessionJob, SessionLiveness};
use crate::history::IndexedSession;
use crate::hooks::state::{HookState, Seen};
use crate::jobs::Job;
use crate::processes::{Liveness, RegistryEntry};
use crate::tmux::SessionInfo;
use activity::{history_rank, last_activity};
use continuation::{continued_ids, is_bare_continuation, without_moved_subagents};
use hooks::{hooks_by_id, lamp, unclaimed_liveness};
use process::{Claim, claims_by_id, locate, row_liveness};
use project::ProjectNames;
use spare::is_spare_worker;

pub use hooks::RECENT_HOOK_MS;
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
    /// The hook records, one per conversation (`hooks::state::store::read_dir`).
    pub hooks: &'a [HookState],
    /// The background jobs, one per conversation (`jobs::read_dir`).
    pub jobs: &'a [Job],
    /// Which finished turns the user has seen.
    pub seen: &'a Seen,
    /// The titles and archive the user keeps in Pult.
    pub labels: &'a Labels,
    /// The current time, milliseconds since the Unix epoch.
    pub now_ms: u64,
}

/// One row per conversation, sorted by project, then newest activity first, then id.
pub fn resolve(sources: &Sources) -> Vec<Session> {
    let history = history_by_id(sources.history);
    let claims = claims_by_id(sources.registry);
    let hooks = hooks_by_id(sources.hooks);
    let jobs: HashMap<&str, &Job> = sources
        .jobs
        .iter()
        .map(|job| (job.session_id.as_str(), job))
        .collect();
    let continued = continued_ids(&history);
    let names = ProjectNames::new(sources.history);
    let mut ids: Vec<&str> = history.keys().chain(claims.keys()).copied().collect();
    ids.sort_unstable();
    ids.dedup();
    let mut rows: Vec<Session> = ids
        .into_iter()
        .filter_map(|id| {
            let claims = claims.get(id).map_or(&[][..], Vec::as_slice);
            let hook = hooks.get(id).copied();
            let job = jobs.get(id).copied();
            let history = history.get(id).copied();
            if is_spare_worker(history, claims, job)
                || is_bare_continuation(id, history, &continued)
            {
                return None;
            }
            let row = build_row(id, history, claims, hook, job, sources, &names);
            (!is_empty_stub(history, &row)).then_some(row)
        })
        .collect();
    rows.sort_by(|a, b| sort_key(a).cmp(&sort_key(b)));
    rows
}

/// The output order: project, then newest activity first, then id.
fn sort_key(row: &Session) -> (&str, Reverse<u64>, &str) {
    (&row.project, Reverse(row.since), &row.id)
}

/// A row nothing may run and no job is on whose history holds no conversation: it is left
/// out.
fn is_empty_stub(history: Option<&IndexedSession>, row: &Session) -> bool {
    row.liveness == SessionLiveness::NotRunning
        && row.job.is_none()
        && history.is_none_or(|h| h.meta.messages == 0)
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
    hook: Option<&HookState>,
    job: Option<&Job>,
    sources: &Sources,
    names: &ProjectNames,
) -> Session {
    let primary = claims.first();
    let located = primary.and_then(|c| locate(c.entry, sources.tmux));
    let liveness = match row_liveness(primary, located.as_ref()) {
        SessionLiveness::NotRunning => unclaimed_liveness(hook, sources.now_ms),
        claimed => claimed,
    };
    let lamp_hook = without_moved_subagents(hook, history);
    let activity = last_activity(history, claims);
    let lamp = lamp(primary, activity, lamp_hook.as_deref(), sources.seen);
    let live_name = primary
        .filter(|_| liveness == SessionLiveness::Alive)
        .and_then(|c| c.entry.name.as_deref());
    let cwd = history
        .and_then(|h| h.meta.cwd.clone())
        .or_else(|| primary.and_then(|c| c.entry.cwd.clone()));
    let title = title::title(sources.labels.title(id), history, live_name);
    Session {
        id: id.to_string(),
        detail: title::detail(&title, history),
        title,
        project: names.name(cwd.as_deref(), history.map(|h| h.project_dir.as_str())),
        cwd,
        branch: history.and_then(|h| h.meta.git_branch.clone()),
        status: lamp.status,
        since: lamp.since,
        place: located.as_ref().map(|l| l.place),
        doing: lamp.doing,
        error: lamp.error,
        subagents: lamp.subagents,
        liveness,
        conflict: claims.len() > 1,
        pids: claims.iter().map(|c| c.entry.pid).collect(),
        tmux_session: located.and_then(|l| l.tmux_session),
        kind: primary.map(|c| c.entry.kind),
        archived: sources.labels.is_archived(id),
        job: job.map(|job| SessionJob {
            id: job.job_id.clone(),
            state: job.state,
            summary: job.summary.clone(),
        }),
    }
}

#[cfg(test)]
mod tests;
