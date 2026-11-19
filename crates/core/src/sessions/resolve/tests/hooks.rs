//! What hook records add to a row: which of registry and hook decides the status, Done that
//! was seen, the "doing" line, the error, the subagent counter (a finished turn with running
//! subagents is Working), and the startup window of a conversation no process claims yet.

use super::*;
use crate::hooks::state::HookStatus;
use crate::sessions::model::Doing;
use crate::testing::hook_record;

/// When the hook's status began.
const SINCE: u64 = T0 + 10_000;
/// The hook's last event.
const TS: u64 = T0 + 20_000;
const OLDER: u64 = TS - 5_000;
const NEWER: u64 = TS + 5_000;

/// A record for [`ID_A`] in `status` since [`SINCE`], last event at [`TS`], no subagents.
fn hook(status: HookStatus) -> HookState {
    HookState {
        status_since: SINCE,
        ts: TS,
        ..hook_record(ID_A, status, TS)
    }
}

/// [`hook`] with two subagents running.
fn with_subagents(status: HookStatus) -> HookState {
    HookState {
        subagents: 2,
        ..hook(status)
    }
}

/// A live registry entry for [`ID_A`] with a registry status and its two times.
fn claim(status: Option<&str>, status_at: Option<u64>, updated: Option<u64>) -> RegistryEntry {
    let mut e = entry(10, Some(ID_A));
    e.status = status.map(str::to_string);
    e.status_updated_at = status_at;
    e.updated_at = updated;
    e
}

fn rows(
    registry: &[(RegistryEntry, Liveness)],
    hooks: &[HookState],
    seen: &Seen,
    now_ms: u64,
) -> Vec<Session> {
    resolve(&Sources {
        history: &[history(ID_A)],
        registry,
        tmux: &[],
        hooks,
        jobs: &[],
        seen,
        labels: &Labels::default(),
        now_ms,
    })
}

/// The row of [`ID_A`] with one live claim (or none) and one record, nothing seen, at `TS`.
fn row(claim: Option<RegistryEntry>, h: HookState) -> Session {
    let registry: Vec<_> = claim.into_iter().map(|e| (e, Liveness::Alive)).collect();
    let rows = rows(&registry, &[h], &Seen::default(), TS);
    assert_eq!(rows.len(), 1);
    rows.into_iter().next().unwrap()
}

#[test]
fn the_recent_window_is_one_minute() {
    assert_eq!(RECENT_HOOK_MS, 60_000);
}

#[test]
fn when_the_families_agree_the_hook_wins_whatever_the_times() {
    let cases = [
        (Some("busy"), HookStatus::Working, Status::Working),
        (Some("busy"), HookStatus::NeedsYou, Status::NeedsYou),
        (Some("idle"), HookStatus::Done, Status::Done),
        (Some("idle"), HookStatus::Idle, Status::Idle),
        (Some("idle"), HookStatus::Error, Status::Error),
        (None, HookStatus::Done, Status::Done),
        (Some("thinking-hard"), HookStatus::Idle, Status::Idle),
    ];
    for (registry, status, expected) in cases {
        let row = row(
            Some(claim(registry, Some(NEWER), Some(NEWER))),
            hook(status),
        );
        assert_eq!(row.status, expected, "{registry:?} {status:?}");
        assert_eq!(row.since, SINCE, "{registry:?} {status:?}");
        assert_eq!(row.subagents, 0, "{registry:?} {status:?}");
    }
}

#[test]
fn when_the_families_disagree_the_newer_wins_and_a_tie_goes_to_the_hook() {
    use HookStatus::{Done, Error, Idle, NeedsYou, Working};
    // (registry status, statusUpdatedAt, updatedAt, hook status, expected, the hook wins)
    let cases = [
        // A new turn: the registry is busy before the hook lands.
        ("busy", Some(NEWER), None, Done, Status::Working, false),
        ("busy", Some(OLDER), None, Done, Status::Done, true),
        ("busy", Some(TS), None, Idle, Status::Idle, true),
        ("busy", None, None, Error, Status::Error, true),
        // `updatedAt` stands in for a missing `statusUpdatedAt`, never the other way round.
        ("busy", None, Some(NEWER), Done, Status::Working, false),
        ("busy", None, Some(OLDER), Done, Status::Done, true),
        ("busy", Some(OLDER), Some(NEWER), Done, Status::Done, true),
        // Esc: the registry goes idle without a Stop hook.
        ("idle", Some(NEWER), None, Working, Status::Idle, false),
        ("idle", Some(NEWER), None, NeedsYou, Status::Idle, false),
        ("idle", Some(OLDER), None, NeedsYou, Status::NeedsYou, true),
        ("idle", None, None, Working, Status::Working, true),
    ];
    for (registry, status_at, updated, status, expected, hook_wins) in cases {
        let label = format!("{registry} {status_at:?} {updated:?} {status:?}");
        let mut h = hook(status);
        h.tool = Some("Bash".to_string());
        h.error = Some("overloaded".to_string());
        let row = row(Some(claim(Some(registry), status_at, updated)), h);
        assert_eq!(row.status, expected, "{label}");
        if hook_wins {
            assert_eq!(row.since, SINCE, "{label}");
        } else {
            let today = [Some(T0), status_at, updated].into_iter().flatten().max();
            assert_eq!(Some(row.since), today, "{label}");
            assert_eq!(row.doing, None, "{label}");
            assert_eq!(row.error, None, "{label}");
        }
    }
}

#[test]
fn a_winning_registry_keeps_the_subagents_only_while_busy() {
    let busy = row(
        Some(claim(Some("busy"), Some(NEWER), None)),
        with_subagents(HookStatus::Done),
    );
    assert_eq!((busy.status, busy.subagents), (Status::Working, 2));
    let idle = row(
        Some(claim(Some("idle"), Some(NEWER), None)),
        with_subagents(HookStatus::Working),
    );
    assert_eq!((idle.status, idle.subagents), (Status::Idle, 0));
}

#[test]
fn a_finished_turn_with_running_subagents_is_working() {
    use HookStatus::{Done, Error, Idle, NeedsYou, Working};
    let mut seen = Seen::default();
    seen.mark(ID_A, NEWER);
    let nothing_seen = Seen::default();
    // (hook status, seen, subagents, expected)
    let cases = [
        (Done, &nothing_seen, 2, Status::Working),
        (Done, &seen, 2, Status::Working),
        (Idle, &nothing_seen, 2, Status::Working),
        (Done, &nothing_seen, 0, Status::Done),
        (Done, &seen, 0, Status::Idle),
        (Idle, &nothing_seen, 0, Status::Idle),
        (Error, &seen, 2, Status::Error),
        (NeedsYou, &nothing_seen, 2, Status::NeedsYou),
        (Working, &nothing_seen, 2, Status::Working),
    ];
    for (status, seen, subagents, expected) in cases {
        let label = format!("{status:?} {subagents}");
        let registry = [(claim(Some("idle"), None, None), Liveness::Alive)];
        let mut h = HookState {
            subagents,
            ..hook(status)
        };
        h.tool = Some("Bash".to_string());
        h.error = Some("overloaded".to_string());
        let row = rows(&registry, &[h], seen, TS).remove(0);
        assert_eq!(row.status, expected, "{label}");
        assert_eq!(row.since, SINCE, "{label}");
        assert_eq!(row.subagents, subagents, "{label}");
        // No tool of the main turn runs once it finished.
        let busy = matches!(status, NeedsYou | Working);
        assert_eq!(row.doing.is_some(), busy, "{label}");
        assert_eq!(row.error.is_some(), expected == Status::Error, "{label}");
    }
}

#[test]
fn the_last_subagent_stop_brings_done_back() {
    use crate::hooks::state::{Env, HookInput, apply};
    let registry = [(claim(Some("idle"), None, None), Liveness::Alive)];
    let mut h = HookState {
        subagents: 1,
        ..hook(HookStatus::Done)
    };
    let working = rows(&registry, &[h.clone()], &Seen::default(), TS).remove(0);
    assert_eq!(working.status, Status::Working);
    let stop = HookInput {
        session_id: ID_A.to_string(),
        event: "SubagentStop".to_string(),
        ..HookInput::default()
    };
    let env = Env {
        now_ms: NEWER,
        ..Env::default()
    };
    h = apply(Some(&h), &stop, &env).expect("the event applies");
    assert_eq!(h.subagents, 0);
    let done = rows(&registry, &[h], &Seen::default(), NEWER).remove(0);
    assert_eq!((done.status, done.since), (Status::Done, SINCE));
}

#[test]
fn done_becomes_idle_once_seen_after_it_finished() {
    let registry = [(claim(Some("idle"), None, None), Liveness::Alive)];
    let cases = [
        (None, Status::Done),
        (Some((ID_A, SINCE - 1)), Status::Done),
        (Some((ID_B, SINCE + 1)), Status::Done),
        (Some((ID_A, SINCE)), Status::Idle),
        (Some((ID_A, SINCE + 1)), Status::Idle),
    ];
    for (mark, expected) in cases {
        let mut seen = Seen::default();
        if let Some((id, at)) = mark {
            seen.mark(id, at);
        }
        let rows = rows(&registry, &[hook(HookStatus::Done)], &seen, TS);
        assert_eq!(rows[0].status, expected, "{mark:?}");
        assert_eq!(rows[0].since, SINCE, "{mark:?}");
    }
    // Seen never hides an error.
    let mut seen = Seen::default();
    seen.mark(ID_A, NEWER);
    let rows = rows(&registry, &[hook(HookStatus::Error)], &seen, TS);
    assert_eq!(rows[0].status, Status::Error);
}

#[test]
fn doing_is_shown_only_while_working_or_needing_you() {
    let doing = |tool: &str, detail: &str| {
        Some(Doing {
            tool: tool.to_string(),
            detail: detail.to_string(),
        })
    };
    let registry = |status: HookStatus| {
        let busy = matches!(status, HookStatus::Working | HookStatus::NeedsYou);
        claim(Some(if busy { "busy" } else { "idle" }), None, None)
    };
    for status in [
        HookStatus::Working,
        HookStatus::NeedsYou,
        HookStatus::Done,
        HookStatus::Idle,
        HookStatus::Error,
    ] {
        let busy = matches!(status, HookStatus::Working | HookStatus::NeedsYou);
        let mut h = hook(status);
        h.tool = Some("Bash".to_string());
        h.detail = Some("npm test".to_string());
        let full = row(Some(registry(status)), h.clone());
        let expected = if busy {
            doing("Bash", "npm test")
        } else {
            None
        };
        assert_eq!(full.doing, expected, "{status:?}");

        h.detail = None;
        let no_detail = row(Some(registry(status)), h.clone());
        let expected = if busy { doing("Bash", "") } else { None };
        assert_eq!(no_detail.doing, expected, "{status:?}");

        h.tool = None;
        h.detail = Some("npm test".to_string());
        assert_eq!(row(Some(registry(status)), h).doing, None, "{status:?}");
    }
}

#[test]
fn the_error_is_shown_only_with_the_error_status() {
    let mut failed = hook(HookStatus::Error);
    failed.error = Some("overloaded".to_string());
    let row_failed = row(Some(claim(Some("idle"), None, None)), failed.clone());
    assert_eq!(row_failed.error.as_deref(), Some("overloaded"));
    assert_eq!(row_failed.doing, None);

    let done = HookState {
        status: HookStatus::Done,
        ..failed
    };
    assert_eq!(row(Some(claim(Some("idle"), None, None)), done).error, None);
}

#[test]
fn without_a_record_the_row_is_as_before() {
    let busy = claim(Some("busy"), Some(NEWER), None);
    let other = hook_record(ID_B, HookStatus::NeedsYou, NEWER);
    for hooks in [&[][..], &[other][..]] {
        let rows = rows(
            &[(busy.clone(), Liveness::Alive)],
            hooks,
            &Seen::default(),
            TS,
        );
        assert_eq!(rows.len(), 1, "a record alone makes no row");
        let row = &rows[0];
        assert_eq!(row.status, Status::Working);
        assert_eq!(row.since, NEWER);
        assert_eq!((row.doing.as_ref(), row.error.as_ref()), (None, None));
        assert_eq!(row.subagents, 0);
    }
}

#[test]
fn an_ended_record_is_ignored() {
    let mut ended = hook(HookStatus::NeedsYou);
    ended.tool = Some("Bash".to_string());
    ended.ended = true;
    let claimed = row(Some(claim(Some("idle"), None, None)), ended.clone());
    assert_eq!(claimed.status, Status::Idle);
    assert_eq!((claimed.since, claimed.subagents), (T0, 0));
    assert_eq!(claimed.doing, None);

    let unclaimed = row(None, ended);
    assert_eq!(unclaimed.liveness, SessionLiveness::NotRunning);
    assert_eq!(unclaimed.status, Status::NotRunning);
}

#[test]
fn an_unclaimed_row_with_a_recent_record_may_be_starting() {
    // (now, expected): the record's last event is at TS.
    let cases = [
        (TS, SessionLiveness::Unknown),
        (TS + RECENT_HOOK_MS - 1, SessionLiveness::Unknown),
        // A record from the future (a clock that moved back) counts as recent.
        (TS - 1_000, SessionLiveness::Unknown),
        (TS + RECENT_HOOK_MS, SessionLiveness::NotRunning),
        (TS + 10 * RECENT_HOOK_MS, SessionLiveness::NotRunning),
    ];
    let mut h = hook(HookStatus::Working);
    h.tool = Some("Bash".to_string());
    h.error = Some("overloaded".to_string());
    // A dead entry claims nothing, so it changes nothing either.
    let dead = [(claim(Some("busy"), Some(NEWER), None), Liveness::Dead)];
    for registry in [&[][..], &dead[..]] {
        for (now, expected) in cases {
            let rows = rows(registry, &[h.clone()], &Seen::default(), now);
            let row = &rows[0];
            assert_eq!(row.liveness, expected, "{now}");
            assert_eq!(row.status, Status::NotRunning, "{now}");
            assert_eq!(row.since, T0, "{now}");
            assert_eq!((row.doing.as_ref(), row.error.as_ref()), (None, None));
            assert_eq!(row.subagents, 0);
            assert!(row.pids.is_empty());
            assert_eq!((row.place, row.kind), (None, None));
        }
    }
}

#[test]
fn a_record_alone_never_makes_a_row() {
    let recent = hook_record(ID_B, HookStatus::Working, TS);
    let rows = resolve(&Sources {
        history: &[],
        registry: &[],
        tmux: &[],
        hooks: &[recent],
        jobs: &[],
        seen: &Seen::default(),
        labels: &Labels::default(),
        now_ms: TS,
    });
    assert!(rows.is_empty());
}

#[test]
fn hooks_never_change_where_a_claimed_row_runs() {
    let in_pult = in_tmux(claim(Some("busy"), None, None), "pult-1");
    let sessions = [tmux("pult-1", true)];
    for liveness in [Liveness::Alive, Liveness::Unknown] {
        let registry = [(in_pult.clone(), liveness)];
        let after = resolve(&Sources {
            history: &[history(ID_A)],
            registry: &registry,
            tmux: &sessions,
            hooks: &[hook(HookStatus::NeedsYou)],
            jobs: &[],
            seen: &Seen::default(),
            labels: &Labels::default(),
            now_ms: TS,
        })
        .remove(0);
        let without = resolve(&Sources {
            hooks: &[],
            jobs: &[],
            history: &[history(ID_A)],
            registry: &registry,
            tmux: &sessions,
            seen: &Seen::default(),
            labels: &Labels::default(),
            now_ms: TS,
        })
        .remove(0);
        assert_eq!(after.status, Status::NeedsYou, "{liveness:?}");
        assert_eq!(after.liveness, without.liveness, "{liveness:?}");
        assert_eq!(after.place, without.place, "{liveness:?}");
        assert_eq!(after.pids, without.pids, "{liveness:?}");
        assert_eq!(after.tmux_session, without.tmux_session, "{liveness:?}");
        assert_eq!(after.kind, without.kind, "{liveness:?}");
    }
}

#[test]
fn of_two_records_for_one_id_the_later_event_wins() {
    let older = hook_record(ID_A, HookStatus::Working, OLDER);
    let newer = hook_record(ID_A, HookStatus::Done, TS);
    let registry = [(claim(Some("idle"), None, None), Liveness::Alive)];
    for hooks in [
        [older.clone(), newer.clone()],
        [newer.clone(), older.clone()],
    ] {
        let rows = rows(&registry, &hooks, &Seen::default(), TS);
        assert_eq!(rows[0].status, Status::Done);
    }
}
