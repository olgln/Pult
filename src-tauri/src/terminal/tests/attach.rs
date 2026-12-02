//! The attach client: its environment, finding tmux and home, and the PTY command for an
//! existing session on a private tmux server.

use std::path::PathBuf;

use pult_core::login_env::FALLBACK_LANG;
use pult_core::testing::{PrivateServer, session_name};
use pult_core::tmux::{Tmux, TmuxError};

use super::super::attach::{Attach, client_env};

#[test]
fn client_env_keeps_a_utf8_lang_and_fixes_others() {
    let env = client_env(Some("ru_RU.UTF-8"));
    assert_eq!(
        env,
        [
            ("TERM".to_string(), "xterm-256color".to_string()),
            ("COLORTERM".to_string(), "truecolor".to_string()),
            ("LANG".to_string(), "ru_RU.UTF-8".to_string()),
        ]
    );
    assert_eq!(client_env(Some("en_GB.utf8"))[2].1, "en_GB.utf8");
    assert_eq!(client_env(Some("C"))[2].1, FALLBACK_LANG);
    assert_eq!(client_env(None)[2].1, FALLBACK_LANG);
}

#[test]
fn new_finds_tmux_and_home_of_this_environment() {
    let attach = Attach::new(std::env::var_os("PATH").as_deref(), std::env::home_dir());
    assert!(attach.tmux.socket().is_none(), "must be the default server");
    assert!(attach.home.is_absolute());
}

#[test]
fn new_falls_back_without_tmux_or_home() {
    let empty = std::ffi::OsString::new();
    let attach = Attach::new(Some(&empty), None);
    assert_eq!(attach.home, PathBuf::from("/"));
    let program = attach.tmux.program();
    assert!(program == std::path::Path::new("tmux") || program.is_absolute());
}

#[test]
fn spawn_spec_attaches_to_an_existing_session_only() {
    let server = PrivateServer::start();
    let attach = Attach {
        tmux: server.tmux().clone(),
        home: server.dir().to_path_buf(),
    };
    assert_eq!(
        attach.spawn_spec("work").unwrap_err(),
        "The tmux session work does not exist."
    );
    // Any session may be attached to, not only Pult's own.
    server.query(&["new-session", "-d", "-s", "work", "/bin/sleep", "600"]);
    let spec = attach.spawn_spec("work").unwrap();
    assert_eq!(spec.argv, server.tmux().attach_argv(&session_name("work")));
    assert!(
        spec.argv
            .ends_with(&["-t".to_string(), "=work".to_string()])
    );
    assert_eq!(spec.cwd.as_deref(), Some(server.dir()));
    assert_eq!(spec.env_remove, ["TMUX", "TMUX_PANE"]);
    // Attaching created and changed nothing.
    let sessions = server.tmux().list_sessions().unwrap();
    assert_eq!(sessions.len(), 1);
    assert!(!sessions[0].is_owned());
}

#[test]
fn spawn_spec_refuses_bad_names_and_reports_tmux_errors() {
    let attach = Attach {
        tmux: Tmux::new("/nonexistent/tmux"),
        home: PathBuf::from("/"),
    };
    for bad in ["", "a:b", "=x", "-t", "a b"] {
        assert_eq!(
            attach.spawn_spec(bad).unwrap_err(),
            TmuxError::InvalidName(bad.into()).to_string()
        );
    }
    let error = attach.spawn_spec("pult-1").unwrap_err();
    assert!(error.starts_with("could not run tmux"), "{error}");
}
