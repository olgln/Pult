//! Snapshots from fake homes built from the fixtures: what each source adds, how failures
//! degrade, and that only the index cache is ever written.

use super::*;
use crate::sessions::model::{JobState, Place, SessionLiveness, Status};
use crate::testing::{
    FakeHome, FakeProcesses, PrivateServer, TempDir, fixture, registry_entry, started_at,
};
use std::collections::BTreeMap;
use std::time::SystemTime;

mod hooks;
mod labels;
mod prune;

const BASIC: &str = include_str!("../../../tests/fixtures/transcripts/basic.jsonl");
const RENAMED: &str = include_str!("../../../tests/fixtures/transcripts/renamed.jsonl");
const MESSY: &str = include_str!("../../../tests/fixtures/transcripts/messy.jsonl");

/// The registry fixture's interactive entry (pid 4242, tmux session `work`).
const ID_TMUX: &str = "00000000-0000-4000-8000-000000004242";
/// The registry fixture's background job (pid 4243); it has no history file, only the job
/// state [`Home::with_fixtures`] writes ([`put_job_state`]).
const ID_JOB: &str = "00000000-0000-4000-8000-000000004243";
/// The registry fixture whose `pid` field disagrees with its file name (4247).
const ID_CONFLICT: &str = "00000000-0000-4000-8000-000000004247";
const ID_RENAMED: &str = "7c1d9e3a-5b2f-4a6c-8e0d-3f5a7c9e1b42";
const ID_MESSY: &str = "9e4f2a6b-8c1d-4e3f-a5b7-c9d1e3f5a7b9";

/// A fake home folder, removed when dropped.
struct Home(TempDir);

impl Home {
    fn empty() -> Self {
        Home(TempDir::new("snapshot"))
    }

    /// A home with three history files in two projects and the registry fixtures.
    fn with_fixtures() -> Self {
        let home = Home::empty();
        home.put_history("-tmp-example-project", ID_TMUX, BASIC);
        home.put_history("-tmp-other", ID_RENAMED, RENAMED);
        home.put_history("-tmp-other", ID_MESSY, MESSY);
        let registry = home.paths().registry_dir;
        fs::create_dir_all(&registry).unwrap();
        for entry in fs::read_dir(fixture("registry")).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_owned();
            if path.extension().is_some_and(|ext| ext == "key") {
                continue;
            }
            fs::copy(&path, registry.join(name)).unwrap();
        }
        put_job_state(&home.paths(), r#"{"state":"working"}"#);
        home
    }

    fn put_history(&self, project: &str, id: &str, text: &str) {
        let dir = self.paths().projects_dir.join(project);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("{id}.jsonl")), text).unwrap();
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn paths(&self) -> Paths {
        Paths::from_home(self.path())
    }

    /// Every path under the home with its size and modification time.
    fn tree(&self) -> BTreeMap<PathBuf, (u64, SystemTime)> {
        let mut out = BTreeMap::new();
        let mut todo = vec![self.path().to_path_buf()];
        while let Some(dir) = todo.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                let meta = fs::symlink_metadata(&path).unwrap();
                if meta.is_dir() {
                    todo.push(path.clone());
                }
                let rel = path.strip_prefix(self.path()).unwrap().to_path_buf();
                out.insert(rel, (meta.len(), meta.modified().unwrap()));
            }
        }
        out
    }
}

/// Writes `json` with `"sessionId": ID_JOB` added as the state of the fixture's job
/// `a1b2c3d4` (its registry `jobId`), replacing any state there.
fn put_job_state(paths: &Paths, json: &str) {
    let mut state: serde_json::Value = serde_json::from_str(json).unwrap();
    state["sessionId"] = ID_JOB.into();
    let dir = paths.jobs_dir.join("a1b2c3d4");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("state.json"), state.to_string()).unwrap();
}

/// The fixture processes 4242 and 4243 are running; nothing else is.
fn running() -> FakeProcesses {
    FakeProcesses::new([
        (4242, started_at("Tue Nov 14 22:13:20 2023")),
        (4243, started_at("Thu Nov  2 07:05:09 2023")),
    ])
}

fn nothing_runs() -> FakeProcesses {
    FakeProcesses::default()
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
    assert_eq!(paths.jobs_dir, Path::new("/home/dev/.claude/jobs"));
    assert_eq!(
        paths.cache_file,
        Path::new("/home/dev/.pult/cache/index.json")
    );
    assert_eq!(paths.state_dir, Path::new("/home/dev/.pult/state"));
    assert_eq!(paths.seen_file, Path::new("/home/dev/.pult/seen.json"));
    assert_eq!(
        paths.labels_file,
        Path::new("/home/dev/.pult/sessions.json")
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
    // A background job with a job state but no history file still gets a row.
    let job = row(&sessions, ID_JOB);
    assert_eq!(job.job.as_ref().map(|j| j.state), Some(JobState::Working));
    assert_eq!(job.liveness, SessionLiveness::Alive);
    assert_eq!(job.place, Some(Place::Background));
    assert_eq!(job.status, Status::Working);

    // The cache now holds the three history files.
    assert_eq!(Index::load(&home.paths().cache_file).sessions().len(), 3);
}

#[test]
fn background_jobs_are_attached_and_only_read() {
    let home = Home::with_fixtures();
    let mut snap = Snapshotter::new(home.paths(), None);
    snap.snapshot(&running());
    let put_job = |folder: &str, json: &str| {
        let dir = home.paths().jobs_dir.join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("state.json"), json).unwrap();
    };
    put_job_state(&home.paths(), r#"{"state":"blocked","needs":"Approve it"}"#);
    put_job(
        "b0000002",
        &format!(r#"{{"state":"done","detail":"Finished","resumeSessionId":"{ID_MESSY}"}}"#),
    );
    let before = home.tree();

    let sessions = snap.snapshot(&running());
    let job = row(&sessions, ID_JOB);
    let summary = |s: &Session| s.job.as_ref().and_then(|j| j.summary.clone());
    assert_eq!(job.job.as_ref().map(|j| j.state), Some(JobState::Blocked));
    assert_eq!(summary(job).as_deref(), Some("Approve it"));
    assert_eq!(job.status, Status::Working, "the registry still decides");
    let messy = row(&sessions, ID_MESSY);
    assert_eq!(messy.job.as_ref().map(|j| j.state), Some(JobState::Done));
    assert_eq!(summary(messy).as_deref(), Some("Finished"));
    assert_eq!(messy.liveness, SessionLiveness::NotRunning);
    assert_eq!(row(&sessions, ID_RENAMED).job, None);
    assert_eq!(home.tree(), before, "nothing is written");
}

#[test]
fn a_spare_worker_is_left_out_until_it_is_claimed() {
    const SPARE: &str = "00000000-0000-4000-8000-000000005000";
    let home = FakeHome::new("snapshot-spare");
    let mut spare = registry_entry(5000, SPARE);
    spare["kind"] = "bg".into();
    spare["procStart"] = "Thu Nov  2 07:05:09 2023".into();
    home.add_registry_entry(&spare);
    // Its job folder holds only `tmp/`, and it has no history file.
    fs::create_dir_all(home.paths().jobs_dir.join("c0000001/tmp")).unwrap();
    let procs = FakeProcesses::new([(5000, started_at("Thu Nov  2 07:05:09 2023"))]);
    let mut snap = Snapshotter::new(home.paths(), None);
    assert!(snap.snapshot(&procs).is_empty());

    home.add_job(
        "c0000001",
        &serde_json::json!({"state": "working", "sessionId": SPARE}),
    );
    let sessions = snap.snapshot(&procs);
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, SPARE);
    assert_eq!(sessions[0].liveness, SessionLiveness::Alive);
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
        include_str!("../../../tests/fixtures/registry/4243.json"),
    )
    .unwrap();
    put_job_state(&paths, r#"{"state":"working"}"#);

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
    let blocker = home.path().join("blocker");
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
