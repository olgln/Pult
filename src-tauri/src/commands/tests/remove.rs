//! `session_remove` over IPC: a stopped session's job is removed with `claude rm <job-id>`
//! and the changed list is sent at once; a live session, one without a job, one not listed
//! or a failing `claude rm` answer with a message and, but for the last, run nothing. The
//! `claude` here is a stand-in script in the temp home that records its arguments.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use pult_core::launch::{NO_JOB, NOT_LISTED, NOT_STOPPED};
use pult_core::tmux::Tmux;

use tauri::WebviewWindow;
use tauri::test::MockRuntime;

use super::setup::{ID_A, ID_B};
use super::window_with;
use crate::app::launcher_for;
use crate::sessions::SessionFeed;
use crate::terminal::Attach;
use crate::test_support::{TempHome, recording_subscriber};

const ID_C: &str = "cccccccc-0000-4000-8000-000000000003";
const JOB_A: &str = "0c3f563e";
const JOB_B: &str = "1d4a6b7c";

/// A stand-in `claude` that appends its arguments to `<home>/rm-args` and runs `body`.
fn claude(home: &TempHome, body: &str) -> PathBuf {
    let path = home.path().join("claude");
    let log = home.path().join("rm-args");
    let script = format!("#!/bin/sh\necho \"$@\" >> '{}'\n{body}\n", log.display());
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// Every argument list the stand-in got, one line each.
fn calls(home: &TempHome) -> Vec<String> {
    let text = std::fs::read_to_string(home.path().join("rm-args")).unwrap_or_default();
    text.lines().map(str::to_string).collect()
}

/// A home with stopped `ID_A` on job `JOB_A`, live `ID_B` on job `JOB_B` and stopped
/// `ID_C` with no job.
fn home() -> TempHome {
    let home = TempHome::empty();
    let cwd = home.path().join("project");
    std::fs::create_dir_all(&cwd).unwrap();
    for id in [ID_A, ID_B, ID_C] {
        home.add_history(id, &cwd);
    }
    home.add_live_entry(ID_B);
    for (job, id) in [(JOB_A, ID_A), (JOB_B, ID_B)] {
        home.add_job(job, &json!({ "state": "done", "sessionId": id }));
    }
    home
}

fn remove(w: &WebviewWindow<MockRuntime>, id: &str) -> Result<Value, Value> {
    super::invoke(w, "session_remove", json!({ "id": id }))
}

/// A mock window on `feed` whose launcher runs `claude`; tmux does not exist.
fn window(
    feed: &SessionFeed,
    home: &TempHome,
    claude: &Path,
) -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let tmux = Tmux::new("/nonexistent/tmux");
    let attach = Attach {
        tmux: tmux.clone(),
        home: home.path().to_path_buf(),
    };
    window_with(attach, launcher_for(tmux, Some(claude)), feed.clone())
}

#[test]
fn removing_a_stopped_job_runs_claude_rm_and_pushes_the_list() {
    let home = home();
    let jobs = home.paths().jobs_dir;
    let program = claude(
        &home,
        &format!("rm -r '{}'/\"$2\"\necho 'Session removed'", jobs.display()),
    );
    let feed = SessionFeed::new(home.paths(), None);
    let (_app, w) = window(&feed, &home, &program);
    let (sub, lists) = recording_subscriber();
    feed.subscribe(sub);
    let job = lists.row(ID_A).and_then(|row| row.job).expect("the job");
    assert_eq!(job.id, JOB_A);

    assert_eq!(remove(&w, ID_A), Ok(json!("Session removed")));
    assert_eq!(calls(&home), [format!("rm {JOB_A}")]);
    assert!(!jobs.join(JOB_A).exists());
    assert_eq!(lists.len(), 2, "the changed list is sent at once");
    let row = lists.row(ID_A).expect("the conversation stays");
    assert_eq!(row.job, None);
}

#[test]
fn a_live_session_one_without_a_job_or_not_listed_runs_nothing() {
    let home = home();
    let program = claude(&home, "echo 'Session removed'");
    let (_app, w) = window(&SessionFeed::new(home.paths(), None), &home, &program);
    assert_eq!(remove(&w, ID_B), Err(json!(NOT_STOPPED)));
    assert_eq!(remove(&w, ID_C), Err(json!(NO_JOB)));
    assert_eq!(
        remove(&w, "dddddddd-0000-4000-8000-000000000004"),
        Err(json!(NOT_LISTED))
    );
    assert!(calls(&home).is_empty(), "{:?}", calls(&home));
}

#[test]
fn a_failing_claude_rm_answers_with_its_message() {
    let home = home();
    let program = claude(&home, "echo \"No session matching '$2'\" >&2\nexit 1");
    let (_app, w) = window(&SessionFeed::new(home.paths(), None), &home, &program);
    assert_eq!(
        remove(&w, ID_A),
        Err(json!(format!("No session matching '{JOB_A}'")))
    );
    assert_eq!(calls(&home), [format!("rm {JOB_A}")]);
    assert!(home.paths().jobs_dir.join(JOB_A).exists());
}
