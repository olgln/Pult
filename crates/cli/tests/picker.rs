//! Runs the real `pult` binary with no arguments: the picker. Here standard input is not a
//! terminal, so it explains that and starts nothing. A stand-in `tmux` first on `PATH`
//! records every call and answers with nothing; the user's tmux and terminal are never
//! touched.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

use pult_core::testing::TempDir;

#[test]
fn pult_alone_without_a_terminal_explains_and_starts_nothing() {
    let dir = TempDir::new("bin-picker");
    let (home, bin) = (dir.path().join("home"), dir.path().join("bin"));
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&bin).unwrap();
    let calls = dir.path().join("tmux-calls");
    let tmux = bin.join("tmux");
    let script = format!("#!/bin/sh\necho \"$*\" >> '{}'\nexit 0\n", calls.display());
    fs::write(&tmux, script).unwrap();
    fs::set_permissions(&tmux, fs::Permissions::from_mode(0o755)).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pult"))
        .current_dir(&home)
        .env("HOME", &home)
        .env("PATH", &bin)
        .env("TMUX_TMPDIR", &home)
        .env_remove("TMUX")
        .env_remove("TMUX_PANE")
        .stdin(Stdio::null())
        .output()
        .expect("failed to run pult");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "pult: Cannot show the picker: not a terminal. Use 'pult list' and 'pult attach'.\n"
    );
    let calls = fs::read_to_string(&calls).unwrap_or_default();
    for starts in ["new-session", "attach-session", "switch-client"] {
        assert!(!calls.contains(starts), "{calls}");
    }
}
