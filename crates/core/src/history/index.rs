//! The history index: every session file under a Claude Code projects folder, with the facts
//! `transcript::read_meta` finds in it, kept in an on-disk cache so an
//! unchanged file is never read twice.
//!
//! The scanned layout is `<projects>/<dashed-folder>/<session-id>.jsonl`. Only `*.jsonl`
//! files directly inside a project folder are sessions; deeper files (subagent transcripts)
//! and anything else are ignored. Nothing under the projects folder is ever written. How a
//! changed file is read again (whole, or only its appended part) lives in `scan`; the cache
//! file format in `cache`.
//!
//! The caller chooses both the projects folder and the cache file; this module knows no
//! default paths.

mod cache;
mod scan;

pub use scan::transcript_id;

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::transcript::TranscriptMeta;

/// One session history file and what it says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexedSession {
    /// The file stem: Claude Code's session id.
    pub session_id: String,
    /// The project folder name (the working folder with `/` turned into `-`).
    pub project_dir: String,
    /// The full path of the history file.
    pub path: PathBuf,
    /// File size in bytes when it was read.
    pub size: u64,
    /// Modification time when it was read, in milliseconds since the Unix epoch.
    pub mtime_ms: u64,
    /// What the file says about its session.
    pub meta: TranscriptMeta,
}

/// What one [`Index::refresh`] did, file by file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RefreshStats {
    /// Same size and time as cached: not opened.
    pub unchanged: usize,
    /// Not in the cache: read whole.
    pub added: usize,
    /// Grew: only the appended part was read.
    pub appended: usize,
    /// Changed in another way: read again from the start.
    pub reread: usize,
    /// In the cache but no longer on disk: dropped.
    pub removed: usize,
    /// Could not be opened or read: left out of the index this time. A project folder that
    /// cannot be listed, or an entry of the projects folder that cannot be inspected, counts
    /// as one.
    pub skipped: usize,
}

/// The sessions found by the last refresh (or loaded from the cache).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Index {
    sessions: Vec<IndexedSession>,
}

impl Index {
    /// Loads the cache. A missing, unreadable or corrupt cache, or one written in another
    /// format version, gives an empty index.
    pub fn load(cache_file: &Path) -> Index {
        let mut sessions = cache::load(cache_file);
        sort(&mut sessions);
        Index { sessions }
    }

    /// Rescans `projects_dir`, reading only what changed since the last scan. A missing
    /// folder gives an empty index; files and project folders that cannot be read are left
    /// out and counted as skipped. Fails only when `projects_dir` exists but cannot be listed, and then the index
    /// stays as it was.
    pub fn refresh(&mut self, projects_dir: &Path) -> io::Result<RefreshStats> {
        let (files, unreadable) = match scan::list_sessions(projects_dir) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => (Vec::new(), 0),
            other => other?,
        };
        let mut stats = RefreshStats {
            skipped: unreadable,
            ..RefreshStats::default()
        };
        let mut cached: HashMap<PathBuf, IndexedSession> = self
            .sessions
            .drain(..)
            .map(|session| (session.path.clone(), session))
            .collect();
        for found in files {
            let old = cached.remove(&found.path);
            match scan::update(found, old) {
                Some((session, outcome)) => {
                    *outcome.counter(&mut stats) += 1;
                    self.sessions.push(session);
                }
                None => stats.skipped += 1,
            }
        }
        stats.removed = cached.len();
        sort(&mut self.sessions);
        Ok(stats)
    }

    /// The indexed sessions, by project folder, then newest activity first, then id.
    pub fn sessions(&self) -> &[IndexedSession] {
        &self.sessions
    }

    /// Writes the cache atomically: a temporary file next to `cache_file`, then a rename.
    /// The folder of `cache_file` must exist.
    pub fn save(&self, cache_file: &Path) -> io::Result<()> {
        cache::save(cache_file, &self.sessions)
    }
}

fn sort(sessions: &mut [IndexedSession]) {
    sessions.sort_by(|a, b| {
        a.project_dir
            .cmp(&b.project_dir)
            .then_with(|| b.meta.last_timestamp.cmp(&a.meta.last_timestamp))
            .then_with(|| a.session_id.cmp(&b.session_id))
    });
}

#[cfg(test)]
mod tests;
