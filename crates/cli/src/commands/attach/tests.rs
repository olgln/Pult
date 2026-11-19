//! Tests for `pult attach`, run through the command line against a fake home and a private
//! tmux server; the final attach or switch goes to a recording stand-in tmux.

use std::io;
use std::process::ExitCode;

use pult_core::launch::{ElsewhereReason, TargetError};
use pult_core::testing::{PrivateServer, session_name as name};

use crate::context::Context;
use crate::test_support::{Call, FakeTmux, Home, JOB_ID, run_in, run_with, tmux_ctx};

/// A private server with the owned session `pult-3`, and a recording tmux in front of it.
fn server_with_pult_3() -> (PrivateServer, FakeTmux) {
    let server = PrivateServer::start();
    let sleep = ["/bin/sleep".to_string(), "600".to_string()];
    server
        .tmux()
        .create_owned_session(&name("pult-3"), server.dir(), &sleep, None)
        .unwrap();
    let fake = FakeTmux::in_front_of(&server);
    (server, fake)
}

fn socket_args(server: &PrivateServer, rest: &[&str]) -> Vec<String> {
    let socket = server.tmux().socket().unwrap();
    ["-L", socket]
        .iter()
        .chain(rest)
        .map(|s| s.to_string())
        .collect()
}

#[test]
fn a_number_attaches_to_that_owned_session() {
    let home = Home::empty();
    let (server, fake) = server_with_pult_3();
    let ctx = tmux_ctx(home.path(), &server, &fake);
    let (code, out, err) = run_with(&ctx, &["attach", "3"], &mut io::empty());
    assert_eq!(
        (code, out, err),
        (ExitCode::SUCCESS, String::new(), String::new())
    );
    let args = socket_args(&server, &["-u", "attach-session", "-t", "=pult-3"]);
    assert_eq!(
        fake.calls(),
        [Call {
            args,
            tmux_env: None
        }]
    );
}

#[test]
fn inside_tmux_a_number_switches_the_client() {
    let home = Home::empty();
    let (server, fake) = server_with_pult_3();
    let ctx = Context {
        inside_tmux: true,
        ..tmux_ctx(home.path(), &server, &fake)
    };
    let (code, _, err) = run_with(&ctx, &["attach", "3"], &mut io::empty());
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    let calls = fake.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].args,
        socket_args(&server, &["switch-client", "-t", "=pult-3"])
    );
}

#[test]
fn an_unknown_number_connects_to_nothing() {
    let home = Home::empty();
    let (server, fake) = server_with_pult_3();
    let ctx = tmux_ctx(home.path(), &server, &fake);
    let (code, _, err) = run_with(&ctx, &["attach", "9"], &mut io::empty());
    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(err, "pult: There is no Pult session pult-9.\n");
    assert!(fake.calls().is_empty());
}

#[test]
fn a_bad_target_is_explained_before_anything_else() {
    let invalid = format!("pult: {}\n", TargetError::Invalid);
    for word in ["ab", "03", "-x", "a b;c"] {
        let (code, out, err) = run_in(None, &["attach", word]);
        assert_eq!(
            (code, out, &err),
            (ExitCode::FAILURE, String::new(), &invalid)
        );
    }
}

#[test]
fn an_id_prefix_that_matches_nothing_connects_to_nothing() {
    let home = Home::with_sessions();
    let (server, fake) = server_with_pult_3();
    let ctx = tmux_ctx(home.path(), &server, &fake);
    let (code, _, err) = run_with(&ctx, &["attach", "ffff"], &mut io::empty());
    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(err, "pult: No session matches this id.\n");
    assert!(fake.calls().is_empty());
}

#[test]
fn a_session_running_elsewhere_is_left_alone() {
    let home = Home::with_sessions();
    let (server, fake) = server_with_pult_3();
    let ctx = tmux_ctx(home.path(), &server, &fake);
    let (code, _, err) = run_with(&ctx, &["attach", JOB_ID], &mut io::empty());
    assert_eq!(code, ExitCode::FAILURE);
    let message = ElsewhereReason::BackgroundJob.message();
    assert_eq!(err, format!("pult: {message}\n"));
    assert!(fake.calls().is_empty());
    assert_eq!(
        server.query(&["list-sessions", "-F", "#{session_name}"]),
        "pult-3"
    );
}

#[test]
fn without_tmux_or_home_nothing_is_tried() {
    let home = Home::empty();
    let (code, _, err) = run_in(Some(home.path()), &["attach", "3"]);
    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(err, "pult: tmux not found. Install it: brew install tmux\n");
    let (code, _, err) = run_in(None, &["attach", "3"]);
    assert_eq!(code, ExitCode::FAILURE);
    assert_eq!(err, "pult: HOME is not set\n");
}
