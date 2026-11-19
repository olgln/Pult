//! What the user changed about sessions in Pult: a title of their own and the archive.
//!
//! Claude Code's files are never written, so both live in one small file of Pult's own
//! (`<home>/.pult/sessions.json`, the caller gives the path), written by the app only:
//! `{"titles": {"<id>": "<title>"}, "archived": ["<id>", …]}`. Ids are conversation ids;
//! one that is empty, longer than [`MAX_ID_BYTES`] or has anything but ASCII letters,
//! digits, `-` and `_` is refused.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;

use serde_json::{Value, json};

use crate::atomic::write_atomic;

/// The longest title kept, in characters; a longer one is cut.
pub const MAX_TITLE_CHARS: usize = 120;

/// The longest conversation id accepted, in bytes.
const MAX_ID_BYTES: usize = 128;

/// The file is readable by the user only.
const LABELS_MODE: u32 = 0o600;

/// Titles given in Pult and archived conversations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Labels {
    titles: BTreeMap<String, String>,
    archived: BTreeSet<String>,
}

impl Labels {
    /// Reads the file leniently: a missing or invalid file gives no labels, and an entry
    /// with a refused id, a value of the wrong type or a blank title is skipped.
    pub fn load(path: &Path) -> Labels {
        let root: Value = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let titles = root["titles"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(id, _)| is_valid_id(id))
            .filter_map(|(id, title)| Some((id.clone(), clean_title(title.as_str()?)?)))
            .collect();
        let archived = root["archived"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|id| is_valid_id(id))
            .map(str::to_string)
            .collect();
        Labels { titles, archived }
    }

    /// Writes the labels to `path` as one JSON object, atomically and readable by the user
    /// only.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let value = json!({ "titles": self.titles, "archived": self.archived });
        let mut text = value.to_string();
        text.push('\n');
        write_atomic(path, text.as_bytes(), LABELS_MODE)
    }

    /// The title the user gave conversation `id` in Pult.
    pub fn title(&self, id: &str) -> Option<&str> {
        self.titles.get(id).map(String::as_str)
    }

    /// Whether the user archived conversation `id`.
    pub fn is_archived(&self, id: &str) -> bool {
        self.archived.contains(id)
    }

    /// Gives conversation `id` the title `title`: trimmed, runs of whitespace and control
    /// characters made one space, cut to [`MAX_TITLE_CHARS`]. A title that is blank after
    /// that removes the user's title. Returns whether anything changed; a refused id
    /// changes nothing.
    pub fn rename(&mut self, id: &str, title: &str) -> bool {
        if !is_valid_id(id) {
            return false;
        }
        match clean_title(title) {
            Some(title) => self.titles.insert(id.to_string(), title.clone()) != Some(title),
            None => self.titles.remove(id).is_some(),
        }
    }

    /// Archives conversation `id`, or takes it out of the archive. Returns whether anything
    /// changed; a refused id changes nothing.
    pub fn set_archived(&mut self, id: &str, archived: bool) -> bool {
        if !is_valid_id(id) {
            return false;
        }
        if archived {
            self.archived.insert(id.to_string())
        } else {
            self.archived.remove(id)
        }
    }

    /// Keeps only the conversations for which `keep` says yes, in both the titles and the
    /// archive. Returns whether any entry was dropped.
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) -> bool {
        let before = self.titles.len() + self.archived.len();
        self.titles.retain(|id, _| keep(id));
        self.archived.retain(|id| keep(id));
        self.titles.len() + self.archived.len() != before
    }
}

/// Whether `id` may be stored: 1 to [`MAX_ID_BYTES`] ASCII letters, digits, `-` or `_`.
pub(super) fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_BYTES
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// `text` on one line, cut to [`MAX_TITLE_CHARS`]; `None` when nothing is left.
fn clean_title(text: &str) -> Option<String> {
    let line = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let cut: String = line.chars().take(MAX_TITLE_CHARS).collect();
    let cut = cut.trim_end();
    (!cut.is_empty()).then(|| cut.to_string())
}

#[cfg(test)]
mod tests;
