//! Which finished turns the user has already looked at.
//!
//! One small file (`<home>/.pult/seen.json`, the caller gives the path), written by the app
//! only: a JSON object from session id to the time, in milliseconds since the Unix epoch,
//! the conversation was last seen. A turn that finished after that time is news.

use crate::atomic::write_atomic;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

/// The file is readable by the user only.
const SEEN_MODE: u32 = 0o600;

/// Session id → when it was last seen (ms since the Unix epoch).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen(BTreeMap<String, u64>);

impl Seen {
    /// Reads the file leniently: a missing or invalid file gives an empty map, and an entry
    /// whose value is not a whole number of milliseconds is skipped.
    pub fn load(path: &Path) -> Seen {
        let map: Map<String, Value> = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Seen(
            map.into_iter()
                .filter_map(|(id, at)| Some((id, at.as_u64()?)))
                .collect(),
        )
    }

    /// When `session_id` was last seen.
    pub fn get(&self, session_id: &str) -> Option<u64> {
        self.0.get(session_id).copied()
    }

    /// Notes that `session_id` was seen at `at_ms`; an earlier time never replaces a later
    /// one. Returns whether the stored value changed.
    pub fn mark(&mut self, session_id: &str, at_ms: u64) -> bool {
        if self.get(session_id).is_some_and(|known| known >= at_ms) {
            return false;
        }
        self.0.insert(session_id.to_string(), at_ms);
        true
    }

    /// Keeps only the sessions for which `keep` says yes. Returns whether any was dropped.
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) -> bool {
        let before = self.0.len();
        self.0.retain(|id, _| keep(id));
        self.0.len() != before
    }

    /// Writes the map to `path` as one JSON object, atomically and readable by the user only.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut json = serde_json::to_string(&self.0).expect("a map of numbers serializes");
        json.push('\n');
        write_atomic(path, json.as_bytes(), SEEN_MODE)
    }
}
