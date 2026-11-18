//! Runs the real `pult` binary.

use std::process::Command;

fn pult(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_pult"))
        .args(args)
        .output()
        .expect("failed to run pult")
}

#[test]
fn version_flag() {
    let out = pult(&["--version"]);
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("pult {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn no_arguments_prints_help() {
    let out = pult(&[]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Usage: pult"));
}

#[test]
fn unknown_argument_fails_with_2() {
    let out = pult(&["--nope"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown argument '--nope'"));
}

/// A fresh empty folder under the system temp folder, removed when dropped.
struct TempHome(std::path::PathBuf);

impl TempHome {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("pult-bin-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempHome(dir)
    }
}

impl Drop for TempHome {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn list_json_of_an_empty_home() {
    let home = TempHome::new("list");
    // TMUX_TMPDIR points tmux at a socket folder with no server, never the user's.
    let out = Command::new(env!("CARGO_BIN_EXE_pult"))
        .args(["list", "--json"])
        .env("HOME", &home.0)
        .env("TMUX_TMPDIR", &home.0)
        .env_remove("TMUX")
        .output()
        .expect("failed to run pult");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "[]\n");
}

#[test]
fn list_without_home_fails() {
    let out = Command::new(env!("CARGO_BIN_EXE_pult"))
        .arg("list")
        .env_remove("HOME")
        .output()
        .expect("failed to run pult");
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("HOME is not set"));
}
