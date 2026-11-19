//! "Remove": which rows may be removed, and `claude rm <job-id>` run with exactly those two
//! arguments, its output passed on as one line. Programs are stand-ins in a temp folder.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::{alive, not_running};
use crate::launch::{
    CLAUDE_NOT_FOUND, Launcher, NO_JOB, NOT_A_JOB_ID, NOT_STOPPED, REMOVED, removable_job, run_rm,
};
use crate::sessions::{JobState, Place, Session, SessionJob, SessionLiveness};
use crate::testing::{StandIn, TempDir};
use crate::tmux::Tmux;

const JOB: &str = "0c3f563e";

fn with_job(row: Session, job_id: &str) -> Session {
    Session {
        job: Some(SessionJob {
            id: job_id.to_string(),
            state: JobState::Done,
            summary: None,
        }),
        ..row
    }
}

/// An executable `sh` script with `body` in `dir`.
fn script(dir: &TempDir, name: &str, body: &str) -> String {
    let path: PathBuf = dir.path().join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.to_str().unwrap().to_string()
}

#[test]
fn only_a_stopped_row_with_a_job_may_be_removed() {
    assert_eq!(removable_job(&with_job(not_running(), JOB)), Ok(JOB));
    assert_eq!(removable_job(&not_running()), Err(NO_JOB));
    let live = with_job(alive(Place::Background, None), JOB);
    assert_eq!(removable_job(&live), Err(NOT_STOPPED));
    let unsure = Session {
        liveness: SessionLiveness::Unknown,
        ..with_job(not_running(), JOB)
    };
    assert_eq!(removable_job(&unsure), Err(NOT_STOPPED));
    for odd in ["--discard-unpushed", "../x", ""] {
        let row = with_job(not_running(), odd);
        assert_eq!(removable_job(&row), Err(NOT_A_JOB_ID), "{odd:?}");
    }
}

#[test]
fn claude_rm_gets_exactly_rm_and_the_job_id() {
    let tmp = TempDir::new("remove");
    let stand_in = StandIn::in_dir(tmp.path());
    let program = stand_in.install();
    let program = program.to_str().unwrap();
    assert_eq!(run_rm(program, JOB), Ok(format!("stand-in rm {JOB}")));
    let runs = stand_in.runs();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].args, ["rm", JOB]);

    // An id that reads as an option is never passed.
    assert_eq!(run_rm(program, "-x"), Err(NOT_A_JOB_ID.to_string()));
    assert_eq!(stand_in.runs().len(), 1);
}

#[test]
fn the_output_becomes_one_line_or_a_fallback() {
    let tmp = TempDir::new("remove");
    let ok = script(&tmp, "ok", "echo '  Session'; echo 'removed  ' >&2");
    assert_eq!(run_rm(&ok, JOB), Ok("Session removed".to_string()));
    let quiet = script(&tmp, "quiet", "exit 0");
    assert_eq!(run_rm(&quiet, JOB), Ok(REMOVED.to_string()));

    let missing = script(
        &tmp,
        "missing",
        "echo \"No session matching '$2'\" >&2; exit 1",
    );
    assert_eq!(
        run_rm(&missing, JOB),
        Err(format!("No session matching '{JOB}'"))
    );
    let silent = script(&tmp, "silent", "exit 3");
    assert_eq!(
        run_rm(&silent, JOB),
        Err("claude rm failed with exit code 3.".to_string())
    );
    let killed = script(&tmp, "killed", "kill -9 $$");
    assert_eq!(
        run_rm(&killed, JOB),
        Err("claude rm was stopped by a signal.".to_string())
    );
    let long = script(&tmp, "long", "printf 'x%.0s' $(seq 1 300); exit 1");
    let message = run_rm(&long, JOB).unwrap_err();
    assert_eq!(message.chars().count(), 201, "{message}");
    assert!(message.ends_with('…'), "{message}");

    let gone = tmp.path().join("no-such-program");
    let error = run_rm(gone.to_str().unwrap(), JOB).unwrap_err();
    assert!(error.starts_with("Cannot run claude rm: "), "{error}");
}

#[test]
fn the_launcher_removes_with_its_claude_and_refuses_the_rest() {
    let tmp = TempDir::new("remove");
    let stand_in = StandIn::in_dir(tmp.path());
    let program = stand_in.install();
    let tmux = Tmux::new("/nonexistent/tmux");
    let launcher = Launcher::new(tmux.clone())
        .with_program(program.to_str().unwrap())
        .unwrap();

    let live = with_job(alive(Place::Background, None), JOB);
    assert_eq!(launcher.remove(&live), Err(NOT_STOPPED.to_string()));
    assert_eq!(launcher.remove(&not_running()), Err(NO_JOB.to_string()));
    assert!(stand_in.runs().is_empty(), "nothing runs for a refused row");

    let stopped = with_job(not_running(), JOB);
    assert_eq!(launcher.remove(&stopped), Ok(format!("stand-in rm {JOB}")));
    assert_eq!(stand_in.runs()[0].args, ["rm", JOB]);

    let without = Launcher::new(tmux).without_program();
    assert_eq!(without.remove(&stopped), Err(CLAUDE_NOT_FOUND.to_string()));
    assert_eq!(stand_in.runs().len(), 1);
}
