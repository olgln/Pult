//! One call that turns the real sources into the session list: the history index (kept in
//! its cache), the registry of running processes with the liveness of each entry, and the
//! tmux session list, merged by [`resolve`].
//!
//! A snapshot never fails as a whole. A source that cannot be read gives nothing (or, for
//! the index, what it held before) and the reason is logged. The only file ever written is
//! the index cache, and only when the refresh changed something; Claude Code's folders are
//! only read.

use std::fs;
use std::path::{Path, PathBuf};

use crate::index::{Index, RefreshStats};
use crate::log::log;
use crate::model::Session;
use crate::registry::{self, Liveness, ProcessTable, RegistryEntry};
use crate::resolve::{Sources, resolve};
use crate::tmux::{SessionInfo, Tmux};

/// Where the sources and the cache are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// Claude Code's history folder, `<home>/.claude/projects`.
    pub projects_dir: PathBuf,
    /// Claude Code's registry of running processes, `<home>/.claude/sessions`.
    pub registry_dir: PathBuf,
    /// Pult's index cache, `<home>/.pult/cache/index.json`.
    pub cache_file: PathBuf,
}

impl Paths {
    /// The standard locations under a home folder.
    pub fn from_home(home: &Path) -> Paths {
        let claude = home.join(".claude");
        Paths {
            projects_dir: claude.join("projects"),
            registry_dir: claude.join("sessions"),
            cache_file: home.join(".pult").join("cache").join("index.json"),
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
        self.refresh_index();
        let registry: Vec<(RegistryEntry, Liveness)> = registry::read_dir(&self.paths.registry_dir)
            .into_iter()
            .map(|entry| {
                let liveness = registry::is_alive(&entry, procs);
                (entry, liveness)
            })
            .collect();
        let tmux = self.tmux_sessions();
        resolve(&Sources {
            history: self.index.sessions(),
            registry: &registry,
            tmux: &tmux,
        })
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
mod tests {
    use super::*;
    use crate::model::{Place, SessionLiveness, Status};
    use crate::registry::{ProcessStart, StartTime};
    use crate::testing::PrivateServer;
    use std::collections::{BTreeMap, HashMap};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::SystemTime;

    const BASIC: &str = include_str!("../tests/fixtures/transcripts/basic.jsonl");
    const RENAMED: &str = include_str!("../tests/fixtures/transcripts/renamed.jsonl");
    const MESSY: &str = include_str!("../tests/fixtures/transcripts/messy.jsonl");

    /// The registry fixture's interactive entry (pid 4242, tmux session `work`).
    const ID_TMUX: &str = "00000000-0000-4000-8000-000000004242";
    /// The registry fixture's background job (pid 4243); it has no history file.
    const ID_JOB: &str = "00000000-0000-4000-8000-000000004243";
    /// The registry fixture whose `pid` field disagrees with its file name (4247).
    const ID_CONFLICT: &str = "00000000-0000-4000-8000-000000004247";
    const ID_RENAMED: &str = "7c1d9e3a-5b2f-4a6c-8e0d-3f5a7c9e1b42";
    const ID_MESSY: &str = "9e4f2a6b-8c1d-4e3f-a5b7-c9d1e3f5a7b9";

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    /// A fresh fake home folder under the system temp folder, removed when dropped.
    struct Home(PathBuf);

    impl Home {
        fn empty() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir =
                std::env::temp_dir().join(format!("pult-snapshot-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Home(dir)
        }

        /// A home with three history files in two projects and the registry fixtures.
        fn with_fixtures() -> Self {
            let home = Home::empty();
            home.put_history("-tmp-example-project", ID_TMUX, BASIC);
            home.put_history("-tmp-other", ID_RENAMED, RENAMED);
            home.put_history("-tmp-other", ID_MESSY, MESSY);
            let registry = home.paths().registry_dir;
            fs::create_dir_all(&registry).unwrap();
            let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/registry");
            for entry in fs::read_dir(fixtures).unwrap() {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_owned();
                if path.extension().is_some_and(|ext| ext == "key") {
                    continue;
                }
                fs::copy(&path, registry.join(name)).unwrap();
            }
            home
        }

        fn put_history(&self, project: &str, id: &str, text: &str) {
            let dir = self.paths().projects_dir.join(project);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(format!("{id}.jsonl")), text).unwrap();
        }

        fn paths(&self) -> Paths {
            Paths::from_home(&self.0)
        }

        /// Every path under the home with its size and modification time.
        fn tree(&self) -> BTreeMap<PathBuf, (u64, SystemTime)> {
            let mut out = BTreeMap::new();
            let mut todo = vec![self.0.clone()];
            while let Some(dir) = todo.pop() {
                for entry in fs::read_dir(dir).unwrap() {
                    let path = entry.unwrap().path();
                    let meta = fs::symlink_metadata(&path).unwrap();
                    if meta.is_dir() {
                        todo.push(path.clone());
                    }
                    let rel = path.strip_prefix(&self.0).unwrap().to_path_buf();
                    out.insert(rel, (meta.len(), meta.modified().unwrap()));
                }
            }
            out
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A process table with fixed answers; pids not listed are missing.
    struct FakeProcesses(HashMap<u32, ProcessStart>);

    impl ProcessTable for FakeProcesses {
        fn start_time(&self, pid: u32) -> ProcessStart {
            self.0.get(&pid).copied().unwrap_or(ProcessStart::Missing)
        }
    }

    /// The fixture processes 4242 and 4243 are running; nothing else is.
    fn running() -> FakeProcesses {
        let at = |text| ProcessStart::At(StartTime::parse_lstart(text).unwrap());
        FakeProcesses(HashMap::from([
            (4242, at("Tue Nov 14 22:13:20 2023")),
            (4243, at("Thu Nov  2 07:05:09 2023")),
        ]))
    }

    fn nothing_runs() -> FakeProcesses {
        FakeProcesses(HashMap::new())
    }

    fn row<'a>(sessions: &'a [Session], id: &str) -> &'a Session {
        sessions
            .iter()
            .find(|s| s.id == id)
            .unwrap_or_else(|| panic!("no row {id}"))
    }

    #[test]
    fn paths_from_home() {
        let paths = Paths::from_home(Path::new("/home/dev"));
        assert_eq!(paths.projects_dir, Path::new("/home/dev/.claude/projects"));
        assert_eq!(paths.registry_dir, Path::new("/home/dev/.claude/sessions"));
        assert_eq!(
            paths.cache_file,
            Path::new("/home/dev/.pult/cache/index.json")
        );
    }

    #[test]
    fn merges_history_registry_and_liveness() {
        let home = Home::with_fixtures();
        let mut snap = Snapshotter::new(home.paths(), None);
        assert_eq!(snap.paths(), &home.paths());
        assert_eq!(snap.last_refresh(), None);

        let sessions = snap.snapshot(&running());
        let stats = snap.last_refresh().unwrap();
        assert_eq!((stats.added, stats.unchanged, stats.skipped), (3, 0, 0));

        for id in [ID_RENAMED, ID_MESSY] {
            let s = row(&sessions, id);
            assert_eq!(s.status, Status::NotRunning, "{id}");
            assert_eq!(s.liveness, SessionLiveness::NotRunning, "{id}");
            assert!(s.pids.is_empty(), "{id}");
        }
        // Alive, but its tmux session is not listed (no tmux): never "not running".
        let tmux_row = row(&sessions, ID_TMUX);
        assert_eq!(tmux_row.liveness, SessionLiveness::Unknown);
        assert_eq!(tmux_row.pids, vec![4242]);
        assert_eq!(tmux_row.place, None);
        // The entry whose pids disagree is never treated as dead.
        let conflicting = row(&sessions, ID_CONFLICT);
        assert_eq!(conflicting.liveness, SessionLiveness::Unknown);
        assert_eq!(sessions.len(), 5);
        // A background job without a history file still gets a row.
        let job = row(&sessions, ID_JOB);
        assert_eq!(job.liveness, SessionLiveness::Alive);
        assert_eq!(job.place, Some(Place::Background));
        assert_eq!(job.status, Status::Working);

        // The cache now holds the three history files.
        assert_eq!(Index::load(&home.paths().cache_file).sessions().len(), 3);
    }

    #[test]
    fn dead_processes_claim_nothing() {
        let home = Home::with_fixtures();
        let sessions = Snapshotter::new(home.paths(), None).snapshot(&nothing_runs());
        assert!(sessions.iter().all(|s| s.id != ID_JOB));
        assert_eq!(
            row(&sessions, ID_TMUX).liveness,
            SessionLiveness::NotRunning
        );
    }

    #[test]
    fn missing_folders_give_an_empty_list_and_write_nothing() {
        let home = Home::empty();
        let mut snap = Snapshotter::new(home.paths(), None);
        assert!(snap.snapshot(&running()).is_empty());
        assert_eq!(snap.last_refresh(), Some(RefreshStats::default()));
        assert!(home.tree().is_empty(), "nothing to cache, nothing written");
    }

    #[test]
    fn unlistable_history_folder_still_gives_the_registry() {
        let home = Home::empty();
        let paths = home.paths();
        fs::create_dir_all(paths.projects_dir.parent().unwrap()).unwrap();
        fs::write(&paths.projects_dir, "not a folder").unwrap();
        fs::create_dir_all(&paths.registry_dir).unwrap();
        fs::write(
            paths.registry_dir.join("4243.json"),
            include_str!("../tests/fixtures/registry/4243.json"),
        )
        .unwrap();

        let mut snap = Snapshotter::new(paths.clone(), None);
        let sessions = snap.snapshot(&running());
        assert_eq!(snap.last_refresh(), None);
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, ID_JOB);
        assert!(!paths.cache_file.exists());
    }

    #[test]
    fn unwritable_cache_location_still_gives_the_list() {
        let home = Home::with_fixtures();
        let mut paths = home.paths();
        // The cache's folder cannot be created: a file is in the way.
        let blocker = home.0.join("blocker");
        fs::write(&blocker, "file").unwrap();
        paths.cache_file = blocker.join("cache").join("index.json");

        let mut snap = Snapshotter::new(paths, None);
        assert_eq!(snap.snapshot(&running()).len(), 5);
        assert_eq!(fs::read_to_string(&blocker).unwrap(), "file");
        // The index is still kept in memory.
        snap.snapshot(&running());
        assert_eq!(snap.last_refresh().unwrap().unchanged, 3);
    }

    #[test]
    fn second_call_and_next_run_use_the_cache() {
        let home = Home::with_fixtures();
        let cache = home.paths().cache_file;
        let mut snap = Snapshotter::new(home.paths(), None);
        let first = snap.snapshot(&running());
        let saved = fs::metadata(&cache).unwrap().modified().unwrap();

        // Same process: nothing opened again, the cache is not rewritten.
        assert_eq!(snap.snapshot(&running()), first);
        let stats = snap.last_refresh().unwrap();
        assert_eq!((stats.unchanged, stats.added, stats.reread), (3, 0, 0));
        assert_eq!(fs::metadata(&cache).unwrap().modified().unwrap(), saved);

        // A new run starts from the cache file.
        let mut next = Snapshotter::new(home.paths(), None);
        assert_eq!(next.snapshot(&running()), first);
        assert_eq!(next.last_refresh().unwrap().unchanged, 3);
        assert_eq!(next.last_refresh().unwrap().added, 0);
        assert_eq!(fs::metadata(&cache).unwrap().modified().unwrap(), saved);

        // A removed file changes the index, so the cache is saved again.
        let renamed = home
            .paths()
            .projects_dir
            .join("-tmp-other")
            .join(format!("{ID_RENAMED}.jsonl"));
        fs::remove_file(renamed).unwrap();
        let after = next.snapshot(&running());
        assert_eq!(next.last_refresh().unwrap().removed, 1);
        assert_eq!(after.len(), first.len() - 1);
        assert_eq!(Index::load(&cache).sessions().len(), 2);
    }

    #[test]
    fn writes_only_the_cache_file() {
        let home = Home::with_fixtures();
        let before = home.tree();
        let mut snap = Snapshotter::new(home.paths(), None);
        snap.snapshot(&running());
        snap.snapshot(&running());
        let mut after = home.tree();

        let pult: Vec<PathBuf> = after
            .keys()
            .filter(|p| p.starts_with(".pult"))
            .cloned()
            .collect();
        assert_eq!(
            pult,
            vec![
                PathBuf::from(".pult"),
                PathBuf::from(".pult/cache"),
                PathBuf::from(".pult/cache/index.json"),
            ]
        );
        after.retain(|p, _| !p.starts_with(".pult"));
        assert_eq!(after, before);
    }

    #[test]
    fn changed_counts_every_kind_of_change() {
        let stats = |unchanged, added, removed| RefreshStats {
            unchanged,
            added,
            removed,
            ..RefreshStats::default()
        };
        assert!(!changed(&stats(3, 0, 0), 3));
        assert!(!changed(&stats(0, 0, 0), 0));
        assert!(changed(&stats(3, 1, 0), 3));
        assert!(changed(&stats(2, 0, 1), 3));
        // A cached file that became unreadable is dropped without a "removed" count.
        let skipped = RefreshStats {
            unchanged: 2,
            skipped: 1,
            ..RefreshStats::default()
        };
        assert!(changed(&skipped, 3));
        let appended = RefreshStats {
            appended: 1,
            ..RefreshStats::default()
        };
        assert!(changed(&appended, 1));
        let reread = RefreshStats {
            reread: 1,
            ..RefreshStats::default()
        };
        assert!(changed(&reread, 1));
    }

    #[test]
    fn failing_tmux_gives_no_sessions() {
        let home = Home::with_fixtures();
        let tmux = Tmux::new("/nonexistent/tmux");
        let sessions = Snapshotter::new(home.paths(), Some(tmux)).snapshot(&running());
        assert_eq!(row(&sessions, ID_TMUX).liveness, SessionLiveness::Unknown);
    }

    #[test]
    fn private_tmux_server_confirms_the_place() {
        let home = Home::with_fixtures();
        let server = PrivateServer::start();
        let mut snap = Snapshotter::new(home.paths(), Some(server.tmux().clone()));

        // No server yet: no sessions, not an error.
        assert_eq!(
            row(&snap.snapshot(&running()), ID_TMUX).liveness,
            SessionLiveness::Unknown
        );

        server.query(&["new-session", "-d", "-s", "work", "sleep", "600"]);
        let sessions = snap.snapshot(&running());
        let s = row(&sessions, ID_TMUX);
        assert_eq!(s.liveness, SessionLiveness::Alive);
        assert_eq!(s.place, Some(Place::External));
        assert_eq!(s.tmux_session.as_deref(), Some("work"));
    }
}
