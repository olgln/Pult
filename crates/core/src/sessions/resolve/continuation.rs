//! Continuations: when Claude Code moves a conversation on into a background session, the
//! source history file gets a `continued-in` record naming the new session. Until that
//! session starts a conversation of its own, its history holds only metadata and its
//! subagents are the source's, so a row for it would only repeat the source's row. It gets
//! no row until it has a `user` or `assistant` record; the source's row is unaffected.
//!
//! Subagents running when the conversation moved on go with it: their stop events are
//! recorded under the new session, so the source's hook record would count them forever.
//! When the source's last hook event is not newer than its last `continued-in` record, its
//! subagents are taken as gone (0), so its turn shows as it ended. A later hook event means
//! the source was used again, and its count stands.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use crate::history::IndexedSession;
use crate::hooks::state::HookState;

/// The ids some other conversation's history names as the session it was continued in.
pub(super) fn continued_ids<'a>(history: &HashMap<&str, &'a IndexedSession>) -> HashSet<&'a str> {
    history
        .iter()
        .filter_map(|(id, item)| {
            item.meta
                .continued_in
                .as_deref()
                .filter(|target| target != id)
        })
        .collect()
}

/// Whether `id` is a continuation that has not started a conversation of its own: some other
/// history names it, and its own history is missing or holds no message.
pub(super) fn is_bare_continuation(
    id: &str,
    history: Option<&IndexedSession>,
    continued: &HashSet<&str>,
) -> bool {
    continued.contains(id) && history.is_none_or(|h| h.meta.messages == 0)
}

/// The hook record of a row, with its subagents cleared when they moved on with a
/// continuation (the last hook event is at or before the history's `continued_at`).
pub(super) fn without_moved_subagents<'a>(
    hook: Option<&'a HookState>,
    history: Option<&IndexedSession>,
) -> Option<Cow<'a, HookState>> {
    let hook = hook?;
    let moved_on = history
        .and_then(|h| h.meta.continued_at)
        .is_some_and(|at| hook.ts <= at);
    Some(if moved_on && hook.subagents > 0 {
        Cow::Owned(HookState {
            subagents: 0,
            ..hook.clone()
        })
    } else {
        Cow::Borrowed(hook)
    })
}
