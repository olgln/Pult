//! The folder of status records, one `<session-id>.json` per conversation.
//!
//! Every Claude Code session on the machine runs the `pult hook` handler, sometimes several
//! at once for one conversation, so every write replaces the whole file atomically: a
//! reader sees the old record or the new one, never a mix. Two handlers of one conversation
//! racing each other may lose one event (the later write wins); a file is never corrupted.

use super::input::is_safe_session_id;
use super::{Env, HookInput, HookState, apply};
use crate::atomic::{is_temp_name, write_atomic};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// A record that ended (`SessionEnd`) longer ago than this is removed by [`cleanup`]: one day.
pub const ENDED_MAX_AGE_MS: u64 = 24 * 60 * 60 * 1000;

/// Any record older than this is removed by [`cleanup`]: 30 days.
pub const STALE_MAX_AGE_MS: u64 = 30 * ENDED_MAX_AGE_MS;

/// A leftover temporary file or a broken record whose file is older than this is removed
/// by [`cleanup`]: one day, so a write in progress is never touched.
const LEFTOVER_MAX_AGE_MS: u64 = ENDED_MAX_AGE_MS;

/// Records are readable by the user only.
const RECORD_MODE: u32 = 0o600;

const RECORD_SUFFIX: &str = ".json";

/// The record file of `session_id` in `dir`: `<dir>/<session_id>.json`.
pub fn state_file(dir: &Path, session_id: &str) -> PathBuf {
    dir.join(format!("{session_id}{RECORD_SUFFIX}"))
}

/// The stored record of `session_id`; `None` when the id is not a safe file name, or the
/// file is missing, unreadable, not a record or the record of another conversation.
pub fn read(dir: &Path, session_id: &str) -> Option<HookState> {
    if !is_safe_session_id(session_id) {
        return None;
    }
    load(&state_file(dir, session_id)).filter(|state| state.session_id == session_id)
}

/// Stores `state` in its record file, atomically and readable by the user only; refuses a
/// session id that is not a safe file name.
pub fn write(dir: &Path, state: &HookState) -> io::Result<()> {
    if !is_safe_session_id(&state.session_id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the session id is not a safe file name",
        ));
    }
    let mut json = state.to_json();
    json.push('\n');
    write_atomic(
        &state_file(dir, &state.session_id),
        json.as_bytes(),
        RECORD_MODE,
    )
}

/// Every valid record directly in `dir`, sorted by session id: a regular `<id>.json` file
/// holding the record of `<id>`. Anything else is skipped; a missing folder gives none.
pub fn read_dir(dir: &Path) -> Vec<HookState> {
    let mut states: Vec<HookState> = files(dir)
        .filter_map(|(path, name)| record_in(&path, &name))
        .collect();
    states.sort_by(|a, b| a.session_id.cmp(&b.session_id));
    states
}

/// The handler's whole job for one event: parse `stdin_json`, apply it to the stored
/// record and store the result. `Ok(false)` when the input is not usable (including a
/// session id that is not a safe file name) or the event changes nothing; `Ok(true)` when a
/// record was written.
pub fn record(dir: &Path, stdin_json: &str, env: &Env) -> io::Result<bool> {
    let Some(input) = HookInput::parse(stdin_json) else {
        return Ok(false);
    };
    let previous = read(dir, &input.session_id);
    match apply(previous.as_ref(), &input, env) {
        Some(next) => write(dir, &next).map(|()| true),
        None => Ok(false),
    }
}

/// Removes, directly in `dir`: records that ended more than [`ENDED_MAX_AGE_MS`] before
/// `now_ms`; any record older than [`STALE_MAX_AGE_MS`]; and leftover temporary files and
/// broken `.json` files last modified more than a day ago. Nothing else is touched, folders
/// are not entered, errors are skipped. Returns how many files were removed.
pub fn cleanup(dir: &Path, now_ms: u64) -> usize {
    files(dir)
        .filter(|(path, name)| is_expired(path, name, now_ms))
        .filter(|(path, _)| fs::remove_file(path).is_ok())
        .count()
}

/// Whether [`cleanup`] removes the file `path` named `name`.
fn is_expired(path: &Path, name: &str, now_ms: u64) -> bool {
    match record_in(path, name) {
        Some(state) => {
            let age = now_ms.saturating_sub(state.ts);
            age > STALE_MAX_AGE_MS || (state.ended && age > ENDED_MAX_AGE_MS)
        }
        None if is_temp_name(name) || name.ends_with(RECORD_SUFFIX) => {
            modified_ms(path).is_some_and(|ms| now_ms.saturating_sub(ms) > LEFTOVER_MAX_AGE_MS)
        }
        None => false,
    }
}

/// The regular files directly in `dir` (not folders, not symlinks) with their names.
fn files(dir: &Path) -> impl Iterator<Item = (PathBuf, String)> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| {
            (
                entry.path(),
                entry.file_name().to_string_lossy().into_owned(),
            )
        })
}

/// The record in `path` when its name is `<id>.json` and it holds the record of `<id>`.
fn record_in(path: &Path, name: &str) -> Option<HookState> {
    let stem = name.strip_suffix(RECORD_SUFFIX)?;
    load(path).filter(|state| state.session_id == stem)
}

/// The record stored in `path`, if it is one.
fn load(path: &Path) -> Option<HookState> {
    HookState::from_json(&fs::read_to_string(path).ok()?)
}

/// When `path` was last modified, in milliseconds since the Unix epoch.
fn modified_ms(path: &Path) -> Option<u64> {
    let modified = fs::metadata(path).and_then(|meta| meta.modified()).ok()?;
    let since = modified.duration_since(UNIX_EPOCH).ok()?;
    Some(since.as_millis() as u64)
}
