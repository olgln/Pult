//! The world of a launcher test: a temp home with a project folder, a stand-in `claude` and
//! a private tmux server; plus the registry entries and process tables the tests use.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use super::super::opened::attach;
use crate::launch::{Launcher, Opened};
use crate::processes::ProcessTable;
use crate::sessions::Snapshotter;
use crate::testing::{
    FakeHome, FakeProcesses, PrivateServer, Run, StandIn, all_gone, registry_entry, session_name,
    started_at,
};

pub(super) const ID_A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
pub(super) const ID_B: &str = "bbbbbbbb-0000-4000-8000-000000000002";
const PROC_START: &str = "Tue Nov 14 22:13:20 2023";
const WAIT: Duration = Duration::from_secs(5);

/// A temp home, a project folder, a stand-in `claude` and a private tmux server.
pub(super) struct Env {
    pub(super) server: PrivateServer,
    pub(super) snap: Snapshotter,
    pub(super) launcher: Launcher,
    pub(super) home: FakeHome,
    pub(super) stand_in: StandIn,
}

impl Env {
    pub(super) fn new() -> Self {
        let home = FakeHome::new("launcher");
        std::fs::create_dir_all(home.path().join("project")).unwrap();
        let server = PrivateServer::start();
        let snap = Snapshotter::new(home.paths(), Some(server.tmux().clone()));
        let stand_in = StandIn::in_dir(home.path());
        let program = stand_in.install();
        let launcher = Launcher::new(server.tmux().clone())
            .with_program(program.to_str().unwrap())
            .unwrap();
        Env {
            server,
            snap,
            launcher,
            home,
            stand_in,
        }
    }

    pub(super) fn project(&self) -> PathBuf {
        self.home.path().join("project")
    }

    /// A history file for `id` whose folder is `cwd`.
    pub(super) fn history(&self, id: &str, cwd: &Path) {
        self.home.add_history(id, cwd);
    }

    /// A registry file `<pid>.json`.
    pub(super) fn registry(&self, entry: &Value) {
        self.home.add_registry_entry(entry);
    }

    pub(super) fn open(&mut self, id: &str, procs: &impl ProcessTable) -> Opened {
        self.launcher.open(id, &mut self.snap, procs)
    }

    pub(super) fn sessions(&self) -> Vec<String> {
        let list = self.server.tmux().list_sessions().unwrap();
        list.into_iter().map(|s| s.name).collect()
    }

    pub(super) fn option(&self, session: &str, option: &str) -> String {
        let target = format!("={session}:");
        self.server
            .query(&["show-options", "-v", "-t", &target, option])
    }

    pub(super) fn pane(&self, session: &str, format: &str) -> String {
        let target = format!("={session}:");
        self.server
            .query(&["display-message", "-p", "-t", &target, format])
    }

    /// Waits until the stand-in recorded `count` runs, and returns them.
    pub(super) fn runs(&self, count: usize) -> Vec<Run> {
        let ready = self
            .server
            .wait_until(WAIT, || self.stand_in.runs().len() >= count);
        assert!(ready, "the stand-in did not run {count} time(s)");
        self.stand_in.runs()
    }

    /// Ends the test: the private server is killed and every stand-in is gone.
    pub(super) fn finish(self) {
        let pids = self.stand_in.pids();
        let Env { server, home, .. } = self;
        drop(server);
        assert!(all_gone(&pids), "a stand-in still runs: {pids:?}");
        drop(home);
    }
}

/// A registry entry for `id`, started at [`PROC_START`]; `tmux` is `session:@w.%p` or absent.
pub(super) fn entry(pid: u32, id: &str, kind: &str, tmux: Option<&str>) -> Value {
    let mut value = registry_entry(pid, id);
    value["procStart"] = PROC_START.into();
    value["kind"] = kind.into();
    value["updatedAt"] = 1_700_000_500_000u64.into();
    if let Some(tmux) = tmux {
        value["tmux"] = tmux.into();
    }
    value
}

/// A process table where exactly the listed pids run, started at [`PROC_START`].
pub(super) fn running(pids: &[u32]) -> FakeProcesses {
    FakeProcesses::new(pids.iter().map(|&pid| (pid, started_at(PROC_START))))
}

/// The answer for a session just created under `session`.
pub(super) fn started(session: &str) -> Opened {
    attach(session_name(session), true)
}

pub(super) fn is_unknown(opened: &Opened) -> bool {
    matches!(opened, Opened::Unknown { .. })
}
