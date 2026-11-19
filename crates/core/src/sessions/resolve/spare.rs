//! Spare background workers: Claude Code keeps a pre-warmed `bg` process ready for the next
//! background job. It writes a registry entry with a conversation id, but that conversation
//! has no job state (its job folder holds only `tmp/`) and no transcript, and `claude agents`
//! does not list it. There is nothing to open, so it gets no row. Once the worker is claimed,
//! a job state or a transcript appears and the conversation is listed as usual.

use super::process::Claim;
use crate::history::IndexedSession;
use crate::jobs::Job;
use crate::processes::ProcessKind;

/// Whether a conversation is only a spare worker: every claim on it is a background process,
/// and it has neither a history file nor a job. A conversation nothing claims is never one.
pub(super) fn is_spare_worker(
    history: Option<&IndexedSession>,
    claims: &[Claim],
    job: Option<&Job>,
) -> bool {
    history.is_none()
        && job.is_none()
        && !claims.is_empty()
        && claims
            .iter()
            .all(|claim| claim.entry.kind == ProcessKind::Background)
}
