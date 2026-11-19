//! Pult's own preferences, set in the app's settings dialog.
//!
//! These are not Claude Code's settings (`~/.claude/settings.json`, see
//! [`crate::hooks::settings`]): they belong to Pult alone and live in one small file,
//! `<home>/.pult/prefs.json`, written by the app only. Reading is lenient field by field,
//! so a hand-edited or older file never loses the values that are still good.

use crate::atomic::write_atomic;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The file is readable by the user only.
const PREFS_MODE: u32 = 0o600;

/// The fewest stopped sessions shown per project.
pub const HISTORY_PER_PROJECT_MIN: u32 = 1;
/// The most stopped sessions shown per project.
pub const HISTORY_PER_PROJECT_MAX: u32 = 50;
/// Stopped sessions shown per project when nothing else is set.
pub const HISTORY_PER_PROJECT_DEFAULT: u32 = 5;

/// How the terminal draws its text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Renderer {
    /// On the GPU (`"webgl"`), the fast default.
    #[default]
    Webgl,
    /// With plain page elements (`"dom"`), for machines where WebGL misbehaves.
    Dom,
}

/// Every preference Pult has; JSON keys are camelCase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prefs {
    /// Option acts as Meta in the terminal.
    pub option_is_meta: bool,
    /// How the terminal draws its text.
    pub renderer: Renderer,
    /// A macOS notification when a session needs the user.
    pub notifications: bool,
    /// Stopped sessions shown per project, within the `HISTORY_PER_PROJECT_*` limits.
    pub history_per_project: u32,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            option_is_meta: true,
            renderer: Renderer::Webgl,
            notifications: true,
            history_per_project: HISTORY_PER_PROJECT_DEFAULT,
        }
    }
}

impl Prefs {
    /// Reads the file leniently: a missing or invalid file gives the defaults, a missing or
    /// wrong-typed field gives that field's default, an out-of-range number is clamped and
    /// unknown fields are ignored.
    pub fn load(path: &Path) -> Prefs {
        let map: Map<String, Value> = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let base = Prefs::default();
        Prefs {
            option_is_meta: bool_field(&map, "optionIsMeta").unwrap_or(base.option_is_meta),
            renderer: map
                .get("renderer")
                .and_then(|v| Renderer::deserialize(v).ok())
                .unwrap_or(base.renderer),
            notifications: bool_field(&map, "notifications").unwrap_or(base.notifications),
            history_per_project: map
                .get("historyPerProject")
                .and_then(history_count)
                .unwrap_or(base.history_per_project),
        }
        .normalized()
    }

    /// The same preferences with every number brought within its limits.
    pub fn normalized(self) -> Prefs {
        Prefs {
            history_per_project: self
                .history_per_project
                .clamp(HISTORY_PER_PROJECT_MIN, HISTORY_PER_PROJECT_MAX),
            ..self
        }
    }

    /// Writes the normalised preferences to `path` as pretty JSON, atomically and readable
    /// by the user only.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut json = serde_json::to_string_pretty(&self.clone().normalized())
            .expect("plain fields serialize");
        json.push('\n');
        write_atomic(path, json.as_bytes(), PREFS_MODE)
    }
}

/// Where the preferences live: `<home>/.pult/prefs.json`.
pub fn prefs_file(home: &Path) -> PathBuf {
    home.join(".pult").join("prefs.json")
}

/// The field `key` when it is a boolean.
fn bool_field(map: &Map<String, Value>, key: &str) -> Option<bool> {
    map.get(key).and_then(Value::as_bool)
}

/// A whole number as a count, saturated to `u32` (a negative one becomes 0, clamped later);
/// anything else is no count.
fn history_count(value: &Value) -> Option<u32> {
    if let Some(n) = value.as_u64() {
        return Some(u32::try_from(n).unwrap_or(u32::MAX));
    }
    value.as_i64().map(|_| 0)
}

#[cfg(test)]
mod tests;
