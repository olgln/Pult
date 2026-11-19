//! Reads Claude Code's registry of running processes (`~/.claude/sessions/`).
//!
//! Every running Claude Code process writes one `<pid>.json` file there. The format is
//! internal and undocumented, so parsing is lenient: unknown fields are ignored, a field of
//! an unexpected type reads as absent, and a file that is not a JSON object is skipped.
//! Whether an entry's process still runs is decided in `liveness`.
//!
//! The same folder holds `<pid>.<hex>.key` files with secrets. This module never opens,
//! reads or stats them: the only files it opens are those whose name is exactly
//! `<digits>.json`, decided from the name alone (`pid_from_name`).

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Files larger than this are not registry entries (real ones are about 1 KiB).
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// What kind of Claude Code process wrote the entry; also the kind a session row shows
/// (re-exported as `sessions::ProcessKind`, mirrored by the UI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessKind {
    /// `interactive`: a terminal session.
    Interactive,
    /// `bg`: a background job.
    Background,
    /// Any other or missing value.
    Other,
}

impl ProcessKind {
    fn parse(raw: Option<&str>) -> ProcessKind {
        match raw {
            Some("interactive") => ProcessKind::Interactive,
            Some("bg") => ProcessKind::Background,
            _ => ProcessKind::Other,
        }
    }
}

/// Where in tmux the process runs, parsed from `session:@window.%pane`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmuxLocation {
    /// The session name, e.g. `work`.
    pub session: String,
    /// The window id with its `@`, e.g. `@3`.
    pub window: String,
    /// The pane id with its `%`, e.g. `%7`.
    pub pane: String,
}

impl TmuxLocation {
    /// Parses `session:@window.%pane`; anything else gives `None`. tmux forbids `:` and `.`
    /// in session names, so the split is unambiguous.
    pub fn parse(raw: &str) -> Option<TmuxLocation> {
        let (session, rest) = raw.split_once(':')?;
        let (window, pane) = rest.split_once('.')?;
        let is_id = |id: &str, sigil: char| {
            id.strip_prefix(sigil)
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        };
        if session.is_empty() || session.contains('.') || !is_id(window, '@') || !is_id(pane, '%') {
            return None;
        }
        Some(TmuxLocation {
            session: session.to_string(),
            window: window.to_string(),
            pane: pane.to_string(),
        })
    }
}

/// One `<pid>.json` file. Everything but the pid is optional.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryEntry {
    /// The pid from the file name; Claude Code names the file after its own pid.
    pub pid: u32,
    /// The `pid` field when it disagrees with the file name. Such an entry is inconsistent,
    /// and [`is_alive`](super::is_alive) answers [`Liveness::Unknown`](super::Liveness::Unknown)
    /// for it.
    pub conflicting_pid: Option<u32>,
    /// `procStart` as written (`ps -o lstart` text in UTC); see
    /// [`StartTime::parse_lstart`](super::StartTime::parse_lstart).
    pub proc_start: Option<String>,
    pub session_id: Option<String>,
    pub cwd: Option<String>,
    pub kind: ProcessKind,
    /// `status` as written: `busy`, `idle` or anything newer.
    pub status: Option<String>,
    /// `statusUpdatedAt`, milliseconds since the Unix epoch.
    pub status_updated_at: Option<u64>,
    pub name: Option<String>,
    /// `tmux`, absent outside tmux or when it does not parse.
    pub tmux: Option<TmuxLocation>,
    pub job_id: Option<String>,
    /// `updatedAt`, milliseconds since the Unix epoch.
    pub updated_at: Option<u64>,
}

impl RegistryEntry {
    /// Builds an entry from the file contents; `None` when they are not a JSON object.
    pub(super) fn parse(file_pid: u32, bytes: &[u8]) -> Option<RegistryEntry> {
        let map: Map<String, Value> = serde_json::from_slice(bytes).ok()?;
        let text = |key: &str| map.get(key).and_then(Value::as_str).map(str::to_string);
        let millis = |key: &str| map.get(key).and_then(Value::as_u64);
        let field_pid = map
            .get("pid")
            .and_then(Value::as_u64)
            .and_then(|p| u32::try_from(p).ok());
        Some(RegistryEntry {
            pid: file_pid,
            conflicting_pid: field_pid.filter(|&p| p != file_pid),
            proc_start: text("procStart"),
            session_id: text("sessionId"),
            cwd: text("cwd"),
            kind: ProcessKind::parse(map.get("kind").and_then(Value::as_str)),
            status: text("status"),
            status_updated_at: millis("statusUpdatedAt"),
            name: text("name"),
            tmux: map
                .get("tmux")
                .and_then(Value::as_str)
                .and_then(TmuxLocation::parse),
            job_id: text("jobId"),
            updated_at: millis("updatedAt"),
        })
    }
}

/// Whether `name` is the file name of a registry entry [`read_dir`] reads: `<pid>.json`
/// with a pid that is plain digits, fits a `u32` and is not 0. Decided from the name alone,
/// by the same rule [`read_dir`] uses before it opens a file.
pub fn is_entry_name(name: &str) -> bool {
    pid_from_name(OsStr::new(name)).is_some()
}

/// The pid in a file name of exactly `<digits>.json`, or `None` for any other name. This is
/// the only gate before a file is opened, so `<pid>.<hex>.key` secrets are never touched.
fn pid_from_name(name: &OsStr) -> Option<u32> {
    let digits = name.to_str()?.strip_suffix(".json")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|&pid| pid != 0)
}

/// Reads a registry file, refusing anything that is not a small regular file (a folder,
/// a FIFO that would block, something huge).
fn read_small_file(path: &Path) -> io::Result<Vec<u8>> {
    let meta = fs::metadata(path)?;
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return Err(io::Error::other("not a registry file"));
    }
    fs::read(path)
}

/// Reads every `<pid>.json` in `dir`, sorted by pid. A missing or unreadable folder gives
/// an empty list; files that cannot be read or parsed are skipped.
pub fn read_dir(dir: &Path) -> Vec<RegistryEntry> {
    read_dir_with(dir, read_small_file)
}

/// [`read_dir`] with the file opener passed in, so tests can see which files were opened.
/// The opener is only ever called for names that passed [`pid_from_name`].
fn read_dir_with(
    dir: &Path,
    mut open: impl FnMut(&Path) -> io::Result<Vec<u8>>,
) -> Vec<RegistryEntry> {
    let Ok(listing) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries: Vec<RegistryEntry> = listing
        .flatten()
        .filter_map(|item| {
            let pid = pid_from_name(&item.file_name())?;
            let bytes = open(&item.path()).ok()?;
            RegistryEntry::parse(pid, &bytes)
        })
        .collect();
    entries.sort_by_key(|e| e.pid);
    entries
}

#[cfg(test)]
pub(super) mod tests;
