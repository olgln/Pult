//! `PtySession` with plain commands in a real PTY: output, input, resize, environment,
//! close and drop, and spawn failures.

use super::super::{PtyError, PtySession, Spawn};
use super::{size, spec};
use crate::test_support::{Recorder, words};

#[test]
fn streams_output_and_ends_with_exit() {
    let rec = Recorder::default();
    let pty =
        PtySession::spawn(&spec(&["/bin/echo", "hello pty"]), size(80, 24), rec.sink()).unwrap();
    assert!(pty.pid().is_some());
    assert!(rec.wait_for(Recorder::exited));
    assert!(rec.text().contains("hello pty"), "{:?}", rec.text());
    // Writing after the child is gone is accepted or refused, never a hang.
    let _ = pty.write(b"late");
    pty.close();
}

#[test]
fn input_reaches_the_child() {
    let rec = Recorder::default();
    let pty = PtySession::spawn(&spec(&["/bin/cat"]), size(80, 24), rec.sink()).unwrap();
    pty.write("ping привет\n".as_bytes()).unwrap();
    assert!(rec.wait_for(|r| r.text().matches("ping привет").count() >= 2));
    pty.close();
    assert!(rec.exited());
}

#[test]
fn resize_reaches_the_child() {
    let rec = Recorder::default();
    let script = "read x; stty size";
    let pty =
        PtySession::spawn(&spec(&["/bin/sh", "-c", script]), size(80, 24), rec.sink()).unwrap();
    pty.resize(size(132, 41)).unwrap();
    pty.write(b"\n").unwrap();
    assert!(rec.wait_for(|r| r.text().contains("41 132")));
    assert!(rec.wait_for(Recorder::exited));
    pty.close();
}

#[test]
fn cwd_and_environment_are_applied() {
    let rec = Recorder::default();
    let dir = std::env::temp_dir().canonicalize().unwrap();
    let spawn = Spawn {
        argv: words(&["/bin/sh", "-c", "echo \"[$PULT_T|${HOME-unset}|$(pwd)]\""]),
        cwd: Some(dir.clone()),
        env: vec![("PULT_T".into(), "set".into())],
        env_remove: vec!["HOME".into()],
    };
    let pty = PtySession::spawn(&spawn, size(200, 24), rec.sink()).unwrap();
    assert!(rec.wait_for(Recorder::exited));
    let expected = format!("[set|unset|{}]", dir.display());
    assert!(rec.text().contains(&expected), "{:?}", rec.text());
    pty.close();
}

#[test]
fn close_stops_a_long_running_child() {
    let rec = Recorder::default();
    let pty = PtySession::spawn(&spec(&["/bin/sleep", "600"]), size(80, 24), rec.sink()).unwrap();
    let pid = pty.pid().unwrap();
    pty.close();
    assert!(rec.exited());
    let alive = std::process::Command::new("/bin/kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(!alive.success(), "pid {pid} still alive");
}

#[test]
fn drop_closes_and_a_closed_pty_refuses_work() {
    let rec = Recorder::default();
    let mut pty =
        PtySession::spawn(&spec(&["/bin/sleep", "600"]), size(80, 24), rec.sink()).unwrap();
    assert!(format!("{pty:?}").contains("closed: false"));
    pty.shutdown();
    assert_eq!(pty.write(b"x"), Err(PtyError::Closed));
    assert_eq!(pty.resize(size(10, 10)), Err(PtyError::Closed));
    pty.shutdown();
    drop(pty);
    assert!(rec.exited());

    let rec = Recorder::default();
    let pty = PtySession::spawn(&spec(&["/bin/sleep", "600"]), size(80, 24), rec.sink()).unwrap();
    drop(pty);
    assert!(rec.exited());
}

#[test]
fn spawn_failures_are_reported() {
    let rec = Recorder::default();
    assert_eq!(
        PtySession::spawn(&Spawn::default(), size(80, 24), rec.sink()).unwrap_err(),
        PtyError::EmptyCommand
    );
    assert!(matches!(
        PtySession::spawn(&spec(&["/nonexistent/program"]), size(80, 24), rec.sink()),
        Err(PtyError::Spawn(_))
    ));
}
