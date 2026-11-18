//! `tmux.rs` against a real, private tmux server (see `testing.rs`): sessions are created
//! with the owned options, listed, matched exactly, and the user's server is never used.

use std::time::Duration;

use crate::testing::PrivateServer;
use crate::tmux::{SessionName, TmuxError};

fn name(s: &str) -> SessionName {
    SessionName::new(s).unwrap()
}

fn sleeper() -> Vec<String> {
    vec!["sleep".into(), "600".into()]
}

#[test]
fn no_server_means_no_sessions() {
    let server = PrivateServer::start();
    assert_eq!(server.tmux().list_sessions(), Ok(Vec::new()));
    assert_eq!(server.tmux().has_session(&name("pult-1")), Ok(false));
}

#[test]
fn creates_an_owned_session_with_its_options() {
    let server = PrivateServer::start();
    let tmux = server.tmux();
    let n = name("pult-1");
    tmux.create_owned_session(&n, server.dir(), &sleeper())
        .unwrap();
    assert_eq!(tmux.has_session(&n), Ok(true));

    let sessions = tmux.list_sessions().unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].name, "pult-1");
    assert_eq!(sessions[0].attached, 0);
    assert!(sessions[0].is_owned());

    let t = n.window_target();
    assert_eq!(
        server.query(&["show-options", "-v", "-t", &t, "@pult_owned"]),
        "1"
    );
    assert_eq!(
        server.query(&["show-options", "-v", "-t", &t, "status"]),
        "off"
    );
    assert_eq!(
        server.query(&["show-options", "-w", "-v", "-t", &t, "window-size"]),
        "latest"
    );
    // The working folder and the command are the ones asked for.
    let pane = server.query(&[
        "display-message",
        "-p",
        "-t",
        &t,
        "#{pane_current_path}|#{pane_start_command}",
    ]);
    let dir = server.dir().canonicalize().unwrap();
    assert!(
        pane.starts_with(&format!("{}|", dir.display())),
        "{pane} vs {dir:?}"
    );
    assert!(pane.contains("sleep"), "{pane}");
}

#[test]
fn options_stay_on_the_owned_session_only() {
    let server = PrivateServer::start();
    let tmux = server.tmux();
    server.query(&["new-session", "-d", "-s", "other", "sleep", "600"]);
    tmux.create_owned_session(&name("pult-2"), server.dir(), &sleeper())
        .unwrap();
    let other = name("other").window_target();
    assert_eq!(
        server.query(&["show-options", "-v", "-t", &other, "@pult_owned"]),
        ""
    );
    assert_eq!(server.query(&["show-options", "-g", "-v", "status"]), "on");

    let sessions = tmux.list_sessions().unwrap();
    let owned: Vec<_> = sessions.iter().filter(|s| s.is_owned()).collect();
    assert_eq!(owned.len(), 1);
    assert_eq!(owned[0].name, "pult-2");
}

#[test]
fn has_session_does_not_match_by_prefix() {
    let server = PrivateServer::start();
    let tmux = server.tmux();
    tmux.create_owned_session(&name("pult-dev"), server.dir(), &sleeper())
        .unwrap();
    assert_eq!(tmux.has_session(&name("pult-dev")), Ok(true));
    // A bare `-t pult` would find `pult-dev`; the exact target does not.
    assert_eq!(tmux.has_session(&name("pult")), Ok(false));
}

#[test]
fn a_duplicate_name_is_an_error() {
    let server = PrivateServer::start();
    let tmux = server.tmux();
    let n = name("pult-1");
    tmux.create_owned_session(&n, server.dir(), &sleeper())
        .unwrap();
    match tmux.create_owned_session(&n, server.dir(), &sleeper()) {
        Err(TmuxError::Failed { command, stderr }) => {
            assert_eq!(command, "new-session");
            assert!(stderr.contains("duplicate session"), "{stderr}");
        }
        other => panic!("expected a failure, got {other:?}"),
    }
}

#[test]
fn a_session_ends_with_its_command() {
    let server = PrivateServer::start();
    let tmux = server.tmux();
    let n = name("pult-1");
    tmux.create_owned_session(&n, server.dir(), &["sleep".into(), "0.1".into()])
        .unwrap();
    assert!(server.wait_until(Duration::from_secs(5), || tmux.has_session(&n) == Ok(false)));
}
