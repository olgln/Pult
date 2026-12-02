//! Reads Claude Code's registry of background jobs (`~/.claude/jobs/`).
//!
//! Every background job has a folder `<job-id>/` there with a `state.json` that says what
//! the job is doing and which conversation it is on. The format is internal and
//! undocumented, so parsing is lenient: every field is optional, unknown fields are ignored,
//! a field of an unexpected type reads as absent, and a file that is not a JSON object is
//! skipped. The only file opened in a job folder is its `state.json` (never `timeline.jsonl`
//! or `tmp/`); plain files beside the folders (`pins.json`) and folders whose name is not a
//! plain job id ([`is_job_id`]) are skipped. Nothing here writes.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::atomic::read_small_file;
use crate::safe_id::is_safe_id;
use crate::text;
use crate::time::rfc3339_ms;

/// The file read in each job folder.
pub const STATE_FILE: &str = "state.json";

/// Files larger than this are not job states (real ones are a few KiB).
const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// What a background job is doing, from `state`; also what a session row shows (re-exported
/// as `sessions::JobState`, mirrored by the UI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    /// `working`: the job runs.
    Working,
    /// `done`: the job finished.
    Done,
    /// `blocked`: the job waits for something (`needs`).
    Blocked,
    /// Any other or missing value.
    Other,
}

impl JobState {
    fn parse(raw: Option<&str>) -> JobState {
        match raw {
            Some("working") => JobState::Working,
            Some("done") => JobState::Done,
            Some("blocked") => JobState::Blocked,
            _ => JobState::Other,
        }
    }
}

/// Whether `name` may be a job id: a safe id ([`is_safe_id`]) that does not start with `-`,
/// so it can never be read as an option when passed to `claude rm`.
pub fn is_job_id(name: &str) -> bool {
    is_safe_id(name) && !name.starts_with('-')
}

/// One job's `state.json`, reduced to what the session list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// The job's folder name, its short id (e.g. `0c3f563e`): what `claude rm` accepts.
    pub job_id: String,
    /// The conversation the job is on now: `resumeSessionId`, else `sessionId`.
    pub session_id: String,
    pub state: JobState,
    /// One line on the job: what a blocked job needs, a finished job's result, else its
    /// status line (`detail`); `None` when that is empty.
    pub summary: Option<String>,
    /// `updatedAt`, milliseconds since the Unix epoch.
    pub updated_at: Option<u64>,
}

impl Job {
    /// Builds job `job_id` from the contents of its `state.json`; `None` when they are not a
    /// JSON object or name no conversation.
    pub(crate) fn parse(job_id: &str, bytes: &[u8]) -> Option<Job> {
        let map: Map<String, Value> = serde_json::from_slice(bytes).ok()?;
        let text = |key: &str| map.get(key).and_then(Value::as_str);
        let session_id = text("resumeSessionId")
            .filter(|id| !id.is_empty())
            .or_else(|| text("sessionId").filter(|id| !id.is_empty()))?;
        let state = JobState::parse(text("state"));
        let result = map
            .get("output")
            .and_then(|output| output.get("result"))
            .and_then(Value::as_str);
        let special = match state {
            JobState::Blocked => text("needs"),
            JobState::Done => result,
            JobState::Working | JobState::Other => None,
        };
        let summary = special
            .and_then(text::one_line)
            .or_else(|| text("detail").and_then(text::one_line));
        Some(Job {
            job_id: job_id.to_string(),
            session_id: session_id.to_string(),
            state,
            summary,
            updated_at: text("updatedAt").and_then(rfc3339_ms),
        })
    }
}

/// Reads the `state.json` of every job folder in `dir`: one job per conversation (the one
/// updated last when several are on it), sorted by conversation id. A missing or unreadable
/// folder gives an empty list; entries that are not folders, folders whose name is not a job
/// id, folders without a readable state and states that do not parse are skipped.
pub fn read_dir(dir: &Path) -> Vec<Job> {
    read_dir_with(dir, |path| read_small_file(path, MAX_FILE_BYTES))
}

/// [`read_dir`] with the file opener passed in, so tests can see which files were opened.
/// The opener is only ever called for `<dir>/<folder>/state.json`.
fn read_dir_with(dir: &Path, mut open: impl FnMut(&Path) -> io::Result<Vec<u8>>) -> Vec<Job> {
    let Ok(listing) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut folders: Vec<(String, PathBuf)> = listing
        .flatten()
        .filter(|item| item.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|item| {
            let name = item.file_name().into_string().ok()?;
            is_job_id(&name).then(|| (name, item.path()))
        })
        .collect();
    folders.sort();
    let jobs = folders
        .iter()
        .filter_map(|(name, folder)| Job::parse(name, &open(&folder.join(STATE_FILE)).ok()?));
    newest_per_conversation(jobs)
}

/// One job per conversation, sorted by conversation id: the one with the newest
/// `updatedAt` (a time beats none); on a tie, the first.
fn newest_per_conversation(jobs: impl IntoIterator<Item = Job>) -> Vec<Job> {
    let mut kept: BTreeMap<String, Job> = BTreeMap::new();
    for job in jobs {
        match kept.entry(job.session_id.clone()) {
            Entry::Occupied(mut slot) if job.updated_at > slot.get().updated_at => {
                slot.insert(job);
            }
            Entry::Occupied(_) => {}
            Entry::Vacant(slot) => {
                slot.insert(job);
            }
        }
    }
    kept.into_values().collect()
}

#[cfg(test)]
mod tests;
