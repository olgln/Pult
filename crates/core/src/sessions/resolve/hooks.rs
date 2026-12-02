//! What the hook records add to a row: the detailed status (Needs you, Done, Error), the
//! "doing" line, the subagent counter, and a short "maybe starting" window for a session no
//! process claims yet. Pure: the caller gives the time.
//!
//! A record whose conversation ended (`SessionEnd`) is ignored everywhere. When the hook
//! decides, a turn that ended (Done, Done seen, Idle) while subagents still run is Working.
//! The caller gives the record with the subagents that moved on with a continuation already
//! cleared (see `continuation`).
//!
//! For a row with a registry claim, the registry and the hook are each sorted into a family:
//! busy (registry `busy`; hook Working or Needs you) or idle (anything else). When the
//! families agree, the hook wins because it says more. When they disagree, the newer one
//! wins: Esc ends a turn without a `Stop` hook, so the registry going idle must beat an older
//! hook "working"; and a new turn makes the registry busy before the hook's handler lands.
//! The registry's time is its `statusUpdatedAt`, else its `updatedAt`; the hook's is the time
//! of its last event. When the registry has no time, or on a tie, the hook wins.

use std::collections::HashMap;

use super::process::{Claim, row_status};
use crate::hooks::state::{HookState, HookStatus, Seen};
use crate::processes::RegistryEntry;
use crate::sessions::model::{Doing, SessionLiveness, Status};

/// How long after its last hook event a conversation no process claims yet is treated as
/// possibly starting ([`SessionLiveness::Unknown`]): a `claude` that just started needs a
/// few seconds to appear in the registry. Older records change nothing, so a crashed
/// process's leftover record never blocks a session for long.
pub const RECENT_HOOK_MS: u64 = 60_000;

/// The fields of a row that the status sources decide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Lamp {
    pub(super) status: Status,
    pub(super) since: u64,
    pub(super) doing: Option<Doing>,
    pub(super) error: Option<String>,
    pub(super) subagents: u32,
}

/// The record of each conversation that has not ended; of two records for one id, the one
/// with the later event.
pub(super) fn hooks_by_id(hooks: &[HookState]) -> HashMap<&str, &HookState> {
    let mut by_id: HashMap<&str, &HookState> = HashMap::new();
    for hook in hooks.iter().filter(|h| !h.ended) {
        let slot = by_id.entry(&hook.session_id).or_insert(hook);
        if hook.ts > slot.ts {
            *slot = hook;
        }
    }
    by_id
}

/// The lamp of a row: from the registry claim that describes it (`primary`), the row's last
/// activity (`activity`), its hook record and what the user has seen.
pub(super) fn lamp(
    primary: Option<&Claim>,
    activity: u64,
    hook: Option<&HookState>,
    seen: &Seen,
) -> Lamp {
    let registry = Lamp {
        status: row_status(primary),
        since: activity,
        doing: None,
        error: None,
        subagents: 0,
    };
    let (Some(claim), Some(hook)) = (primary, hook) else {
        return registry;
    };
    let registry_busy = registry.status == Status::Working;
    if registry_busy == is_busy(hook.status) || hook_is_newer(claim.entry, hook) {
        return from_hook(hook, seen);
    }
    Lamp {
        subagents: if registry_busy { hook.subagents } else { 0 },
        ..registry
    }
}

/// The liveness of a row no process claims: [`SessionLiveness::Unknown`] while its record
/// is recent (see [`RECENT_HOOK_MS`]), otherwise not running.
pub(super) fn unclaimed_liveness(hook: Option<&HookState>, now_ms: u64) -> SessionLiveness {
    match hook {
        Some(h) if now_ms.saturating_sub(h.ts) < RECENT_HOOK_MS => SessionLiveness::Unknown,
        _ => SessionLiveness::NotRunning,
    }
}

/// Whether a hook status belongs to the busy family.
fn is_busy(status: HookStatus) -> bool {
    matches!(status, HookStatus::Working | HookStatus::NeedsYou)
}

/// Whether the hook's last event is at least as new as the registry's last status change.
fn hook_is_newer(entry: &RegistryEntry, hook: &HookState) -> bool {
    entry
        .status_updated_at
        .or(entry.updated_at)
        .is_none_or(|at| hook.ts >= at)
}

/// The lamp as the hook record tells it.
fn from_hook(hook: &HookState, seen: &Seen) -> Lamp {
    let status = match hook.status {
        HookStatus::Working => Status::Working,
        HookStatus::NeedsYou => Status::NeedsYou,
        HookStatus::Done if is_seen(hook, seen) => Status::Idle,
        HookStatus::Done => Status::Done,
        HookStatus::Idle => Status::Idle,
        HookStatus::Error => Status::Error,
    };
    let doing = match hook.status {
        HookStatus::Working | HookStatus::NeedsYou => hook.tool.as_ref().map(|tool| Doing {
            tool: tool.clone(),
            detail: hook.detail.clone().unwrap_or_default(),
        }),
        _ => None,
    };
    let error = hook.error.clone().filter(|_| status == Status::Error);
    // The main turn ended, but a subagent it started still runs.
    let status = match status {
        Status::Done | Status::Idle if hook.subagents > 0 => Status::Working,
        other => other,
    };
    Lamp {
        status,
        since: hook.status_since,
        doing,
        error,
        subagents: hook.subagents,
    }
}

/// Whether the user looked at the conversation after its turn finished.
fn is_seen(hook: &HookState, seen: &Seen) -> bool {
    seen.get(&hook.session_id)
        .is_some_and(|at| at >= hook.status_since)
}
