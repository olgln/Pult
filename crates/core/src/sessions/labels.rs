//! What the user changed about sessions in Pult: a title of their own and the archive.
//!
//! Claude Code's files are never written, so both live in one small file of Pult's own
//! (`<home>/.pult/sessions.json`, the caller gives the path), written by the app only:
//! `{"titles": {"<id>": "<title>"}, "archived": ["<id>", …]}`. Ids are conversation ids;
//! one that is empty, longer than 128 bytes or has anything but ASCII letters, digits, `-`
//! and `_` is refused ([`is_safe_id`]).

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use serde_json::{Value, json};

use crate::atomic::{read_json_or_default, write_private};
use crate::safe_id::is_safe_id;
use crate::text;

/// The longest title kept, in characters; a longer one is cut.
pub const MAX_TITLE_CHARS: usize = 120;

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
        let root: Value = read_json_or_default(path);
        let titles = root["titles"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(id, _)| is_safe_id(id))
            .filter_map(|(id, title)| Some((id.clone(), clean_title(title.as_str()?)?)))
            .collect();
        let archived = root["archived"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|id| is_safe_id(id))
            .map(str::to_string)
            .collect();
        Labels { titles, archived }
    }

    /// Writes the labels to `path` as one JSON object, atomically and readable by the user
    /// only.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let value = json!({ "titles": self.titles, "archived": self.archived });
        write_private(path, value.to_string())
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
        if !is_safe_id(id) {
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
        if !is_safe_id(id) {
            return false;
        }
        if archived {
            self.archived.insert(id.to_string())
        } else {
            self.archived.remove(id)
        }
    }

    /// Keeps only the conversations for which `keep` says yes, in both the titles and the
    /// archive. Returns how many entries were dropped (a title and an archive mark of the
    /// same conversation count as two).
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) -> usize {
        let before = self.titles.len() + self.archived.len();
        self.titles.retain(|id, _| keep(id));
        self.archived.retain(|id| keep(id));
        before - (self.titles.len() + self.archived.len())
    }
}

/// `text` on one line, cut to [`MAX_TITLE_CHARS`]; `None` when nothing is left.
fn clean_title(raw: &str) -> Option<String> {
    let line = text::collapse_by(raw, |c| c.is_whitespace() || c.is_control());
    let cut = text::cut(&line, MAX_TITLE_CHARS);
    (!cut.is_empty()).then(|| cut.to_string())
}

#[cfg(test)]
mod tests;
