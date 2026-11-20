//! Walking the projects folder and bringing one cached entry up to date.
//!
//! A cached entry is keyed by path, size and modification time. When a file only grew, just
//! the appended bytes are read and merged into the cached result: history files are
//! append-only JSON lines, so this is exact as long as the cached part ended on a line
//! boundary. That is checked on disk (the byte before the old size must be a newline, and an
//! append never changes it); a file that shrank, or whose cached part ended mid-line, is read
//! again from the start.

use std::fs::{self, DirEntry, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use super::{IndexedSession, RefreshStats};
use crate::history::transcript::{TranscriptMeta, merge, read_meta};
use crate::time::unix_ms;

/// A session file seen on disk, not read yet.
pub(super) struct Found {
    session_id: String,
    project_dir: String,
    pub(super) path: PathBuf,
    size: u64,
    mtime_ms: u64,
}

/// How a session's facts were obtained.
pub(super) enum Outcome {
    Unchanged,
    Added,
    Appended,
    Reread,
}

impl Outcome {
    /// The counter in `stats` this outcome adds to.
    pub(super) fn counter(self, stats: &mut RefreshStats) -> &mut usize {
        match self {
            Outcome::Unchanged => &mut stats.unchanged,
            Outcome::Added => &mut stats.added,
            Outcome::Appended => &mut stats.appended,
            Outcome::Reread => &mut stats.reread,
        }
    }
}

/// Every `<project>/<id>.jsonl` regular file under `projects_dir`, and how many entries of
/// `projects_dir` could not be inspected or were project folders that could not be listed.
/// Anything else that is not a project folder is ignored, as are entries of a project
/// folder that cannot be inspected.
pub(super) fn list_sessions(projects_dir: &Path) -> io::Result<(Vec<Found>, usize)> {
    let mut found = Vec::new();
    let mut unreadable = 0;
    for project in fs::read_dir(projects_dir)? {
        match list_project(project) {
            Ok(Some((name, entries))) => found.extend(
                entries
                    .flatten()
                    .filter_map(|entry| session_file(&name, &entry)),
            ),
            Ok(None) => {}
            Err(_) => unreadable += 1,
        }
    }
    Ok((found, unreadable))
}

/// The name and entries of a project folder; `Ok(None)` for anything that is not a folder
/// or whose name is not UTF-8, `Err` for an entry that cannot be inspected or a folder that
/// cannot be listed.
fn list_project(project: io::Result<DirEntry>) -> io::Result<Option<(String, fs::ReadDir)>> {
    let project = project?;
    if !project.file_type()?.is_dir() {
        return Ok(None);
    }
    let name = project.file_name().into_string().ok();
    name.map(|name| fs::read_dir(project.path()).map(|entries| (name, entries)))
        .transpose()
}

/// The session id in the file name of a transcript, `<id>.jsonl`; `None` for any other
/// name (including a bare `.jsonl` and a name that is not UTF-8).
pub fn transcript_id(path: &Path) -> Option<&str> {
    if path.extension()? != "jsonl" {
        return None;
    }
    path.file_stem()?.to_str()
}

/// A session file in a project folder; `None` for anything else.
fn session_file(project_dir: &str, entry: &DirEntry) -> Option<Found> {
    let path = entry.path();
    let session_id = transcript_id(&path)?.to_string();
    let info = entry.metadata().ok()?;
    if !info.is_file() {
        return None;
    }
    let mtime_ms = info.modified().ok().and_then(unix_ms).unwrap_or(0);
    Some(Found {
        session_id,
        project_dir: project_dir.to_string(),
        size: info.len(),
        mtime_ms,
        path,
    })
}

/// The up-to-date entry for a file, reading as little as possible; `None` when it cannot be
/// read.
pub(super) fn update(
    found: Found,
    old: Option<IndexedSession>,
) -> Option<(IndexedSession, Outcome)> {
    let (meta, outcome) = match old {
        Some(old) if old.size == found.size && old.mtime_ms == found.mtime_ms => {
            (old.meta, Outcome::Unchanged)
        }
        Some(old) if old.size > 0 && found.size > old.size => {
            match read_tail(&found.path, old.size, found.size).ok()? {
                Some(tail) => (merge(old.meta, tail), Outcome::Appended),
                None => (read_whole(&found.path, found.size).ok()?, Outcome::Reread),
            }
        }
        Some(_) => (read_whole(&found.path, found.size).ok()?, Outcome::Reread),
        None => (read_whole(&found.path, found.size).ok()?, Outcome::Added),
    };
    let session = IndexedSession {
        session_id: found.session_id,
        project_dir: found.project_dir,
        path: found.path,
        size: found.size,
        mtime_ms: found.mtime_ms,
        meta,
    };
    Some((session, outcome))
}

/// Reads the first `size` bytes (more may have been appended since the size was taken).
fn read_whole(path: &Path, size: u64) -> io::Result<TranscriptMeta> {
    read_meta(BufReader::new(File::open(path)?.take(size)))
}

/// Reads the bytes from `old_size` to `size`, or gives `None` when the byte before
/// `old_size` is not a newline (the cached part ended mid-line, or the file was rewritten).
fn read_tail(path: &Path, old_size: u64, size: u64) -> io::Result<Option<TranscriptMeta>> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(old_size - 1))?;
    let mut before = [0];
    file.read_exact(&mut before)?;
    if before != *b"\n" {
        return Ok(None);
    }
    read_meta(BufReader::new(file.take(size - old_size))).map(Some)
}
