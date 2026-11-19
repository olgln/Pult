use super::{is_temp_name, temp_name, write_atomic};
use crate::testing::TempDir;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// The names in `dir`, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn mode_of(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o7777
}

#[test]
fn writes_a_new_file_with_the_mode() {
    let dir = TempDir::new("atomic-new");
    let path = dir.path().join("a.json");
    write_atomic(&path, b"{}\n", 0o600).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"{}\n");
    assert_eq!(mode_of(&path), 0o600);
    assert_eq!(names(dir.path()), ["a.json"], "no temporary file is left");
}

#[test]
fn replaces_an_existing_file_and_its_mode() {
    let dir = TempDir::new("atomic-replace");
    let path = dir.path().join("a.json");
    write_atomic(&path, b"old, longer text", 0o644).unwrap();
    assert_eq!(mode_of(&path), 0o644);
    write_atomic(&path, b"new", 0o600).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"new");
    assert_eq!(mode_of(&path), 0o600);
    assert_eq!(names(dir.path()), ["a.json"]);
}

#[test]
fn creates_missing_parent_folders() {
    let dir = TempDir::new("atomic-parent");
    let path = dir.path().join("one/two/a.json");
    write_atomic(&path, b"x", 0o600).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"x");
}

#[test]
fn fails_when_the_parent_cannot_be_created() {
    let dir = TempDir::new("atomic-parent-file");
    fs::write(dir.path().join("plain"), "a file, not a folder").unwrap();
    let err = write_atomic(&dir.path().join("plain/a.json"), b"x", 0o600).unwrap_err();
    assert_ne!(err.kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(names(dir.path()), ["plain"]);
}

#[test]
fn fails_on_a_path_without_a_file_name() {
    let dir = TempDir::new("atomic-no-name");
    let err = write_atomic(&dir.path().join(".."), b"x", 0o600).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    assert!(names(dir.path()).is_empty());
}

#[test]
fn removes_the_temporary_file_when_the_rename_fails() {
    let dir = TempDir::new("atomic-rename");
    let target = dir.path().join("a.json");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("inside"), "keeps the folder non-empty").unwrap();
    assert!(write_atomic(&target, b"x", 0o600).is_err());
    assert_eq!(names(dir.path()), ["a.json"], "only the folder is left");
    assert!(target.is_dir());
}

#[test]
fn removes_the_temporary_file_when_it_cannot_be_written() {
    let dir = TempDir::new("atomic-readonly");
    let locked = dir.path().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();
    let result = write_atomic(&locked.join("a.json"), b"x", 0o600);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(result.is_err());
    assert!(names(&locked).is_empty());
}

#[test]
fn temporary_names_are_hidden_unique_and_recognised() {
    let a = temp_name("s.json");
    let b = temp_name("s.json");
    assert_ne!(a, b);
    let pid = std::process::id().to_string();
    for name in [&a, &b] {
        assert!(name.starts_with(".s.json."), "{name}");
        assert!(name.ends_with(".tmp"), "{name}");
        assert!(name.contains(&pid), "{name}");
        assert!(is_temp_name(name));
    }
    assert!(!is_temp_name("s.json"));
    assert!(!is_temp_name("visible.tmp"));
    assert!(!is_temp_name(".hidden.json"));
}

#[test]
fn concurrent_writers_leave_one_whole_file() {
    let dir = TempDir::new("atomic-threads");
    let path = dir.path().join("a.json");
    let texts: Vec<String> = (0..8).map(|i| format!("{i}").repeat(4096)).collect();
    std::thread::scope(|scope| {
        for text in &texts {
            let path = &path;
            scope.spawn(move || {
                for _ in 0..20 {
                    write_atomic(path, text.as_bytes(), 0o600).unwrap();
                }
            });
        }
    });
    let written = fs::read_to_string(&path).unwrap();
    assert!(
        texts.contains(&written),
        "the file is one writer's text, whole"
    );
    assert_eq!(names(dir.path()), ["a.json"]);
}
