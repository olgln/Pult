//! Tests for `pult new`, run through the command line: a stand-in `claude` on a private tmux
//! server, the final attach to a recording stand-in tmux.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use pult_core::launch::CLAUDE_NOT_FOUND;
use pult_core::testing::{PrivateServer, StandIn, all_gone};

use crate::context::Context;
use crate::test_support::{FakeTmux, Home, ctx, run_in, run_with, tmux_ctx};

const REFUSED: &str =
    "pult: These flags would resume an existing conversation; open it from the list instead.\n";

/// A home with a project folder, the current folder and a stand-in `claude`.
fn home_with_project() -> (Home, PathBuf, StandIn) {
    let home = Home::empty();
    let project = home.path().join("project");
    fs::create_dir_all(&project).unwrap();
    let stand_in = StandIn::in_dir(home.path());
    stand_in.install();
    (home, project, stand_in)
}

#[test]
fn new_starts_claude_here_with_the_flags_after_dashes_and_attaches() {
    let (home, project, stand_in) = home_with_project();
    let server = PrivateServer::start();
    // Starts the private server with its own config before the fake tmux talks to it.
    server.query(&["new-session", "-d", "-s", "keep", "/bin/sleep", "600"]);
    let fake = FakeTmux::in_front_of(&server);
    let ctx = Context {
        cwd: Some(project.clone()),
        claude: Some(stand_in.program().to_path_buf()),
        ..tmux_ctx(home.path(), &server, &fake)
    };
    let list = ["new", "--", "--model", "a b;c", "--"];
    let (code, out, err) = run_with(&ctx, &list, &mut io::empty());
    assert_eq!(
        (code, out, err),
        (ExitCode::SUCCESS, String::new(), String::new())
    );
    let calls = fake.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].args[2..],
        ["-u", "attach-session", "-t", "=pult-1"]
    );
    let ran = server.wait_until(Duration::from_secs(5), || stand_in.runs().len() == 1);
    assert!(ran, "the stand-in did not run");
    let run = &stand_in.runs()[0];
    assert_eq!(run.args, ["--model", "a b;c", "--"]);
    assert_eq!(run.cwd, fs::canonicalize(&project).unwrap());
    let pids = stand_in.pids();
    drop(server);
    assert!(all_gone(&pids), "a stand-in still runs: {pids:?}");
}

#[test]
fn resume_flags_are_refused_and_nothing_starts() {
    let (home, project, stand_in) = home_with_project();
    let fake = FakeTmux::exiting(0);
    let ctx = Context {
        cwd: Some(project),
        claude: Some(stand_in.program().to_path_buf()),
        tmux: Some(fake.tmux()),
        ..ctx(Some(home.path()))
    };
    for flag in ["--resume", "-c", "--session-id=x"] {
        let (code, _, err) = run_with(&ctx, &["new", "--", flag], &mut io::empty());
        assert_eq!((code, err.as_str()), (ExitCode::FAILURE, REFUSED), "{flag}");
    }
    assert!(fake.calls().is_empty());
    assert!(stand_in.runs().is_empty());
}

#[test]
fn without_claude_or_a_current_folder_nothing_starts() {
    let (home, project, _) = home_with_project();
    let fake = FakeTmux::exiting(0);
    let base = || Context {
        cwd: Some(project.clone()),
        tmux: Some(fake.tmux()),
        ..ctx(Some(home.path()))
    };
    let (code, _, err) = run_with(&base(), &["new"], &mut io::empty());
    assert_eq!(
        (code, err),
        (ExitCode::FAILURE, format!("pult: {CLAUDE_NOT_FOUND}\n"))
    );
    let no_cwd = Context {
        cwd: None,
        ..base()
    };
    let (code, _, err) = run_with(&no_cwd, &["new"], &mut io::empty());
    assert_eq!(
        (code, err.as_str()),
        (ExitCode::FAILURE, "pult: Cannot read the current folder.\n")
    );
    assert!(fake.calls().is_empty());
}

#[test]
fn without_tmux_or_home_nothing_is_tried() {
    let home = Home::empty();
    let (code, _, err) = run_in(Some(home.path()), &["new"]);
    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(err, "pult: tmux not found. Install it: brew install tmux\n");
    let (code, _, err) = run_in(None, &["new", "--", "--model", "x"]);
    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(err, "pult: HOME is not set\n");
}

#[test]
fn an_argument_before_the_dashes_is_a_usage_error() {
    let (code, out, err) = run_in(None, &["new", "--model", "x"]);
    assert_eq!(code, ExitCode::from(2));
    assert!(out.is_empty());
    assert_eq!(
        err,
        "pult: unknown argument '--model'\nTry 'pult --help'.\n"
    );
}
