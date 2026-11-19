//! Tests for `pult list`, run through the command line against a fake home.

use std::process::ExitCode;

use pult_core::sessions::{Place, Session, Status};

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
