//! The history index: every session file under a Claude Code projects folder, with the facts
//! [`read_meta`] finds in it, kept in an on-disk cache so an unchanged file is never read
//! twice.
//!
//! The scanned layout is `<projects>/<dashed-folder>/<session-id>.jsonl`. Only `*.jsonl`
//! files directly inside a project folder are sessions; deeper files (subagent transcripts)
//! and anything else are ignored. Nothing under the projects folder is ever written.
//!
//! A cached entry is keyed by path, size and modification time. When a file only grew, just
//! the appended bytes are read and [`merge`]d into the cached result: history files are
//! append-only JSON lines, so this is exact as long as the cached part ended on a line
//! boundary. That is checked on disk (the byte before the old size must be a newline, and an
//! append never changes it); a file that shrank, or whose cached part ended mid-line, is read
//! again from the start.
//!
//! The caller chooses both the projects folder and the cache file; this module knows no
//! default paths.

use std::collections::HashMap;
use std::fs::{self, DirEntry, File};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::transcript::{TranscriptMeta, merge, read_meta};

/// Version of the cache file format. A cache with another version is ignored.
pub const CACHE_VERSION: u64 = 1;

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
    /// Could not be opened or read: left out of the index this time.
    pub skipped: usize,
}

/// The sessions found by the last refresh (or loaded from the cache).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Index {
    sessions: Vec<IndexedSession>,
}

#[derive(Serialize)]
struct CacheOut<'a> {
    version: u64,
    sessions: &'a [IndexedSession],
}

#[derive(Deserialize)]
struct CacheIn {
    sessions: Vec<IndexedSession>,
}

impl Index {
    /// Loads the cache. A missing, unreadable or corrupt cache, or one written in another
    /// format version, gives an empty index.
    pub fn load(cache_file: &Path) -> Index {
        let mut sessions = File::open(cache_file)
            .ok()
            .and_then(|file| serde_json::from_reader::<_, Value>(BufReader::new(file)).ok())
            .filter(|cache| cache.get("version").and_then(Value::as_u64) == Some(CACHE_VERSION))
            .and_then(|cache| serde_json::from_value::<CacheIn>(cache).ok())
            .map(|cache| cache.sessions)
            .unwrap_or_default();
        sort(&mut sessions);
        Index { sessions }
    }

    /// Rescans `projects_dir`, reading only what changed since the last scan. A missing
    /// folder gives an empty index; files and project folders that cannot be read are left
    /// out. Fails only when `projects_dir` exists but cannot be listed, and then the index
    /// stays as it was.
    pub fn refresh(&mut self, projects_dir: &Path) -> io::Result<RefreshStats> {
        let files = match list_sessions(projects_dir) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Vec::new(),
            other => other?,
        };
        let mut stats = RefreshStats::default();
        let mut cached: HashMap<PathBuf, IndexedSession> = self
            .sessions
            .drain(..)
            .map(|session| (session.path.clone(), session))
            .collect();
        for found in files {
            let old = cached.remove(&found.path);
            match update(found, old) {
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
        let mut tmp = cache_file.as_os_str().to_owned();
        tmp.push(format!(".{}.tmp", std::process::id()));
        let tmp = PathBuf::from(tmp);
        let written = write_cache(&tmp, &self.sessions).and_then(|()| fs::rename(&tmp, cache_file));
        if written.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        written
    }
}

fn write_cache(tmp: &Path, sessions: &[IndexedSession]) -> io::Result<()> {
    let mut out = BufWriter::new(File::create(tmp)?);
    let cache = CacheOut {
        version: CACHE_VERSION,
        sessions,
    };
    serde_json::to_writer(&mut out, &cache)?;
    out.flush()?;
    out.get_ref().sync_all()
}

/// A session file seen on disk, not read yet.
struct Found {
    session_id: String,
    project_dir: String,
    path: PathBuf,
    size: u64,
    mtime_ms: u64,
}

/// How a session's facts were obtained.
enum Outcome {
    Unchanged,
    Added,
    Appended,
    Reread,
}

impl Outcome {
    fn counter(self, stats: &mut RefreshStats) -> &mut usize {
        match self {
            Outcome::Unchanged => &mut stats.unchanged,
            Outcome::Added => &mut stats.added,
            Outcome::Appended => &mut stats.appended,
            Outcome::Reread => &mut stats.reread,
        }
    }
}

/// Every `<project>/<id>.jsonl` regular file under `projects_dir`. Project folders that
/// cannot be listed and entries that cannot be inspected are skipped.
fn list_sessions(projects_dir: &Path) -> io::Result<Vec<Found>> {
    Ok(fs::read_dir(projects_dir)?
        .flatten()
        .filter_map(|project| list_project(&project))
        .flat_map(|(name, entries)| {
            entries
                .flatten()
                .filter_map(move |entry| session_file(&name, &entry))
        })
        .collect())
}

/// The name and entries of a project folder; `None` for anything else.
fn list_project(project: &DirEntry) -> Option<(String, fs::ReadDir)> {
    if !project.file_type().ok()?.is_dir() {
        return None;
    }
    let name = project.file_name().into_string().ok()?;
    Some((name, fs::read_dir(project.path()).ok()?))
}

/// A session file in a project folder; `None` for anything else.
fn session_file(project_dir: &str, entry: &DirEntry) -> Option<Found> {
    let path = entry.path();
    if path.extension()? != "jsonl" {
        return None;
    }
    let session_id = path.file_stem()?.to_str()?.to_string();
    let info = entry.metadata().ok()?;
    if !info.is_file() {
        return None;
    }
    let modified = info.modified().ok();
    let since_epoch = modified.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    let mtime_ms = since_epoch.map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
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
fn update(found: Found, old: Option<IndexedSession>) -> Option<(IndexedSession, Outcome)> {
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

fn sort(sessions: &mut [IndexedSession]) {
    sessions.sort_by(|a, b| {
        a.project_dir
            .cmp(&b.project_dir)
            .then_with(|| b.meta.last_timestamp.cmp(&a.meta.last_timestamp))
            .then_with(|| a.session_id.cmp(&b.session_id))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::FileTimes;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, SystemTime};

    const BASIC: &str = include_str!("../tests/fixtures/transcripts/basic.jsonl");
    const RENAMED: &str = include_str!("../tests/fixtures/transcripts/renamed.jsonl");
    const MESSY: &str = include_str!("../tests/fixtures/transcripts/messy.jsonl");

    const PROJECT: &str = "-home-dev-acme-api";
    const ID_A: &str = "3f6c2b1e-8d4a-4c7e-9b2f-1a5d6e7c8b90";
    const ID_B: &str = "7a1e9c3d-2b5f-4e8a-8c6d-0f1b2a3c4d5e";
    const ID_C: &str = "c4d5e6f7-0a1b-4c2d-9e3f-5a6b7c8d9e0f";

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    /// A fresh folder under the system temp folder, removed when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir().join(format!("pult-index-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }

        fn projects(&self) -> PathBuf {
            self.0.join("projects")
        }

        fn cache(&self) -> PathBuf {
            self.0.join("index.json")
        }

        /// Writes `<projects>/<project>/<rel>` and returns its path.
        fn put(&self, project: &str, rel: &str, text: &str) -> PathBuf {
            let path = self.projects().join(project).join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn file(id: &str) -> String {
        format!("{id}.jsonl")
    }

    fn read(text: &str) -> TranscriptMeta {
        read_meta(text.as_bytes()).unwrap()
    }

    fn refresh(index: &mut Index, dir: &TempDir) -> RefreshStats {
        index.refresh(&dir.projects()).unwrap()
    }

    fn set_mtime(path: &Path, secs: u64) {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
        let file = File::options().write(true).open(path).unwrap();
        file.set_times(FileTimes::new().set_modified(time)).unwrap();
    }

    fn chmod(path: &Path, mode: u32) {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn ids(index: &Index) -> Vec<&str> {
        index
            .sessions()
            .iter()
            .map(|s| s.session_id.as_str())
            .collect()
    }

    #[test]
    fn finds_only_session_files_directly_in_project_folders() {
        let dir = TempDir::new();
        let path = dir.put(PROJECT, &file(ID_A), BASIC);
        dir.put(PROJECT, &format!("{ID_A}/subagents/agent-1.jsonl"), RENAMED);
        dir.put(PROJECT, "notes.txt", "hello");
        dir.put(PROJECT, "settings.json", "{}");
        dir.put(PROJECT, "jsonl", "{}");
        fs::create_dir_all(dir.projects().join(PROJECT).join("folder.jsonl")).unwrap();
        fs::write(dir.projects().join("stray.jsonl"), BASIC).unwrap();

        let mut index = Index::default();
        let stats = refresh(&mut index, &dir);
        assert_eq!(
            stats,
            RefreshStats {
                added: 1,
                ..RefreshStats::default()
            }
        );
        assert_eq!(index.sessions().len(), 1, "{:?}", index.sessions());
        let session = &index.sessions()[0];
        assert_eq!(session.session_id, ID_A);
        assert_eq!(session.project_dir, PROJECT);
        assert_eq!(session.path, path);
        assert_eq!(session.size, BASIC.len() as u64);
        assert!(session.mtime_ms > 0);
        assert_eq!(session.meta, read(BASIC));
    }

    #[test]
    fn unchanged_file_is_not_opened_again() {
        let dir = TempDir::new();
        let path = dir.put(PROJECT, &file(ID_A), BASIC);
        set_mtime(&path, 1_773_480_000);
        let mut index = Index::default();
        refresh(&mut index, &dir);
        let before = index.clone();

        // Same size and time, different content: the cached facts must stay.
        fs::write(&path, " ".repeat(BASIC.len())).unwrap();
        set_mtime(&path, 1_773_480_000);
        let stats = refresh(&mut index, &dir);
        assert_eq!(stats.unchanged, 1);
        assert_eq!(index, before);

        // Unreadable but unchanged: still not opened, so still listed.
        chmod(&path, 0o000);
        let stats = refresh(&mut index, &dir);
        chmod(&path, 0o644);
        assert_eq!(stats.unchanged, 1);
        assert_eq!(index, before);
    }

    #[test]
    fn appended_lines_are_read_alone_and_merged() {
        let dir = TempDir::new();
        let lines: Vec<&str> = BASIC.lines().collect();
        let cut = lines.len() / 2;
        let head = lines[..cut].join("\n") + "\n";
        let tail = lines[cut..].join("\n") + "\n";
        let path = dir.put(PROJECT, &file(ID_A), &head);
        let mut index = Index::default();
        refresh(&mut index, &dir);
        assert_eq!(index.sessions()[0].meta, read(&head));

        // Blank out the head (same size, newlines kept), then append: a whole re-read would
        // lose the first prompt, so keeping it proves only the tail was read.
        let blanked: String = head
            .chars()
            .map(|c| if c == '\n' { c } else { ' ' })
            .collect();
        fs::write(&path, blanked + &tail).unwrap();
        set_mtime(&path, 1_773_490_000);
        let stats = refresh(&mut index, &dir);
        assert_eq!(
            stats,
            RefreshStats {
                appended: 1,
                ..RefreshStats::default()
            }
        );
        let session = &index.sessions()[0];
        assert_eq!(session.meta, read(BASIC));
        assert!(session.meta.first_prompt.is_some());
        assert_eq!(session.size, BASIC.len() as u64);
    }

    #[test]
    fn cached_part_ending_mid_line_is_read_again() {
        let dir = TempDir::new();
        let split = BASIC.len() - 10;
        let path = dir.put(PROJECT, &file(ID_A), &BASIC[..split]);
        let mut index = Index::default();
        refresh(&mut index, &dir);
        let records = index.sessions()[0].meta.records;

        let mut out = File::options().append(true).open(&path).unwrap();
        out.write_all(&BASIC.as_bytes()[split..]).unwrap();
        drop(out);
        let stats = refresh(&mut index, &dir);
        assert_eq!(stats.reread, 1);
        assert_eq!(index.sessions()[0].meta, read(BASIC));
        assert_eq!(index.sessions()[0].meta.records, records + 1);
    }

    #[test]
    fn complete_last_line_without_newline_is_not_counted_twice() {
        let dir = TempDir::new();
        let text = BASIC.trim_end();
        let path = dir.put(PROJECT, &file(ID_A), text);
        let mut index = Index::default();
        refresh(&mut index, &dir);
        let line = "\n{\"type\":\"ai-title\",\"aiTitle\":\"Later title\"}\n";
        fs::write(&path, format!("{text}{line}")).unwrap();
        let stats = refresh(&mut index, &dir);
        assert_eq!(stats.reread, 1);
        let meta = &index.sessions()[0].meta;
        assert_eq!(meta.records, read(BASIC).records + 1);
        assert_eq!(meta.ai_title.as_deref(), Some("Later title"));
    }

    #[test]
    fn shrunk_rewritten_or_formerly_empty_files_are_read_again() {
        let dir = TempDir::new();
        let path = dir.put(PROJECT, &file(ID_A), BASIC);
        let empty = dir.put(PROJECT, &file(ID_B), "");
        let mut index = Index::default();
        refresh(&mut index, &dir);

        fs::write(&path, RENAMED).unwrap();
        fs::write(&empty, MESSY).unwrap();
        let stats = refresh(&mut index, &dir);
        assert_eq!(stats.reread, 2);
        let meta = |index: &Index, id: &str| {
            let found = index.sessions().iter().find(|s| s.session_id == id);
            found.unwrap().meta.clone()
        };
        assert_eq!(meta(&index, ID_A), read(RENAMED));
        assert_eq!(meta(&index, ID_B), read(MESSY));

        // Same size, new time: read again.
        fs::write(&path, " ".repeat(RENAMED.len())).unwrap();
        set_mtime(&path, 1_773_500_000);
        let stats = refresh(&mut index, &dir);
        assert_eq!(stats.reread, 1);
        assert_eq!(meta(&index, ID_A), TranscriptMeta::default());
    }

    #[test]
    fn deleted_files_are_dropped() {
        let dir = TempDir::new();
        let path = dir.put(PROJECT, &file(ID_A), BASIC);
        dir.put(PROJECT, &file(ID_B), RENAMED);
        let mut index = Index::default();
        refresh(&mut index, &dir);
        fs::remove_file(&path).unwrap();
        let stats = refresh(&mut index, &dir);
        assert_eq!(
            stats,
            RefreshStats {
                unchanged: 1,
                removed: 1,
                ..RefreshStats::default()
            }
        );
        assert_eq!(ids(&index), [ID_B]);
    }

    #[test]
    fn unreadable_files_and_folders_are_skipped() {
        let dir = TempDir::new();
        let locked = dir.put(PROJECT, &file(ID_A), BASIC);
        dir.put(PROJECT, &file(ID_B), RENAMED);
        dir.put("-home-dev-acme-web", &file(ID_C), MESSY);
        let locked_dir = dir.projects().join("-home-dev-acme-web");
        chmod(&locked, 0o000);
        chmod(&locked_dir, 0o000);
        let mut index = Index::default();
        let stats = refresh(&mut index, &dir);
        chmod(&locked_dir, 0o755);
        assert_eq!(stats.added, 1);
        assert_eq!(stats.skipped, 1);
        assert_eq!(ids(&index), [ID_B]);

        // A cached file that grew, or changed otherwise, and became unreadable is skipped too.
        chmod(&locked, 0o644);
        refresh(&mut index, &dir);
        assert_eq!(index.sessions().len(), 3);
        fs::write(&locked, format!("{BASIC}{RENAMED}")).unwrap();
        chmod(&locked, 0o000);
        let stats = refresh(&mut index, &dir);
        assert_eq!((stats.skipped, stats.removed), (1, 0));
        chmod(&locked, 0o644);
        refresh(&mut index, &dir);
        fs::write(&locked, "{}\n").unwrap();
        chmod(&locked, 0o000);
        let stats = refresh(&mut index, &dir);
        chmod(&locked, 0o644);
        assert_eq!(stats.skipped, 1);
        assert_eq!(ids(&index), [ID_B, ID_C]);
    }

    #[test]
    fn sessions_are_ordered() {
        let dir = TempDir::new();
        let at = |ts: &str| format!("{{\"type\":\"x\",\"timestamp\":\"{ts}\"}}\n");
        dir.put(
            "-home-dev-acme-web",
            &file(ID_A),
            &at("2026-01-01T00:00:00Z"),
        );
        dir.put(PROJECT, &file(ID_C), &at("2026-02-01T00:00:00Z"));
        dir.put(PROJECT, &file(ID_B), &at("2026-03-01T00:00:00Z"));
        dir.put(PROJECT, &file(ID_A), &at("2026-02-01T00:00:00Z"));
        dir.put(PROJECT, "00000000-0000-4000-8000-000000000000.jsonl", "");
        let mut index = Index::default();
        refresh(&mut index, &dir);
        let order: Vec<(&str, &str)> = index
            .sessions()
            .iter()
            .map(|s| (s.project_dir.as_str(), s.session_id.as_str()))
            .collect();
        assert_eq!(
            order,
            [
                (PROJECT, ID_B),
                (PROJECT, ID_A),
                (PROJECT, ID_C),
                (PROJECT, "00000000-0000-4000-8000-000000000000"),
                ("-home-dev-acme-web", ID_A),
            ]
        );
    }

    #[test]
    fn empty_missing_and_broken_folders() {
        let dir = TempDir::new();
        let mut index = Index::default();
        assert_eq!(refresh(&mut index, &dir), RefreshStats::default());
        assert!(index.sessions().is_empty());

        fs::create_dir_all(dir.projects()).unwrap();
        assert_eq!(refresh(&mut index, &dir), RefreshStats::default());

        dir.put(PROJECT, &file(ID_A), BASIC);
        refresh(&mut index, &dir);
        // Not a folder: an error, and the index is kept.
        let not_a_folder = dir.put(PROJECT, "notes.txt", "x");
        assert!(index.refresh(&not_a_folder).is_err());
        assert_eq!(ids(&index), [ID_A]);

        fs::remove_dir_all(dir.projects()).unwrap();
        let stats = refresh(&mut index, &dir);
        assert_eq!(stats.removed, 1);
        assert!(index.sessions().is_empty());
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = TempDir::new();
        dir.put(PROJECT, &file(ID_A), BASIC);
        dir.put(PROJECT, &file(ID_B), RENAMED);
        dir.put("-home-dev-acme-web", &file(ID_C), MESSY);
        let mut index = Index::default();
        refresh(&mut index, &dir);
        index.save(&dir.cache()).unwrap();
        // Saving again replaces the file.
        index.save(&dir.cache()).unwrap();

        let leftovers: Vec<_> = fs::read_dir(&dir.0)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|name| name.to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        let cache: Value = serde_json::from_slice(&fs::read(dir.cache()).unwrap()).unwrap();
        assert_eq!(cache["version"], CACHE_VERSION);

        let mut loaded = Index::load(&dir.cache());
        assert_eq!(loaded, index);
        let stats = refresh(&mut loaded, &dir);
        assert_eq!(stats.unchanged, 3);
        assert_eq!(loaded, index);
    }

    #[test]
    fn save_failure_leaves_no_temporary_file() {
        let dir = TempDir::new();
        let index = Index::default();
        assert!(
            index
                .save(&dir.0.join("missing").join("index.json"))
                .is_err()
        );
        // The target is a non-empty folder: writing works, the rename fails.
        let target = dir.0.join("taken");
        fs::create_dir_all(target.join("inside")).unwrap();
        assert!(index.save(&target).is_err());
        let names: Vec<_> = fs::read_dir(&dir.0).unwrap().collect();
        assert_eq!(names.len(), 1);
    }

    #[test]
    fn bad_caches_load_empty() {
        let dir = TempDir::new();
        assert_eq!(Index::load(&dir.cache()), Index::default());
        let other_version = format!("{{\"version\":{},\"sessions\":[]}}", CACHE_VERSION + 1);
        for text in [
            "",
            "not json",
            "{\"version\":1,\"sessions\":",
            "[1,2]",
            "{\"sessions\":[]}",
            "{\"version\":\"1\",\"sessions\":[]}",
            &other_version,
            "{\"version\":1,\"sessions\":[{\"session_id\":7}]}",
        ] {
            fs::write(dir.cache(), text).unwrap();
            assert_eq!(Index::load(&dir.cache()), Index::default(), "{text}");
        }
        assert_eq!(Index::load(&dir.0), Index::default());
    }
}
