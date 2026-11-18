//! The terminal commands, called directly and over IPC: open, type, resize and close on a
//! private tmux server; bad sizes, bad names and tmux errors; two terminals at once; links.

use serde_json::json;
use tauri::Manager;

use pult_core::testing::{PrivateServer, session_name};
use pult_core::tmux::Tmux;

use super::super::terminal::{
    open_link, terminal_close, terminal_open, terminal_resize, terminal_write,
};
use super::setup::{ID_A, Setup, WAIT, attached};
use super::{app_with, invoke};
use crate::terminal::{Attach, Terminals};
use crate::test_support::{exited, output, recording_channel, wait_until};

#[test]
fn terminal_commands_drive_a_tmux_session_end_to_end() {
    let server = PrivateServer::start();
    let app = app_with(Attach {
        tmux: server.tmux().clone(),
        home: server.dir().to_path_buf(),
    });
    server.query(&["new-session", "-d", "-s", "work", "/bin/sh"]);
    let (channel, messages) = recording_channel();
    let id = terminal_open(app.state(), app.state(), "work".into(), 90, 25, channel).unwrap();
    let target = "=work:";

    let clients = || server.query(&["list-clients", "-F", "#{client_width}x#{client_height}"]);
    assert!(server.wait_until(WAIT, || clients() == "90x25"));

    terminal_write(app.state(), id, "echo cmd-$((40+2))\r".into()).unwrap();
    assert!(server.wait_until(WAIT, || {
        server
            .query(&["capture-pane", "-p", "-t", target])
            .contains("cmd-42")
    }));
    assert!(server.wait_until(WAIT, || output(&messages).contains("cmd-42")));

    terminal_resize(app.state(), id, 120, 40).unwrap();
    assert!(server.wait_until(WAIT, || clients() == "120x40"));
    assert_eq!(
        terminal_resize(app.state(), id + 1, 80, 24),
        Err("the terminal is closed".to_string())
    );
    assert_eq!(
        terminal_resize(app.state(), id, 0, 40),
        Err("invalid terminal size 0x40".to_string())
    );

    terminal_close(app.state(), id);
    assert!(exited(&messages));
    assert!(server.wait_until(WAIT, || clients().is_empty()));
    assert!(server.tmux().has_session(&session_name("work")).unwrap());
    assert_eq!(
        terminal_write(app.state(), id, "x".into()),
        Err("the terminal is closed".to_string())
    );
}

#[test]
fn terminal_open_reports_bad_sizes_and_tmux_errors() {
    let app = app_with(Attach {
        tmux: Tmux::new("/nonexistent/tmux"),
        home: "/".into(),
    });
    let (channel, _) = recording_channel();
    assert_eq!(
        terminal_open(app.state(), app.state(), "work".into(), 0, 0, channel),
        Err("invalid terminal size 0x0".to_string())
    );
    let (channel, _) = recording_channel();
    let error =
        terminal_open(app.state(), app.state(), "work".into(), 80, 24, channel).unwrap_err();
    assert!(error.starts_with("could not run tmux"), "{error}");
}

#[test]
fn terminal_open_reports_spawn_errors() {
    // has-session "succeeds" (`true`), and `true` as an attach client is spawned fine
    // and exits at once: the stream ends with the exit message.
    let app = app_with(Attach {
        tmux: Tmux::new("/usr/bin/true"),
        home: "/".into(),
    });
    let (channel, messages) = recording_channel();
    let id = terminal_open(app.state(), app.state(), "work".into(), 80, 24, channel).unwrap();
    assert!(wait_until(|| exited(&messages)));
    terminal_close(app.state(), id);
}

#[test]
fn terminal_open_needs_an_existing_valid_session() {
    let s = Setup::new(false);
    let open = |name: &str| {
        let args =
            json!({ "tmuxSession": name, "cols": 80, "rows": 24, "onData": "__CHANNEL__:7" });
        invoke(&s.w, "terminal_open", args)
    };
    assert_eq!(
        open("pult-9"),
        Err(json!("The tmux session pult-9 does not exist."))
    );
    assert_eq!(
        open("=pult-9"),
        Err(json!("invalid tmux session name \"=pult-9\""))
    );
    assert!(open("a:b").is_err());
    assert_eq!(s.app.state::<Terminals>().len(), 0);
    assert!(s.sessions().is_empty(), "nothing is created");
    s.finish();
}

#[test]
fn two_terminals_are_open_at_once_and_each_gets_its_own_output() {
    let s = Setup::new(true);
    s.home.add_history(ID_A, &s.project());
    assert_eq!(s.open(ID_A), attached("pult-1", true));
    // An external session: attached to, never managed.
    s.server
        .query(&["new-session", "-d", "-s", "work", "/bin/cat"]);
    let (a, out_a) = s.terminal("pult-1");
    let (b, out_b) = s.terminal("work");
    assert_ne!(a, b);
    assert_eq!(s.app.state::<Terminals>().len(), 2);

    terminal_write(s.app.state(), a, "to-a\r".into()).unwrap();
    terminal_write(s.app.state(), b, "to-b\r".into()).unwrap();
    assert!(
        s.server
            .wait_until(WAIT, || output(&out_a).contains("to-a"))
    );
    assert!(
        s.server
            .wait_until(WAIT, || output(&out_b).contains("to-b"))
    );
    assert!(!output(&out_a).contains("to-b"));
    assert!(!output(&out_b).contains("to-a"));

    terminal_close(s.app.state(), a);
    assert!(exited(&out_a));
    terminal_write(s.app.state(), b, "still-b\r".into()).unwrap();
    assert!(
        s.server
            .wait_until(WAIT, || output(&out_b).contains("still-b"))
    );
    assert_eq!(s.sessions(), ["pult-1", "work"], "closing detaches only");
    s.finish();
}

#[test]
fn open_link_refuses_non_web_links() {
    assert!(
        open_link("file:///etc/hosts".into())
            .unwrap_err()
            .contains("not an http(s) link")
    );
}
