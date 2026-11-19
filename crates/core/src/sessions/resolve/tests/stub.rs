//! A history file with no conversation in it makes a row only while something may run it.

use super::*;
use crate::hooks::state::HookStatus;
use crate::jobs::JobState;
use crate::testing::hook_record;

/// A history file holding only titles: no `user` or `assistant` record, no folder.
fn stub(id: &str) -> IndexedSession {
    let mut h = history(id);
    h.meta = TranscriptMeta {
        custom_title: Some("acme nightly".to_string()),
        records: 2,
        ..TranscriptMeta::default()
    };
    h
}

fn ids(rows: &[Session]) -> Vec<&str> {
    rows.iter().map(|r| r.id.as_str()).collect()
}

#[test]
fn a_stub_nothing_runs_is_left_out() {
    let rows = run(&[stub(ID_A), history(ID_B)], &[], &[]);
    assert_eq!(ids(&rows), [ID_B]);
    // A dead registry entry claims nothing.
    let dead = [(entry(10, Some(ID_A)), Liveness::Dead)];
    assert!(run(&[stub(ID_A)], &dead, &[]).is_empty());
}

#[test]
fn a_stub_a_process_may_run_is_listed() {
    for liveness in [Liveness::Alive, Liveness::Unknown] {
        let rows = run(&[stub(ID_A)], &[(entry(10, Some(ID_A)), liveness)], &[]);
        assert_eq!(ids(&rows), [ID_A], "{liveness:?}");
        assert_eq!(rows[0].title, "acme nightly");
    }
    // A live process with no history file at all is listed too.
    let rows = run(&[], &[(entry(10, Some(ID_C)), Liveness::Alive)], &[]);
    assert_eq!(ids(&rows), [ID_C]);
}

#[test]
fn a_stub_with_a_recent_hook_record_is_listed() {
    let hooks = [hook_record(ID_A, HookStatus::Working, T0)];
    let at = |now_ms: u64| {
        resolve(&Sources {
            history: &[stub(ID_A)],
            registry: &[],
            tmux: &[],
            hooks: &hooks,
            jobs: &[],
            seen: &Seen::default(),
            labels: &Labels::default(),
            now_ms,
        })
    };
    let rows = at(T0 + 1_000);
    assert_eq!(ids(&rows), [ID_A]);
    assert_eq!(rows[0].liveness, SessionLiveness::Unknown);
    assert!(at(T0 + RECENT_HOOK_MS).is_empty());
}

#[test]
fn a_stub_a_job_is_on_is_listed() {
    let jobs = [Job {
        job_id: "a1b2c3d4".to_string(),
        session_id: ID_A.to_string(),
        state: JobState::Done,
        summary: None,
        updated_at: None,
    }];
    let rows = resolve(&Sources {
        history: &[stub(ID_A)],
        registry: &[],
        tmux: &[],
        hooks: &[],
        jobs: &jobs,
        seen: &Seen::default(),
        labels: &Labels::default(),
        now_ms: T0,
    });
    assert_eq!(ids(&rows), [ID_A]);
    assert_eq!(rows[0].liveness, SessionLiveness::NotRunning);
}

#[test]
fn one_message_is_enough_to_be_listed() {
    let mut h = stub(ID_A);
    h.meta.messages = 1;
    assert_eq!(ids(&run(&[h], &[], &[])), [ID_A]);
}
