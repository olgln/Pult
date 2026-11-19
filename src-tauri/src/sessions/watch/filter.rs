//! Which file events can change the session list, judged from paths only: registry entries
//! (`<digits>.json`), top-level transcripts (`<project>/<name>.jsonl`) and Pult's hook
//! records (`<session-id>.json`, not the hidden temporary files they are written through).
//! Runs on `notify`'s own thread for every event.

use std::path::{Component, Path, PathBuf};

use notify::{Event, EventKind};
use pult_core::sessions::Paths;

/// The files that can change the session list, under one root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// `<root>/<digits>.json`.
    Registry,
    /// `<root>/<project>/<name>.jsonl`.
    Projects,
    /// `<root>/<name>.json`, `<name>` not empty and not hidden.
    State,
}

/// A watched folder: the path it was given as and, once it exists, its real path (FSEvents
/// reports real paths, e.g. `/private/var/...` for `/var/...`).
#[derive(Debug, Clone)]
struct Root {
    layout: Layout,
    dir: PathBuf,
    real: Option<PathBuf>,
}

impl Root {
    fn matches(&self, path: &Path) -> bool {
        let relative = std::iter::once(&self.dir)
            .chain(&self.real)
            .find_map(|root| path.strip_prefix(root).ok());
        let Some(relative) = relative else {
            return false;
        };
        let parts: Vec<&str> = relative
            .components()
            .map(|c| match c {
                Component::Normal(name) => name.to_str(),
                _ => None,
            })
            .collect::<Option<_>>()
            .unwrap_or_default();
        match (self.layout, parts.as_slice()) {
            (Layout::Registry, [name]) => is_registry_name(name),
            (Layout::Projects, [_project, name]) => {
                name.len() > ".jsonl".len() && name.ends_with(".jsonl")
            }
            (Layout::State, [name]) => is_record_name(name),
            _ => false,
        }
    }
}

/// `<digits>.json`, the name of a registry entry (not `.key`, not `.json.bak`).
pub fn is_registry_name(name: &str) -> bool {
    name.strip_suffix(".json")
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// `<name>.json` with a non-empty `<name>` that does not start with `.`: a hook record, not
/// one of the hidden temporary files (`.<name>.<pid>-<n>.tmp`) it is renamed from.
pub fn is_record_name(name: &str) -> bool {
    name.strip_suffix(".json")
        .is_some_and(|stem| !stem.is_empty() && !stem.starts_with('.'))
}

/// Decides, from paths only, whether an event can change the session list.
#[derive(Debug, Clone)]
pub struct Filter {
    roots: [Root; 3],
}

impl Filter {
    pub fn new(paths: &Paths) -> Self {
        let root = |layout, dir: &PathBuf| Root {
            layout,
            dir: dir.clone(),
            real: dir.canonicalize().ok(),
        };
        Filter {
            roots: [
                root(Layout::Registry, &paths.registry_dir),
                root(Layout::Projects, &paths.projects_dir),
                root(Layout::State, &paths.state_dir),
            ],
        }
    }

    /// Whether `path` is a registry entry, a top-level transcript or a hook record.
    pub fn is_relevant(&self, path: &Path) -> bool {
        self.roots.iter().any(|root| root.matches(path))
    }

    /// Whether an event is worth a refresh: a relevant path that was not just read, or a
    /// notice that events were lost.
    pub fn accepts(&self, event: &Event) -> bool {
        if event.need_rescan() {
            return true;
        }
        !matches!(event.kind, EventKind::Access(_))
            && event.paths.iter().any(|p| self.is_relevant(p))
    }

    /// Records the real path of a folder that now exists.
    pub(super) fn update_real(&mut self, dir: &Path) {
        for root in self.roots.iter_mut().filter(|r| r.dir == dir) {
            root.real = dir.canonicalize().ok();
        }
    }
}
