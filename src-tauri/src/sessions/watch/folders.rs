//! The `notify` watcher on the registry, history, hook-state and background-job folders:
//! watching the folders that exist, picking up missing ones later (the state folder usually
//! appears only when the first hook fires, the jobs folder with the first background job),
//! dropping ones that disappeared. Errors are logged, never fatal.

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use pult_core::log::log;
use pult_core::sessions::Paths;

use super::Wake;
use super::filter::Filter;

/// How many folders the watch covers: registry, history, hook state, background jobs.
pub const FOLDERS: usize = 4;

/// The `notify` watcher and which of the [`FOLDERS`] folders it watches.
pub struct FolderWatch {
    watcher: Option<RecommendedWatcher>,
    filter: Arc<Mutex<Filter>>,
    wake: Sender<Wake>,
    /// The folder, how to watch it, whether it is watched now.
    folders: [(PathBuf, RecursiveMode, bool); FOLDERS],
}

impl FolderWatch {
    /// Watches what exists now; [`FolderWatch::ensure`] picks up the rest later.
    pub fn new(paths: &Paths, wake: Sender<Wake>) -> Self {
        let mut watch = FolderWatch {
            watcher: None,
            filter: Arc::new(Mutex::new(Filter::new(paths))),
            wake,
            folders: [
                (
                    paths.registry_dir.clone(),
                    RecursiveMode::NonRecursive,
                    false,
                ),
                (paths.projects_dir.clone(), RecursiveMode::Recursive, false),
                (paths.state_dir.clone(), RecursiveMode::NonRecursive, false),
                (paths.jobs_dir.clone(), RecursiveMode::Recursive, false),
            ],
        };
        watch.ensure();
        watch
    }

    /// How many of the [`FOLDERS`] folders (registry, history, hook state, jobs) are watched.
    pub fn watching(&self) -> usize {
        self.folders.iter().filter(|(_, _, on)| *on).count()
    }

    /// Creates the watcher if needed, watches folders that appeared and drops folders that
    /// disappeared (so a re-created folder is watched again). Errors are logged.
    pub fn ensure(&mut self) {
        if self.watcher.is_none() {
            self.watcher = self.create_watcher();
        }
        let Some(watcher) = self.watcher.as_mut() else {
            return;
        };
        for (dir, mode, on) in &mut self.folders {
            let exists = dir.is_dir();
            if *on && !exists {
                let _ = watcher.unwatch(dir);
                *on = false;
                log(format!("watch: {} is gone; waiting for it", dir.display()));
            } else if !*on && exists {
                lock(&self.filter).update_real(dir);
                match watcher.watch(dir, *mode) {
                    Ok(()) => {
                        *on = true;
                        log(format!("watch: watching {}", dir.display()));
                    }
                    Err(err) => log(format!("watch: cannot watch {}: {err}", dir.display())),
                }
            }
        }
    }

    fn create_watcher(&self) -> Option<RecommendedWatcher> {
        let filter = self.filter.clone();
        let wake = self.wake.clone();
        let handler = move |result: notify::Result<Event>| match result {
            Ok(event) => {
                if lock(&filter).accepts(&event) {
                    let _ = wake.send(Wake::Changed);
                }
            }
            Err(err) => log(format!("watch: watcher error: {err}")),
        };
        notify::recommended_watcher(handler)
            .inspect_err(|err| log(format!("watch: cannot start the file watcher: {err}")))
            .ok()
    }
}

fn lock(filter: &Mutex<Filter>) -> MutexGuard<'_, Filter> {
    filter.lock().unwrap_or_else(PoisonError::into_inner)
}
