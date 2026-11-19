//! The private tmux server really is private, and is gone after the test; folder names.

use super::*;
use std::fs;
use std::time::Duration;

#[test]
fn servers_are_private_and_unique() {
    let a = PrivateServer::start();
    let b = PrivateServer::start();
    let (sa, sb) = (a.tmux().socket().unwrap(), b.tmux().socket().unwrap());
    assert!(sa.starts_with("pult-test-"), "{sa}");
    assert_ne!(sa, sb);
    assert!(a.dir().is_dir());
    assert!(a.tmux().list_sessions().unwrap().is_empty());
    assert!(a.socket_path.ends_with(sa));
}

#[test]
fn drop_kills_the_server_and_removes_the_folder() {
    let server = PrivateServer::start();
    let tmux = server.tmux().clone();
    let dir = server.dir().to_path_buf();
    let socket = server.socket_path.clone();
    assert!(
        server
            .query(&["new-session", "-d", "-s", "t", "sleep", "600"])
            .is_empty()
    );
    assert_eq!(
        server.query(&["display-message", "-p", "-t", "=t:", "#{session_name}"]),
        "t"
    );
    assert!(socket.exists(), "{socket:?}");
    drop(server);
    assert!(tmux.list_sessions().unwrap().is_empty());
    assert!(!dir.exists());
    assert!(!socket.exists());
}

#[test]
fn wait_until_gives_up_after_the_timeout() {
    let server = PrivateServer::start();
    assert!(server.wait_until(Duration::from_millis(10), || true));
    let mut calls = 0;
    assert!(!server.wait_until(Duration::from_millis(50), || {
        calls += 1;
        false
    }));
    assert!(calls >= 2);
}

#[test]
fn names_lists_a_folder_sorted() {
    let dir = TempDir::new("names");
    assert!(names(dir.path()).is_empty());
    fs::write(dir.path().join("b.json"), "").unwrap();
    fs::write(dir.path().join(".a.tmp"), "").unwrap();
    fs::create_dir(dir.path().join("c")).unwrap();
    assert_eq!(names(dir.path()), [".a.tmp", "b.json", "c"]);
}
