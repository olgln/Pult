//! Where `claude` is looked for, and which candidate wins.

use std::fs;
use std::path::{Path, PathBuf};

use super::super::locate::{claude_candidates, first_executable};
use super::*;
use crate::testing::TempDir;

#[test]
fn claude_is_looked_for_in_path_then_the_usual_places() {
    let path = std::env::join_paths(["/a/bin", "relative/bin", "", "/b"]).unwrap();
    let home = Path::new("/h");
    let expected: Vec<PathBuf> = [
        "/a/bin/claude",
        "/b/claude",
        "/h/.local/bin/claude",
        "/h/.claude/local/claude",
        "/opt/homebrew/bin/claude",
        "/usr/local/bin/claude",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    assert_eq!(claude_candidates(Some(&path), home), expected);
    assert_eq!(claude_candidates(None, home), expected[2..]);
}

#[test]
fn the_first_executable_candidate_wins() {
    use std::os::unix::fs::PermissionsExt;
    let root = TempDir::new("locate");
    let (plain, folder, exe, later) = (
        root.path().join("one"),
        root.path().join("two"),
        root.path().join("three"),
        root.path().join("four"),
    );
    for dir in [&plain, &folder, &exe, &later] {
        fs::create_dir_all(dir).unwrap();
    }
    // Not executable; a folder named claude; then two executables.
    fs::write(plain.join("claude"), "").unwrap();
    fs::create_dir_all(folder.join("claude")).unwrap();
    for dir in [&exe, &later] {
        fs::write(dir.join("claude"), "#!/bin/sh\n").unwrap();
        fs::set_permissions(dir.join("claude"), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = std::env::join_paths([&plain, &folder, &exe, &later]).unwrap();
    assert_eq!(
        locate_claude(Some(&path), root.path()),
        Some(exe.join("claude"))
    );
    let none = [
        plain.join("claude"),
        folder.join("claude"),
        root.path().join("gone"),
    ];
    assert_eq!(first_executable(none), None);
    assert_eq!(
        first_executable([root.path().join("gone"), later.join("claude")]),
        Some(later.join("claude"))
    );
}
