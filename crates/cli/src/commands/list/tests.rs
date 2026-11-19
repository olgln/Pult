//! Tests for `pult list`, run through the command line against a fake home.

use std::process::ExitCode;

use pult_core::sessions::{JobState, Paths, Place, Session, SessionJob, Status};

use crate::run::run;
use crate::test_support::{BASIC_ID, Broken, Home, JOB_ID, args, ctx, run_in};

#[test]
fn list_prints_one_line_per_session() {
    let home = Home::with_sessions();
    let (code, out, err) = run_in(Some(home.path()), &["list"]);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    let job = lines
        .iter()
        .find(|l| l.contains("nightly-job"))
        .expect("job line");
    assert!(job.starts_with("working      background  "), "{job}");
    assert!(job.ends_with("2023-11-14T22:23:20Z"), "{job}");
    let history = lines.iter().find(|l| **l != *job).unwrap();
    assert!(
        history.starts_with("not_running  -           "),
        "{history}"
    );
    assert!(history.contains("acme-api"), "{history}");
    // The cache is the only thing written.
    assert!(home.path().join(".pult/cache/index.json").is_file());
}

#[test]
fn list_json_prints_the_sessions() {
    let home = Home::with_sessions();
    let (code, out, err) = run_in(Some(home.path()), &["list", "--json"]);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert!(out.ends_with("]\n"));
    let sessions: Vec<Session> = serde_json::from_str(&out).unwrap();
    assert_eq!(sessions.len(), 2);
    let job = sessions.iter().find(|s| s.id == JOB_ID).unwrap();
    assert_eq!(job.status, Status::Working);
    assert_eq!(job.place, Some(Place::Background));
    assert!(sessions.iter().any(|s| s.id == BASIC_ID));
}

#[test]
fn a_background_job_shows_in_json_only() {
    let home = Home::with_sessions();
    let (_, text_before, _) = run_in(Some(home.path()), &["list"]);
    let job_dir = Paths::from_home(home.path()).jobs_dir.join("a1b2c3d4");
    std::fs::create_dir_all(&job_dir).unwrap();
    let state = format!(r#"{{"state":"blocked","needs":"Approve it","sessionId":"{JOB_ID}"}}"#);
    std::fs::write(job_dir.join("state.json"), state).unwrap();

    let (code, text, err) = run_in(Some(home.path()), &["list"]);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert_eq!(text, text_before, "the text rows do not change");
    let (_, out, _) = run_in(Some(home.path()), &["list", "--json"]);
    let sessions: Vec<Session> = serde_json::from_str(&out).unwrap();
    let job = sessions.iter().find(|s| s.id == JOB_ID).unwrap();
    assert_eq!(
        job.job,
        Some(SessionJob {
            id: "a1b2c3d4".to_string(),
            state: JobState::Blocked,
            summary: Some("Approve it".to_string()),
        })
    );
    assert_eq!(job.status, Status::Working);
    let other = sessions.iter().find(|s| s.id == BASIC_ID).unwrap();
    assert_eq!(other.job, None);
    let raw: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(raw.as_array().unwrap().iter().any(|s| s["job"].is_null()));
}

#[test]
fn list_of_an_empty_home() {
    let home = Home::empty();
    assert_eq!(
        run_in(Some(home.path()), &["list"]),
        (ExitCode::SUCCESS, String::new(), String::new())
    );
    assert_eq!(
        run_in(Some(home.path()), &["list", "--json"]),
        (ExitCode::SUCCESS, "[]\n".to_string(), String::new())
    );
}

#[test]
fn list_without_home_fails() {
    let (code, out, err) = run_in(None, &["list"]);
    assert_eq!(code, ExitCode::FAILURE);
    assert!(out.is_empty());
    assert_eq!(err, "pult: HOME is not set\n");
}

#[test]
fn list_write_failure_is_reported_in_the_exit_code() {
    let home = Home::with_sessions();
    let mut err = Vec::new();
    for list in [&["list"][..], &["list", "--json"][..]] {
        assert_eq!(
            run(
                &args(list),
                &ctx(Some(home.path())),
                &mut std::io::empty(),
                &mut Broken,
                &mut err
            ),
            ExitCode::FAILURE
        );
    }
}
