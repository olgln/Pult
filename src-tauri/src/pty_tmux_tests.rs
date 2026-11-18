//! `pty.rs` + `pult_core::tmux` against a real, private tmux server: attach a client in a
//! PTY, type, read back, resize, close, and check that the session outlives the client.

use std::time::Duration;

use pult_core::testing::PrivateServer;
use pult_core::tmux::SessionName;

use crate::attach::client_env;
use crate::pty::{PtySession, Spawn, TermSize};
use crate::test_support::Recorder;

const WAIT: Duration = Duration::from_secs(5);

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|w| w.to_string()).collect()
}

/// A private server with one owned session running `command`.
fn server_with(name: &str, command: &[&str]) -> (PrivateServer, SessionName) {
    let server = PrivateServer::start();
    let name = SessionName::new(name).unwrap();
    server
        .tmux()
        .create_owned_session(&name, server.dir(), &words(command))
        .unwrap();
    (server, name)
}

fn attach(
    server: &PrivateServer,
    name: &SessionName,
    cols: u16,
    rows: u16,
) -> (PtySession, Recorder) {
    let rec = Recorder::default();
    let spec = Spawn {
        argv: server.tmux().attach_argv(name),
        cwd: Some(server.dir().to_path_buf()),
        env: client_env(None),
        env_remove: words(&["TMUX", "TMUX_PANE"]),
    };
    let pty = PtySession::spawn(&spec, TermSize::new(cols, rows).unwrap(), rec.sink()).unwrap();
    (pty, rec)
}

fn clients(server: &PrivateServer) -> String {
    server.query(&["list-clients", "-F", "#{client_width}x#{client_height}"])
}

fn pane(server: &PrivateServer, name: &SessionName) -> String {
    server.query(&["capture-pane", "-p", "-t", &name.window_target()])
}

#[test]
fn attach_type_read_back_resize_and_detach() {
    let (server, name) = server_with("pult-1", &["/bin/sh", "-i"]);
    let (pty, rec) = attach(&server, &name, 100, 30);
    assert!(
        server.wait_until(WAIT, || clients(&server) == "100x30"),
        "{}",
        clients(&server)
    );
    assert_eq!(server.tmux().list_sessions().unwrap()[0].attached, 1);

    pty.write(b"echo pult-$((40+2))\r").unwrap();
    assert!(server.wait_until(WAIT, || pane(&server, &name).contains("pult-42")));
    // The client draws the same text into our PTY.
    assert!(
        rec.wait_for(|r| r.text().contains("pult-42")),
        "{:?}",
        rec.text()
    );

    pty.resize(TermSize::new(140, 45).unwrap()).unwrap();
    assert!(server.wait_until(WAIT, || clients(&server) == "140x45"));
    // `window-size latest`: the window follows the client.
    let window = || {
        server.query(&[
            "display-message",
            "-p",
            "-t",
            &name.window_target(),
            "#{window_width}x#{window_height}",
        ])
    };
    assert!(
        server.wait_until(WAIT, || window() == "140x45"),
        "{}",
        window()
    );

    pty.close();
    assert!(rec.exited());
    assert!(server.wait_until(WAIT, || clients(&server).is_empty()));
    assert_eq!(server.tmux().has_session(&name), Ok(true));
    assert_eq!(server.tmux().list_sessions().unwrap()[0].attached, 0);
}

#[test]
fn closing_types_nothing_into_the_session() {
    // `cat` would print a stray newline and end on Ctrl-D, taking the session with it.
    let (server, name) = server_with("pult-1", &["/bin/cat", "-u"]);
    let (pty, _rec) = attach(&server, &name, 80, 24);
    assert!(server.wait_until(WAIT, || clients(&server) == "80x24"));
    pty.write(b"marker").unwrap();
    assert!(server.wait_until(WAIT, || pane(&server, &name).contains("marker")));
    let before = pane(&server, &name);

    pty.close();
    assert!(server.wait_until(WAIT, || clients(&server).is_empty()));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(server.tmux().has_session(&name), Ok(true));
    assert_eq!(pane(&server, &name), before);
}

#[test]
fn two_clients_and_one_detaches() {
    let (server, name) = server_with("pult-1", &["/bin/cat", "-u"]);
    let (first, _a) = attach(&server, &name, 80, 24);
    let (second, _b) = attach(&server, &name, 90, 20);
    assert!(server.wait_until(WAIT, || clients(&server).lines().count() == 2));
    second.close();
    assert!(
        server.wait_until(WAIT, || clients(&server) == "80x24"),
        "{}",
        clients(&server)
    );
    first.close();
    assert!(server.wait_until(WAIT, || clients(&server).is_empty()));
    assert_eq!(server.tmux().has_session(&name), Ok(true));
}

#[test]
fn the_stream_ends_when_the_session_ends() {
    let (server, name) = server_with("pult-1", &["/bin/sh", "-i"]);
    let (pty, rec) = attach(&server, &name, 80, 24);
    assert!(server.wait_until(WAIT, || clients(&server) == "80x24"));
    pty.write(b"exit\r").unwrap();
    assert!(rec.wait_for(|r| r.exited()));
    assert_eq!(server.tmux().has_session(&name), Ok(false));
    pty.close();
}

#[test]
fn utf8_round_trips_through_tmux() {
    let (server, name) = server_with("pult-1", &["/bin/sh", "-i"]);
    let (pty, rec) = attach(&server, &name, 100, 30);
    assert!(server.wait_until(WAIT, || clients(&server) == "100x30"));
    pty.write("echo 'привет мир'\r".as_bytes()).unwrap();
    assert!(
        rec.wait_for(|r| r.text().matches("привет мир").count() >= 2),
        "{:?}",
        rec.text()
    );
    pty.close();
}
