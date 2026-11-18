//! The process side of a row: which registry entries claim a conversation, which of them
//! describes the row, where its process runs, and the liveness, status and kind that follow.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use crate::processes::{Kind, Liveness, RegistryEntry};
use crate::sessions::model::{Place, ProcessKind, SessionLiveness, Status};
use crate::tmux::SessionInfo;

/// A registry entry that may run a conversation (alive or unknown, never dead).
#[derive(Debug, Clone, Copy)]
pub(super) struct Claim<'a> {
    pub(super) entry: &'a RegistryEntry,
    pub(super) alive: bool,
}

/// Where the process of a claim runs, when that can be confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Located {
    pub(super) place: Place,
    pub(super) tmux_session: Option<String>,
}

/// The claims on each conversation, the one the row describes first. Dead entries and
/// entries without a session id claim nothing.
pub(super) fn claims_by_id(
    registry: &[(RegistryEntry, Liveness)],
) -> BTreeMap<&str, Vec<Claim<'_>>> {
    let mut by_id: BTreeMap<&str, Vec<Claim>> = BTreeMap::new();
    for (entry, liveness) in registry {
        let alive = match liveness {
            Liveness::Alive => true,
            Liveness::Unknown => false,
            Liveness::Dead => continue,
        };
        if let Some(id) = entry.session_id.as_deref() {
            by_id.entry(id).or_default().push(Claim { entry, alive });
        }
    }
    for claims in by_id.values_mut() {
        claims.sort_by_key(|c| (Reverse(c.alive), Reverse(c.entry.updated_at), c.entry.pid));
    }
    by_id
}

/// Where an entry's process runs; `None` when it names a tmux session tmux does not list.
pub(super) fn locate(entry: &RegistryEntry, tmux: &[SessionInfo]) -> Option<Located> {
    let Some(location) = &entry.tmux else {
        let place = match entry.kind {
            Kind::Background => Place::Background,
            _ => Place::Terminal,
        };
        return Some(Located {
            place,
            tmux_session: None,
        });
    };
    let session = tmux.iter().find(|s| s.name == location.session)?;
    let place = if session.is_owned() {
        Place::Pult
    } else {
        Place::External
    };
    Some(Located {
        place,
        tmux_session: Some(session.name.clone()),
    })
}

/// Alive only when the describing claim is alive and its place is confirmed.
pub(super) fn row_liveness(primary: Option<&Claim>, located: Option<&Located>) -> SessionLiveness {
    match (primary, located) {
        (None, _) => SessionLiveness::NotRunning,
        (Some(claim), Some(_)) if claim.alive => SessionLiveness::Alive,
        (Some(_), _) => SessionLiveness::Unknown,
    }
}

/// The status without hooks: the registry's `busy` is Working, any other claim is Idle.
pub(super) fn row_status(primary: Option<&Claim>) -> Status {
    match primary {
        None => Status::NotRunning,
        Some(claim) if claim.entry.status.as_deref() == Some("busy") => Status::Working,
        Some(_) => Status::Idle,
    }
}

pub(super) fn process_kind(kind: &Kind) -> ProcessKind {
    match kind {
        Kind::Interactive => ProcessKind::Interactive,
        Kind::Background => ProcessKind::Background,
        Kind::Unknown(_) => ProcessKind::Other,
    }
}
