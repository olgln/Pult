//! The index cache file: `{"version": N, "sessions": [...]}` in JSON, read leniently (any
//! problem gives an empty list) and written atomically (a temporary file, then a rename).

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::IndexedSession;

/// Version of the cache file format. A cache with another version is ignored, so every file
/// is read again. Version 2 added `messages` to each session's facts, version 3
/// `continued_in`, version 4 `continued_at`.
pub(super) const CACHE_VERSION: u64 = 4;

#[derive(Serialize)]
struct CacheOut<'a> {
    version: u64,
    sessions: &'a [IndexedSession],
}

#[derive(Deserialize)]
struct CacheIn {
    sessions: Vec<IndexedSession>,
}

/// The cached sessions, unsorted; empty for a missing, unreadable or corrupt cache, or one
/// written in another format version.
pub(super) fn load(cache_file: &Path) -> Vec<IndexedSession> {
    File::open(cache_file)
        .ok()
        .and_then(|file| serde_json::from_reader::<_, Value>(BufReader::new(file)).ok())
        .filter(|cache| cache.get("version").and_then(Value::as_u64) == Some(CACHE_VERSION))
        .and_then(|cache| serde_json::from_value::<CacheIn>(cache).ok())
        .map(|cache| cache.sessions)
        .unwrap_or_default()
}

/// Writes the cache atomically: a temporary file next to `cache_file`, then a rename. The
/// temporary file is removed when anything fails.
pub(super) fn save(cache_file: &Path, sessions: &[IndexedSession]) -> io::Result<()> {
    let mut tmp = cache_file.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let written = write_cache(&tmp, sessions).and_then(|()| fs::rename(&tmp, cache_file));
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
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
