//! A background job fills in `job` by conversation id and changes nothing else.

use super::*;
use crate::jobs::JobState;
use crate::sessions::model::SessionJob;

fn job(id: &str, state: JobState, summary: Option<&str>) -> Job {
    Job {
        job_id: format!("job{}", &id[id.len() - 4..]),
        session_id: id.to_string(),
        state,
        summary: summary.map(str::to_string),
        updated_at: Some(T0),
    }
}

fn with_jobs(
    history: &[IndexedSession],
    registry: &[(RegistryEntry, Liveness)],
    jobs: &[Job],
) -> Vec<Session> {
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
}

#[test]
fn a_job_is_attached_by_conversation_id() {
    let jobs = [
        job(ID_A, JobState::Blocked, Some("Approve the deploy")),
        job(ID_C, JobState::Done, None),
    ];
    let rows = with_jobs(&[history(ID_A), history(ID_B)], &[], &jobs);
    let without_jobs = run(&[history(ID_A), history(ID_B)], &[], &[]);
    assert_eq!(rows.len(), 2, "a job alone makes no row");
    let a = rows.iter().find(|r| r.id == ID_A).unwrap();
    assert_eq!(
        a.job,
        Some(SessionJob {
            id: "job0001".to_string(),
            state: JobState::Blocked,
            summary: Some("Approve the deploy".to_string()),
        })
    );
    let b = rows.iter().find(|r| r.id == ID_B).unwrap();
    assert_eq!(b.job, None);
    // Apart from `job`, the rows are the ones without jobs.
    let cleared: Vec<Session> = rows
        .into_iter()
        .map(|r| Session { job: None, ..r })
        .collect();
    assert_eq!(cleared, without_jobs);
}

#[test]
fn a_job_never_changes_status_or_liveness() {
    for state in [
        JobState::Working,
        JobState::Done,
        JobState::Blocked,
        JobState::Other,
    ] {
        let jobs = [job(ID_A, state, Some("busy"))];
        let stopped = &with_jobs(&[history(ID_A)], &[], &jobs)[0];
        assert_eq!(stopped.status, Status::NotRunning, "{state:?}");
        assert_eq!(stopped.liveness, SessionLiveness::NotRunning, "{state:?}");

        let mut busy = entry(4242, Some(ID_A));
        busy.status = Some("busy".to_string());
        let registry = [(busy, Liveness::Alive)];
        let live = &with_jobs(&[history(ID_A)], &registry, &jobs)[0];
        let plain = &run(&[history(ID_A)], &registry, &[])[0];
        assert_eq!(live.status, plain.status, "{state:?}");
        assert_eq!(live.liveness, plain.liveness, "{state:?}");
        assert_eq!(live.job.as_ref().map(|j| j.state), Some(state));
    }
}

#[test]
fn serializes_the_job_as_id_state_and_summary() {
    let jobs = [job(ID_A, JobState::Blocked, Some("Approve the deploy"))];
    let row = &with_jobs(&[history(ID_A)], &[], &jobs)[0];
    let json = serde_json::to_value(row).unwrap();
    assert_eq!(
        json["job"],
        serde_json::json!({"id": "job0001", "state": "blocked", "summary": "Approve the deploy"})
    );
    let jobs = [job(ID_A, JobState::Other, None)];
    let row = &with_jobs(&[history(ID_A)], &[], &jobs)[0];
    let json = serde_json::to_value(row).unwrap();
    assert_eq!(
        json["job"],
        serde_json::json!({"id": "job0001", "state": "other", "summary": null})
    );
    let back: Session = serde_json::from_value(json).unwrap();
    assert_eq!(&back, row);
}
