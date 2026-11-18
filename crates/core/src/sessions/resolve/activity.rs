//! Times: how recent a history file is, and a row's last activity.

use std::path::Path;

use super::process::Claim;
use crate::history::IndexedSession;
use crate::time::rfc3339_ms;

/// How recent a history file is, with the path as a deterministic tie-break.
pub(super) fn history_rank(item: &IndexedSession) -> (Option<u64>, u64, &Path) {
    let last = item.meta.last_timestamp.as_deref().and_then(rfc3339_ms);
    (last, item.mtime_ms, &item.path)
}

/// The newest of the history's last record and the claims' registry times; the file's
/// modification time when none of them is known; 0 when nothing is.
pub(super) fn last_activity(history: Option<&IndexedSession>, claims: &[Claim]) -> u64 {
    let from_history = history
        .and_then(|h| h.meta.last_timestamp.as_deref())
        .and_then(rfc3339_ms);
    let from_registry = claims
        .iter()
        .flat_map(|c| [c.entry.status_updated_at, c.entry.updated_at]);
    std::iter::once(from_history)
        .chain(from_registry)
        .flatten()
        .max()
        .or_else(|| history.map(|h| h.mtime_ms))
        .unwrap_or(0)
}
