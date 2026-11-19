//! A spare background worker (a `bg` entry with neither a job nor a history file) gets no
//! row; a background job, an interactive session and a stub a `bg` entry claims keep theirs.

use super::*;
use crate::jobs::JobState;

fn bg(pid: u32, id: &str) -> RegistryEntry {
    RegistryEntry {
        kind: ProcessKind::Background,
        ..entry(pid, Some(id))
    }
}

fn job(id: &str) -> Job {
    Job {
        job_id: "a1b2c3d4".to_string(),
        session_id: id.to_string(),
        state: JobState::Working,
        summary: None,
        updated_at: None,
    }
}

fn rows(
    history: &[IndexedSession],
    registry: &[(RegistryEntry, Liveness)],
    jobs: &[Job],
) -> Vec<String> {
    resolve(&Sources {
        history,
        registry,
        tmux: &[],
        hooks: &[],
        jobs,
        seen: &Seen::default(),
        labels: &Labels::default(),
        now_ms: T0,
    })
    .into_iter()
    .map(|row| row.id)
    .collect()
}

#[test]
fn a_spare_worker_gets_no_row() {
    for liveness in [Liveness::Alive, Liveness::Unknown] {
        let registry = [(bg(10, ID_A), liveness), (bg(11, ID_A), liveness)];
        assert!(rows(&[], &registry, &[]).is_empty(), "{liveness:?}");
    }
    // A job on another conversation does not make it one.
    let registry = [(bg(10, ID_A), Liveness::Alive)];
    assert_eq!(rows(&[history(ID_B)], &registry, &[job(ID_B)]), [ID_B]);
}

#[test]
fn a_background_job_is_listed() {
    let registry = [(bg(10, ID_A), Liveness::Alive)];
    // Claimed for a job: its state comes first, then its history file.
    assert_eq!(rows(&[], &registry, &[job(ID_A)]), [ID_A]);
    assert_eq!(rows(&[history(ID_A)], &registry, &[]), [ID_A]);
}

#[test]
fn an_interactive_session_without_history_is_listed() {
    let interactive = [(entry(10, Some(ID_A)), Liveness::Alive)];
    assert_eq!(rows(&[], &interactive, &[]), [ID_A]);
    // An interactive claim beside a `bg` one keeps the row too.
    let mixed = [
        (bg(10, ID_A), Liveness::Alive),
        (entry(11, Some(ID_A)), Liveness::Unknown),
    ];
    assert_eq!(rows(&[], &mixed, &[]), [ID_A]);
}
