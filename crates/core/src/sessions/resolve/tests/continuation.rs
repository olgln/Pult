//! A background session a conversation was continued in gets no row until it has a
//! conversation of its own; the conversation it came from keeps its row, and the subagents
//! that moved on with it no longer count for it.

use super::*;
use crate::hooks::state::HookStatus;
use crate::jobs::JobState;
use crate::testing::hook_record;

/// A's history, naming `target` as the session it was continued in.
fn continued_into(id: &str, target: &str) -> IndexedSession {
    let mut h = history(id);
    h.meta.continued_in = Some(target.to_string());
    h
}

/// B's history as Claude Code writes it for a fresh background session: metadata only.
fn bare(id: &str) -> IndexedSession {
    let mut h = history(id);
    h.meta.records = 3;
    h.meta.messages = 0;
    h
}

/// A running background process on B, with its job and a hook record showing A's subagents.
fn rows(history: &[IndexedSession]) -> Vec<Session> {
    let registry = [(
        RegistryEntry {
            kind: ProcessKind::Background,
            ..entry(10, Some(ID_B))
        },
        Liveness::Alive,
    )];
    let jobs = [Job {
        job_id: "b2c3d4e5".to_string(),
        session_id: ID_B.to_string(),
        state: JobState::Working,
        summary: Some("(idle — send a prompt to start)".to_string()),
        updated_at: None,
    }];
    let mut hook = hook_record(ID_B, HookStatus::Working, T0);
    hook.subagents = 2;
    resolve(&Sources {
        history,
        registry: &registry,
        tmux: &[],
        hooks: &[hook],
        jobs: &jobs,
        seen: &Seen::default(),
        labels: &Labels::default(),
        now_ms: T0 + 1_000,
    })
}

fn ids(rows: &[Session]) -> Vec<&str> {
    rows.iter().map(|r| r.id.as_str()).collect()
}

#[test]
fn a_bare_continuation_gets_no_row() {
    let a = continued_into(ID_A, ID_B);
    let rows = rows(&[a.clone(), bare(ID_B)]);
    assert_eq!(ids(&rows), [ID_A]);
    // With no history file of its own it is left out too.
    assert_eq!(ids(&self::rows(&[a])), [ID_A]);
}

#[test]
fn a_continuation_with_a_conversation_is_listed() {
    let mut b = bare(ID_B);
    b.meta.messages = 1;
    let rows = rows(&[continued_into(ID_A, ID_B), b]);
    assert_eq!(ids(&rows), [ID_A, ID_B]);
    assert_eq!(rows[1].kind, Some(ProcessKind::Background));
    assert_eq!(rows[1].subagents, 2);
}

#[test]
fn only_another_conversation_makes_a_continuation() {
    // B names itself: not hidden.
    let rows = rows(&[history(ID_A), continued_into(ID_B, ID_B)]);
    assert_eq!(ids(&rows), [ID_A, ID_B]);
    // Nothing names B: listed as before (it has a job).
    assert_eq!(ids(&self::rows(&[history(ID_A), bare(ID_B)])), [ID_A, ID_B]);
}

#[test]
fn the_source_row_is_unaffected() {
    let row_a = |rows: Vec<Session>| rows.into_iter().find(|r| r.id == ID_A).unwrap();
    let plain = row_a(rows(&[history(ID_A)]));
    let source = row_a(rows(&[continued_into(ID_A, ID_B), bare(ID_B)]));
    assert_eq!(source, plain);
    // A continuation named by a file but never listed itself hides nothing else.
    let rows = run(&[continued_into(ID_A, ID_C), history(ID_B)], &[], &[]);
    assert_eq!(ids(&rows), [ID_A, ID_B]);
}

/// A's history, continued in B at `at`.
fn continued_at(at: Option<u64>) -> IndexedSession {
    let mut a = continued_into(ID_A, ID_B);
    a.meta.continued_at = at;
    a
}

/// A's row with `a` as its history and a live claim `claim`; its last hook event is a
/// `Stop` at [`T0`] with two subagents running.
fn source_row(a: IndexedSession, claim: RegistryEntry) -> Session {
    let mut hook = hook_record(ID_A, HookStatus::Done, T0);
    hook.subagents = 2;
    let rows = resolve(&Sources {
        history: &[a, bare(ID_B)],
        registry: &[(claim, Liveness::Alive)],
        tmux: &[],
        hooks: &[hook],
        jobs: &[],
        seen: &Seen::default(),
        labels: &Labels::default(),
        now_ms: T0 + 600_000,
    });
    rows.into_iter().find(|r| r.id == ID_A).unwrap()
}

/// [`source_row`] with an idle claim: the hook decides the status.
fn idle_source(a: IndexedSession) -> (Status, u32) {
    let row = source_row(a, entry(10, Some(ID_A)));
    (row.status, row.subagents)
}

#[test]
fn subagents_that_moved_on_with_the_continuation_no_longer_count() {
    // Continued three minutes after the last hook event.
    let row = source_row(continued_at(Some(T0 + 180_000)), entry(10, Some(ID_A)));
    assert_eq!(
        (row.status, row.since, row.subagents),
        (Status::Done, T0, 0)
    );
}

#[test]
fn a_continuation_at_the_time_of_the_last_hook_event_counts_as_moved_on() {
    assert_eq!(idle_source(continued_at(Some(T0))), (Status::Done, 0));
}

#[test]
fn a_hook_event_after_the_continuation_keeps_the_subagents() {
    assert_eq!(
        idle_source(continued_at(Some(T0 - 1))),
        (Status::Working, 2)
    );
}

#[test]
fn without_a_continuation_time_the_subagents_count() {
    assert_eq!(idle_source(history(ID_A)), (Status::Working, 2));
    // Continued, but the record's time did not parse.
    assert_eq!(idle_source(continued_at(None)), (Status::Working, 2));
}

#[test]
fn a_busy_registry_drops_the_moved_subagents_too() {
    let mut busy = entry(10, Some(ID_A));
    busy.status = Some("busy".to_string());
    busy.status_updated_at = Some(T0 + 1_000);
    let row = source_row(continued_at(Some(T0 + 180_000)), busy.clone());
    assert_eq!((row.status, row.subagents), (Status::Working, 0));
    let row = source_row(history(ID_A), busy);
    assert_eq!((row.status, row.subagents), (Status::Working, 2));
}
