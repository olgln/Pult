//! Tests for connecting to an opened session: the pure plan, and the runner against a
//! recording stand-in tmux.

use std::process::ExitCode;

use pult_core::launch::Opened;
use pult_core::testing::session_name as name;
use pult_core::tmux::Tmux;

use super::*;
use crate::test_support::{Broken, Call, FakeTmux};

fn attach(session: &str, started: bool) -> Opened {
    Opened::Attach {
        tmux_session: name(session),
        started,
    }
}

#[test]
fn outside_tmux_the_plan_attaches_this_terminal() {
    let tmux = Tmux::new("tmux").with_socket("s").unwrap();
    for started in [false, true] {
        assert_eq!(
            plan(&attach("pult-3", started), false, &tmux),
            Plan::Attach(tmux.attach_argv(&name("pult-3")))
        );
    }
}

#[test]
fn inside_tmux_the_plan_switches_the_client() {
    let tmux = Tmux::new("tmux");
    assert_eq!(
        plan(&attach("pult-3", true), true, &tmux),
        Plan::Switch(vec![
            "tmux".to_string(),
            "switch-client".to_string(),
            "-t".to_string(),
            "=pult-3".to_string(),
        ])
    );
}

#[test]
fn elsewhere_and_unknown_are_refused_with_their_message() {
    let tmux = Tmux::new("tmux");
    for inside in [false, true] {
        let elsewhere = Opened::Elsewhere {
            message: "It runs in another terminal.".to_string(),
        };
        assert_eq!(
            plan(&elsewhere, inside, &tmux),
            Plan::Refuse("It runs in another terminal.".to_string())
        );
        let unknown = Opened::Unknown {
            message: "Gone.".to_string(),
        };
        assert_eq!(
            plan(&unknown, inside, &tmux),
            Plan::Refuse("Gone.".to_string())
        );
    }
}

#[test]
fn attach_runs_tmux_without_the_nesting_variables() {
    let fake = FakeTmux::exiting(0);
    let mut err = Vec::new();
    let code = connect(&attach("pult-3", false), &fake.tmux(), false, &mut err);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(err.is_empty());
    assert_eq!(
        fake.calls(),
        [Call {
            args: ["-u", "attach-session", "-t", "=pult-3"]
                .map(String::from)
                .to_vec(),
            tmux_env: None,
        }]
    );
}

#[test]
fn switch_runs_tmux_with_this_process_environment() {
    let fake = FakeTmux::exiting(0);
    let mut err = Vec::new();
    let code = connect(&attach("pult-4", true), &fake.tmux(), true, &mut err);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(
        fake.calls(),
        [Call {
            args: ["switch-client", "-t", "=pult-4"]
                .map(String::from)
                .to_vec(),
            tmux_env: std::env::var("TMUX").ok(),
        }]
    );
}

#[test]
fn a_failing_tmux_fails_the_command() {
    let fake = FakeTmux::exiting(1);
    let mut err = Vec::new();
    for inside in [false, true] {
        assert_eq!(
            connect(&attach("pult-1", false), &fake.tmux(), inside, &mut err),
            ExitCode::FAILURE
        );
    }
    assert_eq!(fake.calls().len(), 2);
    // tmux says what went wrong itself.
    assert!(err.is_empty());
}

#[test]
fn a_missing_tmux_program_is_reported() {
    let tmux = Tmux::new("/nonexistent/tmux");
    let mut err = Vec::new();
    let code = connect(&attach("pult-1", false), &tmux, false, &mut err);
    assert_eq!(code, ExitCode::FAILURE);
    let err = String::from_utf8(err).unwrap();
    assert!(err.starts_with("pult: could not run tmux: "), "{err}");
}

#[test]
fn a_refusal_prints_the_message_and_fails() {
    let fake = FakeTmux::exiting(0);
    let mut err = Vec::new();
    let unknown = Opened::Unknown {
        message: "There is no Pult session pult-9.".to_string(),
    };
    assert_eq!(
        connect(&unknown, &fake.tmux(), false, &mut err),
        ExitCode::FAILURE
    );
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "pult: There is no Pult session pult-9.\n"
    );
    assert!(fake.calls().is_empty());
    assert_eq!(refuse("x", &mut Broken), ExitCode::FAILURE);
}

#[test]
fn other_calls_of_a_lone_fake_tmux_fail() {
    let fake = FakeTmux::exiting(0);
    let out = fake.tmux().run(&["list-sessions"]).unwrap();
    assert_eq!(out.status.code(), Some(99));
    assert!(fake.calls().is_empty());
}
