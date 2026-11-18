//! A temporary home folder with Claude Code's files in it, built file by file. Never the
//! real home.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::{TempDir, fixture};
use crate::sessions::Paths;

/// The project folder (under `projects/`) that [`FakeHome::add_history`] writes into.
pub const PROJECT_DIR: &str = "-tmp-example-project";

/// The folder the `basic` fixture transcript names; replaced by a real one per test.
const FIXTURE_CWD: &str = "/home/dev/acme-api";

/// A temporary home folder, removed when dropped.
#[derive(Debug)]
pub struct FakeHome {
    dir: TempDir,
}

impl FakeHome {
    /// An empty home in a fresh temp folder named after `tag`.
    pub fn new(tag: &str) -> Self {
        FakeHome {
            dir: TempDir::new(tag),
        }
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Where Claude Code's files are in this home.
    pub fn paths(&self) -> Paths {
        Paths::from_home(self.path())
    }

    /// A history file for conversation `id` (the `basic` fixture) whose folder is `cwd`,
    /// in [`PROJECT_DIR`].
    pub fn add_history(&self, id: &str, cwd: &Path) {
        let text = fs::read_to_string(fixture("transcripts/basic.jsonl")).unwrap();
        let text = text.replace(FIXTURE_CWD, cwd.to_str().unwrap());
        let project = self.paths().projects_dir.join(PROJECT_DIR);
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join(format!("{id}.jsonl")), text).unwrap();
    }

    /// Writes `entry` (see [`super::registry_entry`]) as `sessions/<pid>.json`, the pid taken
    /// from the entry; a later entry for the same pid replaces it.
    pub fn add_registry_entry(&self, entry: &Value) {
        let pid = entry["pid"].as_u64().expect("an entry with a pid");
        let dir = self.paths().registry_dir;
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("{pid}.json")), entry.to_string()).unwrap();
    }
}
