use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::foreign;
use crate::hooks::settings::*;
use crate::testing::{TempDir, names};

const STAMP: &str = "20261119-120000";

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o7777
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// A temp folder holding `settings.json` with `text`.
fn with_file(tag: &str, text: &str) -> (TempDir, PathBuf) {
    let dir = TempDir::new(tag);
    let path = dir.path().join("settings.json");
    fs::write(&path, text).unwrap();
    (dir, path)
}

fn backup_of(dir: &TempDir) -> PathBuf {
    fs::canonicalize(dir.path())
        .unwrap()
        .join(format!("settings.json.pult-backup-{STAMP}"))
}

#[test]
fn install_and_uninstall_round_trip_with_a_backup_each_time() {
    let (text, original) = foreign();
    let (dir, path) = with_file("settings-round-trip", &text);
    set_mode(&path, 0o640);

    let plan_in = plan(&path, Action::Install).unwrap();
    assert_eq!(plan_in.before, text);
    assert_eq!(plan_in.after, render(&install(&original).unwrap()));
    assert!(plan_in.changed());
    assert!(plan_in.diff().contains("+ "), "{}", plan_in.diff());
    assert!(!plan_in.diff().contains("- "), "{}", plan_in.diff());

    let backup = apply(&path, &plan_in, STAMP).unwrap();
    assert_eq!(backup, Some(backup_of(&dir)));
    assert_eq!(fs::read_to_string(backup_of(&dir)).unwrap(), text);
    assert_eq!(mode(&backup_of(&dir)), 0o640);
    assert_eq!(fs::read_to_string(&path).unwrap(), plan_in.after);
    assert_eq!(mode(&path), 0o640);
    assert_eq!(
        names(dir.path()),
        [
            "settings.json",
            &format!("settings.json.pult-backup-{STAMP}")
        ]
    );

    let plan_out = plan(&path, Action::Uninstall).unwrap();
    assert_eq!(plan_out.after, text, "byte for byte the original");
    apply(&path, &plan_out, "second").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(names(dir.path()).len(), 3, "two backups, no temp file");
}

#[test]
fn a_file_with_nothing_to_change_is_never_reformatted() {
    let (_dir, path) = with_file("settings-untouched", "{\"model\":\"m\"}");
    let plan_out = plan(&path, Action::Uninstall).unwrap();
    assert_eq!(plan_out.after, plan_out.before);
    assert!(!plan_out.changed());
    assert_eq!(plan_out.diff(), "");
    assert_eq!(apply(&path, &plan_out, STAMP).unwrap(), None);

    let compact = serde_json::to_string(&install(&json!({ "model": "m" })).unwrap()).unwrap();
    fs::write(&path, &compact).unwrap();
    let plan_in = plan(&path, Action::Install).unwrap();
    assert_eq!(plan_in.after, compact);
    assert_eq!(apply(&path, &plan_in, STAMP).unwrap(), None);
    assert_eq!(names(path.parent().unwrap()), ["settings.json"]);
}

#[test]
fn a_missing_file_is_created_without_a_backup() {
    let dir = TempDir::new("settings-missing");
    let path = dir.path().join("new/folder/settings.json");
    let plan_out = plan(&path, Action::Uninstall).unwrap();
    assert_eq!(
        (plan_out.before.as_str(), plan_out.after.as_str()),
        ("", "")
    );
    assert_eq!(apply(&path, &plan_out, STAMP).unwrap(), None);
    assert!(!dir.path().join("new").exists());

    let plan_in = plan(&path, Action::Install).unwrap();
    assert_eq!(plan_in.before, "");
    assert_eq!(plan_in.after, render(&install(&json!({})).unwrap()));
    assert_eq!(apply(&path, &plan_in, STAMP).unwrap(), None);
    assert_eq!(fs::read_to_string(&path).unwrap(), plan_in.after);
    assert_eq!(mode(&path), 0o600);
    assert_eq!(names(path.parent().unwrap()), ["settings.json"]);
}

#[test]
fn a_blank_file_reads_as_empty_settings() {
    let (dir, path) = with_file("settings-blank", " \n");
    let plan_in = plan(&path, Action::Install).unwrap();
    assert_eq!(plan_in.after, render(&install(&json!({})).unwrap()));
    apply(&path, &plan_in, STAMP).unwrap();
    assert_eq!(fs::read_to_string(backup_of(&dir)).unwrap(), " \n");
}

#[test]
fn invalid_json_is_never_overwritten() {
    let (_dir, path) = with_file("settings-invalid", "{ \"model\": ");
    let err = plan(&path, Action::Install).unwrap_err();
    assert!(matches!(err, FileError::Parse(_)), "{err:?}");
    assert!(
        err.to_string()
            .starts_with("the settings file is not valid JSON: ")
    );
    assert!(err.source().is_some());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ \"model\": ");
}

#[test]
fn a_shape_pult_refuses_is_an_edit_error() {
    let (_dir, path) = with_file("settings-shape", "{\"hooks\": []}");
    let err = plan(&path, Action::Uninstall).unwrap_err();
    assert!(matches!(err, FileError::Edit(EditError::HooksNotObject)));
    assert_eq!(
        err.to_string(),
        "cannot edit the settings: \"hooks\" in the settings is not an object"
    );
    assert!(err.source().is_some());
}

#[test]
fn an_unreadable_path_is_a_read_error() {
    let dir = TempDir::new("settings-unreadable");
    let err = plan(dir.path(), Action::Install).unwrap_err();
    assert!(matches!(err, FileError::Read(_)), "{err:?}");
    assert!(
        err.to_string()
            .starts_with("cannot read the settings file: ")
    );
    assert!(err.source().is_some());

    let path = dir.path().join("settings.json");
    let plan_in = plan(&path, Action::Install).unwrap();
    fs::create_dir(&path).unwrap();
    let err = apply(&path, &plan_in, STAMP).unwrap_err();
    assert!(matches!(err, FileError::Read(_)), "{err:?}");
}

#[test]
fn a_file_changed_after_the_plan_is_left_alone() {
    let (dir, path) = with_file("settings-meanwhile", "{}");
    let plan_in = plan(&path, Action::Install).unwrap();
    fs::write(&path, "{\"model\":\"m\"}").unwrap();
    let err = apply(&path, &plan_in, STAMP).unwrap_err();
    assert!(matches!(err, FileError::ChangedMeanwhile));
    assert_eq!(
        err.to_string(),
        "the settings file changed since it was read"
    );
    assert!(err.source().is_none());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{\"model\":\"m\"}");
    assert_eq!(names(dir.path()), ["settings.json"]);

    fs::remove_file(&path).unwrap();
    assert!(matches!(
        apply(&path, &plan_in, STAMP),
        Err(FileError::ChangedMeanwhile)
    ));
    assert!(!path.exists());

    let plan_new = plan(&path, Action::Install).unwrap();
    fs::write(&path, "{}").unwrap();
    assert!(matches!(
        apply(&path, &plan_new, STAMP),
        Err(FileError::ChangedMeanwhile)
    ));
}

#[test]
fn an_existing_backup_name_is_refused() {
    let (dir, path) = with_file("settings-backup-exists", "{}");
    fs::write(backup_of(&dir), "older backup").unwrap();
    let plan_in = plan(&path, Action::Install).unwrap();
    let err = apply(&path, &plan_in, STAMP).unwrap_err();
    match &err {
        FileError::BackupExists(at) => assert_eq!(at, &backup_of(&dir)),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(
        err.to_string(),
        format!("a backup already exists at {}", backup_of(&dir).display())
    );
    assert!(err.source().is_none());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
    assert_eq!(fs::read_to_string(backup_of(&dir)).unwrap(), "older backup");
}

#[test]
fn read_only_permissions_are_kept() {
    let (dir, path) = with_file("settings-read-only", "{}");
    set_mode(&path, 0o400);
    let plan_in = plan(&path, Action::Install).unwrap();
    apply(&path, &plan_in, STAMP).unwrap();
    assert_eq!(mode(&path), 0o400);
    assert_eq!(mode(&backup_of(&dir)), 0o400);
    assert_eq!(fs::read_to_string(&path).unwrap(), plan_in.after);
}

#[test]
fn a_folder_that_cannot_be_written_is_a_write_error() {
    let (dir, path) = with_file("settings-no-write", "{}");
    let missing = dir.path().join("missing.json");
    let plan_existing = plan(&path, Action::Install).unwrap();
    let plan_missing = plan(&missing, Action::Install).unwrap();
    set_mode(dir.path(), 0o500);
    let backup_err = apply(&path, &plan_existing, STAMP).unwrap_err();
    let replace_err = apply(&missing, &plan_missing, STAMP).unwrap_err();
    let left = names(dir.path());
    set_mode(dir.path(), 0o700);

    assert!(matches!(backup_err, FileError::Write(_)), "{backup_err:?}");
    assert!(
        matches!(replace_err, FileError::Write(_)),
        "{replace_err:?}"
    );
    assert!(
        replace_err
            .to_string()
            .starts_with("cannot write the settings file: ")
    );
    assert!(replace_err.source().is_some());
    assert_eq!(left, ["settings.json"]);
    assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
}

#[test]
fn a_symlinked_file_is_written_through_to_its_target() {
    let (dir, target) = with_file("settings-symlink", "{}");
    let link = dir.path().join("link.json");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let plan_in = plan(&link, Action::Install).unwrap();
    let backup = apply(&link, &plan_in, STAMP).unwrap();
    assert_eq!(backup, Some(backup_of(&dir)));
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), plan_in.after);
}

#[test]
fn the_backup_path_is_where_apply_puts_the_backup() {
    let (dir, target) = with_file("settings-backup-path", "{}");
    let link = dir.path().join("link.json");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let expected = backup_path(&link, STAMP);
    assert_eq!(expected, Some(backup_of(&dir)));
    let plan_in = plan(&link, Action::Install).unwrap();
    assert_eq!(apply(&link, &plan_in, STAMP).unwrap(), expected);
    // A file that does not exist has nothing to back up.
    assert_eq!(backup_path(&dir.path().join("missing.json"), STAMP), None);
}
