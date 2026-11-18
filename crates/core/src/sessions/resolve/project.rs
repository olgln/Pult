//! A row's project display name: the last component of its folder, so one project never
//! shows under two names.

use std::collections::HashMap;
use std::path::Path;

use crate::history::IndexedSession;

/// The project name of a session with no folder at all.
pub const UNKNOWN_PROJECT: &str = "Unknown project";

/// Project display names. A history file without a folder borrows the name of another file
/// in the same project folder, so one project never shows under two names.
pub(super) struct ProjectNames {
    by_dir: HashMap<String, String>,
}

impl ProjectNames {
    pub(super) fn new(history: &[IndexedSession]) -> ProjectNames {
        let mut cwds: HashMap<&str, &str> = HashMap::new();
        for item in history {
            if let Some(cwd) = item.meta.cwd.as_deref() {
                let slot = cwds.entry(&item.project_dir).or_insert(cwd);
                *slot = (*slot).min(cwd);
            }
        }
        let by_dir = cwds
            .into_iter()
            .map(|(dir, cwd)| (dir.to_string(), folder_name(cwd)))
            .collect();
        ProjectNames { by_dir }
    }

    /// The name for a folder, else for a dashed project folder, else [`UNKNOWN_PROJECT`].
    pub(super) fn name(&self, cwd: Option<&str>, project_dir: Option<&str>) -> String {
        match (cwd, project_dir) {
            (Some(cwd), _) => folder_name(cwd),
            (None, Some(dir)) => self
                .by_dir
                .get(dir)
                .cloned()
                .unwrap_or_else(|| dir.to_string()),
            (None, None) => UNKNOWN_PROJECT.to_string(),
        }
    }
}

/// The last component of a path; the path itself when it has none (`/`).
fn folder_name(cwd: &str) -> String {
    Path::new(cwd)
        .file_name()
        .map_or(cwd.to_string(), |n| n.to_string_lossy().into_owned())
}
