//! A temporary home with the app's fixtures: transcripts, registry entries, hook records,
//! background jobs and a stand-in `claude`. Never the real home.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use pult_core::hooks::state::HookState;
use pult_core::sessions::Paths;
use pult_core::testing::{FakeHome, PROJECT_DIR, StandIn, fixture, registry_entry};

/// A temporary home folder (the shared [`FakeHome`]) with the app's own fixtures and a
/// stand-in `claude` in it, removed when dropped. Never the real home.
pub struct TempHome {
    home: FakeHome,
    stand_in: StandIn,
}

/// Numbers the titles [`TempHome::append_to_transcript`] gives, so each one is new.
static RENAMES: AtomicUsize = AtomicUsize::new(0);

/// The project folder the fixture transcripts are copied into.
pub const PROJECT: &str = PROJECT_DIR;

/// The folder this test process's registry entries name.
const ENTRY_CWD: &str = "/tmp/example-project";

impl TempHome {
    pub fn empty() -> Self {
        let home = FakeHome::new("app-home");
        let stand_in = StandIn::in_dir(home.path());
        TempHome { home, stand_in }
    }

    /// A home with two fixture transcripts, a dead registry entry and files that are not
    /// registry entries (a `.key` file, a note).
    pub fn with_fixtures() -> Self {
        let home = Self::empty();
        let paths = home.paths();
        let project = paths.projects_dir.join(PROJECT);
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(&paths.registry_dir).unwrap();
        for name in ["basic", "renamed"] {
            let from = fixture(&format!("transcripts/{name}.jsonl"));
            fs::copy(from, project.join(format!("{name}.jsonl"))).unwrap();
        }
        // 4242 has a 2023 start time: dead whichever process holds that pid now.
        for name in ["4242.json", "4242.0123456789abcdef.key", "notes.json"] {
            let from = fixture("registry").join(name);
            fs::copy(from, paths.registry_dir.join(name)).unwrap();
        }
        home
    }

    pub fn path(&self) -> &Path {
        self.home.path()
    }

    pub fn paths(&self) -> Paths {
        self.home.paths()
    }

    /// Writes the registry entry of this test process (alive, so it stays in the list)
    /// running conversation `id`; a later call replaces it.
    pub fn add_live_entry(&self, id: &str) {
        let mut entry = registry_entry(std::process::id(), id);
        entry["cwd"] = ENTRY_CWD.into();
        self.home.add_registry_entry(&entry);
    }

    /// A history file for conversation `id` (the `basic` fixture) whose folder is `cwd`.
    pub fn add_history(&self, id: &str, cwd: &Path) {
        self.home.add_history(id, cwd);
    }

    /// A registry entry saying this test process (really alive, with its real start time)
    /// runs conversation `id` in a plain terminal, outside tmux.
    pub fn add_entry_outside_tmux(&self, id: &str) {
        let pid = std::process::id();
        let out = std::process::Command::new("/bin/ps")
            .env("TZ", "UTC")
            .env("LC_ALL", "C")
            .args(["-o", "lstart=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        let mut entry = registry_entry(pid, id);
        entry["procStart"] = String::from_utf8_lossy(&out.stdout).trim().into();
        entry["cwd"] = ENTRY_CWD.into();
        self.home.add_registry_entry(&entry);
    }

    /// Writes Pult's hook record `state` (see `pult_core::testing::hook_record`) as a hook
    /// would, creating the state folder.
    pub fn add_hook_state(&self, state: &HookState) {
        self.home.add_hook_state(state);
    }

    /// Writes `state` as the `state.json` of background job `job_id`, creating the jobs
    /// folder; a later call replaces it.
    pub fn add_job(&self, job_id: &str, state: &serde_json::Value) {
        self.home.add_job(job_id, state);
    }

    /// Notes in the seen file that conversation `id` was seen at `at_ms`.
    pub fn set_seen(&self, id: &str, at_ms: u64) {
        self.home.set_seen(id, at_ms);
    }

    /// The file of conversation `id`'s hook record.
    pub fn hook_file(&self, id: &str) -> PathBuf {
        self.paths().state_dir.join(format!("{id}.json"))
    }

    /// Writes the stand-in for `claude` (see [`StandIn`]) and returns its path.
    pub fn stand_in_claude(&self) -> PathBuf {
        self.stand_in.install()
    }

    /// The pids of every stand-in run so far.
    pub fn stand_in_pids(&self) -> Vec<u32> {
        self.stand_in.pids()
    }

    /// Renames the `basic` conversation by appending a `custom-title` record.
    pub fn append_to_transcript(&self) {
        let n = RENAMES.fetch_add(1, Ordering::SeqCst);
        let file = self.paths().projects_dir.join(PROJECT).join("basic.jsonl");
        let mut f = fs::OpenOptions::new().append(true).open(file).unwrap();
        writeln!(
            f,
            r#"{{"type":"custom-title","customTitle":"Renamed {n}"}}"#
        )
        .unwrap();
    }

    /// Touches files that cannot change the list: a `.key` file and a subagent transcript.
    pub fn touch_irrelevant(&self) {
        let paths = self.paths();
        fs::write(paths.registry_dir.join("4243.feedface.key"), "synthetic").unwrap();
        let deep = paths
            .projects_dir
            .join(PROJECT)
            .join("basic")
            .join("subagents");
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("agent-1.jsonl"), "{}\n").unwrap();
    }
}
