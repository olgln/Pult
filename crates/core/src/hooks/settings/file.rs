//! Planning and carrying out an edit of a `settings.json` file: read and edit first, show
//! the change, then write it only if the file is still as it was read, after a backup.

use std::ffi::OsString;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::edit::{self, EditError};
use super::render::{diff, render};
use crate::atomic::write_atomic;

/// Permissions of a settings file Pult creates.
const NEW_FILE_MODE: u32 = 0o600;

/// What to do with Pult's hook entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Install,
    Uninstall,
}

/// The file's text now and after the edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The file as read; empty when it does not exist.
    pub before: String,
    /// The file as it would be written; equal to `before` when there is nothing to change.
    pub after: String,
}

impl Plan {
    /// Whether applying the plan would change the file.
    pub fn changed(&self) -> bool {
        self.before != self.after
    }

    /// The changed lines, as [`diff`] shows them; empty when nothing changes.
    pub fn diff(&self) -> String {
        diff(&self.before, &self.after)
    }
}

/// Why a settings file could not be planned or written. Nothing is written in any case.
#[derive(Debug)]
pub enum FileError {
    /// The file exists but could not be read.
    Read(io::Error),
    /// The file is not valid JSON; Pult never overwrites such a file.
    Parse(serde_json::Error),
    /// The JSON has a shape Pult refuses to edit.
    Edit(EditError),
    /// The file changed after the plan was made; make a new plan.
    ChangedMeanwhile,
    /// A backup with this name exists already; use another stamp.
    BackupExists(PathBuf),
    /// The backup or the new file could not be written.
    Write(io::Error),
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileError::Read(err) => write!(f, "cannot read the settings file: {err}"),
            FileError::Parse(err) => write!(f, "the settings file is not valid JSON: {err}"),
            FileError::Edit(err) => write!(f, "cannot edit the settings: {err}"),
            FileError::ChangedMeanwhile => {
                write!(f, "the settings file changed since it was read")
            }
            FileError::BackupExists(path) => {
                write!(f, "a backup already exists at {}", path.display())
            }
            FileError::Write(err) => write!(f, "cannot write the settings file: {err}"),
        }
    }
}

impl std::error::Error for FileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            FileError::Read(err) | FileError::Write(err) => Some(err),
            FileError::Parse(err) => Some(err),
            FileError::Edit(err) => Some(err),
            FileError::ChangedMeanwhile | FileError::BackupExists(_) => None,
        }
    }
}

/// Reads the settings at `path` and works out the text after `action`. A missing file, or
/// one holding only whitespace, reads as `{}`. When the edit changes nothing, `after` is
/// `before` exactly, so a file Pult has nothing to change in is never reformatted.
pub fn plan(path: &Path, action: Action) -> Result<Plan, FileError> {
    let before = read(path).map_err(FileError::Read)?.unwrap_or_default();
    let settings: Value = if before.trim().is_empty() {
        Value::Object(Default::default())
    } else {
        serde_json::from_str(&before).map_err(FileError::Parse)?
    };
    let edited = match action {
        Action::Install => edit::install(&settings),
        Action::Uninstall => edit::uninstall(&settings),
    }
    .map_err(FileError::Edit)?;
    let after = if edited == settings {
        before.clone()
    } else {
        render(&edited)
    };
    Ok(Plan { before, after })
}

/// Writes `plan.after` to `path`, if the plan changes anything and the file still holds
/// `plan.before` (a missing file counts as empty). The old file is first copied to
/// `<name>.pult-backup-<stamp>` beside it; the new text goes to a temporary file that is
/// renamed over the target, keeping the old file's permissions (0600 for a new one). A
/// symlinked settings file is written through to its target. Returns the backup's path.
pub fn apply(path: &Path, plan: &Plan, stamp: &str) -> Result<Option<PathBuf>, FileError> {
    if !plan.changed() {
        return Ok(None);
    }
    let current = read(path).map_err(FileError::Read)?;
    if current.as_deref().unwrap_or_default() != plan.before {
        return Err(FileError::ChangedMeanwhile);
    }
    let (target, mode) = match current {
        Some(_) => {
            let target = fs::canonicalize(path).map_err(FileError::Read)?;
            let meta = fs::metadata(&target).map_err(FileError::Read)?;
            (target, meta.permissions().mode() & 0o7777)
        }
        None => {
            let parent = path.parent().unwrap_or(Path::new(""));
            fs::create_dir_all(parent).map_err(FileError::Write)?;
            (path.to_path_buf(), NEW_FILE_MODE)
        }
    };
    let backup = match current {
        Some(text) => Some(back_up(&target, &text, stamp, mode)?),
        None => None,
    };
    write_atomic(&target, plan.after.as_bytes(), mode).map_err(FileError::Write)?;
    Ok(backup)
}

/// The file's text; `None` when it does not exist.
fn read(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

/// `target` with `suffix` appended to its file name.
fn sibling(target: &Path, suffix: &str) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(OsString::from(suffix));
    PathBuf::from(name)
}

fn back_up(target: &Path, text: &str, stamp: &str, mode: u32) -> Result<PathBuf, FileError> {
    let backup = sibling(target, &format!(".pult-backup-{stamp}"));
    match write_new(&backup, text, mode) {
        Ok(()) => Ok(backup),
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
            Err(FileError::BackupExists(backup))
        }
        Err(err) => Err(FileError::Write(err)),
    }
}

/// Creates `path` (failing if it exists) with `text` and exactly `mode`, synced to disk.
fn write_new(path: &Path, text: &str, mode: u32) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)?;
    file.set_permissions(fs::Permissions::from_mode(mode))?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}
