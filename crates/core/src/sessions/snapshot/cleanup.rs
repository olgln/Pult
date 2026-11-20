//! Housekeeping of Pult's own files: old hook records go, and the seen times and labels of
//! conversations that are gone are forgotten. Claude Code's folders are only read.
//!
//! Labels are what the user typed, so they are dropped only on firm evidence: the history
//! index was refreshed in this run without skipping anything (a file, or a project folder
//! that could not be listed) and holds something, and the conversation is in none of the
//! history, the registry, the hook records or the jobs.

use std::collections::HashSet;

use super::Snapshotter;
use crate::hooks::state::{HookState, Seen, store};
use crate::jobs;
use crate::log::log;
use crate::processes;
use crate::sessions::labels::Labels;

impl Snapshotter {
    /// Removes old hook records ([`store::cleanup`]), forgets the seen times of
    /// conversations that have no record left and drops the labels of conversations that
    /// are gone. Returns how many record files were removed; a seen or labels file that
    /// cannot be saved is logged, and so is how many labels were dropped.
    pub fn cleanup(&self, now_ms: u64) -> usize {
        let removed = store::cleanup(&self.paths.state_dir, now_ms);
        let hooks = store::read_dir(&self.paths.state_dir);
        self.forget_seen(&hooks);
        self.prune_labels(&hooks);
        removed
    }

    /// Forgets the seen times of conversations without a hook record in `hooks`.
    fn forget_seen(&self, hooks: &[HookState]) {
        let file = &self.paths.seen_file;
        let mut seen = Seen::load(file);
        if seen.retain(|id| hooks.iter().any(|kept| kept.session_id == id))
            && let Err(err) = seen.save(file)
        {
            log(format!(
                "cannot save the seen file {}: {err}",
                file.display()
            ));
        }
    }

    /// Drops the labels of conversations no source knows any more; does nothing unless
    /// the index can be trusted (see the module docs). Saves only when something went.
    fn prune_labels(&self, hooks: &[HookState]) {
        let trusted = self
            .last_refresh
            .is_some_and(|stats| stats.skipped == 0 && !self.index.sessions().is_empty());
        if !trusted {
            return;
        }
        let file = &self.paths.labels_file;
        let mut labels = Labels::load(file);
        let known = self.known_ids(hooks);
        let dropped = labels.retain(|id| known.contains(id));
        if dropped == 0 {
            return;
        }
        match labels.save(file) {
            Ok(()) => log(format!(
                "sessions: {dropped} label(s) of gone conversations dropped"
            )),
            Err(err) => log(format!(
                "cannot save the labels file {}: {err}",
                file.display()
            )),
        }
    }

    /// Every conversation id the history index, the registry, `hooks` or the jobs name.
    fn known_ids(&self, hooks: &[HookState]) -> HashSet<String> {
        let history = self.index.sessions().iter().map(|s| s.session_id.clone());
        let registry = processes::read_dir(&self.paths.registry_dir)
            .into_iter()
            .filter_map(|entry| entry.session_id);
        let records = hooks.iter().map(|state| state.session_id.clone());
        let jobs = jobs::read_dir(&self.paths.jobs_dir)
            .into_iter()
            .map(|job| job.session_id);
        history.chain(registry).chain(records).chain(jobs).collect()
    }
}
