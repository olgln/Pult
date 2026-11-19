//! Replacing a file so that a reader sees either the old bytes or the new ones, never a part.
//!
//! The new bytes go to a hidden temporary file beside the target (`.<name>.<pid>-<n>.tmp`,
//! unique per process and call, so concurrent writers never share one), which is then
//! renamed over the target. A rename within one folder is atomic on the same file system.
//! Pult's own small JSON files are written with [`write_private`] and read back with
//! [`read_json_or_default`]. Other programs' files are read with [`read_small_file`], which
//! refuses folders, FIFOs and anything huge.

use serde::de::DeserializeOwned;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// Numbers the temporary files of this process.
static COUNTER: AtomicU64 = AtomicU64::new(0);

/// The ending of every temporary file [`write_atomic`] creates.
const TEMP_SUFFIX: &str = ".tmp";

/// Permissions of a file only the user may read and write.
const PRIVATE_MODE: u32 = 0o600;

/// Writes `bytes` to `path` atomically with exactly the Unix permissions `mode`, creating
/// the parent folder when it is missing. The temporary file is removed when anything fails.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the path names no file"))?;
    let parent = path.parent().unwrap_or(Path::new(""));
    fs::create_dir_all(parent)?;
    let tmp = parent.join(temp_name(&name.to_string_lossy()));
    let written = write_new(&tmp, bytes, mode).and_then(|()| fs::rename(&tmp, path));
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// Writes `text` and a final newline to `path` atomically, readable by the user only
/// (0600), creating the parent folder when it is missing.
pub(crate) fn write_private(path: &Path, mut text: String) -> io::Result<()> {
    text.push('\n');
    write_atomic(path, text.as_bytes(), PRIVATE_MODE)
}

/// The JSON value in the file `path`; the type's default when the file is missing,
/// unreadable or not valid JSON of that type.
pub(crate) fn read_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> T {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Reads a file of Claude Code's or Pult's, refusing anything that is not a regular file of
/// at most `max_bytes` (a folder, a FIFO that would block, something huge).
pub(crate) fn read_small_file(path: &Path, max_bytes: u64) -> io::Result<Vec<u8>> {
    let meta = fs::metadata(path)?;
    if !meta.is_file() || meta.len() > max_bytes {
        return Err(io::Error::other("not a small regular file"));
    }
    fs::read(path)
}

/// Whether `name` looks like one of [`write_atomic`]'s temporary files.
pub(crate) fn is_temp_name(name: &str) -> bool {
    name.starts_with('.') && name.ends_with(TEMP_SUFFIX)
}

/// A temporary file name for `name` that no other call, in any process, uses at once.
fn temp_name(name: &str) -> String {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(".{name}.{}-{n}{TEMP_SUFFIX}", std::process::id())
}

/// Creates `path` (failing if it exists) with `bytes` and exactly `mode`, synced to disk.
pub(crate) fn write_new(path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)?;
    file.set_permissions(fs::Permissions::from_mode(mode))?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests;
