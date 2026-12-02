//! Runs the real `pult` binary; `pult` alone (the picker) is in `picker.rs`.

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
fn help_flag_prints_help() {
    let out = pult(&["--help"]);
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

/// Every file and folder under `dir`, relative to it, sorted.
fn listing(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(next) = todo.pop() {
        for entry in std::fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            found.push(path.strip_prefix(dir).unwrap().to_path_buf());
            if path.is_dir() {
                todo.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn hook_records_the_event_silently() {
    use std::io::Write;
    let home = TempHome::new("hook");
    let event =
        std::fs::read(pult_core::testing::fixture("hooks/user_prompt_submit.json")).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_pult"))
        .args(["hook", "ignored-argument"])
        .env("HOME", &home.0)
        .env("TMUX_PANE", "%3")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("failed to run pult");
    child.stdin.take().unwrap().write_all(&event).unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    assert!(out.stderr.is_empty());
    let record = home
        .0
        .join(".pult/state/00000000-0000-4000-8000-00000000c0de.json");
    let text = std::fs::read_to_string(record).unwrap();
    assert!(text.contains("\"UserPromptSubmit\""), "{text}");
    assert!(text.contains("\"%3\""), "{text}");
    assert!(!text.contains("SECRET-PROMPT"), "{text}");
}

#[test]
fn hooks_install_without_yes_writes_nothing() {
    let home = TempHome::new("hooks-dry-run");
    let out = Command::new(env!("CARGO_BIN_EXE_pult"))
        .args(["hooks", "install"])
        .env("HOME", &home.0)
        .output()
        .expect("failed to run pult");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("+ "), "{stdout}");
    assert!(
        stdout.ends_with("Nothing was written. Run 'pult hooks install --yes' to apply.\n"),
        "{stdout}"
    );
    assert!(listing(&home.0).is_empty(), "{:?}", listing(&home.0));
}
