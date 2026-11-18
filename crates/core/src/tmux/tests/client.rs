//! The handle: socket names, argument vectors, errors, running tmux and finding it.

use std::path::{Path, PathBuf};

use super::*;
use crate::testing::TempDir;
use crate::tmux::client::{FALLBACK_DIRS, is_executable};

#[test]
fn socket_names_are_validated() {
    let t = Tmux::new("tmux");
    assert!(t.clone().with_socket("pult-test-1.2").is_ok());
    for bad in ["", "-x", "a/b", "a b", "../x"] {
        assert_eq!(
            t.clone().with_socket(bad),
            Err(TmuxError::InvalidSocket(bad.to_string())),
            "{bad:?}"
        );
    }
}

#[test]
fn argv_for_the_default_server() {
    let t = Tmux::new("/opt/x/tmux");
    assert_eq!(t.program(), Path::new("/opt/x/tmux"));
    assert_eq!(t.socket(), None);
    assert_eq!(t.argv(&["list-sessions"]), ["/opt/x/tmux", "list-sessions"]);
}

#[test]
fn argv_for_a_private_server_with_a_config() {
    let t = Tmux::new("tmux")
        .with_socket("pult-test-7")
        .unwrap()
        .with_config("/dev/null");
    assert_eq!(t.socket(), Some("pult-test-7"));
    assert_eq!(
        t.argv(&["has-session", "-t", "=a"]),
        [
            "tmux",
            "-L",
            "pult-test-7",
            "-f",
            "/dev/null",
            "has-session",
            "-t",
            "=a"
        ]
    );
}

#[test]
fn errors_explain_themselves() {
    assert_eq!(
        TmuxError::InvalidName("a b".into()).to_string(),
        "invalid tmux session name \"a b\""
    );
    assert_eq!(
        TmuxError::InvalidSocket("a/b".into()).to_string(),
        "invalid tmux socket name \"a/b\""
    );
    assert_eq!(
        TmuxError::InvalidPath("/w".into()).to_string(),
        "path is not UTF-8: /w"
    );
    assert_eq!(
        TmuxError::Spawn("not found".into()).to_string(),
        "could not run tmux: not found"
    );
    assert_eq!(
        TmuxError::Failed {
            command: "new-session".into(),
            stderr: "duplicate session: x\n".into()
        }
        .to_string(),
        "tmux new-session failed: duplicate session: x"
    );
}

#[test]
fn a_missing_binary_is_a_spawn_error() {
    let t = Tmux::new("/nonexistent/tmux");
    assert!(matches!(t.list_sessions(), Err(TmuxError::Spawn(_))));
    assert!(matches!(t.resume_tags(), Err(TmuxError::Spawn(_))));
    assert!(matches!(
        t.has_session(&name("x")),
        Err(TmuxError::Spawn(_))
    ));
}

#[test]
fn a_failing_binary_is_a_failed_error() {
    // `false` exits 1 with no output: not "no server", so list_sessions reports it.
    let t = Tmux::new("/usr/bin/false");
    assert_eq!(
        t.list_sessions(),
        Err(TmuxError::Failed {
            command: "list-sessions".into(),
            stderr: String::new()
        })
    );
    assert_eq!(t.has_session(&name("x")), Ok(false));
    assert!(t.run_ok(&[]).is_err());
}

#[test]
fn locates_tmux_in_path_first() {
    let temp = TempDir::new("locate");
    let dir = temp.path();
    let fake = dir.join("tmux");
    std::fs::write(&fake, "#!/bin/sh\n").unwrap();
    let path = std::env::join_paths([Path::new("/nonexistent"), dir]).unwrap();
    // Not executable yet: skipped in favour of the fallback folders.
    assert_ne!(locate(Some(&path)), Some(fake.clone()));
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(locate(Some(&path)), Some(fake));
}

#[test]
fn falls_back_to_the_usual_folders() {
    let found = locate(None);
    let in_fallback = |p: &PathBuf| FALLBACK_DIRS.iter().any(|d| p.starts_with(d));
    assert!(found.as_ref().is_none_or(in_fallback));
    assert!(!is_executable(Path::new("/nonexistent/tmux")));
    assert!(!is_executable(Path::new("/usr/bin")));
}
