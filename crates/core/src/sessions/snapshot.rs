//! One call that turns the real sources into the session list: the history index (kept in
//! its cache), the registry of running processes with the liveness of each entry, the tmux
//! session list, the hook records with what the user has seen, the background jobs, and the
//! user's labels, merged by [`resolve`].
//!
//! A snapshot never fails as a whole. A source that cannot be read gives nothing (or, for
//! the index, what it held before) and the reason is logged. The only file a snapshot ever
//! writes is the index cache, and only when the refresh changed something; Claude Code's
//! folders are only read. Pult's own hook files are written only by
//! [`Snapshotter::mark_seen`] and [`Snapshotter::cleanup`], its labels file only by
//! [`Snapshotter::rename`] and [`Snapshotter::set_archived`] (all in `edit`).

mod edit;

use std::fs;
use std::path::{Path, PathBuf};

use super::labels::Labels;
use super::model::Session;
use super::resolve::{Sources, resolve};
use crate::history::{Index, RefreshStats};
use crate::hooks::state::{Seen, store};
use crate::jobs;
use crate::log::log;
use crate::processes::{self, Liveness, ProcessTable, RegistryEntry};
use crate::time::now_ms;
use crate::tmux::{SessionInfo, Tmux};

/// Where the sources and the cache are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// Claude Code's history folder, `<home>/.claude/projects`.
    pub projects_dir: PathBuf,
    /// Claude Code's registry of running processes, `<home>/.claude/sessions`.
    pub registry_dir: PathBuf,
    /// Claude Code's registry of background jobs, `<home>/.claude/jobs`.
    pub jobs_dir: PathBuf,
    /// Pult's index cache, `<home>/.pult/cache/index.json`.
    pub cache_file: PathBuf,
    /// The hook records, one per conversation, `<home>/.pult/state`.
    pub state_dir: PathBuf,
    /// Which finished turns the user has seen, `<home>/.pult/seen.json`.
    pub seen_file: PathBuf,
    /// The titles and archive the user keeps in Pult, `<home>/.pult/sessions.json`.
    pub labels_file: PathBuf,
}

impl Paths {
    /// The standard locations under a home folder.
    pub fn from_home(home: &Path) -> Paths {
        let claude = home.join(".claude");
        let pult = home.join(".pult");
        Paths {
            projects_dir: claude.join("projects"),
            registry_dir: claude.join("sessions"),
            jobs_dir: claude.join("jobs"),
            cache_file: pult.join("cache").join("index.json"),
            state_dir: pult.join("state"),
            seen_file: pult.join("seen.json"),
            labels_file: pult.join("sessions.json"),
        }
    }
}

/// Produces session lists, keeping the history index in memory between calls.
#[derive(Debug)]
pub struct Snapshotter {
    paths: Paths,
    index: Index,
    tmux: Option<Tmux>,
    last_refresh: Option<RefreshStats>,
}

impl Snapshotter {
    /// Loads the index cache once. `tmux` is `None` when tmux is not installed.
    pub fn new(paths: Paths, tmux: Option<Tmux>) -> Self {
        let index = Index::load(&paths.cache_file);
        Snapshotter {
            paths,
            index,
            tmux,
            last_refresh: None,
        }
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    /// What the index refresh of the last [`Snapshotter::snapshot`] did; `None` before the
    /// first one or when the history folder could not be listed.
    pub fn last_refresh(&self) -> Option<RefreshStats> {
        self.last_refresh
    }

    /// The current session list. Each failing source degrades to empty and is logged.
    pub fn snapshot(&mut self, procs: &impl ProcessTable) -> Vec<Session> {
        self.snapshot_at(procs, now_ms())
    }

    /// [`Snapshotter::snapshot`] at the time `now_ms` (ms since the Unix epoch).
    pub(crate) fn snapshot_at(&mut self, procs: &impl ProcessTable, now_ms: u64) -> Vec<Session> {
        self.refresh_index();
        let registry: Vec<(RegistryEntry, Liveness)> =
            processes::read_dir(&self.paths.registry_dir)
                .into_iter()
                .map(|entry| {
                    let liveness = processes::is_alive(&entry, procs);
                    (entry, liveness)
                })
                .collect();
        let tmux = self.tmux_sessions();
        let hooks = store::read_dir(&self.paths.state_dir);
        let jobs = jobs::read_dir(&self.paths.jobs_dir);
        let seen = Seen::load(&self.paths.seen_file);
        let labels = Labels::load(&self.paths.labels_file);
        resolve(&Sources {
            history: self.index.sessions(),
            registry: &registry,
            tmux: &tmux,
            hooks: &hooks,
            jobs: &jobs,
            seen: &seen,
            labels: &labels,
            now_ms,
        })
    }

    /// Removes old hook records ([`store::cleanup`]) and forgets the seen times of
    /// conversations that have no record left. Returns how many record files were removed;
    /// a seen file that cannot be saved is logged.
    pub fn cleanup(&self, now_ms: u64) -> usize {
        let removed = store::cleanup(&self.paths.state_dir, now_ms);
        let ids: Vec<String> = store::read_dir(&self.paths.state_dir)
            .into_iter()
            .map(|state| state.session_id)
            .collect();
        let mut seen = Seen::load(&self.paths.seen_file);
        if seen.retain(|id| ids.iter().any(|kept| kept == id))
            && let Err(err) = seen.save(&self.paths.seen_file)
        {
            log(format!(
                "cannot save the seen file {}: {err}",
                self.paths.seen_file.display()
            ));
        }
        removed
    }

    /// Rescans the history folder and saves the cache when the index changed.
    fn refresh_index(&mut self) {
        let before = self.index.sessions().len();
        match self.index.refresh(&self.paths.projects_dir) {
            Ok(stats) => {
                self.last_refresh = Some(stats);
                if changed(&stats, before) {
                    self.save_cache();
                }
            }
            Err(err) => {
                self.last_refresh = None;
                log(format!(
                    "cannot list the history folder {}: {err}",
                    self.paths.projects_dir.display()
                ));
            }
        }
    }

    /// Writes the cache, creating its folder; a failure is logged and otherwise ignored.
    fn save_cache(&self) {
        let file = &self.paths.cache_file;
        let dir = file.parent().unwrap_or(Path::new("."));
        let saved = fs::create_dir_all(dir).and_then(|()| self.index.save(file));
        if let Err(err) = saved {
            log(format!(
                "cannot save the index cache {}: {err}",
                file.display()
            ));
        }
    }

    /// The tmux sessions; empty without tmux, without a server, or when tmux fails.
    fn tmux_sessions(&self) -> Vec<SessionInfo> {
        let Some(tmux) = &self.tmux else {
            return Vec::new();
        };
        tmux.list_sessions().unwrap_or_else(|err| {
            log(format!("cannot list tmux sessions: {err}"));
            Vec::new()
        })
    }
}

/// Whether a refresh changed the index, given how many sessions it held before. A cached
/// file that could not be read this time is dropped without being counted as removed: the
/// index then holds fewer unchanged files than it held before.
fn changed(stats: &RefreshStats, before: usize) -> bool {
    stats.added + stats.appended + stats.reread + stats.removed > 0 || stats.unchanged != before
}

#[cfg(test)]
mod tests;
